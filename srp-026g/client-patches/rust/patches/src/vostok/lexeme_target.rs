//! A player is given another mix (patch 566): the tree that plays and that of the mix become a new one in the player's
//! other block of memory, by the rules of `animation::transition`, and the player goes over to it.

use alloc::vec::Vec;
use core::marker::PhantomData;
use core::mem::ManuallyDrop;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::blend::{Blend, Change};
use animation::events::Happens;
use animation::order;
use animation::speed::Steady;
use animation::transition::{Begins, Goal, Mix, Mixed, NewLexeme, Of, Room, Start, Starting, Transition, by_weight};
use animation::tree::{self, Moment, Object as _, ObjectId, Tree as _};
use animation::weight::{self, Join};
use engine_math::GameTime;

use super::player::{Dispatch, Held};
use super::{Context, Holder, Node, Parts, Rank, Reg, SpeedNode, Tree, WeightNode, image, kind_of_blend, listeners, raw, read, site};
use crate::raw::TreeBlock;

/// What a block's first word says while its tree lives.
const LIVE: u32 = 0xB19B_00B5;
/// A copy of a tree takes this many bytes more than the tree.
const TO_SPARE: usize = 0x7C;
/// Everything before a tree's blends: its block's two words, and its own.
const HEAD: usize = 0x3C;
const SLOT: usize = raw::AnimationOperandSlot::SIZE;
const STEADY_WEIGHT: usize = 0xC;
const STEADY_SPEED: usize = 0x14;
const CHANGE: usize = 0x14;
const JOINED: usize = 8;

fn blend_bytes(blend: Blend) -> usize {
    match blend {
        Blend::Instant => 4,
        Blend::Linear { .. } => 8,
        Blend::Soft { .. } => 0xC,
    }
}

fn goal(operand: raw::AnimationOperand) -> Blend {
    // SAFETY: a steady operand of a live tree. One that was made for a blend its tree has not has none, and means one at once.
    unsafe { operand.goal().map_or(Blend::Instant, |blend| kind_of_blend(blend)) }
}

impl Goal for SpeedNode<'_> {
    fn blend(self) -> Blend {
        goal(self.0)
    }
}

impl Goal for WeightNode<'_> {
    fn blend(self) -> Blend {
        goal(self.0)
    }
}

impl Mixed for Node<'_> {
    fn comes(self) -> Blend {
        // SAFETY: a lexeme of a live tree has both its blends.
        unsafe { kind_of_blend(self.0.comes().expect("lexeme target: a lexeme's blend in")) }
    }

    fn goes(self) -> Blend {
        // SAFETY: as `comes`'.
        unsafe { kind_of_blend(self.0.goes().expect("lexeme target: a lexeme's blend out")) }
    }

    fn forwards(self) -> bool {
        // SAFETY: a lexeme of a live tree.
        unsafe { read(self.0.forwards()) != 0 }
    }
}

impl Mix for Tree<'_> {
    fn blends(&self) -> impl Iterator<Item = Blend> {
        // SAFETY: a live tree has this many of them side by side.
        let (first, count) = unsafe { (self.tree.blends(), read(self.tree.interpolator_count()) as usize) };
        (0..count).map(move |at| {
            // SAFETY: as above; each is one of the tree's.
            unsafe { kind_of_blend(first.and_then(|first| first.at(at).blend()).expect("lexeme target: a tree's blend")) }
        })
    }
}

/// How much a new tree takes.
struct Counted<'t> {
    lexemes: usize,
    objects: Vec<ObjectId>,
    /// Without what each lexeme has of its own in the tree's head.
    bytes: usize,
    of: PhantomData<Node<'t>>,
}

impl Counted<'_> {
    fn new(blends: &[Blend]) -> Self {
        let bytes = blends.iter().map(|&blend| raw::AnimationBlendSlot::SIZE + blend_bytes(blend)).sum();
        Self { lexemes: 0, objects: Vec::with_capacity(4), bytes, of: PhantomData }
    }

    fn bytes(&self) -> usize {
        let each = raw::AnimationState::SIZE + raw::AnimationStateSlot::SIZE;
        HEAD + self.bytes + self.lexemes * each + self.objects.len() * raw::AnimatedObjectHolder::SIZE
    }
}

impl<'t> Room for Counted<'t> {
    type Lexeme = Node<'t>;
    type New = ();
    type Operand = ();

    fn lexeme(&mut self, NewLexeme { of, operands, .. }: NewLexeme<Node<'t>, ()>) {
        use animation::order::Identity as _;
        self.lexemes += 1;
        self.bytes += of.intervals() as usize * raw::AnimationInterval::SIZE + raw::AnimationNode::SIZE + operands * SLOT;
        if !self.objects.contains(&of.object()) {
            self.objects.push(of.object());
        }
    }

    fn set_operand(&mut self, (): (), _: usize, (): ()) {}

    fn sort_weights(&mut self, (): ()) {}

    fn start(&mut self, (): (), _: Start<Node<'t>>) {}

    fn speed(&mut self, _: Steady, _: Blend) {
        self.bytes += STEADY_SPEED;
    }

    fn weight(&mut self, _: f32, _: Blend) {
        self.bytes += STEADY_WEIGHT;
    }

    fn change(&mut self) {
        self.bytes += CHANGE;
    }

    fn set_change(&mut self, (): (), _: Of, _: Change<()>) {}

    fn joined(&mut self, _: Join, count: usize) {
        self.bytes += JOINED + count * SLOT;
    }

    fn set_joined(&mut self, (): (), _: usize, (): ()) {}
}

/// Who says where an object stands that no clip has moved yet.
#[derive(Clone, Copy)]
struct Places(raw::EventFunctor);

impl Places {
    /// # Safety
    /// The object is one of a live tree, on the player's thread, and the holder is ours to change.
    unsafe fn put(self, holder: raw::AnimatedObjectHolder) {
        // SAFETY: the caller's; the functor writes sixteen floats.
        unsafe { raw::engine_object_place(Some(self.0), holder.stands(), read(holder.object())) };
    }
}

/// The room of a new tree that is left.
struct Left {
    next: raw::TreeWord,
    bytes: usize,
}

impl Left {
    fn take(&mut self, bytes: usize) -> raw::TreeWord {
        assert!(bytes <= self.bytes && bytes.is_multiple_of(raw::TreeWord::SIZE), "lexeme target: a tree larger than it was");
        let taken = self.next;
        // SAFETY: as many words are left.
        self.next = unsafe { taken.at(bytes / raw::TreeWord::SIZE) };
        self.bytes -= bytes;
        taken
    }
}

/// A new tree while it is written.
struct Writing<'t> {
    tree: Tree<'t>,
    left: Left,
    blends: Vec<(Blend, raw::AnimationBlend)>,
    first_blend: raw::AnimationBlendSlot,
    records: raw::AnimationState,
    queue: raw::AnimationStateSlot,
    objects: raw::AnimatedObjectHolder,
    lexemes: usize,
    object_count: usize,
    last: Option<Node<'t>>,
    /// Whose objects stand where they do.
    playing: &'t Tree<'t>,
    places: Places,
    now: GameTime,
}

impl<'t> Writing<'t> {
    /// # Safety
    /// The block is the player's, no live tree is in it, and it is ours until the player goes over to it.
    unsafe fn new(
        block: TreeBlock,
        counted: &Counted<'_>,
        blends: &[Blend],
        playing: &'t Tree<'t>,
        places: Places,
        now: GameTime,
    ) -> Self {
        let bytes = counted.bytes();
        assert!(bytes <= TreeBlock::SIZE, "lexeme target: a tree of {bytes:#x} bytes");
        // SAFETY: the caller's; the block is as large as this.
        let (tree, mut left) = unsafe {
            block.live().write(LIVE);
            block.length().write((bytes + TO_SPARE) as u32);
            (block.tree(), Left { next: block.rest(), bytes: bytes - HEAD })
        };
        // SAFETY: room just taken, one after another, for so many of each.
        let (first_blend, blends) = unsafe {
            let first = left.take(blends.len() * raw::AnimationBlendSlot::SIZE).blend_slot();
            let each = blends.iter().enumerate().map(|(at, &blend)| {
                let made = left.take(blend_bytes(blend)).blend();
                match blend {
                    Blend::Instant => made.class().write(image::BLEND_AT_ONCE),
                    Blend::Linear { seconds } => {
                        made.class().write(image::BLEND_EVEN);
                        made.seconds().write(seconds);
                    }
                    Blend::Soft { seconds, edge } => {
                        made.class().write(image::BLEND_SOFT);
                        made.seconds().write(seconds);
                        made.edge().write(edge);
                    }
                }
                first.at(at).set_blend(Some(made));
                (blend, made)
            });
            (first, each.collect())
        };
        // SAFETY: as above. The head has no lexeme until the first is written.
        let (records, queue, objects) = unsafe {
            tree.set_first_animation(None);
            (
                left.take(counted.lexemes * raw::AnimationState::SIZE).state(),
                left.take(counted.lexemes * raw::AnimationStateSlot::SIZE).state_slot(),
                left.take(counted.objects.len() * raw::AnimatedObjectHolder::SIZE).object(),
            )
        };
        Self {
            tree: Tree { tree, thread: PhantomData },
            left,
            blends,
            first_blend,
            records,
            queue,
            objects,
            lexemes: 0,
            object_count: 0,
            last: None,
            playing,
            places,
            now,
        }
    }

    /// The new tree's own; none has it when the original would have left it out too.
    fn blend(&self, blend: Blend) -> Option<raw::AnimationBlend> {
        self.blends.iter().find(|(one, _)| one.order(blend).is_eq()).map(|&(_, made)| made)
    }

    /// The object of a new lexeme, if it is not there yet (0x3A3122).
    fn object(&mut self, of: Node<'t>) {
        use animation::order::Identity as _;
        let id = of.object();
        // SAFETY: the first `object_count` are written.
        let mut there = (0..self.object_count).map(|at| unsafe { read(self.objects.at(at).object()) });
        if there.any(|object| object == id.0) {
            return;
        }
        // SAFETY: there is room for each object of the tree. What nobody reads before it is set stays as it was.
        unsafe {
            let holder = self.objects.at(self.object_count);
            holder.object().write(id.0);
            holder.role().write(read(of.0.object_role()));
            holder.is_moved().write(0);
            match self.playing.objects().find(|object| object.id() == id) {
                Some(before) => holder.stands().copy_from_nonoverlapping(before.0.stands(), 16),
                None => self.places.put(holder),
            }
        }
        self.object_count += 1;
    }

    /// Its objects in the order of their roles, equal ones as they came (0x3A5F0F).
    fn sort_objects(&mut self) {
        for end in 1..self.object_count {
            for at in (1..=end).rev() {
                // SAFETY: two different ones of the written objects.
                unsafe {
                    let (before, after) = (self.objects.at(at - 1), self.objects.at(at));
                    if read(after.role()) >= read(before.role()) {
                        break;
                    }
                    core::ptr::swap_nonoverlapping(before.bytes(), after.bytes(), raw::AnimatedObjectHolder::SIZE);
                }
            }
        }
    }

    /// All its lexemes have started: the tree, which nobody refers to yet.
    ///
    /// # Safety
    /// The order is the player's and outlives the tree.
    unsafe fn finish(mut self, order: raw::EventFunctor) -> raw::NAryTree {
        assert_eq!(self.left.bytes, 0, "lexeme target: a tree smaller than it was");
        self.sort_objects();
        // SAFETY: a tree of ours with all it has written, whose lexemes are linked in both orders.
        unsafe {
            super::construct(Parts {
                tree: self.tree.tree,
                first: self.tree.tree.first_animation(),
                first_in_time: self.tree.tree.first_in_time(),
                interpolators: self.first_blend.address(),
                records: Some(self.records),
                queue: Some(self.queue),
                objects: Some(self.objects),
                count: self.lexemes as u32,
                object_count: self.object_count as u32,
                interpolator_count: self.blends.len() as u32,
                time: self.now,
            });
            self.tree.tree.set_object_order(Some(order));
        }
        order::sort(&mut self.tree.queue());
        self.tree.tree
    }
}

impl<'t> Room for Writing<'t> {
    type Lexeme = Node<'t>;
    type New = Node<'t>;
    type Operand = raw::AnimationOperand;

    fn lexeme(&mut self, new: NewLexeme<Node<'t>, Node<'t>>) -> Node<'t> {
        use animation::order::Identity as _;
        let NewLexeme { of, leader, leaves, leads, operands } = new;
        let count = of.intervals() as usize;
        // SAFETY: room just taken for each. A new interval refers to its clip on its own.
        let intervals = unsafe {
            let intervals = self.left.take(count * raw::AnimationInterval::SIZE).interval();
            for at in 0..count {
                let (from, to) = (of.raw_interval(at as u32), intervals.at(at));
                let clip = from.clip();
                if let Some(clip) = clip {
                    AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
                }
                to.set_clip(clip);
                to.set_held(None);
                to.id().write(read(from.id()));
                to.start().write(read(from.start()));
                to.length().write(read(from.length()));
            }
            intervals
        };
        // SAFETY: room just taken for the lexeme and its operands; the other is one of a live tree.
        let node = unsafe {
            let (from, to) = (of.0, self.left.take(raw::AnimationNode::SIZE + operands * SLOT).node());
            to.class().write(image::ANIMATION_LEXEME);
            to.operand_count().write(operands as u32);
            to.time_driver_object().write(read(from.time_driver_object()));
            to.time_driver_method().write(read(from.time_driver_method()));
            to.weight_driver_object().write(read(from.weight_driver_object()));
            to.weight_driver_method().write(read(from.weight_driver_method()));
            to.set_intervals(Some(intervals));
            to.set_driver(None);
            to.set_weight_driver(leader.map(|leader| leader.0));
            to.set_state(None);
            let (comes, goes, group) = match leader {
                Some(Node(leader, _)) => (leader.comes(), leader.goes(), read(leader.weight_group())),
                None => (self.blend(of.comes()), self.blend(of.goes()), read(from.weight_group())),
            };
            to.set_comes(comes);
            to.set_goes(goes);
            to.animated_object().write(read(from.animated_object()));
            to.set_next_animation(None);
            to.set_next_in_time(None);
            to.user_data().write(read(from.user_data()));
            to.group().write(read(from.group()));
            to.weight_group().write(group);
            to.interval_count().write(count as u32);
            to.repeats_from().write(read(from.repeats_from()));
            to.playback().write(read(from.playback()));
            to.layer().write(read(from.layer()));
            to.parts().write(read(from.parts()));
            to.unique_id().write(read(from.unique_id()));
            to.object_role().write(read(from.object_role()));
            to.time_driver_role().write(read(from.time_driver_role()));
            to.weight_driver_role().write(read(from.weight_driver_role()));
            to.leaves().write(u8::from(leaves));
            to.overrides().write(read(from.overrides()));
            to.forwards().write(read(from.forwards()));
            to.is_heard().write(read(from.is_heard()));
            to.moves_object().write(read(from.moves_object()));
            to.leads().write(u8::from(leads));
            match self.last {
                Some(last) => last.0.set_next_animation(Some(to)),
                None => self.tree.tree.set_first_animation(Some(to)),
            }
            Node(to, PhantomData)
        };
        self.last = Some(node);
        self.object(of);
        node
    }

    fn set_operand(&mut self, lexeme: Node<'t>, at: usize, operand: raw::AnimationOperand) {
        lexeme.set_operand(at, operand);
    }

    /// 0x3A6140, which sorts few by inserting one after another.
    fn sort_weights(&mut self, lexeme: Node<'t>) {
        use animation::lexeme::Lexeme as _;
        for end in 1..lexeme.weights() {
            let weight = lexeme.weight(end);
            let mut at = end;
            while at > 0 && by_weight(weight, lexeme.weight(at - 1)).is_lt() {
                lexeme.set_weight(at, lexeme.weight(at - 1));
                at -= 1;
            }
            lexeme.set_weight(at, weight);
        }
    }

    fn start(&mut self, lexeme: Node<'t>, start: Start<Node<'t>>) {
        let weight = weight::at(lexeme, self.now);
        // SAFETY: there is a record and a place in the queue for each lexeme. What it is to start from is kept in the
        // record until it starts.
        unsafe {
            let state = self.records.at(self.lexemes);
            self.queue.at(self.lexemes).set_state(Some(state));
            lexeme.0.set_state(Some(state));
            let kept = state.start();
            kept.set_from(start.from.map(Node::state));
            kept.interval().write(start.interval);
            kept.seconds().write(start.seconds);
            kept.past().write(start.past);
            kept.weight().write(weight);
            kept.what().write(start.what.0);
        }
        self.lexemes += 1;
    }

    fn speed(&mut self, steady: Steady, blend: Blend) -> raw::AnimationOperand {
        let blend = self.blend(blend);
        // SAFETY: room just taken.
        unsafe {
            let speed = self.left.take(STEADY_SPEED).operand();
            speed.class().write(image::STEADY_SPEED);
            speed.set_goal(blend);
            speed.value().write(steady.speed);
            speed.at().write(steady.at);
            speed.since().write(steady.since.0);
            speed
        }
    }

    fn weight(&mut self, weight: f32, blend: Blend) -> raw::AnimationOperand {
        let blend = self.blend(blend);
        // SAFETY: room just taken.
        unsafe {
            let made = self.left.take(STEADY_WEIGHT).operand();
            made.class().write(image::STEADY_WEIGHT);
            made.set_goal(blend);
            made.value().write(weight);
            made
        }
    }

    fn change(&mut self) -> raw::AnimationOperand {
        // SAFETY: room just taken.
        unsafe { self.left.take(CHANGE).operand() }
    }

    fn set_change(&mut self, change: raw::AnimationOperand, of: Of, is: Change<raw::AnimationOperand>) {
        let blend = self.blend(is.blend);
        // SAFETY: `change`'s room; both ends are of the same tree.
        unsafe {
            change.class().write(match of {
                Of::Speed => image::CHANGING_SPEED,
                Of::Weight => image::CHANGING_WEIGHT,
            });
            change.set_from(Some(is.from));
            change.set_to(Some(is.to));
            change.set_blend(blend);
            change.starts().write(is.starts.0);
        }
    }

    fn joined(&mut self, join: Join, count: usize) -> raw::AnimationOperand {
        // SAFETY: room just taken for it and its slots.
        unsafe {
            let joined = self.left.take(JOINED + count * SLOT).operand();
            joined.class().write(match join {
                Join::Sum => image::WEIGHTS_ADDED,
                Join::Difference => image::WEIGHTS_SUBTRACTED,
                Join::Product => image::WEIGHTS_MULTIPLIED,
            });
            joined.joined_count().write(count as u32);
            joined
        }
    }

    fn set_joined(&mut self, joined: raw::AnimationOperand, at: usize, part: raw::AnimationOperand) {
        use animation::weight::Weight as _;
        WeightNode(joined, PhantomData).set_part(at, WeightNode(part, PhantomData));
    }
}

impl<'t> Starting for Writing<'t> {
    type Tree = Tree<'t>;

    fn tree(&mut self) -> &mut Tree<'t> {
        &mut self.tree
    }

    fn start(&self, lexeme: Node<'t>) -> Start<Node<'t>> {
        // SAFETY: a lexeme that has not started has this in its record.
        unsafe {
            let kept = lexeme.state().start();
            Start {
                from: kept.from().map(|from| Node(from.node().expect("lexeme target: a record's lexeme"), PhantomData)),
                interval: read(kept.interval()),
                seconds: read(kept.seconds()),
                past: read(kept.past()),
                what: Happens(read(kept.what())),
            }
        }
    }

    fn follow(&mut self, lexeme: Node<'t>, leader: Node<'t>) {
        // SAFETY: two lexemes of the new tree.
        unsafe { lexeme.0.set_driver(Some(leader.0)) };
    }

    fn begin(&mut self, lexeme: Node<'t>, begins: Begins) {
        let Begins { interval, seconds, past, stays, what, told } = begins;
        let (state, now) = (lexeme.state(), self.now.0);
        // SAFETY: a lexeme of the new tree with its operands, its clips and who it goes by. It writes the whole record
        // but the lexeme's movement.
        unsafe {
            let weight = read(state.start().weight());
            let (what, stays, told) = (u32::from(what.0), u32::from(stays), u32::from(told));
            raw::engine_lexeme_begin(
                Some(state), Some(lexeme.0), now, what, interval, interval, seconds, past, weight, stays, told,
            );
            let settles = state.weight_event_node().is_some()
                || read(state.weight_event_time()) != GameTime::NEVER.0
                || read(state.weight_event_what()) != 0;
            state.gathers().write(u8::from(settles));
        }
    }

    /// 0x3A2110
    fn move_on_from(&mut self, lexeme: Node<'t>, from: Node<'t>) {
        const MOVEMENT: usize = 0x50;
        let (to, from) = (lexeme.state(), from.state());
        // SAFETY: two records, one of the new tree and one of an old one. The new one has just begun and holds no clip.
        unsafe {
            to.bytes().copy_from_nonoverlapping(from.bytes(), MOVEMENT);
            if let Some(clip) = from.pinned().resource() {
                AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
                raw::engine_pin_resource(Some(to.pinned()), Some(clip));
            }
        }
    }
}

/// The mix a player is given, read.
struct Converter(raw::MixConverterStorage);

impl Converter {
    /// # Safety
    /// The player is alive on its thread, and the mix is an expression that outlives the converter.
    unsafe fn new(player: raw::EventChannels, mix: u32) -> Self {
        let mut converter = Self(raw::MixConverterStorage::zeroed());
        // SAFETY: the caller's; the converter does not move while it is written.
        unsafe {
            raw::engine_mix_read(
                Some(converter.0.handle()),
                Some(player.clip_ids()),
                mix,
                Some(player.object_roles()),
                Some(player.time_driver_roles()),
                Some(player.weight_driver_roles()),
            );
        }
        converter
    }

    fn bytes(&mut self) -> usize {
        // SAFETY: what it has read.
        unsafe { read(self.0.handle().bytes()) as usize }
    }

    /// The tree of the mix, for its maker alone.
    ///
    /// # Safety
    /// There are [`bytes`](Self::bytes) at `first`, ours for as long as the tree lives.
    unsafe fn tree<'t>(&mut self, first: raw::TreeWord, now: GameTime) -> Held<'t> {
        let (mut slot, mut room) = (raw::TreeSlotStorage::zeroed(), raw::TreeCursorStorage::zeroed());
        let bytes = self.bytes() as u32;
        // SAFETY: the caller's. The slot has the only reference, which goes over to the answer.
        unsafe {
            room.handle().set_first(Some(first));
            room.handle().left().write(bytes);
            raw::engine_mix_tree(Some(self.0.handle()), Some(slot.handle()), Some(room.handle()), now.0);
            let tree = slot.handle().tree().expect("lexeme target: the tree of a mix");
            Held::from_only(Tree { tree, thread: PhantomData })
        }
    }
}

impl Drop for Converter {
    fn drop(&mut self) {
        // SAFETY: read by `new`, let go once.
        unsafe { raw::engine_mix_end(Some(self.0.handle())) };
    }
}

/// What is to play, in memory of its own. The tree goes before that does.
struct Target<'t> {
    tree: Held<'t>,
    _memory: Vec<raw::TreeWordStorage>,
}

impl Target<'_> {
    fn new(converter: &mut Converter, now: GameTime) -> Self {
        let words = converter.bytes().div_ceil(raw::TreeWord::SIZE);
        let mut memory: Vec<_> = core::iter::repeat_with(raw::TreeWordStorage::zeroed).take(words).collect();
        let first = raw::TreeWordStorage::first(&mut memory).expect("lexeme target: a mix of nothing");
        // SAFETY: as many bytes as it takes, which stay where they are when the vector moves.
        Self { tree: unsafe { converter.tree(first, now) }, _memory: memory }
    }
}

/// The player's block that no tree plays in.
///
/// # Safety
/// The player is alive on its thread. Whoever asks writes a tree there.
unsafe fn next_block(player: raw::EventChannels) -> TreeBlock {
    // SAFETY: the caller's; a player has two.
    unsafe {
        let first = player.blocks();
        let next = if player.block() == Some(first) { first.at(1) } else { first };
        player.set_block(Some(next));
        next
    }
}

/// The player goes over to what a mix says (0x391160). Whether that is another tree than the one that played.
///
/// # Safety
/// The player is alive on its thread, and so are the mix and the functor for this call.
unsafe fn go_over(ctx: &Context<'_>, player: raw::EventChannels, mix: u32, now: GameTime, places: Places) -> bool {
    // SAFETY: the caller's.
    let mut converter = unsafe { Converter::new(player, mix) };
    // SAFETY: as above.
    let Some(playing) = (unsafe { Held::retain(ctx, player) }) else {
        // SAFETY: nothing plays, so that both blocks are free. The player's reference is the tree's only one.
        unsafe {
            let block = next_block(player);
            assert!(converter.bytes() <= TreeBlock::SIZE, "lexeme target: a mix larger than a block");
            let tree = ManuallyDrop::new(converter.tree(block.word(), now));
            player.set_tree(Some(tree.tree().tree));
            for Holder(holder, _) in tree.tree().objects() {
                places.put(holder);
            }
        }
        return true;
    };
    let target = Target::new(&mut converter, now);
    // SAFETY: the functor is a part of the player.
    let (order, rank) = unsafe { (player.object_roles(), Rank::of(Some(player.object_roles()))) };
    let new = {
        let transition = Transition::new(playing.tree(), target.tree.tree(), now, |object| rank.get(object));
        let mut counted = Counted::new(transition.blends());
        if !transition.write(&mut counted) {
            return false;
        }
        // what its clips move goes on from where that is now
        for object in playing.tree().objects() {
            tree::set(playing.tree(), object.id(), playing.tree().stands(object.id()));
        }
        // SAFETY: the tree that plays is in the other block.
        unsafe {
            let block = next_block(player);
            let mut writing = Writing::new(block, &counted, transition.blends(), playing.tree(), places, now);
            transition.write(&mut writing);
            transition.begin(&mut writing);
            writing.finish(order)
        }
    };
    // SAFETY: the new tree is whole and nobody else's. The player's subscriptions stay where they are meanwhile.
    let heard = unsafe {
        listeners::interrupted(playing.tree(), &Tree::of(ctx, new), now, &rank, player.subscriptions().first())
    };
    // SAFETY: the new tree is whole, and the player's reference is its first. The old one goes before anybody hears of
    // it, unless a listener set this target.
    let _new = unsafe {
        let before = Held::detach(ctx, player);
        new.references().write(1);
        player.set_tree(Some(new));
        drop((before, playing));
        Held::retain(ctx, player)
    };
    if !heard.is_empty() {
        // SAFETY: the caller's.
        unsafe { Dispatch::enter(ctx, player) }.tell(Moment { time: now, heard });
    }
    true
}

/// 0x391860
pub fn set(ctx: &mut Context<'_>) {
    use site::lexeme_target_set as at;
    // SAFETY: at the function's start: a live player on its thread, with its arguments.
    let (player, mix, now, places) = unsafe {
        let told = at::arguments(ctx).expect("lexeme target: the arguments");
        let places = Places(told.place().expect("lexeme target: who says where an object stands"));
        (at::player(ctx).expect("lexeme target: a player"), read(told.mix()), GameTime(read(told.time())), places)
    };
    // SAFETY: as above. Nothing else is borrowed of the player.
    let another = unsafe {
        if player.tree().is_some() {
            Dispatch::enter(ctx, player).run(now);
        }
        let another = go_over(ctx, player, mix, now, places);
        if another {
            Dispatch::enter(ctx, player).run(now);
        }
        another
    };
    ctx.set_reg(Reg::Eax, u32::from(another));
}

/// 0x391160
pub fn give(ctx: &mut Context<'_>) {
    use site::lexeme_target_give as at;
    // SAFETY: at the function's start: a live player on its thread, with its arguments, which has gone on to that time.
    let another = unsafe {
        let told = at::arguments(ctx).expect("lexeme target: the arguments");
        let player = told.player().expect("lexeme target: a player");
        let places = Places(told.place().expect("lexeme target: who says where an object stands"));
        go_over(ctx, player, read(told.mix()), GameTime(read(told.time())), places)
    };
    ctx.set_reg(Reg::Eax, u32::from(another));
}
