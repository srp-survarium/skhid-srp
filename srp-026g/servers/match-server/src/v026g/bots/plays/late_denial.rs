//! Play 16, late denial (the battery modes; players' word, 2026-10-14):
//! in the last minutes, with the score close or behind, take batteries out
//! of the enemy's container and drop them there. Their count falls (the
//! statistics take one off the other team when a battery is taken out), so
//! a narrow lead turns; dropped batteries can be taken back, so it pays only
//! near the end. The worked example of `player_bots_research.md` B6.
//!
//! Steps: go there (crouched for the last metres), use (bit 21) to take
//! one, drop it (bit 22) at once, the next one; done when the container is
//! empty, given up after a few uses that take nothing.

use super::*;
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::drive::key;

pub const NUMBERS: &[(&str, f32)] = &[
    ("reach_m", 2.0),
    ("sneak_m", 5.0),
    ("use_every_s", 1.2),
    ("use_near_m", 1.6),
    ("tries", 4.0),
];

pub fn tuning() -> PlayTuning {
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

/// Retry interval for `State::Drop` if the initial `key::DROP` press was missed, ms (matches `collect::LET_GO_AGAIN_MS`).
const DROP_AGAIN_MS: u32 = 2_500;

pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_homes() {
        return;
    }
    let Some(theirs) = cx.view.containers.iter().find(|c| c.team != cx.me.team) else {
        return;
    };
    let target = TargetRef::Container(theirs.id);
    let slot = Some(u32::from(theirs.id));
    let running = matches!(cx.bot.current, Some((PlayKind::LateDenial, t, _)) if t == target);
    if running && cx.me.carrying.is_some() {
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
    if cx.view.objective().is_actor(cx.me) || theirs.batteries == 0 {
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
pub enum State {
    Approach,
    Steal { tries: u8, last_use: u32, arrived: Option<u32> },
    Drop { pressed: u32 },
}

pub fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::Approach
}

pub fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |name| cx.num(PlayKind::LateDenial, name);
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
            let d = cx.me.feet.distance_xz(at);
            if d <= num("reach_m") {
                *state = State::Steal {
                    tries: 0,
                    last_use: 0,
                    arrived: None,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::use_box(at)));
            }
            let pace = if d < num("sneak_m") {
                Pace::Sneak
            } else {
                cx.pace_toward(at)
            };
            Step::Continue(
                Intent::to(at, pace)
                    .within(num("reach_m") * 0.7)
                    .into_base(),
            )
        }
        State::Steal { .. } if cx.me.carrying.is_some() => {
            *state = State::Drop { pressed: cx.now };
            Step::Continue(Intent::stay().pressing(key::DROP).let_go())
        }
        State::Steal { .. } if count == 0 => Step::Done("container emptied"),
        State::Steal { tries, last_use, arrived } => {
            if *tries >= num("tries") as u8 {
                return Step::Failed("took nothing: empty or blocked");
            }
            let (mut intent, ready) =
                super::raid::container_steal_intent(cx, target, at, num("use_near_m"), arrived);
            if ready && cx.now >= *last_use + (num("use_every_s") * 1000.0) as u32 {
                *tries += 1;
                *last_use = cx.now;
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
        State::Drop { pressed } => {
            if cx.me.carrying.is_some() {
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
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::view::Mode;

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
            let mut s = Scenario::field(Mode::Batteries);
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

    #[test]
    fn steal_steps_in_to_use_near_m_with_into_base() {
        let mut s = Scenario::field(Mode::Batteries);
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
        let mut s = Scenario::field(Mode::Batteries);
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
        let mut s = Scenario::field(Mode::Batteries);
        let box_at = Vec3::new(68.0, 0.0, 30.0);
        s.bot(0, 0, box_at - Vec3::new(1.0, 0.0, 0.0));
        s.container_count(1, 0); // Even if that was the last battery in their container!
        s.current = Some((PlayKind::LateDenial, TargetRef::Container(1), s.view.clock));
        s.view.places[0].carrying = Some(0);

        let found = denials(&s);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rank, Rank::Alarm);
        // Collect yields while LateDenial is running and carrying so LateDenial finishes dropping.
        let mut collect_out = Vec::new();
        super::super::collect::candidates(&s.cx(0), &mut collect_out);
        assert!(collect_out.is_empty(), "Collect must yield to running LateDenial drop: {collect_out:?}");

        // State::Steal -> State::Drop presses DROP, then after DROP_AGAIN_MS falls back to FIRE.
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
