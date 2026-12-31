//! Ownership of an animation player's tree. The player can switch trees
//! during a listener call, even recursively. All operations run on its
//! update thread. Tree references count users on that thread.

use core::marker::PhantomData;

use animation::matrix::Matrix;
use animation::tree::{self, Moment, ObjectId, Removal, Tree as _};
use engine_math::GameTime;

use super::{Context, Heard, Listeners, channels, Node, Reg, Tree, WeightNode, image, raw, read, site};
use animation::weight::Weight;

use crate::vostok::pose::place_of;

// In-memory free-block tag written by the arena owner at 0x39182B.
const FREE: u32 = u32::from_le_bytes([0xdd, 0xdd, 0xbd, 0xff]);

/// # Safety
/// The caller owns the last reference. The arrays live until this
/// returns. Their storage belongs to the player or to the clone buffer.
unsafe fn dispose(tree: &Tree<'_>) {
    let mut nodes = tree.lexemes().peekable();
    if nodes.peek().is_none() {
        return;
    }
    for node in nodes {
        // SAFETY: this is the last use of these intervals.
        unsafe { node.release_intervals() };
    }
    // SAFETY: this tree is no longer published. All three interpolator
    // destructors are 0x340E60 with delete = 0, with no side effects.
    unsafe {
        tree.tree.set_first_animation(None);
        tree.tree.set_first_in_time(None);
    }
    // SAFETY: a nonempty tree owns one contiguous, initialized record per
    // node. The pins are still live, even when the last interval is gone.
    let records = unsafe { tree.tree.animations() }.expect("a live array of animation records");
    for i in 0..tree.queued() {
        // SAFETY: release exactly the pin of this record.
        unsafe { raw::engine_unpin_resource(Some(records.at(i).pinned())) };
    }
}

/// Destructor entry. The caller decides when to reuse the allocation.
pub fn destroy(ctx: &Context<'_>) {
    // SAFETY: at 0x39ED10 all users have released the tree.
    unsafe {
        let args = site::lexemes_destroy::arguments(ctx).expect("tree destructor arguments");
        dispose(&Tree::of(ctx, args.tree().expect("a tree to destroy")));
    }
}

/// A reference to a tree from the player's arena, never a saved copy.
pub(in crate::vostok) struct Held<'t>(Tree<'t>);

impl<'t> Held<'t> {
    /// # Safety
    /// The player is live on the update thread. Its current tree is
    /// owned by its arena and stays there while any reference remains.
    pub(super) unsafe fn retain(ctx: &'t Context<'_>, player: raw::EventChannels) -> Option<Self> {
        // SAFETY: the player owns a reference. No callback can run
        // between reading that reference and adding ours.
        unsafe {
            let tree = player.tree()?;
            tree.references().write(read(tree.references()) + 1);
            Some(Self(Tree::of(ctx, tree)))
        }
    }

    /// # Safety
    /// As for retain. Transfer the player's own reference to this guard.
    pub(in crate::vostok) unsafe fn detach(ctx: &'t Context<'_>, player: raw::EventChannels) -> Option<Self> {
        // SAFETY: remove the published pointer before any release can run.
        unsafe {
            let tree = player.tree()?;
            player.set_tree(None);
            Some(Self(Tree::of(ctx, tree)))
        }
    }

    /// # Safety
    /// The tree has one reference, which is now this guard's, and is one
    /// in a block, whose words come before it.
    pub(super) unsafe fn from_only(tree: Tree<'t>) -> Self {
        Self(tree)
    }

    pub(super) fn tree(&self) -> &Tree<'t> {
        &self.0
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let raw = self.0.tree;
        // SAFETY: this guard owns exactly one reference to a player
        // allocation. Only the last release can return it to the arena.
        unsafe {
            let remaining = read(raw.references()) - 1;
            raw.references().write(remaining);
            if remaining == 0 {
                dispose(&self.0);
                raw.allocation().write(FREE);
            }
        }
    }
}

/// Defers compaction across nested calls. The held reference is scoped
/// to run(), so the old tree is released before the dispatch guard.
pub(super) struct Dispatch<'t> {
    ctx: &'t Context<'t>,
    player: raw::EventChannels,
    previous: u16,
}

impl<'t> Dispatch<'t> {
    /// # Safety
    /// The player is live on its update thread at 0x3917D0.
    pub(super) unsafe fn enter(ctx: &'t Context<'t>, player: raw::EventChannels) -> Self {
        // SAFETY: this is the only writer on entry. The counter is
        // restored even when a nested call replaces the active tree.
        let previous = unsafe {
            let previous = read(player.depth());
            player.depth().write(previous + 1);
            previous
        };
        Self { ctx, player, previous }
    }

    /// What was heard of a moment, for who listens. One of them may set
    /// another target meanwhile.
    pub(super) fn tell(&self, moment: Moment<Heard>) {
        // SAFETY: the dispatch owns the player for this call, and the buffer
        // stays in place until the outer dispatch returns.
        let listeners = unsafe { Listeners::new(self.ctx, self.player.subscriptions(), self.player.clean()) };
        listeners.tell(moment);
    }

    pub(super) fn run(&self, to: GameTime) -> bool {
        let player = self.player;
        // SAFETY: the dispatch owns the player for this call.
        let Some(mut held) = (unsafe { Held::retain(self.ctx, player) }) else { return false };
        let tree = &mut held.0;
        // SAFETY: the buffer stays in place until the outer dispatch returns.
        let (gap, listeners) =
            unsafe { (read(player.max_gap()), Listeners::new(self.ctx, player.subscriptions(), player.clean())) };
        if let Some(elapsed) = tree::pause_elapsed(tree.time(), to, gap, self.previous, tree.queued()) {
            tree.set_time(to);
            for node in tree.lexemes() {
                node.shift(elapsed);
            }
        }
        tree.play(to, listeners)
    }
}

impl Drop for Dispatch<'_> {
    fn drop(&mut self) {
        let player = self.player;
        // SAFETY: nested updates have returned, no channel borrow survives
        // run(), and only the outermost guard may compact.
        unsafe {
            player.depth().write(self.previous);
            if self.previous == 0 && read(player.clean()) == 0 {
                channels::compact(player);
            }
        }
    }
}

pub fn advance(ctx: &mut Context<'_>) {
    use site::lexemes_advance as at;
    // SAFETY: the player and its arguments are live at 0x3917D0.
    let stopped = unsafe {
        let to = GameTime(read(at::arguments(ctx).expect("target time").time()));
        Dispatch::enter(ctx, at::player(ctx).expect("animation player")).run(to)
    };
    ctx.set_reg(Reg::Eax, u32::from(stopped));
}

pub fn remove(ctx: &Context<'_>) {
    use site::lexemes_remove as at;
    // SAFETY: the player owns its current tree, if present, at 0x3919E0.
    let (held, id) =
        unsafe { (Held::retain(ctx, at::player(ctx).expect("animation player")), ObjectId(at::object(ctx))) };
    if let Some(mut held) = held {
        held.0.take_out(Removal::Object(id));
    }
}

/// An object of the player's tree is set to a place (0x391960); a player without a tree has nothing to set.
pub fn set(ctx: &Context<'_>) {
    use site::lexemes_player_set as at;
    // SAFETY: at set_object_transform's start: a live player on its thread and the asker's matrix.
    unsafe {
        let Some(held) = Held::retain(ctx, at::player(ctx).expect("animation player")) else { return };
        let object = ObjectId(read(at::arguments(ctx).expect("the arguments").object()));
        let stands = Matrix((at::matrix(ctx) as usize as *const [[f32; 4]; 4]).read_unaligned());
        tree::set(held.tree(), object, stands);
    }
}

/// Where the clips of the player's tree have brought an object (0x3919A0), in the asker's room.
pub fn stands(ctx: &mut Context<'_>) {
    use site::lexemes_player_stands as at;
    // SAFETY: at get_object_transform's start: a live player on its thread, whose tree has the object, and room for a matrix.
    let room = unsafe {
        let room = at::matrix(ctx);
        let held = Held::retain(ctx, at::player(ctx).expect("animation player")).expect("a player's tree");
        let matrix = place_of(held.tree().tree, at::object(ctx));
        (room as usize as *mut Matrix).write_unaligned(matrix);
        room
    };
    ctx.set_reg(Reg::Eax, room);
}

/// The player's tree, held for as long as its bones are asked for.
///
/// # Safety
/// The player is live on its thread.
unsafe fn held<'t>(ctx: &'t Context<'_>, player: Option<raw::EventChannels>) -> Option<Held<'t>> {
    // SAFETY: the caller's.
    unsafe { Held::retain(ctx, player.expect("animation player")) }
}

/// Every bone against its object, of the player's tree (0x391AF0).
pub fn bones(ctx: &Context<'_>) {
    use site::lexemes_player_bones as at;
    // SAFETY: at compute_bones_matrices' start: the asker's skeleton and room, handed on to the tree's own (0x39F750).
    unsafe {
        let told = at::arguments(ctx).expect("the arguments");
        let held = held(ctx, at::player(ctx));
        let (scaled, readers) = (u32::from(read(told.scaled())), at::readers(ctx));
        let tree = held.as_ref().map(|held| held.tree().tree);
        raw::engine_tree_bones(tree, scaled, read(told.object()), told.skeleton(), told.matrices(), told.resolver(), readers);
    }
}

/// Every bone against its parent (0x391B40).
pub fn local_bones(ctx: &Context<'_>) {
    use site::lexemes_player_local_bones as at;
    // SAFETY: as `bones`, for 0x39F7A0.
    unsafe {
        let told = at::arguments(ctx).expect("the arguments");
        let held = held(ctx, at::player(ctx));
        let (readers, scaled) = (u32::from(read(told.readers())), at::scaled(ctx));
        let tree = held.as_ref().map(|held| held.tree().tree);
        raw::engine_tree_local_bones(tree, told.resolver(), read(told.object()), told.skeleton(), told.matrices(), readers, scaled);
    }
}

/// Matrices against their parents made matrices against the object (0x391B90).
pub fn joined(ctx: &Context<'_>) {
    use site::lexemes_player_joined as at;
    // SAFETY: as `bones`, for 0x39F7F0; the matrices are the asker's, changed in place.
    unsafe {
        let told = at::arguments(ctx).expect("the arguments");
        let held = held(ctx, at::player(ctx));
        let tree = held.as_ref().map(|held| held.tree().tree);
        let matrices = at::matrices(ctx) as usize as *mut f32;
        raw::engine_tree_join_bones(tree, u32::from(read(told.readers())), read(told.object()), told.skeleton(), matrices);
    }
}

pub fn reset(ctx: &Context<'_>) {
    // SAFETY: player initialization calls 0x391BE0 outside dispatch.
    // Detach and release before destroying the subscriptions.
    unsafe {
        let player = site::lexemes_reset::player(ctx).expect("animation player");
        drop(Held::detach(ctx, player));
        raw::engine_listeners_end(read(player.channels()));
        player.channels().write(0);
        player.set_first_free(player.room());
        player.left().write(raw::ChannelBuffer::SIZE as u32);
    }
}

pub fn next(ctx: &mut Context<'_>) {
    // SAFETY: this query calls no engine function while the current tree
    // is borrowed. Its queue is sorted and all live slots have records.
    let time = unsafe {
        site::lexemes_next::player(ctx).expect("animation player").tree().map_or(0, |tree| {
            if tree.first_animation().is_none() {
                GameTime::NEVER.0
            } else {
                let first = tree.queue().expect("event queue").state().expect("first event");
                read(first.next_event().time())
            }
        })
    };
    ctx.set_reg(Reg::Eax, time);
}

pub fn time(ctx: &mut Context<'_>) {
    // SAFETY: as for next. No call out during this borrow.
    let time = unsafe {
        site::lexemes_time::player(ctx).expect("animation player").tree().map_or(0, |tree| read(tree.actual_time()))
    };
    ctx.set_reg(Reg::Eax, time);
}

/// # Safety
/// The operand belongs to this tree and has the fields of its class.
unsafe fn shift_operand(operand: raw::AnimationOperand, elapsed: u32) {
    // SAFETY: the class word is common to all the visitor's inputs.
    match unsafe { read(operand.class()) } {
        image::STEADY_WEIGHT => {}
        image::STEADY_SPEED => {
            // SAFETY: a steady speed owns its origin time.
            unsafe { shift_time(operand.since(), elapsed) };
        }
        image::CHANGING_SPEED | image::CHANGING_WEIGHT => {
            // SAFETY: transitions each own a start time and two complete
            // subexpressions of the same kind.
            unsafe {
                shift_time(operand.starts(), elapsed);
                shift_operand(operand.from().expect("transition source"), elapsed);
                shift_operand(operand.to().expect("transition target"), elapsed);
            }
        }
        image::WEIGHTS_ADDED | image::WEIGHTS_SUBTRACTED | image::WEIGHTS_MULTIPLIED => {
            let joined = WeightNode(operand, PhantomData);
            for i in 0..joined.joined() {
                // SAFETY: each slot of this operation owns a weight.
                unsafe { shift_operand(joined.part(i).0, elapsed) };
            }
        }
        class => panic!("unknown animation operand {class:#x}"),
    }
}

/// # Safety
/// The clock is an initialized field of the live record or expression.
unsafe fn shift_time(clock: *mut u32, elapsed: u32) {
    // SAFETY: the update thread alone owns this clock.
    unsafe { clock.write(GameTime(read(clock)).after(elapsed).0) };
}

impl Node<'_> {
    pub(in crate::vostok) fn shift(self, elapsed: u32) {
        for i in 0..self.operands() {
            // SAFETY: visit the operands owned by this live node.
            unsafe { shift_operand(self.operand(i), elapsed) };
        }
        let state = self.state();
        // SAFETY: an active iterator and its cached minimum each have
        // an initialized clock. Inactive clocks keep their encoding.
        unsafe {
            let clip = state.clip_event();
            let next = state.next_event();
            if read(clip.what()) != 0 {
                shift_time(clip.time(), elapsed);
            }
            if read(state.weight_event_what()) != 0 {
                shift_time(state.weight_event_time(), elapsed);
            }
            if read(next.what()) != 0 {
                shift_time(next.time(), elapsed);
            }
        }
    }
}

pub fn shift(ctx: &Context<'_>) {
    // SAFETY: 0x3A6CB0 receives one node and the shift to apply to its
    // complete expression and all three event clocks.
    let (node, elapsed) = unsafe {
        let args = site::lexemes_shift::arguments(ctx).expect("clock shift");
        (Node(args.node().expect("animation node"), PhantomData), read(args.elapsed()))
    };
    node.shift(elapsed);
}
