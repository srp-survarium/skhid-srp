//! What the game says is to play becomes what plays: an expression of lexemes and weights, and the tree made of it
//! (`n_ary_tree_converter`, 0x397EC0 and 0x399410).
//!
//! An [`Expression`] is read once into a [`Mix`]: its weights are the lexemes' own, the lexemes are in the order they are
//! mixed in, and each knows whose time and whose weight it takes. A mix is then laid into the memory of a tree, whose bytes
//! are the game's: a world saves them, and the parts that are not Rust yet read them. Addresses are numbers here, given by
//! who owns the memory, and so are the classes of what is laid.

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::ops::Range;

use engine_math::GameTime;

use crate::blend::Blend;
use crate::events::Happens;
use crate::lexeme::{Begins, Interval, Lexeme, Playback};
use crate::speed::Steady;
use crate::tree::ObjectId;
use crate::weight;

/// What game code says is to play. A weight only weighs what plays: nothing is subtracted, and weights are not added.
pub trait Expression: Copy {
    type Cuts: Iterator<Item = Cut>;
    fn says(self) -> Says<Self>;
}

pub enum Says<E: Expression> {
    Plays(Wanted<E::Cuts>),
    Weighed(E, Share),
    Both(E, E),
}

/// A part of the whole, and how it comes to be that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    weight: f32,
    blend: Blend,
}

impl Share {
    /// None for what is no weight.
    pub fn new(weight: f32, blend: Blend) -> Option<Self> {
        (weight.is_finite() && weight >= 0.0).then_some(Self { weight, blend })
    }
}

/// A part of a clip that a lexeme plays, and the clip: its address, and its number in a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub clip: u32,
    pub id: u32,
    pub interval: Interval,
}

/// Something of the game that says a lexeme's time or its weight: an object and its method, 0 and 0 for none; and which
/// of its owner's it is, in a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Driver {
    pub object: u32,
    pub method: u32,
    pub role: u8,
}

/// What is so of a lexeme for as long as it plays.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    pub object: ObjectId,
    /// Whose the object is, in a world.
    pub object_role: u8,
    pub playback: Playback,
    pub repeats_from: u32,
    pub time_driver: Driver,
    pub weight_driver: Driver,
    /// The lexemes in step with each other.
    pub group: Option<u32>,
    pub layer: u32,
    pub parts: u32,
    pub unique_id: u8,
    pub overrides: bool,
    /// The way its events come in.
    pub forwards: bool,
    pub is_heard: bool,
    pub moves_object: bool,
    pub user_data: u32,
}

/// The name one lexeme of an expression has another by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name(pub u32);

/// How a lexeme comes into the pose, and how it goes out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fades {
    pub comes: Blend,
    pub goes: Blend,
}

/// How fast a lexeme plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    Own { speed: f32, blend: Blend },
    /// In step with another one, that has a pace of its own.
    With(Name),
}

/// Who says when a lexeme comes and goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fading {
    Own(Fades),
    /// As another one, that has fades of its own.
    With(Name, Fades),
}

/// A lexeme that is to play.
#[derive(Clone, Debug)]
pub struct Wanted<C> {
    pub name: Name,
    pub cuts: C,
    pub manner: Manner,
    /// Where its object comes among others.
    pub rank: u32,
    /// Where it starts: in which of its cuts, and how far into it.
    pub starts: (u32, f32),
    pub pace: Pace,
    pub fading: Fading,
    pub weight_group: Option<u32>,
}

/// A lexeme with what it weighs.
struct Term {
    wanted: Wanted<Range<usize>>,
    /// One for each way to come to it.
    shares: Vec<Share>,
}

impl Term {
    fn weigh(&mut self, share: Share) {
        match self.shares.iter_mut().find(|own| own.blend == share.blend) {
            Some(own) => own.weight *= share.weight,
            None => self.shares.push(share),
        }
    }

    /// Another one that is the same: it plays once, and weighs what both do.
    fn join(&mut self, other: &Term) {
        let ([own], [others]) = (&mut self.shares[..], &other.shares[..]) else {
            panic!("animation: a lexeme that plays twice has one weight each time");
        };
        assert!(own.blend == others.blend, "animation: a lexeme that plays twice comes in one way");
        own.weight += others.weight;
    }
}

/// An expression as it is read: its terms from left to right.
#[derive(Default)]
struct Woven {
    cuts: Vec<Cut>,
    terms: Vec<Term>,
    /// How the weights that are left change.
    blends: Vec<Blend>,
    /// The fades of the last lexeme with its own, by weight group.
    leaders: Vec<(u32, Fades)>,
}

impl Woven {
    /// Reads an expression (`binary_tree_expression_simplifier`, 0x3AFAA0; `n_ary_tree_weaver`, 0x3B0210). What weighs
    /// nothing is not there; when that is all of it, only how its weight changes is left.
    fn read<E: Expression>(&mut self, expression: E) -> Option<Blend> {
        match expression.says() {
            Says::Plays(wanted) => {
                self.wants(wanted);
                None
            }
            Says::Weighed(of, share) => {
                let (terms, blends) = (self.terms.len(), self.blends.len());
                let nothing = self.read(of);
                if nothing.is_some() {
                    return nothing;
                }
                if share.weight == 0.0 {
                    self.terms.truncate(terms);
                    self.blends.truncate(blends);
                    return Some(share.blend);
                }
                if share.weight != 1.0 {
                    self.blends.push(share.blend);
                    self.terms[terms..].iter_mut().for_each(|term| term.weigh(share));
                }
                None
            }
            Says::Both(one, other) => match (self.read(one), self.read(other)) {
                (Some(one), Some(other)) if one == other => Some(one),
                (one, other) => {
                    self.blends.extend(one.into_iter().chain(other));
                    None
                }
            },
        }
    }

    fn wants(&mut self, wanted: Wanted<impl Iterator<Item = Cut>>) {
        let Wanted { name, cuts, manner, rank, starts, pace, fading, weight_group } = wanted;
        if let (Fading::Own(fades), Some(group)) = (fading, weight_group) {
            self.leaders.push((group, fades));
        }
        let first = self.cuts.len();
        self.cuts.extend(cuts);
        let cuts = first..self.cuts.len();
        assert!((starts.0 as usize) < cuts.len(), "animation: a lexeme starts in one of its intervals");
        let wanted = Wanted { name, cuts, manner, rank, starts, pace, fading, weight_group };
        self.terms.push(Term { wanted, shares: Vec::new() });
    }

    /// Which goes first (`animation_less_predicate`, 0x398400). Two that are equal are one lexeme.
    fn compare(&self, a: &Wanted<Range<usize>>, b: &Wanted<Range<usize>>) -> Ordering {
        // those without a group go last
        let group = |group: Option<u32>| group.unwrap_or(u32::MAX);
        let ids = |of: &Wanted<Range<usize>>| self.cuts[of.cuts.clone()].iter().map(|cut| cut.id);
        group(a.weight_group)
            .cmp(&group(b.weight_group))
            .then_with(|| matches!(a.fading, Fading::With(..)).cmp(&matches!(b.fading, Fading::With(..))))
            .then_with(|| group(a.manner.group).cmp(&group(b.manner.group)))
            .then_with(|| matches!(a.pace, Pace::With(_)).cmp(&matches!(b.pace, Pace::With(_))))
            .then_with(|| a.manner.playback.cmp(&b.manner.playback))
            .then_with(|| a.rank.cmp(&b.rank))
            .then_with(|| a.manner.parts.cmp(&b.manner.parts))
            .then_with(|| a.manner.unique_id.cmp(&b.manner.unique_id))
            .then_with(|| a.manner.is_heard.cmp(&b.manner.is_heard))
            .then_with(|| a.cuts.len().cmp(&b.cuts.len()))
            .then_with(|| ids(a).cmp(ids(b)))
            .then_with(|| a.starts.0.cmp(&b.starts.0))
            .then_with(|| a.starts.1.partial_cmp(&b.starts.1).unwrap_or(Ordering::Equal))
    }
}

/// The ways the numbers of a tree change: one of each, in their order (`process_interpolators`, 0x3991D0).
pub struct Blends(Vec<Blend>);

impl Blends {
    pub fn new(blends: impl Iterator<Item = Blend>) -> Self {
        let mut all: Vec<Blend> = Vec::new();
        for blend in blends {
            if let Err(at) = all.binary_search_by(|one| one.order(blend)) {
                all.insert(at, blend);
            }
        }
        Self(all)
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// With the table of where each is.
    pub fn words(&self) -> usize {
        self.0.iter().map(|blend| 1 + blend_words(*blend)).sum()
    }

    /// The table first, then each.
    pub fn lay(&self, room: &mut Room<'_>, classes: &Classes) -> LaidBlends<'_> {
        let table = room.leave(self.count());
        for (n, &blend) in self.0.iter().enumerate() {
            let at = match blend {
                Blend::Instant => room.put(&[classes.at_once]),
                Blend::Linear { seconds } => room.put(&[classes.even, seconds.to_bits()]),
                Blend::Soft { seconds, edge } => room.put(&[classes.soft, seconds.to_bits(), edge.to_bits()]),
            };
            room.set(table + 4 * n as u32, at);
        }
        LaidBlends { blends: self, table, first: table + 4 * self.count() as u32 }
    }
}

fn blend_words(blend: Blend) -> usize {
    match blend {
        Blend::Instant => 1,
        Blend::Linear { .. } => 2,
        Blend::Soft { .. } => 3,
    }
}

/// Blends in a tree's memory.
pub struct LaidBlends<'a> {
    blends: &'a Blends,
    pub table: u32,
    first: u32,
}

impl LaidBlends<'_> {
    /// Where one of them is.
    pub fn at(&self, blend: Blend) -> u32 {
        let before = self.blends.0.iter().take_while(|&&one| one != blend);
        let (count, words) = before.fold((0, 0), |(count, words), &one| (count + 1, words + blend_words(one)));
        assert!(count < self.blends.count(), "animation: a blend of the same tree");
        self.first + 4 * words as u32
    }
}

/// The classes of what a tree is made of: the addresses of their tables.
#[derive(Clone, Copy, Debug)]
pub struct Classes {
    pub lexeme: u32,
    pub steady_speed: u32,
    pub steady_weight: u32,
    pub at_once: u32,
    pub even: u32,
    pub soft: u32,
}

/// The memory a tree is laid into, from its start on. What nobody wrote is nought.
pub struct Room<'a> {
    words: &'a mut [u32],
    address: u32,
    used: usize,
}

impl<'a> Room<'a> {
    pub fn new(words: &'a mut [u32], address: u32) -> Self {
        words.fill(0);
        Self { words, address, used: 0 }
    }

    /// The address of what is laid next.
    pub fn at(&self) -> u32 {
        self.address + 4 * self.used as u32
    }

    pub fn left(&self) -> usize {
        self.words.len() - self.used
    }

    /// Words that are filled later, and where they are.
    pub fn leave(&mut self, count: usize) -> u32 {
        assert!(count <= self.left(), "animation: a tree fits its room");
        let at = self.at();
        self.used += count;
        at
    }

    pub fn put(&mut self, words: &[u32]) -> u32 {
        let at = self.leave(words.len());
        self.words[self.used - words.len()..self.used].copy_from_slice(words);
        at
    }

    /// Fills a word that was left.
    pub fn set(&mut self, at: u32, word: u32) {
        self.words[(at - self.address) as usize / 4] = word;
    }
}

/// Whose weight a lexeme in a tree takes; the blends are in the same tree.
#[derive(Clone, Copy, Debug)]
pub enum Weighs {
    Own { group: Option<u32>, comes: u32, goes: u32 },
    /// The leader's node, with the leader's blends and group.
    With { leader: u32, group: Option<u32>, comes: u32, goes: u32 },
}

/// A lexeme to be laid.
#[derive(Clone, Copy, Debug)]
pub struct Plays<'a> {
    pub cuts: &'a [Cut],
    pub manner: &'a Manner,
    /// It has a pace of its own.
    pub leads: bool,
    pub weighs: Weighs,
    /// It is on its way out of the pose.
    pub leaves: bool,
}

/// Where a lexeme is: its node, and the slots of its operands.
#[derive(Clone, Copy, Debug)]
pub struct Laid {
    pub node: u32,
    pub operands: u32,
}

/// The links of a node, which are known when the others are laid.
#[derive(Clone, Copy, Debug)]
pub enum Link {
    /// Whose time it takes.
    Driver = 0x1C,
    Record = 0x24,
    /// The next in the order they are mixed in, and in the order they go on in.
    Next = 0x34,
    NextInTime = 0x38,
}

const INTERVAL_WORDS: usize = 5;
const NODE_WORDS: usize = 26;
const SPEED_WORDS: usize = 5;
const WEIGHT_WORDS: usize = 3;
const RECORD_WORDS: usize = 44;
const HOLDER_WORDS: usize = 34;

impl Room<'_> {
    /// Its intervals, its node and room for its operands (`n_ary_tree_animation_node`, 0x397C30 and 0x397D30).
    pub fn lexeme(&mut self, classes: &Classes, plays: &Plays<'_>, operands: usize) -> Laid {
        let manner = plays.manner;
        let intervals = self.at();
        for &Cut { clip, id, interval } in plays.cuts {
            self.put(&[clip, 0, id, interval.start.to_bits(), interval.length.to_bits()]);
        }
        let (leader, weight_group, comes, goes) = match plays.weighs {
            Weighs::Own { group, comes, goes } => (0, group, comes, goes),
            Weighs::With { leader, group, comes, goes } => (leader, group, comes, goes),
        };
        let flags = |bytes: [bool; 4]| u32::from_le_bytes(bytes.map(u8::from));
        let words: [u32; NODE_WORDS] = [
            classes.lexeme,
            operands as u32,
            manner.time_driver.object,
            manner.time_driver.method,
            manner.weight_driver.object, // +10h
            manner.weight_driver.method,
            intervals,
            0,
            leader, // +20h
            0,
            comes,
            goes,
            manner.object.0, // +30h
            0,
            0,
            manner.user_data,
            manner.group.unwrap_or(u32::MAX), // +40h
            weight_group.unwrap_or(u32::MAX),
            plays.cuts.len() as u32,
            manner.repeats_from,
            manner.playback as u32, // +50h
            manner.layer,
            manner.parts,
            u32::from_le_bytes([
                manner.unique_id,
                manner.object_role,
                manner.time_driver.role,
                manner.weight_driver.role,
            ]),
            flags([plays.leaves, manner.overrides, manner.forwards, manner.is_heard]), // +60h
            flags([manner.moves_object, plays.leads, false, false]),
        ];
        let node = self.put(&words);
        Laid { node, operands: self.leave(operands) }
    }

    pub fn link(&mut self, node: u32, link: Link, to: u32) {
        self.set(node + link as u32, to);
    }

    pub fn steady_speed(&mut self, classes: &Classes, blend: u32, steady: Steady) -> u32 {
        let Steady { speed, since, at } = steady;
        self.put(&[classes.steady_speed, blend, speed.to_bits(), at.to_bits(), since.0])
    }

    pub fn steady_weight(&mut self, classes: &Classes, blend: u32, weight: f32) -> u32 {
        self.put(&[classes.steady_weight, blend, weight.to_bits()])
    }
}

/// The time or the weight a lexeme takes: another one's, by its place in the mix.
type Leader = Option<usize>;

/// A lexeme of a mix.
struct Part {
    cuts: Range<usize>,
    manner: Manner,
    starts: (u32, f32),
    /// Its own speed, none for the match's or for another lexeme's.
    speed: Option<(f32, Blend)>,
    in_step_with: Leader,
    weighs_with: Leader,
    fades: Fades,
    weight_group: Option<u32>,
    shares: Vec<Share>,
}

impl Part {
    fn operands(&self) -> usize {
        usize::from(self.speed.is_some()) + self.shares.len()
    }

    fn words(&self) -> usize {
        self.cuts.len() * INTERVAL_WORDS
            + NODE_WORDS
            + self.operands()
            + usize::from(self.speed.is_some()) * SPEED_WORDS
            + self.shares.len() * WEIGHT_WORDS
    }
}

/// What is to play, ready to be laid: each lexeme once, in the order they are mixed in.
pub struct Mix {
    cuts: Vec<Cut>,
    parts: Vec<Part>,
    blends: Blends,
    /// What the lexemes move, and whose it is.
    objects: Vec<(ObjectId, u8)>,
}

/// What a tree's memory starts with while it is somebody's (`debug::memory_guard`), and how far the tree is behind.
const IN_USE: u32 = 0xB19B_00B5;
const TREE: usize = 2;
const TREE_WORDS: usize = 13;

impl Mix {
    pub fn of<E: Expression>(expression: E) -> Self {
        let mut woven = Woven::default();
        let nothing = woven.read(expression);
        assert!(nothing.is_none() && !woven.terms.is_empty(), "animation: an expression with nothing that plays");
        // The original's list has the last of an expression first. It says which of two that are the same stays.
        let mut terms = core::mem::take(&mut woven.terms);
        terms.reverse();
        terms.sort_by(|a, b| woven.compare(&a.wanted, &b.wanted));

        let own_blends = |term: &Term| {
            let pace = if let Pace::Own { blend, .. } = term.wanted.pace { Some(blend) } else { None };
            let fades = if let Fading::Own(fades) = term.wanted.fading { Some([fades.comes, fades.goes]) } else { None };
            fades.into_iter().flatten().chain(pace)
        };
        let mut blends = core::mem::take(&mut woven.blends);
        blends.extend(terms.iter().flat_map(own_blends));

        // each lexeme once, and what the ones that are the same were called
        let mut names: Vec<(Name, usize)> = Vec::with_capacity(terms.len());
        let mut kept: Vec<Term> = Vec::with_capacity(terms.len());
        for term in terms {
            let name = term.wanted.name;
            match kept.last_mut() {
                Some(last) if woven.compare(&last.wanted, &term.wanted).is_eq() => last.join(&term),
                _ => kept.push(term),
            }
            names.push((name, kept.len() - 1));
        }
        let place = |name: Name| names.iter().find(|(own, _)| *own == name).map(|&(_, at)| at);

        let mut leader: Option<(u32, usize, Fades)> = None;
        let mut parts: Vec<Part> = Vec::with_capacity(kept.len());
        for (at, Term { wanted, shares }) in kept.into_iter().enumerate() {
            let own = match wanted.fading {
                Fading::Own(fades) | Fading::With(_, fades) => fades,
            };
            // the first of a group leads it (0x398FB0); without one a lexeme follows who it names, if that one plays
            let (weighs_with, fades) = match (wanted.weight_group, wanted.fading) {
                (Some(group), _) => match leader {
                    Some((of, first, fades)) if of == group => (Some(first), fades),
                    _ => {
                        let last = woven.leaders.iter().rev().find(|(of, _)| *of == group);
                        let fades = last.map_or(own, |&(_, fades)| fades);
                        leader = Some((group, at, fades));
                        (None, fades)
                    }
                },
                (None, Fading::With(name, fades)) => (place(name), fades),
                (None, Fading::Own(fades)) => (None, fades),
            };
            let (speed, in_step_with) = match wanted.pace {
                Pace::Own { speed, blend } => ((speed != 1.0).then_some((speed, blend)), None),
                Pace::With(name) => {
                    (None, Some(place(name).expect("animation: a lexeme goes in step with one that plays")))
                }
            };
            blends.extend([fades.comes, fades.goes]);
            parts.push(Part {
                cuts: wanted.cuts,
                manner: wanted.manner,
                starts: wanted.starts,
                speed,
                in_step_with,
                weighs_with,
                fades,
                weight_group: weighs_with.map_or(wanted.weight_group, |leader| parts[leader].weight_group),
                shares,
            });
        }

        let mut objects: Vec<(ObjectId, u8)> = Vec::new();
        for Manner { object, object_role, .. } in parts.iter().map(|part| part.manner) {
            if objects.iter().all(|(one, _)| *one != object) {
                objects.push((object, object_role));
            }
        }
        objects.sort_by_key(|(_, role)| *role);
        Self { cuts: woven.cuts, parts, blends: Blends::new(blends.into_iter()), objects }
    }

    /// How large its tree is, with what stands before it.
    pub fn words(&self) -> usize {
        TREE + TREE_WORDS
            + self.blends.words()
            + self.parts.len() * (RECORD_WORDS + 1)
            + self.objects.len() * HOLDER_WORDS
            + self.parts.iter().map(Part::words).sum::<usize>()
    }

    /// The clips its tree holds, one for each interval of a lexeme.
    pub fn clips(&self) -> impl Iterator<Item = u32> + '_ {
        self.parts.iter().flat_map(|part| &self.cuts[part.cuts.clone()]).map(|cut| cut.clip)
    }

    /// Its tree, all but what its records say (`create_tree`, 0x399410). `order` is what puts objects in order.
    pub fn lay(&self, words: &mut [u32], address: u32, classes: &Classes, order: u32, now: GameTime) {
        let size = 4 * self.words() as u32;
        let room = &mut Room::new(words, address);
        room.put(&[IN_USE, size]);
        let tree = room.leave(TREE_WORDS);
        let blends = self.blends.lay(room, classes);
        let records = room.leave(self.parts.len() * RECORD_WORDS);
        let queue = room.leave(self.parts.len());
        let holders = room.leave(self.objects.len() * HOLDER_WORDS);
        for (n, &(object, role)) in self.objects.iter().enumerate() {
            let holder = holders + (4 * HOLDER_WORDS * n) as u32;
            room.set(holder + 0x80, object.0);
            room.set(holder + 0x84, u32::from(role));
        }

        let mut nodes: Vec<u32> = Vec::with_capacity(self.parts.len());
        for (n, part) in self.parts.iter().enumerate() {
            let (group, comes, goes) = (part.weight_group, blends.at(part.fades.comes), blends.at(part.fades.goes));
            let weighs = match part.weighs_with {
                Some(leader) => Weighs::With { leader: nodes[leader], group, comes, goes },
                None => Weighs::Own { group, comes, goes },
            };
            let plays = Plays {
                cuts: &self.cuts[part.cuts.clone()],
                manner: &part.manner,
                leads: part.in_step_with.is_none(),
                weighs,
                leaves: false,
            };
            let Laid { node, operands } = room.lexeme(classes, &plays, part.operands());
            let mut slot = operands;
            if let Some((speed, blend)) = part.speed {
                let steady = Steady { speed, since: now, at: part.starts.1 };
                let speed = room.steady_speed(classes, blends.at(blend), steady);
                room.set(slot, speed);
                slot += 4;
            }
            // laid as they were said, listed by how they change
            for share in &part.shares {
                let weight = room.steady_weight(classes, blends.at(share.blend), share.weight);
                let before = part.shares.iter().filter(|one| one.blend.order(share.blend).is_lt()).count();
                room.set(slot + 4 * before as u32, weight);
            }
            let record = records + (4 * RECORD_WORDS * n) as u32;
            room.link(node, Link::Record, record);
            room.set(queue + 4 * n as u32, record);
            if let Some(&before) = nodes.last() {
                room.link(before, Link::Next, node);
            }
            nodes.push(node);
        }
        assert!(room.left() == 0, "animation: a tree fills its room");

        for (part, &node) in self.parts.iter().zip(&nodes) {
            if let Some(leader) = part.in_step_with {
                room.link(node, Link::Driver, nodes[leader]);
            }
        }
        // in the order they go on in, the ones in step side by side and who leads them first
        let mut in_time: Vec<usize> = (0..self.parts.len()).collect();
        in_time.sort_by_key(|&n| (self.parts[n].manner.group.unwrap_or(u32::MAX), self.parts[n].in_step_with.is_some()));
        for pair in in_time.windows(2) {
            room.link(nodes[pair[0]], Link::NextInTime, nodes[pair[1]]);
        }
        let head: [u32; TREE_WORDS] = [
            1, // who asked for it has it
            nodes[0],
            nodes[in_time[0]],
            blends.table,
            records,
            queue,
            holders,
            order,
            self.parts.len() as u32,
            self.objects.len() as u32,
            self.blends.count() as u32,
            now.0,
            0,
        ];
        for (n, word) in head.into_iter().enumerate() {
            room.set(tree + 4 * n as u32, word);
        }
    }

    /// Where each lexeme starts: `lexemes` are those of the tree that was laid, in its order.
    pub fn begin<L: Lexeme>(&self, lexemes: impl Iterator<Item = L> + Clone, now: GameTime, begin: impl Fn(L, Begins)) {
        let starts = |lexeme: L, (interval, seconds): (u32, f32)| {
            let weight = weight::settled(lexeme, now);
            let what = Happens::LEXEME_STARTS;
            begin(lexeme, Begins { time: now, what, interval, before: interval, seconds, past: 0.0, weight, stays: false });
        };
        for (part, lexeme) in self.parts.iter().zip(lexemes.clone()).filter(|(part, _)| part.in_step_with.is_none()) {
            starts(lexeme, part.starts);
        }
        // one in step with another is as far into its interval as that one, by how long the two are
        for lexeme in lexemes {
            if let Some(leader) = lexeme.driver() {
                let led = leader.record();
                let share = lexeme.interval(led.interval).length / leader.interval(led.interval).length;
                starts(lexeme, (led.interval, share * led.seconds));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    /// What the original cannot be asked: it stops where these are said (rules 3 to 5 of `check_lexeme_build_026g.py`).
    #[derive(Clone, Copy)]
    enum Said<'a> {
        Clip(&'a Wanted<Cut>),
        Times(&'a Said<'a>, f32),
        Plus(&'a Said<'a>, &'a Said<'a>),
    }

    const EVEN: Blend = Blend::Linear { seconds: 0.3 };

    impl Expression for Said<'_> {
        type Cuts = core::iter::Once<Cut>;

        fn says(self) -> Says<Self> {
            match self {
                Self::Clip(wanted) => {
                    let Wanted { name, cuts, manner, rank, starts, pace, fading, weight_group } = wanted.clone();
                    let cuts = core::iter::once(cuts);
                    Says::Plays(Wanted { name, cuts, manner, rank, starts, pace, fading, weight_group })
                }
                Self::Times(of, weight) => Says::Weighed(*of, Share::new(weight, EVEN).unwrap()),
                Self::Plus(one, other) => Says::Both(*one, *other),
            }
        }
    }

    fn clip(name: u32) -> Wanted<Cut> {
        let nobody = Driver { object: 0, method: 0, role: 0xFF };
        Wanted {
            name: Name(name),
            cuts: Cut { clip: 0x100 * name, id: name, interval: Interval { start: 0.0, length: 1.0 } },
            manner: Manner {
                object: ObjectId(7),
                object_role: 0,
                playback: Playback::Repeats,
                repeats_from: 0,
                time_driver: nobody,
                weight_driver: nobody,
                group: None,
                layer: 0,
                parts: 1,
                unique_id: 0xFF,
                overrides: false,
                forwards: true,
                is_heard: true,
                moves_object: false,
                user_data: 0,
            },
            rank: 0,
            starts: (0, 0.0),
            pace: Pace::Own { speed: 1.0, blend: Blend::Instant },
            fading: Fading::Own(Fades { comes: EVEN, goes: EVEN }),
            weight_group: None,
        }
    }

    fn weights(mix: &Mix) -> Vec<(u32, Vec<f32>)> {
        let weights = |part: &Part| part.shares.iter().map(|share| share.weight).collect();
        mix.parts.iter().map(|part| (mix.cuts[part.cuts.start].id, weights(part))).collect()
    }

    #[test]
    fn what_weighs_nothing_is_left_out_and_nothing_else() {
        let clips = [clip(1), clip(2), clip(3)];
        let [one, two, three] = [0, 1, 2].map(|n| Said::Clip(&clips[n]));
        let (nought, half) = (Said::Times(&one, 0.0), Said::Times(&two, 0.5));
        let two_of_three = Said::Plus(&nought, &half);
        let third = Said::Times(&three, 0.25);
        let all = Said::Plus(&two_of_three, &third);
        assert_eq!(weights(&Mix::of(all)), [(2, vec![0.5]), (3, vec![0.25])]);
        assert_eq!(weights(&Mix::of(Said::Times(&all, 0.5))), [(2, vec![0.25]), (3, vec![0.125])]);
    }

    #[test]
    fn a_lexeme_that_is_said_twice_plays_once_wherever_it_comes_in_order() {
        let clips = [clip(1), clip(2)];
        let [one, two] = [0, 1].map(|n| Said::Clip(&clips[n]));
        let (some, more, rest) = (Said::Times(&one, 0.25), Said::Times(&one, 0.5), Said::Times(&two, 0.25));
        let both = Said::Plus(&some, &rest);
        assert_eq!(weights(&Mix::of(Said::Plus(&both, &more))), [(1, vec![0.75]), (2, vec![0.25])]);
    }

    #[test]
    fn who_follows_a_leader_that_weighs_nothing_has_its_fades() {
        let slow = Blend::Soft { seconds: 0.5, edge: 0.01 };
        let fades = Fades { comes: slow, goes: EVEN };
        let leader = Wanted { fading: Fading::Own(fades), weight_group: Some(3), ..clip(1) };
        let follower = Wanted { fading: Fading::With(Name(1), fades), weight_group: Some(3), ..clip(2) };
        let (leader, follower) = (Said::Clip(&leader), Said::Clip(&follower));
        let nought = Said::Times(&leader, 0.0);
        let mix = Mix::of(Said::Plus(&nought, &follower));
        assert_eq!(mix.parts.len(), 1);
        assert_eq!((mix.parts[0].fades, mix.parts[0].weighs_with), (fades, None));
        assert!(mix.blends.0.contains(&slow));
    }
}
