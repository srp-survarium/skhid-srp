//! A calm man's round: he goes from stop to stop of his way, stands a while at each, and looks from there at one thing after
//! another. The way is given to him ([`Round`], `Bots::give_duty`), and as long as he has it he is offered nothing that he would
//! rather do.
//!
//! The second man of a pair goes where the first goes, a moment after him, and stands beside him. He knows it as any bot knows
//! where its mates mean to be (`TeamKnowledge::claims_of_others`). A man whose group has lost the man before him goes on by himself
//! ([`Round::follows_only`]); until then he waits for him.
//!
//! Every time and every choice is drawn from numbers of the round's own, so no two men stop, turn or set off together, and a copy of a
//! man's state that is run ahead does what he will do.

use std::collections::VecDeque;

use mission::{Name, Span};
use mission::map::Round as Order;

use super::duty::Duty;
use super::goals::no_way_near;
use super::sentry::Gaze;
use super::{Candidate, Ctx, Family, Has, Intent, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Then, Vec3};
use crate::v026g::bots::drive::STANDS_MPS;
use crate::v026g::bots::know::is_at;
use crate::v026g::bots::view::{Place, PlaceView};

/// A way round, and how a man goes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Round {
    pub(crate) way: Vec<Leg>,
    pub(crate) order: Order,
    /// None: he goes by himself, or before the others.
    pub(crate) behind: Option<Behind>,
}

/// A part of a way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Leg {
    Stop(Stop),
    /// One of these is drawn each time that he comes by, never the same twice in a row.
    Fork(Vec<Vec<Stop>>),
}

impl Leg {
    /// Its stops, of every way of a fork.
    pub(super) fn stops(&self) -> Vec<&Stop> {
        match self {
            Self::Stop(stop) => vec![stop],
            Self::Fork(ways) => ways.iter().flatten().collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stop {
    pub(crate) at: Vec3,
    /// How long he stands here, seconds. None: he walks on.
    pub(crate) wait: Option<Span>,
    /// The things he looks at by turns, each its place on the ground. None: he looks about.
    pub(crate) looks: Vec<Vec3>,
    /// He stands low here while nothing worries him.
    pub(crate) crouches: bool,
    /// The small act that he makes here, for the match to have him shown at it.
    pub(crate) act: Option<Name>,
    /// Whoever of his side is near comes together with him here for a few words.
    pub(crate) meets: bool,
    /// He has his gun at the ready while he stands here, though nothing is wrong.
    pub(crate) gun_ready: bool,
}

impl Stop {
    /// A stop where nothing is done but what the calls after this add.
    pub(crate) fn bare(at: Vec3) -> Self {
        Self { at, wait: None, looks: Vec::new(), crouches: false, act: None, meets: false, gun_ready: false }
    }
}

/// Whom a man goes with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Behind {
    pub(crate) first: Place,
    /// How far he lets him go ahead, metres.
    pub(crate) gap: Span,
}

super::num::numbers! { Round {
    /// A calm man does not walk a shorter way than this, metres (`calm_walk::Gait::lets_go`): a stop as near as that he has come to.
    SHORTEST_M = 4.5,
    /// He is on his way to the next stop when he is this near one that he walks through, metres.
    PASSES_M = 2.0,
    /// The second man sees that the first has gone, and goes, after a time between these two, seconds.
    FOLLOWS_MIN_S = 1.0,
    FOLLOWS_MAX_S = 2.0,
    /// He stands so far beside the first, metres.
    BESIDE_M = 1.6,
}}

/// He lets the key go, and keeps his eyes ahead for his last steps, when he is this near the place where he will stand, metres.
const HALTS_WITHIN_M: f32 = 1.5;
/// The same for a stop that he walks through: nearer than he ever comes to it.
const PASSES_WITHIN_M: f32 = 0.5;

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Round,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if let Some(target) = given(cx).and_then(Round::target) {
        out.extend(cx.candidate(PlayKind::Round, target, None));
    }
}

fn given<'a>(cx: &Ctx<'a>) -> Option<&'a Round> {
    Duty::now(cx).and_then(Duty::round)
}

impl Round {
    /// The play is about the way's first stop. None: the way has none.
    fn target(&self) -> Option<TargetRef> {
        self.stops().next().map(|stop| TargetRef::Point(stop.at))
    }

    /// Every stop, of all its forks.
    fn stops(&self) -> impl Iterator<Item = &Stop> {
        self.way.iter().flat_map(Leg::stops)
    }

    /// He goes by himself from now on if the group does not count on the man before him.
    pub(crate) fn follows_only(&mut self, counts_on: impl Fn(Place) -> bool) {
        self.behind = self.behind.filter(|behind| counts_on(behind.first));
    }

    /// Whether this is the round that he walks by `other`, whoever goes before him.
    fn is_the_way_of(&self, other: &Self) -> bool {
        self.way == other.way && self.order == other.order
    }

    fn nearest(&self, at: Vec3) -> Option<&Stop> {
        let away = |stop: &Stop| (stop.at - at).length();
        self.stops().min_by(|one, other| away(one).total_cmp(&away(other)))
    }
}

/// Where a man was on his round: the stop that he went to or stood at, and what came after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Resume {
    round: Round,
    stop: Stop,
    pass: Pass,
}

impl State {
    pub(in super::super) fn resume(&self) -> Resume {
        Resume { round: self.round.clone(), stop: self.stop.clone(), pass: self.pass.clone() }
    }
}

/// The man before him, once he is in the match.
struct First<'a> {
    him: &'a PlaceView,
    gap: Span,
    /// The stop that he goes to, or stands at. None: he does something else.
    stop: Option<&'a Stop>,
}

fn first<'a>(round: &'a Round, cx: &'a Ctx) -> Option<First<'a>> {
    let Behind { first, gap } = round.behind?;
    let him = cx.view.place(first).filter(|him| him.present)?;
    let claim = cx.team.claims_of_others(cx.me.place, cx.now).find(|claim| claim.who == first);
    let stop = claim.and_then(|claim| round.nearest(claim.at).filter(|stop| is_at(claim.at, stop.at, cx.num(n::SHORTEST_M))));
    Some(First { him, gap, stop })
}

/// The stops that he comes to next.
#[derive(Clone, Debug, PartialEq)]
struct Pass {
    ahead: VecDeque<Stop>,
    /// The way that he took last at each leg.
    forks: Vec<usize>,
    /// Whether he goes the other way round.
    back: bool,
}

impl Pass {
    /// Of one who takes up his round at `stop`: who left off there goes on as he would have gone.
    fn from(resume: Option<&Resume>, round: &Round, stop: &Stop, rng: &mut Rng) -> Self {
        let resume = resume.filter(|resume| resume.stop == *stop && round.is_the_way_of(&resume.round));
        resume.map_or_else(|| Self::begins(round, stop, rng), |resume| resume.pass.clone())
    }

    /// Of one who begins at `stop`.
    fn begins(round: &Round, stop: &Stop, rng: &mut Rng) -> Self {
        let forks = round.way.iter().map(|leg| match leg {
            Leg::Stop(_) => 0,
            Leg::Fork(ways) => rng.below(ways.len()),
        });
        let forks = forks.collect();
        // There and back begins with there.
        let mut pass = Self { ahead: VecDeque::new(), forks, back: true };
        pass.again(round, rng);
        if let Some(his) = pass.ahead.iter().position(|ahead| ahead == stop) {
            pass.ahead.drain(..=his);
        }
        pass
    }

    /// Once round, or once to the other end: from the stop after the one where the last pass ended to its own last.
    fn again(&mut self, round: &Round, rng: &mut Rng) {
        let mut stops: Vec<Stop> = Vec::new();
        for (leg, taken) in round.way.iter().zip(&mut self.forks) {
            match leg {
                Leg::Stop(stop) => stops.push(stop.clone()),
                Leg::Fork(ways) => {
                    *taken = (*taken + 1 + rng.below(ways.len().saturating_sub(1))) % ways.len().max(1);
                    stops.extend(ways.get(*taken).into_iter().flatten().cloned());
                }
            }
        }
        self.back = match round.order {
            Order::OneWay => false,
            Order::EitherWay => rng.below(2) == 1,
            Order::ThereAndBack => !self.back,
        };
        if self.back {
            stops.reverse();
        }
        self.ahead = stops.into();
        match round.order {
            Order::ThereAndBack => drop(self.ahead.pop_front()),
            // A loop ends where it began, whichever way he goes: at its first stop.
            Order::OneWay | Order::EitherWay if !self.back => self.ahead.rotate_left(self.ahead.len().min(1)),
            Order::OneWay | Order::EitherWay => {}
        }
    }

    /// The next stop that is far enough from him to walk to. None: the whole way is about where he is.
    fn next(&mut self, round: &Round, cx: &Ctx, rng: &mut Rng) -> Option<Stop> {
        // The rest of this pass, and one more.
        for _ in 0..2 {
            while let Some(stop) = self.ahead.pop_front() {
                if !is_at(cx.me.feet, stop.at, cx.num(n::SHORTEST_M)) {
                    return Some(stop);
                }
            }
            self.again(round, rng);
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    /// What he was given as he began.
    round: Round,
    numbers: Rng,
    pass: Pass,
    /// The stop that he goes to, or stands at.
    stop: Stop,
    /// Where he stands there.
    spot: Vec3,
    does: Does,
}

#[derive(Clone, Debug, PartialEq)]
enum Does {
    Walks,
    Stands { leaves: Leaves, gaze: Gaze },
}

/// When a man who stands goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaves {
    At(u32),
    /// After the man before him: so long after he saw him go, and once he is so far ahead.
    After { ms: u32, gap_m: f32, saw_him_go: Option<u32> },
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    // A round without stops is not offered.
    let round = given(cx).cloned().unwrap_or(Round { way: Vec::new(), order: Order::OneWay, behind: None });
    let nowhere = Stop::bare(cx.me.feet);
    let stop = first(&round, cx).and_then(|first| first.stop).or_else(|| round.nearest(cx.me.feet));
    let stop = stop.cloned().unwrap_or(nowhere);
    let mut numbers = rng.fork();
    let pass = Pass::from(cx.bot.resumes, &round, &stop, &mut numbers);
    State { round, numbers, pass, spot: stop.at, stop, does: Does::Walks }
}

/// Another round can begin at the same stop, and be about the same target.
pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(round) = given(cx).filter(|round| round.is_the_way_of(&state.round)) else {
        return Step::Done("the round is his no more");
    };
    let first = first(round, cx);
    if state.goes_on(first.as_ref(), cx) {
        let next = match &first {
            _ if state.stays_here() => None,
            Some(first) => first.stop.filter(|stop| **stop != state.stop).cloned(),
            None => state.pass.next(round, cx, &mut state.numbers),
        };
        match next {
            Some(stop) => {
                state.sets_off(stop, first.is_some(), cx);
                if state.is_there(cx) {
                    state.stands(first.as_ref(), cx);
                }
            }
            None => state.stands(first.as_ref(), cx),
        }
    }
    Step::Continue(state.intent(cx))
}

impl State {
    /// The stop at which he stands now.
    pub(super) fn stands_at(&self) -> Option<&Stop> {
        matches!(self.does, Does::Stands { .. }).then_some(&self.stop)
    }

    /// Whether he is through with what he does.
    fn goes_on(&mut self, first: Option<&First>, cx: &Ctx) -> bool {
        match &mut self.does {
            Does::Walks => self.is_there(cx) || no_way_near(cx.bot.no_way_to, self.spot, cx.now),
            Does::Stands { leaves: Leaves::At(time), .. } => cx.now >= *time,
            Does::Stands { leaves: Leaves::After { ms, gap_m, saw_him_go }, .. } => match first {
                None => true,
                Some(First { stop: Some(his), him, .. }) if **his != self.stop => {
                    let saw = *saw_him_go.get_or_insert(cx.now);
                    let left = |man: &PlaceView| man.feet.distance_xz(his.at);
                    // On a short way he is there before he is so far ahead.
                    let is_ahead = left(cx.me) - left(him) >= *gap_m || left(him) < cx.num(n::SHORTEST_M);
                    cx.now >= saw + *ms && is_ahead
                }
                Some(_) => false,
            },
        }
    }

    fn is_there(&self, cx: &Ctx) -> bool {
        let is_within = |metres| is_at(cx.me.feet, self.spot, metres);
        match self.stop.wait {
            Some(_) => is_within(cx.num(n::SHORTEST_M)) && cx.me.speed() <= STANDS_MPS,
            None => is_within(cx.num(n::PASSES_M)),
        }
    }

    /// Whether he has just come to a stop where one stands.
    fn stays_here(&self) -> bool {
        self.does == Does::Walks && self.stop.wait.is_some()
    }

    fn sets_off(&mut self, stop: Stop, follows: bool, cx: &Ctx) {
        self.spot = if follows { beside(stop.at, cx) } else { stop.at };
        (self.stop, self.does) = (stop, Does::Walks);
    }

    fn stands(&mut self, first: Option<&First>, cx: &Ctx) {
        let rng = &mut self.numbers;
        let ms = |seconds: f32| (seconds * 1000.0) as u32;
        let mut drawn = |span: Span| rng.range(span.low as f32, span.high as f32);
        let leaves = match (first, self.stop.wait) {
            (Some(first), _) => {
                let gap_m = drawn(first.gap);
                let follows = rng.range(cx.num(n::FOLLOWS_MIN_S), cx.num(n::FOLLOWS_MAX_S));
                Leaves::After { ms: ms(follows), gap_m, saw_him_go: None }
            }
            (None, Some(wait)) => Leaves::At(cx.now + ms(drawn(wait))),
            // Brief corner/waypoint scan pause (1.0-1.5 s) when a pass-through stop defines looks (`S-12`).
            (None, None) if !self.stop.looks.is_empty() => Leaves::At(cx.now + ms(rng.range(1.0, 1.5))),
            (None, None) => Leaves::At(cx.now),
        };
        self.does = Does::Stands { leaves, gaze: Gaze::begins(&self.stop.looks, cx, rng) };
    }

    /// He goes the plain way there, the same each time: the man behind him goes it too.
    fn goes(&self, then: Then, within_m: f32) -> Intent {
        Intent::to(self.spot, Pace::Calm(then)).within(within_m).way_drawn()
    }

    fn intent(&mut self, cx: &Ctx) -> Intent {
        match &mut self.does {
            Does::Walks if self.stop.wait.is_some() => self.goes(Then::Stands, HALTS_WITHIN_M),
            Does::Walks => self.goes(Then::GoesOn, PASSES_WITHIN_M),
            Does::Stands { gaze, .. } => {
                let look = gaze.rests_on(&self.stop.looks, cx);
                let stays = Intent { pace: Pace::Calm(Then::Stands), ..Intent::stay() }.looking(look);
                if self.stop.crouches && cx.bot.at_peace { stays.crouched() } else { stays }
            }
        }
    }
}

/// Where the second man stands while the first stands `at` a stop: to one side of the way there, or short of it, where he has a floor
/// and nothing between them.
fn beside(at: Vec3, cx: &Ctx) -> Vec3 {
    let (dx, dz) = (at.x - cx.me.feet.x, at.z - cx.me.feet.z);
    let share = cx.num(n::BESIDE_M) / dx.hypot(dz).max(f32::EPSILON);
    let way = Vec3::new(dx * share, 0.0, dz * share);
    let sides = [Vec3::new(-way.z, 0.0, way.x), Vec3::new(way.z, 0.0, -way.x), way * -1.0];
    let spots = sides.into_iter().map(|side| at + side);
    let mut free = spots.filter(|&spot| cx.tactics.clear_step_for(at, spot, cx.now, cx.bot.map_side, false));
    free.next().unwrap_or(at)
}

#[cfg(test)]
mod tests {
    use super::super::Look;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::plays::Go;

    const THINK_MS: u32 = 250;
    const PACE_MPS: f32 = 1.5;
    const WAIT: Span = Span { low: 4.0, high: 15.0 };
    const GATE: Vec3 = Vec3::new(2.0, 0.0, 20.0);
    const FIRE: Vec3 = Vec3::new(35.0, 0.0, 35.0);
    /// The corners of a square on the near side of the field's wall.
    const CORNERS: [Vec3; 4] = [Vec3::new(10.0, 0.0, 32.0), Vec3::new(28.0, 0.0, 32.0), Vec3::new(28.0, 0.0, 12.0), Vec3::new(10.0, 0.0, 12.0)];

    fn stop(at: Vec3) -> Stop {
        Stop { wait: Some(WAIT), looks: vec![GATE, FIRE], ..Stop::bare(at) }
    }

    fn square(order: Order) -> Round {
        Round { way: CORNERS.map(|at| Leg::Stop(stop(at))).into(), order, behind: None }
    }

    /// A stay at a corner of the square.
    #[derive(Clone, Copy, Debug)]
    struct Stay {
        corner: usize,
        from: u32,
        until: u32,
        looked_at: usize,
        at: Vec3,
    }

    struct Man {
        round: Round,
        state: State,
        rng: Rng,
        stays: Vec<Stay>,
        /// What he did, and since when.
        did: Vec<(u32, Did)>,
    }

    /// Where he goes or stands, and where he looks.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Did {
        place: Vec3,
        look: Look,
    }

    impl Did {
        /// But for the step that two men who do the same stand apart.
        fn is_like(self, other: Self) -> bool {
            const STEP_M: f32 = 1.5;
            let looks_alike = match (self.look, other.look) {
                (Look::At(one), Look::At(other)) => one.distance_xz(other) < STEP_M,
                (one, other) => one == other,
            };
            looks_alike && self.place.distance_xz(other.place) < STEP_M
        }
    }

    impl Man {
        fn did_at(&self, time: u32) -> Did {
            self.did.iter().rev().find(|(from, _)| *from <= time).expect("he has begun").1
        }
    }

    /// Men who walk their rounds, in a straight line to wherever they go.
    struct Yard {
        s: Scenario,
        men: Vec<Man>,
        think_ms: u32,
    }

    impl Yard {
        /// Each man begins at the round's first corner.
        fn new(rounds: Vec<Round>, seed: u64) -> Self {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            for place in 0..rounds.len() {
                s.bot(place, 0, CORNERS[0]);
            }
            let men = rounds.into_iter().enumerate().map(|(place, round)| {
                let mut rng = Rng::new(seed + place as u64);
                s.duty = Some(Duty::Round(round.clone()));
                let state = start(round.target().expect("a stop"), &s.cx(place), &mut rng);
                Man { round, state, rng, stays: Vec::new(), did: Vec::new() }
            });
            let men = men.collect();
            Self { s, men, think_ms: THINK_MS }
        }

        fn runs(&mut self, seconds: u32) {
            for _ in 0..seconds * 1000 / self.think_ms {
                for place in 0..self.men.len() {
                    if self.s.view.places[place].alive {
                        self.thinks(place);
                    }
                }
                self.s.view.clock += self.think_ms;
            }
        }

        fn thinks(&mut self, place: Place) {
            let Man { round, state, rng, stays, did } = &mut self.men[place];
            self.s.duty = Some(Duty::Round(round.clone()));
            let target = round.target().expect("a stop");
            let Step::Continue(intent) = step(state, target, &self.s.cx(place), rng) else {
                panic!("the round goes on for ever");
            };
            let now = self.s.view.clock;
            let me = &mut self.s.view.places[place];
            let left = |at: Vec3| at.distance_xz(me.feet);
            let goes = match intent.go {
                Go::To { at, within_m } if left(at) > within_m => (at - me.feet) * (1.0 / left(at)),
                _ => Vec3::ZERO,
            };
            me.velocity = [goes.x * PACE_MPS, goes.z * PACE_MPS];
            me.feet = me.feet + goes * (PACE_MPS * self.think_ms as f32 / 1000.0);
            let claim = match intent.go {
                Go::To { at, .. } => {
                    assert!(intent.way_drawn, "no lane is drawn for him");
                    at
                }
                Go::Stay => {
                    let corner = CORNERS.iter().position(|&corner| corner == state.stop.at).expect("a corner");
                    let looks = usize::from(matches!(intent.look, Look::At(_)));
                    match stays.last_mut().filter(|stay| stay.until == now) {
                        Some(stay) => (stay.until, stay.looked_at) = (now + self.think_ms, stay.looked_at + looks),
                        None => stays.push(Stay { corner, from: now, until: now + self.think_ms, looked_at: looks, at: me.feet }),
                    }
                    me.feet
                }
            };
            did.push((now, Did { place: claim, look: intent.look }));
            self.s.team.claim(place, claim, now);
        }

        fn corners(&self, place: Place) -> Vec<usize> {
            self.men[place].stays.iter().map(|stay| stay.corner).collect()
        }
    }

    #[test]
    fn he_goes_from_stop_to_stop_and_stays_another_time_at_each() {
        let mut yard = Yard::new(vec![square(Order::OneWay)], 1);
        yard.runs(400);
        let corners = yard.corners(0);
        assert!(corners.len() > 12, "{corners:?}");
        assert!(corners.iter().enumerate().all(|(n, &corner)| corner == n % 4), "{corners:?}");
        let stays = &yard.men[0].stays;
        let mut times: Vec<u32> = stays[..stays.len() - 1].iter().map(|stay| stay.until - stay.from).collect();
        assert!(times.iter().all(|time| (4_000..=15_000 + THINK_MS).contains(time)), "{times:?}");
        times.sort_unstable();
        times.dedup();
        assert!(times.len() > corners.len() / 2, "{times:?}");
        for stay in stays {
            assert!(stay.at.distance_xz(CORNERS[stay.corner]) <= HALTS_WITHIN_M, "{stay:?}");
            assert_eq!(stay.looked_at as u32, (stay.until - stay.from) / THINK_MS, "he looks at the stop's things: {stay:?}");
        }
    }

    #[test]
    fn who_left_off_on_his_way_back_goes_on_back_from_there() {
        let round = square(Order::ThereAndBack);
        let stop = stop(CORNERS[2]);
        let mut rng = Rng::new(1);
        let mut pass = Pass::begins(&round, &stop, &mut rng);
        pass.again(&round, &mut rng);
        assert!(pass.back);
        let resume = Resume { round: round.clone(), stop: stop.clone(), pass: pass.clone() };
        assert_eq!(Pass::from(Some(&resume), &round, &stop, &mut rng), pass);
        assert!(!Pass::from(None, &round, &stop, &mut rng).back, "a new man begins with there");
        let elsewhere = self::stop(CORNERS[1]);
        assert!(!Pass::from(Some(&resume), &round, &elsewhere, &mut rng).back, "he is not where he left off");
    }

    #[test]
    fn he_goes_either_way_round_or_there_and_back() {
        let steps = |order| {
            let mut yard = Yard::new(vec![square(order)], 3);
            yard.runs(1_200);
            let corners = yard.corners(0);
            corners.windows(2).map(|pair| (pair[1] + 4 - pair[0]) % 4).collect::<Vec<_>>()
        };
        let either = steps(Order::EitherWay);
        let rounds: Vec<&[usize]> = either.chunks_exact(4).collect();
        assert!(rounds.iter().all(|round| *round == [1; 4] || *round == [3; 4]), "{either:?}");
        assert!([1, 3].iter().all(|way| rounds.iter().any(|round| round[0] == *way)), "{either:?}");
        let back = steps(Order::ThereAndBack);
        assert!(back.len() > 12 && back.chunks_exact(3).enumerate().all(|(n, way)| way == [[1; 3], [3; 3]][n % 2]), "{back:?}");
    }

    #[test]
    fn he_walks_through_a_stop_without_a_wait_and_past_one_too_near_to_walk_to() {
        let mut round = square(Order::OneWay);
        let Leg::Stop(through) = &mut round.way[1] else { panic!("no stop") };
        through.wait = None;
        round.way[3] = Leg::Stop(stop(CORNERS[2] + Vec3::new(-2.0, 0.0, 0.0)));
        let mut yard = Yard::new(vec![round], 1);
        yard.runs(200);
        let corners = yard.corners(0);
        assert!(corners.len() > 6 && corners.iter().enumerate().all(|(n, &corner)| corner == [0, 2][n % 2]), "{corners:?}");
    }

    /// The second stop is right above the first.
    #[test]
    fn a_stop_on_the_floor_above_is_not_where_he_stands_already() {
        let landing = CORNERS[0] + Vec3::new(0.0, 3.0, 0.0);
        let way = vec![Leg::Stop(stop(CORNERS[0])), Leg::Stop(stop(landing))];
        let mut yard = Yard::new(vec![Round { way, order: Order::OneWay, behind: None }], 1);
        yard.runs(20);
        assert_eq!(yard.men[0].did.last().expect("he has begun").1.place, landing);
    }

    #[test]
    fn he_stands_low_at_a_stop_that_has_him_low_and_upright_on_his_way() {
        let mut round = square(Order::OneWay);
        let Leg::Stop(low) = &mut round.way[0] else { panic!("no stop") };
        low.crouches = true;
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, CORNERS[0]);
        s.duty = Some(Duty::Round(round.clone()));
        let mut rng = Rng::new(1);
        let target = round.target().expect("a stop");
        let mut state = start(target, &s.cx(0), &mut rng);
        assert_eq!(state.stands_at(), None, "he has not stopped yet");
        let Step::Continue(stays) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("over") };
        assert_eq!(state.stands_at().map(|stop| stop.at), Some(CORNERS[0]));
        assert!(stays.crouch);
        s.view.clock += 20_000;
        let Step::Continue(walks) = step(&mut state, target, &s.cx(0), &mut rng) else { panic!("over") };
        assert_eq!(state.stands_at(), None);
        assert!(!walks.crouch);
    }

    #[test]
    fn at_a_fork_he_never_goes_the_same_way_twice_in_a_row() {
        let [first, one, last, other] = CORNERS.map(stop);
        let way = vec![Leg::Stop(first), Leg::Fork(vec![vec![one], vec![other]]), Leg::Stop(last)];
        let mut yard = Yard::new(vec![Round { way, order: Order::OneWay, behind: None }], 5);
        yard.runs(600);
        let taken: Vec<usize> = yard.corners(0).into_iter().filter(|corner| [1, 3].contains(corner)).collect();
        assert!(taken.len() > 5 && taken.windows(2).all(|pair| pair[0] != pair[1]), "{taken:?}");
    }

    /// Two men of one round, the second behind the first.
    fn pair(seed: u64) -> Yard {
        let gap = Span { low: 1.0, high: 3.0 };
        let second = Round { behind: Some(Behind { first: 0, gap }), ..square(Order::EitherWay) };
        Yard::new(vec![square(Order::EitherWay), second], seed)
    }

    #[test]
    fn the_second_man_goes_where_the_first_goes_a_moment_later_and_stands_beside_him() {
        for seed in 0..5 {
            let mut yard = pair(seed * 10);
            yard.runs(400);
            let ends = yard.s.view.clock;
            let [first, second] = [0, 1].map(|place| &yard.men[place].stays);
            assert!(second.len() > 10 && first.len() - second.len() <= 1, "{} and {} stays", first.len(), second.len());
            for (n, (first, second)) in first.iter().zip(second).enumerate() {
                assert_eq!(first.corner, second.corner);
                // At the end of the test he may still stand there.
                assert!(second.until == ends || second.until >= first.until + 1_000, "he goes too soon: {first:?} {second:?}");
                // They begin the match at one place.
                if n > 0 {
                    assert!(second.from > first.from, "he stops too soon: {first:?} {second:?}");
                    let apart = first.at.distance_xz(second.at);
                    assert!((0.8..=4.0).contains(&apart), "{apart} m apart: {first:?} {second:?}");
                }
            }
        }
    }

    /// The first dies. The second does not go on before his group knows it.
    #[test]
    fn who_has_lost_the_man_before_him_goes_on_by_himself() {
        let mut yard = pair(7);
        yard.runs(60);
        yard.s.view.places[0].alive = false;
        let before = yard.men[1].stays.len();
        yard.runs(60);
        assert!(yard.men[1].stays.len() <= before + 1, "he knows it: {:?}", yard.men[1].stays);
        yard.men[1].round.follows_only(|_| false);
        yard.runs(120);
        assert!(yard.men[1].stays.len() > before + 3, "{:?}", yard.men[1].stays);
    }

    /// It begins at the same corner, and he is far from there.
    #[test]
    fn he_leaves_his_round_for_another_one_and_joins_that_where_he_is() {
        let mut yard = Yard::new(vec![square(Order::OneWay)], 1);
        while yard.corners(0).last() != Some(&2) {
            yard.runs(1);
        }
        let [first, _, third, _] = CORNERS.map(|corner| Leg::Stop(stop(corner)));
        let other = Round { way: vec![first, third], order: Order::ThereAndBack, behind: None };
        yard.s.duty = Some(Duty::Round(other.clone()));
        let Man { state, rng, .. } = &mut yard.men[0];
        let target = other.target().expect("a stop");
        assert!(matches!(step(state, target, &yard.s.cx(0), rng), Step::Done(_)));
        *state = start(target, &yard.s.cx(0), rng);
        yard.men[0].round = other;
        let before = yard.corners(0).len();
        yard.runs(200);
        let corners = yard.corners(0).split_off(before - 1);
        assert!(corners.len() > 3 && corners.iter().enumerate().all(|(n, &corner)| corner == [2, 0][n % 2]), "{corners:?}");
    }

    /// Two men with the same state, whose bots draw other numbers meanwhile and think at other times: what one does, the other does.
    #[test]
    fn a_copy_of_him_run_ahead_does_what_he_then_does() {
        const AHEAD_S: u32 = 20;
        let nothing_to_see = |mut round: Round| {
            for leg in &mut round.way {
                let Leg::Stop(stop) = leg else { panic!("no stop") };
                stop.looks.clear();
            }
            round
        };
        for seed in 0..100 {
            let men = || {
                let mut yard = pair(seed * 10);
                if seed % 2 == 0 {
                    yard = Yard::new(yard.men.into_iter().map(|man| nothing_to_see(man.round)).collect(), seed * 10);
                }
                yard.runs(30 + seed as u32 % 60);
                yard
            };
            let (mut man, mut copy) = (men(), men());
            let from = man.s.view.clock;
            for (place, his) in copy.men.iter_mut().enumerate() {
                his.rng = Rng::new(1_000 + place as u64);
            }
            copy.think_ms = 150;
            man.runs(AHEAD_S);
            copy.runs(AHEAD_S);
            for (his, copys) in man.men.iter().zip(&copy.men) {
                let times = (from..from + AHEAD_S * 1000).step_by(50);
                let differ_ms = times.filter(|&time| !his.did_at(time).is_like(copys.did_at(time))).count() * 50;
                assert!(differ_ms <= 2_000, "{differ_ms} ms of {AHEAD_S} s, seed {seed}");
            }
        }
    }

    #[test]
    fn a_stop_that_he_finds_no_way_to_does_not_hold_him() {
        let mut round = square(Order::OneWay);
        round.way[1] = Leg::Stop(Stop { wait: None, ..stop(CORNERS[1]) });
        let mut yard = Yard::new(vec![round], 1);
        yard.s.no_way_to = vec![(CORNERS[1], u32::MAX)];
        yard.runs(100);
        assert_eq!(yard.corners(0)[..2], [0, 2]);
    }

    #[test]
    fn his_round_is_the_first_thing_he_would_do_while_it_is_his() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, CORNERS[0]);
        s.duty = Some(Duty::Round(square(Order::OneWay)));
        assert_eq!(s.candidates(0)[0].kind, PlayKind::Round);
        s.duty = None;
        assert!(s.candidates(0).iter().all(|candidate| candidate.kind != PlayKind::Round));
        assert!(matches!(s.run(0, PlayKind::Round, TargetRef::Point(CORNERS[0]), 1, 100, 1.5)[..], [Step::Done(_)]));
    }
}
