//! A world: the whole state of a match at one time, every column of it.
//!
//! A world has nine [`Part`]s, each kept and restored alone ([`World::keep_part`]). A game that
//! is rewritten part by part holds some of them here and the others in its own objects still:
//! which part is whose is a [`Parts`] the host states once.

use core::mem::MaybeUninit;

use engine_math::GameTime;

use crate::column::{Cell, ColumnInfo, Keep};
use crate::id::PlaceSet;
use crate::{anim, bullets, effects, group, objects, players, rules, statistics};

group! {
    /// The state of a match at one time. Its parts are the parts of a world on the wire, in
    /// the wire's order; what each holds is in its module.
    pub struct World {
        /// The world's time: on the wire it stands before the body, and in the body's bullets
        /// and its time limit.
        pub time: Cell<GameTime> = Cell::EMPTY,
        /// The places in the match now: the body's mask. A place's rows mean something only
        /// while it is in here.
        pub places: Cell<PlaceSet> = Cell::EMPTY,
        pub heads: players::head::State = players::head::State::EMPTY,
        pub items: players::items::State = players::items::State::EMPTY,
        pub rest: players::rest::State = players::rest::State::EMPTY,
        pub trees: anim::Trees = anim::Trees::EMPTY,
        pub bullets: bullets::State = bullets::State::EMPTY,
        pub statistics: statistics::State = statistics::State::EMPTY,
        pub objects: objects::State = objects::State::EMPTY,
        pub rules: rules::State = rules::State::EMPTY,
        pub effects: effects::State = effects::State::EMPTY,
    }
}

/// A part of a world: what one system of the match steps, and what is kept and restored as one.
/// They are the parts a world's bytes come in, in the wire's order: a player's state is the
/// first three and their tree the fourth, then the body's sections (the physics section is
/// empty and no part).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Part {
    Heads,
    Items,
    Rest,
    Trees,
    Bullets,
    Statistics,
    Objects,
    Rules,
    Effects,
}

impl Part {
    pub const ALL: [Part; 9] = [
        Part::Heads,
        Part::Items,
        Part::Rest,
        Part::Trees,
        Part::Bullets,
        Part::Statistics,
        Part::Objects,
        Part::Rules,
        Part::Effects,
    ];

    /// The part's name, for a message that says which one.
    pub const fn name(self) -> &'static str {
        match self {
            Part::Heads => "heads",
            Part::Items => "items",
            Part::Rest => "rest",
            Part::Trees => "trees",
            Part::Bullets => "bullets",
            Part::Statistics => "statistics",
            Part::Objects => "objects",
            Part::Rules => "rules",
            Part::Effects => "effects",
        }
    }
}

/// A set of parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts(u16);

impl Parts {
    pub const NONE: Parts = Parts(0);
    pub const ALL: Parts = Parts((1 << Part::ALL.len()) - 1);

    #[must_use]
    pub const fn with(self, part: Part) -> Parts {
        Parts(self.0 | 1 << part as u8)
    }

    #[must_use]
    pub const fn without(self, part: Part) -> Parts {
        Parts(self.0 & !(1 << part as u8))
    }

    pub const fn has(self, part: Part) -> bool {
        self.0 >> part as u8 & 1 != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Part> {
        Part::ALL.into_iter().filter(move |part| self.has(*part))
    }
}

const _: () = assert!(!core::mem::needs_drop::<World>());

impl World {
    /// The bytes of a world's room: every column at its bound.
    pub const BYTES: usize = size_of::<World>();

    /// Makes `room` an empty world, where it lies: every row written in place, nothing built on a stack and nothing
    /// copied from a world of the program's own (a world is half a megabyte; the game's threads have less stack to spare,
    /// and its image no room for one). The caller's memory, once: nothing here allocates.
    pub fn place(room: &mut MaybeUninit<World>) -> &mut World {
        <World as Keep>::place(room);
        // SAFETY: written just above, every field of it.
        unsafe { room.assume_init_mut() }
    }

    /// Makes this the empty world again.
    pub fn clear(&mut self) {
        self.empty();
    }

    /// Makes one part of this what it is in `from`: the copy of a keep and of a restore, for
    /// that part alone, with its columns marked unchanged after it.
    pub fn keep_part(&mut self, part: Part, from: &World) {
        fn copy<K: Keep>(to: &mut K, from: &K) {
            to.keep_from(from);
            to.settle();
        }
        match part {
            Part::Heads => copy(&mut self.heads, &from.heads),
            Part::Items => copy(&mut self.items, &from.items),
            Part::Rest => copy(&mut self.rest, &from.rest),
            Part::Trees => copy(&mut self.trees, &from.trees),
            Part::Bullets => copy(&mut self.bullets, &from.bullets),
            Part::Statistics => copy(&mut self.statistics, &from.statistics),
            Part::Objects => copy(&mut self.objects, &from.objects),
            Part::Rules => copy(&mut self.rules, &from.rules),
            Part::Effects => copy(&mut self.effects, &from.effects),
        }
    }

    /// Marks a part's columns unchanged: it was kept as it is.
    /// Feeds what one part says of a world: to the hash's stream, or to what takes the bytes themselves.
    pub fn tell_part<S: crate::told::Sink>(&self, part: Part, to: &mut S) {
        match part {
            Part::Heads => self.heads.tell(to),
            Part::Items => self.items.tell(to),
            Part::Rest => self.rest.tell(to),
            Part::Trees => self.trees.tell(to),
            Part::Bullets => self.bullets.tell(to),
            Part::Statistics => self.statistics.tell(to),
            Part::Objects => self.objects.tell(to),
            Part::Rules => self.rules.tell(to),
            Part::Effects => self.effects.tell(to),
        }
    }

    /// The number of what one part says of a world ([`crate::told`]).
    pub fn part_number(&self, part: Part) -> u32 {
        let mut to = crate::told::Stream::new();
        self.tell_part(part, &mut to);
        to.finish()
    }

    /// The world's number over its rows: of who is in it and of each part's number, in the order of [`Part`]. Without
    /// the world's time, as the number of its bytes is ([`crate::hash`]): a report says the time beside it.
    pub fn number(&self) -> u32 {
        Self::number_of(*self.places.get(), Part::ALL.map(|part| self.part_number(part)))
    }

    /// [`World::number`] the plain way, every value fed by itself: what the tests hold the fast way to.
    pub fn number_slowly(&self) -> u32 {
        let parts = Part::ALL.map(|part| {
            let mut to = crate::told::Stream::slowly();
            self.tell_part(part, &mut to);
            to.finish()
        });
        Self::number_of(*self.places.get(), parts)
    }

    /// The same of parts' numbers taken before: a part that has not changed since keeps its number.
    pub fn number_of(places: PlaceSet, parts: [u32; Part::ALL.len()]) -> u32 {
        let mut to = crate::told::Stream::new();
        crate::told::Tells::tell(&places, &mut to);
        parts.iter().for_each(|part| to.word(*part));
        to.finish()
    }

    pub fn settle_part(&mut self, part: Part) {
        match part {
            Part::Heads => self.heads.settle(),
            Part::Items => self.items.settle(),
            Part::Rest => self.rest.settle(),
            Part::Trees => self.trees.settle(),
            Part::Bullets => self.bullets.settle(),
            Part::Statistics => self.statistics.settle(),
            Part::Objects => self.objects.settle(),
            Part::Rules => self.rules.settle(),
            Part::Effects => self.effects.settle(),
        }
    }

    /// The bytes [`World::keep_part`] copies of a part of this.
    pub fn part_bytes(&self, part: Part) -> usize {
        match part {
            Part::Heads => self.heads.live_bytes(),
            Part::Items => self.items.live_bytes(),
            Part::Rest => self.rest.live_bytes(),
            Part::Trees => self.trees.live_bytes(),
            Part::Bullets => self.bullets.live_bytes(),
            Part::Statistics => self.statistics.live_bytes(),
            Part::Objects => self.objects.live_bytes(),
            Part::Rules => self.rules.live_bytes(),
            Part::Effects => self.effects.live_bytes(),
        }
    }

    /// Each column of a world: its table, its row's size and alignment, its bound.
    pub fn columns(to: &mut dyn FnMut(ColumnInfo)) {
        <World as Keep>::describe(to);
    }
}

impl PartialEq for World {
    /// The same state: every live row equal. What a column holds past its table's length, and
    /// whether it was written since it was last kept, is no part of the state.
    fn eq(&self, other: &Self) -> bool {
        self.same(other)
    }
}
