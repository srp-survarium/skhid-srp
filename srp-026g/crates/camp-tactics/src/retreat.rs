//! When a group stops standing where it only gets killed, who goes to the safe ground when, and when it dares come out again.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::{Spot, is_within};

/// Fire at them counts for this long as one exchange.
const FIRE_MS: u32 = 10_000;
/// Two deaths this near to each other in time are a pattern.
const LOSSES_MS: u32 = 30_000;
/// A shooter who waits is remembered for this long at his spot.
const WAITS_MS: u32 = 120_000;
/// So near to each other two believed places of a shooter are one spot, metres: what a man moves behind one cover.
const SAME_SPOT_M: f32 = 8.0;
/// A group that is losing gives ground only while it is fought: trouble no older than this.
const FOUGHT_MS: u32 = 20_000;
/// Once it has given ground it stays at least so long, and only leaves after so long without trouble. Without both it would
/// walk out to the same shooter again.
const HOLDS_MS: u32 = 90_000;
const QUIET_MS: u32 = 60_000;
/// Two men look at where the shots came from for so long.
const LOOKS_MS: u32 = 45_000;
/// The one who calls it reacts after so long, and the others within this spread of their own: no two move as one.
const REACTS_MS: u32 = 500;
const SPREAD_MS: u32 = 1_000;
/// The second half goes so much later: the first moves while these still fight from where they are.
const COVERS_MS: u32 = 4_000;
/// A man whose gun reaches the shooter answers him for so long, and then comes in too.
const ANSWERS_MS: u32 = 30_000;
/// A man who has had a foe close stays to fight him until this long after.
const TURNS_BACK_MS: u32 = 3_000;

/// How easily a group gives ground, as its author has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nerve {
    Quick,
    #[default]
    Steady,
    Stubborn,
}

/// What it takes to make a group of this nerve give ground.
struct Limits {
    /// So many shots from beyond their reach.
    far_shots: usize,
    /// So many of them dead to someone they could not answer, or to the same spot.
    deaths: usize,
    /// So many hundredths of its first number left is half a group gone; with the boss dead or with more foes than men, the
    /// share that is enough is higher by the usual.
    left_percent: usize,
}

impl Nerve {
    fn limits(self) -> Limits {
        match self {
            Self::Quick => Limits { far_shots: 1, deaths: 2, left_percent: 65 },
            Self::Steady => Limits { far_shots: 2, deaths: 2, left_percent: 50 },
            Self::Stubborn => Limits { far_shots: 4, deaths: 3, left_percent: 35 },
        }
    }
}

/// Why it gives ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Fire from where most of its guns do no harm.
    Outranged,
    /// Deaths to someone whom they cannot answer, or who waits at one spot.
    PickedOff,
    Losing,
}

/// A man of the group who stands, as his mates have him.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Man {
    pub id: usize,
    pub at: Spot,
    /// As far as he fires the gun in his hands, metres.
    pub reach_m: f32,
    pub is_hurt: bool,
    /// He is on the safe ground already.
    pub is_inside: bool,
    /// He never leaves his post, or has another errand that stands above this one: the run to the radio.
    pub stays: bool,
    /// He sees a foe so near that turning his back would be his death.
    pub has_foe_close: bool,
}

/// What the group knows at one time.
#[derive(Clone, Copy, Debug)]
pub struct Situation<'a> {
    pub now_ms: u32,
    /// Those it counts on: who died unseen is one of them until he is found or missed.
    pub men: &'a [Man],
    pub boss_is_dead: bool,
    /// How many enemies it believes there are.
    pub foes: usize,
}

/// What one man is to do. A man with no order does as ever.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// To the safe ground, and there into cover from this believed place.
    FallBack { from: Spot },
    /// To look at where the shots came from.
    Look { at: Spot },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shot {
    at_ms: u32,
    from: Spot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Death {
    at_ms: u32,
    /// Where they believe it was done from; None: nobody knows.
    from: Option<Spot>,
    /// One of them saw who did it and could have shot back.
    was_answerable: bool,
}

/// When one man sets out, and what holds him back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sets {
    out_ms: u32,
    fought_ms: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Stands,
    Back {
        cause: Cause,
        since_ms: u32,
        trouble_ms: u32,
        from: Spot,
        men: BTreeMap<usize, Sets>,
    },
    Looks {
        since_ms: u32,
        from: Spot,
        pair: Vec<usize>,
    },
}

/// A man on his way to safety goes from cover to cover, each no farther than this, metres, and each this much nearer.
pub const HOP_M: f32 = 12.0;
const GAINS_M: f32 = 3.0;

/// The cover to go to next from `at` towards `goal`, of these that the shooter does not see. None: no cover helps him on,
/// and he runs for it.
pub fn next_cover(at: Spot, goal: Spot, covers: impl IntoIterator<Item = Spot>) -> Option<Spot> {
    let gains = |cover: &Spot| at.metres_to(*cover) <= HOP_M && cover.metres_to(goal) <= at.metres_to(goal) - GAINS_M;
    covers.into_iter().filter(gains).min_by(|one, other| one.metres_to(goal).total_cmp(&other.metres_to(goal)))
}

/// What one group has been through, and where it is with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Retreat {
    nerve: Nerve,
    /// The most men it has had: losses are counted against that.
    first: usize,
    shots: Vec<Shot>,
    deaths: Vec<Death>,
    /// The time of the latest shot or death that it has not weighed yet.
    news_ms: Option<u32>,
    /// Where the latest of them came from.
    last_from: Option<Spot>,
    phase: Phase,
}

impl Retreat {
    pub fn new(nerve: Nerve) -> Self {
        Self { nerve, ..Self::default() }
    }

    /// Why it has given ground; None: it has not.
    pub fn cause(&self) -> Option<Cause> {
        match self.phase {
            Phase::Back { cause, .. } => Some(cause),
            Phase::Stands | Phase::Looks { .. } => None,
        }
    }

    /// A shot came at one of them, from where he takes it to be.
    pub fn is_shot_at(&mut self, at_ms: u32, from: Spot) {
        // Several men hear one shot.
        if self.shots.iter().any(|shot| shot.at_ms == at_ms) {
            return;
        }
        self.shots.push(Shot { at_ms, from });
        (self.news_ms, self.last_from) = (Some(at_ms), Some(from));
    }

    /// They have learnt that one of them is dead.
    pub fn loses(&mut self, at_ms: u32, from: Option<Spot>, was_answerable: bool) {
        self.deaths.push(Death { at_ms, from, was_answerable });
        self.news_ms = Some(at_ms);
        self.last_from = from.or(self.last_from);
    }

    /// What its men are to do now, and whether it has just given ground: somebody is to call it.
    pub fn step(&mut self, now: &Situation) -> (BTreeMap<usize, Order>, bool) {
        self.first = self.first.max(now.men.len());
        self.shots.retain(|shot| is_within(now.now_ms, shot.at_ms, FIRE_MS));
        self.deaths.retain(|death| is_within(now.now_ms, death.at_ms, WAITS_MS));
        let news = self.news_ms.take();
        let mut is_called = false;
        match &mut self.phase {
            Phase::Back { since_ms, trouble_ms, from, .. } => {
                if let Some(at_ms) = news {
                    *trouble_ms = at_ms;
                    *from = self.last_from.unwrap_or(*from);
                }
                let has_held = !is_within(now.now_ms, *since_ms, HOLDS_MS);
                if has_held && !is_within(now.now_ms, *trouble_ms, QUIET_MS) {
                    self.phase = looks(now, *from);
                    // What happened before is over: only something new sends them in again.
                    self.shots.clear();
                    self.deaths.clear();
                }
            }
            Phase::Stands | Phase::Looks { .. } => {
                // Only news gives a reason: nothing that was weighed before sends them back.
                let reason = news.and_then(|_| self.reason(now));
                if let Some((cause, from)) = reason {
                    self.phase = falls_back(now, cause, from);
                    is_called = true;
                } else if let Phase::Looks { since_ms, .. } = self.phase {
                    if !is_within(now.now_ms, since_ms, LOOKS_MS) {
                        self.phase = Phase::Stands;
                    }
                }
            }
        }
        (self.orders(now), is_called)
    }

    /// Why it should give ground now, and where the trouble is that it goes from.
    fn reason(&self, now: &Situation) -> Option<(Cause, Spot)> {
        let limits = self.nerve.limits();
        let is_beyond_most = |from: Spot| {
            let short = now.men.iter().filter(|man| man.at.metres_to(from) > man.reach_m).count();
            short * 2 > now.men.len()
        };
        let mut far = self.shots.iter().rev().filter(|shot| is_beyond_most(shot.from));
        if let Some(latest) = far.next()
            && far.count() + 1 >= limits.far_shots
        {
            return Some((Cause::Outranged, latest.from));
        }

        let unanswered = self.deaths.iter().filter(|death| !death.was_answerable && is_within(now.now_ms, death.at_ms, LOSSES_MS));
        let same_spot = |from: Spot| {
            let there = self.deaths.iter().filter(|death| death.from.is_some_and(|other| other.metres_to(from) <= SAME_SPOT_M));
            there.count() >= limits.deaths
        };
        let waited_at = self.deaths.iter().rev().filter_map(|death| death.from).find(|&from| same_spot(from));
        if let Some(from) = waited_at.or_else(|| self.last_from.filter(|_| unanswered.count() >= limits.deaths)) {
            return Some((Cause::PickedOff, from));
        }

        let is_fought = self.shots.iter().map(|shot| shot.at_ms).chain(self.deaths.iter().map(|death| death.at_ms));
        let is_fought = is_fought.into_iter().any(|at_ms| is_within(now.now_ms, at_ms, FOUGHT_MS));
        let left = now.men.len() * 100;
        let is_left_at_most = |percent: usize| left <= self.first * percent;
        let is_losing = is_left_at_most(limits.left_percent)
            || now.boss_is_dead && is_left_at_most(limits.left_percent + 17)
            || now.foes > now.men.len() && is_left_at_most(limits.left_percent + 25);
        let from = self.last_from.filter(|_| is_fought && is_losing)?;
        Some((Cause::Losing, from))
    }

    fn orders(&mut self, now: &Situation) -> BTreeMap<usize, Order> {
        match &mut self.phase {
            Phase::Stands => BTreeMap::new(),
            Phase::Looks { from, pair, .. } => now
                .men
                .iter()
                .filter(|man| !man.stays)
                .map(|man| (man.id, if pair.contains(&man.id) { Order::Look { at: *from } } else { Order::FallBack { from: *from } }))
                .collect(),
            Phase::Back { cause, since_ms, from, men, .. } => {
                let mut orders = BTreeMap::new();
                for man in now.men.iter().filter(|man| !man.stays) {
                    // One who has joined since sets out at once.
                    let sets = men.entry(man.id).or_insert(Sets { out_ms: now.now_ms, fought_ms: None });
                    if man.has_foe_close {
                        sets.fought_ms = Some(now.now_ms);
                    }
                    let fights = sets.fought_ms.is_some_and(|at_ms| is_within(now.now_ms, at_ms, TURNS_BACK_MS));
                    let answers = *cause == Cause::Outranged
                        && !man.is_hurt
                        && man.at.metres_to(*from) <= man.reach_m
                        && is_within(now.now_ms, *since_ms, ANSWERS_MS);
                    if now.now_ms >= sets.out_ms && !fights && !answers {
                        orders.insert(man.id, Order::FallBack { from: *from });
                    }
                }
                orders
            }
        }
    }
}

/// The hurt set out first, then whoever is nearest to safety; the second half waits and covers.
fn falls_back(now: &Situation, cause: Cause, from: Spot) -> Phase {
    let mut order: Vec<&Man> = now.men.iter().filter(|man| !man.stays).collect();
    // Who is farthest from the shooter has the safest way and goes first; who is nearest to him covers it.
    order.sort_by(|a, b| {
        let key = |man: &Man| (!man.is_inside, !man.is_hurt);
        key(a).cmp(&key(b)).then(b.at.metres_to(from).total_cmp(&a.at.metres_to(from))).then(a.id.cmp(&b.id))
    });
    let first_half = order.len().div_ceil(2);
    let sets = order.iter().enumerate().map(|(rank, man)| {
        let own = u32::try_from(man.id).unwrap_or(0).wrapping_mul(373) % SPREAD_MS;
        let waits = if rank < first_half || man.is_hurt || man.is_inside { 0 } else { COVERS_MS };
        (man.id, Sets { out_ms: now.now_ms.saturating_add(REACTS_MS + own + waits), fought_ms: None })
    });
    Phase::Back { cause, since_ms: now.now_ms, trouble_ms: now.now_ms, from, men: sets.collect() }
}

/// Two men go and look, if enough are left to spare two; otherwise the group simply takes up its life again.
fn looks(now: &Situation, from: Spot) -> Phase {
    let mut fit: Vec<&Man> = now.men.iter().filter(|man| !man.stays && !man.is_hurt).collect();
    if fit.len() < 3 {
        return Phase::Stands;
    }
    fit.sort_by(|a, b| a.at.metres_to(from).total_cmp(&b.at.metres_to(from)).then(a.id.cmp(&b.id)));
    Phase::Looks { since_ms: now.now_ms, from, pair: fit.iter().take(2).map(|man| man.id).collect() }
}
