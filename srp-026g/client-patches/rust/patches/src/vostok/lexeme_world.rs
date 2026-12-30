//! The tree of a player's clips in a world, over the game's memory: written to its bytes and laid out from them again
//! (patch 568), copied for the past that a game keeps itself, and bound to the player it is of (patch 569).
//!
//! What the bytes are stands in `world_frame::animation`, what they mean in `animation::saved`.

use alloc::vec::Vec;
use core::ffi::c_void;
use core::iter::successors;
use core::marker::PhantomData;
use core::ptr::NonNull;

use animation::clip::Clip;
use animation::lexeme::{Lexeme, Movement, Playback};
use animation::matrix::Matrix;
use animation::order::{self, Identity};
use animation::saved::{self, CLOCK, Lengths};
use animation::tree::{Object, Tree as _};
use engine_math::GameTime;
use world_frame::animation::{
    self as world, Events, Fade, Fades, Head, Interval, MAX_LEXEMES, Operand, Optional, Parted, Parts, Small, State,
    TREE_ROOM,
};

use super::context::{Context, Reg};
use super::lexemes::player::Held;
use super::lexemes::{Node, Tree, read_blend};
use super::pose::PinnedClip;
use super::world::{read, write_floats};
use crate::raw::{self, image, site};

/// What stands before a block that is in use (0x3A9A1B). One that is free has another word (`Held`).
const IN_USE: u32 = u32::from_le_bytes([0xB5, 0x00, 0x9B, 0xB1]);
/// How far into its block a tree is: behind that word and the block's size.
const TREE_AT: u32 = 8;
// The room that a world is checked to need (`world_frame`) is what is laid out here.
const _: () = assert!(world::HEAD_ROOM == TREE_AT as usize + raw::NAryTree::SIZE);
const _: () = assert!(
    world::LEXEME_ROOM == raw::AnimationState::SIZE + raw::AnimationStateSlot::SIZE + raw::AnimationNode::SIZE
);
const _: () = assert!(world::INTERVAL_ROOM == raw::AnimationInterval::SIZE);
const _: () = assert!(world::OBJECT_ROOM == raw::AnimatedObjectHolder::SIZE);
const _: () = assert!(world::PLACE_ROOM == raw::AnimationOperandSlot::SIZE);
const _: () = assert!(world::PLACE_ROOM == raw::AnimationBlendSlot::SIZE);

const NOTHING_TURNED: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const NOTHING_SCALED: [f32; 3] = [1.0; 3];
/// The role of a driver that is none (0x395801).
const NO_DRIVER: u8 = 0xFF;

// ---------------------------------------------------------------------------------------------- a tree into a world

/// A tree that goes into a world, part by part.
struct Saving<'t> {
    tree: Tree<'t>,
    lengths: Lengths,
    fades: raw::AnimationBlendSlot,
    /// The operands still to be said of the lexeme that is at hand, the next one last.
    to_say: Vec<raw::AnimationOperand>,
}

/// The game's settings of how long a jump's clips take to come in, on its thread.
fn lengths(_: &Context<'_>) -> Lengths {
    let jumps = image::jump_settings();
    // SAFETY: two numbers of the exe's data, which its console sets on this thread.
    unsafe { Lengths { jump_prepares: read(jumps.prepare()), short_jump: read(jumps.short()) } }
}

impl<'t> Saving<'t> {
    /// How a change goes, as a world tells it.
    ///
    /// # Safety
    /// The blend is one of the tree's.
    unsafe fn fade(&self, of: Option<raw::AnimationBlend>) -> Fade {
        // SAFETY: the caller's.
        let blend = unsafe { read_blend(of.expect("lexeme_world: a blend")) };
        self.lengths.fade(blend).expect("lexeme_world: a blend that a world can say")
    }

    /// A lexeme by its place in the mix, which its record has too.
    fn lexeme(&self, at: usize) -> Node<'t> {
        assert!(at < self.tree.queued());
        // SAFETY: a live tree has as many records side by side, each with its lexeme.
        let node = unsafe { self.tree.tree.animations().expect("lexeme_world: a tree's records").at(at).node() };
        Node(node.expect("lexeme_world: a record's lexeme"), PhantomData)
    }

    fn interval(lexeme: Node<'_>, at: u32) -> Interval {
        let clip = lexeme.clip(at);
        let nth = saved::nth(lexeme.interval(at), Clip::new(clip.as_ref()), lexeme.intervals());
        Interval {
            clip: Small::low(lexeme.clip_id(at)),
            nth: Small::low(nth.expect("lexeme_world: an interval that its clip has")),
        }
    }
}

impl Parted for Saving<'_> {
    fn head(&mut self) -> Head {
        assert!(self.tree.queued() <= MAX_LEXEMES, "lexeme_world: more lexemes than a world can say");
        // SAFETY: a live tree has each of its blends once, side by side.
        let fades = unsafe {
            let count = read(self.tree.tree.interpolator_count()) as usize;
            (0..count).fold(Fades::default(), |all, at| all.with(self.fade(self.fades.at(at).blend())))
        };
        Head {
            clock: self.tree.time().0,
            lexemes: Small::low(self.tree.queued() as u32),
            second_object: self.tree.holders() > 1,
            fades,
        }
    }

    fn state(&mut self, lexeme: usize) -> State {
        saved::state(&self.lexeme(lexeme).record())
    }

    fn events(&mut self, lexeme: usize) -> Events {
        saved::events(self.lexeme(lexeme).events())
    }

    fn stands(&mut self) -> [f32; 12] {
        // SAFETY: a tree has a first object; it stands where a 4x4 says, whose last column is always the same.
        let [x, y, z, at] = unsafe { self.tree.holder(0).0.stands().cast::<[[f32; 4]; 4]>().read_unaligned() };
        let mut stands = [0.0; 12];
        for (out, row) in stands.chunks_exact_mut(3).zip([x, y, z, at]) {
            out.copy_from_slice(&row[..3]);
        }
        stands
    }

    fn node(&mut self, lexeme: usize) -> world::Node {
        let lexeme = self.lexeme(lexeme);
        assert!(lexeme.operands() <= 3, "lexeme_world: more operands than a world can say");
        let node = lexeme.0;
        // SAFETY: a lexeme of a live tree.
        unsafe {
            world::Node {
                time_driver: Small::low(read(node.time_driver_role()).into()),
                weight_driver: Small::low(read(node.weight_driver_role()).into()),
                first: Self::interval(lexeme, 0),
                second: (lexeme.intervals() > 1).then(|| Self::interval(lexeme, 1)),
                leads: lexeme.leads(),
                weight_fade: self.fade(node.weight_blend()),
                speed_fade: self.fade(node.speed_blend()),
                of_second_object: lexeme.object() != self.tree.holder(0).id(),
                group: Optional::low(lexeme.group()),
                weight_group: Optional::low(lexeme.weight_group()),
                // one that is over at its end goes round after a load: the original's way, kept
                stays_at_end: lexeme.playback() == Playback::Stays,
                layer: Small::low(read(node.layer())),
                parts: Parts::of_mask(lexeme.parts()),
                unique_id: Optional::low(Some(lexeme.unique_id()).filter(|&id| id != u8::MAX).map(u32::from)),
                is_heard: lexeme.is_heard(),
                moves_object: lexeme.moves_object(),
                operands: Small::low(lexeme.operands() as u32),
            }
        }
    }

    fn operands_of(&mut self, lexeme: usize) {
        let lexeme = self.lexeme(lexeme);
        self.to_say.extend((0..lexeme.operands()).rev().map(|at| lexeme.operand(at)));
    }

    fn operand(&mut self) -> Operand {
        let operand = self.to_say.pop().expect("lexeme_world: an operand still to be said");
        // SAFETY: an operand of a live tree; its fields are its class's.
        unsafe {
            match read(operand.class()) {
                image::STEADY_SPEED => Operand::Speed {
                    fade: self.fade(operand.own_blend()),
                    speed: read(operand.value()),
                    at: read(operand.at()),
                    since: read(operand.since()),
                },
                image::STEADY_WEIGHT => {
                    Operand::Weight { fade: self.fade(operand.own_blend()), weight: read(operand.value()) }
                }
                class @ (image::CHANGING_WEIGHT | image::CHANGING_SPEED) => {
                    self.to_say.push(operand.to().expect("lexeme_world: what a change goes to"));
                    self.to_say.push(operand.from().expect("lexeme_world: what a change goes from"));
                    let (fade, starts) = (self.fade(operand.blend()), read(operand.starts()));
                    if class == image::CHANGING_WEIGHT {
                        Operand::WeightChange { fade, starts }
                    } else {
                        Operand::SpeedChange { fade, starts }
                    }
                }
                class => panic!("lexeme_world: a world cannot say an operand of class {class:#x}"),
            }
        }
    }

    /// The kept tree goes on from here as the one that is read will.
    fn moved(&mut self, lexeme: usize) -> [f32; 3] {
        let lexeme = self.lexeme(lexeme);
        let (said, left) = saved::moved(lexeme.record().movement);
        // SAFETY: a lexeme's record of the kept tree, which is nobody else's meanwhile.
        unsafe { lay_movement(lexeme.state(), left) };
        said
    }
}

/// All that a record says of how its lexeme has moved its object. Its turns and scales, which nobody reads, are those of a
/// lexeme that has not moved.
///
/// # Safety
/// The record is one of a live tree, or of one that is being laid out, ours to change on its thread.
unsafe fn lay_movement(state: raw::AnimationState, movement: Movement) {
    let (last, place) = match movement {
        Movement::From(place) => ([0.0; 3], place),
        Movement::Gathered { last, sum } => (last.to_array(), sum),
    };
    // SAFETY: the caller's.
    unsafe {
        write_floats(state.last_rotation(), NOTHING_TURNED);
        write_floats(state.last(), last);
        write_floats(state.last_scale(), NOTHING_SCALED);
        write_floats(state.rotation(), NOTHING_TURNED);
        write_floats(state.gathered(), place.to_array());
        write_floats(state.scale(), NOTHING_SCALED);
    }
}

/// A record holds no clip.
///
/// # Safety
/// The record is ours, and what it says it holds is another's.
unsafe fn pin_nothing(state: raw::AnimationState) {
    // SAFETY: the caller's.
    unsafe {
        let pinned = state.pinned();
        pinned.set_resource(None);
        pinned.set_bytes(core::ptr::null_mut());
        pinned.count().write(0);
    }
}

/// A kept tree goes into a world, behind what is in it already (0x395CA0). A player without one says nothing.
pub fn save(ctx: &Context<'_>) {
    use site::lexeme_world_save as at;
    // SAFETY: at serialize_state_and_compress' start: the world's writer and what a world has of a player, on its thread.
    let (writer, tree) = unsafe {
        let arguments = at::arguments(ctx).expect("lexeme_world: the arguments");
        (at::writer(ctx).expect("lexeme_world: a writer"), arguments.kept().expect("lexeme_world: who has a tree").tree())
    };
    let Some(tree) = tree else { return };
    let mut bytes = [0; world::MAX_BYTES];
    // SAFETY: the kept tree lives as long as who has it, and is nobody else's meanwhile.
    let mut saving = unsafe {
        let fades = tree.blends().expect("lexeme_world: a tree's blends");
        Saving { tree: Tree::of(ctx, tree), lengths: lengths(ctx), fades, to_say: Vec::new() }
    };
    let count = world::write(&mut saving, &mut bytes)
        .unwrap_or_else(|fault| panic!("lexeme_world: a tree that no world can say: {fault:?}"));
    // SAFETY: a live writer, which takes a copy.
    unsafe { raw::engine_append_packet_bytes(Some(writer), bytes.as_ptr(), count as u32) };
}

// ---------------------------------------------------------------------------------------------- a world into a tree

/// The room a tree is laid out in, one thing behind the other.
struct Room {
    at: u32,
    end: u32,
}

impl Room {
    fn take(&mut self, bytes: usize) -> u32 {
        let at = self.at;
        assert!(bytes as u32 <= self.end - at, "lexeme_world: room for a tree");
        self.at += bytes as u32;
        at
    }
}

/// What a world has said of a lexeme.
#[derive(Clone, Copy, Default)]
struct Lexemes {
    state: State,
    events: Events,
    node: world::Node,
}

/// Where the next operand's address goes.
enum Place {
    Of(raw::AnimationOperandSlot),
    From(raw::AnimationOperand),
    To(raw::AnimationOperand),
}

impl Place {
    /// # Safety
    /// What it is a place in is laid out, and the operand is one of the same tree.
    unsafe fn fill(self, operand: raw::AnimationOperand) {
        // SAFETY: the caller's.
        unsafe {
            match self {
                Self::Of(slot) => slot.set_operand(Some(operand)),
                Self::From(change) => change.set_from(Some(operand)),
                Self::To(change) => change.set_to(Some(operand)),
            }
        }
    }
}

/// A tree that is laid out as a world says it, each thing where the game has it: the tree, its blends, its records, their
/// queue, its objects, and then of each lexeme its intervals, itself and its operands.
struct Loading<'t> {
    room: Room,
    block: u32,
    tree: Tree<'t>,
    lengths: Lengths,
    fade_at: [Option<raw::AnimationBlend>; 4],
    said: Vec<Lexemes>,
    places: Vec<Place>,
    last: Option<Node<'t>>,
}

impl<'t> Loading<'t> {
    /// # Safety
    /// `bytes` of memory from `at` are the caller's, for as long as the tree lives, and nothing is in them.
    unsafe fn new(ctx: &'t Context<'_>, at: u32, bytes: u32) -> Self {
        let mut room = Room { at, end: at + bytes };
        let block = room.take(TREE_AT as usize);
        let tree = room.take(raw::NAryTree::SIZE);
        // SAFETY: the caller's room, just taken.
        unsafe {
            let tree = raw::NAryTree::at_address(tree).expect("lexeme_world: room for a tree");
            tree.allocation().write(IN_USE);
            Self {
                room,
                block,
                tree: Tree::of(ctx, tree),
                lengths: lengths(ctx),
                fade_at: [None; 4],
                said: Vec::new(),
                places: Vec::new(),
                last: None,
            }
        }
    }

    fn blend(&self, fade: Fade) -> Option<raw::AnimationBlend> {
        self.fade_at[fade as usize]
    }

    fn record(&self, at: usize) -> raw::AnimationState {
        assert!(at < self.said.len());
        // SAFETY: as many records are laid out side by side.
        unsafe { self.tree.tree.animations().expect("lexeme_world: the records").at(at) }
    }

    fn lay_intervals(&mut self, node: &world::Node) -> (Option<raw::AnimationInterval>, u32) {
        let count = 1 + u32::from(node.second.is_some());
        let first = self.room.take(count as usize * raw::AnimationInterval::SIZE);
        // SAFETY: the room for them, just taken.
        unsafe {
            let first = raw::AnimationInterval::at_address(first);
            for (at, said) in node.intervals().enumerate() {
                let interval = first.expect("lexeme_world: room for intervals").at(at);
                interval.set_clip(None);
                interval.set_held(None);
                interval.id().write(said.clip.get());
                // which of its clip's intervals it is, until the clip is there to say where that starts (`bind`)
                interval.start().write(f32::from_bits(said.nth.get()));
                interval.length().write(f32::MAX);
            }
            (first, count)
        }
    }

    /// The first of the lexemes before that has the weight group of this one, which has its weight then (0x3A92F3). The
    /// lexemes come by their groups, the lowest first and those of none last.
    fn weight_driver(&self, group: Option<u32>) -> Option<Node<'t>> {
        let group = group?;
        self.last.filter(|last| last.weight_group().is_none_or(|before| before >= group))?;
        self.tree.lexemes().find(|lexeme| lexeme.weight_group() == Some(group))
    }

    /// All its lexemes know each other, and what comes to them stands in its order in time.
    fn finish(mut self) -> raw::NAryTree {
        let now = self.tree.time();
        for (at, lexeme) in self.tree.lexemes().enumerate() {
            let Lexemes { state: said, events, .. } = self.said[at];
            let state = lexeme.state();
            // SAFETY: its record, laid out before.
            unsafe {
                if said.stays {
                    lexeme.0.set_driver(None);
                }
                lexeme.0.leaves().write(saved::leaves(lexeme, now).into());
                state.set_clip_event_node(None);
                state.clip_event().time().write(GameTime::NEVER.0);
                state.clip_event().what().write(0);
            }
            lexeme.set_events(saved::events_of(events));
        }
        self.tree.sort_in_time();
        let in_time = successors(self.tree.first_in_time(), |lexeme| lexeme.next_in_time());
        // SAFETY: two lexemes of this tree.
        saved::in_step(in_time, |lexeme, first| unsafe { lexeme.0.set_driver(Some(first.0)) });
        let tree = self.tree.tree;
        // SAFETY: the block is laid out whole.
        unsafe {
            tree.block_size().write(self.room.at - self.block);
            tree.references().write(1);
        }
        tree
    }
}

impl Parted for Loading<'_> {
    fn set_head(&mut self, head: Head) {
        let (lexemes, objects) = (head.lexemes.get() as usize, head.objects());
        self.said = Vec::with_capacity(lexemes);
        self.said.resize(lexemes, Lexemes::default());
        let tree = self.tree.tree;
        let slots = self.room.take(head.fades.count() * raw::AnimationBlendSlot::SIZE);
        // SAFETY: each thing's room is just taken, and nobody knows of the tree yet.
        unsafe {
            for (at, fade) in head.fades.iter().enumerate() {
                let seconds = self.lengths.seconds(fade);
                let blend = raw::AnimationBlend::at_address(self.room.take(fade.room()));
                let laid = blend.expect("lexeme_world: room for a blend");
                laid.class().write(if seconds.is_some() { image::BLEND_EVEN } else { image::BLEND_AT_ONCE });
                if let Some(seconds) = seconds {
                    laid.seconds().write(seconds);
                }
                raw::AnimationBlendSlot::at_address(slots).expect("lexeme_world: room for blends").at(at).set_blend(blend);
                self.fade_at[fade as usize] = blend;
            }
            tree.interpolators().write(slots);
            tree.set_first_animation(None);
            tree.set_first_in_time(None);
            tree.set_object_order(None);
            tree.set_animations(raw::AnimationState::at_address(self.room.take(lexemes * raw::AnimationState::SIZE)));
            tree.set_queue(raw::AnimationStateSlot::at_address(self.room.take(lexemes * raw::AnimationStateSlot::SIZE)));
            tree.set_objects(raw::AnimatedObjectHolder::at_address(self.room.take(objects * raw::AnimatedObjectHolder::SIZE)));
            tree.animation_count().write(lexemes as u32);
            tree.object_count().write(objects as u32);
            tree.interpolator_count().write(head.fades.count() as u32);
            tree.actual_time().write(head.clock);
            tree.logging().write(0);
            for at in 0..lexemes {
                tree.queue().expect("lexeme_world: a queue").at(at).set_state(Some(self.record(at)));
            }
            for at in 0..objects {
                let holder = self.tree.holder(at);
                holder.0.object().write(0);
                holder.0.role().write(at as u8);
                holder.0.is_moved().write(0);
                holder.set(Matrix::IDENTITY);
            }
        }
    }

    fn set_state(&mut self, lexeme: usize, state: State) {
        self.said[lexeme].state = state;
    }

    fn set_events(&mut self, lexeme: usize, events: Events) {
        self.said[lexeme].events = events;
    }

    fn set_stands(&mut self, stands: [f32; 12]) {
        let mut rows = [[0.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]];
        for (row, said) in rows.iter_mut().zip(stands.chunks_exact(3)) {
            row[..3].copy_from_slice(said);
        }
        self.tree.holder(0).set(Matrix(rows));
    }

    fn set_node(&mut self, lexeme: usize, node: world::Node) {
        self.said[lexeme].node = node;
    }

    fn operands_of(&mut self, lexeme: usize) {
        let node = self.said[lexeme].node;
        let (intervals, interval_count) = self.lay_intervals(&node);
        let laid = self.room.take(raw::AnimationNode::SIZE);
        let operands = node.operands.get();
        self.room.take(operands as usize * raw::AnimationOperandSlot::SIZE);
        let weight_group = node.weight_group.get();
        let driver = self.weight_driver(weight_group);
        let record = self.record(lexeme);
        // SAFETY: the room for the lexeme with its operands' places, just taken; its record is laid out.
        unsafe {
            let laid = raw::AnimationNode::at_address(laid).expect("lexeme_world: room for a lexeme");
            laid.class().write(image::LEXEME);
            laid.operand_count().write(operands);
            laid.time_driver_object().write(0);
            laid.time_driver_method().write(0);
            laid.weight_driver_object().write(0);
            laid.weight_driver_method().write(0);
            laid.set_intervals(intervals);
            // one that follows says so before it is known whom: so it comes behind who leads as they are put in order
            laid.set_driver((!node.leads).then_some(laid));
            laid.set_weight_driver(driver.map(|driver| driver.0));
            laid.set_state(Some(record));
            let blends = driver.map(|driver| (driver.0.weight_blend(), driver.0.speed_blend()));
            let (weight, speed) = blends.unwrap_or((self.blend(node.weight_fade), self.blend(node.speed_fade)));
            laid.set_weight_blend(weight);
            laid.set_speed_blend(speed);
            laid.animated_object().write(0);
            laid.set_next_animation(None);
            laid.set_next_in_time(None);
            laid.user_data().write(u32::MAX);
            laid.group().write(node.group.get().map_or(-1, |group| group as i32));
            laid.weight_group().write(weight_group.unwrap_or(u32::MAX));
            laid.interval_count().write(interval_count);
            laid.repeats_from().write(0);
            laid.playback().write(node.stays_at_end.into());
            laid.layer().write(node.layer.get());
            laid.parts().write(node.parts.mask());
            laid.unique_id().write(node.unique_id.get().map_or(u8::MAX, |id| id as u8));
            laid.object_role().write(node.of_second_object.into());
            laid.time_driver_role().write(node.time_driver.get() as u8);
            laid.weight_driver_role().write(node.weight_driver.get() as u8);
            laid.leaves().write(0);
            laid.overrides().write(0);
            laid.forwards().write(1);
            laid.is_heard().write(node.is_heard.into());
            laid.moves_object().write(node.moves_object.into());
            laid.leads().write(node.leads.into());
            record.set_node(Some(laid));
            match self.last.replace(Node(laid, PhantomData)) {
                None => self.tree.tree.set_first_animation(Some(laid)),
                Some(last) => last.0.set_next_animation(Some(laid)),
            }
            self.places.extend((0..operands as usize).rev().map(|at| Place::Of(laid.operands().at(at))));
        }
    }

    fn set_operand(&mut self, said: Operand) {
        let laid = self.room.take(said.room());
        let place = self.places.pop().expect("lexeme_world: a place for an operand");
        // SAFETY: the operand's room, just taken; its place is in a lexeme or a change of this tree.
        unsafe {
            let laid = raw::AnimationOperand::at_address(laid).expect("lexeme_world: room for an operand");
            place.fill(laid);
            match said {
                Operand::Speed { fade, speed, at, since } => {
                    laid.class().write(image::STEADY_SPEED);
                    laid.set_own_blend(self.blend(fade));
                    laid.value().write(speed);
                    laid.at().write(at);
                    laid.since().write(since);
                }
                Operand::Weight { fade, weight } => {
                    laid.class().write(image::STEADY_WEIGHT);
                    laid.set_own_blend(self.blend(fade));
                    laid.value().write(weight);
                }
                Operand::WeightChange { fade, starts } | Operand::SpeedChange { fade, starts } => {
                    let of_speed = said.is_of_speed();
                    laid.class().write(if of_speed { image::CHANGING_SPEED } else { image::CHANGING_WEIGHT });
                    laid.set_blend(self.blend(fade));
                    laid.starts().write(starts);
                    self.places.extend([Place::To(laid), Place::From(laid)]);
                }
            }
        }
    }

    fn set_moved(&mut self, lexeme: usize, moved: [f32; 3]) {
        let Lexemes { state: said, events, .. } = self.said[lexeme];
        let record = saved::record_of(said, events.weights.is_some(), moved);
        let state = self.record(lexeme);
        // SAFETY: a record that is being laid out, whose lexeme is.
        unsafe {
            lay_movement(state, record.movement);
            pin_nothing(state);
            Node(state.node().expect("lexeme_world: a record's lexeme"), PhantomData).set_record(record);
        }
    }
}

/// A world's bytes become a tree in the room the caller has for it, which is the caller's (0x395D00).
pub fn load(ctx: &mut Context<'_>) {
    use site::lexeme_world_load as at;
    // SAFETY: at deserialize_compressed_state's start: the world's reader, the caller's room and who is to have the tree.
    let (reader, room, kept) = unsafe {
        let arguments = at::arguments(ctx).expect("lexeme_world: the arguments");
        let room = arguments.room().expect("lexeme_world: room for a tree");
        (at::reader(ctx).expect("lexeme_world: a reader"), room, at::kept(ctx).expect("lexeme_world: who has the tree"))
    };
    // SAFETY: a reader {first, next, how many from the first} of bytes that stay while it reads.
    let bytes = unsafe {
        let next = reader.cursor() as usize - reader.begin() as usize;
        let left = (read(reader.size()) as usize).checked_sub(next).expect("lexeme_world: a reader within its bytes");
        core::slice::from_raw_parts(reader.cursor().cast_const(), left)
    };
    // SAFETY: the caller's room, which holds no tree now (0x33FEF9 let go of it).
    let mut loading = unsafe { Loading::new(ctx, read(room.cursor()), read(room.left())) };
    // Every world is checked before it is loaded (patch 87), and with it this tree, by the same walk.
    let count = world::read(bytes, &mut loading)
        .unwrap_or_else(|fault| panic!("lexeme_world: a tree that was not checked: {fault:?}"));
    let tree = loading.finish();
    // SAFETY: as above; the reader goes on behind the tree.
    unsafe {
        reader.set_cursor(reader.cursor().add(count));
        kept.set_tree(Some(tree));
    }
    ctx.set_reg(Reg::Eax, kept.address());
}

// ---------------------------------------------------------------------------------------------- the past a game keeps

/// What a tree is made of, each of which another in its block may lead to.
trait Laid: Sized {
    fn address(self) -> u32;
    /// # Safety
    /// There is one at that address.
    unsafe fn at_address(address: u32) -> Option<Self>;
}

macro_rules! laid {
    ($($of:ident),+) => {$(
        impl Laid for raw::$of {
            fn address(self) -> u32 {
                raw::$of::address(self)
            }

            unsafe fn at_address(address: u32) -> Option<Self> {
                // SAFETY: the caller's.
                unsafe { raw::$of::at_address(address) }
            }
        }
    )+};
}

laid!(
    AnimationNode,
    AnimationState,
    AnimationStateSlot,
    AnimatedObjectHolder,
    AnimationBlendSlot,
    AnimationBlend,
    AnimationInterval,
    AnimationOperand
);

/// A block that is the copy of another: what an address in that one is in this.
#[derive(Clone, Copy)]
struct Copied {
    by: u32,
}

impl Copied {
    /// # Safety
    /// `was` is something of the first block, all of which has been copied.
    unsafe fn of<T: Laid>(self, was: Option<T>) -> Option<T> {
        // SAFETY: the caller's: the copy has the same as far into it.
        was.and_then(|was| unsafe { T::at_address(was.address().wrapping_add(self.by)) })
    }

    /// Everything in the copy of a tree leads to the copy's own things (0x3A6B70). It has its clips for itself.
    ///
    /// # Safety
    /// `tree` is such a copy, as it was copied, and ours.
    unsafe fn lead(self, tree: raw::NAryTree) {
        // SAFETY: the caller's. Each address is made the copy's before it is followed.
        unsafe {
            tree.set_first_animation(self.of(tree.first_animation()));
            tree.set_first_in_time(self.of(tree.first_in_time()));
            tree.set_blends(self.of(tree.blends()));
            tree.set_animations(self.of(tree.animations()));
            tree.set_queue(self.of(tree.queue()));
            tree.set_objects(self.of(tree.objects()));
            tree.set_object_order(None);
            for at in 0..read(tree.interpolator_count()) as usize {
                let slot = tree.blends().expect("lexeme_world: a tree's blends").at(at);
                slot.set_blend(self.of(slot.blend()));
            }
            for at in 0..read(tree.animation_count()) as usize {
                let slot = tree.queue().expect("lexeme_world: a tree's queue").at(at);
                slot.set_state(self.of(slot.state()));
            }
            let mut next = tree.first_animation();
            while let Some(node) = next {
                self.lead_lexeme(node);
                next = node.next_animation();
            }
        }
    }

    /// # Safety
    /// As `lead`'s, for one of its lexemes.
    unsafe fn lead_lexeme(self, node: raw::AnimationNode) {
        // SAFETY: the caller's.
        unsafe {
            node.set_intervals(self.of(node.intervals()));
            node.set_driver(self.of(node.driver()));
            node.set_weight_driver(self.of(node.weight_driver()));
            node.set_state(self.of(node.state()));
            node.set_weight_blend(self.of(node.weight_blend()));
            node.set_speed_blend(self.of(node.speed_blend()));
            node.set_next_animation(self.of(node.next_animation()));
            node.set_next_in_time(self.of(node.next_in_time()));
            for at in 0..read(node.interval_count()) as usize {
                let interval = node.intervals().expect("lexeme_world: a lexeme's intervals").at(at);
                if let Some(clip) = interval.clip() {
                    PinnedClip::keep(clip);
                }
                interval.set_held(None);
            }
            let state = node.state().expect("lexeme_world: a lexeme's record");
            pin_nothing(state);
            state.set_clip_event_node(self.of(state.clip_event_node()));
            state.set_weight_event_node(self.of(state.weight_event_node()));
            state.set_node(self.of(state.node()));
            for at in 0..read(node.operand_count()) as usize {
                let slot = node.operands().at(at);
                slot.set_operand(self.of(slot.operand()));
                self.lead_operand(slot.operand().expect("lexeme_world: an operand"));
            }
        }
    }

    /// # Safety
    /// As `lead`'s, for a speed or a weight of it.
    unsafe fn lead_operand(self, operand: raw::AnimationOperand) {
        // SAFETY: the caller's; its fields are its class's.
        unsafe {
            match read(operand.class()) {
                image::STEADY_SPEED | image::STEADY_WEIGHT => operand.set_own_blend(self.of(operand.own_blend())),
                image::CHANGING_SPEED | image::CHANGING_WEIGHT => {
                    operand.set_from(self.of(operand.from()));
                    operand.set_to(self.of(operand.to()));
                    operand.set_blend(self.of(operand.blend()));
                    self.lead_operand(operand.from().expect("lexeme_world: what a change goes from"));
                    self.lead_operand(operand.to().expect("lexeme_world: what a change goes to"));
                }
                image::WEIGHTS_ADDED | image::WEIGHTS_SUBTRACTED | image::WEIGHTS_MULTIPLIED => {
                    for at in 0..read(operand.joined_count()) as usize {
                        let slot = operand.joined().at(at);
                        slot.set_operand(self.of(slot.operand()));
                        self.lead_operand(slot.operand().expect("lexeme_world: a joined weight"));
                    }
                }
                class => panic!("lexeme_world: an operand of class {class:#x}"),
            }
        }
    }
}

/// How many bytes a tree's whole block takes.
///
/// # Safety
/// The tree is alive.
unsafe fn block_size(tree: raw::NAryTree) -> u32 {
    // SAFETY: the caller's.
    unsafe { read(tree.block_size()) }
}

/// A tree copied to `to`, its times moved on by `shift`, with one who has it (0x3A6D20).
///
/// # Safety
/// The tree is alive, and its block's size of memory from `to` on is the caller's.
unsafe fn copy_to(ctx: &Context<'_>, tree: raw::NAryTree, to: u32, shift: u32) -> raw::NAryTree {
    let from = tree.address() - TREE_AT;
    // SAFETY: the caller's: two blocks that have nothing in common.
    unsafe {
        let bytes = block_size(tree) as usize;
        (to as usize as *mut u8).copy_from_nonoverlapping(from as usize as *const u8, bytes);
        let copy = raw::NAryTree::at_address(to + TREE_AT).expect("lexeme_world: a tree's copy");
        Copied { by: to.wrapping_sub(from) }.lead(copy);
        let mut tree = Tree::of(ctx, copy);
        tree.set_time(tree.time().after(shift));
        for lexeme in tree.lexemes() {
            lexeme.shift(shift);
        }
        copy.references().write(1);
        copy
    }
}

/// A copy of the tree of a player's clips as it is now, its times counting from [`CLOCK`] (0x395AF0).
pub fn copy(ctx: &mut Context<'_>) {
    use site::lexeme_world_copy as at;
    // SAFETY: at history_tree's start: a live player, the memory that a world has for the copy and who is to have it.
    let (player, memory, kept) = unsafe {
        let arguments = at::arguments(ctx).expect("lexeme_world: the arguments");
        let context = at::context(ctx).expect("lexeme_world: where a copy goes");
        (
            at::player(ctx).expect("lexeme_world: a player"),
            context.memory().expect("lexeme_world: memory for a copy"),
            arguments.copy().expect("lexeme_world: who has the copy"),
        )
    };
    // SAFETY: as above; the memory does not grow, for its owner gave it nothing to grow by (0x2DB1F8).
    unsafe {
        let tree = player.tree().map(|tree| {
            let (used, bytes) = (read(memory.size()), block_size(tree));
            assert!(bytes <= read(memory.capacity()) - used, "lexeme_world: room for a tree's copy");
            memory.size().write(used + bytes);
            let to = memory.begin() as usize as u32 + used;
            copy_to(ctx, tree, to, CLOCK.elapsed(GameTime(read(tree.actual_time()))))
        });
        kept.set_tree(tree);
    }
    ctx.set_reg(Reg::Eax, kept.address());
}

/// A player's clips are again as a world has them, at the time of that world: a copy of its tree in the room the player's
/// own is not in (0x395B50).
pub fn restore(ctx: &Context<'_>) {
    use site::lexeme_world_restore as at;
    // SAFETY: at deserialize_state's start: a live player on its thread, and a kept tree.
    let (player, kept, now) = unsafe {
        let arguments = at::arguments(ctx).expect("lexeme_world: the arguments");
        let kept = arguments.kept().expect("lexeme_world: who has a tree").tree();
        (at::player(ctx).expect("lexeme_world: a player"), kept, GameTime(read(arguments.now())))
    };
    // SAFETY: as above. Nothing leads to the player's old tree once it is let go; the two rooms are the player's own.
    unsafe {
        drop(Held::detach(ctx, player));
        let (first, second) = (player.first_room(), player.second_room());
        let to = if player.tree_at() == first { second } else { first };
        player.set_tree_at(to);
        let Some(kept) = kept else { return };
        assert!(block_size(kept) as usize <= TREE_ROOM, "lexeme_world: room for a player's tree");
        let tree = copy_to(ctx, kept, to as usize as u32, now.elapsed(CLOCK));
        player.set_tree(Some(tree));
        tree.set_object_order(Some(player.object_order()));
        order::sort(&mut Tree::of(ctx, tree).queue());
    }
}

// ---------------------------------------------------------------------------------------------- whose a tree is

/// Asks a player who somebody is.
///
/// # Safety
/// The functor is one of a live player, bound since the player was made (0x395480).
unsafe fn invoker(of: raw::EventFunctor) -> NonNull<c_void> {
    // SAFETY: the caller's: its table has a manager and an invoker; the lowest bit says how it is copied (0x3957DE).
    unsafe {
        let table = (read(of.manager()) & !1) as usize as *const [Option<NonNull<c_void>>; 2];
        assert!(!table.is_null(), "lexeme_world: a player who knows whose a tree is");
        (*table)[1].expect("lexeme_world: an invoker")
    }
}

/// The object of a role: the player, or what is in their hands.
///
/// # Safety
/// The player is alive.
unsafe fn object(player: raw::EventChannels, role: u8) -> u32 {
    // SAFETY: the caller's.
    unsafe {
        let of = player.object_of_role();
        raw::engine_role_object(invoker(of), of.payload().cast(), role.into())
    }
}

/// The driver of a role: an object and its method, none for a role that is none's.
///
/// # Safety
/// The functor is one of a live player's.
unsafe fn driver(of: raw::EventFunctor, role: u8) -> Option<(u32, u32)> {
    let mut made = raw::DriverFunctorStorage::zeroed();
    // SAFETY: the caller's; the answer goes to room of ours.
    unsafe {
        (role != NO_DRIVER).then(|| {
            let driver = raw::engine_role_driver(invoker(of), Some(made.handle()), of.payload().cast(), role.into());
            let driver = driver.expect("lexeme_world: a role's driver");
            (read(driver.object()), read(driver.method()))
        })
    }
}

/// An interval has its clip again, by the clip's number, and with it where it starts and how long it is (0x3958D0).
///
/// # Safety
/// The interval is one of a tree that a world brought, and the player whose tree that is lives.
unsafe fn bind_interval(player: raw::EventChannels, interval: raw::AnimationInterval) {
    // SAFETY: the caller's; what it held before is let go once.
    unsafe {
        let nth = read(interval.start()).to_bits();
        let resources = interval.resources();
        raw::engine_managed_release(resources.add(1).cast());
        raw::engine_managed_release(resources.cast());
        let mut made = None::<raw::ManagedResource>;
        raw::engine_resolve_clip(Some(player.clip_of_id()), (&raw mut made).cast(), read(interval.id()));
        let clip = made.expect("lexeme_world: the clip of its number");
        let animation::lexeme::Interval { start, length } = Clip::new(PinnedClip::from_clip(clip).as_ref()).interval(nth);
        // the clip came with a reference, which is the interval's now
        interval.set_clip(Some(clip));
        interval.set_held(None);
        interval.start().write(start);
        interval.length().write(length);
    }
}

/// A tree that a world brought finds the player it is of again, what they hold, and its clips (0x395690).
pub fn bind(ctx: &Context<'_>) {
    use site::lexeme_world_bind as at;
    // SAFETY: at resolve_links' start: a live player with their new tree, on their thread.
    let (tree, player) = unsafe {
        let arguments = at::arguments(ctx).expect("lexeme_world: the arguments");
        (at::kept(ctx).expect("lexeme_world: who has a tree").tree(), arguments.player().expect("lexeme_world: a player"))
    };
    // SAFETY: as above.
    let Some(tree) = tree.map(|tree| unsafe { Tree::of(ctx, tree) }) else { return };
    for holder in tree.objects() {
        // SAFETY: an object of a live tree.
        unsafe { holder.0.object().write(object(player, read(holder.0.role()))) };
    }
    for lexeme in tree.lexemes() {
        let node = lexeme.0;
        // SAFETY: a lexeme of a live tree, ours to change on its thread.
        unsafe {
            node.animated_object().write(object(player, read(node.object_role())));
            if let Some((object, method)) = driver(player.time_drivers(), read(node.time_driver_role())) {
                node.time_driver_object().write(object);
                node.time_driver_method().write(method);
            }
            if let Some((object, method)) = driver(player.weight_drivers(), read(node.weight_driver_role())) {
                node.weight_driver_object().write(object);
                node.weight_driver_method().write(method);
            }
            for at in 0..lexeme.intervals() {
                bind_interval(player, lexeme.raw_interval(at));
            }
        }
        saved::bound(lexeme);
    }
}
