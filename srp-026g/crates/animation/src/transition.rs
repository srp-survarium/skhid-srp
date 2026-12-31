//! A player is given another mix. The tree that plays and the tree of what is to play, the target, make a new one: a
//! lexeme of either is in it, with a change for each weight and each speed that is to be another
//! (`n_ary_tree_transition_tree_constructor`, docs/notes/animation-transition.md).
//!
//! [`Transition::write`] pairs the lexemes, decides what becomes of each and writes that into a [`Room`] as it goes. The
//! same walk counts first what the new tree takes, and says whether it is another tree at all, and then writes it.
//! [`Transition::begin`] starts the lexemes once all of them are there.

use alloc::vec::Vec;
use core::cmp::Ordering;

use engine_math::GameTime;

use crate::blend::{Blend, Change};
use crate::clip::Clip;
use crate::events::{self, Happens};
use crate::lexeme::Lexeme;
use crate::order::{Comparison, Identity};
use crate::speed::{self, Speed, Steady};
use crate::tree::{self, ObjectId, Tree};
use crate::weight::{self, Join, Weight};

/// A steady speed or weight, which says how a change to it goes.
pub trait Goal: Copy {
    fn blend(self) -> Blend;
}

/// A lexeme of one of the two trees, with how it comes into a pose and how it goes out of one.
pub trait Mixed: Lexeme<Speed: Goal, Weight: Goal> {
    fn comes(self) -> Blend;
    fn goes(self) -> Blend;
    /// Its clips are meant to play forwards.
    fn forwards(self) -> bool;
}

pub trait Mix: Tree<Lexeme: Mixed> {
    /// Every blend its lexemes, speeds and weights go by, each once, in [`Blend::order`].
    fn blends(&self) -> impl Iterator<Item = Blend>;
}

/// What a lexeme of the new tree is made of.
pub struct NewLexeme<L, N> {
    /// Whose clips, names and groups it has.
    pub of: L,
    /// The new lexeme that leads its weight group, whose blends it goes by.
    pub leader: Option<N>,
    pub leaves: bool,
    /// Others in its time group go by its time.
    pub leads: bool,
    /// How many speeds and weights it has.
    pub operands: usize,
}

/// What a lexeme of the new tree starts from.
#[derive(Clone, Copy, Debug)]
pub struct Start<L> {
    /// The lexeme it goes on from, with that one's movement.
    pub from: Option<L>,
    pub interval: u32,
    pub seconds: f32,
    /// The length of its clip, if it has gone past that.
    pub past: f32,
    pub what: Happens,
}

/// Speeds and weights are written alike, and are told apart by what they are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Speed,
    Weight,
}

/// Where the new tree is written, each thing right after the one before it.
pub trait Room {
    type Lexeme: Mixed;
    /// A lexeme of the new tree.
    type New: Copy;
    /// A speed or a weight of it.
    type Operand: Copy;

    /// A lexeme with its clips and with places for its operands, last in the order they are mixed in.
    fn lexeme(&mut self, lexeme: NewLexeme<Self::Lexeme, Self::New>) -> Self::New;
    fn set_operand(&mut self, lexeme: Self::New, at: usize, operand: Self::Operand);
    fn sort_weights(&mut self, lexeme: Self::New);
    fn start(&mut self, lexeme: Self::New, start: Start<Self::Lexeme>);

    fn speed(&mut self, steady: Steady, blend: Blend) -> Self::Operand;
    fn weight(&mut self, weight: f32, blend: Blend) -> Self::Operand;
    /// A place for a change, whose ends may come after it.
    fn change(&mut self) -> Self::Operand;
    fn set_change(&mut self, change: Self::Operand, of: Of, is: Change<Self::Operand>);
    /// Joined weights with places for `count` of them.
    fn joined(&mut self, join: Join, count: usize) -> Self::Operand;
    fn set_joined(&mut self, joined: Self::Operand, at: usize, part: Self::Operand);
}

/// What the record of a lexeme that starts is made of.
#[derive(Clone, Copy, Debug)]
pub struct Begins {
    pub interval: u32,
    pub seconds: f32,
    pub past: f32,
    pub stays: bool,
    pub what: Happens,
    /// The lists of its clip whose marks at this moment were heard already.
    pub told: u8,
}

/// The new tree when all its lexemes are there and none has started.
pub trait Starting {
    type Tree: Tree<Lexeme: Mixed>;

    fn tree(&mut self) -> &mut Self::Tree;
    fn start(&self, lexeme: LexemeOf<Self>) -> Start<LexemeOf<Self>>;
    fn follow(&mut self, lexeme: LexemeOf<Self>, leader: LexemeOf<Self>);
    fn begin(&mut self, lexeme: LexemeOf<Self>, begins: Begins);
    /// What its clip moves goes on from what the other's has.
    fn move_on_from(&mut self, lexeme: LexemeOf<Self>, from: LexemeOf<Self>);
}

type LexemeOf<S> = <<S as Starting>::Tree as Tree>::Lexeme;

/// A speed of the new tree.
#[derive(Clone, Copy)]
enum Plays<S> {
    /// One of the old ones, this many times as fast.
    Copied { speed: S, times: f32 },
    Steady(Steady, Blend),
}

/// A weight of the new tree.
#[derive(Clone, Copy)]
enum Weighs<L: Lexeme> {
    /// One of the old ones.
    Copied(L::Weight),
    /// All the weights of an old lexeme, multiplied.
    Multiplied(L),
    Steady(f32, Blend),
}

/// In which order a change and its ends lie in the tree. It decides nothing else: the original's is kept so that the
/// trees are the same bytes.
#[derive(Clone, Copy)]
enum Laid {
    ChangeFromTo,
    ChangeToFrom,
    FromToChange,
}

#[derive(Clone, Copy)]
enum Operand<O> {
    One(O),
    /// From now on.
    Changes {
        from: O,
        to: O,
        blend: Blend,
        laid: Laid,
    },
}

/// A speed or a weight as the new tree has it, and whether that is another than what plays.
#[derive(Clone, Copy)]
struct Next<O> {
    is: Operand<O>,
    another: bool,
}

impl<O> Next<O> {
    fn kept(one: O) -> Self {
        Self { is: Operand::One(one), another: false }
    }

    fn at_once(one: O) -> Self {
        Self { is: Operand::One(one), another: true }
    }

    fn over(blend: Blend, from: O, to: O, laid: Laid) -> Self {
        Self { is: Operand::Changes { from, to, blend, laid }, another: true }
    }
}

/// The steady speed that a speed comes to rest at.
fn rests<S: Speed>(speed: S) -> (S, Steady) {
    match speed.kind() {
        speed::Kind::Steady(steady) => (speed, steady),
        speed::Kind::Changing(change) => rests(change.to),
    }
}

/// How a change to a weight goes; joined ones do not say.
fn blend_to<W: Weight + Goal>(weight: W) -> Option<Blend> {
    match weight.kind() {
        weight::Kind::Steady(_) => Some(weight.blend()),
        weight::Kind::Changing(change) => blend_to(change.to),
        weight::Kind::Joined(_) => None,
    }
}

fn number(one: f32, other: f32) -> Ordering {
    one.partial_cmp(&other).unwrap_or(Ordering::Equal)
}

/// Whether two speeds play alike: a change like what it goes to, two changes when both their ends are.
fn alike<S: Speed + Goal>(one: S, other: S) -> bool {
    use speed::Kind::{Changing, Steady};
    match (one.kind(), other.kind()) {
        (Steady(a), Steady(b)) => number(a.speed, b.speed).is_eq() && one.blend().order(other.blend()).is_eq(),
        (Changing(change), Steady(_)) => alike(change.to, other),
        (Steady(_), Changing(change)) => alike(one, change.to),
        (Changing(a), Changing(b)) => alike(a.from, b.from) && alike(a.to, b.to),
    }
}

/// A weight against a steady one that is in no tree.
fn against<W: Weight + Goal>(weight: W, steady: f32, blend: Blend) -> Ordering {
    match weight.kind() {
        weight::Kind::Steady(value) => weight.blend().order(blend).then_with(|| number(value, steady)),
        weight::Kind::Changing(change) => against(change.to, steady, blend),
        weight::Kind::Joined(_) => Ordering::Greater,
    }
}

/// Which of a lexeme's weights is before the other (0x3AF5E0, 0x3AF540, 0x3AF6C0): by blend, then by how much; a
/// change as what it goes to; joined ones last.
pub fn by_weight<W: Weight + Goal>(one: W, other: W) -> Ordering {
    use weight::Kind::{Changing, Joined, Steady};
    match (one.kind(), other.kind()) {
        (_, Steady(value)) => against(one, value, other.blend()),
        (Steady(value), _) => against(other, value, one.blend()).reverse(),
        (Changing(a), Changing(b)) => by_weight(a.from, b.from).then_with(|| by_weight(a.to, b.to)),
        (Changing(_), Joined(_)) => Ordering::Less,
        (Joined(_), Changing(_)) => Ordering::Greater,
        (Joined(a), Joined(b)) => {
            let (count, others) = (one.joined(), other.joined());
            let parts = (0..count.min(others)).map(|at| by_weight(one.part(at), other.part(at)));
            a.cmp(&b).then_with(|| parts.fold(Ordering::Equal, Ordering::then)).then(count.cmp(&others))
        }
    }
}

/// From a number to a weight of the target (0x3A46E0).
fn to_weight<L: Mixed>(from: f32, blend: Blend, to: L::Weight) -> Next<Weighs<L>> {
    let over = blend_to(to).unwrap_or(blend);
    if against(to, from, blend).is_eq() {
        Next::kept(Weighs::Copied(to))
    } else if over.seconds() == 0.0 {
        Next::at_once(Weighs::Copied(to))
    } else {
        Next::over(over, Weighs::Steady(from, over), Weighs::Copied(to), Laid::ChangeToFrom)
    }
}

/// From a weight that plays to 1, as if it were not there (0x3A4580).
fn to_one<L: Mixed>(from: L::Weight, over: Blend) -> Next<Weighs<L>> {
    if against(from, 1.0, over).is_eq() {
        Next::kept(Weighs::Copied(from))
    } else {
        Next::over(over, Weighs::Copied(from), Weighs::Steady(1.0, over), Laid::ChangeFromTo)
    }
}

/// From a weight that plays to one of the target (0x3A4490).
fn to_other<L: Mixed>(from: L::Weight, to: L::Weight, over: Blend) -> Next<Weighs<L>> {
    if over.seconds() == 0.0 {
        Next::at_once(Weighs::Copied(to))
    } else {
        Next::over(over, Weighs::Copied(from), Weighs::Copied(to), Laid::ChangeFromTo)
    }
}

/// All the weights of a lexeme as one.
fn all_of<L: Mixed>(lexeme: L, blend: Blend) -> Weighs<L> {
    match lexeme.weights() {
        0 => Weighs::Steady(1.0, blend),
        1 => Weighs::Copied(lexeme.weight(0)),
        _ => Weighs::Multiplied(lexeme),
    }
}

/// The weights a lexeme of the new tree has, one after another.
#[derive(Clone, Copy)]
enum Weights<L: Mixed> {
    One(Option<Next<Weighs<L>>>),
    /// Those of an old one from `at` on, as they are.
    Copied { of: L, at: usize, another: bool },
    /// Those of a lexeme of both trees, in pairs: from `at` on in the one that plays, from `with` on in the target's.
    Paired { was: L, at: usize, to: L, with: usize },
}

impl<L: Mixed> Iterator for Weights<L> {
    type Item = Next<Weighs<L>>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::One(one) => one.take(),
            Self::Copied { of, at, another } => {
                let weight = (*at < of.weights()).then(|| of.weight(*at))?;
                *at += 1;
                Some(Next { is: Operand::One(Weighs::Copied(weight)), another: *another })
            }
            Self::Paired { was, at, to, with } => loop {
                let over = to.comes();
                let old = (*at < was.weights()).then(|| was.weight(*at));
                let new = (*with < to.weights()).then(|| to.weight(*with));
                let blend = new.map_or(over, |new| blend_to(new).unwrap_or(over));
                let order = match (old, new) {
                    (None, None) => return None,
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (Some(old), Some(new)) if by_weight(old, new).is_eq() => {
                        (*at, *with) = (*at + 1, *with + 1);
                        return Some(Next::kept(Weighs::Copied(old)));
                    }
                    (Some(_), Some(_)) => over.order(blend),
                };
                *at += usize::from(order.is_le());
                *with += usize::from(order.is_ge());
                return Some(match (old, new) {
                    (Some(old), Some(new)) if order.is_eq() => to_other(old, new, blend),
                    (_, Some(new)) if order.is_gt() => to_weight(1.0, blend, new),
                    // a weight that goes at once is not in the new tree, and nobody is told that it went
                    (Some(_), _) if over.seconds() == 0.0 => continue,
                    (Some(old), _) => to_one(old, over),
                    (None, _) => return None,
                });
            },
        }
    }
}

/// The speed of a lexeme of both trees (0x3A4020, 0x3A41C0, 0x3A4330). None is 1.
fn next_speed<L: Mixed>(was: L, to: L, now: GameTime) -> Option<Next<Plays<L::Speed>>> {
    let copied = |speed| Plays::Copied { speed, times: 1.0 };
    let from_now = |speed, at, blend| Plays::Steady(Steady { speed, since: now, at }, blend);
    let at = was.record().seconds;
    Some(match (was.speed(), to.speed()) {
        (None, None) => return None,
        (Some(old), Some(new)) if alike(old, new) => Next::kept(copied(old)),
        (Some(old), None) => {
            let blend = rests(old).0.blend();
            let one = from_now(1.0, at, blend);
            if blend.seconds() == 0.0 {
                // the original does not see this as a change
                Next::kept(one)
            } else {
                Next::over(blend, copied(old), one, Laid::ChangeFromTo)
            }
        }
        (old, Some(new)) => {
            let (rest, steady) = rests(new);
            let blend = rest.blend();
            if blend.seconds() == 0.0 {
                let at = if old.is_some() && to.overrides() { to.record().seconds } else { at };
                Next::at_once(from_now(steady.speed, at, blend))
            } else if let Some(old) = old {
                Next::over(blend, copied(old), copied(new), Laid::ChangeFromTo)
            } else {
                Next::over(blend, from_now(1.0, at, blend), copied(new), Laid::ChangeToFrom)
            }
        }
    })
}

/// Which interval a lexeme is in, and how far.
#[derive(Clone, Copy)]
struct Place {
    interval: u32,
    seconds: f32,
}

impl Place {
    fn of<L: Lexeme>(lexeme: L) -> Self {
        let record = lexeme.record();
        Self { interval: record.interval, seconds: record.seconds }
    }

    /// Where a lexeme is that goes by another's time.
    fn beside<L: Lexeme>(lexeme: L, leader: L) -> Self {
        let Self { interval, seconds } = Self::of(leader);
        let longer = lexeme.interval(interval).length / leader.interval(interval).length;
        Self { interval, seconds: longer * seconds }
    }
}

/// The leader of a time group that is new to the lead, or leads on.
enum Leads<S> {
    /// Nobody led before, or who did stands at its end.
    Anew,
    /// Another lexeme of the target does.
    Another,
    /// From the place the old leader is at, and with a speed made for it unless its own is right.
    On(Place, Option<Next<Plays<S>>>),
}

/// The first lexeme of a time group in the target, which is who leads it.
fn leader_in<T: Tree>(tree: &T, group: u32) -> Option<T::Lexeme> {
    tree::in_time(tree).find(|lexeme| lexeme.group() == Some(group))
}

/// What becomes of a lexeme.
#[derive(Clone, Copy)]
enum Fate<L> {
    /// It is the target's alone.
    Comes(L),
    /// It leads a group of both trees that had nobody like it.
    ComesToLead(L),
    /// Both trees have it.
    Stays { was: L, to: L },
    /// It is not in the target, and begins to go.
    Leaves(L),
    /// It is not in the target, and was going already: it goes on as it is.
    GoesOn(L),
}

impl<L: Mixed> Fate<L> {
    fn of(self) -> L {
        match self {
            Self::Comes(lexeme) | Self::ComesToLead(lexeme) | Self::Leaves(lexeme) | Self::GoesOn(lexeme) => lexeme,
            Self::Stays { to, .. } => to,
        }
    }

    fn leaves(self) -> bool {
        match self {
            Self::Comes(_) | Self::ComesToLead(_) => false,
            Self::Stays { to, .. } => to.leaves(),
            Self::Leaves(_) | Self::GoesOn(_) => true,
        }
    }

    /// Where it goes on by its own time.
    fn place(self) -> Place {
        Place::of(match self {
            Self::Stays { was, to } if !to.overrides() && !was.record().stays => was,
            _ => self.of(),
        })
    }

    /// The lexeme that plays and that it was.
    fn was(self) -> Option<L> {
        match self {
            Self::Comes(_) | Self::ComesToLead(_) => None,
            Self::Stays { was, .. } | Self::Leaves(was) | Self::GoesOn(was) => Some(was),
        }
    }
}

/// Who leads a weight group of the new tree. The others go by its blends.
#[derive(Clone, Copy)]
struct Leader<N> {
    lexeme: N,
    comes: Blend,
    goes: Blend,
    leaves: bool,
}

/// One change of target.
pub struct Transition<'t, T, K> {
    playing: &'t T,
    target: &'t T,
    now: GameTime,
    /// The order of the player's objects.
    rank: K,
    blends: Vec<Blend>,
}

impl<'t, T: Mix, K: Fn(ObjectId) -> u32> Transition<'t, T, K> {
    /// The playing tree has gone on to `now` already.
    pub fn new(playing: &'t T, target: &'t T, now: GameTime, rank: K) -> Self {
        let mut blends: Vec<Blend> = playing.blends().chain(target.blends()).collect();
        blends.sort_unstable_by(|one, other| one.order(*other));
        blends.dedup_by(|one, other| one.order(*other).is_eq());
        Self { playing, target, now, rank, blends }
    }

    /// Those of both trees, each once, in order.
    pub fn blends(&self) -> &[Blend] {
        &self.blends
    }

    /// Writes the lexemes of the new tree. Whether that is another tree than the one that plays.
    pub fn write<R: Room<Lexeme = T::Lexeme>>(&self, room: &mut R) -> bool {
        let another = self.blends.len() != self.playing.blends().count();
        let mut writing = Writing { told: self, room, another };
        writing.trees();
        writing.another
    }

    /// Starts the lexemes of the new tree where [`write`](Self::write) said (0x3A5CE3).
    pub fn begin<N: Starting<Tree: Tree<Lexeme = T::Lexeme>>>(&self, new: &mut N) {
        let lexemes = new.tree().lexemes();
        for lexeme in lexemes.clone() {
            let stands = new.start(lexeme).from.is_some_and(|from| from.record().stays);
            let mut leaders = lexemes.clone().filter(|other| other.leads() && other.group() == lexeme.group());
            if lexeme.group().is_some()
                && !stands
                && let Some(leader) = leaders.next()
                && leader != lexeme
            {
                new.follow(lexeme, leader);
            }
        }
        new.tree().sort_in_time();
        for lexeme in tree::in_time(new.tree()) {
            let start = new.start(lexeme);
            let own = Place { interval: start.interval, seconds: start.seconds };
            // who it goes by is before it, and has started
            let place = lexeme.driver().map_or(own, |leader| Place::beside(lexeme, leader));
            let asked = if start.from.is_some() { own } else { Place { seconds: own.seconds, ..place } };
            let begins = Begins {
                interval: place.interval,
                seconds: place.seconds,
                past: start.past,
                stays: start.from.is_some_and(|from| from.record().stays),
                what: start.what,
                told: self.told(lexeme, asked),
            };
            new.begin(lexeme, begins);
            match start.from {
                Some(from) => new.move_on_from(lexeme, from),
                // It came back to where it stands, and its weights change already: nothing is about to set it anew. The
                // original leaves it what an older tree had there.
                None if start.what == Happens(0) => {
                    let mut record = lexeme.record();
                    record.move_anew(lexeme);
                    lexeme.set_record(record);
                }
                None => {}
            }
        }
    }

    /// Which lists of a new lexeme's clip have a mark at this very moment that was told of the old ones already, a bit
    /// each (0x3A5A00).
    fn told(&self, lexeme: T::Lexeme, at: Place) -> u8 {
        let mark = |event: &events::Event| event.time == self.now && event.what.has(Happens::MARK);
        if !events::ahead(lexeme, at.interval, at.seconds, self.now).is_some_and(|event| mark(&event)) {
            return 0;
        }
        let same = Comparison { include_drivers: false, include_overrides: false };
        let group = lexeme.group();
        let mut told = 0;
        // those without a group are the last ones
        let others = tree::in_time(self.playing).filter(|old| old.group() == group && !old.leaves());
        for old in others {
            if same.compare(lexeme, old, &self.rank).is_eq() {
                return u8::MAX;
            }
            if group.is_none() || at.interval >= old.intervals() {
                continue;
            }
            let mut seconds = old.record().seconds;
            while let Some(event) = events::ahead(old, at.interval, seconds, self.now)
                && event.time == self.now
                && event.seconds != seconds
            {
                told |= in_common(old, event.lists, lexeme, at.interval);
                seconds = event.seconds;
            }
        }
        told
    }
}

/// Some lists of the clip an old lexeme plays, as those of the same name in a new one's (0x3A5820).
fn in_common<L: Lexeme>(old: L, lists: u8, new: L, interval: u32) -> u8 {
    let (played, plays) = (old.clip(old.record().interval), new.clip(interval));
    let (played, plays) = (Clip::new(played.as_ref()), Clip::new(plays.as_ref()));
    let named = played.marks().take(8).enumerate().filter(|(at, _)| lists & 1 << at != 0);
    let bits = named.filter_map(|(_, list)| plays.marks().position(|other| other.name() == list.name()));
    bits.fold(0, |all, at| all | 1_u8.checked_shl(at as u32).unwrap_or(0))
}

struct Writing<'w, 't, T, K, R> {
    told: &'w Transition<'t, T, K>,
    room: &'w mut R,
    another: bool,
}

impl<T: Mix, K: Fn(ObjectId) -> u32, R: Room<Lexeme = T::Lexeme>> Writing<'_, '_, T, K, R> {
    /// The weight groups of both trees, each of which has them in order (0x3A5B90).
    fn trees(&mut self) {
        let playing: Vec<_> = self.told.playing.lexemes().collect();
        let target: Vec<_> = self.told.target.lexemes().collect();
        let together = |one: &T::Lexeme, other: &T::Lexeme| one.weight_group() == other.weight_group();
        let (mut old, mut new) = (playing.chunk_by(together).peekable(), target.chunk_by(together).peekable());
        // none is after all others
        let group = |lexemes: &&[T::Lexeme]| (lexemes[0].weight_group().is_none(), lexemes[0].weight_group());
        loop {
            let order = match (old.peek(), new.peek()) {
                (None, None) => return,
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(old), Some(new)) => group(old).cmp(&group(new)),
            };
            match (old.next_if(|_| order.is_le()), new.next_if(|_| order.is_ge())) {
                (Some(old), Some(new)) => self.both(old, new),
                (Some(old), None) => self.group_leaves(old),
                (None, Some(new)) => self.group_comes(new),
                (None, None) => return,
            }
        }
    }

    /// Whom the others of a group go by: nobody where there is no group.
    fn leading(leader: Leader<R::New>, of: T::Lexeme) -> Option<Leader<R::New>> {
        of.weight_group().is_some().then_some(leader)
    }

    /// 0x3A3750
    fn group_leaves(&mut self, lexemes: &[T::Lexeme]) {
        let Some(leader) = self.leave(lexemes[0], None, false) else { return };
        let leader = Self::leading(leader, lexemes[0]);
        for &lexeme in &lexemes[1..] {
            self.leave(lexeme, leader, false);
        }
    }

    /// 0x3A3BE0
    fn group_comes(&mut self, lexemes: &[T::Lexeme]) {
        let leader = Self::leading(self.come(Fate::Comes(lexemes[0]), None), lexemes[0]);
        for &lexeme in &lexemes[1..] {
            self.come(Fate::Comes(lexeme), leader);
        }
    }

    /// A weight group of both trees (0x3A57A0), or the lexemes of both that have none.
    fn both(&mut self, old: &[T::Lexeme], new: &[T::Lexeme]) {
        let to = new[0];
        if to.weight_group().is_none() {
            let order = Comparison { include_drivers: true, include_overrides: true };
            return self.pair(old, new, order, None, false);
        }
        let rank = &self.told.rank;
        let same = Comparison { include_drivers: false, include_overrides: false };
        let order = Comparison { include_drivers: false, include_overrides: true };
        let was = old.iter().copied().find(|&was| same.compare(was, to, rank).is_eq());
        // few and nearly in order: one after another, equal ones as they came
        let mut rest = Vec::with_capacity(old.len());
        for &old in old.iter().filter(|&&old| order.compare(old, to, rank).is_ne()) {
            rest.insert(rest.partition_point(|&one| order.compare(one, old, rank).is_le()), old);
        }
        let leader = match was {
            Some(was) => {
                self.another |= was.weight_driver().is_some()
                    || to.overrides() && was.record().clip_seconds != to.record().clip_seconds;
                self.stay(was, to, None)
            }
            None => self.come(Fate::ComesToLead(to), None),
        };
        self.pair(&rest, &new[1..], order, Some(leader), was.is_none_or(|was| was.leaves()));
    }

    /// The lexemes of two lists in one order: those that are the same stay (0x3A5620, 0x3A56E0).
    fn pair(
        &mut self,
        old: &[T::Lexeme],
        new: &[T::Lexeme],
        order: Comparison,
        leader: Option<Leader<R::New>>,
        new_leader: bool,
    ) {
        let (mut old, mut new) = (old.iter().copied().peekable(), new.iter().copied().peekable());
        loop {
            let order = match (old.peek(), new.peek()) {
                (None, None) => return,
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(&old), Some(&new)) => order.compare(old, new, &self.told.rank),
            };
            match (old.next_if(|_| order.is_le()), new.next_if(|_| order.is_ge())) {
                (Some(was), Some(to)) => {
                    if was.leaves() && !to.leaves() || new_leader && was.gathers() {
                        self.come_back(was, to, leader);
                    } else {
                        self.stay(was, to, leader);
                    }
                }
                (Some(old), None) => {
                    self.leave(old, leader, new_leader);
                }
                (None, Some(new)) => {
                    self.come(Fate::Comes(new), leader);
                }
                (None, None) => return,
            }
        }
    }

    /// A lexeme goes to nought, or is on its way there; none where that takes no time (0x3A32C0).
    fn leave(
        &mut self,
        lexeme: T::Lexeme,
        leader: Option<Leader<R::New>>,
        new_leader: bool,
    ) -> Option<Leader<R::New>> {
        self.another = true;
        let over = match leader {
            Some(leader) if leader.leaves => leader.goes,
            Some(leader) => leader.comes,
            None => lexeme.goes(),
        };
        if over.seconds() == 0.0 {
            return None;
        }
        let (fate, weights) = if lexeme.leaves() && !new_leader {
            (Fate::GoesOn(lexeme), Weights::Copied { of: lexeme, at: 0, another: false })
        } else {
            let from = all_of(lexeme, leader.map_or(lexeme.comes(), |leader| leader.comes));
            let to_nought = Next::over(over, from, Weighs::Steady(0.0, over), Laid::ChangeFromTo);
            (Fate::Leaves(lexeme), Weights::One(Some(to_nought)))
        };
        Some(self.put(fate, leader, weights))
    }

    /// A lexeme comes from nought (0x3A37A0, 0x3A3C30).
    fn come(&mut self, fate: Fate<T::Lexeme>, leader: Option<Leader<R::New>>) -> Leader<R::New> {
        self.another = true;
        let lexeme = fate.of();
        let over = leader.map_or(lexeme.comes(), |leader| leader.comes);
        let from = Weighs::Steady(0.0, over);
        let weights = match lexeme.weights() {
            _ if over.seconds() == 0.0 => Weights::Copied { of: lexeme, at: 0, another: true },
            0 => Weights::One(Some(Next::over(over, from, Weighs::Steady(1.0, over), Laid::ChangeFromTo))),
            1 => Weights::One(Some(to_weight(0.0, over, lexeme.weight(0)))),
            _ => Weights::One(Some(Next::over(over, from, Weighs::Multiplied(lexeme), Laid::ChangeToFrom))),
        };
        self.put(fate, leader, weights)
    }

    /// A lexeme of both trees (0x3A4CD0, 0x3A5373).
    fn stay(&mut self, was: T::Lexeme, to: T::Lexeme, leader: Option<Leader<R::New>>) -> Leader<R::New> {
        let (from, at) = (was.record(), to.record());
        self.another |= was.comes().order(to.comes()).is_ne()
            || to.overrides() && (from.interval != at.interval || from.seconds != at.seconds);
        self.put(Fate::Stays { was, to }, leader, Weights::Paired { was, at: 0, to, with: 0 })
    }

    /// A lexeme that was going and is in the target, or one whose group has a new leader while its weights change: all
    /// its weights go to all of the target's in one change (0x3A4DCE).
    fn come_back(&mut self, was: T::Lexeme, to: T::Lexeme, leader: Option<Leader<R::New>>) {
        self.another = true;
        let comes = leader.map_or(to.comes(), |leader| leader.comes);
        let going_to = |at| match was.weight(at).kind() {
            weight::Kind::Changing(change) => change.to,
            weight::Kind::Steady(_) | weight::Kind::Joined(_) => was.weight(at),
        };
        let count = to.weights();
        let over = if count == 1 { blend_to(to.weight(0)).unwrap_or(comes) } else { comes };
        let weights = if was.weights() == count && (0..count).all(|at| by_weight(going_to(at), to.weight(at)).is_eq()) {
            Weights::Copied { of: was, at: 0, another: true }
        } else if over.seconds() == 0.0 {
            Weights::Copied { of: to, at: 0, another: true }
        } else {
            Weights::One(Some(Next::over(over, all_of(was, comes), all_of(to, comes), Laid::FromToChange)))
        };
        self.put(Fate::Stays { was, to }, leader, weights);
    }

    /// Writes a lexeme: a speed made for one that leads, the lexeme, and its other operands (0x3A2CE0, 0x3A2790).
    fn put(
        &mut self,
        fate: Fate<T::Lexeme>,
        leader: Option<Leader<R::New>>,
        weights: Weights<T::Lexeme>,
    ) -> Leader<R::New> {
        let (of, was) = (fate.of(), fate.was());
        let group = of.group();
        let led = |group| leader_in(self.told.target, group).is_some();
        let gives_way = matches!(fate, Fate::Leaves(_) | Fate::GoesOn(_)) && group.is_some_and(led);
        let leads = of.leads() && !gives_way;
        let lead = group.filter(|_| leads).map(|group| self.lead(of, group));
        let anew = matches!((&lead, fate), (Some(Leads::Anew), Fate::Comes(_)));
        let (place, made) = match (lead, of.driver()) {
            (Some(Leads::On(place, speed)), _) => (place, speed),
            (None, Some(driver)) => (Place::beside(of, driver), None),
            (_, _) => (fate.place(), None),
        };
        // one that goes by another's time from now on has no speed of its own
        let own = || of.speed().filter(|_| !gives_way).map(|speed| Next::kept(Plays::Copied { speed, times: 1.0 }));
        let speed = match fate {
            _ if made.is_some() => None,
            Fate::Stays { was, to } => next_speed(was, to, self.told.now),
            // nor has one that begins to go while it goes by another's (0x3A3480); one that was going keeps what it has
            Fate::Leaves(_) if of.driver().is_some() => None,
            Fate::Comes(_) | Fate::ComesToLead(_) | Fate::Leaves(_) | Fate::GoesOn(_) => own(),
        };
        let speeds = usize::from(made.is_some() || speed.is_some());
        let made = made.map(|speed| self.speed(speed));
        let leaves = fate.leaves();
        let operands = speeds + weights.count();
        let lexeme = self.room.lexeme(NewLexeme { of, leader: leader.map(|led| led.lexeme), leaves, leads, operands });
        if let Some(speed) = made.or_else(|| speed.map(|speed| self.speed(speed))) {
            self.room.set_operand(lexeme, 0, speed);
        }
        let paired = matches!(weights, Weights::Paired { .. });
        for (at, weight) in weights.enumerate() {
            let weight = self.weight(weight);
            self.room.set_operand(lexeme, speeds + at, weight);
        }
        if paired {
            self.room.sort_weights(lexeme);
        }
        let from = was.or(anew.then_some(of)).filter(|from| !from.leaves() || leaves || !from.record().stays);
        let what = match was {
            None => Happens::LEXEME_STARTS | Happens::WEIGHTS_CHANGE,
            Some(was) if !was.gathers() => Happens::WEIGHTS_CHANGE,
            Some(_) => Happens(0),
        };
        let start = match from.map(Lexeme::record) {
            Some(record) => {
                Start { from, interval: record.interval, seconds: record.seconds, past: record.past, what }
            }
            None => Start { from, interval: place.interval, seconds: place.seconds, past: 0.0, what },
        };
        self.room.start(lexeme, start);
        Leader {
            lexeme,
            comes: leader.map_or(of.comes(), |led| led.comes),
            goes: leader.map_or(of.goes(), |led| led.goes),
            leaves,
        }
    }

    /// The place and the speed of a lexeme that leads a time group: the old leader's, stretched to its own interval,
    /// and from there to its own speed (0x3A28D0).
    fn lead(&self, lexeme: T::Lexeme, group: u32) -> Leads<<T::Lexeme as Lexeme>::Speed> {
        let Transition { playing, target, now, .. } = *self.told;
        let led = playing.lexemes().find(|old| old.driver().is_none() && old.group() == Some(group));
        let Some(was) = led.filter(|was| !was.record().stays) else { return Leads::Anew };
        if leader_in(target, group).is_some_and(|leader| leader != lexeme) {
            return Leads::Another;
        }
        let from = Place::of(if lexeme.overrides() { lexeme } else { was });
        // the original reads past the intervals of the shorter one; all in step with each other have as many
        if from.interval >= lexeme.intervals().min(was.intervals()) {
            return Leads::Anew;
        }
        let longer = lexeme.interval(from.interval).length / was.interval(from.interval).length;
        let times = if lexeme.forwards() == was.forwards() { 1.0 } else { -1.0 } * longer;
        let place = if lexeme.overrides() { from } else { Place { seconds: from.seconds * longer, ..from } };

        let own = lexeme.speed();
        let (speed, blend, at) = own.map_or((1.0, Blend::Instant, 0.0), |own| {
            let (rest, steady) = rests(own);
            (speed::at(own, now), rest.blend(), steady.at)
        });
        let changes = own.is_some_and(|own| matches!(own.kind(), speed::Kind::Changing(_)));
        let same = speed == was.speed().map_or(1.0, |speed| rests(speed).1.speed) * times;
        if (same || changes) && place.seconds == at {
            return Leads::On(place, None);
        }
        let from_now = |speed| Plays::Steady(Steady { speed, since: now, at: place.seconds }, blend);
        let next = if blend.seconds() > 0.0 {
            let from = was.speed().map_or(from_now(1.0), |speed| Plays::Copied { speed, times });
            Next::over(blend, from, from_now(speed), Laid::FromToChange)
        } else {
            Next { is: Operand::One(from_now(speed)), another: changes || !same }
        };
        Leads::On(place, Some(next))
    }

    fn speed(&mut self, speed: Next<Plays<<T::Lexeme as Lexeme>::Speed>>) -> R::Operand {
        self.operand(speed, Of::Speed, |room, speed| match speed {
            Plays::Copied { speed, times } => copy_speed(room, speed, times),
            Plays::Steady(steady, blend) => room.speed(steady, blend),
        })
    }

    fn weight(&mut self, weight: Next<Weighs<T::Lexeme>>) -> R::Operand {
        self.operand(weight, Of::Weight, |room, weight| match weight {
            Weighs::Copied(weight) => copy_weight(room, weight),
            Weighs::Steady(weight, blend) => room.weight(weight, blend),
            Weighs::Multiplied(lexeme) => join(room, Join::Product, lexeme.weights(), |at| lexeme.weight(at)),
        })
    }

    fn operand<O>(&mut self, next: Next<O>, of: Of, write: impl Fn(&mut R, O) -> R::Operand) -> R::Operand {
        self.another |= next.another;
        let room = &mut *self.room;
        let (change, from, to, blend) = match next.is {
            Operand::One(one) => return write(room, one),
            Operand::Changes { from, to, blend, laid } => match laid {
                Laid::ChangeFromTo => {
                    let change = room.change();
                    let from = write(room, from);
                    (change, from, write(room, to), blend)
                }
                Laid::ChangeToFrom => {
                    let change = room.change();
                    let to = write(room, to);
                    (change, write(room, from), to, blend)
                }
                Laid::FromToChange => {
                    let from = write(room, from);
                    let to = write(room, to);
                    (room.change(), from, to, blend)
                }
            },
        };
        room.set_change(change, of, Change { from, to, blend, starts: self.told.now });
        change
    }
}

fn copy_speed<R: Room, S: Speed + Goal>(room: &mut R, speed: S, times: f32) -> R::Operand {
    match speed.kind() {
        speed::Kind::Steady(steady) => room.speed(Steady { speed: times * steady.speed, ..steady }, speed.blend()),
        speed::Kind::Changing(change) => {
            copy_change(room, change, Of::Speed, |room, speed| copy_speed(room, speed, times))
        }
    }
}

fn copy_weight<R: Room, W: Weight + Goal>(room: &mut R, weight: W) -> R::Operand {
    match weight.kind() {
        weight::Kind::Steady(value) => room.weight(value, weight.blend()),
        weight::Kind::Changing(change) => copy_change(room, change, Of::Weight, copy_weight),
        weight::Kind::Joined(how) => join(room, how, weight.joined(), |at| weight.part(at)),
    }
}

fn copy_change<R: Room, O>(
    room: &mut R,
    change: Change<O>,
    of: Of,
    copy: impl Fn(&mut R, O) -> R::Operand,
) -> R::Operand {
    let made = room.change();
    let from = copy(room, change.from);
    let to = copy(room, change.to);
    room.set_change(made, of, Change { from, to, blend: change.blend, starts: change.starts });
    made
}

fn join<R: Room, W: Weight + Goal>(room: &mut R, join: Join, count: usize, part: impl Fn(usize) -> W) -> R::Operand {
    let joined = room.joined(join, count);
    for at in 0..count {
        let part = copy_weight(room, part(at));
        room.set_joined(joined, at, part);
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Blend = Blend::Linear { seconds: 0.1 };
    const LONG: Blend = Blend::Linear { seconds: 0.3 };

    #[derive(Clone, Copy, PartialEq)]
    enum Held {
        Steady(f32, Blend),
        Changing(&'static Held, &'static Held),
        Product(&'static [Held]),
    }

    impl Weight for Held {
        fn kind(self) -> weight::Kind<Self> {
            match self {
                Self::Steady(weight, _) => weight::Kind::Steady(weight),
                Self::Changing(&from, &to) => {
                    weight::Kind::Changing(Change { from, to, blend: LONG, starts: GameTime(0) })
                }
                Self::Product(_) => weight::Kind::Joined(Join::Product),
            }
        }

        fn set_from(self, _: Self) {
            unreachable!()
        }

        fn joined(self) -> usize {
            let Self::Product(of) = self else { unreachable!() };
            of.len()
        }

        fn part(self, at: usize) -> Self {
            let Self::Product(of) = self else { unreachable!() };
            of[at]
        }

        fn set_part(self, _: usize, _: Self) {
            unreachable!()
        }
    }

    impl Goal for Held {
        fn blend(self) -> Blend {
            let Self::Steady(_, blend) = self else { unreachable!() };
            blend
        }
    }

    #[test]
    fn weights_go_by_blend_before_how_much_and_a_change_is_what_it_goes_to() {
        const HALF: Held = Held::Steady(0.5, SHORT);
        const ONE: Held = Held::Steady(1.0, SHORT);
        const LATE: Held = Held::Steady(0.1, LONG);
        let up = Held::Changing(&HALF, &ONE);
        let order = [HALF, ONE, LATE, Held::Product(&[HALF]), Held::Product(&[HALF, ONE]), Held::Product(&[ONE])];
        for (at, &one) in order.iter().enumerate() {
            for (with, &other) in order.iter().enumerate() {
                assert!(by_weight(one, other) == at.cmp(&with), "{at} and {with}");
            }
        }
        assert!(by_weight(up, ONE).is_eq() && by_weight(ONE, up).is_eq() && by_weight(HALF, up).is_lt());
        // two changes are the same only when they come from the same too
        assert!(by_weight(up, Held::Changing(&LATE, &ONE)).is_lt() && by_weight(up, up).is_eq());
    }

    #[test]
    fn a_change_to_a_joined_weight_takes_its_time_from_who_asks() {
        assert_eq!(blend_to(Held::Changing(&Held::Steady(1.0, LONG), &Held::Steady(0.0, SHORT))), Some(SHORT));
        assert_eq!(blend_to(Held::Product(&[])), None);
    }
}
