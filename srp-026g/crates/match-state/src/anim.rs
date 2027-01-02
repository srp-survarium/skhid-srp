//! The players' animation trees, as a world says them (`world_frame::animation`, the one
//! description of their bits).
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | tree | 20 (one a place) | `head` 16, `stands` 48 | the pose |
//! | lexeme | 63 a tree (its count's six bits) | hot: `playing` 12, `clip_due` 12, `weight_due` 8, `moved` 12; cold: `shape` 24, `operands` 4 | every step moves `playing`; the dues when one is due; `shape` when the tree changes |
//! | operand | 4,096 in all (1,759 a tree) | 16 | with its lexeme's weights and speed |
//!
//! A lexeme's rows hold what the format's records say (`world_frame::animation::{State, Events,
//! Node}`: 20, 36 and 56 bytes as the format's reader hands them out, a `u32` for every few
//! bits) in 72 bytes, each number in the width its bits need; the records are made of the rows
//! and the rows of the records without loss ([`Lexemes::state`], [`Lexemes::events`],
//! [`Lexemes::node`]). An operand is the format's own (16 bytes).
//!
//! WHERE THE BOUND COMES FROM
//!
//! The game bounds a tree's operands only by the memory it reads the tree into: `TREE_ROOM`,
//! 7000h bytes (0x33FF3B), which `world_frame::animation`'s walk counts a tree against. A
//! lexeme's fixed parts take 512 of them, a change 14h and a plain weight 0Ch, so the longest
//! chain that fits is 879 changes and 880 weights: 1,759 operands in one tree, 35,180 in twenty
//! (563 KB of rows). No tree comes near: the most one has in the recorded worlds is 153 (of 23
//! lexemes; `tests/corpus.rs` prints both). So the trees share one table of 4,096, a pool: one
//! tree at the game's bound and nineteen at the recorded most, or twenty at that most and a
//! third again. A world with more is [`Full`] (`DecodeFault::Full`), not read short.
//!
//! The operands of a tree lie together, the trees' in the order of their places: a tree says
//! how many it has, so its stretch starts where the stretches before it end
//! ([`Trees::operands_of`]), and a lexeme names its own by where they start in its tree's.
//! Nothing of one tree names a row by where another tree's rows are.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | a player is given another mix (`animation::transition`, a change of target) | [`Trees::lay`], [`Laying::lexeme`] | the tree is the lexemes laid, each with its operands one after another; the other trees are as they were |
//! | the tree's tick takes lexemes out (those that ended, those of an object that is gone) | [`Trees::take_out`] | the others keep their order, and their operands stand together again |
//! | a player has no tree (it left) | [`Trees::forget`] | no lexeme and no operand of it |
//!
//! [`Full`]: crate::column::Full

use core::num::NonZeroU8;

use world_frame::animation::{
    self as wire, ClipEvent, Events, Fade, Head, Interval, Node, Operand, Optional, Parted, Parts, Small, State,
    WeightEvent,
};

use crate::bounds::PLACES;
use crate::column::{Cell, Each, Full, Range, Row};
use crate::error::{DecodeFault, EncodeFault};
use crate::id::Place;
use crate::{group, index, row, state_row, table};

pub const MAX_LEXEMES: usize = wire::MAX_LEXEMES;
/// The operands of every tree together (the module's doc).
pub const MAX_OPERANDS: usize = 4096;

index! {
    /// A lexeme of a tree: its rank in the tree.
    pub struct LexemeIx(u8) < MAX_LEXEMES;
    /// An operand: its rank among those of every tree, tree by tree and lexeme by lexeme, each
    /// before what it changes from and to.
    pub struct OperandIx(u16) < MAX_OPERANDS;
}

/// Which of a lexeme's two intervals, or of a clip's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Nth {
    First,
    Second,
}

impl Nth {
    fn of(bit: Small<1>) -> Nth {
        if bit.get() == 0 { Nth::First } else { Nth::Second }
    }

    fn bit(self) -> Small<1> {
        Small::low(self as u32)
    }
}

/// A number of a few bits that may not be there (`world_frame::animation::Optional`): held as
/// itself plus one, so that none is no value of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Few(NonZeroU8);

// Its one number, and none of it nought.
crate::told::one_number!(Few(NonZeroU8), or none);

impl Few {
    fn of<const W: usize>(number: Optional<W>) -> Option<Few> {
        NonZeroU8::new((number.get()? as u8).wrapping_add(1)).map(Few)
    }

    fn optional<const W: usize>(few: Option<Few>) -> Optional<W> {
        Optional::low(few.map(|few| u32::from(few.get())))
    }

    pub const fn get(self) -> u8 {
        self.0.get() - 1
    }
}

/// A clip by its number in the match's registry, and which of the clip's own intervals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Clip {
    pub id: u16,
    pub nth: Nth,
    spare: u8,
}

impl Clip {
    const NONE_YET: Clip = Clip { id: 0, nth: Nth::First, spare: 0 };

    fn of(interval: Interval) -> Clip {
        Clip { id: interval.clip.get() as u16, nth: Nth::of(interval.nth), spare: 0 }
    }

    fn interval(self) -> Interval {
        Interval { clip: Small::low(u32::from(self.id)), nth: self.nth.bit() }
    }
}

/// What a lexeme's weights have done when they are due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Settles {
    Rests,
    /// It weighs nothing then, and is over.
    Ends,
    RestsAndEnds,
}

row! {
    /// Where a lexeme is (`State`).
    pub struct Playing[size 12, align 4] {
        /// How far into the interval.
        pub seconds: f32 = 0.0,
        pub weight: f32 = 0.0,
        pub interval: Nth = Nth::First,
        pub before: Nth = Nth::First,
        /// The interval has gone past its clip's end.
        pub past: bool = false,
        /// It has come to its end and stays there.
        pub stays: bool = false,
    }

    /// What a lexeme's clips come to next (`ClipEvent`).
    pub struct ClipDue[size 12, align 4] {
        pub time: u32 = 0,
        /// How far into the interval that plays from then on.
        pub seconds: f32 = 0.0,
        /// The game's bits of what happens: one of them is set.
        pub what: NonZeroU8 = NonZeroU8::MIN,
        pub interval: Nth = Nth::First,
        /// Which of the clip's lists of marks have one there.
        pub lists: u8 = 0,
        pub mark: Option<Few> = None,
    }

    /// When a lexeme's weights are at rest next (`WeightEvent`).
    pub struct WeightDue[size 8, align 4] {
        pub time: u32 = 0,
        pub settles: Settles = Settles::Rests,
        pub spare: [u8; 3] = [0; 3],
    }

    /// What a lexeme is (`Node`).
    pub struct Shape[size 24, align 2] {
        pub first: Clip = Clip::NONE_YET,
        pub second: Option<Clip> = None,
        /// Who else says its time and its weight: which of the drivers of what its player
        /// holds, nought for none.
        pub time_driver: u8 = 0,
        pub weight_driver: u8 = 0,
        pub weight_fade: Fade = Fade::AtOnce,
        pub speed_fade: Fade = Fade::AtOnce,
        /// The lexemes in step with it, and those whose weight is one.
        pub group: Option<Few> = None,
        pub weight_group: Option<Few> = None,
        pub unique_id: Option<Few> = None,
        pub layer: u8 = 0,
        pub parts: Parts = Parts::All,
        /// How many operands it has: a speed and weights.
        pub operand_count: u8 = 0,
        /// It goes on before the others in step with it.
        pub leads: bool = false,
        /// It poses the tree's second object, not its first.
        pub of_second_object: bool = false,
        /// At the end of its last clip it stays there, and does not go round.
        pub stays_at_end: bool = false,
        pub is_heard: bool = false,
        pub moves_object: bool = false,
        pub spare: u8 = 0,
    }

    /// Which of its tree's operands are a lexeme's: `count` from the tree's `first` on, each
    /// before what it changes from and to.
    pub struct Operands[size 4, align 2] {
        pub first: u16 = 0,
        pub count: u16 = 0,
    }
}

state_row! {
    Option<Head>[size 16, align 4] = None;
    // `None` is `what` at nought and no settling: the niches of the rows' own fields.
    Option<ClipDue>[size 12, align 4] = None;
    Option<WeightDue>[size 8, align 4] = None;
    Operand[size 16, align 4] = Operand::Weight { fade: Fade::AtOnce, weight: 0.0 };
}

const _: () = assert!(size_of::<Clip>() == 4 && size_of::<Option<Clip>>() == 4 && size_of::<Option<Few>>() == 1);

impl From<State> for Playing {
    fn from(state: State) -> Self {
        Playing {
            seconds: state.seconds,
            weight: state.weight,
            interval: Nth::of(state.interval),
            before: Nth::of(state.before),
            past: state.past,
            stays: state.stays,
        }
    }
}

impl From<Playing> for State {
    fn from(playing: Playing) -> Self {
        State {
            interval: playing.interval.bit(),
            before: playing.before.bit(),
            seconds: playing.seconds,
            weight: playing.weight,
            past: playing.past,
            stays: playing.stays,
        }
    }
}

fn dues(events: Events) -> (Option<ClipDue>, Option<WeightDue>) {
    let clip = events.clips.and_then(|event| {
        Some(ClipDue {
            time: event.time,
            seconds: event.seconds,
            what: NonZeroU8::new(event.what.get() as u8)?,
            interval: Nth::of(event.interval),
            lists: event.lists.get() as u8,
            mark: Few::of(event.mark),
        })
    });
    let weight = events.weights.and_then(|event| {
        let settles = match (event.rests, event.ends) {
            (true, false) => Settles::Rests,
            (false, true) => Settles::Ends,
            (true, true) => Settles::RestsAndEnds,
            (false, false) => return None,
        };
        Some(WeightDue { time: event.time, settles, spare: [0; 3] })
    });
    (clip, weight)
}

fn events(clip: Option<ClipDue>, weight: Option<WeightDue>) -> Events {
    Events {
        clips: clip.map(|due| ClipEvent {
            what: Small::low(u32::from(due.what.get())),
            time: due.time,
            interval: due.interval.bit(),
            seconds: due.seconds,
            lists: Small::low(u32::from(due.lists)),
            mark: Few::optional(due.mark),
        }),
        weights: weight.map(|due| WeightEvent {
            time: due.time,
            rests: matches!(due.settles, Settles::Rests | Settles::RestsAndEnds),
            ends: matches!(due.settles, Settles::Ends | Settles::RestsAndEnds),
        }),
    }
}

impl From<Node> for Shape {
    fn from(node: Node) -> Self {
        Shape {
            first: Clip::of(node.first),
            second: node.second.map(Clip::of),
            time_driver: node.time_driver.get() as u8,
            weight_driver: node.weight_driver.get() as u8,
            weight_fade: node.weight_fade,
            speed_fade: node.speed_fade,
            group: Few::of(node.group),
            weight_group: Few::of(node.weight_group),
            unique_id: Few::of(node.unique_id),
            layer: node.layer.get() as u8,
            parts: node.parts,
            operand_count: node.operands.get() as u8,
            leads: node.leads,
            of_second_object: node.of_second_object,
            stays_at_end: node.stays_at_end,
            is_heard: node.is_heard,
            moves_object: node.moves_object,
            spare: 0,
        }
    }
}

impl From<Shape> for Node {
    fn from(shape: Shape) -> Self {
        Node {
            time_driver: Small::low(u32::from(shape.time_driver)),
            weight_driver: Small::low(u32::from(shape.weight_driver)),
            first: shape.first.interval(),
            second: shape.second.map(Clip::interval),
            leads: shape.leads,
            weight_fade: shape.weight_fade,
            speed_fade: shape.speed_fade,
            of_second_object: shape.of_second_object,
            group: Few::optional(shape.group),
            weight_group: Few::optional(shape.weight_group),
            stays_at_end: shape.stays_at_end,
            layer: Small::low(u32::from(shape.layer)),
            parts: shape.parts,
            unique_id: Few::optional(shape.unique_id),
            is_heard: shape.is_heard,
            moves_object: shape.moves_object,
            operands: Small::low(u32::from(shape.operand_count)),
        }
    }
}

table! {
    /// A tree's lexemes, in the tree's order. Which there are is changed by a change of
    /// target ([`Trees::lay`]) and by the tree's tick taking some out ([`Trees::take_out`]).
    pub struct Lexemes[LexemeIx; MAX_LEXEMES] of Lexeme with nothing {
        /// Where it is: what a step moves.
        hot playing: Playing,
        /// What comes next for it.
        hot clip_due: Option<ClipDue>,
        hot weight_due: Option<WeightDue>,
        /// Where its clip had its first bone, or how far it has moved its object.
        hot moved: [f32; 3],
        /// What it is: changes when the tree does.
        cold shape: Shape,
        /// Which of its tree's operands are its own.
        cold operands: Operands,
    }

    /// The operands of every tree: tree by tree in the order of their places, and in a tree
    /// lexeme by lexeme.
    pub struct TreeOperands[OperandIx; MAX_OPERANDS] of TreeOperand with nothing {
        hot operand: Operand,
    }
}

impl Lexemes {
    /// Where a lexeme is, as the format's record.
    pub fn state(&self, id: LexemeIx) -> State {
        self.playing[id].into()
    }

    /// What comes next for it, as the format's record.
    pub fn events(&self, id: LexemeIx) -> Events {
        events(self.clip_due[id], self.weight_due[id])
    }

    /// What it is, as the format's record.
    pub fn node(&self, id: LexemeIx) -> Node {
        self.shape[id].into()
    }
}

group! {
    /// One player's tree.
    pub struct Tree {
        /// `None`: the player has no tree (its block's flag is clear).
        pub head: Cell<Option<Head>> = Cell::EMPTY,
        /// Where the first object stands: three axes and a place.
        pub stands: Cell<[f32; 12]> = Cell::EMPTY,
        pub lexemes: Lexemes = Lexemes::EMPTY,
        /// How many of the operands are this tree's: its lexemes' together.
        owned: Cell<u16> = Cell::EMPTY,
    }
}

impl Tree {
    /// How many operands the tree has.
    pub fn operand_count(&self) -> usize {
        usize::from(*self.owned.get())
    }
}

group! {
    /// Every place's tree, and the operands of them all.
    pub struct Trees {
        pub of: Each<Place, Tree, PLACES> = Each::of([Tree::EMPTY; PLACES]),
        /// A tree's are one stretch ([`Trees::operands_of`]); a lexeme's are `count` of its
        /// tree's from `first` on.
        pub operands: TreeOperands = TreeOperands::EMPTY,
    }
}

/// A lexeme as a change of target lays it: its rows but which operands are its own, which the
/// laying says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub playing: Playing,
    pub clip_due: Option<ClipDue>,
    pub weight_due: Option<WeightDue>,
    pub moved: [f32; 3],
    pub shape: Shape,
}

/// The operands a lexeme has at the top, at most: what a world's two bits of them say.
pub const TOP_OPERANDS: u8 = 3;

/// How many operands a lexeme's records are at the top. The records stand as a world lists them: an operand, and
/// behind a change what it changes from and what to, each an operand of its own with all of its. `shape.operand_count`
/// is this number (a world's), `operands.count` the number of records. None when a change lacks its two.
pub fn top_operands(records: &[Operand]) -> Option<u8> {
    let mut top = 0u8;
    let mut records = records.iter();
    while let Some(first) = records.next() {
        top = top.checked_add(1)?;
        // What is still to come of this operand: two for each change met.
        let mut to_come = if first.is_change() { 2usize } else { 0 };
        while to_come > 0 {
            to_come = if records.next()?.is_change() { to_come + 1 } else { to_come - 1 };
        }
    }
    Some(top)
}

/// A tree being laid anew ([`Trees::lay`]): lexeme after lexeme, each with its operands. What
/// of the room asked for is not used is given back when this is let go, so the trees' operands
/// stand one tree after another whatever was laid.
pub struct Laying<'a> {
    tree: &'a mut Tree,
    operands: &'a mut TreeOperands,
    /// Where the tree's operands start among all, how many are laid and how many have room.
    first: usize,
    laid: usize,
    room: usize,
}

impl Laying<'_> {
    /// Lays the tree's next lexeme with its operands. Says which table is full: the tree's
    /// lexemes, or the operands the laying asked room for.
    pub fn lexeme(&mut self, lexeme: Laid, operands: &[Operand]) -> Result<LexemeIx, Full> {
        if operands.len() > self.room - self.laid || operands.len() > usize::from(u8::MAX) {
            return Err(Full {
                table: "the operands a tree's laying asked for",
                capacity: self.room,
            });
        }
        let Some(top) = top_operands(operands).filter(|top| *top <= TOP_OPERANDS) else {
            return Err(Full {
                table: "a lexeme's operands at the top, each change with what it changes from and to",
                capacity: usize::from(TOP_OPERANDS),
            });
        };
        let Laid {
            playing,
            clip_due,
            weight_due,
            moved,
            shape,
        } = lexeme;
        let id = self.tree.lexemes.put_in(
            usize::MAX,
            Lexeme {
                playing,
                clip_due,
                weight_due,
                moved,
                shape: Shape {
                    operand_count: top,
                    ..shape
                },
                operands: Operands {
                    first: self.laid as u16,
                    count: operands.len() as u16,
                },
            },
        )?;
        let into = self.operands.operand.first_mut(self.first + self.room);
        if let Some(into) =
            into.get_mut(self.first + self.laid..self.first + self.laid + operands.len())
        {
            into.copy_from_slice(operands);
        }
        self.laid += operands.len();
        self.tree.owned.set(self.laid as u16);
        Ok(id)
    }
}

impl Drop for Laying<'_> {
    fn drop(&mut self) {
        self.operands
            .take_out(self.first + self.laid, self.room - self.laid);
    }
}

impl Trees {
    /// The operands of the tree of `place`: one stretch, behind those of the places before.
    pub fn operands_of(&self, place: Place) -> Range<OperandIx> {
        let first: usize = Place::first(place.index())
            .map(|before| self.of[before].operand_count())
            .sum();
        Range::new(first, self.of[place].operand_count()).unwrap_or(Range::NONE)
    }

    /// The operands of one lexeme of the tree of `place`.
    pub fn operands_of_lexeme(&self, place: Place, lexeme: LexemeIx) -> Range<OperandIx> {
        let tree = self.operands_of(place);
        let own = self.of[place].lexemes.operands[lexeme];
        Range::new(
            tree.first() + usize::from(own.first),
            usize::from(own.count),
        )
        .unwrap_or(Range::NONE)
    }

    /// The player at `place` has no tree: its lexemes and its operands go.
    pub fn forget(&mut self, place: Place) {
        let owned = self.operands_of(place);
        self.operands.take_out(owned.first(), owned.len());
        let tree = &mut self.of[place];
        tree.lexemes.clear();
        tree.owned.set(0);
        tree.stands.set([0.0; 12]);
        tree.head.set(None);
    }

    /// A change of target (`animation::transition`, which counts before it lays): the tree of
    /// `place` is laid anew, with room for `operands` operands. What it was goes; the trees
    /// of the other places are not touched, and their operands stand behind as before.
    pub fn lay(
        &mut self,
        place: Place,
        head: Head,
        stands: [f32; 12],
        operands: usize,
    ) -> Result<Laying<'_>, Full> {
        let owned = self.operands_of(place);
        if self.operands.room() + owned.len() < operands {
            return Err(Full {
                table: "TreeOperands",
                capacity: MAX_OPERANDS,
            });
        }
        self.operands.take_out(owned.first(), owned.len());
        self.operands.open(owned.first(), operands)?;
        let tree = &mut self.of[place];
        tree.lexemes.clear();
        tree.owned.set(0);
        tree.stands.set(stands);
        tree.head.set(Some(head));
        Ok(Laying {
            tree,
            operands: &mut self.operands,
            first: owned.first(),
            laid: 0,
            room: operands,
        })
    }

    /// The tree's tick takes lexemes out (`animation::tree`'s `take_out`: those that ended,
    /// those of an object that is gone): the ones `goes` says go with their operands, and the
    /// others keep their order. Says how many went.
    pub fn take_out(
        &mut self,
        place: Place,
        mut goes: impl FnMut(&Lexemes, LexemeIx) -> bool,
    ) -> usize {
        let owned = self.operands_of(place);
        let tree = &mut self.of[place];
        let room = self.operands.operand.first_mut(owned.end());
        // The operands of those that stay move down within the tree's stretch, in one walk.
        let mut kept = 0usize;
        let went = tree.lexemes.keep_only(|lexemes, id| !goes(lexemes, id));
        for id in tree.lexemes.ids() {
            let own = tree.lexemes.operands[id];
            let (from, count) = (
                owned.first() + usize::from(own.first),
                usize::from(own.count),
            );
            if from + count <= room.len() {
                room.copy_within(from..from + count, owned.first() + kept);
            }
            tree.lexemes.operands[id] = Operands {
                first: kept as u16,
                count: own.count,
            };
            kept += count;
        }
        tree.owned.set(kept as u16);
        self.operands
            .take_out(owned.first() + kept, owned.len() - kept);
        went
    }
}

/// A tree being told what a world says of it.
struct Told<'a> {
    tree: &'a mut Tree,
    operands: &'a mut TreeOperands,
    head: Head,
    /// Where the tree's operands start among all, and how many it has so far.
    first: usize,
    count: usize,
    /// The lexeme whose operands come now.
    of: Option<LexemeIx>,
    full: Option<Full>,
}

impl Told<'_> {
    fn lexeme(&mut self, lexeme: usize) -> Option<LexemeIx> {
        while self.tree.lexemes.len() <= lexeme {
            let empty = Lexeme {
                playing: <Playing as Row>::EMPTY,
                clip_due: None,
                weight_due: None,
                moved: [0.0; 3],
                shape: <Shape as Row>::EMPTY,
                operands: Operands { first: 0, count: 0 },
            };
            if let Err(full) = self.tree.lexemes.put_in(usize::MAX, empty) {
                self.full.get_or_insert(full);
                return None;
            }
        }
        LexemeIx::new(lexeme)
    }
}

impl Parted for Told<'_> {
    fn set_head(&mut self, head: Head) {
        self.head = head;
    }

    fn set_state(&mut self, lexeme: usize, state: State) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.playing[id] = state.into();
        }
    }

    fn set_events(&mut self, lexeme: usize, events: Events) {
        if let Some(id) = self.lexeme(lexeme) {
            let (clip, weight) = dues(events);
            self.tree.lexemes.clip_due[id] = clip;
            self.tree.lexemes.weight_due[id] = weight;
        }
    }

    fn set_stands(&mut self, stands: [f32; 12]) {
        self.tree.stands.set(stands);
    }

    fn set_node(&mut self, lexeme: usize, node: Node) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.shape[id] = node.into();
        }
    }

    fn operands_of(&mut self, lexeme: usize) {
        self.of = self.lexeme(lexeme);
        if let Some(id) = self.of {
            self.tree.lexemes.operands[id] = Operands {
                first: self.count as u16,
                count: 0,
            };
        }
    }

    fn set_operand(&mut self, operand: Operand) {
        match self
            .operands
            .put_in(self.first + self.count, TreeOperand { operand })
        {
            Ok(_) => {
                self.count += 1;
                if let Some(id) = self.of {
                    self.tree.lexemes.operands[id].count += 1;
                }
            }
            Err(full) => {
                self.full.get_or_insert(full);
            }
        }
    }

    fn set_moved(&mut self, lexeme: usize, moved: [f32; 3]) {
        if let Some(id) = self.lexeme(lexeme) {
            self.tree.lexemes.moved[id] = moved;
        }
    }
}

/// A tree saying itself to a world's writer.
struct Says<'a> {
    tree: &'a Tree,
    operands: &'a TreeOperands,
    head: Head,
    /// Where the tree's operands start among all.
    first: usize,
    /// The next operand to say.
    next: usize,
}

impl Says<'_> {
    fn lexeme(&self, lexeme: usize) -> Option<LexemeIx> {
        self.tree.lexemes.id(lexeme)
    }
}

impl Parted for Says<'_> {
    fn head(&mut self) -> Head {
        self.head
    }

    fn state(&mut self, lexeme: usize) -> State {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.state(id)).unwrap_or_default()
    }

    fn events(&mut self, lexeme: usize) -> Events {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.events(id)).unwrap_or_default()
    }

    fn stands(&mut self) -> [f32; 12] {
        *self.tree.stands.get()
    }

    fn node(&mut self, lexeme: usize) -> Node {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.node(id)).unwrap_or_default()
    }

    fn operands_of(&mut self, lexeme: usize) {
        if let Some(id) = self.lexeme(lexeme) {
            self.next = self.first + usize::from(self.tree.lexemes.operands[id].first);
        }
    }

    fn operand(&mut self) -> Operand {
        self.operands.id(self.next).map(|id| self.operands.operand[id]).unwrap_or_default()
    }

    fn set_operand(&mut self, _: Operand) {
        self.next += 1;
    }

    fn moved(&mut self, lexeme: usize) -> [f32; 3] {
        self.lexeme(lexeme).map(|id| self.tree.lexemes.moved[id]).unwrap_or_default()
    }
}

/// Reads the tree at the start of `bytes` as the tree of `place`; `None` for a player with none.
/// What the tree was goes, and its operands stand behind those of the places before it.
pub(crate) fn decode(
    bytes: Option<&[u8]>,
    place: Place,
    trees: &mut Trees,
) -> Result<(), DecodeFault> {
    trees.forget(place);
    let Some(bytes) = bytes else {
        return Ok(());
    };
    let first = trees.operands_of(place).first();
    let tree = &mut trees.of[place];
    let mut told = Told {
        tree,
        operands: &mut trees.operands,
        head: Head::default(),
        first,
        count: 0,
        of: None,
        full: None,
    };
    let read = wire::read(bytes, &mut told);
    let Told {
        tree,
        head,
        count,
        full,
        ..
    } = told;
    tree.owned.set(count as u16);
    read.map_err(DecodeFault::Tree)?;
    if let Some(full) = full {
        return Err(DecodeFault::Full(full));
    }
    tree.head.set(Some(head));
    Ok(())
}

/// Writes the tree of `place` to the start of `out` and says how many bytes it took; `None` for
/// a player with none.
pub(crate) fn encode(trees: &Trees, place: Place, out: &mut [u8]) -> Result<Option<usize>, EncodeFault> {
    let tree = &trees.of[place];
    let Some(head) = *tree.head.get() else {
        return Ok(None);
    };
    let head = Head {
        lexemes: Small::low(tree.lexemes.len() as u32),
        ..head
    };
    let first = trees.operands_of(place).first();
    let mut says = Says {
        tree,
        operands: &trees.operands,
        head,
        first,
        next: first,
    };
    wire::write(&mut says, out)
        .map(Some)
        .map_err(EncodeFault::Tree)
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Nth, Settles);

impl crate::told::Tells for Clip {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.id, to);
        crate::told::Tells::tell(&self.nth, to);
        crate::told::Tells::tell(&self.spare, to);
    }
}
