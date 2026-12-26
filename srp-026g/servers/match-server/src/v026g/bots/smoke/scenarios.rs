use std::sync::Arc;

use mapdata::{RayTree, World};

use super::*;
use super::plan::{
    STEAL_SMOKE_OFFSET_M, last_assault_fast_probes, smoke_best_cover, smoke_between, smoke_mid_line, smoke_near_shooter,
};
use crate::v026g::bots::aimpoint::{self, PartsLook, Sight};
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::know::{LookOutcome, Miss};
use crate::v026g::bots::rng::Rng;
use crate::v026g::bots::sense::{self, RayBudget};
use crate::v026g::bots::tuning::{Parts, SenseTuning, SmokeTuning, Tuning};
use crate::v026g::bots::view::{MatchView, PlaceView};

fn body(place: Place, team: u8, feet: Vec3) -> PlaceView {
    PlaceView {
        place,
        side: Side::of_byte(team),
        part: crate::v026g::bots::side::Part::Whole,
        bot: place == 0,
        present: true,
        alive: true,
        feet,
        yaw: 0.0,
        pitch: 0.0,
        velocity: [0.0, 0.0],
        keys: 0,
        health: 1.0,
        spawned: 0,
        kills: 0,
        deaths: 0,
        streak: 0,
        carried: Carried::Nothing,
        seen_at: 0,
        late_ms: 0,
        known_at: 0,
        quiet_steps: 0.0,
        capsule_crouched: false,
        seat_height_m: None,
        fix_feet: None,
        colliding_with_player: false,
        by_night: Default::default(),
    },
    by_night: Default::default(),
}

/// The bot at `me` facing +z, an enemy at `him`, the clouds centred at `clouds` (all poured at 0), at `clock`.
fn view(me: Vec3, him: Vec3, clouds: &[Vec3], clock: u32) -> MatchView {
    MatchView {
        smoke: Clouds::new(
            clouds
                .iter()
                .map(|&centre| Cloud {
                    by: 1,
                    side: Side::SECOND,
                    placed: Placed::Arc,
                    centre,
                    thrown: MatchMs(0),
                    pours: MatchMs(0),
                    shape: SmokeGrenade::RDG_M.cloud,
                })
                .collect(),
        ),
        ..MatchView::for_test(clock, vec![body(0, 0, me), body(1, 1, him)])
    }
}

/// What a think's look at the enemy came to (the sight refresh on), and whether the aim's look found a part.
fn looks(view: &MatchView) -> (LookOutcome, bool) {
    let smoke = SmokeTuning::default();
    let veil = view.smoke.veil(view.clock, &smoke);
    let sense = SenseTuning::default();
    let me = &view.places[0];
    let (_, looks) = sense::sense_looks_through(
        &sense::LookFrom { me, view, sight: &RayTree::build(&[]), veil, tuning: &sense },
        &Tuning::all_off().cheats,
        &[1],
        &mut RayBudget::new(10),
        &mut Rng::new(1),
    );
    let world = Arc::new(World {
        map: mapdata::MapData::default(),
        grid: Arc::new(mapdata::WalkGrid::build(&[], [0.0, 0.0, 1.0, 1.0], 0.25, mapdata::Body::default())),
        sight: Arc::new(RayTree::build(&[])),
    });
    let look = Sight::default().update(me, Some(1), view, &world, &smoke, view.clock).unwrap();
    assert_ne!(look.look, PartsLook::Hidden, "{look:?}");
    (looks[0].1, look.look == PartsLook::Shows)
}

const SEEN: (LookOutcome, bool) = (LookOutcome::Seen, true);
const SMOKED: (LookOutcome, bool) = (LookOutcome::Failed(Miss::Smoke), false);

#[test]
fn over_its_life_a_cloud_between_hides_him_from_both_looks_and_he_is_seen_again_as_it_thins() {
    let (me, him) = (Vec3::ZERO, Vec3::new(0.0, 0.0, 30.0));
    // Across the line, 4 m to its side: the line runs 13.9 m through it at the full 8 m radius.
    let cloud = [Vec3::new(4.0, 0.0, 15.0)];
    assert_eq!(looks(&view(me, him, &cloud, 500)), SEEN, "forming: not dense yet");
    let formed = Forming::of(&SmokeTuning::default()).ms(&SmokeGrenade::RDG_M.cloud);
    assert_eq!(looks(&view(me, him, &cloud, formed - 50)), SEEN, "still forming");
    assert_eq!(looks(&view(me, him, &cloud, formed)), SMOKED);
    assert_eq!(looks(&view(me, him, &cloud, 17_000)), SMOKED);
    // Thinning: the radius is 5.6 m at 20 s, still over the line; 3.8 m at 22 s, off it.
    assert_eq!(looks(&view(me, him, &cloud, 20_000)), SMOKED);
    assert_eq!(looks(&view(me, him, &cloud, 22_000)), SEEN);
    assert_eq!(looks(&view(me, him, &cloud, 26_000)), SEEN, "gone");
}

#[test]
fn its_edge_and_its_top_are_where_the_hiding_ends() {
    let (me, him) = (Vec3::ZERO, Vec3::new(0.0, 0.0, 30.0));
    // Every part's line passes within 7.6 m of a cloud 7.5 m aside (2.5 m or more inside it): hidden. One
    // 8.5 m aside is outside the 8 m radius (its 2.5 m rim is thin and seen through): seen.
    assert_eq!(looks(&view(me, him, &[Vec3::new(7.5, 0.0, 15.0)], 5_000)), SMOKED);
    assert_eq!(looks(&view(me, him, &[Vec3::new(8.5, 0.0, 15.0)], 5_000)), SEEN);
    // From one roof 8 m up to another over a cloud on the ground between: the line is over its 5 m top.
    let (high_me, high_him) = (Vec3::new(0.0, 8.0, 0.0), Vec3::new(0.0, 8.0, 30.0));
    assert_eq!(looks(&view(high_me, high_him, &[Vec3::new(0.0, 0.0, 15.0)], 5_000)), SEEN);
    // A cloud on the same roof between them hides him again.
    assert_eq!(looks(&view(high_me, high_him, &[Vec3::new(0.0, 8.0, 15.0)], 5_000)), SMOKED);
    // Two clouds whose rims each hold under 2 m of the line add up past it.
    let tuning = SmokeTuning::default();
    let chest = Vec3::new(0.0, 1.4, 30.0);
    let rims = [Vec3::new(7.95, 0.0, 10.0), Vec3::new(-7.95, 0.0, 20.0)];
    let one = view(me, him, &rims[..1], 5_000);
    assert!(!one.smoke.covers(5_000, &tuning, one.places[0].eye(), chest));
    let both = view(me, him, &rims, 5_000);
    assert!(both.smoke.covers(5_000, &tuning, both.places[0].eye(), chest));
}

#[test]
fn from_inside_a_cloud_the_near_are_seen_and_the_far_are_not() {
    // The thrower in his own cloud (40 % of human smokes rest within 8 m of the thrower).
    let me = Vec3::new(0.0, 0.0, 0.0);
    let cloud = [Vec3::new(0.0, 0.0, 0.0)];
    // 1.5 m off, inside it too: the line runs 1.5 m through smoke, under the 2 m it takes to hide.
    assert_eq!(looks(&view(me, Vec3::new(0.0, 0.0, 1.5), &cloud, 5_000)), SEEN);
    // 20 m off, outside: 8 m of smoke from the eye to the edge.
    assert_eq!(looks(&view(me, Vec3::new(0.0, 0.0, 20.0), &cloud, 5_000)), SMOKED);
}

#[test]
fn a_cloud_hides_bodies_on_a_slope_below_its_floor_and_not_a_floor_under_it() {
    let cloud = [Vec3::new(0.0, 0.0, 15.0)];
    // Both 1.2 m down a slope from the rest point's floor: legs and all within the cloud's 1.3 m under it.
    let (low_me, low_him) = (Vec3::new(0.0, -1.2, 0.0), Vec3::new(0.0, -1.2, 30.0));
    assert_eq!(looks(&view(low_me, low_him, &cloud, 5_000)), SMOKED);
    // A floor 4 m under it (a cloud on a balcony): the lines pass under its base.
    let (under_me, under_him) = (Vec3::new(0.0, -4.0, 0.0), Vec3::new(0.0, -4.0, 30.0));
    assert_eq!(looks(&view(under_me, under_him, &cloud, 5_000)), SEEN);
}

#[test]
fn a_grenade_that_stopped_on_a_wall_makes_its_cloud_on_the_floor_under_it() {
    // A floor at 0 and a wall at z = 12; the arc's rest is on the wall 2.5 m up.
    let (a, b) = (Vec3::new(-50.0, 0.0, -50.0), Vec3::new(50.0, 0.0, -50.0));
    let (c, d) = (Vec3::new(50.0, 0.0, 50.0), Vec3::new(-50.0, 0.0, 50.0));
    let (w0, w1) = (Vec3::new(-10.0, 0.0, 12.0), Vec3::new(10.0, 0.0, 12.0));
    let (w2, w3) = (Vec3::new(10.0, 4.0, 12.0), Vec3::new(-10.0, 4.0, 12.0));
    let mesh = RayTree::from_corners([[a, b, c], [a, c, d], [w0, w1, w2], [w0, w2, w3]]);
    let throw = SmokeThrow {
        by: 1,
        side: Side::SECOND,
        press: MatchMs(0),
        keys: 0,
        release: None,
        grenade: SmokeGrenade::RDG_M,
    };
    let floor = |rest: Vec3| {
        let from = rest + Vec3::new(0.0, 0.2, 0.0);
        mesh.ray_cast(from, Vec3::new(0.0, -1.0, 0.0), FLOOR_BELOW_M).map(|t| from.y - t)
    };
    let cloud = throw.cloud_at(Vec3::new(0.0, 2.5, 11.95), floor);
    assert!(cloud.centre.y.abs() < 1e-3, "{:?}", cloud.centre);
    // Its base on the floor hides a man's shins behind it from a crouched eye (1.0 m): from the rest's height
    // (its base 1.2 m up) the line ran under it.
    let at = MatchMs(cloud.pours.0 + 5_000);
    let clouds = Clouds::new(vec![cloud]);
    let tuning = SmokeTuning::default();
    let eye = Vec3::new(0.0, 1.0, 0.0);
    assert!(clouds.covers(at.0, &tuning, eye, Vec3::new(0.0, 0.3, 20.0)), "shins");
    let up = Clouds::new(vec![throw.cloud_at(Vec3::new(0.0, 2.5, 11.95), |_| None)]);
    assert!(!up.covers(at.0, &tuning, eye, Vec3::new(0.0, 0.3, 20.0)), "the rest's height leaves the shins");
    // No floor under it within reach: the rest itself.
    assert_eq!(throw.cloud_at(Vec3::new(0.0, 2.5, 11.95), |_| None).centre.y, 2.5);
}

/// A floor at 0, 200 m a side.
fn flat() -> RayTree {
    let (a, b) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0));
    let (c, d) = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
    RayTree::from_corners([[a, b, c], [a, c, d]])
}

#[test]
fn a_smoke_between_goes_as_near_the_threat_as_the_throw_reaches_and_covers_the_line() {
    let mesh = flat();
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let tuning = SmokeTuning::default();
    let thin = tuning.thin_m.get();
    // A holder 50 m out, a crossing 15 m to the thrower's side: the line runs from 50 m to 15 m out.
    let (threat, crossing) = (Vec3::new(0.0, 1.6, 50.0), Vec3::new(10.0, 0.0, 15.0));
    let plan = smoke_between(&reach, threat, crossing, thin, SmokeUse::CrossLane).unwrap();
    let out = plan.at.distance_xz(reach.thrower.feet);
    // The RDG-M's flat throw lands about 30 m out at most: the point is the line's nearest-the-holder reachable one.
    assert!((20.0..32.0).contains(&out), "{plan:?} at {out} m");
    assert!(plan.covers_m > thin + PLAN_MARGIN_M && plan.at.y.abs() < 1e-3, "{plan:?}");
    // The cloud there hides the crossing from him.
    let cloud = Cloud {
        by: 0,
        side: Side::FIRST,
        placed: Placed::Arc,
        centre: plan.at,
        thrown: MatchMs(0),
        pours: MatchMs(0),
        shape: SmokeGrenade::RDG_M.cloud,
    };
    assert!(Clouds::new(vec![cloud]).covers(5_000, &tuning, threat, crossing + Vec3::new(0.0, 1.3, 0.0)));
    // Nearer, the first point of the line (by the holder) is in reach: on it.
    let near = smoke_between(&reach, Vec3::new(0.0, 1.6, 20.0), crossing, thin, SmokeUse::AntiSniper).unwrap();
    // (Where its arc rests: the contact and the roll after it.)
    assert!(near.at.distance_xz(Vec3::new(0.0, 0.0, 20.0)) < 4.0, "{near:?}");
    // A line wholly out of reach: none.
    let far = (Vec3::new(0.0, 1.6, 90.0), Vec3::new(10.0, 0.0, 70.0));
    assert_eq!(smoke_between(&reach, far.0, far.1, thin, SmokeUse::CrossLane), None);
}

#[test]
fn a_mid_line_smoke_leaves_a_near_shooter_outside_its_cloud_and_hides_the_crossings_stretch() {
    let mesh = flat();
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let thin = SmokeTuning::default().thin_m.get();
    let rule = crate::v026g::bots::tuning::MidLine::default();
    // A holder 25 m out (within the throw's reach), the thrower's route crossing his lane 5 m out and running on east.
    let threat = Vec3::new(0.0, 1.6, 25.0);
    let crossing = Vec3::new(0.0, 0.0, 5.0);
    let stretch: Vec<Vec3> = (0..=12).map(|d| Vec3::new(d as f32, 1.3, 5.0)).collect();
    // The first-point rule puts it on his feet.
    let first = smoke_between(&reach, threat, crossing, thin, SmokeUse::CrossLane).unwrap();
    let first_landing = Landing::of(&reach, &first, &stretch, thin);
    assert!(first_landing.on_shooter, "{first:?} {first_landing:?}");
    // Mid-line: he is outside the cloud by the rule's margin, and it hides at least as much of the stretch.
    let mid = smoke_mid_line(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, rule).unwrap();
    let mid_landing = Landing::of(&reach, &mid, &stretch, thin);
    assert!(!mid_landing.on_shooter, "{mid:?} {mid_landing:?}");
    assert!(mid.at.distance_xz(threat) >= SmokeGrenade::RDG_M.cloud.radius_m + rule.shooter_clear_m.get(), "{mid:?}");
    assert!(mid_landing.hidden >= first_landing.hidden && mid_landing.hidden > 0, "{mid_landing:?} vs {first_landing:?}");
    // It covers the line, and a step aside along his cover (3 m east or west) still does not see the crossing.
    assert!(mid.covers_m > thin + PLAN_MARGIN_M, "{mid:?}");
    let cloud = Cloud {
        by: 0,
        side: Side::FIRST,
        placed: Placed::Arc,
        centre: mid.at,
        thrown: MatchMs(0),
        pours: MatchMs(0),
        shape: SmokeGrenade::RDG_M.cloud,
    };
    let clouds = Clouds::new(vec![cloud]);
    let tuning = SmokeTuning::default();
    for side in [-3.0, 0.0, 3.0] {
        let eye = threat + Vec3::new(side, 0.0, 0.0);
        assert!(clouds.covers(5_000, &tuning, eye, crossing + Vec3::new(0.0, 1.3, 0.0)), "from {side}: {mid:?}");
    }
    // A line wholly out of reach: none, as the first-point rule.
    let far = (Vec3::new(0.0, 1.6, 90.0), Vec3::new(10.0, 0.0, 70.0));
    assert_eq!(smoke_mid_line(&reach, far.0, far.1, &[], thin, SmokeUse::CrossLane, rule), None);
    // Near the shooter: a few metres in front of him, never on his feet, and it still covers the line.
    let near_rule = crate::v026g::bots::tuning::NearShooter::default();
    let near = smoke_near_shooter(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, near_rule).unwrap();
    let off = near.at.distance_xz(threat);
    assert!((near_rule.min_m.get()..=near_rule.max_m.get() + 2.0).contains(&off), "{near:?} at {off} m");
    assert!(near.covers_m > thin + PLAN_MARGIN_M, "{near:?}");
    // The dispatcher picks each rule.
    use crate::v026g::bots::tuning::AimPoint;
    assert_eq!(smoke_aimed(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, None), Some(first));
    assert_eq!(smoke_aimed(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, Some(AimPoint::MidLine(rule))), Some(mid));
    assert_eq!(
        smoke_aimed(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, Some(AimPoint::NearShooter(near_rule))),
        Some(near)
    );
}

#[test]
fn a_raised_shooters_line_passes_over_a_ground_cloud_in_front_of_him_and_best_cover_takes_one_that_covers_it() {
    // Ground at 0 and a roof at 12 m over z 21..30: the holder stands on the roof's edge, the crossing is on the ground.
    let (a, b) = (Vec3::new(-100.0, 0.0, -100.0), Vec3::new(100.0, 0.0, -100.0));
    let (c, d) = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(-100.0, 0.0, 100.0));
    let (e, f) = (Vec3::new(-10.0, 12.0, 21.0), Vec3::new(10.0, 12.0, 21.0));
    let (g, h) = (Vec3::new(10.0, 12.0, 30.0), Vec3::new(-10.0, 12.0, 30.0));
    let mesh = RayTree::from_corners([[a, b, c], [a, c, d], [e, f, g], [e, g, h]]);
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let thin = SmokeTuning::default().thin_m.get();
    let threat = Vec3::new(0.0, 13.6, 22.0);
    let crossing = Vec3::new(0.0, 0.0, 5.0);
    let chest = crossing + Vec3::new(0.0, 1.3, 0.0);
    let stretch: Vec<Vec3> = (0..=12).map(|d| Vec3::new(d as f32, 1.3, 5.0)).collect();
    assert_eq!(Height::of(threat, chest), Height::Above);
    // A cloud on the ground 6 m in front of him (under his line) puts no smoke on it to speak of.
    let under = Vec3::new(0.0, 0.0, 16.0);
    assert!(reach.smoke_on_line(under, threat, chest) <= thin + PLAN_MARGIN_M, "{}", reach.smoke_on_line(under, threat, chest));
    // Best cover: a landing whose cloud covers the line, and it hides at least as much of the stretch as the other rules.
    let best = smoke_best_cover(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, crate::v026g::bots::tuning::BestCover::default())
        .expect("a covering landing");
    assert!(best.covers_m > thin + PLAN_MARGIN_M, "{best:?}");
    assert_eq!(best.placed_by.name(), "best_cover");
    let best_hidden = Landing::of(&reach, &best, &stretch, thin).hidden;
    let near = smoke_near_shooter(&reach, threat, crossing, &stretch, thin, SmokeUse::CrossLane, crate::v026g::bots::tuning::NearShooter::default());
    for plan in [smoke_between(&reach, threat, crossing, thin, SmokeUse::CrossLane), near].into_iter().flatten() {
        // Every rule only takes landings that cover the line in 3D.
        assert!(plan.covers_m > thin + PLAN_MARGIN_M, "{plan:?}");
        assert!(best_hidden >= Landing::of(&reach, &plan, &stretch, thin).hidden, "{best:?} vs {plan:?}");
    }
}

#[test]
fn a_shooter_spot_smoke_rests_on_him_within_reach_and_not_beyond() {
    let mesh = flat();
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let rule = crate::v026g::bots::tuning::ShooterSpot::default();
    let crossing = Vec3::new(0.0, 0.0, 5.0);
    let near = Vec3::new(0.0, 1.6, 20.0);
    let plan = smoke_on_shooter(&reach, near, crossing, SmokeUse::CrossLane, rule).expect("in reach");
    assert!(plan.at.distance_xz(near) <= rule.rest_within_m.get(), "{plan:?}");
    assert_eq!(plan.placed_by.name(), "shooter_spot");
    // His eye is inside the cloud.
    let cloud = Cloud { by: 0, side: Side::FIRST, placed: Placed::Arc, centre: plan.at, thrown: MatchMs(0), pours: MatchMs(0), shape: SmokeGrenade::RDG_M.cloud };
    assert!(cloud.holds(near, MatchMs(5_000)), "{plan:?}");
    // Beyond the throw's reach: none.
    assert_eq!(smoke_on_shooter(&reach, Vec3::new(0.0, 1.6, 80.0), crossing, SmokeUse::CrossLane, rule), None);
}

#[test]
fn a_smoke_on_a_spot_lands_on_its_floor_when_the_throw_reaches_it() {
    let mesh = flat();
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let toward = Vec3::new(0.0, 1.6, 0.0);
    let plan = smoke_on(&reach, Vec3::new(5.0, 1.6, 22.0), toward, SmokeUse::Breach).unwrap();
    // Where its arc rests on the floor: the contact and the roll after it.
    assert!(plan.at.distance_xz(Vec3::new(5.0, 0.0, 22.0)) < 4.0 && plan.at.y.abs() < 1e-3, "{plan:?}");
    assert!(plan.covers_m > 2.0, "{plan:?}");
    assert_eq!(smoke_on(&reach, Vec3::new(5.0, 1.6, 45.0), toward, SmokeUse::Breach), None);
}

#[test]
fn smoke_on_rejects_indoor_wall_bounce_and_vertical_miss() {
    // Flat floor plus a tall wall at z = 3 m right in front of the thrower: the arc bounces back near feet.
    let floor = [
        [Vec3::new(-40.0, 0.0, -10.0), Vec3::new(40.0, 0.0, -10.0), Vec3::new(40.0, 0.0, 60.0)],
        [Vec3::new(-40.0, 0.0, -10.0), Vec3::new(40.0, 0.0, 60.0), Vec3::new(-40.0, 0.0, 60.0)],
    ];
    let wall = [
        [Vec3::new(-20.0, 0.0, 3.0), Vec3::new(20.0, 0.0, 3.0), Vec3::new(20.0, 10.0, 3.0)],
        [Vec3::new(-20.0, 0.0, 3.0), Vec3::new(20.0, 10.0, 3.0), Vec3::new(-20.0, 10.0, 3.0)],
    ];
    let mesh = RayTree::from_corners([floor[0], floor[1], wall[0], wall[1]]);
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: Vec3::ZERO,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let spot_behind_wall = Vec3::new(0.0, 1.6, 20.0);
    // Raw aim hits the wall and bounces back near the thrower, so smoke_on must reject it.
    assert!(reach.aim(Vec3::new(0.0, 0.0, 20.0)).is_some());
    assert_eq!(
        smoke_on(&reach, spot_behind_wall, Vec3::new(0.0, 1.6, 0.0), SmokeUse::Breach),
        None,
        "wall bounce back near thrower must be rejected"
    );

    // Spot high above the floor (> cloud.height_m = 5.0 m): vertical overlap fails.
    let flat_mesh = flat();
    let open_reach = Reach { mesh: &flat_mesh, ..reach };
    assert_eq!(
        smoke_on(&open_reach, Vec3::new(0.0, 6.5, 18.0), Vec3::new(0.0, 1.6, 0.0), SmokeUse::ObjectiveActor),
        None,
        "spot above cloud vertical bounds must be rejected"
    );
}

/// The cost of a sight query (`aimpoint::look_parts` through the veil) with 0, 1 and 4 live clouds off the
/// line (the usual case: smoke elsewhere on the map), and one across it (no ray cast for a hidden part).
/// `cargo test -p match-server --release smoke_sight_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn smoke_sight_cost() {
    let (me, him) = (Vec3::ZERO, Vec3::new(0.0, 0.0, 30.0));
    let sight = RayTree::build(&[]);
    let tuning = SmokeTuning::default();
    let elsewhere = [
        Vec3::new(40.0, 0.0, 15.0),
        Vec3::new(-40.0, 0.0, 15.0),
        Vec3::new(40.0, 0.0, 60.0),
        Vec3::new(-40.0, 0.0, -30.0),
    ];
    let cases: [(&str, Vec<Vec3>); 4] = [
        ("0 clouds", vec![]),
        ("1 cloud off the line", elsewhere[..1].to_vec()),
        ("4 clouds off the line", elsewhere.to_vec()),
        ("1 cloud across the line", vec![Vec3::new(0.0, 0.0, 15.0)]),
    ];
    const N: u32 = 200_000;
    for (name, clouds) in cases {
        let v = view(me, him, &clouds, 5_000);
        let veil = v.smoke.veil(v.clock, &tuning);
        let eye = v.places[0].eye();
        let start = std::time::Instant::now();
        let mut shown = 0u32;
        for _ in 0..N {
            let look = aimpoint::look_parts(Parts::All, eye, &v.places[1], &sight, veil, || true);
            shown += u32::from(look == PartsLook::Shows);
        }
        let ns = start.elapsed().as_nanos() as f64 / f64::from(N);
        println!("smoke_sight_cost: {name}: {ns:.0} ns a look ({shown} of {N} shown)");
    }
}

/// The cost of what a bot knows of clouds at a think (`smoke.react_watch` on): the update (a ray on the map for
/// each cloud not yet known, in view; none once known) and the edge to watch, with 1 and 4 live clouds. Two
/// rows each: every cloud new (the worst, a ray each) and every cloud known (a later think).
/// `cargo test -p match-server --release known_clouds_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn known_clouds_cost() {
    let sight = RayTree::build(&[]);
    let t = SmokeTuning::default();
    let who = Watcher {
        me: 5,
        side: Side::FIRST,
        eye: Vec3::new(0.0, 1.6, 0.0),
    };
    let at = [
        Vec3::new(0.0, 0.0, 30.0),
        Vec3::new(20.0, 0.0, 30.0),
        Vec3::new(-20.0, 0.0, 30.0),
        Vec3::new(0.0, 0.0, 60.0),
    ];
    const N: u32 = 200_000;
    for count in [1, 4] {
        let v = view(Vec3::ZERO, Vec3::new(0.0, 0.0, 90.0), &at[..count], 5_000);
        let veil = v.smoke.veil(v.clock, &t);
        for fresh in [true, false] {
            let mut known = KnownClouds::default();
            let start = std::time::Instant::now();
            let mut watches = 0u32;
            for i in 0..N {
                if fresh || i == 0 {
                    known = KnownClouds::default();
                }
                known.update(who, &v.smoke, veil, v.clock, &t, |middle| {
                    crate::v026g::bots::rays::visible(&sight, who.eye, middle)
                });
                watches += u32::from(known.edge_to_watch(who, Vec3::ZERO, &v.smoke, v.clock + i * 10, &t).is_some());
            }
            let ns = start.elapsed().as_nanos() as f64 / f64::from(N);
            let row = if fresh { "all new" } else { "all known" };
            println!("known_clouds_cost: {count} clouds, {row}: {ns:.0} ns a think ({watches} watches)");
        }
    }
}

/// A plan counts every cloud live or forming, of either team, and its own team's in the air, each at its full size;
/// not another team's in the air, nor one ended.
#[test]
fn a_plan_counts_clouds_forming_and_its_teams_in_the_air() {
    let cloud = |team: u8, pours: u32| Cloud {
        by: 0,
        side: Side::of_byte(team),
        placed: Placed::Arc,
        centre: Vec3::new(10.0, 0.0, 0.0),
        thrown: MatchMs(pours.saturating_sub(4_000)),
        pours: MatchMs(pours),
        shape: SmokeGrenade::RDG_M.cloud,
    };
    let t = SmokeTuning::default();
    let (eye, point) = (Vec3::new(0.0, 1.6, 0.0), Vec3::new(20.0, 1.3, 0.0));
    let covers = |c: Cloud, team: u8, clock: u32| Clouds::new(vec![c]).planning(clock, Side::of_byte(team), Forming::of(&t)).covers(clock, &t, eye, point);
    // In the air (pours later): its team's counts, the other's not; live clouds miss it.
    assert!(covers(cloud(0, 5_000), 0, 2_000), "own in the air");
    assert!(!covers(cloud(0, 5_000), 1, 2_000), "the other team's in the air");
    assert!(!Clouds::new(vec![cloud(0, 5_000)]).covers(2_000, &t, eye, point), "#801's test missed it");
    // Forming (poured 300 ms ago): either team's.
    assert!(covers(cloud(0, 5_000), 1, 5_300), "forming, the other team");
    // Ended: none.
    let ended = cloud(0, 5_000).ends().0 + 1;
    assert!(!covers(cloud(0, 5_000), 0, ended), "ended");
}

#[test]
fn enemy_container_smoke_target_offsets_toward_enemy_spawn_and_falls_back() {
    let container = Vec3::new(20.0, 0.0, 10.0);
    let spawns = [Vec3::new(60.0, 0.0, 10.0), Vec3::new(60.0, 0.0, 10.0)];
    let target = enemy_container_smoke_target(container, spawns);
    assert!(
        (target.x - (container.x + STEAL_SMOKE_OFFSET_M)).abs() < 1e-3
            && (target.z - container.z).abs() < 1e-3,
        "expected +4.5 m toward enemy spawn: {target:?}"
    );
    // Spawn centroid within 2 m of container or empty spawns falls back to container.
    assert_eq!(enemy_container_smoke_target(container, [Vec3::new(21.0, 0.0, 10.0)]), container);
    assert_eq!(enemy_container_smoke_target(container, std::iter::empty()), container);
}

#[test]
fn smoke_assault_fast_probes_at_most_three_points_and_respects_clearances() {
    let mesh = flat();
    let me_feet = Vec3::new(20.0, 0.0, 10.0);
    let reach = Reach {
        mesh: &mesh,
        grenade: SmokeGrenade::RDG_M,
        thrower: crate::v026g::bots::arc::Thrower {
            feet: me_feet,
            crouched: false,
            launch_ms: crate::v026g::bots::arc::TAP_LAUNCH_MS,
        },
        side: Side::FIRST,
    };
    let crossing = Vec3::new(20.0, 0.0, 20.0);
    let threat_eye = Vec3::new(48.0, 1.6, 20.0);
    let thin = SmokeTuning::default().thin_m.get();
    let plan = smoke_assault_fast(&reach, threat_eye, crossing, me_feet, thin, SmokeUse::ObjectiveActor)
        .expect("assault smoke must find landing between crossing and threat");
    assert!(last_assault_fast_probes() >= 1 && last_assault_fast_probes() <= 3);
    assert!(plan.at.distance_xz(threat_eye) >= 9.0, "{plan:?}");
    assert!(plan.at.distance_xz(me_feet) >= 6.5, "{plan:?}");
    assert!(plan.covers_m > thin + PLAN_MARGIN_M, "{plan:?}");

    // When threat is too close to crossing (< 9 m clearance impossible), probes <= 3 and returns None.
    let close_eye = Vec3::new(28.0, 1.6, 20.0);
    assert_eq!(
        smoke_assault_fast(&reach, close_eye, crossing, me_feet, thin, SmokeUse::Breach),
        None
    );
    assert!(last_assault_fast_probes() <= 3);
}

#[test]
fn overlapping_smoke_clouds_union_intervals_and_never_blind_within_thin_m() {
    let mk = |at: Vec3, by: Place| {
        SmokeThrow {
            by,
            side: Side::FIRST,
            press: MatchMs(1_000),
            keys: 0,
            release: None,
            grenade: SmokeGrenade::RDG_M,
        }
        .cloud_at(at, |_| None)
    };
    let tuning = SmokeTuning::default();
    assert!((tuning.thin_m.get() - 2.0).abs() < 1e-3);
    let c1 = mk(Vec3::ZERO, 0);
    let c2 = mk(Vec3::new(0.4, 0.0, 0.0), 1);
    let c3 = mk(Vec3::new(-0.4, 0.0, 0.0), 2);
    let full = c1.pours.0 + Forming::of(&tuning).ms(&c1.shape) + 100;
    let clouds = Clouds::new(vec![c1, c2, c3]);
    let veil = clouds.veil(full, &tuning);

    // Two players standing 1.2 m and 1.9 m apart inside 3 overlapping clouds remain visible
    // because the 1D interval union never exceeds the segment length (<= thin_m = 2.0 m).
    assert!(!veil.hides(Vec3::new(-0.6, 1.6, 0.0), Vec3::new(0.6, 1.6, 0.0)));
    assert!(!veil.hides(Vec3::new(-0.95, 1.6, 0.0), Vec3::new(0.95, 1.6, 0.0)));
    // Beyond thin_m inside the clouds: hidden.
    assert!(veil.hides(Vec3::new(-1.25, 1.6, 0.0), Vec3::new(1.25, 1.6, 0.0)));

    // Excluding one cloud still leaves two overlapping clouds: hides_except also uses 1D union.
    assert!(!veil.hides_except(Vec3::new(-0.75, 1.6, 0.0), Vec3::new(0.75, 1.6, 0.0), c1.key()));
    assert!(veil.hides_except(Vec3::new(-1.25, 1.6, 0.0), Vec3::new(1.25, 1.6, 0.0), c1.key()));

    // Partial overlap where raw per-cloud sum > thin_m (1.0 + 1.6 = 2.6 m) but true 1D union
    // is [0.0, 1.6] = 1.6 m <= thin_m -> visible!
    let ca = mk(Vec3::new(-7.0, 0.0, 0.0), 0); // covers x in [-15.0, +1.0] -> 1.0 m of [0, 3]
    let cb = mk(Vec3::new(-6.4, 0.0, 0.0), 1); // covers x in [-14.4, +1.6] -> 1.6 m of [0, 3]
    let partial_clouds = Clouds::new(vec![ca, cb]);
    let partial = partial_clouds.veil(full, &tuning);
    assert!(!partial.hides(Vec3::new(0.0, 1.6, 0.0), Vec3::new(3.0, 1.6, 0.0)));
}

#[test]
fn smoke_landing_ok_rejects_near_wall_bounce_but_allows_deliberate_close_smoke() {
    let feet = Vec3::ZERO;
    // Planned corridor smoke 12 m ahead bounced off a wall 1.8 m away: rejected.
    assert!(!smoke_landing_ok(feet, Vec3::new(0.0, 0.0, 12.0), Vec3::new(0.0, 0.0, 1.8)));
    // Planned smoke 15 m ahead stopped 4 m away (11 m short of target): rejected.
    assert!(!smoke_landing_ok(feet, Vec3::new(0.0, 0.0, 15.0), Vec3::new(0.0, 0.0, 4.0)));
    // Normal corridor smoke landing near target: accepted.
    assert!(smoke_landing_ok(feet, Vec3::new(0.0, 0.0, 14.0), Vec3::new(0.0, 0.0, 13.5)));
    // Deliberate self-feet defensive smoke (target itself < 2.5 m from thrower): accepted.
    assert!(smoke_landing_ok(feet, Vec3::new(0.0, 0.0, 1.2), Vec3::new(0.0, 0.0, 1.4)));
}
