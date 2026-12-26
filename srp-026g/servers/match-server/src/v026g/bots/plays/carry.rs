//! A man whose order is to carry a thing of the mission ([`Carry`]): he goes to where it is at hand, takes it, brings it where it
//! is to be and puts it down. Of a low place he gets down to it; a desk or a shelf he reaches standing. Where it is at hand is one
//! rule ([`mission::hand::is_at_hand`]) for the floor he makes for and for the moment he begins. Whether it is in his hands is the
//! match's word, which changes what he is told to do; with full hands he neither fires nor runs, as whoever carries a battery.

use super::at_stay::can_go;
use super::crossfire::WALK_M_S;
use super::duty::{Duty, goes_low};
use super::shelter::cover_from;
use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step,
    TargetRef, Vec3,
};
use mission::hand;
use mission::map::Position;
use mission_rule::MotionRow;
use mission_run::refuge::{self, Patience};
use crate::v026g::bots::alert::Gap;
use crate::v026g::bots::rays;

/// What he is to do with the thing now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Carry {
    pub(crate) task: Task,
    /// How long it takes him to take it up or to put it down, seconds.
    pub(crate) takes_s: f32,
    /// How he moves as he does it at a low place, and at a high one; none: he only gets down or stands for `takes_s`.
    pub(crate) low: Option<HandMove>,
    pub(crate) high: Option<HandMove>,
}

/// A motion by which a man takes a thing or puts it down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HandMove {
    /// Of the match's table of motions.
    pub(crate) row: MotionRow,
    /// So long after it begins the thing changes hands, seconds.
    pub(crate) grip_s: f32,
    /// And so long it lasts.
    pub(crate) lasts_s: f32,
}

/// A motion of his hands that he is in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Working {
    moves: HandMove,
    since: u32,
}

impl Working {
    fn goes_on_at(self, now: u32) -> bool {
        now.saturating_sub(self.since) < (self.moves.lasts_s * 1000.0) as u32
    }
}

impl Carry {
    /// Where its next stretch ends: at the first point of his way, or at the place that he is bound for.
    pub(super) fn goes_on_to(&self) -> Option<Vec3> {
        match &self.task {
            Task::Take { way, at } => Some(way.points().first().copied().unwrap_or(*at)),
            Task::Bring { to } => Some(*to),
            Task::Stays => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Task {
    /// It lies at `at`: he goes there through `way` and takes it up.
    Take { way: Way, at: Vec3 },
    /// He has it: he puts it down at `to`.
    Bring { to: Vec3 },
    /// He has nothing more to do with it where he is.
    Stays,
}

/// The points he goes through to the thing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Way {
    /// Of a route of the mission, or none.
    Route(Vec<Vec3>),
    /// In the steps of a player. He may find that he cannot walk a piece of it, which is told to the match ([`State::is_lost`]).
    InSteps(Vec<Vec3>),
}

impl Way {
    fn points(&self) -> &[Vec3] {
        match self {
            Way::Route(points) | Way::InSteps(points) => points,
        }
    }
}

super::num::numbers! { Carry {
    /// He has come to a point of his way when he is this near it, metres.
    PASSES_M = 2.0,
    /// A piece of a player's way that he has not walked in so many times its walking time is one he cannot walk.
    PATIENCE = 2.0,
    /// And never one that he has been at for less than this, seconds.
    LEAST_S = 3.0,
}}

/// He was kept from his way for this long, ms: what he is at then is timed anew.
const KEPT_FROM_IT_MS: u32 = 1_000;

/// He walks on to the floor that he has chosen until he is this near it, metres.
const ARRIVES_M: f32 = 0.3;

/// Floors so much apart in height are not one floor, metres: what a thing lies on may be a floor too, and not one to stand on.
const STEP_M: f32 = 0.35;

/// He gets down to a place that lies less than this over his feet, metres (a pick: under the hip).
const GETS_DOWN_UNDER_M: f32 = 0.6;

/// Where no floor has a thing at hand (it has fallen where nobody gets at it) he makes for it as near as this, metres.
const NEAR_IT_M: f32 = 0.5;

/// Where he gets down from the enemies near him who have a line to him now.
fn cover_from_the_calm(cx: &Ctx) -> Vec3 {
    let near = cx.view.enemies_of(cx.me.side).filter(|foe| foe.alive && foe.feet.distance_xz(cx.me.feet) <= refuge::LOW_M);
    let seers = near.map(|foe| foe.eye()).filter(|&eye| rays::visible(&cx.tactics.world.sight, eye, cx.me.chest()));
    cover_from(&seers.collect::<Vec<_>>(), cx)
}

fn is_at_hand(cx: &Ctx, feet: Vec3, place: Vec3) -> bool {
    let position = |at: Vec3| Position { x: at.x.into(), y: at.y.into(), z: at.z.into() };
    let point = |at: Position| Vec3::new(at.x as f32, at.y as f32, at.z as f32);
    hand::is_at_hand(position(feet), position(place), |from, to| cx.tactics.sees(point(from), point(to)))
}

/// The floor he makes for to have `place` at hand: of those that he can go to, the lowest, and of them the nearest to him. A rim
/// comes last among its like: a man who stands on one steps back from it.
fn floor_for(cx: &Ctx, place: Vec3) -> Option<Vec3> {
    let grid = &cx.tactics.world.grid;
    // Anywhere he may halt round it, it has to be at hand still.
    let round = hand::HANDS_ACROSS_M as f32 - ARRIVES_M;
    let floors: Vec<(bool, Vec3)> = grid
        .floors_in([place.x - round, place.z - round, place.x + round, place.z + round])
        .map(|node| (grid.is_lip(node) || grid.near_lip(node), grid.position(node)))
        .filter(|&(_, at)| at.distance_xz(place) <= round && is_at_hand(cx, at, place))
        .collect();
    let lowest = floors.iter().map(|(_, at)| at.y).min_by(f32::total_cmp)?;
    let mut ranked: Vec<(u32, bool, f32, Vec3)> = floors
        .into_iter()
        .map(|(rim, at)| (((at.y - lowest) / STEP_M) as u32, rim, at.distance_xz(cx.me.feet), at))
        .collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    ranked.into_iter().map(|(.., at)| at).find(|&at| can_go(cx, at))
}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Alarm,
        considerations: Vec::new(),
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Carry,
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

fn given<'a>(cx: &Ctx<'a>) -> Option<&'a Carry> {
    match Duty::now(cx)? {
        Duty::Carry(carry) => Some(carry),
        Duty::Post(_) | Duty::Round(_) | Duty::Follow(_) | Duty::Lead(_) | Duty::LieInWait(_) | Duty::Hunt(_) | Duty::Meet(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct State {
    carry: Carry,
    /// So many points of the way are behind him.
    passed: usize,
    /// Since when he has been at it where he is to be.
    busy_since: Option<u32>,
    /// The motion by which he takes or puts it down. He stands until it ends, whatever he is told of the thing meanwhile.
    working: Option<Working>,
    /// The floor he has chosen to have it at hand from ([`floor_for`]).
    floor: Option<Vec3>,
    /// The piece of a player's way that he is at.
    piece: Option<Piece>,
    /// He could not walk a piece of it.
    is_lost: bool,
    /// Before a stretch among calm enemies.
    patience: Patience,
    /// Where he would go, and where he waits until nobody would notice him on the way there.
    waits: Option<(Vec3, Vec3)>,
}

/// The way from where he was when he began it to the next point of a player's way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    /// The point, counted as [`State::passed`] counts.
    to: usize,
    since: u32,
    /// When he was last at it.
    seen: u32,
    /// How long it may take him, ms.
    patience_ms: u32,
}

impl State {
    fn of(carry: Carry) -> Self {
        Self {
            carry,
            passed: 0,
            busy_since: None,
            working: None,
            floor: None,
            piece: None,
            is_lost: false,
            patience: Patience::default(),
            waits: None,
        }
    }

    /// Where he would go now if nobody noticed him on the way (`root/guides.rs`).
    pub(super) fn wants_a_gap_to(&self) -> Vec<Vec3> {
        self.waits.map(|(to, _)| to).into_iter().collect()
    }

    /// Before the stretch to `to` among calm enemies he waits, out of their sight if he can, for one of them to look or walk
    /// away. None: he goes. He waits for nobody once an enemy searches or fights, and for nobody for ever.
    fn waits_for_a_gap(&mut self, stretch: usize, to: Vec3, cx: &Ctx) -> Option<Intent> {
        let has_to_mind = goes_low(cx) && cx.bot.hunters.is_empty();
        let gap = cx.bot.gaps.iter().find(|(at, _)| *at == to).map(|&(_, gap)| gap);
        let is_free = !has_to_mind || matches!(gap, Some(Gap::Free | Gap::Loud));
        if self.patience.goes(stretch, is_free, cx.now) {
            self.waits = None;
            return None;
        }
        let cover = self.waits.filter(|&(of, _)| of == to).map_or_else(|| cover_from_the_calm(cx), |(_, cover)| cover);
        self.waits = Some((to, cover));
        let stays = Intent::stay().looking(Look::At(to)).crouched();
        let is_there = cx.me.feet.distance_xz(cover) <= ARRIVES_M;
        Some(if is_there { stays } else { Intent::to(cover, Pace::Sneak).within(ARRIVES_M) })
    }

    /// Whoever begins a way, or was taken from it for a while, goes on from the point of it that is nearest to him: its
    /// beginning may lie far from him, and the shortest way there anywhere.
    fn joins_way(&mut self, cx: &Ctx) {
        let Task::Take { way, .. } = &self.carry.task else {
            return;
        };
        let away = |point: &Vec3| (*point - cx.me.feet).length();
        let nearest = way.points().iter().enumerate().min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
        self.passed = nearest.map_or(0, |(at, _)| at);
    }

    /// Whether he has found that he cannot walk a piece of the player's way that `carry` has him take.
    pub(in super::super) fn has_lost_his_way(&self, carry: &Carry) -> bool {
        self.carry == *carry && self.is_lost
    }

    /// Times the piece of the way that ends at `to`, and finds it one he cannot walk when it takes too long.
    fn times_piece(&mut self, to: Vec3, cx: &Ctx) {
        let goes_on = |piece: &Piece| piece.to == self.passed && cx.now.saturating_sub(piece.seen) <= KEPT_FROM_IT_MS;
        let piece = self.piece.filter(goes_on).unwrap_or_else(|| {
            let walking_s = cx.me.feet.distance_xz(to) / WALK_M_S;
            let patience_s = (walking_s * cx.num(n::PATIENCE)).max(cx.num(n::LEAST_S));
            Piece { to: self.passed, since: cx.now, seen: cx.now, patience_ms: (patience_s * 1000.0) as u32 }
        });
        self.is_lost |= cx.now.saturating_sub(piece.since) > piece.patience_ms;
        self.piece = Some(Piece { seen: cx.now, ..piece });
    }

    /// Whether he has been at it long enough at `now` to have done what `carry` asks of him there.
    pub(in super::super) fn has_done_it(&self, carry: &Carry, now: u32) -> bool {
        let takes_s = self.working.map_or(self.carry.takes_s, |working| working.moves.grip_s);
        let takes_ms = (takes_s * 1000.0) as u32;
        self.carry == *carry
            && self
                .busy_since
                .is_some_and(|since| now.saturating_sub(since) >= takes_ms)
    }

    /// The row of the motion that his hands are in at `now`.
    pub(in super::super) fn moves_at(&self, now: u32) -> Option<MotionRow> {
        self.working.filter(|working| working.goes_on_at(now)).map(|working| working.moves.row)
    }

    /// Takes or puts down what belongs at `place` from where it is at hand, and goes there first.
    fn handles(&mut self, place: Vec3, pace: Pace, cx: &Ctx) -> Intent {
        if is_at_hand(cx, cx.me.feet, place) {
            let since = *self.busy_since.get_or_insert(cx.now);
            let stays = Intent::stay().looking(Look::At(place));
            let is_low = place.y - cx.me.feet.y < GETS_DOWN_UNDER_M;
            let moves = if is_low { self.carry.low } else { self.carry.high };
            self.working = moves.map(|moves| Working { moves, since });
            // A motion bends him as far as it needs.
            return if is_low && moves.is_none() { stays.crouched() } else { stays };
        }
        self.busy_since = None;
        self.working = None;
        self.floor = self.floor.filter(|&at| can_go(cx, at)).or_else(|| floor_for(cx, place));
        match self.floor {
            Some(at) => Intent { exact_arrive_m: Some(ARRIVES_M), ..Intent::to(at, pace).within(0.0) },
            None => Intent::to(place, pace).within(NEAR_IT_M),
        }
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if given(cx).is_some() {
        out.extend(cx.candidate(PlayKind::Carry, TargetRef::None, None));
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    let nothing = || Carry {
        task: Task::Stays,
        takes_s: 0.0,
        low: None,
        high: None,
    };
    let mut state = State::of(given(cx).cloned().unwrap_or_else(nothing));
    state.joins_way(cx);
    state
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(carry) = given(cx) else {
        return Step::Done("he has nothing to carry any more");
    };
    if state.carry != *carry {
        let working = state.working;
        *state = State::of(carry.clone());
        state.working = working;
    }
    // The thing has changed hands, and his motion is not over.
    if state.busy_since.is_none() && state.working.is_some_and(|working| working.goes_on_at(cx.now)) {
        return Step::Continue(Intent::stay());
    }
    // Low and quiet where an enemy is near; he jogs once he is clear.
    let low = goes_low(cx);
    let pace = if low { Pace::Sneak } else { Pace::Cruise };
    Step::Continue(match &carry.task {
        Task::Take { way, at } => {
            let points = way.points();
            let is_behind = |point: &&Vec3| cx.me.feet.distance_xz(**point) <= cx.num(n::PASSES_M);
            state.passed += points.iter().skip(state.passed).take_while(is_behind).count();
            let next = points.get(state.passed).copied();
            let to = next.unwrap_or(*at);
            // At the thing he is where he is to be, however long he is at it there.
            let is_there = next.is_none() && is_at_hand(cx, cx.me.feet, *at);
            if matches!(way, Way::InSteps(_)) && !is_there {
                state.times_piece(to, cx);
            }
            let waits = if is_there { None } else { state.waits_for_a_gap(state.passed, next.or(state.floor).unwrap_or(*at), cx) };
            match (waits, next) {
                (Some(waits), _) => waits,
                (None, Some(point)) => Intent::to(point, pace),
                (None, None) => state.handles(*at, pace, cx),
            }
        }
        Task::Bring { to } => {
            let waits = if is_at_hand(cx, cx.me.feet, *to) { None } else { state.waits_for_a_gap(0, *to, cx) };
            waits.unwrap_or_else(|| state.handles(*to, if low { Pace::Sneak } else { Pace::Walk }, cx))
        }
        Task::Stays => Intent::stay().looking(Look::Around).crouched(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::tests::floor;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::tactics::tests::field_with_solids;
    use crate::v026g::bots::view::Place;

    const HIM: Place = 0;
    const THING: Vec3 = Vec3::new(20.0, 0.0, 20.0);
    const HOME: Vec3 = Vec3::new(30.0, 0.0, 20.0);
    /// A desk so high, from x 20 to 21.5 and from z 9 to 11, and a thing on it near its western edge.
    const DESK_M: f32 = 0.9;
    const ON_THE_DESK: Vec3 = Vec3::new(20.3, DESK_M, 10.0);
    const ROUND: Vec3 = Vec3::new(10.0, 0.0, 10.0);

    struct Man {
        s: Scenario,
        state: State,
    }

    impl Man {
        fn told(task: Task) -> Self {
            let mut s = Scenario::field(Mode::Mission);
            s.bot(HIM, 0, Vec3::ZERO);
            let carry = Carry { task, takes_s: 3.0, low: None, high: None };
            s.duty = Some(Duty::Carry(carry.clone()));
            Self {
                s,
                state: State::of(carry),
            }
        }

        fn does_at(&mut self, feet: Vec3, now: u32) -> Intent {
            self.s.view.places[HIM].feet = feet;
            self.s.view.clock = now;
            let cx = self.s.cx(HIM);
            match step(&mut self.state, TargetRef::None, &cx, &mut Rng::new(1)) {
                Step::Continue(intent) => intent,
                Step::Done(why) | Step::Failed(why) => panic!("done: {why}"),
            }
        }

        fn carry(&self) -> Carry {
            let Some(Duty::Carry(carry)) = &self.s.duty else {
                panic!("his duty")
            };
            carry.clone()
        }

        fn has_done_it(&self, now: u32) -> bool {
            self.state.has_done_it(&self.carry(), now)
        }
    }

    /// He never turns: the stretch is shut for as long as the match lasts.
    #[test]
    fn a_man_who_stands_near_and_never_turns_does_not_stop_the_carry() {
        for tick_ms in [25, 20] {
            let mut man = Man::told(Task::Take {
                way: Way::Route(vec![ROUND]),
                at: THING,
            });
            man.s.bot(1, 1, Vec3::new(0.0, 0.0, 8.0));
            man.s.gaps = vec![(ROUND, Gap::Shut)];
            let mut now = 0;
            while !matches!(man.does_at(Vec3::ZERO, now).go, Go::To { at, .. } if at == ROUND) {
                assert_eq!(man.state.wants_a_gap_to(), [ROUND]);
                now += tick_ms;
                assert!(now <= refuge::PATIENCE_MS + tick_ms, "he waits for ever at {tick_ms} ms");
            }
            assert!(now >= refuge::PATIENCE_MS);
            assert!(man.state.wants_a_gap_to().is_empty());
        }
    }

    #[test]
    fn he_sets_out_in_a_gap_and_waits_for_none_once_an_enemy_searches() {
        let take = || Task::Take {
            way: Way::Route(vec![ROUND]),
            at: THING,
        };
        let goes = |intent: Intent| matches!(intent.go, Go::To { at, .. } if at == ROUND);
        let mut man = Man::told(take());
        man.s.bot(1, 1, Vec3::new(0.0, 0.0, 8.0));
        man.s.gaps = vec![(ROUND, Gap::Shut)];
        assert!(!goes(man.does_at(Vec3::ZERO, 0)));
        man.s.gaps = vec![(ROUND, Gap::Free)];
        assert!(goes(man.does_at(Vec3::ZERO, 25)));
        let mut man = Man::told(take());
        man.s.bot(1, 1, Vec3::new(0.0, 0.0, 8.0));
        man.s.hunters = vec![Vec3::new(0.0, 0.0, 8.0)];
        assert!(goes(man.does_at(Vec3::ZERO, 0)));
    }

    #[test]
    fn he_goes_round_by_his_way_and_has_done_it_only_after_his_time_at_the_thing() {
        let mut man = Man::told(Task::Take {
            way: Way::Route(vec![ROUND]),
            at: THING,
        });
        assert!(matches!(man.does_at(Vec3::ZERO, 0).go, Go::To { at, .. } if at == ROUND));
        assert!(matches!(man.does_at(ROUND, 1_000).go, Go::To { at, .. } if at.distance_xz(THING) <= 0.9));
        let down = man.does_at(THING, 2_000);
        assert!(down.go == Go::Stay && down.crouch, "{down:?}");
        assert!(!man.has_done_it(4_999));
        assert!(man.has_done_it(5_000));
    }

    #[test]
    fn what_he_was_down_for_counts_no_more_once_he_is_told_another_thing() {
        let mut man = Man::told(Task::Take {
            way: Way::Route(Vec::new()),
            at: THING,
        });
        man.does_at(THING, 0);
        man.s.duty = Some(Duty::Carry(Carry {
            task: Task::Bring { to: HOME },
            takes_s: 3.0,
            low: None,
            high: None,
        }));
        assert!(!man.has_done_it(10_000));
        assert!(matches!(man.does_at(THING, 10_000).go, Go::To { at, .. } if at.distance_xz(HOME) <= 0.9));
        assert!(!man.has_done_it(10_000));
    }

    #[test]
    fn a_piece_of_a_players_way_that_takes_too_long_is_one_he_cannot_walk() {
        let held_at = Vec3::ZERO;
        let mut man = Man::told(Task::Take { way: Way::InSteps(vec![ROUND]), at: THING });
        let carry = man.carry();
        // Twice the walking time of the piece, and no sooner.
        let patience_ms = (held_at.distance_xz(ROUND) / WALK_M_S * 2.0 * 1000.0) as u32;
        for now in (0..patience_ms).step_by(500) {
            man.does_at(held_at, now);
        }
        assert!(!man.state.has_lost_his_way(&carry));
        man.does_at(held_at, patience_ms + 500);
        assert!(man.state.has_lost_his_way(&carry));
    }

    #[test]
    fn a_short_piece_has_its_least_time_and_a_piece_he_was_kept_from_is_timed_anew() {
        const NEAR: Vec3 = Vec3::new(2.5, 0.0, 0.0);
        let mut man = Man::told(Task::Take { way: Way::InSteps(vec![NEAR]), at: THING });
        let carry = man.carry();
        man.does_at(Vec3::ZERO, 0);
        for now in (500..=3_000).step_by(500) {
            man.does_at(Vec3::ZERO, now);
        }
        assert!(!man.state.has_lost_his_way(&carry), "three seconds at the least");
        // Something else had him for a while: the piece starts over.
        man.does_at(Vec3::ZERO, 10_000);
        assert!(!man.state.has_lost_his_way(&carry));
    }

    #[test]
    fn taken_from_a_players_way_for_a_while_he_goes_on_from_where_he_is() {
        const ON: Vec3 = Vec3::new(16.0, 0.0, 10.0);
        let mut man = Man::told(Task::Take { way: Way::InSteps(vec![Vec3::ZERO, ROUND, ON]), at: THING });
        man.s.view.places[HIM].feet = ROUND;
        man.state = start(TargetRef::None, &man.s.cx(HIM), &mut Rng::new(1));
        assert!(matches!(man.does_at(ROUND, 0).go, Go::To { at, .. } if at == ON));
    }

    #[test]
    fn a_route_is_not_timed_and_neither_is_the_time_down_at_the_thing() {
        for (way, stands) in [(Way::Route(vec![ROUND]), Vec3::ZERO), (Way::InSteps(vec![]), THING)] {
            let mut man = Man::told(Task::Take { way, at: THING });
            let carry = man.carry();
            for now in (0..60_000).step_by(500) {
                man.does_at(stands, now);
            }
            assert!(!man.state.has_lost_his_way(&carry), "{carry:?}");
        }
    }

    #[test]
    fn he_goes_low_where_an_enemy_is_near_and_jogs_once_clear() {
        let mut man = Man::told(Task::Take { way: Way::Route(vec![ROUND]), at: THING });
        man.s.human(1, 1, Vec3::new(8.0, 0.0, 0.0));
        // With a gap for him he sets out at once; how he waits for one has its own tests.
        man.s.gaps = vec![(ROUND, Gap::Free)];
        assert_eq!(man.does_at(Vec3::ZERO, 0).pace, Pace::Sneak);
        man.s.view.places[1].feet = Vec3::new(70.0, 0.0, 30.0);
        assert_eq!(man.does_at(Vec3::ZERO, 1_000).pace, Pace::Cruise);
    }

    #[test]
    fn he_who_begins_a_route_beside_its_end_does_not_walk_to_its_far_end() {
        let far = Vec3::new(2.0, 0.0, 30.0);
        let beside = THING - Vec3::new(2.5, 0.0, 0.0);
        let mut man = Man::told(Task::Take { way: Way::Route(vec![far, ROUND, beside]), at: THING });
        man.s.view.places[HIM].feet = THING - Vec3::new(5.0, 0.0, 0.0);
        man.state = start(TargetRef::None, &man.s.cx(HIM), &mut Rng::new(1));
        let feet = man.s.view.places[HIM].feet;
        assert!(matches!(man.does_at(feet, 0).go, Go::To { at, .. } if at == beside));
    }

    fn desk() -> Vec<mapdata::Triangle> {
        let [west, east, north, south] = [20.0, 21.5, 9.0, 11.0];
        let side = |[x0, z0]: [f32; 2], [x1, z1]: [f32; 2]| {
            let low = [Vec3::new(x0, 0.0, z0), Vec3::new(x1, 0.0, z1)];
            let high = low.map(|at| at + Vec3::new(0.0, DESK_M, 0.0));
            let walker = mapdata::WalkerBehaviour::BySlope;
            [[low[0], low[1], high[1]], [low[0], high[1], high[0]]].map(|v| mapdata::Triangle { v, walker })
        };
        let corners = [[west, north], [east, north], [east, south], [west, south]];
        let sides = (0..4).flat_map(|at| side(corners[at], corners[(at + 1) % 4]));
        floor(west, north, east, south, DESK_M).into_iter().chain(sides).collect()
    }

    /// Where he is sent for what belongs at `place`, on the field with `solids`.
    fn sent_to(task: Task, solids: &[mapdata::Triangle], from: Vec3) -> (Man, Vec3) {
        let mut man = Man::told(task);
        man.s.play_on(field_with_solids(solids, |_| {}));
        let intent = man.does_at(from, 0);
        let Go::To { at, within_m } = intent.go else {
            panic!("he stays at {from:?}: {intent:?}")
        };
        assert_eq!((within_m, intent.exact_arrive_m), (0.0, Some(ARRIVES_M)), "a floor of his own choice");
        (man, at)
    }

    #[test]
    fn a_thing_on_a_desk_is_taken_from_the_floor_beside_it_and_standing() {
        let take = Task::Take { way: Way::Route(Vec::new()), at: ON_THE_DESK };
        let (mut man, at) = sent_to(take, &desk(), Vec3::new(17.0, 0.0, 10.0));
        assert!(at.y < 0.1, "on the floor, not up on the desk: {at:?}");
        // Wherever the walk halts round that floor, it is at hand.
        for eighth in 0..8 {
            let (east, north) = (eighth as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let halts = at + Vec3::new(east, 0.0, north) * ARRIVES_M;
            assert!(is_at_hand(&man.s.cx(HIM), halts, ON_THE_DESK), "{halts:?}");
        }
        let takes = man.does_at(at, 1_000);
        assert!(takes.go == Go::Stay && !takes.crouch, "{takes:?}");
        assert!(man.has_done_it(4_000));
    }

    #[test]
    fn a_thing_is_put_on_a_desk_as_it_is_taken_from_it() {
        let (mut man, at) = sent_to(Task::Bring { to: ON_THE_DESK }, &desk(), Vec3::new(17.0, 0.0, 10.0));
        assert!(at.y < 0.1, "{at:?}");
        assert!(man.does_at(at, 1_000).go == Go::Stay);
    }

    #[test]
    fn a_thing_on_a_high_shelf_and_one_behind_a_wall_are_each_had_from_their_own_side() {
        // The field's wall stands across x 40.
        for (place, from) in [(Vec3::new(39.9, 1.6, 10.0), 35.0), (Vec3::new(40.3, 0.0, 10.0), 39.5)] {
            let (_, at) = sent_to(Task::Bring { to: place }, &[], Vec3::new(from, 0.0, 10.0));
            assert_eq!(at.x > 40.0, place.x > 40.0, "{place:?} from {at:?}");
        }
    }

    #[test]
    fn with_a_motion_it_changes_hands_at_the_grip_and_he_stays_until_the_motion_ends() {
        let row = MotionRow::new(4).expect("a row");
        let mut man = Man::told(Task::Take { way: Way::Route(Vec::new()), at: THING });
        let low = Some(HandMove { row, grip_s: 2.0, lasts_s: 3.5 });
        man.state.carry.low = low;
        if let Some(Duty::Carry(carry)) = &mut man.s.duty {
            carry.low = low;
        }
        let beside = THING - Vec3::new(0.5, 0.0, 0.0);
        man.does_at(beside, 1_000);
        assert_eq!(man.state.moves_at(1_000), Some(row));
        assert!(!man.has_done_it(2_900) && man.has_done_it(3_000));
        if let Some(Duty::Carry(carry)) = &mut man.s.duty {
            carry.task = Task::Bring { to: HOME };
        }
        let stays = man.does_at(beside, 3_100);
        assert_eq!((man.state.moves_at(3_100), stays.go), (Some(row), Go::Stay));
        let walks = man.does_at(beside, 4_600);
        assert_eq!(man.state.moves_at(4_600), None);
        assert_ne!(walks.go, Go::Stay);
    }
}
