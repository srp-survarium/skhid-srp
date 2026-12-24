//! Play 16, late denial (the battery modes; players' word, 2026-10-14):
//! in the last minutes, with the score close or behind, take batteries out
//! of the enemy's container and drop them there. Their count falls (the
//! statistics take one off the other team when a battery is taken out), so
//! a narrow lead turns; dropped batteries can be taken back, so it pays only
//! near the end. The worked example of `player_bots_research.md` B6.
//!
//! Steps: go there (crouched for the last metres), use (bit 21) to take
//! one, drop it (bit 22) at once, the next one; the last is carried away
//! ([OB4]); given up after a few uses that take nothing.
//!
//! [OB4] A battery taken out with more than `drop_within_s` left, or the
//! container's last, is carried away: the play ends and the carrier's
//! Collect brings it home (`collect::State::Bring`, the carrier's way home
//! and its stranded and trapped clocks), as after a Raid's steal. Live
//! 2026-12-04 (335cec5f) a denial took two of the container's five
//! batteries 65-69 s before the end, dropped both there, and they were back
//! in it 45 s before the end. On the rev-84 bench (24 Batteries matches of
//! 900 s, 1b6e897ae) every battery a denial dropped with 94 s or more left
//! was back 16-122 s later (16 of 16), and every one dropped with 15 s or
//! less left was still out at the end (3 of 3). Within `drop_within_s`, with
//! another left, it is dropped by the container and the next taken, as
//! before. The time the play is offered stays (its considerations), but not
//! once even a sprint the whole way there and one use cannot reach the
//! container before the end ([`timing`]): such a take never steals, and a
//! running denial that falls too late ends.

use super::{
    Candidate, Ctx, Explain, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Score, SlotKey, Step,
    TargetRef, Vec3, considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::nav_log;
use crate::v026g::drive::key;

super::num::numbers! { LateDenial {
    REACH_M = 2.0,
    SNEAK_M = 5.0,
    USE_EVERY_S = 1.2,
    USE_NEAR_M = 1.6,
    TRIES = 4.0,
    /// [OB4] A battery taken out with at most this many seconds left is dropped by the container and the next taken; with
    /// more it is carried away. Rev-84 bench (24 Batteries matches of 900 s, 1b6e897ae, A arm of
    /// `private/live-1204-analysis/scripts/OBJ/objective-steals-v3.py`): of the 22 batteries denials dropped by the
    /// container, the 3 dropped with 10-15 s left were out at the end; every one dropped with 94 s or more left was put
    /// back, 16-122 s after it was taken (14 of them after the thief died within 20 s).
    DROP_WITHIN_S = 15.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            // 0 above 4 minutes left, full in the last two; a team far
            // behind reads the time left as up to half
            // (`Input::TimeLeftBehind`): from 8 minutes left at 3 points
            // behind (in the owner's match of 2026-10-16 the bots 1-5
            // behind came to it only at 740 s of 922).
            Consideration::new(
                Input::TimeLeftBehind,
                0.0,
                240.0,
                Curve::Piecewise {
                    points: vec![(0.0, 1.0), (0.5, 1.0), (0.75, 0.3), (1.0, 0.0)],
                },
            ),
            // High behind or level, 0 two ahead.
            Consideration::new(
                Input::ScoreGap,
                -3.0,
                2.0,
                Curve::Piecewise {
                    points: vec![(0.0, 1.0), (0.6, 0.9), (0.8, 0.3), (1.0, 0.0)],
                },
            ),
            considerations::near(150.0),
            Consideration::new(Input::EnemiesNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
            considerations::health_above(0.35),
            considerations::modifier(Input::Aggression, 0.5),
            considerations::cooldown(20.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::LateDenial,
    family: Family::Push,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: true,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// Retry interval for `State::Drop` if the initial `key::DROP` press was missed, ms (matches `collect::LET_GO_AGAIN_MS`).
const DROP_AGAIN_MS: u32 = 2_500;

/// [OB4] The end of a denial that took a battery out to carry away (more than `drop_within_s` left, or the container's
/// last): its Collect brings it home ([`step`]).
const CARRIED_AWAY: &str = "took one out: carries it away";

/// [OB4] The end of a denial that cannot reach the container before the end ([`Timing::beats_the_end`]).
const TOO_LATE: &str = "too late: the end comes before the container";

/// [OB4] A denial's timing from where the bot stands to the container at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Timing {
    /// The walk there, metres (`Ctx::path_dist`).
    way_m: f32,
    /// The least time the take can come in, seconds: the walk sprinted the whole way (the game data's sprint speed,
    /// `kin::Kinematics::sprint`) and one use (`use_every_s`). A walk with fights on it only takes longer.
    least_s: f32,
}

impl Timing {
    /// Whether the take can still come before the end with `time_left_s` left.
    fn beats_the_end(self, time_left_s: f32) -> bool {
        time_left_s >= self.least_s
    }
}

/// [OB4] The bot's [`Timing`] to their container at `at`.
fn timing(cx: &Ctx, at: Vec3) -> Timing {
    let way_m = cx.path_dist(at);
    let least_s = way_m / cx.tuning.kin.sprint.max(0.1) + cx.num(n::USE_EVERY_S);
    Timing { way_m, least_s }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() {
        return;
    }
    let Some(theirs) = cx.view.containers.iter().find(|c| !c.is_of(cx.me.side)) else {
        return;
    };
    let target = TargetRef::Container(theirs.id);
    let slot = Some(u32::from(theirs.id));
    let running = matches!(cx.bot.current, Some((PlayKind::LateDenial, t, _)) if t == target);
    if running && cx.me.carried.battery().is_some() {
        // Carrying a stolen battery to drop it at their container: stay at Rank::Alarm (mirroring `plays::sneak`)
        // so Collect does not preempt LateDenial before `State::Drop` releases it.
        out.push(Candidate {
            kind: PlayKind::LateDenial,
            target,
            rank: Rank::Alarm,
            score: Score::ONE,
            why: Explain::default(),
            slot: slot.map(|key| SlotKey {
                kind: PlayKind::LateDenial,
                key,
            }),
        });
        return;
    }
    if cx.view.objective().carries(cx.me) || theirs.batteries == 0 {
        return;
    }
    // [OB4] Never once a sprint there and a use cannot beat the end.
    if !timing(cx, theirs.at).beats_the_end(cx.sig.time_left_s) {
        return;
    }
    // [fix-team push `mods.push`] In a push the guard is counted net of the bot's group (`Ctx::push_net`).
    let given: Vec<(Input, f32)> = cx
        .push_net(target, theirs.at)
        .map(|net| (Input::EnemiesNearTarget, net))
        .into_iter()
        .collect();
    out.extend(cx.candidate_given(
        PlayKind::LateDenial,
        target,
        slot,
        &given,
    ));
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Approach,
    Steal { tries: u8, last_use: u32, arrived: Option<u32> },
    Drop { pressed: u32 },
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    // [OB4] The time it was taken with.
    if let Some(at) = cx.point_of(target) {
        let t = timing(cx, at);
        cx.lines.push(
            nav_log::Kind::Play,
            None,
            format!(
                "{}takes LateDenial: {:.0} s left, walk {:.0} m, {:.1} s sprinted with the take",
                nav_log::PREFIX,
                cx.sig.time_left_s,
                t.way_m,
                t.least_s
            ),
        );
    }
    State::Approach
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let Some(at) = cx.point_of(target) else {
        return Step::Failed("no such container");
    };
    let count = match target {
        TargetRef::Container(id) => cx
            .view
            .containers
            .iter()
            .find(|c| c.id == id)
            .map_or(0, |c| c.batteries),
        _ => 0,
    };
    match state {
        State::Approach => {
            // [OB4] Given up once even a sprint there and a use cannot beat the end.
            let t = timing(cx, at);
            if !t.beats_the_end(cx.sig.time_left_s) {
                cx.lines.push(
                    nav_log::Kind::Play,
                    None,
                    format!(
                        "{}LateDenial: too late, {:.1} s left, walk {:.0} m needs {:.1} s sprinted",
                        nav_log::PREFIX,
                        cx.sig.time_left_s,
                        t.way_m,
                        t.least_s
                    ),
                );
                return Step::Failed(TOO_LATE);
            }
            let d = cx.me.feet.distance_xz(at);
            if d <= num(n::REACH_M) {
                *state = State::Steal {
                    tries: 0,
                    last_use: 0,
                    arrived: None,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::use_box(at)));
            }
            let pace = if d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                cx.pace_toward(at)
            };
            Step::Continue(
                Intent::to(at, pace)
                    .within(num(n::REACH_M) * 0.7)
                    .into_base(),
            )
        }
        State::Steal { .. } if cx.me.carried.battery().is_some() => {
            // [OB4] Dropped by the container only within `drop_within_s` of the end with another left to take; otherwise
            // carried away.
            let left = cx.sig.time_left_s;
            let drop = left <= num(n::DROP_WITHIN_S) && count > 0;
            cx.lines.push(
                nav_log::Kind::Play,
                None,
                format!(
                    "{}LateDenial: battery {} taken out {left:.1} s before the end: {}",
                    nav_log::PREFIX,
                    cx.me.carried.battery().map_or_else(|| "?".to_string(), |b| b.to_string()),
                    if drop {
                        format!("dropped by the container ({count} left in it)")
                    } else if count == 0 {
                        "carried away (the container's last)".to_string()
                    } else {
                        format!("carried away (more than {:.0} s left)", num(n::DROP_WITHIN_S))
                    }
                ),
            );
            if !drop {
                return Step::Done(CARRIED_AWAY);
            }
            *state = State::Drop { pressed: cx.now };
            Step::Continue(Intent::stay().pressing(key::DROP).let_go())
        }
        State::Steal { .. } if count == 0 => Step::Done("container emptied"),
        State::Steal { tries, last_use, arrived } => {
            if *tries >= num(n::TRIES) as u8 {
                return Step::Failed("took nothing: empty or blocked");
            }
            let (mut intent, ready) =
                super::raid::container_steal_intent(cx, target, at, num(n::USE_NEAR_M), arrived);
            if ready && cx.now >= *last_use + (num(n::USE_EVERY_S) * 1000.0) as u32 {
                *tries += 1;
                *last_use = cx.now;
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
        State::Drop { pressed } => {
            if cx.me.carried.battery().is_some() {
                // Mirror `Collect::LetGo`: if `key::DROP` was missed after `DROP_AGAIN_MS`, press `key::FIRE`
                // (which drops a carried battery in the client as `key::DROP` does).
                let mut intent = Intent::stay().let_go();
                if cx.now >= *pressed + DROP_AGAIN_MS {
                    *pressed = cx.now;
                    intent = intent.pressing(key::FIRE);
                }
                return Step::Continue(intent);
            }
            *state = State::Steal {
                tries: 0,
                last_use: 0,
                arrived: None,
            };
            Step::Continue(Intent::stay().crouched().looking(Look::use_box(at)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    fn denials(s: &Scenario) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out
    }

    /// From 4 minutes left with the score close; a team 3 behind from 8
    /// (it reads the time left as half).
    #[test]
    fn a_team_far_behind_starts_late_denial_earlier() {
        let scene = |left: f32, ours: u32, theirs: u32| {
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.bot(0, 0, Vec3::new(40.0, 0.0, 30.0));
            s.container_count(1, 3);
            s.time_left(left).points(ours, theirs);
            denials(&s)
        };
        assert!(scene(400.0, 1, 1).is_empty());
        assert!(scene(400.0, 1, 2).is_empty());
        assert_eq!(scene(400.0, 0, 3).len(), 1);
        assert_eq!(scene(200.0, 1, 1).len(), 1);
        assert!(scene(500.0, 0, 3).is_empty());
    }

    /// [OB4] Not offered once a sprint the whole way and a use cannot beat the end: from 20 m (the field's way 25 m) 25 m at
    /// 5.2562 m/s and 1.2 s, 5.96 s; from 56 m (way 70 m) 14.5 s.
    #[test]
    fn late_denial_is_not_offered_once_a_sprint_there_cannot_beat_the_end() {
        let scene = |x: f32, left: f32| {
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.bot(0, 0, Vec3::new(x, 0.0, 30.0));
            s.container_count(1, 3);
            s.time_left(left).points(1, 1);
            denials(&s)
        };
        let mut near = Scenario::field(Mode::Teams(TeamMode::Batteries));
        near.bot(0, 0, Vec3::new(48.0, 0.0, 30.0));
        let t = timing(&near.cx(0), Vec3::new(68.0, 0.0, 30.0));
        assert!((t.way_m - 25.0).abs() < 1e-3, "{t:?}");
        // The least: 25 m sprinted (`kin::Kinematics::sprint`, 5.2562 m/s) and one use of 1.2 s.
        assert!((t.least_s - (25.0 / near.cx(0).tuning.kin.sprint + 1.2)).abs() < 1e-3, "{t:?}");
        assert!((t.least_s - 5.956).abs() < 0.01, "{t:?}");
        assert_eq!(scene(48.0, 6.2).len(), 1, "a sprint there still beats the end");
        assert!(scene(48.0, 5.7).is_empty(), "too late even sprinted");
        assert_eq!(scene(12.0, 15.0).len(), 1, "70 m: 14.5 s sprinted");
        assert!(scene(12.0, 14.0).is_empty(), "70 m: too late even sprinted");
    }

    /// [OB4] A denial that can no longer reach the container before the end, even sprinted, is not offered though running,
    /// and its approach ends (`TOO_LATE`); with the time for it, it goes on.
    #[test]
    fn a_denial_too_late_to_reach_the_container_ends() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(12.0, 0.0, 30.0));
        s.container_count(1, 2).points(1, 1);
        s.current = Some((PlayKind::LateDenial, TargetRef::Container(1), s.view.clock));
        let approach = |s: &Scenario| step(&mut State::Approach, TargetRef::Container(1), &s.cx(0), &mut Rng::new(1));
        s.time_left(15.0);
        assert_eq!(denials(&s).len(), 1, "70 m: 14.5 s sprinted");
        assert!(matches!(approach(&s), Step::Continue(_)));
        s.time_left(14.0);
        assert!(denials(&s).is_empty());
        assert_eq!(approach(&s), Step::Failed(TOO_LATE));
    }

    /// [OB4] The live shape (335cec5f): a take from a container of five 65 s before the end is carried away, not dropped,
    /// and the carrier's Collect brings it home (`collect::State::Bring`); within `drop_within_s` (15 s) with another left
    /// it is dropped and the next taken; the container's last is carried away whatever the time.
    #[test]
    fn an_early_take_is_carried_home_and_a_late_one_dropped() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(67.0, 0.0, 30.0));
        s.view.places[0].carried = Carried::Battery(2);
        let take = |s: &Scenario| {
            let mut state = State::Steal { tries: 1, last_use: 0, arrived: None };
            let step = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut Rng::new(1));
            (step, state)
        };
        s.container_count(1, 4).time_left(65.0);
        assert_eq!(take(&s).0, Step::Done(CARRIED_AWAY), "65 s left, four left: carried away");
        // Ended, its own Collect takes the carrier home at the top of the objective band.
        assert!(denials(&s).is_empty());
        let mut home = Vec::new();
        super::super::collect::candidates(&s.cx(0), &mut home);
        assert!(
            matches!(home.first(), Some(c) if c.kind == PlayKind::Collect && c.target == TargetRef::Battery(2)
                && c.rank == Rank::Alarm),
            "{home:?}"
        );
        let bring = super::super::collect::start(TargetRef::Battery(2), &s.cx(0), &mut Rng::new(1));
        assert!(matches!(bring, super::super::collect::State::Bring { .. }), "{bring:?}");
        s.time_left(15.1);
        assert_eq!(take(&s).0, Step::Done(CARRIED_AWAY));
        s.time_left(15.0);
        let (dropped, state) = take(&s);
        assert!(matches!(dropped, Step::Continue(i) if i.press & key::DROP != 0), "{dropped:?}");
        assert!(matches!(state, State::Drop { .. }), "{state:?}");
        s.container_count(1, 0).time_left(5.0);
        assert_eq!(take(&s).0, Step::Done(CARRIED_AWAY), "the container's last");
    }

    #[test]
    fn steal_steps_in_to_use_near_m_with_into_base() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        // Clear map container use_shapes to exercise the synthetic use_near_m fallback.
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|_| {}),
            1.0,
        );
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        s.bot(0, 0, box_at - Vec3::new(1.9, 0.0, 0.0));
        s.container_count(1, 2);
        let mut rng = Rng::new(1);
        let mut state = State::Steal { tries: 0, last_use: 0, arrived: None };
        let Step::Continue(far) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert!(matches!(far.go, Go::To { at, .. } if at == box_at), "steps in at 1.9 m: {far:?}");
        assert_eq!(far.pace, Pace::Walk);
        assert!(far.objective, "step-in allows entering enemy base: {far:?}");
        assert_eq!(far.press & key::USE, 0, "must not press USE while out of reach");
        assert_eq!(
            state,
            State::Steal { tries: 0, last_use: 0, arrived: None },
            "must not burn tries out of reach"
        );
        s.view.places[0].feet = box_at - Vec3::new(1.2, 0.0, 0.0);
        let Step::Continue(near) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(near.go, Go::Stay, "stays put within use_near_m: {near:?}");
        assert_ne!(near.press & key::USE, 0, "presses USE once in reach");
        assert!(matches!(state, State::Steal { tries: 1, arrived: Some(_), .. }), "{state:?}");
    }

    #[test]
    fn approach_sneaks_within_five_metres_and_steal_guards_use_shapes() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        s.tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.containers.push(mapdata::Container {
                    position: box_at,
                    team: 1,
                    id: 1,
                    use_shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: box_at + Vec3::new(0.0, 1.0, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(0.4, 0.5, 0.4),
                    }],
                });
            }),
            1.0,
        );
        s.container_count(1, 2);
        let mut rng = Rng::new(1);

        // Approach: 10 m does not sneak, 4 m sneaks.
        s.bot(0, 0, box_at - Vec3::new(10.0, 0.0, 0.0));
        let mut state = State::Approach;
        let Step::Continue(far) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_ne!(far.pace, Pace::Sneak, "10 m from container must not sneak: {far:?}");
        s.view.places[0].feet = box_at - Vec3::new(4.0, 0.0, 0.0);
        let Step::Continue(near) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(near.pace, Pace::Sneak, "4 m from container sneaks: {near:?}");

        // Steal with use_shapes: out of reach walks briskly (Pace::Walk, within 0.25) to stand without pressing USE.
        s.view.places[0].feet = box_at - Vec3::new(2.5, 0.0, 0.0);
        let mut state = State::Steal { tries: 0, last_use: 0, arrived: None };
        let Step::Continue(out_of_reach) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert!(
            matches!(out_of_reach.go, Go::To { within_m, .. } if (within_m - 0.25).abs() < 1e-4)
                && out_of_reach.pace == Pace::Walk
                && out_of_reach.objective
        );
        assert_eq!(out_of_reach.press & key::USE, 0);
        assert_eq!(state, State::Steal { tries: 0, last_use: 0, arrived: None });

        // In reach while facing away: settles first, then presses USE after 350 ms.
        s.view.places[0].feet = box_at - Vec3::new(1.0, 0.0, 0.0);
        s.view.places[0].yaw = std::f32::consts::PI;
        let t_arrive = s.view.clock;
        let Step::Continue(settling) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(settling.go, Go::Stay);
        assert!(matches!(settling.look, Look::Use(_)));
        assert_eq!(settling.press & key::USE, 0);
        assert_eq!(state, State::Steal { tries: 0, last_use: 0, arrived: Some(t_arrive) });

        s.view.clock = t_arrive + 350;
        let Step::Continue(in_reach) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(in_reach.go, Go::Stay);
        assert!(matches!(in_reach.look, Look::Use(_)));
        assert_ne!(in_reach.press & key::USE, 0);
        assert!(matches!(state, State::Steal { tries: 1, .. }), "{state:?}");
    }

    #[test]
    fn running_late_denial_keeps_alarm_on_carry_yields_collect_and_falls_back_to_fire() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        s.bot(0, 0, box_at - Vec3::new(1.0, 0.0, 0.0));
        s.container_count(1, 0); // Even if that was the last battery in their container!
        s.current = Some((PlayKind::LateDenial, TargetRef::Container(1), s.view.clock));
        s.view.places[0].carried = Carried::Battery(0);

        let found = denials(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rank, Rank::Alarm);
        // Collect yields while LateDenial is running and carrying so LateDenial finishes dropping.
        let mut collect_out = Vec::new();
        super::super::collect::candidates(&s.cx(0), &mut collect_out);
        assert!(collect_out.is_empty(), "Collect must yield to running LateDenial drop: {collect_out:?}");

        // State::Steal -> State::Drop presses DROP (another left in the container), then after DROP_AGAIN_MS
        // falls back to FIRE.
        s.container_count(1, 1).time_left(5.0);
        let mut rng = Rng::new(1);
        let mut state = State::Steal { tries: 1, last_use: 0, arrived: None };
        let Step::Continue(first) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_ne!(first.press & key::DROP, 0);
        assert!(matches!(state, State::Drop { .. }));

        s.view.clock += 500;
        let Step::Continue(waiting) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_eq!(waiting.press, 0);

        s.view.clock += DROP_AGAIN_MS;
        let Step::Continue(fallback) = step(&mut state, TargetRef::Container(1), &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        assert_ne!(fallback.press & key::FIRE, 0, "missed DROP must fall back to FIRE");
    }
}
