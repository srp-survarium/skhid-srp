use mapdata::Vec3;

use super::super::geom::angle_xz;
use super::super::path::{Route, RouteHeight};
use super::*;
use super::jobs::{JOB_MS, holds, holds_merged};
use super::spots::{
    AREA_EXACT_MS, AREA_WIDE_M, AREA_WIDE_MS, Eyes, LOOKED_EMPTY_DECAY_AFTER_MS, QUIET_DECAY_AFTER_MS, SniperLife, SpotEvent,
    SpotModel, SpotNote, area_m,
};

/// Regions 10 m apart on a line; the ones in `blind` are behind a wall.
struct Line {
    blind: Vec<u32>,
}

impl Eyes for Line {
    fn sees(&self, _from: Vec3, to: Vec3) -> bool {
        !self.blind.contains(&((to.x / 10.0).round() as u32))
    }

    fn region_points(&self) -> Vec<(u32, Vec3)> {
        (0..20).map(|r| (r, Vec3::new(r as f32 * 10.0, 0.0, 0.0))).collect()
    }
}

/// The rules as they were before the area and the recast.
const OLD: SpotRules = SpotRules { model: SpotModel::Point, recast: false, sniper: SniperLife::WhileSensed, follows_m: None };

fn at(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, 0.0)
}

#[test]
fn deaths_add_up_on_a_spot_two_hold_it_and_time_lets_it_go() {
    let mut spots = ThreatSpots::default();
    // One death, the shooter sensed on the spot 2 s before: held for the
    // 15 s from that sense.
    spots.died(at(30.0), 7, at(0.0), 1_000, 3_000, OLD);
    assert_eq!(spots.held(3_000).count(), 1);
    assert_eq!(spots.held(16_000).count(), 1);
    assert_eq!(spots.held(16_001).count(), 0, "one death, unsensed for 15 s");
    // Two deaths hold it without a sense.
    spots.died(at(35.0), 7, at(3.0), 8_000, 10_000, OLD);
    assert_eq!(spots.spots.len(), 1);
    assert_eq!(spots.held(60_000).count(), 1);
    // Two minutes on, the 2.0 is down to 1.5 less 1.0: not held.
    assert_eq!(spots.held(10_000 + 120_000).count(), 0);
    // Another shooter on the same ground is another spot.
    spots.died(at(35.0), 8, at(3.0), 11_000, 11_500, OLD);
    assert_eq!(spots.spots.len(), 2);
}

#[test]
fn a_shooter_sensed_on_a_weak_spot_holds_it_and_one_off_it_does_not() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 1_000, OLD);
    assert_eq!(spots.held(20_000).count(), 0);
    spots.shooter_sensed(7, at(2.0), 20_000, OLD);
    assert_eq!(spots.held(21_000).count(), 1);
    // Sensed 20 m off the spot: not on it.
    spots.shooter_sensed(7, at(20.0), 40_000, OLD);
    assert_eq!(spots.held(41_000).count(), 0);
}

/// [A320 F7 `threat.spot_follows_m`] A kill spot whose shooter is sensed afresh farther than the switch's metres from it
/// moves to him (held, sensed there); an older sense does not move it back; off, it stays where he killed from.
#[test]
fn with_spot_follows_a_kill_spot_moves_to_its_shooter_sensed_away_from_it() {
    let follows = SpotRules { follows_m: Some(30.0), ..NEW };
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, follows);
    spots.died(at(30.0), 7, at(0.0), 500, 1_000, follows);
    let id = spots.spots[0].id;
    // 20 m off: within the switch's metres, the spot stays.
    spots.shooter_sensed(7, at(20.0), 2_000, follows);
    assert_eq!(spots.spots[0].at, at(0.0));
    // 45 m off: it moves to him, still held.
    spots.shooter_sensed(7, at(45.0), 3_000, follows);
    assert_eq!((spots.spots[0].id, spots.spots[0].at), (id, at(45.0)));
    assert_eq!(spots.held(3_500).count(), 1);
    assert_eq!(spots.spots[0].sensed(), Some(3_000));
    // An older sense (another bot's, sensed before) does not move it back.
    spots.shooter_sensed(7, at(0.0), 2_500, follows);
    assert_eq!(spots.spots[0].at, at(45.0));
    // Off: the spot stays where he killed from.
    let mut off = ThreatSpots::default();
    off.died(at(30.0), 7, at(0.0), 0, 500, NEW);
    off.died(at(30.0), 7, at(0.0), 500, 1_000, NEW);
    off.shooter_sensed(7, at(45.0), 3_000, NEW);
    assert_eq!(off.spots[0].at, at(0.0));
}

#[test]
fn the_shooters_death_halves_the_spot() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(at(30.0), 7, at(0.0), 500, 1_000, OLD);
    assert_eq!(spots.held(1_000).count(), 1);
    spots.shooter_died(7, 2_000);
    // 2.0 becomes 1.0, and he is not sensed on it any more.
    assert_eq!(spots.held(2_000).count(), 0);
}

/// [A145] A killed shooter's spot is a holder's only when he killed from it again (the camper class), whatever else is held.
#[test]
fn a_holder_is_a_shooter_who_killed_again_from_one_place() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    assert_eq!(spots.held(1_000).count(), 1, "one kill, the shooter sensed on it: held");
    assert!(spots.held_of(7, 1_000, 2).is_empty(), "but no holder");
    assert_eq!(spots.held_of(7, 1_000, 1).len(), 1);
    spots.died(at(31.0), 7, at(0.0), 700, 900, OLD);
    assert_eq!(spots.held_of(7, 1_000, 2).len(), 1, "killed again from it");
    assert!(spots.held_of(8, 1_000, 1).is_empty(), "another shooter's");
}

/// [smoke: shot through] An enemy is one the team's smoke does not hide from after two kills of its bots through that smoke
/// within two minutes; one kill, or one each by two enemies, marks no one, and a kill is forgotten after two minutes.
#[test]
fn an_enemy_who_kills_twice_through_the_teams_smoke_is_marked_for_two_minutes() {
    let mut threat = TeamThreat::default();
    let rule = crate::v026g::bots::tuning::ThroughSmoke::default();
    let keep = rule.keep_ms;
    threat.through_smoke.push((7, 10_000));
    assert!(threat.sees_through(10_000, rule).is_empty(), "one kill");
    threat.through_smoke.push((8, 20_000));
    assert!(threat.sees_through(20_000, rule).is_empty(), "one kill each by two enemies");
    threat.through_smoke.push((7, 30_000));
    assert_eq!(threat.sees_through(30_000, rule), vec![7], "his second within two minutes");
    assert_eq!(threat.sees_through(10_000 + keep, rule), vec![7], "still within two minutes of the first");
    assert!(threat.sees_through(10_000 + keep + 1, rule).is_empty(), "the first forgotten: one left");
    assert_eq!(threat.through_smoke, vec![(8, 20_000), (7, 30_000)]);
}

/// [smoke: shot through] A cloud opens a held spot's regions to the routes only where the caller says it hides him: a spot
/// whose shooter sees through smoke keeps its regions covered under a cloud.
#[test]
fn a_cloud_opens_no_region_of_a_shooter_it_does_not_hide_from() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(at(30.0), 7, at(0.0), 400, 600, OLD);
    spots.tick(1_000, &[], &[], &Line { blind: vec![] }, OLD);
    let all = spots.covered_regions(1_000);
    assert!(!all.is_empty());
    let (covered, opened) = spots.covered_regions_smoked(1_000, KeptOut::All, |_, _, _| true);
    assert!(covered.is_empty() && opened.len() == all.len(), "a cloud over every region opens them all");
    let (covered, opened) = spots.covered_regions_smoked(1_000, KeptOut::All, |_, shooter, _| shooter != 7);
    assert_eq!((covered.len(), opened.len()), (all.len(), 0), "he sees through it: none opened");
}

#[test]
fn a_held_spot_casts_at_its_regions_and_keeps_those_seen() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(at(30.0), 7, at(0.0), 400, 600, OLD);
    let eyes = Line { blind: vec![3, 4] };
    spots.tick(1_000, &[], &[], &eyes, OLD);
    // Reach 45 m: regions 0 to 4; 3 and 4 are behind a wall.
    let mut seen = spots.covered_regions(1_000);
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2]);
    assert!(spots.version > 0);
}

#[test]
fn a_big_reach_is_cast_in_steps_and_keeps_nothing_until_all_is_cast() {
    let mut spots = ThreatSpots::default();
    // 190 m: all 20 regions are within reach and 64 rays a tick finish
    // them at once, so make the field larger through a long line.
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(at(30.0), 7, at(0.0), 0, 600, OLD);
    struct Wide;
    impl Eyes for Wide {
        fn sees(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
        fn region_points(&self) -> Vec<(u32, Vec3)> {
            (0..150).map(|r| (r, Vec3::new(r as f32 * 0.2, 0.0, 0.0))).collect()
        }
    }
    spots.tick(1_000, &[], &[], &Wide, OLD);
    assert!(spots.covered_regions(1_000).is_empty(), "64 of 150 cast");
    spots.tick(1_100, &[], &[], &Wide, OLD);
    assert!(spots.covered_regions(1_100).is_empty(), "128 of 150 cast");
    spots.tick(1_200, &[], &[], &Wide, OLD);
    assert_eq!(spots.covered_regions(1_200).len(), 150);
}

#[test]
fn a_spot_is_cleared_when_a_watcher_sees_it_empty_for_three_seconds() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 0, OLD);
    let eyes = Line { blind: vec![] };
    let watcher = [Watcher::around(at(20.0))];
    spots.tick(1_000, &watcher, &[], &eyes, OLD);
    spots.tick(3_900, &watcher, &[], &eyes, OLD);
    assert!(!spots.is_empty());
    spots.tick(4_100, &watcher, &[], &eyes, OLD);
    assert!(spots.is_empty());
    // An enemy sensed on the spot keeps it.
    spots.died(at(30.0), 7, at(0.0), 5_000, 5_000, OLD);
    spots.tick(6_000, &watcher, &[at(1.0)], &eyes, OLD);
    spots.tick(9_500, &watcher, &[at(1.0)], &eyes, OLD);
    assert!(!spots.is_empty());
    // Nobody near enough to look: kept.
    spots.tick(20_000, &[Watcher::around(at(100.0))], &[], &eyes, OLD);
    assert!(!spots.is_empty());
}

#[test]
fn a_spot_covers_the_lanes_of_its_victims_not_all_it_sees() {
    let mut spots = ThreatSpots::default();
    // Victims 30 m along +x, then 30 m along +z.
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(Vec3::new(0.0, 0.0, 30.0), 7, at(0.0), 0, 600, OLD);
    struct Ring;
    impl Eyes for Ring {
        fn sees(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
        fn region_points(&self) -> Vec<(u32, Vec3)> {
            vec![
                (0, Vec3::new(20.0, 0.0, 0.0)),
                (1, Vec3::new(20.0, 0.0, 5.0)),
                (2, Vec3::new(0.0, 0.0, 20.0)),
                (3, Vec3::new(-20.0, 0.0, 0.0)),
                (4, Vec3::new(14.0, 0.0, 14.0)),
                (5, Vec3::new(20.0, 0.0, 9.0)),
            ]
        }
    }
    spots.tick(1_000, &[], &[], &Ring, OLD);
    let mut seen = spots.covered_regions(1_000);
    seen.sort_unstable();
    // On +x (0), 14 degrees off it (1), on +z (2); not behind (3), not
    // between the two lanes (4), not 24 degrees off (5).
    assert_eq!(seen, vec![0, 1, 2]);
}

#[test]
fn exposure_is_the_metres_a_route_runs_through_seen_ground_and_where() {
    use crate::v026g::bots::path::Waypoint;
    let wp = |x: f32| Waypoint { at: at(x), node: 0, jump: None, low: false };
    let route = Route::new(vec![wp(0.0), wp(30.0), wp(60.0)]);
    let seen = |p: Vec3| (20.0..35.0).contains(&p.x);
    // Samples every 3 m: 21, 24, 27, 30, 33 are seen.
    let e = exposure(&route, RouteHeight::Chord, seen, &[]);
    assert_eq!(e.metres, 15.0);
    assert_eq!(e.spans, vec![(21.0, 33.0)]);
    // An end in the middle of it: the ground within 10 m is free.
    assert_eq!(exposure(&route, RouteHeight::Chord, seen, &[at(30.0)]).metres, 0.0);
    // Two lanes make two spans; the horizon stops the count.
    let two = |p: Vec3| (6.0..10.0).contains(&p.x) || (40.0..44.0).contains(&p.x);
    let e = exposure(&route, RouteHeight::Chord, two, &[]);
    assert_eq!(e.spans, vec![(6.0, 9.0), (42.0, 42.0)]);
    let long = Route::new(vec![wp(0.0), wp(500.0)]);
    assert_eq!(exposure(&long, RouteHeight::Chord, |p| p.x > 150.0, &[]).metres, 0.0, "beyond the horizon");
}

#[test]
fn hits_finds_a_small_disc_the_sampling_would_step_over() {
    use crate::v026g::bots::path::Waypoint;
    let wp = |x: f32, z: f32| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
    let route = Route::new(vec![wp(0.0, 0.0), wp(30.0, 0.0), wp(30.0, 30.0)]);
    // A 0.5 m disc on the first leg at x 10.1, z 0.2: the chord is 2 * sqrt(0.25 - 0.04).
    let e = hits(&route, &[(Vec3::new(10.1, 0.0, 0.2), 0.5)]);
    let chord = 2.0 * (0.25_f32 - 0.04).sqrt();
    assert_eq!(e.spans.len(), 1);
    assert!((e.spans[0].0 - (10.1 - chord / 2.0)).abs() < 1e-3 && (e.metres - chord).abs() < 1e-3, "{e:?}");
    // The sampling at 3 m (0, 3, 6, 9, 12) misses it.
    assert_eq!(exposure(&route, RouteHeight::Chord, |p| p.distance_xz(Vec3::new(10.1, 0.0, 0.2)) < 0.5, &[]).metres, 0.0);
    // Off the line by more than the radius: none. On the second leg: after 30 m.
    assert!(hits(&route, &[(Vec3::new(10.0, 0.0, 0.6), 0.5)]).spans.is_empty());
    let e = hits(&route, &[(Vec3::new(30.2, 0.0, 12.0), 0.9)]);
    assert!((e.spans[0].0 - (42.0 - (0.81_f32 - 0.04).sqrt())).abs() < 1e-3, "{e:?}");
    // Two discs touching make one span.
    let e = hits(&route, &[(Vec3::new(5.0, 0.0, 0.0), 0.5), (Vec3::new(5.6, 0.0, 0.0), 0.5)]);
    assert_eq!(e.spans.len(), 1);
    assert!((e.metres - 1.6).abs() < 1e-3, "{e:?}");
}

/// The rules on by default: the area, the recentre, the recast.
const NEW: SpotRules = SpotRules { model: SpotModel::Area { m: AREA_M }, recast: true, sniper: SniperLife::WhileSensed, follows_m: None };

#[test]
fn a_spot_is_the_shooters_area_and_its_centre_follows_his_kills() {
    let mut spots = ThreatSpots::default();
    spots.died(at(40.0), 7, at(0.0), 0, 500, NEW);
    // 9 m off his first kill's place: the same spot (8 m was not).
    spots.died(at(45.0), 7, at(9.0), 600, 700, NEW);
    assert_eq!(spots.spots.len(), 1);
    assert!((spots.spots[0].at.x - 4.5).abs() < 1e-4, "{:?}", spots.spots[0].at);
    let mut old = ThreatSpots::default();
    old.died(at(40.0), 7, at(0.0), 0, 500, OLD);
    old.died(at(45.0), 7, at(9.0), 600, 700, OLD);
    assert_eq!(old.spots.len(), 2, "as it was: two spots");
    // He is on it while sensed in the area: 9 m from the centre.
    let mut spots = ThreatSpots::default();
    spots.died(at(40.0), 7, at(0.0), 0, 500, NEW);
    spots.shooter_sensed(7, at(9.0), 20_000, NEW);
    assert_eq!(spots.held(21_000).count(), 1);
}

#[test]
fn a_kill_off_the_cast_lanes_casts_again_and_keeps_the_old_cover_meanwhile() {
    struct Ring;
    impl Eyes for Ring {
        fn sees(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
        fn region_points(&self) -> Vec<(u32, Vec3)> {
            vec![(0, Vec3::new(20.0, 0.0, 0.0)), (1, Vec3::new(0.0, 0.0, 20.0))]
        }
    }
    for (rules, kept) in [(NEW, true), (OLD, false)] {
        let mut spots = ThreatSpots::default();
        spots.died(at(30.0), 7, at(0.0), 0, 500, rules);
        spots.died(at(30.0), 7, at(0.0), 500, 600, rules);
        spots.tick(1_000, &[], &[], &Ring, rules);
        assert_eq!(spots.covered_regions(1_000), vec![0]);
        spots.take_events();
        // A kill along +z, a lane not cast; his reach is no longer.
        spots.died(Vec3::new(0.0, 0.0, 30.0), 7, at(0.0), 1_500, 1_600, rules);
        let events: Vec<SpotNote> = spots.take_events().into_iter().map(|e| e.note).collect();
        if kept {
            assert!(events.contains(&SpotNote::Recast { why: "a kill off its lanes" }), "{events:?}");
            // The old cover meanwhile, the new one after the cast.
            assert_eq!(spots.covered_regions(1_600), vec![0]);
            spots.tick(2_000, &[], &[], &Ring, rules);
            let mut seen = spots.covered_regions(2_000);
            seen.sort_unstable();
            assert_eq!(seen, vec![0, 1]);
        } else {
            // As it was: the new lane is never cast.
            spots.tick(2_000, &[], &[], &Ring, rules);
            assert_eq!(spots.covered_regions(2_000), vec![0]);
        }
    }
}

#[test]
fn a_sensed_sniper_is_a_spot_with_lanes_all_round_him_that_the_jobs_do_not_see() {
    struct Ring;
    impl Eyes for Ring {
        fn sees(&self, _: Vec3, _: Vec3) -> bool {
            true
        }
        fn region_points(&self) -> Vec<(u32, Vec3)> {
            // Four regions in the four directions, 40 m out.
            vec![
                (0, Vec3::new(40.0, 0.0, 0.0)),
                (1, Vec3::new(-40.0, 0.0, 0.0)),
                (2, Vec3::new(0.0, 0.0, 40.0)),
                (3, Vec3::new(0.0, 0.0, -40.0)),
            ]
        }
    }
    let mut spots = ThreatSpots::default();
    // No kill: sensed, held for as long as he is sensed, then not.
    spots.sniper_sensed(5, at(0.0), 1_000, Some(Sense::Heard), 100.0, 1_000, NEW);
    assert_eq!(spots.held(1_500).count(), 1);
    assert_eq!(spots.sniper_stats().made_by, [0, 1, 0], "made by a sound");
    spots.tick(1_500, &[], &[at(0.0)], &Ring, NEW);
    let mut seen = spots.covered_regions(1_500);
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2, 3], "all round him");
    assert_eq!(spots.sniper_regions(1_500), vec![0, 1, 2, 3]);
    assert!(spots.covered_regions_kept(1_500, KeptOut::KillsOnly).is_empty(), "routes off: the routes do not keep out of it");
    assert!(spots.lanes_kept(1_500, KeptOut::KillsOnly).is_empty(), "smoke off: no lane of his for a smoke");
    assert_eq!(spots.lanes_kept(1_500, KeptOut::All).len(), 1);
    assert!(spots.held_lines(1_500, NEW).is_empty(), "the jobs and the plays read no sniper spot");
    assert!(spots.held_of(5, 1_500, 1).is_empty(), "no kill behind it: no holder");
    assert_eq!(spots.held(1_000 + SEEN_MS + 1_000).count(), 0, "not sensed for a while: not held");
    // He moves a little: the same spot; far: cast again.
    spots.sniper_sensed(5, at(4.0), 2_000, None, 100.0, 2_000, NEW);
    assert_eq!((spots.spots.len(), spots.sniper_stats().moved), (1, 0));
    spots.sniper_sensed(5, at(30.0), 3_000, None, 100.0, 3_000, NEW);
    assert_eq!((spots.spots.len(), spots.sniper_stats().moved), (1, 1));
    // A kill by him is another spot, and his death lets his own go.
    spots.died(at(40.0), 5, at(30.0), 3_000, 3_100, NEW);
    assert_eq!(spots.spots.len(), 2);
    spots.shooter_died(5, 4_000);
    assert!(spots.spots.iter().all(|s| !s.is_sensed()));
    assert_eq!(spots.sniper_stats().unfair, 0);
}

/// [A308] A camp place (2 kills from within 3 m) is remembered across his death, which clears the spot; a latest kill from
/// elsewhere or kills past the window are not one.
#[test]
fn a_camp_place_outlives_the_spot_his_death_clears() {
    let rules = SpotRules::default();
    let mut spots = ThreatSpots::default();
    let window = Vec3::new(10.0, 2.0, 10.0);
    // Two kills from his window, a death between (the spot is cleared), a third from 20 m away.
    spots.died(Vec3::new(30.0, 0.0, 10.0), 7, window, 1_000, 1_000, rules);
    spots.shooter_died(7, 5_000);
    spots.died(Vec3::new(30.0, 0.0, 20.0), 7, window + Vec3::new(1.5, 0.0, 0.0), 40_000, 40_000, rules);
    let places = spots.camp_places(41_000, 3.0, 2, 300_000);
    assert_eq!(places.len(), 1);
    assert_eq!((places[0].shooter, places[0].kills), (7, 2));
    spots.died(Vec3::new(30.0, 0.0, 30.0), 7, Vec3::new(30.0, 0.0, -10.0), 50_000, 50_000, rules);
    assert!(spots.camp_places(51_000, 3.0, 2, 300_000).is_empty(), "his latest kill was from elsewhere: one kill there");
    assert!(spots.camp_places(400_000, 3.0, 1, 300_000).is_empty(), "all older than the window");
}

/// The area memory (`threat.sniper_memory`): a sensed sniper is held two minutes after the last sense, his place the
/// last sensed one and never his live one, his area widening from his exact spot to [`AREA_WIDE_M`].
#[test]
fn a_remembered_sniper_is_held_two_minutes_where_he_was_last_sensed_never_where_he_is() {
    const MEMORY: SpotRules = SpotRules {
        model: SpotModel::Area { m: AREA_M },
        recast: true,
        sniper: SniperLife::Remembered { memory_ms: 120_000 },
        follows_m: None,
    };
    let eyes = Line { blind: vec![] };
    let mut spots = ThreatSpots::default();
    spots.sniper_sensed(5, at(0.0), 1_000, Some(Sense::Seen), 100.0, 1_000, MEMORY);
    // He walks off unseen: the commander's ticks see him nowhere (no sense), the spot stays where he was sensed.
    for k in 1..=120 {
        let now = 1_000 + k * 1_000;
        spots.tick(now, &[], &[], &eyes, MEMORY);
        assert_eq!(spots.spots[0].at, at(0.0), "the spot never follows his live place ({now} ms)");
    }
    assert_eq!(spots.held(1_000 + 115_000).count(), 1, "held well past the 15 s of a sense");
    assert_eq!(spots.held(1_000 + 125_000).count(), 0, "let go after about two minutes");
    let lane = |spots: &ThreatSpots, now| spots.lanes(now)[0];
    assert_eq!(lane(&spots, 1_000 + 5_000).area_m, 0.0, "his exact spot at first");
    assert_eq!(lane(&spots, 1_000 + 20_000).area_m, AREA_WIDE_M / 2.0);
    assert_eq!(lane(&spots, 1_000 + 60_000).area_m, AREA_WIDE_M, "then his area");
    assert_eq!(lane(&spots, 1_000 + 60_000).at, at(0.0));
    // A fresh sense 12 m off (less than a recast's move): the place is his new one, his area his exact spot again.
    spots.sniper_sensed(5, at(12.0), 70_000, Some(Sense::Told), 100.0, 70_000, MEMORY);
    assert_eq!((lane(&spots, 70_500).at, lane(&spots, 70_500).area_m), (at(12.0), 0.0));
    assert_eq!(spots.sniper_stats().moved, 0, "the lanes are not cast again for 12 m");
    assert_eq!(spots.held(70_000 + 115_000).count(), 1, "two minutes from the last sense");
    // A sense older than the last moves nothing.
    spots.sniper_sensed(5, at(40.0), 60_000, Some(Sense::Seen), 100.0, 70_600, MEMORY);
    assert_eq!(lane(&spots, 70_600).at, at(12.0));
    assert_eq!(spots.sniper_stats().unfair, 0);
    // Off (as #836): held only while sensed within 15 s.
    let mut off = ThreatSpots::default();
    off.sniper_sensed(5, at(0.0), 1_000, Some(Sense::Seen), 100.0, 1_000, NEW);
    assert_eq!(off.held(1_000 + SEEN_MS + 1_000).count(), 0);
}

#[test]
fn a_sniper_spots_area_is_his_exact_spot_then_widens_to_twenty_metres() {
    assert_eq!(area_m(Some(0)), 0.0);
    assert_eq!(area_m(Some(AREA_EXACT_MS)), 0.0);
    assert!((area_m(Some((AREA_EXACT_MS + AREA_WIDE_MS) / 2)) - AREA_WIDE_M / 2.0).abs() < 1e-4);
    assert_eq!(area_m(Some(AREA_WIDE_MS)), AREA_WIDE_M);
    assert_eq!(area_m(Some(600_000)), AREA_WIDE_M);
    assert_eq!(area_m(None), AREA_WIDE_M, "never sensed since: the whole area");
}

/// [threat.clear_by_look] A teammate facing away from a spot does not see it empty, however clear his line; facing it
/// he does.
#[test]
fn a_spot_is_seen_empty_only_by_a_teammate_facing_it() {
    let eyes = Line { blind: vec![] };
    let spot = at(30.0);
    let eye = at(20.0) + Vec3::new(0.0, 1.46, 0.0);
    let toward = kin_yaw(eye, spot);
    let facing = |yaw| Watcher { eye, view: View::Facing { yaw, view_deg: 90.0 } };
    assert!(seen_empty_now(spot, 1.0, &[facing(toward)], &[], &eyes), "facing it");
    assert!(!seen_empty_now(spot, 1.0, &[facing(toward + std::f32::consts::PI)], &[], &eyes), "facing away");
    assert!(seen_empty_now(spot, 1.0, &[Watcher::around(eye)], &[], &eyes), "the switch off: a line is a look");
    // Away and toward: the one facing it looks.
    assert!(seen_empty_now(spot, 1.0, &[facing(toward + std::f32::consts::PI), facing(toward)], &[], &eyes));
}

/// A spot where leaves would hide a man is not seen empty from afar, however clear the line to it: he may sit there. Near by, behind
/// thin leaves and with the leaves off it is.
#[test]
fn a_spot_in_leaves_is_not_seen_empty_from_afar() {
    use crate::v026g::bots::{leaves::Leaves, tactics::Tactics, view::still_eye};
    let mut tactics = Tactics::new(crate::v026g::bots::tactics::tests::field(), 1.0);
    let spot = Vec3::new(36.0, 0.0, 10.0);
    for (hidden, leaves_s, off_m, empty) in
        [(0.6, 2.0, 15.0, false), (0.6, 2.0, 7.0, true), (0.3, 2.0, 15.0, true), (0.6, 0.0, 15.0, true)]
    {
        tactics.leaves = Leaves::hiding(hidden);
        let eyes = FireEyes { tactics: &tactics, cover: None, leaves_s };
        let watcher = Watcher::around(still_eye(spot - Vec3::new(off_m, 0.0, 0.0), false));
        assert_eq!(seen_empty_now(spot, 1.0, &[watcher], &[], &eyes), empty, "{hidden} hidden, {leaves_s} s, from {off_m} m");
    }
}

fn kin_yaw(from: Vec3, to: Vec3) -> f32 {
    crate::v026g::bots::kin::yaw_of([to.x - from.x, to.z - from.z])
}

#[test]
fn each_spot_event_is_noted_once() {
    let mut spots = ThreatSpots::default();
    let eyes = Line { blind: vec![] };
    spots.died(at(30.0), 7, at(0.0), 0, 0, NEW);
    spots.tick(500, &[], &[], &eyes, NEW);
    spots.tick(600, &[], &[], &eyes, NEW);
    let notes: Vec<SpotNote> = spots.take_events().into_iter().map(|e| e.note).collect();
    assert_eq!(notes[0], SpotNote::Made);
    assert_eq!(notes.iter().filter(|n| **n == SpotNote::Held).count(), 1, "{notes:?}");
    assert!(matches!(notes.last(), Some(SpotNote::Cast { .. })), "{notes:?}");
    spots.shooter_died(7, 700);
    spots.tick(800, &[Watcher::around(at(20.0))], &[], &eyes, NEW);
    spots.tick(4_000, &[Watcher::around(at(20.0))], &[], &eyes, NEW);
    let notes: Vec<SpotNote> = spots.take_events().into_iter().map(|e| e.note).collect();
    assert_eq!(notes, vec![SpotNote::ShooterDied, SpotNote::Cleared]);
    let text = SpotEvent { time: 0, id: 3, shooter: 7, at: at(1.0), note: SpotNote::Cleared }.to_string();
    assert_eq!(text, "threat spot 3 of shooter 7 at (1.0, 0.0, 0.0): cleared, seen empty");
}

fn line(id: u32, at: Vec3, bearings: &[f32]) -> HeldLine {
    HeldLine {
        id,
        at,
        shooter: 7,
        lanes: bearings.iter().map(|&b| (at, b)).collect(),
        facing: bearings[0],
        reach_m: 50.0,
        kills: bearings.len(),
        seen: None,
        battery: None,
        flushed_from: 0,
        flushed_until: 0,
    }
}

/// No spot is gone or unseen in these tests but by their own steps.
fn unheld(_: u32) -> JobEnd {
    JobEnd::Faded
}

#[test]
fn a_held_line_covers_his_lanes_within_his_reach() {
    // Lanes along +x (bearing pi/2 as `bearing` gives it).
    let l = line(0, at(0.0), &[angle_xz(at(0.0), at(30.0))]);
    assert!(l.covers(at(30.0)) && l.covers(Vec3::new(30.0, 0.0, 8.0)));
    assert!(!l.covers(Vec3::new(30.0, 0.0, 15.0)), "28 degrees off");
    assert!(!l.covers(at(60.0)), "past his reach");
    assert!(!l.covers(at(-30.0)), "behind him");
    // He faces down it.
    let d = l.facing_dir();
    assert!((d[0] - 1.0).abs() < 1e-4 && d[1].abs() < 1e-4, "{d:?}");
}

#[test]
fn one_job_a_shooter_and_a_third_of_the_team_at_most() {
    // Two spots of one shooter, a third of another, far apart.
    let mut a = line(1, at(0.0), &[angle_xz(at(0.0), at(30.0))]);
    let mut b = line(2, Vec3::new(0.0, 0.0, 40.0), &[angle_xz(Vec3::new(0.0, 0.0, 40.0), Vec3::new(30.0, 0.0, 40.0))]);
    let mut c = line(3, Vec3::new(0.0, 0.0, -40.0), &[angle_xz(Vec3::new(0.0, 0.0, -40.0), Vec3::new(30.0, 0.0, -40.0))]);
    (a.shooter, b.shooter, c.shooter) = (7, 7, 9);
    let held = [a, b, c];
    let mates: Vec<Mate> = (10..16).map(|place| Mate { place, feet: Vec3::new(-20.0, 0.0, place as f32), busy: None, playing: None, offer: None }).collect();
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let team = |size, objective_areas| JobTeam { mates: &mates, size, objective_areas, breach_roles: 0, flank_from: None, role_offer: false, strongest_first: false, spot: &any_spot };
    // A 12-player team: 4 bots in jobs; shooter 7 has one job, shooter 9 the other.
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(12, &[]), &unheld, 1_000);
    let mut shooters: Vec<Place> = jobs.iter().map(|j| j.shooter).collect();
    shooters.sort_unstable();
    assert_eq!(shooters, [7, 9]);
    let in_jobs = |jobs: &[Job]| jobs.iter().map(|j| usize::from(j.flanker.is_some()) + usize::from(j.pinner.is_some())).sum::<usize>();
    assert_eq!(in_jobs(&jobs), 4);
    // A 6-player team: 2 bots in jobs at most (one job staffed).
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(6, &[]), &unheld, 1_000);
    assert_eq!(in_jobs(&jobs), 2);
    assert_eq!(jobs.len(), 1, "the other opened job had nobody and is not kept: {jobs:?}");
    // Shooter 9's lanes cover an objective area: clearing him is objective work, outside the cap.
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(6, &[Vec3::new(30.0, 0.0, -40.0)]), &unheld, 1_000);
    assert_eq!(in_jobs(&jobs), 4);
    assert!(jobs.iter().any(|j| j.objective && j.shooter == 9), "{jobs:?}");
}

#[test]
fn a_role_goes_to_the_nearest_mate_with_a_spot_and_a_spot_none_has_rests() {
    // [fix-team 1] Mates 10..13 nearer to farther from the spot; only 12 has a flank spot, 11 and 13 a pin spot.
    let spot = line(4, at(0.0), &[angle_xz(at(0.0), at(30.0))]);
    let held = [spot];
    let mates: Vec<Mate> =
        (10..14).map(|place| Mate { place, feet: Vec3::new(-10.0 * (place - 9) as f32, 0.0, 0.0), busy: None, playing: None, offer: None }).collect();
    let has = |place: Place, role: Role, _: &HeldLine| match role {
        Role::Flanker => place == 12,
        Role::Pinner => place == 11 || place == 13,
        Role::Crosser => false,
    };
    let team = |spot: &'static dyn Fn(Place, Role, &HeldLine) -> bool| JobTeam {
        mates: &mates,
        size: 12,
        objective_areas: &[],
        breach_roles: 0,
        flank_from: None,
        role_offer: false,
        strongest_first: false,
        spot,
    };
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let has: &'static dyn Fn(Place, Role, &HeldLine) -> bool = Box::leak(Box::new(has));
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(has), &unheld, 1_000);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].holder(Role::Flanker).map(|h| h.place), Some(12), "10 and 11 are nearer, with no flank spot");
    assert_eq!(jobs[0].holder(Role::Pinner).map(|h| h.place), Some(11), "10 is nearer, with no pin spot");
    // The switch off: the nearest, spot or not.
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(&any_spot), &unheld, 1_000);
    assert_eq!(jobs[0].holder(Role::Flanker).map(|h| h.place), Some(10));
    assert_eq!(jobs[0].holder(Role::Pinner).map(|h| h.place), Some(11));
    // No mate has a spot: no job, the failure reported once, the spot rests (not tried again next tick).
    let none: &'static dyn Fn(Place, Role, &HeldLine) -> bool = &|_, _, _| false;
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let before = counted()[Count::JobRoleNoSpot as usize];
    let events = jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(none), &unheld, 1_000);
    assert!(jobs.is_empty());
    assert_eq!(counted()[Count::JobRoleNoSpot as usize] - before, 2, "both roles asked");
    assert!(
        matches!(events[..], [JobEvent::NoSpot { spot: 4, role: Role::Flanker, asked: 4, .. }]),
        "{events:?}"
    );
    assert_eq!(rested, [(4, 1_000 + JOB_REST_MS)]);
    let events = jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team(none), &unheld, 1_500);
    assert!(events.is_empty() && jobs.is_empty(), "{events:?}");
    // The same by the old opening.
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let events = jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::ThenDropped, &team(none), &unheld, 1_000);
    assert!(jobs.is_empty() && matches!(events[..], [JobEvent::NoSpot { spot: 4, .. }]), "{events:?}");
    assert_eq!(rested, [(4, 1_000 + JOB_REST_MS)]);
}

#[test]
fn a_job_opens_only_on_a_hold_of_two_kills() {
    let one = line(4, at(0.0), &[angle_xz(at(0.0), at(30.0))]);
    let two = line(5, at(50.0), &[angle_xz(at(50.0), at(80.0)), angle_xz(at(50.0), at(70.0))]);
    let held = [one, two];
    let ids = |min| holds(&held, min).iter().map(|l| l.id).collect::<Vec<_>>();
    assert_eq!(ids(2), [5], "one kill and a sighting is no hold");
    assert_eq!(ids(1), [4, 5]);
    assert!(ids(3).is_empty());
}

/// [A342d `threat.cue_merge_m`] A cue counts the kills of the shooter's held spots near each other.
#[test]
fn a_cue_counts_the_kills_of_his_spots_near_each_other_with_cue_merge() {
    // One kill each at two spots 4 m apart (his small move), one more of another shooter: no 2-kill cue, as before; with
    // cue_merge_m 10 both of his spots are cued, the other shooter's not.
    let one = |id, at: Vec3, shooter| HeldLine { shooter, kills: 1, ..line(id, at, &[0.0]) };
    let held = [one(1, at(0.0), 7), one(2, at(4.0), 7), one(3, at(40.0), 8)];
    assert!(holds(&held, 2).is_empty());
    let ids: Vec<u32> = holds_merged(&held, 2, 10.0).iter().map(|l| l.id).collect();
    assert_eq!(ids, [1, 2]);
    assert!(holds_merged(&held, 2, 3.0).is_empty(), "farther apart than the merge: no cue");
}

/// [A320 F8 `threat.camp_flank.spare_flanker`] With the camp spot's route starts given, the flanker role goes to the
/// mate nearest a start, the one nearest the spot (the gun on him) left out; without them, the nearest mate, as before.
#[test]
fn a_spare_flanker_is_the_mate_nearest_a_route_start_not_the_front() {
    let lane = |at: Vec3| [angle_xz(at, at + Vec3::new(30.0, 0.0, 0.0)), angle_xz(at, at + Vec3::new(30.0, 0.0, 1.0))];
    let held = [HeldLine { shooter: 9, ..line(3, at(0.0), &lane(at(0.0))) }];
    // Out of his lanes (along +x): 10 nearest him, 11 by the route start, 12 farther still.
    let mates = [
        Mate { place: 10, feet: Vec3::new(-15.0, 0.0, 0.0), busy: None, playing: None, offer: None },
        Mate { place: 11, feet: Vec3::new(-30.0, 0.0, 30.0), busy: None, playing: None, offer: None },
        Mate { place: 12, feet: Vec3::new(-40.0, 0.0, -30.0), busy: None, playing: None, offer: None },
    ];
    let start = Vec3::new(-32.0, 0.0, 32.0);
    let starts = |_: Vec3| vec![start];
    let role_of = |flank_from: Option<&dyn Fn(Vec3) -> Vec<Vec3>>| {
        let team = JobTeam { mates: &mates, size: 12, objective_areas: &[], breach_roles: 0, flank_from, role_offer: false, strongest_first: false, spot: &any_spot };
        let (mut jobs, mut rested) = (Vec::new(), Vec::new());
        jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team, &unheld, 1_000);
        (jobs[0].flanker.map(|h| h.place), jobs[0].pinner.map(|h| h.place))
    };
    assert_eq!(role_of(None), (Some(10), Some(11)), "off: the nearest mate flanks");
    assert_eq!(role_of(Some(&starts)), (Some(11), Some(10)), "a spare by the route start flanks; the front pins");
}

#[test]
fn a_spot_no_bot_can_take_keeps_no_slot_from_one_that_can() {
    // Lanes along +x; the team's bots stand at x = -20, out of them, near the spots at the origin.
    let lane = |at: Vec3| [angle_xz(at, at + Vec3::new(30.0, 0.0, 0.0)), angle_xz(at, at + Vec3::new(30.0, 0.0, 1.0))];
    let spot = |id, at: Vec3, shooter| HeldLine { shooter, ..line(id, at, &lane(at)) };
    let far = Vec3::new(0.0, 0.0, 500.0);
    let mates: Vec<Mate> = (10..16).map(|place| Mate { place, feet: Vec3::new(-20.0, 0.0, place as f32), busy: None, playing: None, offer: None }).collect();
    let team = JobTeam { mates: &mates, size: 12, objective_areas: &[], breach_roles: 0, flank_from: None, role_offer: false, strongest_first: false, spot: &any_spot };
    let ids = |jobs: &[Job]| jobs.iter().map(|j| j.spot).collect::<Vec<_>>();
    // A far spot first in the list: both slots still go to the spots the bots can reach.
    let held = [spot(2, far, 8), spot(3, at(0.0), 9), spot(4, Vec3::new(0.0, 0.0, 30.0), 10)];
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let before = counted()[Count::JobNotOpened as usize];
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team, &unheld, 1_000);
    assert_eq!(ids(&jobs), [3, 4]);
    assert_eq!(counted()[Count::JobNotOpened as usize] - before, 1, "the far spot, once this tick");
    assert!(rested.is_empty(), "a spot never opened does not rest: {rested:?}");
    // Off (the old rule): the far spot holds a slot through the tick, and only one job opens.
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::ThenDropped, &team, &unheld, 1_000);
    assert_eq!(ids(&jobs), [3]);
    // A camper who moved: his first spot out of reach does not take his one job from the second.
    let held = [spot(5, far, 7), spot(6, at(0.0), 7)];
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &held, &held, Opening::Staffed, &team, &unheld, 1_000);
    assert_eq!(ids(&jobs), [6]);
}

#[test]
fn a_role_goes_to_no_bot_in_a_held_line_of_one_kill() {
    // The hold (two kills) at the origin, lanes along +x; a line of one kill from (-40, 0, 0) along +x covers the bot
    // nearest the hold (12 m), which K1 keeps its routes out of as well.
    let hold = line(4, at(0.0), &[angle_xz(at(0.0), at(30.0)), angle_xz(at(0.0), Vec3::new(30.0, 0.0, 1.0))]);
    let from = Vec3::new(-40.0, 0.0, 0.0);
    let one = line(9, from, &[angle_xz(from, Vec3::new(-10.0, 0.0, 0.0))]);
    let mate = |place, x: f32, z: f32| Mate { place, feet: Vec3::new(x, 0.0, z), busy: None, playing: None, offer: None };
    let mates = [mate(1, -12.0, 0.0), mate(2, -10.0, 30.0), mate(3, -10.0, -30.0)];
    let team = JobTeam { mates: &mates, size: 10, objective_areas: &[], breach_roles: 0, flank_from: None, role_offer: false, strongest_first: false, spot: &any_spot };
    let (holds, lanes) = ([hold.clone()], [hold, one]);
    assert!(lanes[1].covers(mates[0].feet), "the test's bot stands in the one-kill line");
    assert!(!lanes.iter().any(|l| l.covers(mates[1].feet) || l.covers(mates[2].feet)), "the others in none");
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    jobs_tick(&mut jobs, &mut rested, &holds, &lanes, Opening::Staffed, &team, &unheld, 1_000);
    let given: Vec<Place> = jobs.iter().flat_map(|j| [j.flanker, j.pinner]).flatten().map(|h| h.place).collect();
    assert!(!given.contains(&1), "{given:?}");
    assert_eq!(given.len(), 2, "{given:?}");
}

#[test]
fn a_held_spot_gets_a_flanker_and_a_pinner_out_of_its_lanes() {
    let held = vec![line(4, at(0.0), &[angle_xz(at(0.0), at(30.0))])];
    let mate = |place, x: f32, z: f32, busy| Mate { place, feet: Vec3::new(x, 0.0, z), busy, playing: None, offer: None };
    let mates = [
        // In his lane: not chosen.
        mate(1, 20.0, 0.0, None),
        mate(2, 0.0, 30.0, None),
        mate(3, -10.0, 40.0, None),
        // Carrying: not free.
        mate(5, 0.0, 10.0, Some(Busy::Carrier)),
        // Too far.
        mate(6, 0.0, 95.0, None),
    ];
    let holders = |jobs: &[Job]| (jobs[0].flanker.map(|h| h.place), jobs[0].pinner.map(|h| h.place));
    let tick = |jobs: &mut Vec<Job>, rested: &mut Vec<(u32, u32)>, held: &[HeldLine], mates: &[Mate], now| {
        jobs_tick(jobs, rested, held, held, Opening::Staffed, &JobTeam { mates, size: 10, objective_areas: &[], breach_roles: 0, flank_from: None, role_offer: false, strongest_first: false, spot: &any_spot }, &unheld, now)
    };
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    let events = tick(&mut jobs, &mut rested, &held, &mates, 1_000);
    assert_eq!(holders(&jobs), (Some(2), Some(3)));
    assert_eq!(events.len(), 2, "{events:?}");
    // Both take their plays: kept past the start time.
    let playing = [
        Mate { playing: Some((Role::Flanker, 4)), ..mates[1] },
        Mate { playing: Some((Role::Pinner, 4)), ..mates[2] },
        mates[0],
        mate(8, 5.0, -20.0, None),
    ];
    tick(&mut jobs, &mut rested, &held, &playing, 1_000 + JOB_START_MS + 1);
    assert_eq!(holders(&jobs), (Some(2), Some(3)));
    // The pinner starts carrying: it lets the role go and another takes it.
    let carrying = [playing[0], Mate { busy: Some(Busy::Carrier), ..playing[1] }, playing[2], playing[3]];
    let events = tick(&mut jobs, &mut rested, &held, &carrying, 7_000);
    assert_eq!(holders(&jobs), (Some(2), Some(8)));
    assert!(events.contains(&JobEvent::Passed { spot: 4, role: Role::Pinner, place: 3, why: PassedWhy::NotFree(Busy::Carrier) }), "{events:?}");
    // The new pinner never takes the play: it lets it go after the start
    // time and is not offered it again; nobody else is free: the flanker holds on.
    let events = tick(&mut jobs, &mut rested, &held, &carrying, 7_000 + JOB_START_MS);
    assert_eq!(holders(&jobs), (Some(2), None));
    assert!(events.contains(&JobEvent::Passed { spot: 4, role: Role::Pinner, place: 8, why: PassedWhy::NoPlay }), "{events:?}");
    // The flanker goes down (no longer among the mates): the job ends at
    // once, nobody is sent after him, and the spot rests.
    let fewer = [playing[1], playing[2], playing[3]];
    let events = tick(&mut jobs, &mut rested, &held, &fewer, 8_000);
    assert!(jobs.is_empty(), "{jobs:?}");
    assert_eq!(
        events,
        vec![JobEvent::Ended { spot: 4, shooter: 7, end: JobEnd::HolderDown { role: Role::Flanker, place: 2 }, life_ms: 7_000 }]
    );
    assert!(tick(&mut jobs, &mut rested, &held, &mates, 8_000 + JOB_REST_MS - 1).is_empty(), "resting");
    // Held again after its rest; then no longer held: it ends with the reason given.
    tick(&mut jobs, &mut rested, &held, &mates, 8_000 + JOB_REST_MS);
    assert_eq!(jobs.len(), 1);
    let events = tick(&mut jobs, &mut rested, &[], &mates, 30_000);
    assert!(jobs.is_empty());
    assert_eq!(events, vec![JobEvent::Ended { spot: 4, shooter: 7, end: JobEnd::Faded, life_ms: 2_000 }]);
    // A job runs out.
    tick(&mut jobs, &mut rested, &held, &mates, 30_000 + JOB_REST_MS);
    let events = tick(&mut jobs, &mut rested, &held, &playing, 30_000 + JOB_REST_MS + JOB_MS);
    assert!(jobs.is_empty() && events.iter().any(|e| matches!(e, JobEvent::Ended { end: JobEnd::Time, .. })), "{events:?}");
    // Nobody to hold it: no job is opened at all.
    let (mut jobs, mut rested) = (Vec::new(), Vec::new());
    assert!(tick(&mut jobs, &mut rested, &held, &[mates[3], mates[4]], 1_000).is_empty());
    assert!(jobs.is_empty() && rested.is_empty());
    let picture = Picture {
        held: held.clone(),
        jobs: vec![Job {
            spot: 4,
            objective: false,
            shooter: 0,
            since: 0,
            flanker: Some(Holder { place: 2, since: 0 }),
            pinner: None,
            passed: Vec::new(),
        }],
        sniper_regions: Vec::new(),
        snipers: Vec::new(),
        concede: Default::default(),
    };
    assert!(matches!(picture.job_of(2), Some((_, Role::Flanker, l)) if l.id == 4));
    assert!(picture.job_of(3).is_none());
    assert!(picture.line_at(at(30.0)).is_some() && picture.line(4).is_some() && picture.line_by_spot(at(0.0)).is_some());
}

/// As it was (c3dc7241): every lane's apex is the spot's first point,
/// each bearing taken from its own kill's place; and a kill adds to the
/// first spot within reach, not the nearest.
#[test]
fn the_point_model_casts_and_merges_as_before() {
    // Kills from (0, 0) and (5, 0): the second's victim due +z of its
    // shooter, so its bearing is 0 from there.
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 500, OLD);
    spots.died(Vec3::new(5.0, 0.0, 30.0), 7, at(5.0), 0, 600, OLD);
    assert_eq!(spots.spots.len(), 1);
    let s = &spots.spots[0];
    assert_eq!(s.at, at(0.0));
    let lanes = s.lanes(OLD);
    assert!(lanes.iter().all(|&(apex, _)| apex == at(0.0)), "{lanes:?}");
    assert!(lanes[1].1.abs() < 1e-5, "bearing from its own kill's place: {lanes:?}");
    // So a point due +z of the spot is in the second lane, as it was.
    let line = &spots.held_lines(600, OLD)[0];
    assert!(line.covers(Vec3::new(0.0, 0.0, 20.0)));
    // The merge: spots at 0 and 9, a kill at 5 adds to the first.
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 0, OLD);
    spots.died(at(40.0), 7, at(9.0), 0, 0, OLD);
    assert_eq!(spots.spots.len(), 2);
    spots.died(at(35.0), 7, at(5.0), 0, 0, OLD);
    assert_eq!(spots.spots[0].kill_count(), 2, "the first in the list");
    // The area model: the nearest.
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 0, 0, NEW);
    spots.died(at(60.0), 7, at(12.0), 0, 0, NEW);
    spots.died(at(50.0), 7, at(8.0), 0, 0, NEW);
    assert_eq!(spots.spots[1].kill_count(), 2, "the nearest");
}

#[test]
fn the_costed_corridor_goes_round_covered_regions_when_they_cost() {
    use crate::v026g::bots::tactics::tests::field_with;
    use mapdata::regions::Regions;
    // An 80 x 40 m field, a wall at x 40 from z 0 to 25: the way from
    // (10, 5) to (70, 5) goes through the gap, z 25 to 40.
    let world = field_with(|_| {});
    let grid = &world.grid;
    let regions = std::sync::Arc::new(Regions::build(grid, None));
    let (a, b) = (grid.locate(Vec3::new(10.0, 0.0, 5.0), 1.5).unwrap(), grid.locate(Vec3::new(70.0, 0.0, 5.0), 1.5).unwrap());
    // The near half of the gap covered.
    let lane: Vec<u32> = (0..regions.len() as u32)
        .filter(|&r| {
            let m = grid.position(regions.middle(r));
            (30.0..50.0).contains(&m.x) && (24.0..31.0).contains(&m.z)
        })
        .collect();
    assert!(!lane.is_empty());
    let of = regions.clone();
    let covered = Covered::build(lane.clone(), regions.len(), std::sync::Arc::new(move |n| of.of(n)));
    let lanes = |free| LaneMap { grid, regions: &regions, covered: &covered, free };
    let room = |cost| costed_corridor(&lanes(&[]), regions.of(a), regions.of(b), cost, |_| true).unwrap();
    let through = room(0.0);
    let round = room(100.0);
    assert!(lane.iter().any(|&r| through[r as usize]), "free to go through, it does");
    assert!(lane.iter().all(|&r| !round[r as usize]), "costly: round them");
    assert!(round[regions.of(a) as usize] && round[regions.of(b) as usize]);
    // A free region is no cost.
    let freed = costed_corridor(&lanes(&lane), regions.of(a), regions.of(b), 100.0, |_| true).unwrap();
    assert!(lane.iter().any(|&r| freed[r as usize]));
    // A route kept to that room never steps into the lane.
    let filter = crate::v026g::bots::route_filter::RouteFilter::open()
        .keeping_to(std::sync::Arc::new(round), { let of = regions.clone(); std::sync::Arc::new(move |n| of.of(n)) });
    let ground = crate::v026g::bots::path::Ground { grid, regions: &regions, hot: &mapdata::grid::HotIndex::for_grid(grid) };
    let route = crate::v026g::bots::path::plan_in(ground, a, b, |n| filter.floor_open(grid, n), |r| filter.region_open(r)).unwrap();
    assert!(route.points().iter().all(|p| !covered.exposed_at(grid, p.at)), "{route:?}");
}

#[test]
fn camper_relocation_expires_ghost_spot_on_distance_or_floor_change() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 500, 1_000, NEW);
    spots.died(at(35.0), 7, at(0.0), 1_500, 2_000, NEW);
    assert_eq!(spots.held(2_500).count(), 1);
    let ver_before = spots.version;
    // Stale sighting older than the latest kill (2_000 ms) must not vacate the fresh spot.
    spots.shooter_sensed(7, at(30.0), 1_800, NEW);
    assert_eq!(spots.held(2_500).count(), 1);
    // Fresh sighting > AREA_M (10 m) away vacates the ghost angle immediately.
    spots.shooter_sensed(7, at(15.0), 3_000, NEW);
    assert_eq!(spots.held(3_500).count(), 0, "ghost spot vacated once shooter sensed 15 m away");
    assert_ne!(spots.version, ver_before, "version bumped so routes drop the vacated lane");
    // Returning onto the spot re-holds it.
    spots.shooter_sensed(7, at(2.0), 4_000, NEW);
    assert_eq!(spots.held(4_500).count(), 1);

    // Floor change (|dy| >= RELOCATE_DY_M = 2.5 m) at the same XZ also vacates the ghost spot.
    let mut vertical = ThreatSpots::default();
    vertical.died(at(30.0), 9, Vec3::new(0.0, 0.0, 0.0), 500, 1_000, NEW);
    vertical.died(at(35.0), 9, Vec3::new(0.0, 0.0, 0.0), 1_500, 2_000, NEW);
    assert_eq!(vertical.held(2_500).count(), 1);
    vertical.shooter_sensed(9, Vec3::new(1.0, 3.0, 0.0), 3_000, NEW);
    assert_eq!(vertical.held(3_500).count(), 0, "different storey (dy=3 m) vacates old floor spot");
}

#[test]
fn quiet_and_looked_empty_spots_decay_faster_in_tick() {
    let eyes = Line { blind: vec![] };
    // Two-kill spot with zero activity decays out of held status shortly after QUIET_DECAY_AFTER_MS (25 s).
    let mut quiet = ThreatSpots::default();
    quiet.died(at(30.0), 7, at(0.0), 0, 1_000, NEW);
    quiet.died(at(35.0), 7, at(0.0), 500, 1_000, NEW);
    quiet.tick(2_000, &[], &[], &eyes, NEW);
    assert_eq!(quiet.held(2_000).count(), 1);
    quiet.tick(1_000 + QUIET_DECAY_AFTER_MS, &[], &[], &eyes, NEW);
    assert_eq!(quiet.held(1_000 + QUIET_DECAY_AFTER_MS).count(), 1, "still held at quiet threshold");
    quiet.tick(1_000 + QUIET_DECAY_AFTER_MS + 12_000, &[], &[], &eyes, NEW);
    assert_eq!(
        quiet.held(1_000 + QUIET_DECAY_AFTER_MS + 12_000).count(),
        0,
        "quiet 2-kill spot decays out of held status by ~37 s instead of 60 s"
    );

    // Spot briefly looked at empty by a teammate (1 tick < CLEAR_MS) decays even faster (after 15 s).
    let mut looked = ThreatSpots::default();
    looked.died(at(30.0), 7, at(0.0), 0, 1_000, NEW);
    looked.died(at(35.0), 7, at(0.0), 500, 1_000, NEW);
    // Single brief glance at 5 s (not long enough for CLEAR_MS = 3 s).
    looked.tick(5_000, &[Watcher::around(at(15.0))], &[], &eyes, NEW);
    // Watcher walks away.
    looked.tick(6_000, &[], &[], &eyes, NEW);
    assert_eq!(looked.held(6_000).count(), 1);
    // By 1_000 + 15_000 + 12_000 = 28 s it is already unheld, earlier than an unlooked spot!
    looked.tick(1_000 + LOOKED_EMPTY_DECAY_AFTER_MS + 12_000, &[], &[], &eyes, NEW);
    assert_eq!(
        looked.held(1_000 + LOOKED_EMPTY_DECAY_AFTER_MS + 12_000).count(),
        0,
        "briefly looked-empty spot decays faster than an unlooked spot"
    );
}

#[test]
fn note_flushed_opens_post_blast_window_after_fuse_and_expires() {
    let mut spots = ThreatSpots::default();
    spots.died(at(30.0), 7, at(0.0), 500, 1_000, NEW);
    spots.died(at(35.0), 7, at(0.0), 1_500, 2_000, NEW);
    let id = spots.spots[0].id;
    // Exact blast_at = 13_200 (e.g. pressed at 10_000 + 3_200 fuse, whether quick-thrown or cooked).
    let blast = 13_200;
    assert!(spots.note_flushed(id, blast));
    let lines = spots.held_lines(10_500, NEW);
    assert_eq!(lines[0].flushed_from, blast + FLUSH_SAFETY_MS);
    assert_eq!(lines[0].flushed_until, blast + FLUSH_POST_BLAST_MS);
    // Before and right at detonation: flush_active is true, is_flushed (swing window) is false.
    assert!(lines[0].flush_active(11_000));
    assert!(!lines[0].is_flushed(11_000), "do not swing into own frag during fuse");
    assert!(lines[0].flush_active(blast));
    assert!(!lines[0].is_flushed(blast), "do not swing at exact detonation tick");
    assert!(!lines[0].is_flushed(blast + FLUSH_SAFETY_MS - 1));
    // Post-blast displacement window [blast + FLUSH_SAFETY_MS, blast + FLUSH_POST_BLAST_MS): is_flushed is true.
    assert!(lines[0].is_flushed(blast + FLUSH_SAFETY_MS));
    assert!(lines[0].is_flushed(blast + 2_000));
    // After expiry: both false.
    assert!(!lines[0].is_flushed(blast + FLUSH_POST_BLAST_MS));
    assert!(!lines[0].flush_active(blast + FLUSH_POST_BLAST_MS));
    let pic = Picture { held: lines, ..Default::default() };
    assert!(!pic.is_shooter_flushed(7, blast));
    assert!(pic.is_shooter_flushed(7, blast + FLUSH_SAFETY_MS));
    assert!(!pic.is_shooter_flushed(8, blast + FLUSH_SAFETY_MS));
}

#[test]
fn covered_floors_follow_their_regions() {
    let covered = Covered::build(vec![2, 2, 5], 6, std::sync::Arc::new(|n| n / 2));
    assert!(covered.region(2) && covered.region(5) && !covered.region(3));

    assert!(covered.floor(4) && covered.floor(5) && !covered.floor(6) && !covered.floor(99));
    assert_eq!(covered.regions(), &[2, 5]);
}

#[test]
fn enemy_wipe_window_halves_threat_rested_cooldown() {
    let started = 10_000;
    let nominal_until = started + JOB_REST_MS; // 30_000
    assert_eq!(wipe_effective_until(nominal_until, JOB_REST_MS, 0.34), nominal_until);
    assert_eq!(wipe_effective_until(nominal_until, JOB_REST_MS, 0.35), started + JOB_REST_MS / 2);
    assert!(wipe_effective_until(5_000, JOB_REST_MS, 0.50) <= 5_000);

    let mut rested_calm = vec![(7, nominal_until)];
    retain_rested(&mut rested_calm, started + JOB_REST_MS / 2, 0.34);
    assert_eq!(rested_calm, vec![(7, nominal_until)], "below 0.35 keeps full 20 s rest");

    let mut rested_early = vec![(7, nominal_until)];
    retain_rested(&mut rested_early, started + JOB_REST_MS / 2 - 1, 0.50);
    assert_eq!(rested_early, vec![(7, nominal_until)], "before 10 s still rests");

    let mut rested_wipe = vec![(7, nominal_until)];
    retain_rested(&mut rested_wipe, started + JOB_REST_MS / 2, 0.35);
    assert!(rested_wipe.is_empty(), "wipe window halves 20 s threat.rested to 10 s");
}
