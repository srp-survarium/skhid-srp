//! A man whose order is to carry a thing of the mission ([`Carry`]): he goes to it, gets down at it, brings it where it is to be
//! and gets down again. Whether it is in his hands is the match's word, which changes what he is told to do; with full hands he
//! neither fires nor runs, as whoever carries a battery.

use super::crossfire::WALK_M_S;
use super::duty::Duty;
use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step,
    TargetRef, Vec3,
};

/// What he is to do with the thing now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Carry {
    pub(crate) task: Task,
    /// How long he is down to take it up or to put it down, seconds.
    pub(crate) down_s: f32,
}

impl Carry {
    /// Where its next stretch ends: at the first point of his way, or at the place that he is bound for.
    pub(super) fn goes_on_to(&self) -> Option<Vec3> {
        match &self.task {
            Task::Take { way, at } => Some(way.first().copied().unwrap_or(*at)),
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
    /// He gets down when he is this near the thing, or the place for it, metres.
    AT_M = 1.0,
    /// A piece of a player's way that he has not walked in so many times its walking time is one he cannot walk.
    PATIENCE = 2.0,
    /// And never one that he has been at for less than this, seconds.
    LEAST_S = 3.0,
}}

/// He was kept from his way for this long, ms: what he is at then is timed anew.
const KEPT_FROM_IT_MS: u32 = 1_000;

/// He makes for a place this near the thing, metres: he is there before his legs halt.
const WITHIN_M: f32 = 0.5;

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
        Duty::Post(_) | Duty::Round(_) | Duty::Follow(_) | Duty::Lead(_) | Duty::LieInWait(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct State {
    carry: Carry,
    /// So many points of the way are behind him.
    passed: usize,
    /// Since when he is down where he is to be.
    down_since: Option<u32>,
    /// The piece of a player's way that he is at.
    piece: Option<Piece>,
    /// He could not walk a piece of it.
    is_lost: bool,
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
            down_since: None,
            piece: None,
            is_lost: false,
        }
    }

    /// Whoever was taken from a player's way for a while goes on from the point of it that is nearest to him: its beginning
    /// may lie far behind him, and the shortest way back to it anywhere.
    fn joins_way(&mut self, cx: &Ctx) {
        let Task::Take { way: Way::InSteps(points), .. } = &self.carry.task else {
            return;
        };
        let away = |point: &Vec3| (*point - cx.me.feet).length();
        let nearest = points.iter().enumerate().min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)));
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

    /// Whether he has been down long enough at `now` to have done what `carry` asks of him there.
    pub(in super::super) fn has_got_down(&self, carry: &Carry, now: u32) -> bool {
        let down_ms = (self.carry.down_s * 1000.0) as u32;
        self.carry == *carry
            && self
                .down_since
                .is_some_and(|since| now.saturating_sub(since) >= down_ms)
    }

    fn goes_down(&mut self, at: Vec3, pace: Pace, cx: &Ctx) -> Intent {
        if cx.me.feet.distance_xz(at) > cx.num(n::AT_M) {
            self.down_since = None;
            return Intent::to(at, pace).within(WITHIN_M);
        }
        self.down_since.get_or_insert(cx.now);
        Intent::stay().looking(Look::At(at)).crouched()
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
        down_s: 0.0,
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
        *state = State::of(carry.clone());
    }
    Step::Continue(match &carry.task {
        Task::Take { way, at } => {
            let points = way.points();
            let is_behind = |point: &&Vec3| cx.me.feet.distance_xz(**point) <= cx.num(n::PASSES_M);
            state.passed += points.iter().skip(state.passed).take_while(is_behind).count();
            let next = points.get(state.passed).copied();
            let to = next.unwrap_or(*at);
            // At the thing he is where he is to be, however long he is down there.
            let is_there = next.is_none() && cx.me.feet.distance_xz(*at) <= cx.num(n::AT_M);
            if matches!(way, Way::InSteps(_)) && !is_there {
                state.times_piece(to, cx);
            }
            match next {
                Some(point) => Intent::to(point, Pace::Cruise),
                None => state.goes_down(*at, Pace::Cruise, cx),
            }
        }
        Task::Bring { to } => state.goes_down(*to, Pace::Walk, cx),
        Task::Stays => Intent::stay().looking(Look::Around).crouched(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::view::Place;

    const HIM: Place = 0;
    const THING: Vec3 = Vec3::new(20.0, 0.0, 0.0);
    const HOME: Vec3 = Vec3::new(40.0, 0.0, 0.0);
    const ROUND: Vec3 = Vec3::new(10.0, 0.0, 10.0);

    struct Man {
        s: Scenario,
        state: State,
    }

    impl Man {
        fn told(task: Task) -> Self {
            let mut s = Scenario::field(Mode::Mission);
            s.bot(HIM, 0, Vec3::ZERO);
            let carry = Carry { task, down_s: 3.0 };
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

        fn has_got_down(&self, now: u32) -> bool {
            self.state.has_got_down(&self.carry(), now)
        }
    }

    #[test]
    fn he_goes_round_by_his_way_and_has_got_down_only_after_his_time_at_the_thing() {
        let mut man = Man::told(Task::Take {
            way: Way::Route(vec![ROUND]),
            at: THING,
        });
        assert!(matches!(man.does_at(Vec3::ZERO, 0).go, Go::To { at, .. } if at == ROUND));
        assert!(matches!(man.does_at(ROUND, 1_000).go, Go::To { at, .. } if at == THING));
        let down = man.does_at(THING, 2_000);
        assert!(down.go == Go::Stay && down.crouch, "{down:?}");
        assert!(!man.has_got_down(4_999));
        assert!(man.has_got_down(5_000));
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
            down_s: 3.0,
        }));
        assert!(!man.has_got_down(10_000));
        assert!(matches!(man.does_at(THING, 10_000).go, Go::To { at, .. } if at == HOME));
        assert!(!man.has_got_down(10_000));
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
}
