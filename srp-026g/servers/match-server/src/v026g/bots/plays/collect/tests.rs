/// The share and the reserve these checks were written at (a fixture: the bots go by `ZoneSpend`).
const FIXTURE: Spend = Spend { share: 0.5, left: 0.4 };
use mapdata::{Rotation, Shape, ShapeKind, Vec3, Zone, ZoneKind};

use super::*;
use super::super::{Go, Place, UseOn, memo};
use super::crossing::routed_crossing_via;
use super::stand::{
    RING_USE_M, SUNK_ACROSS_M, SUNK_MIN_M, USE_NEAR_M, UseFrom, ring_stands, sunk_take, take_approach_within,
    take_flat_m, take_pitch_limits, use_from, view_ray_meets,
};
use super::take::FAILED_KEEP_MS;
use super::take_block::NO_WAY_HOME_KEPT;
use super::ways::{APPROACH_DETOUR, APPROACH_GOAL_M, APPROACH_MAX_WP, is_forward_approach};
use super::zone_wait::{Gate, ZONE_WAIT_OVER};
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::crossing::START_HEALTH;
use crate::v026g::bots::side::{Side, Team};
use crate::v026g::bots::tactics::Access;
use crate::v026g::bots::tactics::CROSS_MPS;
use crate::v026g::bots::tuning::{Spend, ZoneErrand, ZoneTake};
use crate::v026g::bots::view;
use crate::v026g::bots::zone_cost::{Budget, Cost};

/// [owner-5] `Crossing::refusal` is the fits' own tests: none exactly when the crossing fits (plain, and by
/// `take.zone_take` ahead or behind), and a routed crossing under the start health names that first.
#[test]
fn a_crossing_refusal_is_none_exactly_when_it_fits() {
    use crate::v026g::bots::zone_cost::Budget;
    let rule = ZoneTake::default();
    for routed in [false, true] {
        for leg in [0.0f32, 0.05, 0.1, 0.2, 0.35] {
            for health in [0.3f32, 0.6, 1.0] {
                let leg = Cost { body: leg, ..Cost::ZERO };
                let c = Crossing { edge: Vec3::ZERO, leg, leg_out: leg, at_per_s: Cost { body: 0.01, ..Cost::ZERO }, routed, walk_m: 5.0 };
                let budget = Budget::raw(health);
                assert_eq!(c.fits(&budget, FIXTURE), c.refusal(&budget, FIXTURE, None).is_none(), "{c:?} {health}");
                for errand in [ZoneErrand::Take { outside: 9 }, ZoneErrand::Take { outside: 2 }, ZoneErrand::Carry { time_left_s: 60.0, score_gap: Some(0.0) }] {
                    let spend = rule.spend.spend(errand);
                    assert_eq!(c.fits_zone_take(&budget, &rule, spend), c.refusal(&budget, spend, Some(&rule)).is_none());
                }
            }
        }
    }
    // [zone start gate] A routed crossing is not begun with a pool it takes from under the start health, and that is
    // named first; one that takes nothing from the low pool is not held by the gate (the reserve's own rule decides it).
    let routed = |leg: Cost| Crossing { edge: Vec3::ZERO, leg, leg_out: leg, at_per_s: Cost::ZERO, routed: true, walk_m: 1.0 };
    let body = routed(Cost { body: 0.05, ..Cost::ZERO });
    let why = body.refusal(&Budget::raw(0.1), FIXTURE, None).unwrap();
    assert!(why.starts_with("a routed crossing: body pool 0.100 under"), "{why}");
    let infection = routed(Cost { infection: 0.05, ..Cost::ZERO });
    let why = infection.refusal(&Budget::raw(0.1), FIXTURE, None);
    assert!(why.as_deref().is_none_or(|w| !w.starts_with("a routed crossing")), "{why:?}");
}
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::view::BatteryState;

/// The field with a toxic zone (always on) of radius `r` round
/// (25, 0, 32), of no known damage (lethal to the bots' reckoning).
fn with_toxic(r: f32) -> Scenario {
    with_zone(r, None)
}

/// [`with_toxic`] hitting each of 2 parts `max_hit` a second.
fn with_hurting(r: f32, max_hit: f32) -> Scenario {
    with_zone(
        r,
        Some(mapdata::Damage {
            max_hit,
            interval_ms: 1000,
            parts: 2,
            ..mapdata::Damage::default()
        }),
    )
}

fn with_zone(r: f32, damage: Option<mapdata::Damage>) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: Vec3::new(25.0, 0.0, 32.0),
            protection: None,
            damage_type: "toxic".into(),
            damage,
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: Vec3::new(25.0, 1.0, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(r, r, r),
            }],
        });
    });
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s
}

/// [take.zone_look] A spawner in the middle of a lethal zone (radius 6 m), its battery lying unseen: off, the search skips the
/// spot (its battery cannot be taken); on, the spot is offered and the search walks to a dry floor out of the zone that sees
/// it, looking at it.
#[test]
fn a_spawner_in_a_zone_is_looked_at_from_a_dry_floor_in_sight() {
    let item = Vec3::new(25.0, 0.3, 32.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: Vec3::new(25.0, 0.0, 32.0),
            protection: None,
            damage_type: "toxic".into(),
            damage: Some(mapdata::Damage {
                max_hit: 0.01,
                interval_ms: 1000,
                parts: 2,
                ..mapdata::Damage::default()
            }),
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: Vec3::new(25.0, 1.0, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(6.0, 6.0, 6.0),
            }],
        });
        map.battery_spawners = vec![mapdata::BatterySpawner {
            position: Vec3::new(25.0, 0.0, 32.0),
            item,
            layer: "default".into(),
        }];
    });
    s.tactics = Tactics::new(world, 1.0);
    s.tuning.cheats.batteries = false;
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.battery(BatteryState::Free(item));
    let now = s.view.clock;
    for who in [1, 2, 3] {
        s.team.fell_near(who, item, now);
    }
    assert!(!s.cx(0).can_take(item), "cannot take: team keeps falling there");
    assert!(s.cx(0).shut_all_match(item), "in a zone all match");
    assert!(score_of(&s, TargetRef::Spawner(0)).is_some(), "offered");
    let target = TargetRef::Spawner(0);
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
        panic!("{state:?}");
    };
    let Go::To { at: spot, .. } = intent.go else {
        panic!("{intent:?}");
    };
    assert!(spot.distance_xz(item) > 6.0 && spot.distance_xz(item) <= 24.0, "{spot:?}");
    assert!(matches!(intent.look, Look::Use(at) if at == item), "{intent:?}");
}

/// [take.zone_take] A battery in a zone harsh enough that a walk in is refused: with the switch, a sprint in costs less, and the
/// last battery out (the scenario's one) bears the last batteries' share, so a harsher zone is taken; the take sprints in; a
/// lethal zone stays refused, and is not looked at.
#[test]
fn a_zone_battery_is_taken_when_worth_it_by_a_sprint_in() {
    use crate::v026g::bots::tuning::ZoneTake;
    let at = Vec3::new(25.0, 0.0, 32.0);
    // Find a zone rate refused at slow walk speed (1.5 m/s) and borne at the default sprint-in speed.
    let rates: Vec<f32> = (1..=60).map(|k| k as f32 * 0.005).collect();
    let mut found = None;
    for &rate in &rates {
        let mut s = with_hurting(4.0, rate);
        s.battery(BatteryState::Free(at));
        s.tuning.take.zone_take.in_mps = 1.5;
        if s.cx(0).take_block(at) != Some("its zone hurts too much") {
            continue;
        }
        s.tuning.take.zone_take = ZoneTake::default();
        if s.cx(0).take_block(at).is_none() {
            found = Some(rate);
            break;
        }
    }
    let rate = found.expect("a zone a slow walk refuses and a sprint in for the last battery bears");
    let mut s = with_hurting(4.0, rate);
    s.battery(BatteryState::Free(at));
    assert_eq!(s.cx(0).zone_errand(), ZoneErrand::Take { outside: 1 });
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)], "offered at {rate}");
    // The take sprints in once at the crossing's edge.
    let target = TargetRef::Battery(0);
    let crossing = s.cx(0).crossing(at).expect("a crossing");
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    step(&mut state, target, &s.cx(0), &mut rng);
    s.bot(0, 0, crossing.edge);
    step(&mut state, target, &s.cx(0), &mut rng);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.zone_ok && intent.pace == Pace::Run, "{intent:?}");
    // A lethal zone: refused.
    let mut s = with_zone(4.0, None);
    s.battery(BatteryState::Free(at));
    assert!(s.cx(0).take_block(at).is_some());
}

/// A battery in a zone on all match that hurts 0.02 a second (level_01's
/// swamp hurts 0.06): offered, fetched by walking to the crossing's dry
/// edge, then in by a line, the zone's floor the play's choice; given
/// up inside once the way back would leave too little health; not
/// offered to a bot too hurt to bear it, nor where it hurts more.
#[test]
fn a_battery_in_a_zone_on_all_match_is_taken_by_a_crossing_health_bears() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let target = TargetRef::Battery(0);
    let mut s = with_hurting(4.0, 0.01);
    s.battery(BatteryState::Free(at));
    assert_eq!(collects(&s), vec![target]);
    let crossing = s.cx(0).crossing(at).expect("a crossing");
    let off = crossing.edge.distance_xz(at);
    // The zone's 4 m and the marks' margin of 1 m; the nearest such floor.
    assert!((5.0..7.0).contains(&off), "{crossing:?}");
    assert!(
        crossing.fits(&Budget::raw(1.0), FIXTURE) && !crossing.fits(&Budget::raw(0.3), FIXTURE),
        "{crossing:?}"
    );
    // To the edge first.
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        matches!(intent.go, Go::To { at: to, .. } if to.distance_xz(crossing.edge) < 0.01),
        "{intent:?}"
    );
    assert!(!intent.zone_ok);
    // At it: a take by the crossing, walked in by a line.
    s.bot(0, 0, crossing.edge);
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(
        matches!(
            state,
            State::Take {
                crossing: Some(_),
                ..
            }
        ),
        "{state:?}"
    );
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.straight && intent.zone_ok, "{intent:?}");
    assert!(matches!(intent.go, Go::To { at: to, .. } if to.distance_xz(at) < 0.01));
    // Hurt inside: given up, the way back would leave under the spend rows' give-up (0.15, the humans' 10th percentile;
    // the 0.25 of the old `CROSS_ABORT_LEFT` until zone price 4), 0.02 above it as before.
    let give_up = s.cx(0).zone_give_up_left();
    s.bot(0, 0, Vec3::new(26.0, 0.0, 32.0)).health = give_up + 0.02;
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("its zone hurts too much")
    );
    // Too hurt to begin it.
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0)).health = 0.3;
    assert_eq!(s.cx(0).take_block(at), Some("its zone hurts too much"));
    assert!(collects(&s).is_empty());
    // A zone ten times as harsh: not offered at full health.
    let mut s = with_hurting(4.0, 0.1);
    s.battery(BatteryState::Free(at));
    assert_eq!(s.cx(0).take_block(at), Some("its zone hurts too much"));
    // A dry battery as near scores above it.
    let mut s = with_hurting(4.0, 0.01);
    s.battery(BatteryState::Free(at));
    let dry = Vec3::new(36.6, 0.0, 10.0);
    s.battery(BatteryState::Free(dry));
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    let score = |t| {
        out.iter()
            .find(|c| c.target == t)
            .map(|c| c.score.get())
            .unwrap()
    };
    assert!(
        score(TargetRef::Battery(1)) > score(TargetRef::Battery(0)),
        "{out:?}"
    );
}

/// A battery in a zone so wide that no dry floor lies within [`CROSS_MAX_M`] of it (no straight crossing)
/// is offered by the motor's own route over the zone from the
/// team's spawn: its dry edge is where that route first meets the zone, it is borne at full health but
/// not begun below [`START_HEALTH`], and the take on it asks for the zone's floor as the play's choice.
#[test]
fn a_battery_no_straight_walk_crosses_to_is_offered_by_the_motors_route_when_asked() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let target = TargetRef::Battery(0);

    let mut s = with_hurting(26.0, 0.005);
    s.battery(BatteryState::Free(at));
    let crossing = s.cx(0).crossing(at).expect("a route over the zone");
    assert!(crossing.routed, "{crossing:?}");
    assert!(s.tactics.hazards.hazard_free(s.tactics.world.grid.locate(crossing.edge, 1.5).unwrap()));
    assert!(crossing.walk_m > 20.0 && crossing.walk_m < 60.0, "{crossing:?}");
    assert!(crossing.fits(&Budget::raw(1.0), FIXTURE), "{crossing:?}");
    // Not begun below the motor's own start health.
    assert!(!crossing.fits(&Budget::raw(START_HEALTH - 0.05), FIXTURE), "{crossing:?}");
    assert_eq!(collects(&s), vec![target]);
    // To the edge first, then the take asks for the zone's floor.
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        matches!(intent.go, Go::To { at: to, .. } if to.distance_xz(crossing.edge) < 0.01),
        "{intent:?}"
    );
    s.bot(0, 0, crossing.edge);
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Take { crossing: Some(_), .. }), "{state:?}");
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.zone_ok, "{intent:?}");
    // A zone ten times as harsh: refused, as a straight crossing is.
    let mut harsh = with_hurting(26.0, 0.1);
    harsh.battery(BatteryState::Free(at));
    assert_eq!(harsh.cx(0).take_block(at), Some("its zone hurts too much"));
}

/// A look at a spot whose stand is in zones on all match, admitted by the motor's route over them:
/// the bot walks to the crossing's dry edge to look.
#[test]
fn a_look_at_a_spot_in_zones_goes_to_the_crossings_dry_edge() {
    use crate::v026g::bots::know::LookSpot;
    let at = Vec3::new(25.0, 0.0, 32.0);
    let mut s = with_hurting(26.0, 0.005);
    s.battery(BatteryState::Free(at));
    s.team.add_look(LookSpot {
        battery: 0,
        at,
        time: s.view.clock,
        until: s.view.clock + crate::v026g::bots::know::LOOK_KEEP_MS,
        theft: false,
    });
    assert!(s.cx(0).can_take(at));
    let edge = s.cx(0).crossing(at).expect("a route over the zone").edge;
    let target = TargetRef::Point(at);
    let mut rng = Rng::new(1);
    let mut state = State::Search;
    let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
        panic!("goes to look");
    };
    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(edge) < 0.01), "{intent:?} {edge:?}");
}

/// A carrier in a zone on all match with no way out walks out by its
/// cheapest crossing, in a line.
#[test]
fn a_carrier_in_a_zone_on_all_match_walks_out_by_a_crossing() {
    let mut s = with_hurting(4.0, 0.01);
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    let edge = s.cx(0).way_out().map(|c| c.edge).expect("a crossing out");
    // Walked straight: no way out of the zone is asked for.
    assert!(intent.straight && !intent.zone_ok, "{intent:?}");
    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(edge) < 0.01));
    // Its motor walking a crossing home already: that way, not the line.
    s.crossing = Some(Vec3::new(10.0, 0.0, 10.0));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(!intent.straight, "{intent:?}");
    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(edge) > 1.0), "{intent:?}");
    s.crossing = None;
    // Out: home by the route as ever.
    s.bot(0, 0, edge).carried = Carried::Battery(0);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(!intent.straight, "{intent:?}");
}

fn collects(s: &Scenario) -> Vec<TargetRef> {
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    out.iter()
        .filter(|c| c.kind == PlayKind::Collect)
        .map(|c| c.target)
        .collect()
}

/// A battery inside a zone the bots keep out of is no candidate (it
/// stood still on it before); one beside it is.
#[test]
fn a_battery_inside_a_hazard_is_left_and_one_outside_is_taken() {
    let mut s = with_toxic(4.0);
    s.battery(BatteryState::Free(Vec3::new(25.0, 0.0, 32.0)));
    s.battery(BatteryState::Free(Vec3::new(25.0, 0.0, 15.0)));
    assert_eq!(collects(&s), vec![TargetRef::Battery(1)]);
    assert!(
        s.tactics
            .route(
                Vec3::new(10.0, 0.0, 10.0),
                Vec3::new(25.0, 0.0, 32.0),
                s.view.clock,
                Some(0)
            )
            .is_none(),
        "no route to the one left"
    );
    // A battery on the marked edge of a zone (1 m, the margin 1 m): a
    // floor let through leads to it, so it is taken.
    let mut s = with_toxic(1.0);
    s.battery(BatteryState::Free(Vec3::new(25.0, 0.0, 30.1)));
    let edge = s
        .tactics
        .world
        .grid
        .locate(Vec3::new(25.0, 0.0, 30.1), 3.0)
        .unwrap();
    assert!(!s.tactics.allowed(edge, s.view.clock, Some(0), false));
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)]);
}

/// A battery on a shelf 2 m up (past the jump): its own floor is no
/// walk's, but from the ground beside it a crouched eye is within a
/// use's reach in a clear line, so it is taken from there; one in the
/// shelf's middle, out of reach from every side, is left.
#[test]
fn a_battery_on_a_shelf_is_taken_from_the_floor_beside_it() {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::{RayTree, WalkGrid, World};

    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let mut triangles = floor(0.0, 0.0, 80.0, 40.0, 0.0).to_vec();
    triangles.extend(floor(47.0, 13.0, 51.0, 17.0, 2.0));
    let grid = WalkGrid::build(
        &triangles,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body::default(),
    );
    let map = s.tactics.world.map.clone();
    let world = std::sync::Arc::new(World::assemble(
        map,
        grid.into(),
        RayTree::build(&triangles).into(),
    ));
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    let edge = Vec3::new(51.0, 2.2, 15.0);
    let middle = Vec3::new(49.0, 2.2, 15.0);
    s.battery(BatteryState::Free(edge));
    s.battery(BatteryState::Free(middle));
    let stand = s.tactics.stand_to_take(edge).unwrap();
    assert!(stand.y.abs() < 0.01 && stand.x > 51.0, "{stand:?}");
    assert_eq!(s.tactics.stand_to_take(middle), None);
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)]);
    // The fetch walks to the floor beside it, then takes it there.
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
        panic!("goes for it");
    };
    assert!(matches!(intent.go, Go::To { at, .. } if at == stand));
    s.bot(0, 0, stand);
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Take { .. }));
}

/// A bot under the floor the battery is taken from (fallen off the
/// ledge, or under an overhang: 0x1b8ee975's battery 4, 236 s) whose
/// stand there failed walks up to the stand by the route, however near
/// across; before a failure, and once up, the take goes on as ever.
#[test]
fn a_take_failed_under_its_floor_walks_up_to_it() {
    let mut s = take_field(&[], Vec3::new(25.6, -2.0, 12.0));
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s, None);
    let first = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        !matches!(first.go, Go::To { within_m, .. } if within_m == 0.0),
        "{first:?}"
    );
    let State::Take { tried, .. } = &mut state else {
        panic!("{state:?}");
    };
    tried.push(TakeStand {
        feet: Vec3::new(25.6, -2.0, 12.0),
        crouch: false,
    });
    let up = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        matches!(up.go, Go::To { at, within_m } if at == TAKE_AT && within_m == 0.0),
        "{up:?}"
    );
    assert!(matches!(state, State::Take { .. }), "{state:?}");
    s.bot(0, 0, Vec3::new(25.6, 0.0, 12.0));
    let on = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        !matches!(on.go, Go::To { within_m, .. } if within_m == 0.0),
        "{on:?}"
    );
}

/// The enemies known by a battery hovering at the cut-off (4) do not
/// flip a bot's Collect of it: on it, it stays a candidate at 4 and
/// leaves at 5; out, it comes back at 3, not at 4. With an enemy in
/// sight there is no hold.
#[test]
fn enemies_hovering_at_the_cut_off_do_not_flip_a_collect() {
    use crate::v026g::bots::know::Source;
    let at = Vec3::new(25.0, 0.0, 15.0);
    let target = TargetRef::Battery(0);
    let scene = |enemies: usize, on_it: bool| {
        let mut s = with_toxic(0.3);
        s.battery(BatteryState::Free(at));
        for e in 0..enemies {
            let off = Vec3::new(4.0 + e as f32, 0.0, 6.0);
            s.enemy(1 + e as Place, 1, at + off, Some(Source::Heard));
        }
        if on_it {
            s.current = Some((PlayKind::Collect, target, s.view.clock));
        }
        s
    };
    let offered = |enemies, on_it| collects(&scene(enemies, on_it)) == vec![target];
    // Not on it: out at the cut-off.
    assert!(offered(3, false));
    assert!(!offered(4, false));
    // On it: 3, 4, 3 keep it; 5 is out.
    assert!(offered(3, true));
    assert!(offered(4, true));
    assert!(!offered(5, true));
    // The score on it at 4 is the score at 3: one enemy fewer read.
    let score = |enemies, on_it| {
        let mut out = Vec::new();
        candidates(&scene(enemies, on_it).cx(0), &mut out);
        out.iter().find(|c| c.target == target).map(|c| c.score)
    };
    assert_eq!(score(4, true), score(3, false));
    // An enemy in sight (30 m off the battery, not one of the 4): no
    // hold, out at 4 on it too.
    let mut fight = scene(4, true);
    fight.enemy(9, 1, at + Vec3::new(30.0, 0.0, 0.0), Some(Source::Seen));
    assert!(!fight.cx(0).memory.all_seen(fight.view.clock, fight.view.clock).is_empty());
    assert!(collects(&fight).is_empty());
    // The note agrees: out for the enemies only when not on it.
    let whys = |s: &Scenario| {
        take_blocks(&s.cx(0), &[])
            .list
            .iter()
            .map(|&(_, why, _)| why)
            .collect::<Vec<_>>()
    };
    assert_eq!(whys(&scene(4, true)), [None]);
    assert_eq!(whys(&scene(4, false)), [Some("scored out: enemies by it")]);
}

/// [row 9] A battery within the use's reach of the eye is no "no way" block: the take needs the ray, not a route. From
/// 5 m off the same lately-failed search still blocks it.
#[test]
fn a_battery_within_the_use_ray_needs_no_way() {
    let at = Vec3::new(25.0, 0.12, 12.0);
    let block = |feet: Vec3| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.battery(BatteryState::Free(at));
        s.bot(0, 0, feet);
        s.no_way_to = vec![(at + Vec3::new(0.3, 0.0, 0.0), s.view.clock + 5_000)];
        s.cx(0).take_block(at)
    };
    assert_eq!(block(Vec3::new(26.0, 0.0, 12.0)), None, "1 m off: within the ray");
    assert_eq!(block(Vec3::new(30.0, 0.0, 12.0)), Some("no way to its stand lately"), "5 m off");
}

/// [goal floor] A battery whose stand is on no floor (a prop's top) is searched to the floor under it: a search that failed
/// there lately blocks it too, though the mark lies further under the stand than a mark's height.
#[test]
fn a_no_way_at_the_floor_under_a_stand_on_no_floor_blocks_its_battery() {
    let at = Vec3::new(25.0, 1.9, 12.0);
    let block = |mark: Option<Vec3>| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.battery(BatteryState::Free(at));
        s.bot(0, 0, Vec3::new(5.0, 0.0, 12.0));
        s.no_way_to = mark.map(|m| (m, s.view.clock + 5_000)).into_iter().collect();
        let cx = s.cx(0);
        let stand = cx.stand_to_take(at).expect("a stand");
        assert!((stand.y - 1.9).abs() < 0.01, "the stand is the battery's own spot, on no floor: {stand:?}");
        cx.take_block(at)
    };
    assert_eq!(block(None), None);
    assert_eq!(block(Some(Vec3::new(25.0, 0.0, 12.0))), Some("no way to its stand lately"), "the floor under it");
    assert_eq!(block(Some(Vec3::new(40.0, 0.0, 12.0))), None, "elsewhere");
}

#[test]
fn a_battery_no_way_was_found_to_lately_is_left_for_a_while() {
    let mut s = with_toxic(0.3);
    let at = Vec3::new(45.0, 0.0, 32.0);
    s.battery(BatteryState::Free(at));
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)]);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let noted = |s: &mut Scenario| {
        let blocks = take_blocks(&s.cx(0), &[]);
        note_take_blocks(&mut s.team, 0, &blocks)
    };
    assert!(
        noted(&mut s).is_empty(),
        "a candidate from the start: no note"
    );
    s.no_way_to = vec![(at + Vec3::new(1.0, 0.0, 0.0), s.view.clock + 5_000)];
    assert!(collects(&s).is_empty());
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("no way to it")
    );
    // Why it left the candidates is noted once.
    assert_eq!(
        noted(&mut s),
        [concat!(
            "battery 0 is no Collect candidate: no way to its stand lately ",
            "(41 m off, a candidate for 0.0 s)"
        )]
    );
    assert!(noted(&mut s).is_empty());
    // Forgotten: fetched again.
    s.view.clock += 5_000;
    assert_eq!(
        noted(&mut s),
        ["battery 0 is a Collect candidate again (41 m off, out for 5.0 s)"]
    );
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)]);
}

/// The field with three battery spawners (as the soaks' map), the
/// battery cheat off, and a bot of team 0 at (10, 0, 10).
fn fair() -> (Scenario, [Vec3; 3]) {
    use mapdata::BatterySpawner;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tuning.cheats.batteries = false;
    let items = [(40.0, 33.0), (25.0, 12.0), (55.0, 12.0)].map(|(x, z)| Vec3::new(x, 0.3, z));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.battery_spawners = items
            .iter()
            .map(|&item| BatterySpawner {
                position: Vec3::new(item.x, 0.0, item.z),
                item,
                layer: "default".into(),
            })
            .collect();
    });
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    (s, items)
}

/// Timed batteries: in the glance after a battery's message (Station's `look_s`, 2 s), while a mate is in a Station play (he
/// looks for the battery first, `plays::station`), no new spawner search starts; the bot's own Station play does not count,
/// a search running goes on, and after the glance the search starts with the mate still there.
#[test]
fn in_timed_batteries_a_spawner_search_waits_for_the_mates_at_the_stations() {
    let (mut s, items) = fair();
    s.view.mode = Mode::Teams(TeamMode::TimedBatteries);
    s.battery(BatteryState::Free(items[1]));
    s.battery(BatteryState::Free(items[2]));
    let spawners = (0..3).map(TargetRef::Spawner).collect::<Vec<_>>();
    assert_eq!(collects(&s), spawners);
    s.team.running.stationed = vec![3];
    assert_eq!(collects(&s), spawners, "no message: a mate at a station holds nothing");
    s.team.loose.announced = Some(crate::v026g::bots::know::Announced { placed: 2, at: s.view.clock - 1_900 });
    assert!(collects(&s).is_empty(), "1.9 s after the message a mate at a station looks first");
    s.team.running.stationed = vec![0];
    assert_eq!(collects(&s), spawners, "its own Station play");
    s.team.running.stationed = vec![3];
    s.current = Some((PlayKind::Collect, TargetRef::Spawner(0), s.view.clock));
    assert!(collects(&s).contains(&TargetRef::Spawner(0)), "{:?}", collects(&s));
    s.current = None;
    // The glance over (2 s after the message), the search starts with the mate still at his station.
    s.view.clock += 100;
    assert_eq!(collects(&s), spawners, "2.0 s after the message");
    // The battery mode has no stations: the rule is timed batteries' alone.
    s.view.clock -= 100;
    s.view.mode = Mode::Teams(TeamMode::Batteries);
    assert_eq!(collects(&s), spawners);
}

/// With the battery cheat off a bot goes only for the batteries its
/// team knows of; while some are missing it looks at the spawners'
/// spots (no more bots than batteries missing), a known battery first;
/// a look ends once a bot of the team has seen the spot, and a fetch
/// gives up when the battery is seen gone.
#[test]
fn without_the_cheat_a_bot_takes_known_batteries_and_looks_for_the_rest() {
    use crate::v026g::bots::know::KnownBattery;
    let (mut s, items) = fair();
    // Two batteries, at spawners 1 and 2; the team knows neither.
    s.battery(BatteryState::Free(items[1]));
    s.battery(BatteryState::Free(items[2]));
    let spawners = (0..3).map(TargetRef::Spawner).collect::<Vec<_>>();
    assert_eq!(collects(&s), spawners);
    // Two bots looking already: no more.
    s.team.running.searching = vec![(1, 0), (2, 1)];
    assert!(collects(&s).is_empty());
    // One looking at spawner 2: the others are left to this bot.
    s.team.running.searching = vec![(1, 2)];
    assert_eq!(collects(&s), spawners[..2].to_vec());
    // A bot saw battery 0 at spawner 1: it comes first, spawner 1
    // needs no look, and one battery is missing.
    s.team.set_battery(
        0,
        Some(KnownBattery {
            at: items[1],
            time: s.view.clock,
            hud: false,
        }),
    );
    s.team.running.searching.clear();
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    out.sort_by(|a, b| b.score.get().total_cmp(&a.score.get()));
    let targets: Vec<TargetRef> = out.iter().map(|c| c.target).collect();
    assert_eq!(targets[0], TargetRef::Battery(0), "{out:?}");
    assert!(!targets.contains(&TargetRef::Spawner(1)));
    assert_eq!(s.cx(0).batteries_unaccounted(), 1);
    s.team.running.searching = vec![(1, 2)];
    assert_eq!(collects(&s), vec![TargetRef::Battery(0)]);
    s.team.running.searching.clear();
    // Looking at spawner 0: it walks there until the spot is seen.
    let target = TargetRef::Spawner(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Search);
    let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
        panic!("goes to look");
    };
    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(items[0]) < 2.0));
    s.view.clock += 1_000;
    s.team.saw_spawner(0, s.view.clock);
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Done("looked at the spot")
    );
    // Fetching battery 0: once its spot is seen empty (an enemy took
    // it), the fetch gives up.
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut state = start(target, &s.cx(0), &mut rng);
    assert!(matches!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Continue(_)
    ));
    s.view.batteries[0] = BatteryState::Carried(Some(5));
    assert!(
        matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ),
        "not seen gone yet: still believed there"
    );
    s.team.set_battery(0, None);
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("the battery is gone")
    );
}

/// The field with toxic ground (on all match) ringing a pocket round
/// (20, 0, 30) with four battery spawners in it (with `pocket`), and
/// one spawner at (55, 0, 12) on the enemy's side; the battery cheat
/// off, three batteries lying unseen in the pocket (level_01's swamp
/// in small).
fn swamp(pocket_spawners: bool) -> Scenario {
    use mapdata::BatterySpawner;
    let pocket = [(18.0, 28.0), (22.0, 28.0), (18.0, 32.0), (22.0, 32.0)];
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        let wall = |x: f32, z: f32, hx: f32, hz: f32| Shape {
            kind: ShapeKind::Box,
            center: Vec3::new(x, 1.0, z),
            rotation: Rotation::IDENTITY,
            half: Vec3::new(hx, 1.0, hz),
        };
        {
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: Vec3::new(20.0, 0.0, 30.0),
                protection: None,
                damage_type: "toxic".into(),
                damage: None,
                shapes: vec![
                    wall(20.0, 25.0, 5.5, 0.5),
                    wall(20.0, 35.0, 5.5, 0.5),
                    wall(15.0, 30.0, 0.5, 5.5),
                    wall(25.0, 30.0, 0.5, 5.5),
                ],
            });
        }
        let inside = if pocket_spawners { &pocket[..] } else { &[] };
        map.battery_spawners = inside
            .iter()
            .chain(&[(55.0, 12.0)])
            .map(|&(x, z)| BatterySpawner {
                position: Vec3::new(x, 0.0, z),
                item: Vec3::new(x, 0.3, z),
                layer: "default".into(),
            })
            .collect();
    });
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tuning.cheats.batteries = false;
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    for &(x, z) in &pocket[..3] {
        s.battery(BatteryState::Free(Vec3::new(x, 0.3, z)));
    }
    s
}

fn score_of(s: &Scenario, target: TargetRef) -> Option<f32> {
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    out.iter()
        .find(|c| c.target == target)
        .map(|c| c.score.get())
}

/// Match 0x7db2c16a: three batteries lay in level_01's swamp (no way
/// in all match) and team 0 searched spawners' spots 12.4 bot-minutes
/// for them, 30 deaths. The shut spots count among the spots the
/// missing batteries may lie at (and surely keep them), so a far spot
/// on the enemy's side, likely cleared by him, weighs little; the
/// team's deaths there lately take it off the list.
#[test]
fn a_search_counts_the_spots_no_way_leads_to_and_the_teams_losses() {
    use crate::v026g::bots::know::Loss;
    // Without the pocket's spots the missing three must be at the far
    // one: offered at full chance.
    let open_far = score_of(&swamp(false), TargetRef::Spawner(0)).expect("offered");
    // The pocket's spots, shut all match: never offered themselves,
    // and the far spot weighs less (the three may well lie there).
    let far = TargetRef::Spawner(4);
    let mut s = swamp(true);
    assert!(s.cx(0).shut_all_match(Vec3::new(18.0, 0.3, 28.0)));
    assert!(!s.cx(0).shut_all_match(Vec3::new(55.0, 0.3, 12.0)));
    for i in 0..4 {
        assert_eq!(score_of(&s, TargetRef::Spawner(i)), None);
    }
    let shut_far = score_of(&s, far).expect("still a chance");
    assert!(shut_far < open_far * 0.5, "{shut_far} against {open_far}");
    // Early in the match the enemy has had no time to clear his side:
    // more likely there.
    s.view.clock = 30_000;
    assert!(score_of(&s, far).unwrap() > shut_far);
    s.view.clock = 300_000;
    // A teammate died on the way there a moment ago: less; a few
    // more by it, none.
    let now = s.view.clock;
    s.team.combat.losses.push(Loss {
        at: Vec3::new(45.0, 0.0, 15.0),
        time: now - 1_000,
        spawner: Some(4),
    });
    let one = score_of(&s, far).expect("one loss");
    assert!(one < shut_far * 0.7, "{one} against {shut_far}");
    for _ in 0..2 {
        s.team.combat.losses.push(Loss {
            at: Vec3::new(53.0, 0.0, 14.0),
            time: now - 2_000,
            spawner: None,
        });
    }
    assert_eq!(score_of(&s, far), None);
    // Forgotten after LOSS_KEEP_MS: as before.
    s.view.clock += crate::v026g::bots::know::LOSS_KEEP_MS + 1;
    s.team.forget_old(s.view.clock);
    assert!(s.team.combat.losses.is_empty());
    assert!(score_of(&s, far).is_some());
}

/// An enemy carrier the team knew of died with a battery its sight
/// cannot find: the look spot is offered above the spawners' spots,
/// one bot walks there and ends when the spot is looked at.
#[test]
fn a_look_where_a_carrier_died_comes_first_and_ends_once_looked_at() {
    use crate::v026g::bots::know::LookSpot;
    let (mut s, items) = fair();
    // Battery 0 dropped at (14, 0, 33), unseen; two more at spawners.
    let dropped = Vec3::new(14.0, 0.0, 33.0);
    s.battery(BatteryState::Free(dropped));
    s.battery(BatteryState::Free(items[1]));
    s.battery(BatteryState::Free(items[2]));
    let look = Vec3::new(13.5, 0.0, 33.5);
    s.team.add_look(LookSpot {
        battery: 0,
        at: look,
        time: s.view.clock,
        until: s.view.clock + crate::v026g::bots::know::LOOK_KEEP_MS,
        theft: false,
    });
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    out.sort_by(|a, b| b.score.get().total_cmp(&a.score.get()));
    assert_eq!(out[0].target, TargetRef::Point(look), "{out:?}");
    assert!(
        out.iter()
            .any(|c| matches!(c.target, TargetRef::Spawner(_)))
    );
    // The play walks there.
    let target = TargetRef::Point(look);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Search);
    let Step::Continue(intent) = step(&mut state, target, &s.cx(0), &mut rng) else {
        panic!("goes to look");
    };
    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(look) < 1.0));
    // Seen there (a bot stood by it): no more look; the battery is
    // known and fetched instead.
    s.team.set_battery(
        0,
        Some(crate::v026g::bots::know::KnownBattery {
            at: dropped,
            time: s.view.clock,
            hud: false,
        }),
    );
    s.team.settle_looks(Side::FIRST, &s.view);
    assert!(s.team.loose.looks.is_empty());
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Done("looked where the carrier died")
    );
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    out.sort_by(|a, b| b.score.get().total_cmp(&a.score.get()));
    assert_eq!(out[0].target, TargetRef::Battery(0));
}

/// Two batteries of ours a thief dropped alive: the spots round our
/// container are offered once each (both batteries' rings are the same
/// spots), all under one slot (one bot looks), and go at their time.
#[test]
fn looks_after_a_dropped_theft_share_one_slot_and_end_in_time() {
    let (mut s, items) = fair();
    s.battery(BatteryState::Free(Vec3::new(14.0, 0.0, 33.0)));
    s.battery(BatteryState::Free(Vec3::new(10.0, 0.0, 33.0)));
    s.battery(BatteryState::Free(items[2]));
    let now = s.view.clock;
    let ring = [
        Vec3::new(16.0, 0.0, 30.0),
        Vec3::new(12.0, 0.0, 34.0),
        Vec3::new(8.0, 0.0, 30.0),
    ];
    s.team.add_theft_looks(0, &ring, now, now + 30_000);
    s.team.add_theft_looks(1, &ring, now, now + 30_000);
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    let looks: Vec<&Candidate> = out
        .iter()
        .filter(|c| matches!(c.target, TargetRef::Point(_)))
        .collect();
    assert_eq!(looks.len(), ring.len(), "{looks:?}");
    assert!(looks.iter().all(|c| c.slot == looks[0].slot), "{looks:?}");
    for at in ring {
        assert!(looks.iter().any(|c| c.target == TargetRef::Point(at)));
    }
    // Their weight 0: none offered.
    s.tuning
        .plays
        .entry(PlayKind::Collect)
        .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Collect))
        .numbers
        .insert(n::THEFT_LOOK_WEIGHT.name().into(), 0.0);
    let mut out = Vec::new();
    candidates(&s.cx(0), &mut out);
    assert!(!out.iter().any(|c| matches!(c.target, TargetRef::Point(_))));
    // Gone after their time.
    s.team.forget_old(now + 30_000);
    assert_eq!(s.team.loose.looks.len(), 2 * ring.len());
    s.team.forget_old(now + 30_001);
    assert!(s.team.loose.looks.is_empty());
}

/// A battery in a pocket that toxic ground (on all match) rings: the
/// floor it lies on is entered from free floors (the pocket's), so the
/// look at its next floors said yes, while the search says no way; now
/// the filter says no too, and a fetch of it gives up at once. One in
/// a ring of a switching zone is still tried (the zone opens).
#[test]
fn a_battery_in_a_pocket_ringed_by_toxic_ground_is_left() {
    let ring = |kind_timer: bool| {
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            let wall = |x: f32, z: f32, hx: f32, hz: f32| Shape {
                kind: ShapeKind::Box,
                center: Vec3::new(x, 1.0, z),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(hx, 1.0, hz),
            };
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: Vec3::new(20.0, 0.0, 30.0),
                protection: None,
                damage_type: "toxic".into(),
                damage: None,
                shapes: vec![
                    wall(20.0, 25.0, 5.5, 0.5),
                    wall(20.0, 35.0, 5.5, 0.5),
                    wall(15.0, 30.0, 0.5, 5.5),
                    wall(25.0, 30.0, 0.5, 5.5),
                ],
            });
        });
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(world, 1.0);
        if kind_timer {
            // As `Hazards::attach` makes a timer group's zone.
            s.tactics.hazards.zones[0].control = crate::v026g::bots::anomalies::Control::Timer;
        }
        s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
        s.battery(BatteryState::Free(Vec3::new(20.0, 0.0, 30.0)));
        s
    };
    let s = ring(false);
    let at = Vec3::new(20.0, 0.0, 30.0);
    assert!(
        s.tactics
            .route(Vec3::new(10.0, 0.0, 10.0), at, s.view.clock, Some(0))
            .is_none(),
        "no way in"
    );
    let goal = s.tactics.world.grid.locate(at, 3.0).unwrap();
    assert!(s.tactics.allowed(goal, s.view.clock, Some(0), false));
    assert!(collects(&s).is_empty());
    let mut s = s;
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("no way to it")
    );
    // A switching ring: not shut all match, but on now and when the body would come to it (no schedule here): the drive's
    // search refuses the battery at once, "the regions rule it out" (`Ctx::search_refuses`), so it is no candidate now.
    let switching = ring(true);
    assert!(switching.cx(0).search_refuses(at, false));
    assert!(collects(&switching).is_empty());
}

/// The field's floor with a walled pit at x 30-34, z 18-22, `depth` m
/// deep. The grid links no plain jump over 0.6 m; the rim jumps fly the
/// client's press (S10c step 3), so a 0.9 m pit is left by a GapJump (no
/// pocket), and 3 m deep it is a pocket with no way out.
pub(in super::super) fn pit_world(depth: f32) -> std::sync::Arc<mapdata::World> {
    use mapdata::{MapData, RayTree, Spawn, Triangle, WalkGrid, WalkerBehaviour};

    use crate::v026g::bots::body::tests::floor;
    let y = -depth;
    let mut tris: Vec<Triangle> = Vec::new();
    tris.extend(floor(0.0, 0.0, 30.0, 40.0, 0.0));
    tris.extend(floor(34.0, 0.0, 80.0, 40.0, 0.0));
    tris.extend(floor(30.0, 0.0, 34.0, 18.0, 0.0));
    tris.extend(floor(30.0, 22.0, 34.0, 40.0, 0.0));
    tris.extend(floor(30.0, 18.0, 34.0, 22.0, y));
    let walker = WalkerBehaviour::BySlope;
    for (a, b) in [
        ((30.0, 18.0), (34.0, 18.0)),
        ((30.0, 22.0), (34.0, 22.0)),
        ((30.0, 18.0), (30.0, 22.0)),
        ((34.0, 18.0), (34.0, 22.0)),
    ] {
        let (p, q) = (Vec3::new(a.0, y, a.1), Vec3::new(b.0, y, b.1));
        let (r, s) = (Vec3::new(b.0, 0.0, b.1), Vec3::new(a.0, 0.0, a.1));
        tris.push(Triangle {
            v: [p, q, r],
            walker,
        });
        tris.push(Triangle {
            v: [p, r, s],
            walker,
        });
    }
    let spawns = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(75.0, 0.0, 10.0)];
    let grid = WalkGrid::build_kept(
        &tris,
        [0.0, 0.0, 80.0, 40.0],
        0.25,
        mapdata::Body {
            max_jump: 0.6,
            ..mapdata::Body::default()
        },
        &spawns,
        &spawns,
    );
    let spawn = |team: i32, at: Vec3| Spawn {
        position: at,
        rotation: Vec3::ZERO,
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    let map = MapData {
        spawns: vec![spawn(0, spawns[0]), spawn(1, spawns[1])],
        ..MapData::default()
    };
    let sight = RayTree::build(&tris);
    std::sync::Arc::new(mapdata::World::assemble(map, grid.into(), sight.into()))
}

/// A battery in an acid cloud (toxic, the face): with the pools routed (F2) the crossing is
/// weighed against the infection pool, which the acid takes and which does not mend, not the body
/// pool it never touches; a mask on the face lowers the cost; a file with no part names (written
/// before format 4) costs what the raw rule says.
#[test]
fn a_toxic_crossing_is_weighed_against_the_infection_pool_when_routed() {
    use crate::v026g::bots::pools::Pools;
    use crate::v026g::bots::zone_cost::ZoneArmour;
    let at = Vec3::new(25.0, 0.0, 32.0);
    let acid = |names: &[&str]| {
        with_zone(
            4.0,
            Some(mapdata::Damage {
                max_hit: 0.01,
                interval_ms: 1000,
                parts: 1,
                part_names: names.iter().map(|n| (*n).to_owned()).collect(),
                ..mapdata::Damage::default()
            }),
        )
    };
    let routed = |mut s: Scenario| {
        s.battery(BatteryState::Free(Vec3::new(25.0, 0.0, 32.0)));
        s
    };
    // Routed, a sick bot (infection 0.1 of 1.0): the cost is in the infection pool and it does not bear it.
    let mut sick = routed(acid(&["face"]));
    sick.pools = Some(Pools {
        infection: 0.1,
        ..Pools::FULL
    });
    let crossing = sick.cx(0).crossing(at).expect("a crossing");
    assert!(crossing.cost().infection > 0.0 && crossing.cost().body == 0.0, "{:?}", crossing.cost());
    assert!(!crossing.fits(&sick.cx(0).budget(), FIXTURE), "{crossing:?}");
    assert_eq!(sick.cx(0).take_block(at), Some("its zone hurts too much"));
    // A healthy bot bears the same walk.
    let mut well = routed(acid(&["face"]));
    well.pools = Some(Pools::FULL);
    assert!(crossing.fits(&well.cx(0).budget(), FIXTURE));
    assert_eq!(well.cx(0).take_block(at), None);
    // A mask: the cost falls by the armour on the face.
    if let Some((mask, armour)) = survarium::v026g::damage::armour().iter().find_map(|a| {
        let v = a.of_type("face", "toxic");
        (v > 0.0).then_some((a, v))
    }) {
        let mut masked = routed(acid(&["face"]));
        masked.pools = Some(Pools::FULL);
        masked.zone_armour = std::sync::Arc::new(ZoneArmour::of_items([mask.dict_id]));
        let worn = masked.cx(0).crossing(at).expect("a crossing");
        let expected = crossing.cost().infection * (1.0 - armour.clamp(0.0, 1.0));
        assert!((worn.cost().infection - expected).abs() < 1e-5, "{worn:?}");
    }
    // No part names (format 3): the raw hit in the body pool.
    let old = routed(acid(&[]));
    let old_crossing = old.cx(0).crossing(at).expect("a crossing");
    assert!(old_crossing.cost().body > 0.0 && old_crossing.cost().infection == 0.0);
    assert!((crossing.cost().infection - old_crossing.cost().body).abs() < 1e-5);
}

/// Cologne CG-11: a battery in a pit no carrier gets out of is no
/// Collect candidate, and says why; one in a pit 0.9 m deep (pit A's rim),
/// which the rim jumps' flown press leaves (no pocket), still is.
#[test]
fn a_battery_in_a_pocket_no_carrier_leaves_is_not_taken() {
    let scene = |depth: f32| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(pit_world(depth), 1.0);
        s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
        s.battery(BatteryState::Free(Vec3::new(32.0, -depth, 20.0)));
        s
    };
    // The deep pit has no way out on the grid: no way is planned in, so
    // it holds no stand, and the block is still the pocket's.
    let deep = scene(3.0);
    let at = Vec3::new(32.0, -3.0, 20.0);
    assert_eq!(deep.tactics.stand_to_take(at), None);
    assert!(deep.cx(0).in_pocket(at));
    assert!(!deep.cx(0).escape_known(at, true));
    assert_eq!(deep.cx(0).take_block(at), Some(POCKET_BLOCK));
    assert!(collects(&deep).is_empty());
    let blocks = take_blocks(&deep.cx(0), &[]);
    let whys: Vec<_> = blocks.list.iter().map(|&(b, why, _)| (b, why)).collect();
    assert_eq!(whys, vec![(0, Some(POCKET_BLOCK))]);
    let rim = scene(0.9);
    let at = Vec3::new(32.0, -0.9, 20.0);
    let stand = rim.tactics.stand_to_take(at).expect("a stand");
    // 0.9 m deep the rim jumps fly the client's press out (a GapJump, S10c step 3): no pocket, a way out for a carrier too.
    assert!(!rim.cx(0).in_pocket(stand));
    let grid = &rim.tactics.world.grid;
    let out = |l: &&mapdata::OffLink| l.kind == mapdata::LinkKind::GapJump && grid.position(l.from).y < -0.8 && grid.position(l.to).y > -0.1;
    assert!(grid.off_links().iter().any(|l| out(&l)), "a flown press out");
    assert!(rim.cx(0).escape_known(stand, true));
    assert_eq!(rim.cx(0).take_block(at), None);
    assert_eq!(collects(&rim), vec![TargetRef::Battery(0)]);
}

/// The real maps (private files; `SRP_MAPDATA_DIR`, in release): for
/// every battery spawner of the battery modes and a bot at each side's
/// first spawn, Collect's filter (`Ctx::reachable`) says what the
/// route search says, every zone on (as before the anomalies' attach).
/// At 8c1ce49 they disagreed on 11 spawners (22 of 982 pairs, on
/// level_01, 02, 03 and 07): pockets ringed by toxic ground, where the
/// filter's look at the goal's next floors said yes and the search no
/// (battery 4 of the owner's match of 2026-10-16: 183 takes).
#[test]
#[ignore = "needs the private map files"]
fn collects_filter_agrees_with_the_search_on_the_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let mut wrong = Vec::new();
    let mut pairs = 0;
    for level in 1..=8u8 {
        for mode in [2u8, 3] {
            let path =
                std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let map = mapdata::MapData::read(&path).unwrap();
            let world = std::sync::Arc::new(mapdata::World::build(
                map,
                mapdata::CELL,
                mapdata::Body::default(),
            ));
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tactics = Tactics::new(world.clone(), 1.0);
            let started = std::time::Instant::now();
            let spawn = world
                .grid
                .locate(world.map.spawns[0].position, 1.5)
                .unwrap();
            assert!(s.tactics.past_fixed_zones(spawn));
            eprintln!(
                "level {level} mode {mode}: past the fixed zones in {:.2} ms",
                started.elapsed().as_secs_f64() * 1e3
            );
            for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                let Some(stand) = s.tactics.stand_to_take(spawner.item) else {
                    continue;
                };
                for side in [0, 1] {
                    let Some(from) = world
                        .map
                        .spawns
                        .iter()
                        .find(|spawn| spawn.team == side)
                        .map(|spawn| spawn.position)
                    else {
                        continue;
                    };
                    s.side = Some(side);
                    s.bot(0, side as u8, from);
                    let filter = s.cx(0).reachable(stand, false);
                    let search = s
                        .tactics
                        .route(from, stand, s.view.clock, Some(side))
                        .is_some();
                    pairs += 1;
                    if filter != search {
                        wrong.push((level, mode, i, side, filter, search));
                    }
                }
            }
        }
    }
    eprintln!("{} of {pairs} disagree", wrong.len());
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The real maps (private files; `SRP_MAPDATA_DIR`, in release): each
/// battery spawner's take stand, whether it is in a pocket and has a
/// way out for a carrier or anyone, and the first reason a bot at side
/// 0's spawn may not take it (CG-11). Prints only.
#[test]
#[ignore = "needs the private map files"]
fn zone_crossings_on_the_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let (mut zoned, mut found, mut fit) = (0, 0, 0);
    for level in 1..=8u8 {
        for mode in [2u8, 3] {
            let path =
                std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let Ok(map) = mapdata::MapData::read(&path) else {
                continue;
            };
            let world = std::sync::Arc::new(mapdata::World::build(
                map,
                mapdata::CELL,
                mapdata::Body::default(),
            ));
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tactics = Tactics::new(world.clone(), 1.0);
            for team in [0u8, 1] {
                let Some(spawn) = world.map.spawns.iter().find(|p| p.team == i32::from(team))
                else {
                    continue;
                };
                s.bot(0, team, spawn.position);
                for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                    let cx = s.cx(0);
                    let at = spawner.item;
                    let Some(stand) = s.tactics.stand_to_take(at) else {
                        continue;
                    };
                    if !cx.needs_crossing(stand) {
                        continue;
                    }
                    zoned += 1;
                    let crossing = cx.crossing(at);
                    found += usize::from(crossing.is_some());
                    fit += usize::from(crossing.is_some_and(|c| c.fits(&Budget::raw(1.0), FIXTURE)));
                    eprintln!(
                        "level {level} mode {mode} team {team} spawner {i}: {:?} cost {:?} block {:?}",
                        crossing.map(|c| (c.edge.distance_xz(stand), c.leg, c.at_per_s)),
                        crossing.map(|c| c.cost()),
                        cx.take_block(at),
                    );
                }
            }
        }
    }
    eprintln!("zoned (per team) {zoned}, a crossing {found}, within budget {fit}");
}

/// The spawners whose stand needs a crossing and has no straight one (`Ctx::crossing` is none): the route
/// over the zones' floors from the team's spawn that the motor's crossing search finds
/// (`crossing::start` with `crossable`), its length, its damage (`crossing::hurt`, raw, body pool) and
/// whether a bot of full health bears it. Prints only.
#[test]
#[ignore = "needs the private map files"]
fn dry_way_spawners_on_the_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let (mut shut, mut routed, mut borne, mut cheap_found, mut cheap_borne) = (0, 0, 0, 0, 0);
    for level in 1..=8u8 {
        for mode in [2u8, 3] {
            let path =
                std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let Ok(map) = mapdata::MapData::read(&path) else {
                continue;
            };
            let world = std::sync::Arc::new(mapdata::World::build(
                map,
                mapdata::CELL,
                mapdata::Body::default(),
            ));
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tactics = Tactics::new(world.clone(), 1.0);
            for team in [0u8, 1] {
                let Some(spawn) = world.map.spawns.iter().find(|p| p.team == i32::from(team))
                else {
                    continue;
                };
                s.bot(0, team, spawn.position);
                let Some(from) = world.grid.locate(spawn.position, 3.0) else {
                    continue;
                };
                let mut cheapest = None;
                for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                    let cx = s.cx(0);
                    let at = spawner.item;
                    let Some(stand) = s.tactics.stand_to_take(at) else {
                        continue;
                    };
                    if !cx.needs_crossing(stand) || cx.crossing(at).is_some() {
                        continue;
                    }
                    shut += 1;
                    let Some(to) = world.grid.locate(stand, 3.0) else {
                        continue;
                    };
                    let mut floors = usize::MAX;
                    let route = crate::v026g::bots::crossing::start(
                        &s.tactics,
                        from,
                        to,
                        Access { time: 0, side: Some(i32::from(team)), objective: false },
                        &crate::v026g::bots::crossing::tests::fixture(1.0),
                        &crate::v026g::bots::route_filter::RouteFilter::open(),
                        &mut floors,
                    )
                    .ok()
                    .flatten();
                    let hurt = route
                        .as_ref()
                        .map(|r| crate::v026g::bots::crossing::hurt(&s.tactics, r, 0.0, r.length(), None));
                    let cheapest = cheapest.get_or_insert_with(|| {
                        crate::v026g::bots::zone_search::Cheapest::from(&s.tactics, from, Some(i32::from(team)), None)
                    });
                    let dear = world.grid.locate(stand, 3.0).and_then(|to| cheapest.path_to(to)).map(|p| {
                        crate::v026g::bots::zone_search::walk_cost(&s.tactics, &p, None)
                    });
                    cheap_found += usize::from(dear.is_some());
                    cheap_borne += usize::from(dear.is_some_and(|(c, _)| crate::v026g::bots::crossing::tests::fixture(1.0).bears(c)));
                    eprintln!("    cheapest: {:?}", dear.map(|(c, m)| (c.body, m)));
                    routed += usize::from(route.is_some());
                    borne += usize::from(hurt.is_some_and(|h| crate::v026g::bots::crossing::tests::fixture(1.0).bears(h)));
                    eprintln!(
                        "level {level} mode {mode} team {team} spawner {i}: route {:?} m, hurt {hurt:?}, borne at full health {}",
                        route.as_ref().map(|r| r.length()),
                        hurt.is_some_and(|h| crate::v026g::bots::crossing::tests::fixture(1.0).bears(h)),
                    );
                }
            }
        }
    }
    eprintln!("no straight crossing (per team) {shut}, a route over the zones {routed}, borne at full health {borne}; the cheapest way found {cheap_found}, borne {cheap_borne}");
}

/// The field with a slab of a harsh zone (always on) whose top lies 0.27 m under the floor, `half` m each way round
/// (25, 32): the floors over it are inside the marks' margin of 1 m (routes keep off) and out of the zone itself.
fn with_slab(half: f32) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "slab".into(),
            team: -1,
            position: Vec3::new(25.0, -1.27, 32.0),
            protection: None,
            damage_type: "radiation".into(),
            damage: Some(mapdata::Damage {
                max_hit: 0.1,
                interval_ms: 1000,
                parts: 2,
                ..mapdata::Damage::default()
            }),
            shapes: vec![Shape {
                kind: ShapeKind::Box,
                center: Vec3::new(25.0, -1.27, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(half, 1.0, half),
            }],
        });
    });
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s
}

/// A battery on a floor 0.27 m over a harsh zone's top (Vector Laboratory's spawner 26, the owner's marked
/// battery of 2026-10-27): the margin's marks priced a crossing to it as a walk in the zone ("its zone hurts too
/// much"); the zone's shape does not hurt there, so it is taken, and as before where the body is in the zone.
#[test]
fn a_battery_over_a_zones_top_is_priced_by_the_shape_and_not_the_margin() {
    use crate::v026g::bots::hazards::HurtFloors;
    let at = Vec3::new(25.0, 0.0, 32.0);
    let mut s = with_slab(2.0);
    s.battery(BatteryState::Free(at));
    let HurtFloors::Shape { band_permille } = s.cx(0).rules().hurt.floors else {
        panic!("shape pricing is always active");
    };
    let band_share = f32::from(band_permille) / 1000.0;
    let shape = s.cx(0).crossing(at).expect("a crossing");
    assert!(shape.at_per_s.most() > 0.0 && band_share > 0.0 && band_share < 1.0, "{shape:?}");
}

/// The motor's route to a battery whose stand the margin alone marks meets the zones' floors only in the last
/// metre before its stop: a crossing.
#[test]
fn a_route_that_meets_the_zone_only_in_its_last_metre_is_a_crossing_when_total() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let s = with_slab(0.05);
    let rule = memo::RoutedRule {
        hurt: crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38),
    };
    let stop = 2.0;
    let crossing = routed_crossing_to(&s.tactics, at, Some(0), stop, None, rule)
        .expect("the route is the take");
    assert!(crossing.routed && crossing.leg == Cost::ZERO && crossing.walk_m == 0.0, "{crossing:?}");
    let grid = &s.tactics.world.grid;
    let edge = grid.locate(crossing.edge, 1.5).unwrap();
    assert!(s.tactics.hazards.hazard_free(edge), "a dry floor: {crossing:?}");
    assert!(crossing.edge.distance_xz(at) < 4.0, "{crossing:?}");
    assert!(crossing.fits(&Budget::raw(1.0), FIXTURE), "{crossing:?}");
}

/// [crossing prewarm] The routed crossing's entry search kept in the match's memo (`Memo::entry`) gives the crossing the search
/// gives, under every rule and armour asked; the second ask reads the kept way (one search for two asks), and a way made at map
/// load (`Memo::prewarm_entries`, a spawner at the battery) leaves the play's ask none to make.
#[test]
fn a_kept_entry_search_gives_the_searchs_crossing() {
    use crate::v026g::bots::zone_cost::ZoneArmour;
    let at = Vec3::new(25.0, 0.0, 32.0);
    let s = with_slab(0.05);
    let rule = memo::RoutedRule {
        hurt: crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38),
    };
    let stop = 2.0;
    let armour = ZoneArmour::of_items([1u16]);
    for armour in [None, Some(&armour)] {
        let kept = memo::Memo::default();
        let searched = routed_crossing_to(&s.tactics, at, Some(0), stop, armour, rule);
        let first = routed_crossing_via(&s.tactics, Some(&kept), at, Some(0), stop, armour, rule);
        let again = routed_crossing_via(&s.tactics, Some(&kept), at, Some(0), stop, armour, rule);
        assert_eq!((first, again), (searched, searched), "{armour:?}");
        assert_eq!(kept.entry_counts(), (2, 1));
    }
    // A zone so wide that no straight walk crosses to the battery (`with_hurting`'s), with a spawner at it.
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: Vec3::new(25.0, 0.0, 32.0),
            protection: None,
            damage_type: "toxic".into(),
            damage: Some(mapdata::Damage { max_hit: 0.01, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() }),
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: Vec3::new(25.0, 1.0, 32.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(26.0, 26.0, 26.0),
            }],
        });
        map.battery_spawners = vec![mapdata::BatterySpawner { position: at, item: at, layer: String::new() }];
    });
    s.tactics = Tactics::new(world, 1.0);
    let kept = memo::Memo::default();
    let asks = [(None, rule), (Some(std::sync::Arc::new(armour.clone())), rule)];
    let made = kept.prewarm_entries(&s.tactics, &asks);
    eprintln!("prewarm: {made:?}");
    assert_eq!(made.stands, 1, "the spawner's stand needs a crossing: {made:?}");
    assert!(made.searches > 0, "{made:?}");
    let stand = s.tactics.stand_to_take(at).unwrap();
    for (armour, rule) in &asks {
        let via = routed_crossing_via(&s.tactics, Some(&kept), stand, Some(0), 0.0, armour.as_deref(), *rule);
        assert_eq!(via, routed_crossing_to(&s.tactics, stand, Some(0), 0.0, armour.as_deref(), *rule));
    }
    assert_eq!(kept.entry_counts(), (2, 0), "made at load, none searched in play");
}

/// [sliced load] The map's load in polls makes the entries the load made at once, whole: a spawner at a battery no straight
/// walk crosses to, two armours, a few floors a poll.
#[test]
fn a_load_in_polls_makes_the_entries_the_load_made_at_once() {
    use crate::v026g::bots::plays::memo::{LoadBudget, Memo};
    use crate::v026g::bots::zone_cost::ZoneArmour;
    let at = Vec3::new(25.0, 0.0, 32.0);
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: at,
            protection: None,
            damage_type: "toxic".into(),
            damage: Some(mapdata::Damage { max_hit: 0.01, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() }),
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: at + Vec3::new(0.0, 1.0, 0.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(26.0, 26.0, 26.0),
            }],
        });
        map.battery_spawners = vec![mapdata::BatterySpawner { position: at, item: at, layer: String::new() }];
    });
    let mut tactics = Tactics::new(world, 1.0);
    let rule = memo::RoutedRule {
        hurt: crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38),
    };
    let asks = [(None, rule), (Some(std::sync::Arc::new(ZoneArmour::of_items([1u16]))), rule)];
    let budget = LoadBudget { way_pops: 7, stand_floors: 3, unit_floors: 3, entry_pops: 50, straight_checks: 1, artefact_floors: 3 };
    let counts = Memo::assert_load_is_the_prewarm(&mut tactics, &asks, budget, |_, _| {});
    assert_eq!(counts.entries.stands, 1, "{counts:?}");
    assert!(counts.entries.searches > 0, "{counts:?}");
    assert!(counts.polls > 3, "{counts:?}");
}

/// [entry slices] A zone so wide that no straight walk crosses to the battery at `at` (`with_hurting`'s), the field's.
fn wide_toxic_zone(at: Vec3) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: at,
            protection: None,
            damage_type: "toxic".into(),
            damage: Some(mapdata::Damage { max_hit: 0.01, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() }),
            shapes: vec![Shape {
                kind: ShapeKind::Sphere,
                center: at + Vec3::new(0.0, 1.0, 0.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(26.0, 26.0, 26.0),
            }],
        });
    });
    s.tactics = Tactics::new(world, 1.0);
    s
}

/// [entry slices] The bound: an armour asking after another armour's search gets that search's way (`Memo::entry_ask`,
/// counted as cut by the bound), priced for itself, and that way's price under its own leg price is never below its own
/// search's way's (`zone_search::entry_price`): the bound never gives a cheaper way than the armour's own search.
#[test]
fn another_armours_way_is_never_cheaper_than_the_armours_own() {
    use crate::v026g::bots::zone_cost::ZoneArmour;
    use crate::v026g::bots::zone_search::{cheapest_entry, entry_price};
    let at = Vec3::new(25.0, 0.0, 32.0);
    let s = wide_toxic_zone(at);
    let rule = memo::RoutedRule {
        hurt: crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38),
    };
    let grid = &s.tactics.world.grid;
    let spawn = s.tactics.world.map.spawns.iter().find(|p| p.team == 0).expect("a side 0 spawn");
    let from = grid.locate(spawn.position, 3.0).expect("the spawn's floor");
    let goal = grid.locate(at, 3.0).expect("the battery's floor");
    let worn = ZoneArmour::of_items([1u16]);
    let armours = [None, Some(&worn)];
    let leg = |armour: Option<&ZoneArmour>, node| s.tactics.hazards.leg_cost_per_s(grid, node, armour, rule.hurt).most();
    for (first, then) in [(armours[0], armours[1]), (armours[1], armours[0])] {
        let kept = memo::Memo::default();
        let searched_first = routed_crossing_via(&s.tactics, Some(&kept), at, Some(0), 2.0, first, rule);
        assert_eq!(searched_first, routed_crossing_to(&s.tactics, at, Some(0), 2.0, first, rule), "the first armour's own");
        assert!(searched_first.is_some(), "a routed crossing to the battery");
        let bound = routed_crossing_via(&s.tactics, Some(&kept), at, Some(0), 2.0, then, rule).expect("the bound's crossing");
        assert_eq!(kept.slice_counts().bound, 1, "the second armour's search cut");
        assert_eq!(kept.entry_counts(), (2, 1), "one search for two armours");
        let memo::EntryAsk::Way(Some(way)) = kept.entry_ask(&s.tactics, from, goal, 0, then, rule.hurt) else {
            panic!("the kept way");
        };
        let own = cheapest_entry(&s.tactics, from, goal, Some(0), |n| leg(then, n), ENTRY_WITHIN_M).expect("its own way");
        let (bound_price, own_price) =
            (entry_price(&s.tactics, &way, |n| leg(then, n)), entry_price(&s.tactics, &own, |n| leg(then, n)));
        eprintln!("bound {bound_price} own {own_price}, {} and {} floors", way.len(), own.len());
        assert!(bound_price >= own_price, "the bound {bound_price} below its own {own_price}");
        // The crossing on the bound's way is priced for the asking armour: its own leg, the same way.
        assert_eq!(bound.edge, grid.position(way[0]), "{bound:?}");
        assert!(bound.routed, "{bound:?}");
    }
}

/// [entry slices] An entry search run in slices (a pop budget a run, `zone_search::PopBudget`) gives the way the whole search
/// gives, floor for floor, whatever the budget; through the memo, the ask is not yet answered (and no crossing kept) while its
/// search is under way, the polls run it on by themselves (`Memo::new_poll`), and the answer is then the whole search's.
#[test]
fn an_entry_search_in_slices_is_the_whole_search() {
    use crate::v026g::bots::zone_search::{EntrySearch, EntryStep, EntrySteps, PopBudget, cheapest_entry};
    let at = Vec3::new(25.0, 0.0, 32.0);
    let s = wide_toxic_zone(at);
    let hurt = crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38);
    let grid = &s.tactics.world.grid;
    let spawn = s.tactics.world.map.spawns.iter().find(|p| p.team == 0).expect("a side 0 spawn");
    let from = grid.locate(spawn.position, 3.0).expect("the spawn's floor");
    let goal = grid.locate(at, 3.0).expect("the battery's floor");
    let leg = |node| s.tactics.hazards.leg_cost_per_s(grid, node, None, hurt).most();
    let whole = cheapest_entry(&s.tactics, from, goal, Some(0), leg, ENTRY_WITHIN_M);
    assert!(whole.as_ref().is_some_and(|w| w.len() > 2), "a way over the zone: {whole:?}");
    for pops in [1u64, 7, 100, 1_000] {
        // Kept steps for every other budget (made by the first), new ones for the first: both give the whole search's way.
        let mut steps = EntrySteps::new(from, goal, Some(0), ENTRY_WITHIN_M);
        let mut search = EntrySearch::asked(&s.tactics, goal, Some(0));
        let mut runs = 0;
        let sliced = loop {
            runs += 1;
            match search.run(&s.tactics, &mut steps, leg, &mut PopBudget::Left(pops)) {
                EntryStep::Done(way) => break way,
                EntryStep::Pending => assert!(runs < 1_000_000, "it ends"),
            }
        };
        assert_eq!(sliced, whole, "{pops} pops a run");
        if pops < 100 {
            assert!(runs > 1, "{pops} pops a run: {runs} runs");
        }
    }
    // Through the memo: a poll's budget of 7 pops.
    let rule = memo::RoutedRule { hurt };
    let kept = memo::Memo::default();
    kept.new_poll(Some(&s.tactics), 7);
    assert_eq!(kept.crossing_ask(&s.tactics, at, Some(0), 2.0, None, rule), CrossingAsk::Pending, "not yet");
    let mut polls = 0;
    while kept.slice_counts().runs == 0 {
        kept.new_poll(Some(&s.tactics), 7);
        polls += 1;
        assert!(polls < 1_000_000, "it ends");
    }
    let answer = kept.crossing_ask(&s.tactics, at, Some(0), 2.0, None, rule);
    assert_eq!(answer, CrossingAsk::Known(routed_crossing_to(&s.tactics, at, Some(0), 2.0, None, rule)), "the whole search's");
    let counts = kept.slice_counts();
    assert_eq!((counts.sliced, counts.bound), (1, 0), "{counts:?}");
    assert_eq!(counts.waited_polls, polls, "{counts:?}");
    assert!(counts.runs > 1, "{counts:?}");
}

/// A team that asks at once for the ways to a dozen stands in a zone has them searched one after another: a poll begins no search that it
/// has no pops left for, so the floors where a search starts are looked for once for each, and every way is the whole search's.
#[test]
fn entry_searches_asked_at_once_begin_one_after_another() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let s = wide_toxic_zone(at);
    let hurt = crate::v026g::bots::hazards::HurtTest::of(&crate::v026g::bots::tuning::Tuning::default().hazard, 0.38);
    let rule = memo::RoutedRule { hurt };
    let stands: Vec<Vec3> = (0..6).map(|k| at + Vec3::new(k as f32 * 0.5 - 1.0, 0.0, 0.0)).collect();
    let kept = memo::Memo::default();
    kept.new_poll(Some(&s.tactics), 7);
    memo::entry_steps_counts::take();
    let ask = |stand: &Vec3| kept.crossing_ask(&s.tactics, *stand, Some(0), 0.0, None, rule);
    assert!(stands.iter().all(|stand| ask(stand) == CrossingAsk::Pending));
    assert_eq!(memo::entry_steps_counts::take(), (0, 1), "one begun");
    let mut polls = 0;
    while stands.iter().any(|stand| ask(stand) == CrossingAsk::Pending) {
        kept.new_poll(Some(&s.tactics), 1_000);
        polls += 1;
        assert!(polls < 1_000_000, "it ends");
    }
    assert_eq!(memo::entry_steps_counts::take().1, stands.len() as u64 - 1, "each begun once");
    for stand in &stands {
        assert_eq!(ask(stand), CrossingAsk::Known(routed_crossing_to(&s.tactics, *stand, Some(0), 0.0, None, rule)), "{stand:?}");
    }
}

/// The real maps (private files; `SRP_MAPDATA_DIR`; `ZONES_TUNING` a merge patch file over the defaults, none: the
/// defaults): for each battery spawner whose stand needs a crossing, per side, on the live grid (the code
/// default's body and links) with the anomalies attached and hazard margin 1.0, the first reason a bot at the
/// side's spawn may not take it and its crossing's cost. One `zone_survey` line each, to diff between tunings
/// (`before`: `{"hazard": {"hurt_by_shape": false, "route_crossing": "strict"}}`). Prints only.
#[test]
#[ignore = "needs the private map files"]
fn zone_survey_on_the_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let tuning = match std::env::var_os("ZONES_TUNING") {
        Some(path) => crate::v026g::bots::tuning::Tuning::load(std::path::Path::new(&path)).unwrap(),
        None => crate::v026g::bots::tuning::Tuning::default(),
    };
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let (mut needs, mut open) = (0, 0);
    for level in 1..=8u8 {
        for mode in Mode::ALL.map(Mode::id) {
            let path = std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let Ok(map) = mapdata::MapData::read(&path) else {
                continue;
            };
            let world = std::sync::Arc::new(mapdata::World::build(
                map,
                mapdata::CELL,
                defaults.grid_body(),
            ));
            for team in [0u8, 1] {
                let Some(spawn) = world.map.spawns.iter().find(|p| p.team == i32::from(team)) else {
                    continue;
                };
                let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
                s.tuning = tuning.clone();
                s.tactics = Tactics::new(world.clone(), 1.0);
                s.tactics.hazards.attach(crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0));
                s.side = Some(i32::from(team));
                s.bot(0, team, spawn.position);
                for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                    let cx = s.cx(0);
                    let at = spawner.item;
                    let Some(stand) = s.tactics.stand_to_take(at) else {
                        continue;
                    };
                    if !cx.needs_crossing(stand) {
                        continue;
                    }
                    needs += 1;
                    let block = cx.take_block(at);
                    open += usize::from(block.is_none());
                    let crossing = cx.crossing(at);
                    eprintln!(
                        "zone_survey level {level} mode {mode} team {team} spawner {i}: block {block:?} crossing {:?}",
                        crossing.map(|c| (
                            (c.edge.distance_xz(stand) * 10.0).round() / 10.0,
                            c.routed,
                            (c.cost().most() * 1000.0).round() / 1000.0
                        )),
                    );
                }
            }
        }
    }
    eprintln!("zone_survey total: needs a crossing {needs}, takeable {open}");
}

/// [A395a] Vector Laboratory's batteries whose stand is on a zone's margin and that the client hurts no body on (the
/// battery floor, 0.42 m over the pit zone's top): under the capsule's marking each is a take reached from both
/// spawns by a route that walks the band only along its shortest walk in, with no crossing.
#[test]
#[ignore = "needs the private map files"]
fn vector_laboratory_band_batteries_are_reached_without_a_crossing() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let map = mapdata::MapData::read(&std::path::Path::new(&dir).join("level_07_day_2.mapdata")).unwrap();
    let world = std::sync::Arc::new(mapdata::World::build(
        map,
        mapdata::CELL,
        defaults.grid_body(),
    ));
    let mut on_band = 0;
    for (index, spawner) in world.map.battery_spawners.iter().enumerate() {
        let at = spawner.item;
        for team in [0u8, 1] {
            let spawn = world.map.spawns.iter().find(|p| p.team == i32::from(team)).unwrap().position;
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tuning = defaults.clone();
            s.tactics = Tactics::new(world.clone(), crate::v026g::bots::hazards::Marking::of(&defaults.hazard));
            s.tactics.hazards.attach(crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0));
            s.side = Some(i32::from(team));
            s.bot(0, team, spawn);
            let cx = s.cx(0);
            let Some(stand) = s.tactics.stand_to_take(at) else {
                continue;
            };
            let grid = &s.tactics.world.grid;
            let node = grid.locate(stand, 3.0).unwrap();
            if !s.tactics.hazards.in_band(node) {
                continue;
            }
            on_band += 1;
            let route = s.tactics.route(spawn, stand, 0, Some(i32::from(team)));
            let way = s.tactics.band_way(node, crate::v026g::bots::tactics::BandEnd::In).unwrap();
            eprintln!(
                "battery {index} team {team}: stand {stand:?} on the band; needs crossing {} reachable {} route {:?} m, band walk in {} floors",
                cx.needs_crossing(stand),
                cx.reachable(stand, false),
                route.as_ref().map(|r| r.length()),
                way.len()
            );
            assert!(!cx.needs_crossing(stand) && cx.reachable(stand, false), "battery {index}: a plain take");
            let route = route.expect("a route from the spawn");
            let mut d = 0.0;
            while d <= route.length() {
                let p = route.floor_point(d);
                if let Some(n) = grid.locate(p, 0.6)
                    && s.tactics.hazards.zone_of(n).is_some()
                    && !s.tactics.hazards.hits_at(n, 0)
                {
                    assert!(way.iter().any(|&w| grid.position(w).distance_xz(p) <= 0.5), "battery {index}: off its walk in at {p:?}");
                }
                d += 0.25;
            }
        }
    }
    assert!(on_band > 0, "the battery floor's batteries");
}

/// Vector Laboratory's spawner 26 (the owner's marked battery): the walk in from its crossing's edge, and from the
/// floor under it, by the motor's crossing search at full health. Prints only.
#[test]
#[ignore = "needs the private map files"]
fn spawner_26_walk_in_on_the_real_map() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let map = mapdata::MapData::read(&std::path::Path::new(&dir).join("level_07_day_2.mapdata")).unwrap();
    let world = std::sync::Arc::new(mapdata::World::build(
        map,
        mapdata::CELL,
        defaults.grid_body(),
    ));
    let at = world.map.battery_spawners[26].item;
    for team in [0u8, 1] {
        let spawn = world.map.spawns.iter().find(|p| p.team == i32::from(team)).unwrap().position;
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tuning = defaults.clone();
        s.tactics = Tactics::new(world.clone(), 1.0);
        s.tactics.hazards.attach(crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0));
        s.side = Some(i32::from(team));
        s.bot(0, team, spawn);
        let cx = s.cx(0);
        let stand = s.tactics.stand_to_take(at).unwrap();
        let crossing = cx.crossing(at).expect("a crossing");
        eprintln!("walk_in team {team}: stand {stand:?} edge {:?} routed {} walk_m {}", crossing.edge, crossing.routed, crossing.walk_m);
        let grid = &world.grid;
        let to = grid.locate(stand, 3.0).unwrap();
        let under = Vec3::new(crossing.edge.x, crossing.edge.y - 6.0, crossing.edge.z);
        // The way out: from the stand to the spawn by the same search, and what it costs.
        if let Some(home) = grid.locate(spawn, 3.0) {
            let mut floors = usize::MAX;
            let out = crate::v026g::bots::crossing::start(
                &s.tactics,
                to,
                home,
                Access { time: 0, side: Some(i32::from(team)), objective: false },
                &crate::v026g::bots::crossing::tests::fixture(1.0),
                &crate::v026g::bots::route_filter::RouteFilter::open(),
                &mut floors,
            );
            let hurt = out
                .as_ref()
                .ok()
                .and_then(|r| r.as_ref())
                .map(|r| (r.length(), crate::v026g::bots::crossing::hurt(&s.tactics, r, 0.0, r.length(), cx.zone_armour())));
            eprintln!("walk_in   way out to the spawn: length and hurt {hurt:?}");
            let cheapest = crate::v026g::bots::zone_search::Cheapest::from(&s.tactics, to, Some(i32::from(team)), cx.zone_armour());
            let priced = cheapest.path_to(home).map(|path| {
                let mut cost = Cost::ZERO;
                let mut metres = 0.0;
                for pair in path.windows(2) {
                    let d = (grid.position(pair[1]) - grid.position(pair[0])).length();
                    metres += d;
                    cost = cost + s.tactics.hazards.hurt_cost_per_s(&s.tactics.world.grid, pair[1], cx.zone_armour(), cx.rules().hurt) * (d / CROSS_MPS);
                }
                (metres, cost)
            });
            eprintln!("walk_in   cheapest way out (hurt-priced, kit armour): {priced:?}");
        }
        for (name, p) in [("edge", crossing.edge), ("under the edge", under)] {
            let Some(from) = grid.locate(p, 4.0) else {
                eprintln!("walk_in   {name}: no floor");
                continue;
            };
            let mut floors = usize::MAX;
            let route = crate::v026g::bots::crossing::start(
                &s.tactics,
                from,
                to,
                Access { time: 0, side: Some(i32::from(team)), objective: false },
                &crate::v026g::bots::crossing::tests::fixture(1.0),
                &crate::v026g::bots::route_filter::RouteFilter::open(),
                &mut floors,
            );
            let plain = s.tactics.route(grid.position(from), stand, 0, Some(i32::from(team))).map(|r| r.length());
            eprintln!(
                "walk_in   {name} at {:?}: crossing search {:?}, plain {plain:?}",
                grid.position(from),
                route.map(|r| r.map(|r| r.length())).map_err(|_| "error"),
            );
        }
    }
}

#[test]
#[ignore = "needs the private map files"]
fn pocket_stands_on_the_real_maps() {
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
    for level in 1..=8u8 {
        for mode in [2u8, 3] {
            let path =
                std::path::Path::new(&dir).join(format!("level_{level:02}_day_{mode}.mapdata"));
            let Ok(map) = mapdata::MapData::read(&path) else {
                continue;
            };
            let world = std::sync::Arc::new(mapdata::World::build(
                map,
                mapdata::CELL,
                mapdata::Body::default(),
            ));
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tactics = Tactics::new(world.clone(), 1.0);
            let from = world.map.spawns[0].position;
            s.bot(0, world.map.spawns[0].team as u8, from);
            let pockets = (0..world.grid.len())
                .filter(|&n| world.grid.in_pocket(n as mapdata::NodeId))
                .count();
            let mut reasons = std::collections::BTreeMap::<&str, usize>::new();
            for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                let cx = s.cx(0);
                let at = spawner.item;
                let why = cx.take_block(at).unwrap_or("takeable");
                *reasons.entry(why).or_default() += 1;
                if s.tactics.stand_to_take(at).is_none() {
                    eprintln!(
                        "level {level} mode {mode} spawner {i} at {at:?}: no crouched stand"
                    );
                }
                let Some(stand) = s.tactics.stand_to_take(at) else {
                    continue;
                };
                if cx.in_pocket(stand) {
                    eprintln!(
                        "level {level} mode {mode} spawner {i} at {at:?}: stand in a pocket,                              carrier way out {}, anyone's {}, first block: {why}",
                        cx.escape_known(stand, true),
                        cx.escape_known(stand, false),
                    );
                }
            }
            eprintln!(
                "level {level} mode {mode}: {} spawners, {pockets} pocket floors; {reasons:?}",
                world.map.battery_spawners.len()
            );
        }
    }
}

/// Fetching a battery a hazard closes round: the play gives up at once
/// instead of standing till `give_up_s`.
#[test]
fn a_fetch_gives_up_when_no_way_leads_to_the_battery() {
    let mut s = with_toxic(4.0);
    s.battery(BatteryState::Free(Vec3::new(25.0, 0.0, 32.0)));
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("no way to it")
    );
}

/// [zone errand] The field with a zone of 3 m round (20, 0, 20) that `core` switches, a battery in its middle, bot 0 at `feet` and the
/// carrier's way home from it worked out; the clock at `now`.
fn with_core(zones: Vec<Zone>, core: mapdata::Anomaly, feet: Vec3, now: u32) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones = zones;
        map.anomalies = vec![core];
    });
    s.tactics = Tactics::new(world.clone(), 0.5);
    s.tactics.hazards.attach(crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0x8000_0042));
    s.bot(0, 0, feet);
    s.battery(BatteryState::Free(IN_THE_CORE));
    assert!(s.tactics.carrier_static_way(IN_THE_CORE, s.view.containers[0].at, Some(0), true).unwrap().is_some());
    clock(&mut s, now);
    s
}

const IN_THE_CORE: Vec3 = Vec3::new(20.0, 0.0, 20.0);

/// The match at `now`, for the scenario and its zones.
fn clock(s: &mut Scenario, now: u32) {
    s.view.clock = now;
    s.tactics.hazards.advance(now);
}

/// [zone errand] Vostok's transformer Electra round a battery: its floors are shut from 15.15 to 22.25 s, and again from 36.35 s. The
/// battery stays a candidate all the while; the fetch goes to the last dry floor on its carrier's way out and waits there, goes in once
/// the way in, the take and the way out fit, turns back out of the zone when they no longer do, and ends after the longest wait.
#[test]
fn a_battery_in_zones_shut_for_now_is_waited_for_at_their_edge() {
    use crate::v026g::bots::anomalies::tests::electra_map;
    let map = electra_map();
    let mut s = with_core(map.zones.clone(), map.anomalies[0].clone(), Vec3::new(10.0, 0.0, 10.0), 17_000);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, 16_000));
    let mut rng = Rng::new(1);
    let mut state = State::fetch();
    let goal = |step: Step| match step {
        Step::Continue(Intent { go: Go::To { at, .. }, .. }) => at,
        other => panic!("{other:?}"),
    };
    assert_eq!(collects(&s), vec![target], "shut for now, and still offered");
    let edge = goal(step(&mut state, target, &s.cx(0), &mut rng));
    let node = s.tactics.world.grid.locate(edge, 1.0).unwrap();
    assert!(s.tactics.hazards.hazard_free(node) && (3.0..6.0).contains(&edge.distance_xz(IN_THE_CORE)), "{edge:?}");
    assert!(matches!(state, State::Fetch { gate: Gate::Unasked, .. }), "not there yet: {state:?}");
    // On it: it stands there till the way is open, then goes in.
    s.bot(0, 0, edge);
    for now in [19_000, 20_150, 21_500] {
        clock(&mut s, now);
        assert_eq!(goal(step(&mut state, target, &s.cx(0), &mut rng)), edge, "{now}");
        assert!(matches!(state, State::Fetch { gate: Gate::Waits(19_000), .. }), "{state:?}");
    }
    clock(&mut s, 22_300);
    assert_eq!(goal(step(&mut state, target, &s.cx(0), &mut rng)), IN_THE_CORE);
    assert!(matches!(state, State::Fetch { gate: Gate::Begun, .. }), "{state:?}");
    // Being late is counted when it goes in, and turns no fetch back that is in: 1.5 s longer in the zone.
    s.bot(0, 0, Vec3::new(20.0, 0.0, 18.0));
    let mut turned = 0;
    for now in (22_300..36_300).step_by(50) {
        clock(&mut s, now);
        let mut begun = State::Fetch { walk_in: None, gate: Gate::Begun };
        let fresh = goal(step(&mut State::fetch(), target, &s.cx(0), &mut rng));
        turned += u32::from(fresh != goal(step(&mut begun, target, &s.cx(0), &mut rng)));
    }
    assert_eq!(turned, 30);
    s.bot(0, 0, edge);
    // Late in the open time the way in is open and the way out is not: not begun; and one already in turns back to the edge.
    clock(&mut s, 35_500);
    assert!(s.cx(0).reachable(IN_THE_CORE, false), "the way in alone is open");
    let mut late = State::fetch();
    assert_eq!(goal(step(&mut late, target, &s.cx(0), &mut rng)), edge);
    s.bot(0, 0, Vec3::new(20.0, 0.0, 18.0));
    assert_eq!(goal(step(&mut State::fetch(), target, &s.cx(0), &mut rng)), edge);
    // The longest wait over: left, for this bot alone.
    s.bot(0, 0, edge);
    let max = (s.cx(0).num(n::ZONE_WAIT_S) * 1000.0) as u32;
    let since = |ms: u32| State::Fetch { walk_in: None, gate: Gate::Waits(37_000 - ms) };
    clock(&mut s, 37_000);
    assert_eq!(goal(step(&mut since(max), target, &s.cx(0), &mut rng)), edge);
    let over = step(&mut since(max + 1), target, &s.cx(0), &mut rng);
    assert_eq!(over, Step::Failed(ZONE_WAIT_OVER));
    assert!(fails_aside(ZONE_WAIT_OVER));
}

/// [zone errand] The same battery in a cloud whose energy the players raise: shut, it is no candidate and its fetch ends at once, as
/// before (its carrier's forecast finds the way home shut), though the energy with nobody in it opens the floors in 5 s.
#[test]
fn a_battery_in_a_cloud_players_feed_is_left_as_before() {
    use crate::v026g::bots::anomalies::tests::{cloud, core_world, cylinder, zone};
    let zones = vec![zone("low", cylinder(70.0, 5.0, 0.5), 0.07), zone("lvl1", cylinder(70.0, 5.0, 0.5), 0.07), zone("lvl3", cylinder(20.0, 20.0, 3.0), 0.9)];
    let mut s = with_core(zones, cloud(), Vec3::new(10.0, 0.0, 10.0), 10_000);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, 9_000));
    let world = core_world(s.tactics.hazards.anomalies().unwrap(), 0, Some(0), 1_100.0, 0);
    assert_eq!(s.tactics.hazards.sync_from_world(&world, 10_000).synced.len(), 1);
    clock(&mut s, 10_050);
    assert_eq!(s.cx(0).zone_wait(IN_THE_CORE, false), None);
    assert_eq!(s.cx(0).take_block(IN_THE_CORE), Some("no way to its stand"));
    assert_eq!(step(&mut State::fetch(), target, &s.cx(0), &mut Rng::new(1)), Step::Failed(NO_WAY_HOME_FROM_IT));
}

/// The field with, when `shut_home`, a zone on all match round team 0's container at (12, 0, 30): its floors are shut to
/// a carrier's routes, so no carrier of team 0 has a way home from anywhere.
fn field_home_shut(shut_home: bool) -> std::sync::Arc<mapdata::World> {
    crate::v026g::bots::tactics::tests::field_with(|map| {
        if shut_home {
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: Vec3::new(12.0, 0.0, 30.0),
                protection: None,
                damage_type: "toxic".into(),
                damage: None,
                shapes: vec![Shape {
                    kind: ShapeKind::Sphere,
                    center: Vec3::new(12.0, 1.0, 30.0),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(4.0, 4.0, 4.0),
                }],
            });
        }
    })
}

/// [School pit] Bot 0's pools (and the world's body health) at its give-up and 0.02 more, each of its pool's most.
fn low_pools(s: &mut Scenario) {
    let left = s.cx(0).zone_give_up_left() + 0.02;
    let full = crate::v026g::bots::pools::Pools::FULL;
    s.view.places[0].health = left;
    s.pools = Some(crate::v026g::bots::pools::Pools {
        body: full.body * left,
        head: full.head * left,
        pain: full.pain * left,
        infection: full.infection * left,
        ..full
    });
}

/// [School pit] A battery whose stand lies in a zone on all match, at its edge (a plain fetch: no crossing): its carrier's
/// way walks out of the zone, and the walk out with the take's time in the zone is priced for the bot as a crossing's
/// walk back out is. A bot at full health takes it; one with little more than its give-up left leaves it at the fetch,
/// with the zone line saying why (before, the map kept no way home from such a stand for any bot).
#[test]
fn a_fetch_from_a_stand_in_a_zone_on_all_match_prices_the_carriers_walk_out() {
    use crate::v026g::bots::nav_log::Kind;
    let scenario = |at: Vec3, low: bool| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let pit = crate::v026g::bots::tactics::tests::box_zone(
            "pit",
            Vec3::new(21.0, 0.0, 12.0),
            Vec3::new(3.0, 3.0, 3.0),
            0.05,
        );
        s.tactics = Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| map.zones.push(pit)),
            1.0,
        );
        s.bot(0, 0, Vec3::new(28.0, 0.0, 12.0));
        if low {
            low_pools(&mut s);
        }
        s.battery(BatteryState::Free(at));
        s
    };
    // The battery's place along the zone's +x side whose stand lies in the zone and is entered from a floor out of it.
    let at = (0..20)
        .map(|k| Vec3::new(22.0 + 0.25 * k as f32, 0.0, 12.0))
        .find(|&at| {
            let s = scenario(at, false);
            let cx = s.cx(0);
            cx.stand_to_take(at).is_some_and(|stand| {
                let grid = &s.tactics.world.grid;
                grid.locate(stand, 1.5)
                    .is_some_and(|n| s.tactics.hazards.fixed_at(n))
                    && !cx.needs_crossing(stand)
            })
        })
        .expect("a stand in the zone at its edge, no crossing");
    let fetch = |low: bool| {
        let mut s = scenario(at, low);
        let target = TargetRef::Battery(0);
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let mut rng = Rng::new(1);
        let cx = s.cx(0);
        let mut state = start(target, &cx, &mut rng);
        let stepped = step(&mut state, target, &cx, &mut rng);
        let lines: Vec<(Kind, String)> = cx
            .lines
            .take()
            .into_iter()
            .filter(|(kind, _, _, _)| matches!(kind, Kind::CarrierHome | Kind::Zone))
            .map(|(kind, _, text, _)| (kind, text))
            .collect();
        (stepped, lines)
    };
    let (stepped, lines) = fetch(false);
    assert!(
        matches!(stepped, Step::Continue(_)),
        "{at:?}: {stepped:?} {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|(k, l)| *k == Kind::CarrierHome && l.contains(" taken at the fetch ")),
        "{lines:?}"
    );
    let (stepped, lines) = fetch(true);
    assert_eq!(stepped, Step::Failed(ZONE_HURTS_TOO_MUCH), "{lines:?}");
    // This bot's own: the team's memory leaves it out, and it is not set aside as a battery with no way home is.
    assert!(personal_failure(ZONE_HURTS_TOO_MUCH) && !fails_aside(ZONE_HURTS_TOO_MUCH));
    assert!(
        lines.iter().any(|(k, l)| *k == Kind::Zone
            && l.contains("of the zones on all match round its stand")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|(k, l)| *k == Kind::CarrierHome && l.contains(" left at the fetch ")),
        "{lines:?}"
    );
    // The refusal is this bot's own (its pools), never the map's: the way stays kept, the battery stays a candidate (for
    // it and its mates), and the same bot healed takes it.
    let mut s = scenario(at, true);
    let stand = s.cx(0).stand_to_take(at).unwrap();
    let (refused, _) = carry_forecast(&s.cx(0), stand, true, &mut None).unwrap();
    assert!(refused.refused() && refused.personal(), "{refused:?}");
    let home = s.view.container_of(Team::First).unwrap().at;
    assert!(
        matches!(s.tactics.carrier_static_way(stand, home, s.cx(0).bot.map_side, false), Some(Some(_))),
        "the map keeps the way"
    );
    assert_eq!(s.cx(0).collect_block(at), None);
    s.pools = Some(crate::v026g::bots::pools::Pools::FULL);
    s.view.places[0].health = 1.0;
    let (healed, _) = carry_forecast(&s.cx(0), stand, false, &mut None).unwrap();
    assert!(!healed.refused(), "healed: {healed:?}");
    let line = s.tactics.carrier_ways_line();
    assert!(
        line.contains("refused by the bot's pools at the fetch 1, at the take 0; taken from a pit 1;"),
        "{line}"
    );
    // A healthy mate (place 1, full pools) is offered the same battery at once after the weak bot's refusal, and takes it:
    // the refusal was the weak bot's own (`personal_failure`: the team's memory never hears it).
    let mut s = scenario(at, true);
    s.bot(1, 0, Vec3::new(28.0, 0.0, 14.0));
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let cx = s.cx(0);
    let mut state = start(target, &cx, &mut rng);
    assert_eq!(step(&mut state, target, &cx, &mut rng), Step::Failed(ZONE_HURTS_TOO_MUCH));
    s.pools = Some(crate::v026g::bots::pools::Pools::FULL);
    s.view.places[1].health = 1.0;
    s.current = None;
    assert_eq!(s.cx(1).collect_block(at), None);
    let mut out = Vec::new();
    candidates(&s.cx(1), &mut out);
    assert!(out.iter().any(|c| c.kind == PlayKind::Collect && c.target == target), "{out:?}");
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let cx = s.cx(1);
    let mut state = start(target, &cx, &mut rng);
    let stepped = step(&mut state, target, &cx, &mut rng);
    let lines: Vec<String> = cx.lines.take().into_iter().map(|(_, _, text, _)| text).collect();
    assert!(matches!(stepped, Step::Continue(_)), "{stepped:?} {lines:?}");
    assert!(lines.iter().any(|l| l.contains(" taken at the fetch ")), "{lines:?}");
}

/// [pit carry] The start gate is the walk in's, once: a bot at 0.72 of each pool begins the walk in at the fetch (the
/// crossings' gate is 0.70), and once on the pit's floors with its pools at 0.66 after the walk in so far, the fetch (asked
/// every think) prices only the rest of the way, with no gate, and does not turn it back. The same 0.66 on a dry floor
/// is refused by the gate.
#[test]
fn a_bot_that_began_the_walk_in_to_a_pit_stand_is_not_turned_back_by_the_start_gate() {
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};
    let scenario = |at: Vec3, feet: Vec3, level: f32| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(
            field_with(|map| map.zones.push(box_zone("pit", Vec3::new(21.0, 0.0, 12.0), Vec3::new(3.0, 3.0, 3.0), 0.02))),
            1.0,
        );
        s.bot(0, 0, feet);
        let full = crate::v026g::bots::pools::Pools::FULL;
        s.view.places[0].health = level;
        s.pools = Some(crate::v026g::bots::pools::Pools {
            body: full.body * level,
            head: full.head * level,
            pain: full.pain * level,
            infection: full.infection * level,
            ..full
        });
        s.battery(BatteryState::Free(at));
        s
    };
    let dry = Vec3::new(28.0, 0.0, 12.0);
    let inside = Vec3::new(19.0, 0.0, 12.0);
    let at = (0..20)
        .map(|k| Vec3::new(22.0 + 0.25 * k as f32, 0.0, 12.0))
        .find(|&at| {
            let s = scenario(at, dry, 1.0);
            let cx = s.cx(0);
            cx.stand_to_take(at).is_some_and(|stand| {
                let grid = &s.tactics.world.grid;
                grid.locate(stand, 1.5).is_some_and(|n| s.tactics.hazards.fixed_at(n)) && !cx.needs_crossing(stand)
            })
        })
        .expect("a stand in the zone at its edge, no crossing");
    let s = scenario(at, inside, 1.0);
    assert!(
        s.tactics.hazards.fixed_at(s.tactics.world.grid.locate(inside, 1.5).unwrap()),
        "the walk in's floor is the pit's"
    );
    let fetch = |feet: Vec3, level: f32| {
        let s = scenario(at, feet, level);
        let cx = s.cx(0);
        let stand = cx.stand_to_take(at).unwrap();
        let (forecast, _) = carry_forecast(&cx, stand, true, &mut None).expect("a forecast");
        let lines: Vec<String> = cx.lines.take().into_iter().map(|(_, _, text, _)| text).collect();
        (forecast, lines)
    };
    let (begun, lines) = fetch(dry, 0.72);
    assert!(!begun.refused(), "0.72 begins the walk in: {begun:?} {lines:?}");
    let (gated, lines) = fetch(dry, 0.66);
    assert!(gated.personal(), "0.66 on a dry floor: the start gate: {gated:?}");
    assert!(lines.iter().any(|l| l.contains("at the start")), "{lines:?}");
    let (walking, lines) = fetch(inside, 0.66);
    assert!(!walking.refused(), "0.66 on the walk in: the rest of the way, no gate: {walking:?} {lines:?}");
}

/// [pit carry] The field of the walk-in tests: the stand (22, 0, 12) in zone A, a dry gap (25.5, 0, 13), then zone B (28,
/// 0, 13) joined to A by a strip (one pit), a dry floor (33, 0, 12) beyond B, and another zone on all match (30, 0, 30) not
/// joined to them. The bot at `feet` with each pool at `level`.
fn pit_with_a_dry_gap(feet: Vec3, level: f32) -> Scenario {
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tactics = Tactics::new(
        field_with(|map| {
            map.zones.push(box_zone("a", Vec3::new(21.0, 0.0, 12.0), Vec3::new(3.0, 3.0, 3.0), 0.02));
            map.zones.push(box_zone("b", Vec3::new(28.0, 0.0, 12.0), Vec3::new(1.0, 3.0, 6.0), 0.02));
            map.zones.push(box_zone("strip", Vec3::new(25.5, 0.0, 8.5), Vec3::new(1.7, 3.0, 0.6), 0.02));
            map.zones.push(box_zone("other", Vec3::new(30.0, 0.0, 30.0), Vec3::new(1.5, 3.0, 1.5), 0.02));
        }),
        1.0,
    );
    s.bot(0, 0, feet);
    let full = crate::v026g::bots::pools::Pools::FULL;
    s.view.places[0].health = level;
    s.pools = Some(crate::v026g::bots::pools::Pools {
        body: full.body * level,
        head: full.head * level,
        pain: full.pain * level,
        infection: full.infection * level,
        ..full
    });
    s
}

/// [pit carry] The walk in is remembered for the play (`State::Fetch`'s [`WalkIn`]) once the feet reach the stand's pit,
/// not read off the floor under the feet ([`pit_with_a_dry_gap`]). A bot at 0.72 passes the start gate on the dry floor
/// beyond B, which does not begin the walk in; at 0.66 in B (the pit) the fetch prices only the rest, says so and begins
/// the walk in, and then on the dry gap still prices only the rest. A fetch at 0.66 on that gap that never reached the
/// pit is gated, and so is one standing in another zone on all match that is not this stand's pit.
#[test]
fn a_walk_in_to_a_pit_stand_is_remembered_across_a_dry_gap() {
    let s_at = pit_with_a_dry_gap;
    let stand = Vec3::new(22.0, 0.0, 12.0);
    let (dry, in_b, gap, other) = (
        Vec3::new(33.0, 0.0, 12.0),
        Vec3::new(28.0, 0.0, 13.0),
        Vec3::new(25.5, 0.0, 13.0),
        Vec3::new(30.0, 0.0, 30.0),
    );
    {
        let s = s_at(dry, 1.0);
        let (grid, hazards) = (&s.tactics.world.grid, &s.tactics.hazards);
        let fixed = |p: Vec3| hazards.fixed_at(grid.locate(p, 1.0).unwrap());
        let got = [fixed(stand), fixed(in_b), fixed(gap), fixed(dry), fixed(other)];
        assert_eq!(got, [true, true, false, false, true], "the field: stand, B, gap, dry, other");
    }
    let ask = |feet: Vec3, level: f32, walk_in: &mut WalkIn| {
        let s = s_at(feet, level);
        let cx = s.cx(0);
        carry_forecast(&cx, stand, true, walk_in).expect("a forecast")
    };
    let mut walk_in: WalkIn = None;
    let (begun, rest) = ask(dry, 0.72, &mut walk_in);
    assert!(!begun.refused() && !rest, "0.72 on a dry floor passes the gate: {begun:?}");
    assert!(walk_in.is_none(), "the gate passed off the pit: the walk in is not begun");
    let (in_zone, rest) = ask(in_b, 0.66, &mut walk_in);
    assert!(!in_zone.refused() && rest, "0.66 in B: the rest, no gate: {in_zone:?}");
    assert!(walk_in.is_some(), "on the stand's pit: the walk in is begun for this stand");
    let (on_gap, rest) = ask(gap, 0.66, &mut walk_in);
    assert!(!on_gap.refused() && rest, "0.66 on the dry gap after B: the rest, no gate: {on_gap:?}");
    let (fresh, rest) = ask(gap, 0.66, &mut None);
    assert!(fresh.personal() && !rest, "0.66 on the gap with no walk in begun: the gate: {fresh:?}");
    let (elsewhere, rest) = ask(other, 0.66, &mut None);
    assert!(elsewhere.personal() && !rest, "0.66 in another zone, not this stand's pit: the gate: {elsewhere:?}");
}

/// [pit carry] The start gate holds until the feet reach the stand's pit ([`pit_with_a_dry_gap`]): a bot at 0.95 passes it
/// on the dry floor beyond B, is shot to 0.45 before B's edge, and is refused there by the gate (personal, at the start),
/// as before the walk in was remembered. At 0.95 the fetch is not refused again.
#[test]
fn a_bot_hurt_between_the_start_gate_and_the_pit_edge_is_refused() {
    let stand = Vec3::new(22.0, 0.0, 12.0);
    let (dry, near) = (Vec3::new(33.0, 0.0, 12.0), Vec3::new(31.0, 0.0, 12.0));
    {
        let s = pit_with_a_dry_gap(near, 1.0);
        let (grid, hazards) = (&s.tactics.world.grid, &s.tactics.hazards);
        assert!(!hazards.fixed_at(grid.locate(near, 1.0).unwrap()), "the floor before B's edge is dry");
    }
    let ask = |feet: Vec3, level: f32, walk_in: &mut WalkIn| {
        let s = pit_with_a_dry_gap(feet, level);
        let cx = s.cx(0);
        let got = carry_forecast(&cx, stand, true, walk_in).expect("a forecast");
        let lines: Vec<String> = cx.lines.take().into_iter().map(|(_, _, text, _)| text).collect();
        (got, lines)
    };
    let mut walk_in: WalkIn = None;
    let ((passed, rest), lines) = ask(dry, 0.95, &mut walk_in);
    assert!(!passed.refused() && !rest, "0.95 on the dry floor passes the gate: {passed:?} {lines:?}");
    assert!(walk_in.is_none(), "off the pit: the walk in is not begun");
    let ((hurt, rest), lines) = ask(near, 0.45, &mut walk_in);
    assert!(hurt.personal() && !rest, "0.45 before the pit's edge: the gate refuses: {hurt:?} {lines:?}");
    assert!(lines.iter().any(|l| l.contains("at the start")), "{lines:?}");
    assert!(walk_in.is_none(), "refused: no walk in");
    let ((again, _), lines) = ask(near, 0.95, &mut walk_in);
    assert!(!again.refused(), "0.95 at the same floor: taken: {again:?} {lines:?}");
}

/// [pit carry] A way out of a stand's zone that crosses a dry gap and then another zone on all match joined to the first (one
/// pit): the price counts every zone floor along the whole way, not only the walk out of the first. A cheap zone round the
/// stand (2 m to its edge), a 3 m dry gap, then a band across the whole field that hurts 1.0 a second (3 m, the way home must
/// cross it), the two joined by a strip: a bot at full health is refused at the fetch. Without the band it takes it.
#[test]
fn a_pit_carrys_price_counts_every_zone_floor_on_the_whole_way() {
    use crate::v026g::bots::tactics::tests::{box_zone, field_with};
    let scenario = |at: Vec3, band: bool| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(
            field_with(|map| {
                map.zones.push(box_zone("pit", Vec3::new(30.0, 0.0, 15.0), Vec3::new(2.0, 3.0, 2.0), 0.02));
                if band {
                    map.zones.push(box_zone("band", Vec3::new(40.0, 0.0, 21.5), Vec3::new(40.0, 3.0, 1.5), 1.0));
                    map.zones.push(box_zone("strip", Vec3::new(32.5, 0.0, 18.5), Vec3::new(0.6, 3.0, 1.6), 0.02));
                }
            }),
            1.0,
        );
        s.bot(0, 0, Vec3::new(36.0, 0.0, 15.0));
        s.battery(BatteryState::Free(at));
        s
    };
    // A stand in the cheap zone at its +x edge, entered from a dry floor (a plain fetch).
    let at = (0..12)
        .map(|k| Vec3::new(31.0 + 0.25 * k as f32, 0.0, 15.0))
        .find(|&at| {
            let s = scenario(at, true);
            let cx = s.cx(0);
            cx.stand_to_take(at).is_some_and(|stand| {
                let grid = &s.tactics.world.grid;
                grid.locate(stand, 1.5).is_some_and(|n| s.tactics.hazards.fixed_at(n)) && !cx.needs_crossing(stand)
            })
        })
        .expect("a stand in the zone at its edge, no crossing");
    let fetch = |band: bool| {
        let mut s = scenario(at, band);
        let target = TargetRef::Battery(0);
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let mut rng = Rng::new(1);
        let cx = s.cx(0);
        let mut state = start(target, &cx, &mut rng);
        let stepped = step(&mut state, target, &cx, &mut rng);
        let lines: Vec<String> = cx.lines.take().into_iter().map(|(_, _, text, _)| text).collect();
        let stand = cx.stand_to_take(at).unwrap();
        let home = s.view.container_of(Team::First).unwrap().at;
        let way = s.tactics.carrier_static_way(stand, home, cx.bot.map_side, false).flatten();
        (stepped, lines, way, s)
    };
    let (stepped, lines, way, s) = fetch(true);
    let way = way.expect("a way home over the pit's floors");
    let grid = &s.tactics.world.grid;
    let fixed: Vec<bool> = way
        .iter()
        .map(|p| grid.locate(*p, 1.0).is_some_and(|n| s.tactics.hazards.fixed_at(n)))
        .collect();
    let first_dry = fixed.iter().position(|f| !f).expect("out of the first zone");
    assert!(fixed[first_dry..].iter().any(|&f| f), "the way crosses the band after the gap");
    assert_eq!(stepped, Step::Failed(ZONE_HURTS_TOO_MUCH), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("of the zones on all match round its stand")), "{lines:?}");
    let (stepped, lines, _, _) = fetch(false);
    assert!(matches!(stepped, Step::Continue(_)), "{stepped:?} {lines:?}");
    assert!(lines.iter().any(|l| l.contains(" taken at the fetch ")), "{lines:?}");
}

/// [bot traps] A battery whose carrier would have no way home from its stand (a zone on all match closes round the team's
/// container, shutting its floors to the side's routes) is left at the fetch, before the walk in (set aside; [OB1] the
/// candidates' test reads the way the fetch kept, `a_battery_the_map_keeps_no_way_home_from_is_no_collect_candidate`);
/// with the container's floors open the take begins. Each verdict leaves its line.
#[test]
fn a_fetch_leaves_a_battery_its_carrier_has_no_way_home_from() {
    let fetch = |shut_home: bool| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tactics = Tactics::new(field_home_shut(shut_home), 1.0);
        s.bot(0, 0, Vec3::new(24.2, 0.0, 12.0));
        let at = Vec3::new(25.0, 0.0, 12.0);
        s.battery(BatteryState::Free(at));
        let target = TargetRef::Battery(0);
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let mut rng = Rng::new(1);
        let cx = s.cx(0);
        let mut state = start(target, &cx, &mut rng);
        let stepped = step(&mut state, target, &cx, &mut rng);
        let lines: Vec<String> = cx
            .lines
            .take()
            .into_iter()
            .filter(|(kind, _, _, _)| *kind == crate::v026g::bots::nav_log::Kind::CarrierHome)
            .map(|(_, _, text, _)| text)
            .collect();
        (stepped, cx.take_block(at), lines)
    };
    let (stepped, block, lines) = fetch(true);
    assert_eq!(stepped, Step::Failed(NO_WAY_HOME_FROM_IT));
    assert!(fails_aside(NO_WAY_HOME_FROM_IT));
    assert_eq!(block, None);
    assert!(
        lines.len() == 1 && lines[0].contains(" left at the fetch ") && lines[0].contains("no way home over the floors open all match"),
        "{lines:?}"
    );
    let (stepped, block, lines) = fetch(false);
    assert!(matches!(stepped, Step::Continue(_)), "{stepped:?}");
    assert_eq!(block, None);
    // Asked at the fetch and again at the take (the bot stands in reach): open both times.
    assert!(
        lines.len() == 2
            && lines[0].contains(" taken at the fetch ")
            && lines[1].contains(" taken at the take ")
            && lines.iter().all(|l| l.contains("open all the way")),
        "{lines:?}"
    );
}

/// [carrier ahead] A fetch whose way home nobody worked out yet leaves the search to the queue and searches nothing itself: far
/// off it walks on in (to a battery above its eye too), at the battery it stands and takes nothing. Once the queue has the way the next think goes by it, as
/// the fetch that searched for itself did (`a_fetch_leaves_a_battery_its_carrier_has_no_way_home_from`): left with no way home,
/// else taken.
#[test]
fn a_fetch_leaves_the_search_of_its_way_home_to_the_queue() {
    let (beside, far) = (Vec3::new(24.2, 0.0, 12.0), Vec3::new(10.0, 0.0, 12.0));
    for (feet, height, at_it) in [(beside, 0.0, true), (far, 0.0, false), (far, 1.9, false)] {
        for shut_home in [true, false] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tactics = Tactics::new(field_home_shut(shut_home), 1.0);
            s.bot(0, 0, feet);
            let at = Vec3::new(25.0, height, 12.0);
            s.battery(BatteryState::Free(at));
            let target = TargetRef::Battery(0);
            s.current = Some((PlayKind::Collect, target, s.view.clock));
            let mut queue = crate::v026g::bots::carrier_ahead::CarrierAhead::begin(&[], &[]);
            assert!(s.memo.take_carrier_wanted().is_empty(), "the queue takes asks from here on");
            let cx = s.cx(0);
            let stand = cx.stand_to_take(at).unwrap();
            let mut rng = Rng::new(1);
            let mut state = start(target, &cx, &mut rng);
            for _ in 0..2 {
                let Step::Continue(intent) = step(&mut state, target, &cx, &mut rng) else {
                    panic!("the way is not known yet: {state:?}");
                };
                assert_eq!(matches!(intent.go, Go::Stay), at_it, "{feet:?}, {height} m up: {intent:?}");
                assert!(matches!(state, State::Fetch { .. }), "{state:?}");
            }
            assert_eq!(s.tactics.carrier_way_counts().searched, 0);
            let asked = s.memo.take_carrier_wanted();
            assert_eq!(asked.len(), 1, "one way, however often asked");
            queue.put_first(&s.tactics, asked);
            queue.run(&s.tactics, usize::MAX);
            let stepped = step(&mut state, target, &cx, &mut rng);
            if shut_home {
                assert_eq!(stepped, Step::Failed(NO_WAY_HOME_FROM_IT));
            } else {
                assert!(matches!(stepped, Step::Continue(_)), "{stepped:?}");
                assert_eq!(matches!(state, State::Take { .. }), at_it, "stand {stand:?}: {state:?}");
            }
            assert_eq!(s.tactics.carrier_way_counts().searched, 0, "no think searched");
        }
    }
}

/// [OB1] School's pit loop (58a6ff4d: battery 0 lay in the pit from 352.55 s to 889.15 s; 59 Collect plays of it by 11
/// bots of both teams ended at the fetch, "no way home from it for its carrier", each bot again after its 20 s aside):
/// once the map keeps no way home for its carrier from where it lies, the battery is no Collect candidate for that side,
/// with the reason in the bot's note. Before any way is kept it is a candidate, as before, and the candidates' test
/// searches nothing: the first fetch makes the one search. The battery offered again once it lies on another floor or the
/// zones that never switch off change; a bot of the other team (its own home) unaffected; `take_block` (Ambush's, the
/// spawner looks') unchanged.
#[test]
fn a_battery_the_map_keeps_no_way_home_from_is_no_collect_candidate() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tactics = Tactics::new(field_home_shut(true), 1.0);
    s.bot(0, 0, Vec3::new(24.2, 0.0, 12.0));
    s.bot(1, 0, Vec3::new(30.0, 0.0, 12.0));
    s.bot(2, 1, Vec3::new(26.0, 0.0, 14.0));
    let at = Vec3::new(25.0, 0.0, 12.0);
    s.battery(BatteryState::Free(at));
    let target = TargetRef::Battery(0);
    let offered = |s: &Scenario, place: Place| {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out.iter().any(|c| c.kind == PlayKind::Collect && c.target == target)
    };
    let searched = |s: &Scenario| s.tactics.carrier_way_counts().searched;
    // Nothing kept yet: a candidate (as before the fix), and its test asked no way (no ask counted, no search).
    assert!(offered(&s, 0));
    assert_eq!(s.cx(0).collect_block(at), None);
    let asks = s.tactics.carrier_way_counts();
    assert_eq!((asks.kept, asks.ahead, asks.missed, asks.searched), (0, 0, 0, 0));
    // The first fetch searches the way once and leaves the battery.
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let cx = s.cx(0);
    let mut state = start(target, &cx, &mut rng);
    assert_eq!(step(&mut state, target, &cx, &mut rng), Step::Failed(NO_WAY_HOME_FROM_IT));
    assert_eq!(searched(&s), 1);
    s.current = None;
    // Kept: no candidate for this bot nor its teammate, by the same answer (no search again); the reason in the note.
    for place in [0, 1] {
        assert!(!offered(&s, place), "bot {place}");
        assert_eq!(s.cx(place).collect_block(at), Some(NO_WAY_HOME_KEPT), "bot {place}");
        assert_eq!(s.cx(place).take_block(at), None, "bot {place}: can_take unchanged");
    }
    let mut team = s.team.clone();
    let notes = note_take_blocks(&mut team, 0, &take_blocks(&s.cx(0), &[]));
    assert_eq!(
        notes,
        vec!["battery 0 is no Collect candidate: no way home for its carrier over the floors open all match (kept for the map) (1 m off)".to_owned()]
    );
    // The other team carries it to its own container: a candidate.
    assert_eq!(s.cx(2).collect_block(at), None);
    assert!(offered(&s, 2));
    assert_eq!(searched(&s), 1, "the candidates' test never searches");
    // Moved to another floor: not kept for its new stand, a candidate again (its fetch asks anew).
    let moved = Vec3::new(31.0, 0.0, 16.0);
    s.view.batteries[0] = BatteryState::Free(moved);
    assert_eq!(s.cx(0).collect_block(moved), None);
    assert!(offered(&s, 0));
    assert_eq!(searched(&s), 1);
    // Back where it lay: the kept answer again. Then the zones that never switch off change (the zone round the
    // container comes to switch): another key, nothing kept for it, a candidate again.
    s.view.batteries[0] = BatteryState::Free(at);
    assert_eq!(s.cx(0).collect_block(at), Some(NO_WAY_HOME_KEPT));
    s.tactics.hazards.zones[0].control = crate::v026g::bots::anomalies::Control::Timer;
    assert_eq!(s.cx(0).collect_block(at), None);
    assert!(offered(&s, 0));
    assert_eq!(searched(&s), 1);
}

/// [OB1, School pit] The live case on the real map (School, `level_02/day_2`; match 58a6ff4d): battery 0 lay in the pit at
/// (23.1, 14.0, 111.4) from 352.55 s to 889.15 s, and every Collect of it ended at the fetch, "no way home over the floors
/// open all match" (59 plays, bots of both teams), while the human took it and walked it out of the fruit's toxic cloud
/// with FORWARD only. For each team, with the defaults and its bot at its spawn: the fetch takes it, its carrier's way home
/// open (the way walks out of the cloud's floors round the stand, `Tactics::carrier_pit`), and it stays a Collect
/// candidate, with no further search. Before the carrier rule's pit (OB1's fix alone) the fetch left it and the battery was
/// no candidate for that side from then on ([`NO_WAY_HOME_KEPT`]).
///
/// ```text
/// SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> [SRP_BENCH_GRID_CACHE=<dir> SRP_BENCH_GRID_MEMO=use] \
///   cargo test -p match-server --lib school_pit_battery -- --ignored --nocapture --test-threads=1
/// ```
#[test]
#[ignore = "needs the private map files (SRP_MAPDATA_DIR, SRP_GAME_DATA)"]
fn school_pit_battery_is_fetched_with_its_carriers_way_home_out_of_the_cloud() {
    let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    let defaults = crate::v026g::bots::tuning::Tuning::default();
    let bytes = std::fs::read(dir.join(mapdata::format::file_name("level_02/day_2"))).unwrap();
    let map_file = {
        let mut digest = mapdata::digest::Digest::new();
        digest.bytes(&bytes);
        digest.finish()
    };
    let map = mapdata::MapData::from_bytes(&bytes).unwrap();
    let extras = mapdata::GridExtras {
        wall_clearance: defaults.needs_wall_clearance(),
        open_sides: defaults.needs_open_sides(),
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    };
    let world = std::sync::Arc::new(crate::v026g::bots::tests::grid_cache::world(
        map,
        map_file,
        mapdata::CELL,
        defaults.grid_body(),
        extras,
    ));
    let at = Vec3::new(23.1, 14.0, 111.4);
    let target = TargetRef::Battery(0);
    for team in [0u8, 1] {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tuning = defaults.clone();
        s.tuning.cheats.batteries = true;
        s.tactics = Tactics::new(world.clone(), crate::v026g::bots::hazards::Marking::of(&defaults.hazard));
        // The anomalies that switch run on the match clock, as the server attaches them (`Bots::tactics_ready`). Without
        // them `take_block` refused the pit's battery ("its zone hurts too much": its stand needed a crossing), which live
        // never did (every fetch there asked the forecast, from the plain stand).
        let mut anomalies = crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0);
        anomalies.advance(s.view.clock);
        s.tactics.hazards.attach(anomalies);
        s.view.containers = world
            .map
            .containers
            .iter()
            .enumerate()
            .map(|(id, c)| crate::v026g::bots::view::ContainerView {
                id: id as u8,
                team: Team::of(c.team as u8).expect("a container of team 0 or 1"),
                at: c.position,
                batteries: 0,
            })
            .collect();
        s.side = Some(i32::from(team));
        let spawn = world.map.spawns.iter().find(|p| p.team == i32::from(team)).unwrap().position;
        s.bot(0, team, spawn);
        s.battery(BatteryState::Free(at));
        let stand = s.cx(0).stand_to_take(at);
        eprintln!("team {team}: spawn {spawn:?}, the battery's stand {stand:?}");
        assert!(stand.is_some(), "team {team}: a stand to take it from");
        assert_eq!(s.cx(0).collect_block(at), None, "team {team}: nothing kept yet");
        // The fetch: taken, its carrier's way home open.
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let mut rng = Rng::new(1);
        let cx = s.cx(0);
        let mut state = start(target, &cx, &mut rng);
        let stepped = step(&mut state, target, &cx, &mut rng);
        let lines: Vec<String> = cx
            .lines
            .take()
            .into_iter()
            .filter(|(kind, _, _, _)| *kind == crate::v026g::bots::nav_log::Kind::CarrierHome)
            .map(|(_, _, text, _)| text)
            .collect();
        eprintln!("team {team}: {stepped:?} {lines:?}");
        assert_ne!(stepped, Step::Failed(NO_WAY_HOME_FROM_IT), "team {team}");
        assert!(lines.iter().any(|l| l.contains(" taken at the fetch ")), "team {team}: {lines:?}");
        let searched = s.tactics.carrier_way_counts().searched;
        s.current = None;
        // From then on: still a Collect candidate for this side, by the kept way, with no search.
        assert_eq!(s.cx(0).collect_block(at), None, "team {team}");
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        assert!(out.iter().any(|c| c.kind == PlayKind::Collect && c.target == target), "team {team}: {out:?}");
        assert_eq!(s.tactics.carrier_way_counts().searched, searched, "team {team}: the candidates never search");
        // A bot with little more than its give-up left in every pool does not bear the walk out of the cloud: left at the
        // fetch.
        low_pools(&mut s);
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let cx = s.cx(0);
        let mut state = start(target, &cx, &mut rng);
        let stepped = step(&mut state, target, &cx, &mut rng);
        let zone: Vec<String> = cx
            .lines
            .take()
            .into_iter()
            .filter(|(kind, _, _, _)| *kind == crate::v026g::bots::nav_log::Kind::Zone)
            .map(|(_, _, text, _)| text)
            .collect();
        eprintln!("team {team}, low pools: {stepped:?} {zone:?}");
        assert_eq!(stepped, Step::Failed(ZONE_HURTS_TOO_MUCH), "team {team}");
        assert!(zone.iter().any(|l| l.contains("of the zones on all match round its stand")), "team {team}: {zone:?}");
        s.current = None;
    }
    // Batteries 7 and 8 lie deeper in the clouds: their stands need a crossing, whose own rules price the walk in and the
    // take (`needs_crossing`; the fetch asks no carrier's forecast for them). The carrier's way home from each stand now
    // walks out of the clouds for both teams (before: none from any stand in them).
    for (battery, at) in [(7, Vec3::new(19.3, 14.0, 111.5)), (8, Vec3::new(22.4, 10.1, 97.5))] {
        for team in [0u8, 1] {
            let mut tactics = Tactics::new(world.clone(), crate::v026g::bots::hazards::Marking::of(&defaults.hazard));
            // The switching levels on the match clock, as for battery 0 (`Bots::tactics_ready`).
            let mut anomalies = crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0);
            anomalies.advance(Scenario::field(Mode::Teams(TeamMode::Batteries)).view.clock);
            tactics.hazards.attach(anomalies);
            let stand = tactics.stand_to_take(at).expect("a stand");
            let home = world.map.containers.iter().find(|c| c.team as u8 == team).unwrap().position;
            let way = tactics.carrier_static_way(stand, home, Some(i32::from(team)), true);
            let out = way.clone().flatten().map(|w| {
                let grid = &world.grid;
                let out = w.iter().position(|p| grid.locate(*p, 1.0).is_none_or(|n| !tactics.hazards.fixed_at(n))).unwrap_or(w.len() - 1);
                w[..=out].windows(2).map(|l| (l[1] - l[0]).length()).sum::<f32>()
            });
            eprintln!("battery {battery}, team {team}: stand {stand:?}, walk out {out:?} m");
            assert!(out.is_some(), "battery {battery}, team {team}: a way home");
        }
    }
}

/// The field with `solids` (walls 3 m high, `body::tests::wall_x`),
/// a battery at (25, 0, 12) (the battery cheat on) and the bot of team
/// 0 at `feet`.
fn take_field(solids: &[mapdata::Triangle], feet: Vec3) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = crate::v026g::bots::tactics::tests::field_with_solids(solids, |_| {});
    s.tactics = Tactics::new(world, 1.0);
    s.bot(0, 0, feet);
    s.battery(BatteryState::Free(TAKE_AT));
    s.current = Some((PlayKind::Collect, TargetRef::Battery(0), s.view.clock));
    s
}

/// A take from the walk: upright at the route's pace, looking at the battery, no press while the view
/// ray misses the box; standing within reach with the view on it, the first press at once (no settle, no crouch), not
/// pressed again before a world judged it; one that started nothing gives way to the take's stands.
#[test]
fn a_take_presses_on_the_move_once_its_view_ray_meets_the_box() {
    use crate::v026g::bots::kin::yaw_of;
    let target = TargetRef::Battery(0);
    // In from 1.4 m across, the view away from the battery: the walk in, no press.
    let mut s = take_field(&[], Vec3::new(26.4, 0.0, 12.0));
    s.view.places[0].yaw = yaw_of([1.0, 0.0]);
    s.view.places[0].pitch = 0.0;
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let walk = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(matches!(state, State::Take { first: FirstPress::OnTheMove, .. }), "{state:?}");
    assert_eq!(walk.press & key::USE, 0, "no press: the view ray misses");
    assert_eq!(walk.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "the drive tests the ray on each tick of the walk in");
    assert!(!walk.crouch, "upright");
    let to = s.cx(0).tactics.stand_to_take(TAKE_AT);
    assert!(matches!(walk.go, Go::To { at, .. } if Some(at) == to), "{walk:?}");
    assert!(matches!(walk.look, Look::Use(at) if at == TAKE_AT), "{walk:?}");
    // Within reach, standing, the view on the battery: the press is the next tick's, the drive's (`drive::press_on_meet`).
    let feet = Vec3::new(26.0, 0.0, 12.0);
    stand_at_as(&mut s, feet, TAKE_AT, false);
    assert!(view_ray_meets(&s.cx(0), TAKE_AT));
    let asked = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(asked.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "the press asked of the tick");
    assert_eq!(asked.press & key::USE, 0, "pressed by the drive, not the play step");
    assert!(!asked.crouch, "no crouch");
    assert!(matches!(state, State::Take { first: FirstPress::OnTheMove, .. }), "{state:?}");
    // The drive pressed on a tick: the next step reads it.
    let clock = s.view.clock;
    s.use_pressed = Some(UsePresses { at: TAKE_AT, first: clock - 25, last: clock - 25, count: 1 });
    let standing = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(standing.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "[take.press_on_meet] the drive goes on pressing while the ray meets");
    assert!(matches!(standing.go, Go::Stay), "{standing:?}");
    assert!(matches!(state, State::Take { first: FirstPress::Pressed(at), .. } if at == clock - 25), "{state:?}");
    assert!(!finishing(&state, target, &s.cx(0)), "a press made: no longer a take to finish first");
    // The drive's presses go on (every other tick); the play presses nothing itself, and the take is judged from the first.
    s.view.clock += 1_200;
    s.use_pressed = Some(UsePresses { at: TAKE_AT, first: clock - 25, last: s.view.clock - 50, count: 13 });
    let waiting = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(waiting.press & key::USE, 0, "the play presses nothing itself");
    assert_eq!(waiting.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "the presses go on until a world judged the first");
    assert!(!waiting.fire, "no fire: it may carry");
    // Judged, no carry: the take's stands.
    s.view.world_time = s.view.clock;
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Take { first: FirstPress::Stands { pressed: true }, .. }), "{state:?}");
    // The view ray: away, or beyond the use ray, meets nothing; looking over it within reach is a miss the drive counts.
    let meets = |s: &Scenario| {
        let me = s.cx(0).me.clone();
        view_ray_meets_at(&s.cx(0).tactics.world.sight, me.feet, me.eye(), me.yaw, me.pitch, TAKE_AT, s.tactics.use_ray_m)
    };
    stand_at_as(&mut s, feet, TAKE_AT + Vec3::new(0.0, 1.0, 0.0), false);
    assert!(!view_ray_meets(&s.cx(0), TAKE_AT), "looking over it");
    assert_eq!(meets(&s), RayMeets::Missed);
    stand_at_as(&mut s, Vec3::new(28.5, 0.0, 12.0), TAKE_AT, false);
    assert!(!view_ray_meets(&s.cx(0), TAKE_AT), "beyond the use ray");
    assert_eq!(meets(&s), RayMeets::Out);
    stand_at_as(&mut s, feet, TAKE_AT, false);
    assert_eq!(meets(&s), RayMeets::Meets);
}

const TAKE_AT: Vec3 = Vec3::new(25.0, 0.0, 12.0);

/// A take's state as the fetch leaves it, the bot having come `from`.
fn fresh_take(s: &Scenario, from: Option<Vec3>) -> State {
    State::Take {
        tries: 0,
        last_use: 0,
        stand: None,
        since: s.view.clock,
        arrived: None,
        tried: Vec::new(),
        from,
        backing: None,
        crossing: None,
        over_since: None,
        first: FirstPress::Stands { pressed: false },
        wait_since: None,
    }
}

fn intent_of(step: Step) -> Intent {
    match step {
        Step::Continue(intent) => intent,
        other => panic!("{other:?}"),
    }
}

/// The bot stands at `feet`, crouched, looking at `aim` from there.
fn stand_at(s: &mut Scenario, feet: Vec3, aim: Vec3) {
    stand_at_as(s, feet, aim, true);
}

/// [`stand_at`], crouched or standing.
fn stand_at_as(s: &mut Scenario, feet: Vec3, aim: Vec3, crouch: bool) {
    use crate::v026g::bots::kin::yaw_of;
    let me = s.bot(0, 0, feet);
    me.keys = if crouch { key::CROUCH } else { 0 };
    // The eye moves with the pitch: the view on `aim` from the eye it
    // gives (a few rounds settle it).
    for _ in 0..4 {
        let eye = me.eye();
        me.yaw = yaw_of([aim.x - eye.x, aim.z - eye.z]);
        me.pitch = (aim.y - eye.y).atan2(eye.distance_xz(aim));
    }
}

/// Whether the crouched eye at `feet` sees the battery's point to use.
fn clear_from(s: &Scenario, feet: Vec3) -> bool {
    let aim = TAKE_AT + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    let stand = TakeStand { feet, crouch: true };
    matches!(
        use_from(&s.cx(0), stand, TAKE_AT, aim, RING_USE_M, TAKE_PITCH_MAX_RAD),
        UseFrom::Clear(_)
    )
}

/// A wall between where the bot stopped and the battery (as in the
/// owner's match of 2026-10-16, b9 under a ledge: 9 uses aimed right
/// at it from where the bullet mesh blocks the line): no use is
/// pressed there; it goes round to a stand with a clear line, uses it
/// twice, and when that fails too keeps the stand and goes to another.
#[test]
fn a_take_blocked_where_it_stopped_goes_round_the_battery() {
    use crate::v026g::bots::body::tests::wall_x;
    let east = Vec3::new(26.2, 0.0, 12.0);
    let mut s = take_field(&wall_x(25.6, 11.5, 12.5), east);
    assert!(!clear_from(&s, east), "the wall blocks the line");
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s, None);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(
        intent.press & key::USE,
        0,
        "no use where the line is blocked"
    );
    let State::Take {
        stand: Some(first),
        ref tried,
        ..
    } = state
    else {
        panic!("{state:?}");
    };
    assert_eq!(tried.len(), 1);
    let off = first.feet.distance_xz(TAKE_AT);
    assert!((0.5..1.3).contains(&off), "{first:?}");
    assert!(clear_from(&s, first.feet), "{first:?}");
    assert!(matches!(intent.go, Go::To { at, .. } if at == first.feet));
    assert!(matches!(intent.look, Look::Use(_)));
    // There, the view on the battery: [take.press_on_meet] the drive presses while the view ray meets the box, and the
    // take once its view is settled on it; two tries, each judged 1.2 s and a world after its first press.
    let aim = TAKE_AT + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    stand_at_as(&mut s, first.feet, aim, first.crouch);
    let pressed = s.view.clock;
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_ne!(intent.press & key::USE, 0, "the take's own press: its view is settled on the box");
    assert_eq!(intent.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "and the drive presses while the view ray meets");
    assert!(matches!(state, State::Take { tries: 1, last_use, .. } if last_use == pressed), "{state:?}");
    s.use_pressed = Some(UsePresses { at: TAKE_AT, first: pressed + 50, last: pressed + 50, count: 1 });
    assert!(!intent.fire, "no fire as it uses: it may carry");
    s.view.clock += 1_200;
    stand_at_as(&mut s, first.feet, TAKE_AT, first.crouch);
    // No world since the first press: it waits, the use may have taken it; the presses go on.
    s.use_pressed = Some(UsePresses { at: TAKE_AT, first: pressed, last: s.view.clock - 50, count: 12 });
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(intent.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "the presses go on");
    assert!(!intent.fire, "no fire within 2 s of a press");
    assert!(matches!(state, State::Take { tries: 1, .. }), "{state:?}");
    // Judged, no carry: the next try with the next press.
    s.view.world_time = s.view.clock - 300;
    s.use_pressed = Some(UsePresses { at: TAKE_AT, first: pressed, last: s.view.clock, count: 13 });
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Take { tries: 2, .. }), "{state:?}");
    // Both failed: the stand is kept, and another one taken.
    s.view.clock += 1_200;
    s.view.world_time = s.view.clock - 300;
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    let failed = intent.failed_stand.expect("the stand is kept");
    assert_eq!(
        (failed.battery, failed.feet, failed.crouch),
        (0, first.feet, first.crouch)
    );
    assert!(matches!(failed.why, StandFail::NoTake { .. }) && failed.why.shared(), "presses that took nothing: the team's too");
    let State::Take {
        stand: Some(second),
        ..
    } = state
    else {
        panic!("{state:?}");
    };
    assert_ne!(second, first, "another stand is taken");
    assert!(clear_from(&s, second.feet) || !second.crouch);
    // The next take (the commander gives the play again) does not use
    // the kept stand where it stands: it goes elsewhere at once.
    s.failed_stands = vec![FailedStand { crouch: true, ..failed }];
    s.use_pressed = None;
    stand_at(&mut s, first.feet, aim);
    let mut state = fresh_take(&s, Some(east));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(matches!(intent.go, Go::To { at, .. } if at != first.feet), "elsewhere: {intent:?}");
    // Once it is forgotten, the stand is used again: the drive presses there.
    s.view.clock += FAILED_KEEP_MS;
    let mut state = fresh_take(&s, Some(east));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(matches!(intent.go, Go::Stay) && intent.use_on_meet == Some(UseOn::Battery(TAKE_AT)), "{intent:?}");
}

/// [take.press_on_meet] At a stand from which the view ray never meets the box (no press of the drive) and the view is not
/// on it, no timed press: after [`SETTLE_MS`] there the stand is given up and kept, for another. Before, the take pressed
/// USE there at the timeout whatever the view.
#[test]
fn a_stand_the_view_ray_never_meets_from_presses_nothing_and_is_given_up() {
    let feet = Vec3::new(26.0, 0.0, 12.0);
    let mut s = take_field(&[], feet);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s, None);
    stand_at(&mut s, feet, TAKE_AT + Vec3::new(0.0, 0.0, 3.0));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(matches!(state, State::Take { stand: Some(_), .. }), "{state:?}");
    assert_eq!(intent.press & key::USE, 0, "no press of the play's own");
    assert_eq!(intent.use_on_meet, Some(UseOn::Battery(TAKE_AT)), "the drive presses if the ray meets");
    s.view.clock += SETTLE_MS - 100;
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.failed_stand.is_none() && intent.press & key::USE == 0, "{intent:?}");
    s.view.clock += 100;
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(intent.press & key::USE, 0, "no timed press");
    let failed = intent.failed_stand.expect("the stand is given up and kept");
    assert_eq!((failed.battery, failed.feet), (0, feet));
    // Its own view's failure: kept for this bot, not the team's (`think` shares only `StandFail::shared`).
    assert!(matches!(failed.why, StandFail::NoPress { .. }) && !failed.why.shared(), "{failed:?}");
    assert!(failed.note().contains("with no press"), "{}", failed.note());
}

/// [take.team_memory] [A394] A battery's takes in the team's memory: two failed plays at one place set it aside for the
/// team, whatever the failures (no stand left, stands left, no way, another); one is not enough; a battery found elsewhere
/// is a new take; the aside ends after `aside_s`.
#[test]
fn the_team_sets_a_battery_aside_after_failed_takes() {
    use crate::v026g::bots::tuning::TeamMemory;
    let rule = TeamMemory::default();
    let span = (rule.aside_s.get() * 1000.0) as u32;
    let at = Vec3::new(5.0, 0.0, 5.0);
    let ends = [TakeEnd::StandsLeft, TakeEnd::NoStandLeft, TakeEnd::NoWay, TakeEnd::Failed];
    for first in ends {
        for second in ends {
            let mut takes = TeamTakes::default();
            assert!(!takes.play_ended(0, at, first, 1_000, &rule), "one failed play is not enough: {first:?}");
            assert!(!takes.aside(0, at, 1_500));
            assert!(takes.play_ended(0, at, second, 2_000, &rule), "the second sets it aside: {first:?}, {second:?}");
            assert!(takes.aside(0, at, 2_500));
            assert!(!takes.aside(0, at + Vec3::new(3.0, 0.0, 0.0), 2_500), "moved: another take");
            assert!(!takes.aside(0, at, 2_000 + span), "the aside ends");
        }
    }
}

/// [take.team_memory] A stand a teammate gave up is not taken again by this bot (its own list is empty), and the
/// candidate set aside for the team is set aside for this bot too; off, neither.
#[test]
fn a_teammates_failed_stand_and_aside_reach_the_bot() {
    use crate::v026g::bots::tuning::TeamMemory;
    let feet = Vec3::new(25.7, 0.0, 12.0);
    let aim = TAKE_AT + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    let mut s = take_field(&[], feet);
    stand_at(&mut s, feet, aim);
    s.team.set_battery(0, Some(crate::v026g::bots::know::KnownBattery { at: TAKE_AT, time: s.view.clock, hud: false }));
    let failed = FailedStand {
        battery: 0,
        at: TAKE_AT,
        feet,
        crouch: true,
        until: s.view.clock + FAILED_KEEP_MS,
        why: StandFail::NoTake { ray_m: 1.0, down: 0.8, off: 0.0 },
    };
    s.team.taking.takes.stand_failed(failed, s.view.clock, 90_000);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s, None);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(intent.press & key::USE, 0, "a teammate gave the stand up");
    assert!(!s.cx(0).set_aside(PlayKind::Collect, target));
    // [A394] Two failed plays at one place set the battery aside for the team (`aside_after`), whatever the failures.
    let rule = TeamMemory::default();
    assert!(!s.team.taking.takes.play_ended(0, TAKE_AT, TakeEnd::NoWay, s.view.clock, &rule));
    assert!(!s.cx(0).set_aside(PlayKind::Collect, target), "one failed play is not enough");
    assert!(s.team.taking.takes.play_ended(0, TAKE_AT, TakeEnd::NoWay, s.view.clock, &rule));
    assert!(s.cx(0).set_aside(PlayKind::Collect, target), "set aside for the team");
}

/// By the view's scale the limits sit under the client's stop (67.48 degrees down) by the fixed margins.
#[test]
fn the_view_scale_moves_the_stands_look_down_limits_to_the_clients_stop() {
    let s = take_field(&[], Vec3::new(20.0, 0.0, 12.0));
    let (ring, first) = take_pitch_limits(&s.cx(0));
    let stop = 67.48f32.to_radians();
    assert!((ring - (stop - 0.05)).abs() < 1e-4 && (first - (stop - 0.02)).abs() < 1e-4, "{ring} {first}");
}

/// A battery 1.1 rad under the eye (a stand the view-scale limits allow): the view turned on it is aimed
/// there by the view's scale (the client's stop is 1.18 rad down).
#[test]
fn a_look_down_past_one_radian_is_aimed_by_the_views_scale() {
    let feet = Vec3::new(20.0, 0.0, 12.0);
    let mut s = take_field(&[], feet);
    let down = 1.1f32;
    let me = s.bot(0, 0, feet);
    me.keys = key::CROUCH;
    me.pitch = -down;
    let eye = me.eye();
    let [fx, fz] = crate::v026g::bots::kin::forward(me.yaw);
    let aim = eye + Vec3::new(fx * down.cos(), -down.sin(), fz * down.cos()) * 0.6;
    assert!(aimed_at(&s.cx(0), aim), "by the view's scale");
}

/// Right over the battery (the view does not look down that far) and
/// wedged: walls round it, no stand off it in a line. The bot steps
/// back the way it came, straight, with no line looked at (bot 10 of
/// 0x7db2c16a stood 25 s at 0.2 m from b9, the step back never taken);
/// out of its reach the play ends.
#[test]
fn a_take_wedged_right_over_the_battery_steps_back_the_way_it_came() {
    use crate::v026g::bots::body::tests::wall_x;
    let mut walls = Vec::new();
    walls.extend(wall_x(24.6, 11.5, 12.5));
    walls.extend(wall_x(25.4, 11.5, 12.5));
    // Across z (the walls' x and z swapped).
    for z in [11.6f32, 12.4] {
        for mut t in wall_x(0.0, 24.5, 25.5) {
            for v in &mut t.v {
                *v = Vec3::new(v.z, v.y, z);
            }
            walls.push(t);
        }
    }
    let over = Vec3::new(25.05, 0.0, 12.0);
    let mut s = take_field(&walls, over);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let came = Vec3::new(24.0, 0.0, 12.0);
    let mut state = fresh_take(&s, Some(came));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.straight, "{intent:?}");
    assert!(
        matches!(intent.go, Go::To { at, .. } if at.distance_xz(Vec3::new(24.0, 0.0, 12.0)) < 0.01),
        "back the way it came: {intent:?}"
    );
    assert!(matches!(
        state,
        State::Take {
            backing: Some(_),
            ..
        }
    ));
    // Not yet out: on back.
    s.bot(0, 0, Vec3::new(24.8, 0.0, 12.0));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.straight && matches!(intent.go, Go::To { .. }));
    // Out, and no stand round it: given up.
    s.bot(0, 0, Vec3::new(24.3, 0.0, 12.0));
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed(NO_STAND_LEFT)
    );
    // With no way it came known, behind its back.
    let mut s = take_field(&walls, over);
    s.view.places[0].yaw = std::f32::consts::FRAC_PI_2;
    let [fx, fz] = crate::v026g::bots::kin::forward(s.view.places[0].yaw);
    let mut state = fresh_take(&s, None);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    let behind = Vec3::new(TAKE_AT.x - fx, 0.0, TAKE_AT.z - fz);
    assert!(
        matches!(intent.go, Go::To { at, .. } if at.distance_xz(behind) < 0.01),
        "{intent:?}"
    );
}

/// Right over the battery with room round it: a stand off it in a
/// line, walked to straight (no route: the route's arrival is 0.6 m).
#[test]
fn a_take_right_over_the_battery_steps_to_a_stand_in_a_line() {
    let over = Vec3::new(25.05, 0.0, 12.0);
    let s = take_field(&[], over);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s, Some(Vec3::new(24.0, 0.0, 12.0)));
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    let State::Take {
        stand: Some(stand),
        backing: None,
        ..
    } = state
    else {
        panic!("{state:?}");
    };
    assert!(intent.straight);
    assert!(matches!(intent.go, Go::To { at, .. } if at == stand.feet));
    assert!(clear_from(&s, stand.feet));
}

/// A carrier with a known enemy on its straight way home goes by its
/// side's human route that keeps clear of him; with none known, straight.
/// A point of the route its search found no way to lately is left out
/// (straight home here), and one chosen before the search failed is
/// dropped at the next step: it is not tried again every replan.
#[test]
fn a_carrier_goes_home_by_a_human_route_clear_of_known_danger() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::routes::HumanRoute;
    let setup = |enemy: bool| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tuning
            .plays
            .entry(PlayKind::Collect)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Collect))
            .numbers
            .insert(n::HOME_DANGER_M.name().into(), 6.0);
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 20,
            reward: 1.0,
            fight: 1.0,
            points: [(20.0, 8.0), (30.0, 5.0), (45.0, 5.0)]
                .iter()
                .map(|&(x, z)| Vec3::new(x, 0.0, z))
                .collect(),
            ..Default::default()
        }]);
        s.battery(BatteryState::Carried(Some(0)));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 12.0)).carried = Carried::Battery(0);
        if enemy {
            // By the straight way to the container at (12, 30).
            s.enemy(1, 1, Vec3::new(24.0, 0.0, 19.0), Some(Source::Seen));
        }
        s
    };
    let goal = |s: &Scenario| {
        let target = TargetRef::Battery(0);
        let mut rng = Rng::new(1);
        let mut state = start(target, &s.cx(0), &mut rng);
        match intent_of(step(&mut state, target, &s.cx(0), &mut rng)).go {
            Go::To { at, .. } => at,
            other => panic!("{other:?}"),
        }
    };
    let by_route = goal(&setup(true));
    assert!(
        by_route.distance_xz(Vec3::new(20.0, 0.0, 8.0)) < 1.0,
        "{by_route:?}"
    );
    let straight = goal(&setup(false));
    assert!(
        straight.distance_xz(Vec3::new(12.0, 0.0, 30.0)) < 1.0,
        "{straight:?}"
    );
    let point = Vec3::new(20.0, 0.0, 8.0);
    let mut s = setup(true);
    s.no_way_to = vec![(point, s.view.clock + 5_000)];
    let left = goal(&s);
    assert!(
        left.distance_xz(Vec3::new(12.0, 0.0, 30.0)) < 1.0,
        "{left:?}"
    );
    let mut s = setup(true);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    let first = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(matches!(first.go, Go::To { at, .. } if at.distance_xz(point) < 1.0));
    s.no_way_to = vec![(point, s.view.clock + 5_000)];
    let next = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        matches!(next.go, Go::To { at, .. } if at.distance_xz(Vec3::new(12.0, 0.0, 30.0)) < 1.0),
        "{next:?}"
    );
}

#[test]
fn way_home_widens_reach_and_detour_for_steal_flank_escape_routes() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::routes::{HumanRoute, RouteRole};
    let home = Vec3::new(12.0, 0.0, 30.0);
    // Carrier at (56, 0, 30) heading to home (12, 0, 30) (direct distance = 44 m).
    // Route runs along z = 9 (~21.1 m from carrier: outside 20 m default home_route_m,
    // inside 32 m widened ESCAPE_ROUTE_M, with ~1.48x detour: > 1.40x, <= 1.55x).
    let setup = |roles: Vec<RouteRole>, enemy: bool| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.tuning
            .plays
            .entry(PlayKind::Collect)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::Collect))
            .numbers
            .insert(n::HOME_DANGER_M.name().into(), 6.0);
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 20,
            reward: 1.0,
            fight: 1.0,
            points: vec![
                Vec3::new(24.0, 0.0, 9.0),
                Vec3::new(36.0, 0.0, 9.0),
                Vec3::new(54.0, 0.0, 9.0),
            ],
            roles,
            ..Default::default()
        }]);
        s.battery(BatteryState::Carried(Some(0)));
        s.bot(0, 0, Vec3::new(56.0, 0.0, 30.0)).carried = Carried::Battery(0);
        if enemy {
            s.enemy(1, 1, Vec3::new(34.0, 0.0, 30.0), Some(Source::Seen));
        }
        s
    };
    let mut rng = Rng::new(1);
    // Untagged route 21.1 m away exceeds 20 m home_route_m -> falls back to straight (empty).
    let untagged = way_home(&setup(vec![], true).cx(0), home, &mut rng);
    assert!(untagged.is_empty(), "untagged route 21 m off should be skipped: {untagged:?}");
    // Same route tagged Steal/Flank within 32 m and <= 1.55x detour -> used for escape!
    let stealth = way_home(
        &setup(vec![RouteRole::Steal, RouteRole::Flank], true).cx(0),
        home,
        &mut rng,
    );
    assert!(
        !stealth.is_empty() && stealth[0].z < 11.0,
        "Steal/Flank route 21 m off should be selected when direct line has danger: {stealth:?}"
    );
}

/// A hurt carrier among 4 or more known enemies keeps bringing its
/// battery home: its Bring is not scored as a battery to fetch, so the
/// commander never gives it a fight play or Roam (which would fire and,
/// in the game, drop the battery).
#[test]
fn a_hurt_carrier_among_enemies_keeps_bringing_it_home() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::team::{Asking, Commit, assign};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Carried(Some(0)));
    let me = s.bot(0, 0, Vec3::new(40.0, 0.0, 25.0));
    me.carried = Carried::Battery(0);
    me.health = 0.1;
    s.bot(2, 0, Vec3::new(36.0, 0.0, 22.0));
    let around = [
        (8.0, 3.0),
        (10.0, -4.0),
        (6.0, 8.0),
        (12.0, 1.0),
        (9.0, -9.0),
    ];
    for (i, (dx, dz)) in around.into_iter().enumerate() {
        let at = Vec3::new(40.0 + dx, 0.0, 25.0 + dz);
        s.enemy(1 + 2 * i, 1, at, Some(Source::Seen));
    }
    let found = s.candidates(0);
    let bring = found
        .iter()
        .find(|c| c.kind == PlayKind::Collect && c.target == TargetRef::Battery(0))
        .unwrap_or_else(|| panic!("no Bring: {found:#?}"));
    assert_eq!(bring.rank, Rank::Alarm);
    let given = assign(
        vec![Asking {
            place: 0,
            candidates: found.clone(),
            current: None,
            commit: Commit::Free,
        }],
        s.view.clock,
    );
    assert_eq!(
        (given[0].assignment.kind, given[0].assignment.target),
        (PlayKind::Collect, TargetRef::Battery(0)),
        "{found:#?}"
    );
}

/// A put-in counts its use failed only once a world after it shows
/// the battery still carried (the bench's put-ins "failed" while the
/// first use had put it in); it ends as the battery did.
/// (Facing the box: [`a_put_in_presses_once_the_view_is_on_the_box`].)
#[test]
fn a_put_in_waits_for_a_world_after_its_use_and_ends_as_the_battery_did() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, Vec3::new(12.0, 0.0, 31.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Bring { via: None });
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::PutIn { .. }), "{state:?}");
    let used = |s: &Scenario, state: &mut State, rng: &mut Rng| {
        intent_of(step(state, target, &s.cx(0), rng)).press & key::USE != 0
    };
    face_use_box(&mut s);
    assert!(used(&s, &mut state, &mut rng), "the first use");
    s.view.clock += 1_200;
    assert!(!used(&s, &mut state, &mut rng), "no world since");
    // A world 0.6 s after the press: the put (0.6 s) may not be in it.
    s.view.world_time = s.view.clock - 600;
    assert!(!used(&s, &mut state, &mut rng), "the put not judged yet");
    s.view.world_time = s.view.clock - 300;
    assert!(used(&s, &mut state, &mut rng), "the second use");
    s.view.clock += 1_200;
    assert!(
        matches!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Continue(_)
        ),
        "the second use not judged yet"
    );
    s.view.world_time = s.view.clock - 300;
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed("could not put it in")
    );
    // Not carrying any more: in, or another believed to carry it.
    s.view.places[0].carried = Carried::Nothing;
    for (battery, why) in [
        (BatteryState::Home(0), "put it in"),
        (BatteryState::Carried(Some(3)), "someone else carries it"),
    ] {
        s.view.batteries[0] = battery;
        let mut state = State::PutIn {
            tries: 1,
            last_use: s.view.clock,
            arrived: None,
            missed: false,
            stand: None,
            still_since: None,
            passed: Vec::new(),
        };
        assert_eq!(
            step(&mut state, target, &s.cx(0), &mut rng),
            Step::Done(why)
        );
    }
}

/// Cologne CG-17: a bot within reach across of its take stand but over
/// it (an overhang) by more than `motor::ARRIVE_ABOVE_M` does not start
/// the take: it walks on to the stand. At the stand's height it does.
#[test]
fn a_fetch_over_its_stand_walks_on() {
    let at = Vec3::new(20.0, 0.0, 20.0);
    let run = |feet: Vec3| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, feet);
        s.battery(BatteryState::Free(at));
        let target = TargetRef::Battery(0);
        s.current = Some((PlayKind::Collect, target, s.view.clock));
        let mut rng = Rng::new(1);
        let mut state = State::fetch();
        let step = step(&mut state, target, &s.cx(0), &mut rng);
        (state, step)
    };
    let (state, step) = run(Vec3::new(20.0, 1.5, 20.5));
    assert_eq!(state, State::fetch());
    assert!(
        matches!(&step, Step::Continue(i) if matches!(i.go, Go::To { at: to, within_m } if to.distance_xz(at) < 0.01 && within_m == 0.0)),
        "{step:?}"
    );
    let (state, _) = run(Vec3::new(20.0, 0.0, 20.5));
    assert!(matches!(state, State::Take { .. }), "{state:?}");
}

/// Bot 0's view on its container's use box (a metre over its use
/// point), from where it stands.
fn face_use_box(s: &mut Scenario) {
    use crate::v026g::bots::kin::yaw_of;
    let home = s.view.container_of(Team::First).expect("a container").at;
    let me = &mut s.view.places[0];
    let eye = me.eye();
    let aim = home + Vec3::new(0.0, 1.0, 0.0);
    let (dx, dz) = (aim.x - eye.x, aim.z - eye.z);
    me.yaw = yaw_of([dx, dz]);
    me.pitch = (aim.y - eye.y).atan2(dx.hypot(dz));
}

/// A put-in's use is pressed once the view is on the box (a use
/// pressed while still turning missed it, and since the put's wait each
/// miss cost 0.6 s more), or after [`SETTLE_MS`] there anyway; a use
/// whose ray passed the box by over [`PUT_MISS_M`] began no put, so the
/// next waits for none.
#[test]
fn a_put_in_presses_once_the_view_is_on_the_box() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, Vec3::new(12.0, 0.0, 31.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let mut state = start(target, &s.cx(0), &mut rng);
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::PutIn { .. }), "{state:?}");
    let used = |s: &Scenario, state: &mut State, rng: &mut Rng| {
        intent_of(step(state, target, &s.cx(0), rng)).press & key::USE != 0
    };
    // Turned away (its back to the box, 1.2 m off): no use yet, and
    // none while it turns.
    face_use_box(&mut s);
    s.view.places[0].yaw += std::f32::consts::PI;
    assert!(!used(&s, &mut state, &mut rng), "turned away");
    s.view.clock += 1_000;
    assert!(!used(&s, &mut state, &mut rng), "still turned away");
    // After SETTLE_MS there it presses anyway: a miss, judged at once.
    s.view.clock += SETTLE_MS;
    assert!(
        used(&s, &mut state, &mut rng),
        "pressed after the settle time"
    );
    assert!(
        matches!(state, State::PutIn { missed: true, .. }),
        "{state:?}"
    );
    // The next, on the box, after the use's spacing only: no world
    // came since, and no put is waited for.
    face_use_box(&mut s);
    s.view.clock += 1_200;
    assert!(
        used(&s, &mut state, &mut rng),
        "the next use, no put waited for"
    );
    assert!(
        matches!(state, State::PutIn { missed: false, .. }),
        "{state:?}"
    );
    // That one may have begun a put: the next waits for it.
    s.view.clock += 1_200;
    assert!(!used(&s, &mut state, &mut rng), "the put waited for");
}

/// A carrier whose way home every search finds shut waits `home_no_way_ms` for one (`Stranded`), then lets go of the battery; a way found in the time puts it back to
/// `Bring`.
#[test]
fn a_carrier_with_no_way_home_waits_a_bound_and_lets_go_and_a_way_found_puts_it_back() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let home = Vec3::new(12.0, 0.0, 30.0);
    s.tactics = crate::v026g::bots::tactics::Tactics::new(
        crate::v026g::bots::tactics::tests::field_with(|map| {
            map.containers.push(mapdata::Container {
                position: home,
                team: 0,
                id: 0,
                use_shapes: vec![mapdata::Shape {
                    kind: mapdata::ShapeKind::Box,
                    center: home + Vec3::new(0.0, 3.0, 0.0),
                    rotation: mapdata::Rotation::IDENTITY,
                    half: Vec3::new(0.4, 0.5, 0.4),
                }],
            });
        }),
        1.0,
    );
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, home + Vec3::new(30.0, 0.0, 0.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let at = s.view.container_of(Team::First).map(|c| c.at).expect("our container");
    s.tuning.unstick.home_no_way_ms = Some(20_000);
    let wait = 20_000;
    let mut state = State::Bring { via: None };
    // Every search for the way home failed lately: stranded, with its end.
    s.no_way_to = vec![(at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS)];
    let start = s.view.clock;
    step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::NoWay { until: start + wait }));
    // Inside the bound it goes on trying for home.
    s.view.clock = start + wait - 100;
    s.no_way_to = vec![(at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS)];
    let still = step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Stranded(_)), "{state:?}");
    assert!(matches!(&still, Step::Continue(i) if matches!(i.go, Go::To { .. })), "{still:?}");
    // A way found: back to Bring.
    s.no_way_to = Vec::new();
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }), "{state:?}");
    // The time out with the way still shut: it lets go.
    s.no_way_to = vec![(at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS)];
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Stranded(_)), "{state:?}");
    s.view.clock += wait;
    s.no_way_to = vec![(at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS)];
    let drop = step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::LetGo { .. }), "{state:?}");
    assert!(intent_of(drop).press & key::DROP != 0, "the drop is pressed");
    // Off: it stands as before.
    s.tuning.unstick.home_no_way_ms = None;
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }), "{state:?}");
}

/// The gate wait's narrower trigger is its own: a proof of no way 10 s old (kept 20 s) strands a carrier by the bound's rule (`home_gate_max_ms` null: as
/// shipped), not with the gate wait on, where only a search that failed within 4 s counts.
#[test]
fn a_proof_ten_seconds_old_strands_a_carrier_only_without_the_gate_wait() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let home = Vec3::new(12.0, 0.0, 30.0);
    s.tactics = crate::v026g::bots::tactics::Tactics::new(
        crate::v026g::bots::tactics::tests::field_with(|map| {
            map.containers.push(mapdata::Container {
                position: home,
                team: 0,
                id: 0,
                use_shapes: vec![mapdata::Shape {
                    kind: mapdata::ShapeKind::Box,
                    center: home + Vec3::new(0.0, 3.0, 0.0),
                    rotation: mapdata::Rotation::IDENTITY,
                    half: Vec3::new(0.4, 0.5, 0.4),
                }],
            });
        }),
        1.0,
    );
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, home + Vec3::new(30.0, 0.0, 0.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    s.tuning.unstick.home_no_way_ms = Some(20_000);
    let at = s.view.container_of(Team::First).map(|c| c.at).expect("our container");
    let mut rng = Rng::new(1);
    let old = crate::v026g::bots::search::NO_WAY_KEEP_MS - 10_000;
    s.no_way_to = vec![(at, s.view.clock + old)];
    // As shipped: the proof is kept, so it is stranded.
    s.tuning.unstick.home_gate_max_ms = None;
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Stranded(Strand::NoWay { .. })), "{state:?}");
    // With the gate wait: no search failed lately, so it walks on.
    s.tuning.unstick.home_gate_max_ms = Some(90_000);
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }), "{state:?}");
}

/// A carrier whose way home zones that switch shut (a gate) waits for the schedule to open it, not the bound of a no-way: `Strand::Gate`, its end the opening
/// the schedule gives, held still to it ([bot traps]: no search meanwhile); a way found after it leaves the wait; a gate that stays shut goes on to the bound (`Missed`); and a gate too far off, or the switch off,
/// is the bound's from the start.
#[test]
fn a_carrier_whose_way_home_is_a_gate_waits_for_the_schedule_not_the_bound() {
    use crate::v026g::bots::anomalies::Control;
    use crate::v026g::bots::hazards::{damage_zone_fixes as dzf, Activity};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    // The scenario's own container of team 0 (`Scenario::field`: the view's), and the bot east of the wall with the gap under the zone between it and home.
    let home = Vec3::new(12.0, 0.0, 30.0);
    let gate = |on_until: u32| {
        let mut tactics = crate::v026g::bots::tactics::Tactics::new(
            crate::v026g::bots::tactics::tests::field_with(|map| {
                map.zones.push(mapdata::Zone {
                    kind: mapdata::ZoneKind::Damage,
                    name: "gate".into(),
                    team: -1,
                    position: Vec3::new(40.0, 0.0, 32.5),
                    protection: None,
                    damage_type: "electro".into(),
                    damage: Some(mapdata::Damage { max_hit: 0.6, parts: 2, continuous: true, ..mapdata::Damage::default() }),
                    shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: Vec3::new(40.0, 1.0, 32.5),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(2.0, 1.0, 7.5),
                    }],
                });
                map.containers.push(mapdata::Container {
                    position: home,
                    team: 0,
                    id: 0,
                    use_shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: home + Vec3::new(0.0, 3.0, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(0.4, 0.5, 0.4),
                    }],
                });
            }),
            1.0,
        );
        // On until `on_until`, off to 100 s, on again after.
        tactics.hazards.zones[0].control = Control::Timer;
        tactics.hazards.zones[0].activity = Activity::Spans(vec![(0, on_until), (100_000, u32::MAX)]);
        tactics
    };
    s.tactics = gate(40_000);
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, Vec3::new(52.0, 0.0, 12.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    s.tuning.unstick.home_no_way_ms = Some(20_000);
    s.tuning.unstick.home_gate_max_ms = Some(90_000);
    let mut rng = Rng::new(1);
    let at = s.view.container_of(Team::First).map(|c| c.at).expect("our container");
    let keep = crate::v026g::bots::search::NO_WAY_KEEP_MS;
    let failed = |s: &mut Scenario| s.no_way_to = vec![(at, s.view.clock + keep)];
    let before = dzf::counts()[0];
    let n = |ev: dzf::Ev| dzf::counts()[0][ev as usize] - before[ev as usize];

    // The zone is on to 40 s: it waits for that.
    s.view.clock = 10_000;
    failed(&mut s);
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::Gate { opens: 40_000 }));
    assert_eq!((n(dzf::Ev::HomeGate), n(dzf::Ev::HomeGateMs)), (1, 30_000));
    // Past the bound of a no-way (20 s from standing), still inside the gate's time: it keeps waiting, held still (no walk
    // home, so no search for it, until the gate's time).
    s.view.clock = 35_000;
    failed(&mut s);
    let still = step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::Gate { opens: 40_000 }));
    assert!(matches!(&still, Step::Continue(i) if i.go == Go::Stay && !i.fire), "{still:?}");
    // The gate's time and its grace past, a search failing after it: the gate is missed, and the bound runs from there.
    s.view.clock = 45_000;
    failed(&mut s);
    step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::Missed { until: 65_000 }));
    assert_eq!(n(dzf::Ev::HomeGateMissed), 1);
    s.view.clock = 65_000;
    failed(&mut s);
    let drop = step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::LetGo { .. }), "{state:?}");
    assert!(intent_of(drop).press & key::DROP != 0, "the drop is pressed");
    assert_eq!(n(dzf::Ev::HomeLetGoMissed), 1);

    // The gate opens and no search fails after it: back to the way home, counted.
    s.view.clock = 38_000;
    failed(&mut s);
    let mut state = State::Stranded(Strand::Gate { opens: 40_000 });
    s.view.clock = 45_000;
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }), "{state:?}");
    assert_eq!(n(dzf::Ev::HomeGateOpened), 1);

    // A gate farther off than the most it waits for: the bound's, from the start.
    s.tactics = gate(150_000);
    s.view.clock = 10_000;
    failed(&mut s);
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::NoWay { until: 30_000 }));
    // The switch off: the same.
    s.tactics = gate(40_000);
    s.tuning.unstick.home_gate_max_ms = None;
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert_eq!(state, State::Stranded(Strand::NoWay { until: 30_000 }));
}

/// A raised box (its middle 3 m over the floor, which the old 1.6 m
/// sphere to the middle never reached from the floor): the carrier
/// walks to the nearest stand of the game's use test, presses from it,
/// and a stand it stood on for [`STAND_STILL_MS`] with no press possible
/// is given up for the next.
#[test]
fn a_put_in_walks_to_a_stand_of_the_games_use_test_and_gives_one_up() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let home = Vec3::new(12.0, 0.0, 30.0);
    s.tactics = crate::v026g::bots::tactics::Tactics::new(
        crate::v026g::bots::tactics::tests::field_with(|map| {
            map.containers.push(mapdata::Container {
                position: home,
                team: 0,
                id: 0,
                use_shapes: vec![mapdata::Shape {
                    kind: mapdata::ShapeKind::Box,
                    center: home + Vec3::new(0.0, 3.0, 0.0),
                    rotation: mapdata::Rotation::IDENTITY,
                    half: Vec3::new(0.4, 0.5, 0.4),
                }],
            });
        }),
        1.0,
    );
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, home + Vec3::new(1.0, 0.0, 0.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::PutIn { .. }), "{state:?}");
    // Pushed back out of the box's reach.
    s.view.places[0].feet = home + Vec3::new(3.0, 0.0, 0.0);
    let used = |step: Step| intent_of(step).press & key::USE != 0;
    // Beside the box, out of the use ray's reach: a stand to go to.
    let step1 = step(&mut state, target, &s.cx(0), &mut rng);
    let State::PutIn {
        stand: Some(stand), ..
    } = state.clone()
    else {
        panic!("a stand was chosen: {state:?}");
    };
    assert!(stand.feet.distance_xz(home) < 3.5, "{stand:?}");
    assert!(
        matches!(&step1, Step::Continue(i) if matches!(i.go, Go::To { at, .. } if at == stand.feet)),
        "{step1:?}"
    );
    assert!(!used(step1), "no press out of the ray's reach");
    // At the stand, its view on the box: the use goes.
    s.view.places[0].feet = stand.feet;
    let eye = s.view.places[0].eye();
    let aim = s.cx(0).use_press(eye, 0).expect("the stand presses");
    let (dx, dz) = (aim.x - eye.x, aim.z - eye.z);
    s.view.places[0].yaw = crate::v026g::bots::kin::yaw_of([dx, dz]);
    s.view.places[0].pitch = (aim.y - eye.y).atan2(dx.hypot(dz));
    s.view.clock += 100;
    assert!(
        used(step(&mut state, target, &s.cx(0), &mut rng)),
        "pressed from the stand"
    );
    // A stand with no press possible from it (a floor far from the
    // box, the bot on it): after STAND_STILL_MS the next stand.
    let far = Vec3::new(30.0, 0.0, 10.0);
    s.view.places[0].feet = far;
    s.view.clock += 5_000;
    s.view.world_time = s.view.clock;
    let mut state = State::PutIn {
        tries: 0,
        last_use: 0,
        arrived: None,
        missed: false,
        stand: Some(UseStand { feet: far, ..stand }),
        still_since: None,
        passed: Vec::new(),
    };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(&state, State::PutIn { stand: Some(_), passed, .. } if passed.is_empty()));
    s.view.clock += STAND_STILL_MS;
    step(&mut state, target, &s.cx(0), &mut rng);
    let State::PutIn { passed, .. } = &state else {
        panic!("{state:?}");
    };
    assert_eq!(passed, &vec![far]);
}

/// A battery a storey up whose only way up is a far ramp scores below
/// one on the ground the same straight distance off (the floor-blind
/// guess made it look near to everyone under it), and a Take that
/// began over a battery's floor goes back to the route to the stand
/// instead of stepping over it.
#[test]
fn a_storey_up_is_far_and_a_take_over_the_floor_goes_back_to_the_route() {
    use mapdata::{Triangle, WalkerBehaviour};
    let tri = |v: [Vec3; 3]| Triangle {
        v,
        walker: WalkerBehaviour::BySlope,
    };
    let mut solids: Vec<Triangle> =
        crate::v026g::bots::body::tests::floor(40.0, 0.0, 60.0, 40.0, 3.4).into();
    let (a, b, c, d) = (
        Vec3::new(78.0, 0.0, 0.0),
        Vec3::new(78.0, 0.0, 10.0),
        Vec3::new(60.0, 3.4, 10.0),
        Vec3::new(60.0, 3.4, 0.0),
    );
    solids.extend([tri([a, b, c]), tri([a, c, d])]);
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tactics = crate::v026g::bots::tactics::Tactics::new(
        crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {}),
        1.0,
    );
    let up = Vec3::new(50.0, 3.4, 30.0);
    let flat = Vec3::new(35.0, 0.0, 30.0);
    s.battery(BatteryState::Free(up));
    s.battery(BatteryState::Free(flat));
    s.bot(0, 0, Vec3::new(45.0, 0.0, 30.0));
    let score = |s: &Scenario, battery| {
        battery_candidate(&s.cx(0), battery).map_or(0.0, |c| c.score.get())
    };
    assert!(
        score(&s, 0) < score(&s, 1),
        "up {} against flat {}",
        score(&s, 0),
        score(&s, 1)
    );
    // On the platform it is the nearer: the straight guess stands.
    s.view.places[0].feet = Vec3::new(45.0, 3.4, 30.0);
    assert!(score(&s, 0) > score(&s, 1), "{} {}", score(&s, 0), score(&s, 1));
    // A Take begun over the floor (the level above, on a flat field):
    // back to the route to the stand, no use.
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let at = Vec3::new(20.0, 0.0, 20.0);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, Vec3::new(20.0, 1.5, 20.5));
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut state = State::Take {
        tries: 0,
        last_use: 0,
        stand: None,
        since: s.view.clock,
        arrived: None,
        tried: Vec::new(),
        from: None,
        backing: None,
        crossing: None,
        over_since: None,
        first: FirstPress::Stands { pressed: false },
        wait_since: None,
    };
    let mut rng = Rng::new(1);
    let step = step(&mut state, target, &s.cx(0), &mut rng);
    assert!(
        matches!(&step, Step::Continue(i) if i.press & key::USE == 0
            && matches!(i.go, Go::To { at: to, within_m } if to.distance_xz(at) < 0.01 && within_m == 0.0)),
        "{step:?}"
    );
}

/// A Take over its battery's floor, near across, whose route down does
/// not take it there for [`WRONG_FLOOR_MS`] fails with [`WRONG_FLOOR`]
/// (the think step sets the battery aside); one far across is not
/// timed.
#[test]
fn a_take_stuck_over_its_floor_gives_the_battery_up_after_eight_seconds() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let at = Vec3::new(20.0, 0.0, 20.0);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, Vec3::new(20.0, 1.5, 20.5));
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut state = fresh_take(&s, None);
    let mut rng = Rng::new(1);
    assert!(matches!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Continue(_)
    ));
    s.view.clock += WRONG_FLOOR_MS - 1;
    assert!(matches!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Continue(_)
    ));
    s.view.clock += 1;
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed(WRONG_FLOOR)
    );
    assert!(fails_aside(WRONG_FLOOR));
    // Far across: not timed.
    s.bot(0, 0, Vec3::new(30.0, 1.5, 20.5));
    let mut state = fresh_take(&s, None);
    step(&mut state, target, &s.cx(0), &mut rng);
    s.view.clock += 2 * WRONG_FLOOR_MS;
    assert!(matches!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Continue(_)
    ));
}

/// A battery sunk under a floor (its origin 0.36 m under a raised patch
/// of floor, as School's battery 2): the bullet mesh lies between every
/// eye and it, and the patched client takes it through the floor from a
/// crouch with the feet over its origin, within 0.9 m across. The ring
/// offers such stands, none standing; a battery 1.2 m under a slab is
/// not offered (the look down passes the view's clamp); a battery on
/// plain ground keeps today's test.
#[test]
fn a_battery_sunk_under_the_floor_is_taken_from_a_crouch_over_it() {
    let at = Vec3::new(25.0, 0.0, 12.0);
    let aim = at + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    let world = |slab: f32| {
        let solids = crate::v026g::bots::body::tests::floor(23.5, 10.5, 26.5, 13.5, slab);
        crate::v026g::bots::tactics::tests::field_with_solids(&solids, |_| {})
    };
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tactics = crate::v026g::bots::tactics::Tactics::new(world(0.36), 1.0);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, Vec3::new(25.7, 0.36, 12.0));
    let cx = s.cx(0);
    let ring = ring_stands(&cx, at, aim, false);
    assert!(
        ring.iter().any(|(st, _)| st.crouch
            && st.feet.y >= at.y + SUNK_MIN_M
            && st.feet.distance_xz(at) <= SUNK_ACROSS_M),
        "a stand over it: {ring:?}"
    );
    assert!(
        ring.iter().all(|(st, _)| st.feet.y < at.y + SUNK_MIN_M || st.crouch),
        "none standing over it"
    );
    // From the stand 0.7 m off the aim is the box's far top, the use clear.
    let stand = TakeStand {
        feet: Vec3::new(25.7, 0.36, 12.0),
        crouch: true,
    };
    assert!(sunk_take(stand, at));
    // The look-down limit the take uses (`take.pitch`, the view's scale by default).
    assert!(matches!(
        use_from(&cx, stand, at, aim, RING_USE_M, take_pitch_limits(&cx).1),
        UseFrom::Clear(_)
    ));
    // Standing there, or 1.2 m across, it is not the patched take.
    assert!(!sunk_take(TakeStand { crouch: false, ..stand }, at));
    assert!(!sunk_take(
        TakeStand {
            feet: Vec3::new(26.3, 0.36, 12.0),
            crouch: true
        },
        at
    ));
    // Under a slab 1.2 m over it: no stand, the look down is past the clamp.
    s.tactics = crate::v026g::bots::tactics::Tactics::new(world(1.2), 1.0);
    let cx = s.cx(0);
    assert!(
        ring_stands(&cx, at, aim, false)
            .iter()
            .all(|(st, _)| st.feet.y < at.y + SUNK_MIN_M),
        "no stand over a battery 1.2 m under"
    );
    // On plain ground nothing is a patched take: today's test decides.
    let plain = Vec3::new(25.0, 0.0, 12.5);
    assert!(!sunk_take(TakeStand { feet: plain, crouch: true }, at));
}

/// A carrier trapped in a pocket, its escape given up: its Collect has
/// no slot (the commander gives a given-up bot none), it lets go of the
/// battery with the fire gate open (`let_go`), and once the view shows
/// it down the play ends and its next play may fire. While it still
/// escapes, Collect does not end as "took too long".
#[test]
fn a_carrier_whose_escape_gave_up_lets_go_and_may_fire() {
    use crate::v026g::bots::escape::Trapped;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, Vec3::new(50.0, 0.0, 32.0)).carried = Carried::Battery(0);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let since = s.view.clock;
    s.tactics.escapes.set_trapped_for_test(
        0,
        Some(Trapped {
            since,
            gave_up: false,
            shut: None,
        }),
    );
    s.current = Some((PlayKind::Collect, target, since));
    s.view.clock += 130_000;
    let mut state = start(target, &s.cx(0), &mut rng);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_eq!(intent.press & key::DROP, 0, "escaping: on with it");
    assert!(matches!(state, State::Bring { .. }), "{state:?}");
    s.tactics.escapes.set_trapped_for_test(
        0,
        Some(Trapped {
            since,
            gave_up: true,
            shut: None,
        }),
    );
    let bring = s
        .candidates(0)
        .into_iter()
        .find(|c| c.kind == PlayKind::Collect && c.target == target)
        .expect("its Collect");
    assert_eq!(bring.slot, None);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert_ne!(intent.press & key::DROP, 0, "{intent:?}");
    assert!(intent.let_go && intent.fire);
    assert!(matches!(state, State::LetGo { .. }), "{state:?}");
    // The view still shows it carried (the worlds' lag): the gate stays
    // open, no second press yet.
    s.view.clock += 500;
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(
        intent.let_go && intent.fire && intent.press == 0,
        "{intent:?}"
    );
    s.view.batteries[0] = BatteryState::Free(Vec3::new(50.0, 0.0, 32.0));
    s.view.places[0].carried = Carried::Nothing;
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Done("trapped: let go of it")
    );
    s.tactics.escapes.set_trapped_for_test(0, None);
}

/// [take.known_threats] The Fort shape of the live recordings (13 bots killed walking to a battery a player stood by,
/// 11 knowing of him only by hearing or a mate's call): within reach of the battery, a man heard 3.6 m from it, out
/// of sight, holds the take (it waits looking at his spot, no use) and the take is no longer one to finish first.
/// It goes on once he is dead, reloading, kept busy by a mate with a line to him, his spot faded or far from the
/// battery; a mate's line through a cloud keeps nobody busy. Off: only a man seen holds it, as before.
#[test]
fn a_take_waits_for_a_man_heard_by_the_battery_until_he_is_dead_reloading_covered_or_gone() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, Placed, SmokeGrenade};
    use crate::v026g::bots::view::{Sound, SoundKind};
    let target = TargetRef::Battery(0);
    let spot = TAKE_AT + Vec3::new(2.0, 0.0, 3.0);
    let setup = |source: Source| {
        let mut s = take_field(&[], Vec3::new(26.4, 0.0, 12.0));
        s.enemy(1, 1, spot, Some(source));
        s
    };
    let waits = |s: &Scenario| {
        let mut rng = Rng::new(1);
        let mut state = fresh_take(s, None);
        let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
        matches!(intent.look, Look::At(at) if at == spot) && intent.press == 0
    };
    let finish = |s: &Scenario| finishing(&fresh_take(s, None), target, &s.cx(0));
    for source in [Source::Heard, Source::Told { by: 3 }] {
        let s = setup(source);
        assert!(waits(&s), "{source:?}: waits for him");
        assert!(!finish(&s), "{source:?}: not held against another play");
    }
    // Lost from sight a moment ago (seen 1 s back, in a cloud or round a corner): still known there.
    let mut s = setup(Source::Seen);
    s.view.clock += 1_000;
    assert!(waits(&s), "seen 1 s ago");
    // Dead (the kill feed).
    let mut s = setup(Source::Heard);
    s.view.places[1].alive = false;
    assert!(!waits(&s) && finish(&s), "dead");
    // Reloading (heard within `reload_cover_s`).
    let mut s = setup(Source::Heard);
    let now = s.view.clock;
    s.view.sounds.push(Sound { from: 1, kind: SoundKind::Reload, at: spot, time: now, reach_m: None });
    assert!(!waits(&s), "reloading");
    // His spot faded: his track's life gone (`sense.drop_ms`), or the team saw it empty (below).
    let mut s = setup(Source::Heard);
    s.view.clock += s.tuning.sense.drop_ms + 1;
    assert!(!waits(&s), "faded");
    // Far from the battery (over `exposed_m`).
    let mut s = take_field(&[], Vec3::new(26.4, 0.0, 12.0));
    s.enemy(1, 1, TAKE_AT + Vec3::new(26.0, 0.0, 0.0), Some(Source::Heard));
    assert!(!waits(&s), "far");
    // A mate 15 m off with a line to his spot keeps nobody busy: nobody sees him (the live recordings' "covering"
    // mates were other bots walking in, killed with the bot).
    let mut s = setup(Source::Heard);
    s.bot(2, 0, spot + Vec3::new(0.0, 0.0, 15.0));
    assert!(waits(&s), "a heard man is covered by nobody");
    // A man seen, with that mate's line to him: kept busy, the take goes ...
    let mut s = setup(Source::Seen);
    s.bot(2, 0, spot + Vec3::new(0.0, 0.0, 15.0));
    assert_eq!(take_threat(&s.cx(0), TAKE_AT), None, "seen and covered");
    // ... unless a cloud stands on the mate's line (not on the bot's): the mate sees nothing there.
    let shape = SmokeGrenade::RDG_M.cloud;
    let pours = MatchMs(s.view.clock - 10_000);
    s.view.smoke = Clouds::new(vec![Cloud {
        by: 1,
        side: Side::SECOND,
        placed: Placed::Arc,
        centre: spot + Vec3::new(0.0, 0.0, 9.0),
        thrown: MatchMs(pours.0 - shape.fuse_ms),
        pours,
        shape,
    }]);
    assert_eq!(
        take_threat(&s.cx(0), TAKE_AT),
        Some(TakeThreat { who: 1, by: ThreatBy::Sight }),
        "the mate's line through the cloud"
    );
}

/// [fix-team push `mods.push`] Four men heard 12-13 m off a battery weigh it out of Collect; the taker of the team's push on it,
/// with two of its members by it, has it back (the guard net of its group); a bot not in the push does not.
#[test]
fn a_push_counts_a_batterys_guard_net_of_its_own() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::push::{Push, Target};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
    s.battery(BatteryState::Free(TAKE_AT));
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    for (p, x, z) in [(1, 12.0, 0.0), (3, -12.0, 0.0), (5, 12.0, -6.0), (7, -12.0, -6.0)] {
        s.enemy(p, 1, TAKE_AT + Vec3::new(x, 0.0, z), Some(Source::Heard));
    }
    for (p, x) in [(2, -3.0), (4, 3.0)] {
        s.bot(p, 0, TAKE_AT + Vec3::new(x, 0.0, 22.0));
    }
    let score = |s: &Scenario| battery_candidate(&s.cx(0), 0).map_or(0.0, |c| c.score.get());
    assert_eq!(score(&s), 0.0, "no push: four men weigh it out");
    let target = Target::Battery { index: 0, at: TAKE_AT };
    s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2, 4], short_since: None, second: None };
    assert!(score(&s) > 0.0, "the push's taker with two members by it: net of its own");
    s.team.orders.push = Push::Commit { target, taker: 2, escorts: vec![4], short_since: None, second: None };
    assert_eq!(score(&s), 0.0, "a bot not in the push: the men weigh it out");
}

/// [weigh fresh spots] A man heard 2 m from a battery holds it while his spot is fresh; once the spot is older than a
/// sprint out of the take's reach (`exposed_m` / `Kinematics::sprint`, 5.0 s), it weighs as the count and holds nothing.
#[test]
fn a_stale_spot_by_a_battery_weighs_as_the_count() {
    use crate::v026g::bots::know::Source;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Free(TAKE_AT));
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    s.enemy(1, 1, TAKE_AT + Vec3::new(2.0, 0.0, 0.0), Some(Source::Heard));
    let score = |s: &Scenario| battery_candidate(&s.cx(0), 0).map_or(0.0, |c| c.score.get());
    assert_eq!(score(&s), 0.0, "fresh: held");
    s.view.clock += 5_500;
    assert!(score(&s) > 0.0, "older than a sprint out of 25 m: not held");
}

/// A man at a battery holds it: one heard 2 m from it (within `hold_near_m`) scores it out of
/// Collect, also for a bot already on it; at 3.6 m he counts one (a quarter off); a man seen whom
/// a teammate keeps busy weighs one, a man only heard is kept busy by nobody.
#[test]
fn a_man_heard_by_a_battery_holds_it_by_his_distance() {
    use crate::v026g::bots::know::Source;
    let scene = |off_it: Vec3| {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.battery(BatteryState::Free(TAKE_AT));
        s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
        s.enemy(1, 1, TAKE_AT + off_it, Some(Source::Heard));
        s
    };
    let score_of = |s: &Scenario| battery_candidate(&s.cx(0), 0).map_or(0.0, |c| c.score.get());
    let score = |off_it: Vec3| score_of(&scene(off_it));
    let (at_it, by_it) = (Vec3::new(2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 3.0));
    assert_eq!(score(at_it), 0.0, "within hold_near_m, held");
    assert!(score(by_it) > 0.0, "3.6 m off it counts one");
    // A teammate 15 m off with a line to his spot keeps a heard man busy no more than the take reads him: held.
    let mate = TAKE_AT + at_it + Vec3::new(0.0, 0.0, -15.0);
    let mut s = scene(at_it);
    s.bot(2, 0, mate);
    assert_eq!(score_of(&s), 0.0, "heard, a mate's line to his spot: held");
    // A man seen with that line weighs one, as the count.
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Free(TAKE_AT));
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    s.enemy(1, 1, TAKE_AT + at_it, Some(Source::Seen));
    s.bot(2, 0, mate);
    assert!(score_of(&s) > 0.0, "seen and covered: not held");
    // A bot already on the battery with nobody in sight: a lone man at the battery (within `hold_near_m`) still holds
    // it, the margin or not.
    let mut s = scene(at_it);
    s.current = Some((PlayKind::Collect, TargetRef::Battery(0), s.view.clock));
    assert_eq!(score_of(&s), 0.0, "on it, heard at it: held");
    // [#2052 hysteresis] The margin goes by the weighed sum: four men heard 5 m off (one each) put the battery out for
    // a bot not on it, and leave it to a bot already on it by the margin.
    let mut s = scene(Vec3::new(5.0, 0.0, 0.0));
    for (p, off_it) in [(3, Vec3::new(-5.0, 0.0, 0.0)), (5, Vec3::new(0.0, 0.0, 5.0)), (7, Vec3::new(0.0, 0.0, -5.0))] {
        s.enemy(p, 1, TAKE_AT + off_it, Some(Source::Heard));
    }
    assert_eq!(score_of(&s), 0.0, "four men 5 m off: out");
    s.current = Some((PlayKind::Collect, TargetRef::Battery(0), s.view.clock));
    assert!(score_of(&s) > 0.0, "on it, four men 5 m off: kept by the margin");
}

/// [hold near only] Beyond `hold_near_m` each man counts one: three men heard 4 m from a battery leave it a Collect
/// candidate (the straight line weighed them out); a fourth puts it out, and one at it (2 m) holds it alone.
#[test]
fn men_beyond_hold_near_count_one_each() {
    use crate::v026g::bots::know::Source;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Free(TAKE_AT));
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    for (p, off_it) in [(1, Vec3::new(4.0, 0.0, 0.0)), (3, Vec3::new(-4.0, 0.0, 0.0)), (5, Vec3::new(0.0, 0.0, -4.0))] {
        s.enemy(p, 1, TAKE_AT + off_it, Some(Source::Heard));
    }
    let score = |s: &Scenario| battery_candidate(&s.cx(0), 0).map_or(0.0, |c| c.score.get());
    assert!(score(&s) > 0.0, "three men 4 m off: a candidate");
    s.enemy(7, 1, TAKE_AT + Vec3::new(0.0, 0.0, 4.0), Some(Source::Heard));
    assert_eq!(score(&s), 0.0, "four men 4 m off: out");
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.battery(BatteryState::Free(TAKE_AT));
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    s.enemy(1, 1, TAKE_AT + Vec3::new(2.0, 0.0, 0.0), Some(Source::Heard));
    assert_eq!(score(&s), 0.0, "one man 2 m off: held");
}

#[test]
fn push_battery_taker_survives_held_while_escorts_converge_and_stages_until_commit() {
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::push::{Push, Target};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tuning.mods.push = Some(crate::v026g::bots::tuning::PushRule::default());
    s.battery(BatteryState::Free(TAKE_AT));
    // Taker 0 sits 20 m from the battery (inside stage_m), defender stands 1.5 m from it (`Weighed::held`).
    s.bot(0, 0, TAKE_AT + Vec3::new(0.0, 0.0, 20.0));
    // Live escorts converging from > 25 m (`group_m`) away.
    s.bot(2, 0, TAKE_AT + Vec3::new(0.0, 0.0, 55.0));
    s.bot(4, 0, TAKE_AT + Vec3::new(5.0, 0.0, 60.0));
    s.enemy(1, 1, TAKE_AT + Vec3::new(1.5, 0.0, 0.0), Some(Source::Heard));
    assert!(
        battery_candidate(&s.cx(0), 0).is_none(),
        "without active Push, defender within hold_near_m zeroes Collect via Weighed::held"
    );
    let push_target = Target::Battery { index: 0, at: TAKE_AT };
    s.team.orders.push = Push::Gather { target: push_target, taker: 0, escorts: vec![2, 4], since: 0 };
    assert!(
        battery_candidate(&s.cx(0), 0).is_some(),
        "Battery Push taker with live escorts >25 m away must survive Weighed::held during Gather"
    );
    // Step inside stage_m during Push::Gather: taker stages in PushGather (either stepping to
    // unseen cover or holding crouched in place) instead of solo-rushing the battery.
    let mut rng = Rng::new(1);
    let mut state = start(TargetRef::Battery(0), &s.cx(0), &mut rng);
    let Step::Continue(staged) = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng) else {
        panic!("{state:?}");
    };
    match state {
        State::PushGather { stand: Some(cover) } => {
            assert!(
                matches!(staged.go, Go::To { at, .. } if at == cover),
                "steps to unseen staging cover during Push::Gather: {staged:?}"
            );
            assert!(
                cover.distance_xz(TAKE_AT) >= 20.0,
                "staging cover must not walk closer to held battery: {cover:?}"
            );
            // Once at staging cover during Push::Gather, holds crouched looking at the battery.
            s.view.places[0].feet = cover;
            let Step::Continue(holding) = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng) else {
                panic!("{state:?}");
            };
            assert_eq!(state, State::PushGather { stand: None });
            assert_eq!(holding.go, Go::Stay, "holds at cover during Push::Gather: {holding:?}");
            assert!(holding.crouch, "crouched while holding in PushGather");
        }
        State::PushGather { stand: None } => {
            assert_eq!(staged.go, Go::Stay, "staged in place during Push::Gather: {staged:?}");
            assert!(staged.crouch, "crouched while staging in PushGather");
        }
        other => panic!("expected PushGather, got {other:?}"),
    }
    // Once Push::Commit fires, taker advances immediately into Fetch toward the battery.
    s.team.orders.push = Push::Commit { target: push_target, taker: 0, escorts: vec![2, 4], short_since: None, second: None };
    let Step::Continue(advance) = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng) else {
        panic!("{state:?}");
    };
    assert_eq!(state, State::fetch());
    assert!(matches!(advance.go, Go::To { .. }), "advances immediately on Push::Commit: {advance:?}");
}

#[test]
fn outgoing_route_approach_diversifies_mid_far_battery_skips_short_and_hazards() {
    use crate::v026g::bots::routes::{HumanRoute, RouteRole};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    // Bot 0 starts near own side at (10, 0, 10); battery lies >= 35 m away in mid/enemy half (outside enemy spawn) at (52, 0, 12).
    let bot_at = Vec3::new(10.0, 0.0, 10.0);
    let far_batt = Vec3::new(52.0, 0.0, 12.0);
    let wp1 = Vec3::new(26.0, 0.0, 28.0);
    let wp2 = Vec3::new(44.0, 0.0, 28.0);
    s.bot(0, 0, bot_at);
    s.battery(BatteryState::Free(far_batt));
    // Enemy sits along the direct line between bot and battery, > 20 m off every leg of the north flank route.
    s.enemy(1, 1, Vec3::new(34.0, 0.0, 3.0), Some(crate::v026g::bots::know::Source::Heard));
    s.tactics.set_routes(vec![HumanRoute {
        team: 0,
        lives: 15,
        reward: 2.5,
        fight: 1.5,
        battery: 0.5,
        points: vec![Vec3::new(14.0, 0.0, 16.0), wp1, wp2, Vec3::new(56.0, 0.0, 28.0)],
        roles: vec![RouteRole::Flank, RouteRole::Steal],
        ..Default::default()
    }]);
    let mut rng = Rng::new(5);
    let mut state = start(TargetRef::Battery(0), &s.cx(0), &mut rng);
    let approach_wps = match &state {
        State::Approach { via, search } => {
            assert!(!search);
            assert!(!via.is_empty() && via.len() <= APPROACH_MAX_WP, "{via:?}");
            via.clone()
        }
        other => panic!("expected State::Approach on far contested battery, got {other:?}"),
    };
    let st = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng);
    assert!(
        matches!(st, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at == approach_wps[0]),
        "should walk via flank/steal route waypoint first: {st:?}"
    );

    // If all approach waypoints become unreachable/no_way_lately, Approach skips them cleanly toward Fetch.
    s.no_way_to = approach_wps.iter().map(|&p| (p, s.view.clock + 10_000)).collect();
    let st = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng);
    assert_eq!(state, State::fetch(), "all unsafe/shut approach waypoints skipped -> State::Fetch");
    assert!(matches!(st, Step::Continue(_)), "{st:?}");
    s.no_way_to.clear();

    // Short grab (< 35 m) goes straight to State::Fetch without detouring.
    s.view.places[0].feet = Vec3::new(38.0, 0.0, 12.0);
    let short_state = start(TargetRef::Battery(0), &s.cx(0), &mut rng);
    assert_eq!(short_state, State::fetch(), "short grab (< 35 m) stays direct Fetch");
}

#[test]
fn outgoing_route_approach_rejects_backward_and_hard_sideways_waypoints() {
    use crate::v026g::bots::routes::{HumanRoute, RouteRole};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let bot_at = Vec3::new(18.0, 0.0, 20.0);
    let far_batt = Vec3::new(58.0, 0.0, 20.0);
    // Backward (dot < 0) and hard-sideways (cos ~ 0.15 < 0.25, though d_goal < direct) waypoints.
    let wp_back = Vec3::new(12.0, 0.0, 32.0);
    let wp_side = Vec3::new(19.5, 0.0, 30.0);
    let wp_fwd = Vec3::new(38.0, 0.0, 32.0);
    let end_near_batt = Vec3::new(55.0, 0.0, 20.0);
    let direct = bot_at.distance_xz(far_batt);
    assert!(wp_side.distance_xz(bot_at) >= 8.0 && wp_side.distance_xz(far_batt) < direct);
    assert!(!is_forward_approach(bot_at, far_batt, direct, wp_back));
    assert!(!is_forward_approach(bot_at, far_batt, direct, wp_side));
    assert!(is_forward_approach(bot_at, far_batt, direct, wp_fwd));

    s.bot(0, 0, bot_at);
    s.battery(BatteryState::Free(far_batt));
    // Route whose only intermediate waypoints are backward/hard-sideways must NOT trigger a U-turn.
    s.tactics.set_routes(vec![HumanRoute {
        team: 0,
        lives: 15,
        reward: 2.5,
        fight: 1.5,
        battery: 0.5,
        points: vec![wp_back, wp_side, end_near_batt],
        roles: vec![RouteRole::Flank, RouteRole::Steal],
        ..Default::default()
    }]);
    let mut rng = Rng::new(7);
    assert!(
        way_out_approach(&s.cx(0), far_batt, &mut rng).is_empty(),
        "backward/sideways-only route must be rejected"
    );
    assert_eq!(start(TargetRef::Battery(0), &s.cx(0), &mut rng), State::fetch());

    // Route with leading backward/sideways waypoints followed by a clean forward waypoint trims
    // the bad prefix so via[0] lies strictly forward toward the battery.
    s.tactics.set_routes(vec![HumanRoute {
        team: 0,
        lives: 15,
        reward: 2.5,
        fight: 1.5,
        battery: 0.5,
        points: vec![wp_back, wp_side, wp_fwd, end_near_batt],
        roles: vec![RouteRole::Flank, RouteRole::Steal],
        ..Default::default()
    }]);
    let via = way_out_approach(&s.cx(0), far_batt, &mut rng);
    assert!(!via.is_empty(), "expected clean forward approach waypoint");
    assert!(
        via[0].distance_xz(wp_fwd) < 0.5,
        "first waypoint must skip backward/sideways prefix: {via:?}"
    );
    assert!(is_forward_approach(bot_at, far_batt, direct, via[0]));
}

#[test]
fn way_out_approach_linear_matches_quadratic_reference() {
    use crate::v026g::bots::routes::{HumanRoute, RouteRole};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let bot_at = Vec3::new(15.0, 0.0, 20.0);
    let goal = Vec3::new(62.0, 0.0, 20.0);
    s.bot(0, 0, bot_at);
    s.battery(BatteryState::Free(goal));
    // Long route with non-monotone start distances, > APPROACH_MAX_WP forward waypoints,
    // and multiple end_i candidates within APPROACH_GOAL_M of goal.
    let pts = vec![
        Vec3::new(18.0, 0.0, 25.0),
        Vec3::new(16.0, 0.0, 21.0), // closer to bot_at than index 0
        Vec3::new(25.0, 0.0, 28.0),
        Vec3::new(32.0, 0.0, 30.0),
        Vec3::new(39.0, 0.0, 29.0),
        Vec3::new(45.0, 0.0, 27.0),
        Vec3::new(50.0, 0.0, 25.0),
        Vec3::new(54.0, 0.0, 23.0),
        Vec3::new(57.0, 0.0, 21.0),
        Vec3::new(60.0, 0.0, 20.0),
    ];
    s.tactics.set_routes(vec![HumanRoute {
        team: 0,
        lives: 20,
        reward: 3.0,
        fight: 2.0,
        battery: 1.0,
        points: pts,
        roles: vec![RouteRole::Flank, RouteRole::Steal],
        ..Default::default()
    }]);
    let cx = s.cx(0);
    let mut rng = Rng::new(42);
    let linear = way_out_approach(&cx, goal, &mut rng);
    assert!(!linear.is_empty(), "expected multi-waypoint approach");
    assert!(linear.len() <= APPROACH_MAX_WP);

    // Quadratic reference implementation over the snapped route points.
    let direct = bot_at.distance_xz(goal);
    let max_len = direct * APPROACH_DETOUR;
    let points = &cx.tactics.routes_of(0).next().unwrap().points;
    let mut ref_best: Option<(f32, Vec<Vec3>)> = None;
    for end_i in 0..points.len() {
        let d_end = points[end_i].distance_xz(goal);
        if d_end > APPROACH_GOAL_M || d_end >= direct {
            continue;
        }
        let start_i = (0..=end_i)
            .min_by(|&a, &b| points[a].distance_xz(bot_at).total_cmp(&points[b].distance_xz(bot_at)))
            .unwrap();
        let mut forward: Vec<Vec3> = points[start_i..=end_i]
            .iter()
            .copied()
            .filter(|&p| {
                p.distance_xz(bot_at) >= 8.0
                    && p.distance_xz(goal) < direct
                    && p.distance_xz(goal) >= 6.0
                    && is_forward_approach(bot_at, goal, direct, p)
                    && cx.tactics.fine_goal(p, cx.now, Some(0))
                    && !cx.tactics.in_spawn_area(p, None)
                    && cx.can_go(p)
            })
            .collect();
        if forward.is_empty() {
            continue;
        }
        if forward.len() > APPROACH_MAX_WP {
            let n = forward.len();
            forward = (0..APPROACH_MAX_WP)
                .map(|slot| forward[slot * (n - 1) / (APPROACH_MAX_WP - 1)])
                .collect();
        }
        let way: Vec<Vec3> = std::iter::once(bot_at)
            .chain(forward.iter().copied())
            .chain(std::iter::once(goal))
            .collect();
        let long: f32 = way.windows(2).map(|w| w[0].distance_xz(w[1])).sum();
        if long > max_len {
            continue;
        }
        if ref_best.as_ref().is_none_or(|(bl, _)| long.to_bits() < bl.to_bits()) {
            ref_best = Some((long, forward));
        }
    }
    assert_eq!(linear, ref_best.unwrap().1, "O(L) way_out_approach must be bit-exact with O(L^2) reference");
}

#[test]
fn carrier_collect_ignores_set_aside_exempts_give_up_s_and_checks_put_in_vertical_gap() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let target = TargetRef::Battery(0);
    s.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
    s.view.places[0].carried = Carried::Battery(0);
    // Set Collect on battery 0 aside for this bot: carrier must STILL emit Rank::Alarm.
    let aside = [(PlayKind::Collect, target, s.view.clock + 10_000)];
    let mut cx = s.cx(0);
    cx.bot.set_aside = &aside;
    let mut out = Vec::new();
    candidates(&cx, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, PlayKind::Collect);
    assert_eq!(out[0].rank, Rank::Alarm);

    // Carrying bot past give_up_s (120 s) must NOT fail with "took too long".
    let mut rng = Rng::new(7);
    let mut bring = State::Bring { via: None };
    s.current = Some((PlayKind::Collect, target, 0));
    s.view.clock = 200_000;
    let stepped = step(&mut bring, target, &s.cx(0), &mut rng);
    assert!(matches!(stepped, Step::Continue(_)), "carrier must not fail give_up_s: {stepped:?}");

    // PutIn on another floor (|dy| > AT_STAND_UP_M) must NOT exhaust the stand on another storey.
    let home = Vec3::new(12.0, 0.0, 30.0);
    let stand_pos = Vec3::new(12.5, 0.0, 30.0);
    let mut put_in = State::PutIn {
        tries: 0,
        last_use: 0,
        arrived: None,
        missed: false,
        stand: Some(UseStand {
            feet: stand_pos,
            standing: true,
            crouched: false,
            aim: home + Vec3::new(0.0, 1.0, 0.0),
            pitch: 0.0,
        }),
        still_since: None,
        passed: Vec::new(),
    };
    s.view.places[0].feet = Vec3::new(12.5, 3.0, 30.0); // Same XZ, 3 m higher storey.
    s.view.clock = 10_000;
    let _ = step(&mut put_in, target, &s.cx(0), &mut rng);
    s.view.clock = 10_000 + STAND_STILL_MS + 500;
    let _ = step(&mut put_in, target, &s.cx(0), &mut rng);
    let State::PutIn { stand, passed, still_since, .. } = &put_in else {
        panic!("expected PutIn: {put_in:?}");
    };
    assert!(stand.is_some(), "other-storey carrier must not mark ground stand passed");
    assert!(passed.is_empty());
    assert!(still_since.is_none());
}

#[test]
fn stranded_let_go_returns_failed_no_way_home_from_it() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let target = TargetRef::Battery(0);
    s.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
    s.view.places[0].carried = Carried::Nothing;
    let mut rng = Rng::new(3);
    let mut state = State::LetGo { pressed: 1_000, why: LetGoWhy::Stranded };
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed(NO_WAY_HOME_FROM_IT),
        "stranded LetGo must fail with NO_WAY_HOME_FROM_IT so set_aside marks the dropped battery"
    );
    assert!(fails_aside(NO_WAY_HOME_FROM_IT));
}

#[test]
fn take_wait_ignores_distant_behind_wall_spot_and_aborts_on_close_spot_timeout() {
    use crate::v026g::bots::know::Source;
    let target = TargetRef::Battery(0);
    // Solid wall at x = 32 between battery (25, 0, 12) and distant enemy at (40, 0, 12) (15 m away > 10 m).
    let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
    let wall = [
        tri(Vec3::new(32.0, 0.0, 0.0), Vec3::new(32.0, 0.0, 24.0), Vec3::new(32.0, 4.0, 24.0)),
        tri(Vec3::new(32.0, 0.0, 0.0), Vec3::new(32.0, 4.0, 24.0), Vec3::new(32.0, 4.0, 0.0)),
    ];
    let mut s = take_field(&wall, Vec3::new(26.4, 0.0, 12.0));
    s.enemy(1, 1, TAKE_AT + Vec3::new(15.0, 0.0, 0.0), Some(Source::Heard));
    assert_eq!(
        take_threat(&s.cx(0), TAKE_AT),
        None,
        "15 m behind solid wall must not freeze take_wait"
    );

    // Close enemy (3.6 m away, same storey) still triggers take_wait and aborts cleanly after 8 s.
    let mut s2 = take_field(&[], Vec3::new(26.4, 0.0, 12.0));
    let close_spot = TAKE_AT + Vec3::new(2.0, 0.0, 3.0);
    s2.enemy(1, 1, close_spot, Some(Source::Heard));
    let mut rng = Rng::new(1);
    let mut state = fresh_take(&s2, None);
    let first = step(&mut state, target, &s2.cx(0), &mut rng);
    assert!(matches!(first, Step::Continue(ref i) if matches!(i.look, Look::At(at) if at == close_spot) && i.press == 0));
    // Advance 4 s: still waiting, not grabbing.
    s2.view.clock += 4_000;
    let mid = step(&mut state, target, &s2.cx(0), &mut rng);
    assert!(matches!(mid, Step::Continue(ref i) if i.press == 0));
    // Advance past 8 s cap: aborts cleanly with Step::Failed instead of blind-grabbing!
    s2.view.clock += 4_100;
    assert_eq!(
        step(&mut state, target, &s2.cx(0), &mut rng),
        Step::Failed("battery held by known enemy"),
        "bounded take_wait must abort cleanly instead of blind-grabbing"
    );
}

#[test]
fn carrier_with_trapped_home_uses_alternate_clear_use_stand_instead_of_stranding() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let home = s.view.container_of(Team::First).expect("team 0 container").at;
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, home + Vec3::new(10.0, 0.0, 0.0)).carried = Carried::Battery(0);
    // Own trap sits 0.75 m east of container, blocking direct `home` (recorded in `no_way_to`).
    let trap_at = home + Vec3::new(0.75, 0.0, 0.0);
    s.team.trapping.traps.promise(2, trap_at, s.view.clock);
    s.no_way_to = vec![(home, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS)];
    let mut state = State::Bring { via: None };
    let mut rng = Rng::new(1);
    let out = step(&mut state, TargetRef::Battery(0), &s.cx(0), &mut rng);
    assert!(matches!(state, State::Bring { .. }), "must stay in Bring using clear stand, not Stranded: {state:?}");
    let intent = intent_of(out);
    let Go::To { at: goal, .. } = intent.go else {
        panic!("expected Go::To alternate use_stand, got {intent:?}");
    };
    assert!(
        goal.distance_xz(trap_at) >= crate::v026g::bots::traps::OWN_TRAP_CLEAR_M,
        "alternate stand {goal:?} must stay outside OWN_TRAP_CLEAR_M of own trap at {trap_at:?}"
    );

    // A stand within OWN_TRAP_CLEAR_M (even outside FALLBACK_REACH_M) must be skipped.
    let near_trap = goal + Vec3::new(1.1, 0.0, 0.0);
    assert!(near_trap.distance_xz(goal) > crate::v026g::bots::traps::FALLBACK_REACH_M);
    assert!(near_trap.distance_xz(goal) < crate::v026g::bots::traps::OWN_TRAP_CLEAR_M);
    s.team.trapping.traps.promise(3, near_trap, s.view.clock);
    let next_stand = clear_home_stand(&s.cx(0), home);
    assert_ne!(
        next_stand.map(|st| st.feet),
        Some(goal),
        "clear_home_stand must skip stands within OWN_TRAP_CLEAR_M"
    );

    // A stand where `cx.no_way_failing` is true must be skipped.
    if let Some(stand2) = next_stand {
        s.no_way_to.push((stand2.feet, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS));
        assert!(s.cx(0).no_way_failing(stand2.feet));
        let after_fail = clear_home_stand(&s.cx(0), home);
        assert_ne!(
            after_fail.map(|st| st.feet),
            Some(stand2.feet),
            "clear_home_stand must skip stands with no_way_failing"
        );

        // A stand refused via `bot.no_way` (e.g. own_trap_route_checked) must also be skipped immediately.
        if let Some(stand3) = after_fail {
            s.no_way = Some((stand3.feet, s.view.clock + crate::v026g::bots::traps::OWN_TRAP_NO_WAY_MS));
            let after_backoff = clear_home_stand(&s.cx(0), home);
            assert_ne!(
                after_backoff.map(|st| st.feet),
                Some(stand3.feet),
                "clear_home_stand must skip stands currently backed off in bot.no_way"
            );
        }
    }
}

/// A carrier at the foot of a jump it gave up, the top beside the container being the floor its way home goes to: no way home, but a
/// stand of the container in a line on the ground: it puts in from there, and does not wait for a way and let go of the battery. From
/// 30 m off, no stand in reach of a last jump: stranded as before. A stand its search finds no way to is passed for the next, as one
/// it stood at with no press possible; the next is not given up with it, a step from it as it is.
#[test]
fn a_carrier_with_no_way_to_the_containers_floor_puts_in_from_a_stand_in_a_line() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let home = s.view.container_of(Team::First).expect("team 0 container").at;
    s.battery(BatteryState::Carried(Some(0)));
    s.bot(0, 0, home + Vec3::new(3.0, 0.0, 0.0)).carried = Carried::Battery(0);
    s.tuning.unstick.home_no_way_ms = Some(20_000);
    let target = TargetRef::Battery(0);
    let mut rng = Rng::new(1);
    let no_way = |at: Vec3, s: &Scenario| (at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS);
    s.no_way_to = vec![no_way(home, &s)];
    let mut state = State::Bring { via: None };
    let out = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    let State::PutIn { stand: Some(first), .. } = state.clone() else { panic!("a put-in at a stand: {state:?}") };
    assert!(matches!(out.go, Go::To { at, .. } if at == first.feet), "{out:?}");

    // Its search found no way to that very stand (where the drive takes it).
    let searched = crate::v026g::bots::path::off_lip(&s.tactics.world.grid, first.feet).unwrap_or(first.feet);
    s.no_way_to = vec![no_way(searched, &s)];
    step(&mut state, target, &s.cx(0), &mut rng);
    step(&mut state, target, &s.cx(0), &mut rng);
    let State::PutIn { stand: Some(second), passed, .. } = &state else { panic!("another stand: {state:?}") };
    assert_eq!(passed, &vec![first.feet]);
    assert!(second.feet != first.feet);

    s.view.places[0].feet = home + Vec3::new(30.0, 0.0, 0.0);
    s.no_way_to = vec![no_way(home, &s)];
    let mut state = State::Bring { via: None };
    step(&mut state, target, &s.cx(0), &mut rng);
    assert!(matches!(state, State::Stranded(_)), "{state:?}");
}

/// Fix 1 & Fix 8: `take_approach_within` bounds horizontal arrival so a crouched eye is always
/// within `USE_NEAR_M` in 3D (preventing `0.00 m/s` stalls on slopes/ramps/steps), keeps sunk
/// batteries within `0.6 m`, and keeps non-sunk ring stands outside the downward pitch clamp.
#[test]
fn take_approach_within_caps_3d_reach_and_guards_pitch_clamp() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.bot(0, 0, Vec3::new(18.0, 0.0, 20.0));
    let first_pitch = take_pitch_limits(&s.cx(0)).1;
    let at = Vec3::new(20.0, 0.0, 20.0);
    let aim = at + Vec3::new(0.0, BATTERY_AIM_M, 0.0);

    // Flat ground (`below = 0.94 m`): 3D eye-to-aim distance at `within` stays <= USE_NEAR_M - 0.1.
    let flat_me = Vec3::new(18.0, 0.0, 20.0);
    let flat_w = take_approach_within(flat_me, at, at, aim, first_pitch);
    let flat_below = view::still_eye(flat_me, true).y - aim.y;
    let flat_3d = flat_below.hypot(flat_w);
    assert!(flat_3d <= USE_NEAR_M - 0.1 + 1e-4, "flat 3D reach {flat_3d} must stay <= 1.50 m (within={flat_w})");

    // Downward ramp (`below = 1.26 m`, VL Sp(17)): 3D reach stays <= USE_NEAR_M - 0.1 instead of stalling at 1.95 m.
    let ramp_me = Vec3::new(18.0, 0.32, 20.0);
    let ramp_w = take_approach_within(ramp_me, at, at, aim, first_pitch);
    let ramp_below = view::still_eye(ramp_me, true).y - aim.y;
    let ramp_3d = ramp_below.hypot(ramp_w);
    assert!(ramp_below > 1.2 && ramp_3d <= USE_NEAR_M - 0.1 + 1e-4, "ramp 3D reach {ramp_3d} (below={ramp_below}, within={ramp_w})");

    // High step/rim (`below >= USE_NEAR_M - 0.1`): walks directly onto `to` (`within = 0.0`) instead of stalling above.
    let high_me = Vec3::new(19.0, 0.80, 20.0);
    assert_eq!(take_approach_within(high_me, at, at, aim, first_pitch), 0.0);

    // Sunk battery preserves the `<= 0.6 m` cap.
    let sunk_to = Vec3::new(20.0, 0.30, 20.0);
    let sunk_w = take_approach_within(Vec3::new(18.0, 0.30, 20.0), sunk_to, at, aim, first_pitch);
    assert!(sunk_w <= 0.6, "sunk within {sunk_w} must stay <= 0.6 m");

    // Fix 8: non-sunk ring stands stay horizontally outside `dy / tan(first_pitch)` so `Pitch(-1.0)` does not clamp.
    let stands = ring_stands(&s.cx(0), at, aim, false);
    assert!(!stands.is_empty());
    for (stand, _) in stands {
        let dy = (stand.eye().y - aim.y).max(0.0);
        let min_flat = take_flat_m(dy, first_pitch);
        assert!(
            stand.feet.distance_xz(at) >= min_flat + 0.015,
            "ring stand {stand:?} too close horizontally ({:.3} m < {:.3} m)",
            stand.feet.distance_xz(at),
            min_flat + 0.015
        );
    }
}

/// Fix 2: a crossing whose dry `edge` sits vertically above `battery_stand` enters `State::Take`
/// at the upper rim and then descends via `over_goal` with `within(0.0)` and `zone_ok()`,
/// still failing cleanly with `WRONG_FLOOR` if stuck above an un-droppable cliff for `WRONG_FLOOR_MS`.
#[test]
fn crossing_take_over_battery_floor_descends_with_zone_ok_and_guards_wrong_floor() {
    use mapdata::{RayTree, Triangle, WalkGrid, WalkerBehaviour, World};
    let tri = |a, b, c| Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope };
    // Lower floor at y = 0 (x 0..40, z 0..40) and upper ledge at y = 3.0 (x 16..24, z 16..24).
    let mut tris = vec![
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 40.0)),
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 40.0), Vec3::new(0.0, 0.0, 40.0)),
        tri(Vec3::new(16.0, 3.0, 16.0), Vec3::new(24.0, 3.0, 16.0), Vec3::new(24.0, 3.0, 24.0)),
        tri(Vec3::new(16.0, 3.0, 16.0), Vec3::new(24.0, 3.0, 24.0), Vec3::new(16.0, 3.0, 24.0)),
    ];
    let _ = &mut tris;
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 40.0, 40.0], 0.25, mapdata::Body::default());
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let mut map = s.tactics.world.map.clone();
    map.zones.push(Zone {
        kind: ZoneKind::Damage,
        name: "pit_fire".into(),
        team: -1,
        position: Vec3::new(20.0, 0.0, 20.0),
        protection: None,
        damage_type: "fire".into(),
        damage: Some(mapdata::Damage {
            max_hit: 0.01,
            interval_ms: 1000,
            parts: 2,
            ..mapdata::Damage::default()
        }),
        shapes: vec![Shape {
            kind: ShapeKind::Sphere,
            center: Vec3::new(20.0, 0.5, 20.0),
            rotation: Rotation::IDENTITY,
            half: Vec3::new(2.0, 1.5, 2.0),
        }],
    });
    let world = std::sync::Arc::new(World::assemble(map, grid.into(), RayTree::build(&tris).into()));
    s.tactics = Tactics::new(world, 1.0);
    let at = Vec3::new(20.0, 0.0, 20.0);
    let edge = Vec3::new(20.0, 3.0, 20.0);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, edge);
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = State::Take {
        tries: 0,
        last_use: 0,
        stand: None,
        since: s.view.clock,
        arrived: None,
        tried: Vec::new(),
        from: None,
        backing: None,
        crossing: Some(edge),
        over_since: None,
        first: FirstPress::Stands { pressed: false },
        wait_since: None,
    };
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    assert!(intent.zone_ok, "crossing descent must keep zone_ok: {intent:?}");
    assert_eq!(intent.pace, Pace::Run, "crossing descent must use zone_pace: {intent:?}");
    assert!(
        matches!(intent.go, Go::To { at: to, within_m } if to.distance_xz(at) < 0.01 && (to.y - at.y).abs() < 0.01 && within_m == 0.0),
        "must walk down to battery_stand with within(0.0), got {intent:?}"
    );
    // Hovering above an un-droppable cliff for `WRONG_FLOOR_MS` still fails cleanly with `WRONG_FLOOR`.
    s.view.clock += WRONG_FLOOR_MS;
    assert_eq!(step(&mut state, target, &s.cx(0), &mut rng), Step::Failed(WRONG_FLOOR));
}

/// Fix 4: `START_HEALTH = 0.70` refuses a bot starting a routed crossing outside `State::Take`,
/// but does NOT evict a bot already committed in `State::Take` inside the zone (still aborting
/// if remaining reserve drops below `zone_give_up_left`).
#[test]
fn start_health_gate_does_not_evict_bot_already_committed_in_state_take() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let mut s = with_hurting(26.0, 0.005);
    s.battery(BatteryState::Free(at));
    let crossing = s.cx(0).crossing(at).expect("routed crossing");
    assert!(crossing.routed);

    // Outside `State::Take` below `START_HEALTH`: refused.
    s.bot(0, 0, Vec3::new(24.0, 0.0, 32.0)).health = START_HEALTH - 0.05;
    s.in_take = None;
    assert_eq!(s.cx(0).take_block(at), Some(ZONE_HURTS_TOO_MUCH));

    // Committed inside `State::Take` standing in the zone at `0.65 < START_HEALTH`: NOT evicted.
    s.in_take = Some(TargetRef::Battery(0));
    assert_eq!(s.cx(0).take_block(at), None, "committed State::Take must not be evicted by START_HEALTH");

    // Still aborts once reserve drops below `zone_give_up_left + remaining`.
    s.bot(0, 0, Vec3::new(24.0, 0.0, 32.0)).health = s.cx(0).zone_give_up_left();
    assert_eq!(s.cx(0).take_block(at), Some(ZONE_HURTS_TOO_MUCH));
}

/// Fix 5: a chipped-health bot failing `crossing_bears` in `State::Fetch` returns
/// `ZONE_HURTS_TOO_MUCH` (marked as `personal_failure`) instead of `"no way to it"`.
#[test]
fn chipped_health_crossing_bears_failure_returns_personal_failure() {
    let at = Vec3::new(25.0, 0.0, 32.0);
    let mut s = with_hurting(4.0, 0.01);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0)).health = 0.3;
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut rng = Rng::new(1);
    let mut state = State::fetch();
    assert_eq!(
        step(&mut state, target, &s.cx(0), &mut rng),
        Step::Failed(ZONE_HURTS_TOO_MUCH)
    );
    assert!(personal_failure(ZONE_HURTS_TOO_MUCH));
    assert!(!personal_failure("no way to it"));
    assert!(!personal_failure(NO_STAND_LEFT));
}

/// Fix 6: when a battery sits on a raised prop top whose jump landing is shut (`DeadLinks` /
/// `no_way_to`), `Ctx::stand_to_take` falls back to a reachable ground stand within client
/// battery reach (`1.86 m <= BATTERY_USE_REACH_M`), `no_way_near` does not falsely block the
/// lower floor, and `take()` clears `use_from` and presses `USE`.
#[test]
fn elevated_prop_top_shut_falls_back_to_ground_stand_and_presses_use() {
    use mapdata::{RayTree, Triangle, WalkGrid, WalkerBehaviour, World};
    let tri = |a, b, c| Triangle { v: [a, b, c], walker: WalkerBehaviour::BySlope };
    // Ground floor at y = 0 (x 0..40, z 0..40) and wide elevated cabinet top at y = 0.80
    // (x 20..24, z 17..23) with all 4 vertical walls so ground floors only lie outside x < 20.
    let tris = vec![
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 40.0)),
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 40.0), Vec3::new(0.0, 0.0, 40.0)),
        // Cabinet top (both windings so upward rays through the underside are blocked too).
        tri(Vec3::new(20.0, 0.80, 17.0), Vec3::new(24.0, 0.80, 17.0), Vec3::new(24.0, 0.80, 23.0)),
        tri(Vec3::new(20.0, 0.80, 17.0), Vec3::new(24.0, 0.80, 23.0), Vec3::new(20.0, 0.80, 23.0)),
        tri(Vec3::new(20.0, 0.80, 17.0), Vec3::new(24.0, 0.80, 23.0), Vec3::new(24.0, 0.80, 17.0)),
        tri(Vec3::new(20.0, 0.80, 17.0), Vec3::new(20.0, 0.80, 23.0), Vec3::new(24.0, 0.80, 23.0)),
        // West vertical wall at x = 20.
        tri(Vec3::new(20.0, 0.0, 17.0), Vec3::new(20.0, 0.0, 23.0), Vec3::new(20.0, 0.80, 23.0)),
        tri(Vec3::new(20.0, 0.0, 17.0), Vec3::new(20.0, 0.80, 23.0), Vec3::new(20.0, 0.80, 17.0)),
        // East, south, north walls so inside the cabinet has no walkable ground stand.
        tri(Vec3::new(24.0, 0.0, 17.0), Vec3::new(24.0, 0.0, 23.0), Vec3::new(24.0, 0.80, 23.0)),
        tri(Vec3::new(24.0, 0.0, 17.0), Vec3::new(24.0, 0.80, 23.0), Vec3::new(24.0, 0.80, 17.0)),
        tri(Vec3::new(20.0, 0.0, 17.0), Vec3::new(24.0, 0.0, 17.0), Vec3::new(24.0, 0.80, 17.0)),
        tri(Vec3::new(20.0, 0.0, 17.0), Vec3::new(24.0, 0.80, 17.0), Vec3::new(20.0, 0.80, 17.0)),
        tri(Vec3::new(20.0, 0.0, 23.0), Vec3::new(24.0, 0.0, 23.0), Vec3::new(24.0, 0.80, 23.0)),
        tri(Vec3::new(20.0, 0.0, 23.0), Vec3::new(24.0, 0.80, 23.0), Vec3::new(20.0, 0.80, 23.0)),
    ];
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 40.0, 40.0], 0.25, mapdata::Body::default());
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    let world = std::sync::Arc::new(World::assemble(
        s.tactics.world.map.clone(),
        grid.into(),
        RayTree::build(&tris).into(),
    ));
    s.tactics = Tactics::new(world, 1.0);
    // Battery on cabinet top, ~1.84 m horizontally from the nearest walkable ground cell outside x = 20
    // (body radius 0.38 -> nearest ground cell x ~ 19.625, dx ~ 1.84 m -> d_cr_eye ~ 1.85 m, in (1.80, 1.89]).
    let at = Vec3::new(21.46, 0.89, 20.0);
    s.battery(BatteryState::Free(at));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 20.0));

    // While cabinet top is unblocked, primary stand is `at`.
    assert_eq!(s.cx(0).stand_to_take(at), Some(at));

    // Shut the cabinet top via a dead jump landing AND a `no_way_to` proof on `at`.
    s.shut_landings.push(crate::v026g::bots::stuck::Shut {
        kind: crate::v026g::bots::stuck::ShutKind::Jump,
        landing: Vec3::new(21.46, 0.80, 20.0),
        lasts: crate::v026g::bots::stuck::Lasts::Match,
    });
    s.no_way_to.push((at, s.view.clock + crate::v026g::bots::search::NO_WAY_KEEP_MS));

    let alt = s.cx(0).stand_to_take(at).expect("ground fallback stand");
    assert!(alt.y < 0.1, "fallback must be on ground floor, got {alt:?}");
    let eye_d = (at - view::still_eye(alt, true)).length();
    assert!(
        eye_d > crate::v026g::bots::tactics::USE_REACH_M
            && eye_d <= crate::v026g::bots::tactics::BATTERY_USE_REACH_M,
        "ground stand eye dist {eye_d:.3} m should sit in (1.80, 1.89] (alt={alt:?})"
    );
    assert_eq!(s.cx(0).take_block(at), None, "fallback stand must be takeable (not blocked by prop-top no_way_to)");

    // Standing crouched at the ground stand aimed at the battery clears `use_from` and fires `USE`.
    let aim = at + Vec3::new(0.0, BATTERY_AIM_M, 0.0);
    let eye = view::still_eye(alt, true);
    let d = aim - eye;
    let bot = s.bot(0, 0, alt);
    bot.keys = key::CROUCH;
    bot.yaw = crate::v026g::bots::kin::yaw_of([d.x, d.z]);
    bot.pitch = d.y.atan2(d.x.hypot(d.z));
    let target = TargetRef::Battery(0);
    s.current = Some((PlayKind::Collect, target, s.view.clock));
    let mut state = State::Take {
        tries: 0,
        last_use: 0,
        stand: None,
        since: s.view.clock,
        arrived: None,
        tried: Vec::new(),
        from: None,
        backing: None,
        crossing: None,
        over_since: None,
        first: FirstPress::Stands { pressed: false },
        wait_since: None,
    };
    let mut rng = Rng::new(1);
    let intent = intent_of(step(&mut state, target, &s.cx(0), &mut rng));
    // [take.press_on_meet] The drive presses there while the view ray meets the box, and the take with its view settled.
    assert!(
        matches!(intent.go, Go::Stay) && intent.use_on_meet == Some(UseOn::Battery(at)) && intent.press & key::USE != 0,
        "USE must fire from the 1.85 m ground fallback stand, got {intent:?}"
    );
    let me = s.cx(0).me.clone();
    assert_eq!(
        view_ray_meets_at(&s.cx(0).tactics.world.sight, me.feet, me.eye(), me.yaw, me.pitch, at, s.tactics.use_ray_m),
        RayMeets::Meets,
        "its view ray meets the box from there"
    );
}
