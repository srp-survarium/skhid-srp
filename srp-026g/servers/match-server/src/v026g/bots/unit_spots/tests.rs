use super::*;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::plays::tests::Scenario;
use research_rule::{ShapeKind, prepare};

/// Three units on the test field (80 x 40 m, side 0 spawning on the left, side 1 on the right): A a 3 m sphere, B a
/// 4 x 2 m box, C a 3 m cylinder.
pub(crate) fn field_units() -> Params {
    let mut p = Params::ZERO;
    p.capture_count = 1;
    p.capture_ms[0] = 20_000;
    p.owned_count = 1;
    p.points_rate[0] = 375;
    p.target = 100 * research_rule::MICRO;
    p.reach = 0.38;
    p.half_height = 0.9;
    p.zone_count = 3;
    let shapes = [(ShapeKind::Sphere, 25.0, [3.0, 0.0, 0.0]), (ShapeKind::Box, 40.0, [4.0, 2.0, 2.0]), (ShapeKind::Cylinder, 55.0, [3.0, 2.0, 0.0])];
    for (z, (kind, x, half)) in shapes.into_iter().enumerate() {
        let def = &mut p.zones[z];
        def.cp_id = z as u32;
        def.position = [x, 0.0, 20.0];
        def.shape_count = 1;
        let shape = &mut def.shapes[0];
        shape.kind = kind;
        shape.centre = [x, 0.5, 20.0];
        shape.axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        shape.half = half;
    }
    assert!(prepare(&mut p, 500));
    p
}

/// On the open field every unit has stands inside it (both capsules), watch spots in the band that see the station, and
/// both sides reach the stands; the stands are inside and the watch spots outside the unit.
#[test]
fn every_unit_has_stands_inside_and_watch_spots_around_it() {
    let s = Scenario::field(Mode::Teams(TeamMode::Research));
    let units = field_units();
    let spots = UnitSpots::build(&s.tactics, &units);
    assert_eq!(spots.units().len(), 3);
    for (z, unit) in spots.units().iter().enumerate() {
        assert!(!unit.stands.is_empty(), "unit {z}");
        assert!(!unit.watches.is_empty(), "unit {z}");
        for stand in &unit.stands {
            assert!(research_rule::inside(&units, z, &stand.at.to_array(), HALF_CROUCHED_M), "unit {z} {stand:?}");
        }
        for watch in &unit.watches {
            assert!(!research_rule::inside(&units, z, &watch.at.to_array(), units.half_height), "unit {z} {watch:?}");
        }
        assert!(unit.watches.iter().any(|watch| watch.sees_station), "unit {z}");
        assert!(unit.stands.iter().all(|stand| stand.ground == Ground::Clear), "unit {z}: no zone on the field");
    }
    let line = spots.check(&s.tactics, &units).unwrap();
    assert!(line.starts_with("unit A: "), "{line}");
}

/// A run a few floors at a time makes what a run at once makes.
#[test]
fn a_build_in_slices_makes_what_one_at_once_does() {
    let s = Scenario::field(Mode::Teams(TeamMode::Research));
    let units = field_units();
    let whole = UnitSpots::build(&s.tactics, &units);
    let mut build = UnitSpotsBuild::begin(&units);
    let mut runs = 0;
    let sliced = loop {
        runs += 1;
        let mut floors = 50;
        if let Some(made) = build.run(&s.tactics, &mut floors) {
            break made;
        }
    };
    assert_eq!(sliced, whole);
    assert!(runs > 3, "{runs}");
    assert!(build.looked() > 0);
}

/// A unit off every floor has no stand: the build check names it.
#[test]
fn a_unit_with_no_stand_fails_the_check() {
    let s = Scenario::field(Mode::Teams(TeamMode::Research));
    let mut units = field_units();
    units.zones[1].position = [40.0, 30.0, 20.0];
    units.zones[1].shapes[0].centre = [40.0, 30.0, 20.0];
    let why = UnitSpots::build(&s.tactics, &units).check(&s.tactics, &units).unwrap_err();
    assert!(why.starts_with("unit B: 0 stands"), "{why}");
    assert!(why.contains("0 floors hold a body inside the unit"), "{why}");
}

/// The test field with a damage zone round unit B (a 6 m sphere over its station) hitting `damage` (none: no known
/// hit).
pub(crate) fn zone_over_b(damage: Option<mapdata::Damage>) -> Scenario {
    use mapdata::{Rotation, Shape, Zone, ZoneKind};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Research));
    let world = crate::v026g::bots::tactics::tests::field_with(|map| {
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "toxic".into(),
            team: -1,
            position: Vec3::new(40.0, 0.0, 20.0),
            protection: None,
            damage_type: "toxic".into(),
            damage,
            shapes: vec![Shape {
                kind: mapdata::ShapeKind::Sphere,
                center: Vec3::new(40.0, 1.0, 20.0),
                rotation: Rotation::IDENTITY,
                half: Vec3::new(6.0, 6.0, 6.0),
            }],
        });
    });
    s.tactics = Tactics::new(world, 1.0);
    s
}

/// A unit in a damage zone: of no known hit (lethal to the bots' reckoning) on all match, B has no stand and the build
/// check names the zone; of a known hit, B's floors are its stands at a price ([`Ground::Priced`], as level_03/day_5's
/// unit C in toxic gas); switching (an anomaly on a timer), stands while it is off ([`Ground::Switching`]). Each time
/// the units off the zone keep stands under none.
#[test]
fn a_unit_in_a_zone_has_stands_only_at_a_known_hit_or_while_it_is_off() {
    let units = field_units();
    let s = zone_over_b(None);
    let why = UnitSpots::build(&s.tactics, &units).check(&s.tactics, &units).unwrap_err();
    assert!(why.starts_with("unit B: 0 stands"), "{why}");
    assert!(why.contains("0 off the walk from the spawns"), "{why}");
    assert!(why.contains("under zones on all match of no known hit [toxic (toxic, inf a second) on "), "{why}");
    let mut s = zone_over_b(Some(mapdata::Damage { max_hit: 0.5, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() }));
    let spots = UnitSpots::build(&s.tactics, &units);
    let b = &spots.units()[1];
    assert!(!b.stands.is_empty());
    assert!(
        b.stands.iter().all(|stand| matches!(stand.ground, Ground::Priced { hit_per_s } if hit_per_s > 0.0 && hit_per_s.is_finite())),
        "{:?}",
        b.stands[0]
    );
    assert!(spots.units()[0].stands.iter().all(|stand| stand.ground == Ground::Clear));
    let line = spots.check(&s.tactics, &units).unwrap();
    let n = b.stands.len();
    assert!(line.contains(&format!("unit B: {n} stands (0 under zones that switch, {n} under zones on all match;")), "{line}");
    s.tactics.hazards.zones[0].control = crate::v026g::bots::anomalies::Control::Timer;
    let spots = UnitSpots::build(&s.tactics, &units);
    let b = &spots.units()[1];
    assert_eq!(b.stands.len(), n);
    assert!(b.stands.iter().all(|stand| stand.ground == Ground::Switching), "{:?}", b.stands[0]);
    let line = spots.check(&s.tactics, &units).unwrap();
    assert!(line.contains(&format!("unit B: {n} stands ({n} under zones that switch, 0 under zones on all match;")), "{line}");
}

/// The map's load makes the units' spots after the use stands, in polls, as one build at once makes them; on a map
/// without units it makes none and its line says nothing of them.
#[test]
fn the_maps_load_makes_them_only_with_units() {
    use crate::v026g::bots::plays::memo::{LoadBudget, LoadUnits, MapLoad, Memo, stand_eyes};
    let mut s = Scenario::field(Mode::Teams(TeamMode::Research));
    let units = field_units();
    let load = |s: &mut Scenario, units: Option<&Params>| {
        let memo = Memo::default();
        let units = units.map(|params| LoadUnits { params: *params, priced_stands: 9 });
        let mut load = MapLoad::begin(&s.tactics, Vec::new(), stand_eyes(), 1.0, units);
        let mut polls = 0;
        while !load.run(&memo, &mut s.tactics, Some(LoadBudget::POLL), polls * 50) {
            polls += 1;
        }
        (memo.unit_spots().cloned(), load.done_line(&s.tactics))
    };
    let (made, line) = load(&mut s, Some(&units));
    assert_eq!(made, Some(UnitSpots::build(&s.tactics, &units)));
    assert!(line.contains("unit spots made in"), "{line}");
    let (none, line) = load(&mut s, None);
    assert_eq!(none, None);
    assert!(!line.contains("unit spots"), "{line}");
}

/// Every built Research map the game data names (`SRP_GAME_DATA`; the map files in `SRP_MAPDATA_DIR`, the built files in
/// one of the folders `SRP_MAPDATA_BUILT` lists, by `:`) passes the build check, as `srp-build-maps` runs it: each unit
/// has stands both sides reach. Prints each map's line.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built Research maps); run alone"]
fn the_built_research_maps_have_stands_both_sides_reach() {
    use crate::v026g::bots::maps::{AT_ONCE, AtLoad, KEEP};
    let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let tuning = crate::v026g::bots::tuning::LoadedTuning::from_env().unwrap().tuning().clone();
    let maps: Vec<_> = survarium::v026g::maps::all()
        .iter()
        .filter(|map| map.research.is_some() && dir.join(mapdata::format::file_name(map.project)).exists())
        .collect();
    assert!(!maps.is_empty(), "no Research map's file in {}", dir.display());
    let mut checked = 0;
    for map in maps {
        let units = map.research.expect("filtered");
        let (mut line, mut failed) = (None, Vec::new());
        for folder in built.split(':').filter(|folder| !folder.is_empty()) {
            let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(folder.into()), &tuning, AtLoad::Refuse);
            match check_built(&store, map.project, units) {
                Ok(made) => {
                    line = Some(made);
                    break;
                }
                Err(error) if error.starts_with(NOT_PREBUILT) => {}
                Err(error) => failed.push(error),
            }
        }
        assert!(failed.is_empty(), "{} (map {}): {failed:?}", map.project, map.id);
        match line {
            Some(line) => {
                eprintln!("{} (map {}): {line}", map.project, map.id);
                checked += 1;
            }
            None => eprintln!("{} (map {}): built in none of the folders", map.project, map.id),
        }
    }
    assert!(checked > 0, "no built Research map checked");
}
