//! A scene of clips (an `.avs` file): what an object of a map plays, a windmill or a strip of cloth. It is a few targets, of
//! which one plays at a time, each a clip or a mix of clips; one goes on to the next after its time, or plays for ever.
//!
//! A scene is made of its config once ([`Scene::new`], the original's cook 0x3AAFC0), and lies in memory as the game's own
//! did ([`Scene::cooked`]). What a target plays it says in an expression ([`Played::says`], 0x3B5400 and 0x3B57E0), out of
//! which the player's builder makes its tree.
//!
//! Addresses are numbers here, given by who owns the memory: this module only puts them where they belong.

use alloc::vec;
use alloc::vec::Vec;

use crate::blend::Blend;
use crate::clip::Kind;
use crate::lexeme::{Interval, Playback};

/// One interval of a clip, by its place among those the clip is cut into, and the address of the clip's resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub which: u32,
    pub clip: u32,
}

/// A clip that a scene plays, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Its intervals, in the order they play in.
    pub cuts: Vec<Cut>,
    /// How far into them it starts, in seconds.
    pub starts: f32,
    pub speed: f32,
    /// How its speed changes.
    pub speed_blend: Blend,
    /// Those in step with each other.
    pub time_group: Option<u32>,
    /// How it comes into the pose, and goes out of it.
    pub blend: Blend,
    /// Those that come and go together.
    pub weight_group: Option<u32>,
    /// The first of the intervals that repeat, if the config says one.
    pub repeats_from: Option<u32>,
    pub playback: Playback,
    /// The parts of the body it plays on, a bit each.
    pub parts: u32,
    /// `mixing_type` of its config, which nobody reads.
    pub mixing: u32,
}

/// How much of what is in a mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share<N> {
    pub weight: f32,
    pub blend: Blend,
    pub of: N,
}

/// What is mixed, one share at least.
#[derive(Clone, Debug, PartialEq)]
pub struct Mix<N>(Vec<Share<N>>);

impl<N> Mix<N> {
    pub fn new(shares: Vec<Share<N>>) -> Option<Self> {
        (!shares.is_empty()).then_some(Self(shares))
    }
}

/// What a target plays, or a share of a mix.
#[derive(Clone, Debug, PartialEq)]
pub enum Plays<N> {
    Clip(Clip),
    Mix(Mix<N>),
}

/// A node as the config tells it, before its links.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Of which number: objects of maps name one so.
    Target {
        number: u32,
    },
    Clip(Clip),
    Mix,
}

/// A link of the config, from one node into another. What it says beyond its ends hangs on what those are, so it is asked
/// for no more than that.
pub trait Link {
    fn source(&self) -> u32;
    fn destination(&self) -> u32;
    /// From one target to the next: for how many seconds the first one plays.
    fn lasts(&self) -> f32;
    /// Into a mix: how much of it, and how that changes.
    fn weight(&self) -> (f32, Blend);
}

/// What a config says that no scene can be, and of which node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub node: u32,
    pub says: &'static str,
}

fn fault<T>(node: u32, says: &'static str) -> Result<T, Fault> {
    Err(Fault { node, says })
}

/// Which target comes after one, and after how many milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Then {
    after: u32,
    target: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum What {
    Target { number: u32, plays: usize, then: Option<Then> },
    Plays(Plays<usize>),
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    id: u32,
    what: What,
}

/// A whole scene. Every target plays something, every mix has a share, and none is a share of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    nodes: Vec<Node>,
}

/// What the links have said of a node so far.
#[derive(Default)]
struct Joined {
    plays: Option<usize>,
    then: Option<Then>,
    shares: Vec<Share<usize>>,
}

impl Scene {
    pub fn new(told: Vec<(u32, Told)>, links: impl Iterator<Item = impl Link>) -> Result<Self, Fault> {
        let joined = joined(&told, links)?;
        let nodes = told.into_iter().zip(joined).map(|((id, told), joined)| Node::new(id, told, joined));
        let nodes: Vec<Node> = nodes.collect::<Result<_, _>>()?;
        for (at, node) in nodes.iter().enumerate() {
            let same = |other: &Node| other.id == node.id || node.number().is_some() && other.number() == node.number();
            if nodes[..at].iter().any(same) {
                return fault(node.id, "two nodes of one id, or two targets of one number");
            }
        }
        if nodes.iter().all(|node| node.number().is_none()) {
            return fault(0, "a scene without a target");
        }
        match endless(&nodes) {
            Some(node) => fault(node.id, "a mix that is a share of itself"),
            None => Ok(Self { nodes }),
        }
    }

    /// The scene in the game's own layout, from `address` on, where a resource's head ends (108h): the list of its nodes and
    /// the table of its targets by number (four words each), then what those lead to.
    pub fn cooked(&self, address: u32, classes: &Classes) -> Vec<u32> {
        let mut block = Block { address, words: Vec::new(), classes };
        let [listed, table] = [block.leave(LIST), block.leave(LIST)];
        let nodes: Vec<u32> = self.nodes.iter().map(|node| block.leave(node.words())).collect();
        let mut targets = Vec::new();
        for (node, &at) in self.nodes.iter().zip(&nodes) {
            let record = match &node.what {
                What::Target { number, plays, then } => {
                    let number = *number as usize;
                    targets.resize(targets.len().max(number + 1), 0);
                    targets[number] = at;
                    let (lasts, next) = then.map_or((u32::MAX, 0), |then| (then.after, nodes[then.target]));
                    vec![classes.target, node.id, TARGET, nodes[*plays], lasts, next, number as u32]
                }
                What::Plays(Plays::Clip(clip)) => clip.cooked(node.id, &mut block),
                What::Plays(Plays::Mix(Mix(shares))) => {
                    let mut pairs = Vec::with_capacity(shares.len());
                    for share in shares {
                        let blend = block.blend(share.blend);
                        pairs.push([nodes[share.of], block.put(&[share.weight.to_bits(), blend])]);
                    }
                    let [first, end, whose, room] = block.list(&pairs);
                    vec![classes.mix, node.id, MIX, first, end, whose, room]
                }
            };
            block.fill(at, &record);
        }
        let lists = [&nodes, &targets].map(|list| block.list(list.as_chunks::<1>().0));
        block.fill(listed, &lists[0]);
        block.fill(table, &lists[1]);
        block.words
    }
}

/// What the links say of each node.
fn joined(told: &[(u32, Told)], links: impl Iterator<Item = impl Link>) -> Result<Vec<Joined>, Fault> {
    let find = |id| match told.iter().position(|(one, _)| *one == id) {
        Some(at) => Ok(at),
        None => fault(id, "a link names it, and it is not there"),
    };
    let mut joined: Vec<Joined> = told.iter().map(|_| Joined::default()).collect();
    for link in links {
        let (source, destination) = (link.source(), link.destination());
        let (from, to) = (find(source)?, find(destination)?);
        let twice = match (&told[from].1, &told[to].1) {
            (Told::Target { .. }, Told::Target { .. }) => {
                let Some(after) = milliseconds(link.lasts()) else { return fault(source, "it plays for no time") };
                joined[from].then.replace(Then { after, target: to }).is_some()
            }
            (Told::Target { .. }, _) => return fault(source, "a target goes into a target only"),
            (_, Told::Target { .. }) => joined[to].plays.replace(from).is_some(),
            (_, Told::Clip(_)) => return fault(destination, "nothing goes into a clip"),
            (_, Told::Mix) => {
                let (weight, blend) = link.weight();
                joined[to].shares.push(Share { weight, blend, of: from });
                false
            }
        };
        if twice {
            return fault(destination, "two links say the same of a target");
        }
    }
    Ok(joined)
}

/// A node that never comes to an end. One does when all it is mixed of do.
fn endless(nodes: &[Node]) -> Option<&Node> {
    let mut ends = vec![false; nodes.len()];
    for _ in nodes {
        for (at, node) in nodes.iter().enumerate() {
            ends[at] = match &node.what {
                What::Plays(Plays::Mix(Mix(shares))) => shares.iter().all(|share| ends[share.of]),
                What::Target { .. } | What::Plays(Plays::Clip(_)) => true,
            };
        }
    }
    ends.iter().position(|ends| !ends).map(|at| &nodes[at])
}

/// What a node's third word says it is.
pub const TARGET: u32 = 0;
pub const CLIP: u32 = 1;
pub const MIX: u32 = 2;

impl Node {
    fn new(id: u32, told: Told, joined: Joined) -> Result<Self, Fault> {
        let what = match told {
            Told::Target { number } => match joined.plays {
                Some(plays) => What::Target { number, plays, then: joined.then },
                None => return fault(id, "a target that plays nothing"),
            },
            Told::Clip(clip) if clip.cuts.is_empty() => return fault(id, "a clip without an interval"),
            Told::Clip(clip) if clip.repeats_from.is_some_and(|from| from as usize >= clip.cuts.len()) => {
                return fault(id, "a clip that repeats from an interval it does not have");
            }
            Told::Clip(clip) => What::Plays(Plays::Clip(clip)),
            Told::Mix => match Mix::new(joined.shares) {
                Some(mix) => What::Plays(Plays::Mix(mix)),
                None => return fault(id, "a mix of nothing"),
            },
        };
        Ok(Self { id, what })
    }

    /// A target's.
    fn number(&self) -> Option<u32> {
        match self.what {
            What::Target { number, .. } => Some(number),
            What::Plays(_) => None,
        }
    }

    /// How large its record is.
    fn words(&self) -> usize {
        match self.what {
            What::Target { .. } | What::Plays(Plays::Mix(_)) => 7,
            What::Plays(Plays::Clip(_)) => 17,
        }
    }
}

/// Seconds as whole milliseconds, cut off. `u32::MAX` is the game's for a target that nothing comes after.
fn milliseconds(seconds: f32) -> Option<u32> {
    let milliseconds = seconds * 1000.0;
    (milliseconds >= 0.0 && milliseconds < u32::MAX as f32).then_some(milliseconds as u32)
}

/// A number that may not be there, as the game writes it.
fn named(number: Option<u32>) -> u32 {
    number.unwrap_or(u32::MAX)
}

/// What the first word of each kind of thing is: the game knows them by the addresses of their classes.
#[derive(Clone, Copy, Debug)]
pub struct Classes {
    pub target: u32,
    pub clip: u32,
    pub mix: u32,
    /// Whose memory a list says it has. Ours is the scene's own.
    pub allocator: u32,
    pub at_once: u32,
    pub even: u32,
    pub soft: u32,
    /// Of an expression: a clip's lexeme, a weight, one times the other, and two of those together.
    pub lexeme: u32,
    pub weight: u32,
    pub product: u32,
    pub sum: u32,
}

/// Where a list starts, where it ends, whose it is and where its room ends.
const LIST: usize = 4;

/// Memory from an address on, as words.
struct Block<'c> {
    address: u32,
    words: Vec<u32>,
    classes: &'c Classes,
}

impl Block<'_> {
    /// Room for words that are written later, and where it is.
    fn leave(&mut self, count: usize) -> u32 {
        let at = self.address + 4 * self.words.len() as u32;
        self.words.resize(self.words.len() + count, 0);
        at
    }

    fn put(&mut self, words: &[u32]) -> u32 {
        let at = self.leave(words.len());
        self.fill(at, words);
        at
    }

    fn fill(&mut self, at: u32, words: &[u32]) {
        let first = (at - self.address) as usize / 4;
        self.words[first..first + words.len()].copy_from_slice(words);
    }

    fn list<const N: usize>(&mut self, items: &[[u32; N]]) -> [u32; LIST] {
        let first = self.put(items.as_flattened());
        let end = first + 4 * items.as_flattened().len() as u32;
        [first, end, self.classes.allocator, end]
    }

    fn blend(&mut self, blend: Blend) -> u32 {
        match blend {
            Blend::Instant => self.put(&[self.classes.at_once]),
            Blend::Linear { seconds } => self.put(&[self.classes.even, seconds.to_bits()]),
            Blend::Soft { seconds, edge } => self.put(&[self.classes.soft, seconds.to_bits(), edge.to_bits()]),
        }
    }
}

/// What a target plays, down to its clips.
#[derive(Clone, Debug, PartialEq)]
pub struct Played(pub Plays<Played>);

/// An expression in its buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    /// All of it, from the address on that it was made for.
    pub words: Vec<u32>,
    /// Its root, and the word in it that says whose the buffer is.
    pub root: u32,
    pub owner: u32,
}

/// Where an expression goes, and who says what an interval is.
struct Says<'c, L> {
    block: Block<'c>,
    /// Who describes the buffer: every node of an expression names it.
    buffer: u32,
    look: L,
}

impl Played {
    /// The expression of it, which lies at `address` in the buffer that `buffer` describes. `look` says of an interval where
    /// in its clip it is, and what kind of clip that is.
    pub fn says(
        &self,
        address: u32,
        buffer: u32,
        classes: &Classes,
        look: impl FnMut(Cut) -> (Interval, Kind),
    ) -> Expression {
        let mut says = Says { block: Block { address, words: Vec::new(), classes }, buffer, look };
        let root = says.node(self);
        let owner = root + if matches!(self.0, Plays::Clip(_)) { 0x84 } else { 0x1C };
        Expression { words: says.block.words, root, owner }
    }
}

impl<L: FnMut(Cut) -> (Interval, Kind)> Says<'_, L> {
    fn node(&mut self, played: &Played) -> u32 {
        match &played.0 {
            Plays::Clip(clip) => self.clip(clip),
            Plays::Mix(mix) => self.mix(mix),
        }
    }

    fn looked(&mut self, cut: Cut) -> (Cut, Interval, Kind) {
        let (interval, kind) = (self.look)(cut);
        (cut, interval, kind)
    }

    /// Every weight of a mix changes as its first one does: the original reads that one's blend for all of them (0x3B58A8).
    fn mix(&mut self, Mix(shares): &Mix<Played>) -> u32 {
        // a node's class, the three links its builder makes, and one who holds it; at the end whose the buffer is, and that it
        // lies in it and not on somebody's stack
        let (Classes { weight, product, sum, .. }, buffer) = (*self.block.classes, self.buffer);
        let mut before = None;
        for share in shares {
            let (blend, much) = (self.block.blend(shares[0].blend), share.weight.to_bits());
            let weight = self.block.put(&[weight, 0, 0, 0, 1, blend, much, much, buffer, 1]);
            let of = self.node(&share.of);
            let weighed = self.block.put(&[product, 0, 0, 0, 1, of, weight, buffer, 1]);
            before = Some(match before {
                None => weighed,
                Some(before) => self.block.put(&[sum, 0, 0, 0, 1, before, weighed, buffer, 1]),
            });
        }
        before.expect("a mix has a share")
    }

    fn clip(&mut self, clip: &Clip) -> u32 {
        let cuts: Vec<(Cut, Interval, Kind)> = clip.cuts.iter().map(|&cut| self.looked(cut)).collect();
        let (first, seconds) = within(clip.starts, cuts.iter().map(|(_, interval, _)| interval.length))
            .expect("a scene's clip starts in one of its intervals");
        // the clips of one lexeme are of one kind: the original goes by the last one's
        let layer = cuts.last().is_some_and(|(.., kind)| *kind == Kind::Stays);
        // an interval holds its clip twice, for who plays it and for who sees that, and has no number in a world
        let intervals = self.block.leave(0);
        for (cut, interval, _) in &cuts {
            self.block.put(&[cut.clip, cut.clip, u32::MAX, interval.start.to_bits(), interval.length.to_bits()]);
        }
        let blends = [clip.blend, clip.blend, clip.speed_blend].map(|blend| self.block.blend(blend));
        let mut node = [0; 0x90 / 4];
        let mut set = |at: usize, words: &[u32]| node[at / 4..at / 4 + words.len()].copy_from_slice(words);
        set(0, &[self.block.classes.lexeme, 0, 0, 0, 1]);
        // +14h to +20h: nothing drives its time or its weight
        set(0x24, &[self.buffer, intervals, blends[0], blends[1], blends[2]]);
        // +38h to +4Ch: it poses the object there is, and follows nobody. +50h: nothing its maker would know it by
        set(0x50, &[u32::MAX, cuts.len() as u32, first, seconds.to_bits()]);
        set(0x60, &[clip.repeats_from.unwrap_or(0), clip.speed.to_bits(), clip.playback as u32]);
        set(0x6C, &[named(clip.time_group), named(clip.weight_group), u32::from(layer), clip.parts]);
        // like no other's; goes on where the same one plays; forwards; heard; and +80h, it does not move its object
        set(0x7C, &[u32::from_le_bytes([0xFF, 0, 1, 1]), 0]);
        set(0x84, &[self.buffer, 1, 0]);
        self.block.put(&node)
    }
}

impl Clip {
    /// Its node in a scene's memory, and before that what it leads to.
    fn cooked(&self, id: u32, block: &mut Block<'_>) -> Vec<u32> {
        let cuts: Vec<[u32; 1]> = self.cuts.iter().map(|cut| [block.put(&[cut.which, cut.clip])]).collect();
        let [first, end, whose, room] = block.list(&cuts);
        let [speed_blend, blend] = [self.speed_blend, self.blend].map(|blend| block.blend(blend));
        let (starts, speed) = (self.starts.to_bits(), self.speed.to_bits());
        let mut node = vec![block.classes.clip, id, CLIP, named(self.repeats_from), first, end, whose, room];
        node.extend([self.playback as u32, self.parts, self.mixing, starts, speed]);
        node.extend([speed_blend, named(self.time_group), blend, named(self.weight_group)]);
        node
    }
}

/// In which of these lengths a time falls, and how far into it. An end belongs to the interval it ends.
fn within(mut time: f32, lengths: impl Iterator<Item = f32>) -> Option<(u32, f32)> {
    for (at, length) in (0..).zip(lengths) {
        if time <= length {
            return Some((at, time));
        }
        time -= length;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSES: Classes = Classes {
        target: 1,
        clip: 2,
        mix: 3,
        allocator: 4,
        at_once: 5,
        even: 6,
        soft: 7,
        lexeme: 8,
        weight: 9,
        product: 10,
        sum: 11,
    };

    struct Joins(u32, u32);

    impl Link for Joins {
        fn source(&self) -> u32 {
            self.0
        }

        fn destination(&self) -> u32 {
            self.1
        }

        fn lasts(&self) -> f32 {
            1.5
        }

        fn weight(&self) -> (f32, Blend) {
            (0.5, Blend::Linear { seconds: self.0 as f32 })
        }
    }

    fn clip(clip: u32) -> Clip {
        Clip {
            cuts: vec![Cut { which: 0, clip }, Cut { which: 1, clip }],
            starts: 1.25,
            speed: 1.0,
            speed_blend: Blend::Instant,
            time_group: None,
            blend: Blend::Instant,
            weight_group: Some(3),
            repeats_from: None,
            playback: Playback::Repeats,
            parts: u32::MAX,
            mixing: 0,
        }
    }

    fn scene(told: &[(u32, Told)], links: &[(u32, u32)]) -> Result<Scene, Fault> {
        Scene::new(told.to_vec(), links.iter().map(|&(from, to)| Joins(from, to)))
    }

    fn target(number: u32) -> Told {
        Told::Target { number }
    }

    #[test]
    fn a_target_plays_a_clip_and_goes_on_to_the_next() {
        let told = [(7, target(1)), (2, Told::Clip(clip(0x100))), (4, target(0))];
        let scene = scene(&told, &[(2, 7), (2, 4), (7, 4)]).unwrap();
        let words = scene.cooked(0x1000, &CLASSES);
        let word = |at: u32| words[(at as usize - 0x1000) / 4];
        let [list, table] = [word(0x1000), word(0x1010)];
        let [first, clip, second] = [0, 4, 8].map(|at| word(list + at));
        assert_eq!([word(table), word(table + 4)], [second, first]);
        assert_eq!([0, 4, 8, 12, 16, 20, 24].map(|at| word(first + at)), [1, 7, 0, clip, 1500, second, 1]);
        assert_eq!([12, 16, 20].map(|at| word(second + at)), [clip, u32::MAX, 0]);
        assert_eq!(word(word(word(clip + 0x10) + 4)), 1);
    }

    #[test]
    fn a_config_that_is_no_scene_says_where() {
        let faults = |told: &[(u32, Told)], links: &[(u32, u32)]| scene(told, links).unwrap_err().node;
        let clip = || Told::Clip(clip(0x100));
        assert_eq!(faults(&[(1, target(0)), (2, clip())], &[]), 1);
        assert_eq!(faults(&[(1, target(0)), (2, clip())], &[(3, 1)]), 3);
        assert_eq!(faults(&[(1, target(0)), (2, clip())], &[(2, 1), (2, 1)]), 1);
        assert_eq!(faults(&[(1, target(0)), (2, clip()), (2, clip())], &[(2, 1)]), 2);
        assert_eq!(faults(&[(1, target(0)), (2, clip()), (3, target(0))], &[(2, 1), (2, 3)]), 3);
        assert_eq!(faults(&[(1, target(0)), (2, clip()), (3, Told::Mix)], &[(2, 1)]), 3);
        assert_eq!(faults(&[(1, target(0)), (2, Told::Mix), (3, Told::Mix)], &[(2, 1), (3, 2), (2, 3)]), 2);
        assert_eq!(faults(&[(2, clip())], &[]), 0);
    }

    #[test]
    fn an_expression_starts_where_its_config_says() {
        let played = Played(Plays::Mix(
            Mix::new(vec![
                Share { weight: 0.25, blend: Blend::Instant, of: Played(Plays::Clip(clip(0x100))) },
                Share { weight: 0.75, blend: Blend::Linear { seconds: 2.0 }, of: Played(Plays::Clip(clip(0x200))) },
            ])
            .unwrap(),
        ));
        let said =
            played.says(0x1000, 0x40, &CLASSES, |cut| (Interval { start: cut.which as f32, length: 1.0 }, Kind::Moves));
        let word = |at: u32| said.words[(at as usize - 0x1000) / 4];
        assert_eq!((word(said.root), said.owner, word(said.owner)), (11, said.root + 0x1C, 0x40));
        let [one, other] = [0x14, 0x18].map(|at| word(said.root + at));
        assert_eq!([word(one), word(other)], [10, 10]);
        // both weights change as the first one does
        assert_eq!([one, other].map(|product| word(word(word(product + 0x18) + 0x14))), [5, 5]);
        let lexeme = word(other + 0x14);
        assert_eq!([0x54, 0x58, 0x5C].map(|at| word(lexeme + at)), [2, 1, 0.25_f32.to_bits()]);
        assert_eq!(word(word(lexeme + 0x28) + 0x14), 0x200);
    }
}
