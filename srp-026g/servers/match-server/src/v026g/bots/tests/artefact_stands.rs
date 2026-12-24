//! Which places of Catch the Artifact's artefact on the real maps have a stand a bot can walk to: the config's places are proven only
//! to be taken from by a player (`scripts/mode-maps/pickup.py`), who may climb where the bots' grid has no way, and walk into a zone
//! that hurts him. An artefact drawn at a place no bot goes to lies there till it returns elsewhere, unless a player fetches it.
//!
//! `SRP_MAPDATA_DIR=<the lone modes' dumps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test
//! -p match-server --release every_artefacts_place -- --ignored --nocapture` (with the bench's `offered.env`, so the grids are the
//! bench's).

use survarium::v026g::maps::{self, GameMode, SOLO_TEAM};

use super::super::anomalies::Anomalies;
use super::super::plays::grab;
use super::*;

/// A place is reached from a spawn point when a way leads there past the zones that are on all match or that whoever enters puts on
/// (`Hazard::switches` tells them from the others); from this share of a map's points at least.
const POINTS_SHARE: f32 = 0.9;

/// The places no bot goes to, metres rounded. Most lie in a zone that is on all match, level_02's second in the fruit cloud, which whoever
/// enters puts on; level_08's and those of the S.T.A.L.K.E.R. maps (v010b) have no stand. level_03's [-45, 6, 20] is none of them: its electric core is on for a second in every 21.
const SHUT: [(&str, [i32; 3]); 12] = [
    ("level_01/day_8", [-16, 14, -12]),
    ("level_01/day_8", [-6, 13, 11]),
    ("level_02/day_8", [-2, 25, 106]),
    ("level_02/day_8", [15, 10, 106]),
    ("level_03/day_8", [42, -3, -62]),
    ("level_04/day_8", [15, 3, -13]),
    ("level_05/day_8", [-1, 3, -9]),
    ("level_06/day_8", [22, 30, 126]),
    ("level_08/day_8", [3, 36, 59]),
    ("v010b_cs_mp_firestation/day_8", [-68, 16, 47]),
    ("v010b_cs_mp_firestation/day_8", [-24, 5, -18]),
    ("v010b_cs_mp_military_1/day_8", [7, -9, -46]),
];

/// The bots' map of `project` as the bench has it, with the clocks of its zones; none without its file in `dir`.
fn tactics_of(dir: &std::path::Path, project: &str) -> Option<tactics::Tactics> {
    let bytes = std::fs::read(dir.join(mapdata::format::file_name(project))).ok()?;
    let t = super::bench::bench_tuning();
    let map_file = {
        let mut digest = mapdata::digest::Digest::new();
        digest.bytes(&bytes);
        digest.finish()
    };
    let extras = mapdata::GridExtras {
        wall_clearance: t.needs_wall_clearance(),
        open_sides: t.needs_open_sides(),
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    };
    let data = mapdata::MapData::from_bytes(&bytes).unwrap();
    let world = Arc::new(super::grid_cache::world(data, map_file, mapdata::CELL, t.grid_body(), extras));
    let cores = Anomalies::new(&world.map, 0x8000_0042);
    let mut tactics = tactics::Tactics::new(world, 1.0);
    // Which zones ever switch off is known from their cores alone.
    tactics.hazards.attach(cores);
    Some(tactics)
}

/// What the bots' stands of an artefact are to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToTheBots {
    /// The rule gives it to nobody from anywhere: the bots have the level wrong there, for a person took it.
    OutOfSight,
    /// There is none, though a man takes it from somewhere.
    NoStand,
    /// Every one lies in a zone.
    InZones,
    /// Some a bot may stand on whenever it comes.
    Open,
}

/// The takes a person made in four live matches of 23 December 2026 while the bots near by were offered none: the map, where it lay, and
/// what the bots' stands were. The walk of the bench's stand-in is the bots' drive, which goes to none of these places, so no cell of the
/// bench replays them.
const PERSONS_TAKES: [(&str, [f32; 3], ToTheBots); 3] = [
    // In a zone that kills.
    ("level_02/day_8", [40.331, 13.135, 135.337], ToTheBots::InZones),
    // At the foot of a platform, from the platform's edge.
    ("level_08/day_8", [30.907, 32.109, 15.252], ToTheBots::NoStand),
    // On open ground, under something that stops bullets and sight and not the use key's ray.
    ("level_07/day_8", [-30.941, 21.471, 25.425], ToTheBots::Open),
];

/// The test of [`grab::stands`] that says no to a man on a floor near the artefact, the first that does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SaysNo {
    /// The bots walk on no such floor.
    NoWalk,
    /// The drive ends no walk on it.
    Lip,
    /// The view at the artefact's middle is steeper than a body looks.
    Steep,
    /// The mode's rule, by that view.
    Eye,
    /// The rule, by that view from as far behind as a walk to the floor may end.
    Behind,
}

/// A man who stands or crouches at `feet`, before the artefact lying at `at`.
struct Man<'a> {
    tactics: &'a tactics::Tactics,
    rule: &'static catch_battery_rule::Params,
    at: Vec3,
    feet: Vec3,
    crouch: bool,
}

impl Man<'_> {
    /// From his eye to the artefact's middle.
    fn to(&self) -> Vec3 {
        self.at - super::super::view::still_eye(self.feet, self.crouch)
    }

    /// How steep that is, radians above the horizontal.
    fn elevation(&self) -> f32 {
        let to = self.to();
        to.y.atan2(to.x.hypot(to.z))
    }

    /// His view towards it, no lower than a body looks.
    fn held_view(&self) -> Vec3 {
        let steepest = super::super::pitch::Pitch::limits().0;
        let (to, (up, level)) = (self.to(), self.elevation().max(steepest).sin_cos());
        let flat = to.x.hypot(to.z).max(1e-6);
        Vec3::new(to.x / flat * level, up, to.z / flat * level)
    }

    /// Whether the rule gives it to him by the view `forward` (unit): from his eye, and from as far behind as a walk to his floor may end.
    fn takes(&self, forward: Vec3) -> [bool; 2] {
        /// `grab::AT_STAND_M`.
        const BEHIND_M: f32 = 0.3;
        let eye = super::super::view::still_eye(self.feet, self.crouch);
        [0.0, BEHIND_M].map(|behind| grab::view_takes(self.rule, &self.tactics.world.grid, eye - forward * behind, forward, self.at))
    }

    /// How far the level lets him see on his way to its middle, for the print.
    fn sees(&self) -> String {
        let (to, eye) = (self.to(), super::super::view::still_eye(self.feet, self.crouch));
        let far = to.length();
        match self.tactics.world.grid.walkers_level_along(eye, to * (1.0 / far), far) {
            Some(hit) => format!(" (sees {hit:.2} of {far:.2} m, to {:.2} m over it)", (eye + to * (hit / far)).y - self.at.y),
            None => format!(" (sees all of {far:.2} m)"),
        }
    }

    fn says_no(&self) -> Option<SaysNo> {
        let grid = &self.tactics.world.grid;
        let steepest = super::super::pitch::Pitch::limits().0;
        let to = self.to();
        let [eye, behind] = self.takes(to * (1.0 / to.length()));
        let tests = [
            (SaysNo::NoWalk, grid.locate(self.feet, 0.1).is_some_and(|floor| self.tactics.walkable(floor))),
            (SaysNo::Lip, super::super::path::off_lip(grid, self.feet).is_none()),
            (SaysNo::Steep, self.elevation() > steepest),
            (SaysNo::Eye, eye),
            (SaysNo::Behind, behind),
        ];
        tests.into_iter().find(|&(_, passes)| !passes).map(|(test, _)| test)
    }
}

/// Every floor in reach of the artefact lying at `at`, the nearest first, printed with what says no to a man who stands and to one who
/// crouches there, and with what the rule says to a view that goes no lower than a body looks; then how many floors each test keeps.
fn print_the_floors(tactics: &tactics::Tactics, rule: &'static catch_battery_rule::Params, at: Vec3) {
    let (grid, r) = (&tactics.world.grid, catch_battery_rule::REACH);
    let mut floors: Vec<Vec3> = grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r]).map(|floor| grid.position(floor)).collect();
    floors.sort_by(|a, b| a.distance_xz(at).total_cmp(&b.distance_xz(at)));
    let (mut kept, mut passed) = (std::collections::BTreeMap::new(), Vec::new());
    for feet in floors {
        let men = [false, true].map(|crouch| Man { tactics, rule, at, feet, crouch });
        let told = men.each_ref().map(|man| {
            let says_no = man.says_no();
            let sees = match says_no {
                Some(SaysNo::Eye | SaysNo::Behind) => man.sees(),
                Some(SaysNo::NoWalk | SaysNo::Lip | SaysNo::Steep) | None => String::new(),
            };
            *kept.entry((man.crouch, says_no)).or_insert(0) += 1;
            if says_no.is_none() {
                passed.push(feet.to_array());
            }
            let word = says_no.map_or("passes".to_owned(), |test| format!("{test:?}"));
            let held = match man.takes(man.held_view()) {
                [true, true] => "takes it",
                [true, false] => "takes it from the eye alone",
                [false, _] => "does not",
            };
            format!("{:.0} deg, {word}{sees}, the view held {held}", man.elevation().to_degrees())
        });
        let (from_it, over_it) = (feet.distance_xz(at), feet.y - at.y);
        println!(
            "    ({:.2}, {:.2}, {:.2}) {from_it:.2} m off, {over_it:+.2} m: stands: {}; crouches: {}",
            feet.x, feet.y, feet.z, told[0], told[1]
        );
    }
    println!("  kept by (crouches, the test): {kept:?}");
    // What is told here is what the bots go by.
    let mut stands: Vec<_> = grab::stands(tactics, rule, at).iter().map(|stand| stand.feet.to_array()).collect();
    for feet in [&mut stands, &mut passed] {
        feet.sort_by(|a, b| a.partial_cmp(b).expect("a floor's place"));
    }
    assert_eq!(stands, passed);
}

/// What the cheapest walk in a line through the zones to one of the bots' stands of the artefact at `at` costs a body at full health, there
/// and back with no stay, bare and in the bots' kits: which of them bear it at what a walk to a last battery may cost.
fn print_the_crossing(tactics: &tactics::Tactics, rule: &catch_battery_rule::Params, at: Vec3) {
    use super::super::plays::collect::crossing_to;
    use super::super::pools::Pools;
    use super::super::tuning::ZoneErrand;
    use super::super::zone_cost::{Budget, ZoneArmour};
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
    let tuning = super::bench::bench_tuning();
    let hurt = super::super::hazards::HurtTest::of(&tuning.hazard, tactics.world.grid.body().radius);
    let spend = tuning.take.zone_take.spend.spend(ZoneErrand::Take { outside: 0 });
    let stands = grab::stands(tactics, rule, at);
    let mut worn = vec![("bare".to_owned(), Arc::new(ZoneArmour::default()))];
    for tier in [BotTier::Low, BotTier::Mid, BotTier::High] {
        for role in BotRole::ALL {
            let profile = bot_profile(0, 0, role, BotEquipment::of(tier, RusherKits::owners()));
            let kits = 0..profile.kits.len();
            worn.extend(kits.map(|k| (format!("{tier:?} {role:?} {k}"), Arc::new(crate::v026g::game::zone_armour_of(&profile, k)))));
        }
    }
    let of_kits = worn.len() - 1;
    let (mut borne, mut least) = (0, None);
    for (name, armour) in worn {
        let crossings = stands.iter().filter_map(|stand| crossing_to(tactics, stand.feet, None, 0.0, Some(&*armour), hurt).map(|way| (stand, way)));
        let ways: Vec<_> = crossings.collect();
        let cheapest = ways.iter().min_by(|a, b| a.1.stay_cost(0.0).most().total_cmp(&b.1.stay_cost(0.0).most()));
        let Some((stand, way)) = cheapest else {
            println!("    no straight walk from a dry floor to any of its {} stands", stands.len());
            return;
        };
        let budget = Budget::of_bot(1.0, Some(Pools::FULL), &armour);
        let bears = way.bears_stay(&budget, 0.0, spend);
        let cost = way.stay_cost(0.0);
        if name == "bare" {
            println!("    {} of {} stands have a straight walk to them; bare, to {:?}: {cost:?}, borne {bears}", ways.len(), stands.len(), stand.feet);
        } else {
            borne += usize::from(bears);
            if least.as_ref().is_none_or(|&(_, most)| cost.most() < most) {
                least = Some((name, cost.most()));
            }
        }
    }
    println!("    borne in {borne} of the {of_kits} kits (at most {} of a pool, {} left); the least is lost in {least:?}", spend.share, spend.left);
}

/// The places round the artefact lying at `at`, a hand's breadth apart, on whatever ground is there, from which the mode's rule gives it to a
/// man who stands or crouches there: by the view at its middle, and by a view at some part of it.
fn places_to_take_it_from(tactics: &tactics::Tactics, rule: &catch_battery_rule::Params, at: Vec3) -> [Vec<Vec3>; 2] {
    const STEP_M: f32 = 0.1;
    const PARTS: [f32; 5] = [-0.28, -0.14, 0.0, 0.14, 0.28];
    let sight = &tactics.world.sight;
    let steepest = super::super::pitch::Pitch::new(-1.0).elevation();
    let gives = |feet: Vec3, crouch: bool, part: Vec3| {
        let eye = super::super::view::still_eye(feet, crouch);
        let to = at + part - eye;
        to.y.atan2(to.x.hypot(to.z)) > steepest && grab::view_takes(rule, &tactics.world.grid, eye, to * (1.0 / to.length()), at)
    };
    let steps = (catch_battery_rule::REACH / STEP_M) as i32;
    let around = (-steps..=steps).flat_map(|x| (-steps..=steps).map(move |z| Vec3::new(x as f32 * STEP_M, 1.5, z as f32 * STEP_M)));
    let ground = around.filter_map(|step| {
        let from = at + step;
        sight.ray_cast(from, Vec3::new(0.0, -1.0, 0.0), 4.0).map(|down| from - Vec3::new(0.0, down, 0.0))
    });
    let parts: Vec<Vec3> =
        PARTS.iter().flat_map(|&x| PARTS.iter().flat_map(move |&y| PARTS.iter().map(move |&z| Vec3::new(x, y, z)))).collect();
    let mut from = [Vec::new(), Vec::new()];
    for feet in ground {
        if [false, true].into_iter().any(|crouch| gives(feet, crouch, Vec3::ZERO)) {
            from[0].push(feet);
        }
        if [false, true].into_iter().any(|crouch| parts.iter().any(|&part| gives(feet, crouch, part))) {
            from[1].push(feet);
        }
    }
    from
}

/// `places` by the ground they are on, to the quarter metre: how many, and how far they reach.
fn print_the_places(what: &str, places: &[Vec3]) {
    let mut grounds: std::collections::BTreeMap<i32, Vec<Vec3>> = std::collections::BTreeMap::new();
    for &feet in places {
        grounds.entry((feet.y * 4.0).round() as i32).or_default().push(feet);
    }
    for (height, places) in grounds {
        let reach = |of: fn(&Vec3) -> f32| places.iter().map(of).fold([f32::INFINITY, f32::NEG_INFINITY], |[a, b], v| [a.min(v), b.max(v)]);
        let ([x0, x1], [z0, z1]) = (reach(|feet| feet.x), reach(|feet| feet.z));
        let (ground, count) = (height as f32 / 4.0, places.len());
        println!("  by {what}: {count} places on ground at {ground:.2}, x {x0:.2} to {x1:.2}, z {z0:.2} to {z1:.2}");
    }
}

#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn a_person_took_it_where_the_bots_were_offered_none() {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let mut wrong = Vec::new();
    for (project, at, known) in PERSONS_TAKES {
        let map = maps::playable_in(GameMode::CatchTheBattery).find(|map| map.project == project).expect("a map of the mode");
        let rule = map.catch_battery.expect("the mode's config");
        let tactics = tactics_of(&dir, project).expect("the map's file");
        let (at, grid) = (Vec3::from_array(at), &tactics.world.grid);
        let stands = grab::stands(&tactics, rule, at);
        let zoned =
            |stand: &&grab::Stand| grid.locate(stand.feet, 0.1).is_some_and(|floor| tactics.hazards.zones_at(floor).next().is_some());
        let in_zones = stands.iter().filter(zoned).count();
        let [middle, part] = places_to_take_it_from(&tactics, rule, at);
        let to_the_bots = match (part.len(), stands.len(), in_zones) {
            (0, _, _) => ToTheBots::OutOfSight,
            (_, 0, _) => ToTheBots::NoStand,
            (_, all, zoned) if all == zoned => ToTheBots::InZones,
            _ => ToTheBots::Open,
        };
        println!("{project}: at {at:?}: {} stands of the bots, {in_zones} in zones", stands.len());
        print_the_places("its middle", &middle);
        print_the_places("some part of it", &part);
        print_the_floors(&tactics, rule, at);
        if in_zones > 0 {
            print_the_crossing(&tactics, rule, at);
        }
        if to_the_bots != known {
            wrong.push((project, to_the_bots));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn every_artefacts_place_but_the_known_ones_has_a_stand_bots_walk_to() {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let (mut places, mut without) = (0, Vec::new());
    for map in maps::playable_in(GameMode::CatchTheBattery) {
        let Some(tactics) = tactics_of(&dir, map.project) else { continue };
        let points = tactics.world.map.spawns.iter().filter(|spawn| spawn.team == SOLO_TEAM).map(|spawn| spawn.position);
        let points: Vec<Vec3> = points.collect();
        let grid = &tactics.world.grid;
        let points: Vec<_> = points.iter().filter_map(|&at| grid.locate(at, 1.5)).collect();
        let rule = map.catch_battery.expect("the mode's config");
        for place in rule.spawners() {
            let at = Vec3::from_array(place.metres());
            let stands = grab::stands(&tactics, rule, at);
            let floors: Vec<_> = stands.iter().map(|stand| grid.locate(stand.feet, 0.1).expect("a floor's own place")).collect();
            // The most points one stand is walked to from, by the ways that count.
            let from = |counts: fn(tactics::WayTo) -> bool| {
                let points_of = |&floor: &_| points.iter().filter(|&&from| counts(tactics.reach(from, None, false).way(floor))).count();
                floors.iter().map(points_of).max().unwrap_or(0)
            };
            let most = from(|way| way == tactics::WayTo::Plain);
            // A body that walks through every zone: a player's.
            let through = from(|way| way != tactics::WayTo::Never);
            let zones: std::collections::BTreeSet<_> = floors
                .iter()
                .flat_map(|&floor| tactics.hazards.zones_at(floor))
                .map(|zone| {
                    format!("{}{}", zone.name.rsplit('/').next().unwrap_or(&zone.name), if zone.switches() { " (switches)" } else { "" })
                })
                .collect();
            let (project, stands, of) = (map.project, stands.len(), points.len());
            println!(
                "{project}: ({:.1}, {:.1}, {:.1}): {stands} stands, the best from {most} of {of} points, through zones {through}; {zones:?}",
                at.x, at.y, at.z
            );
            places += 1;
            if (most as f32) < POINTS_SHARE * points.len() as f32 {
                without.push((map.project, place.metres().map(|m| m.round() as i32)));
                print_the_crossing(&tactics, rule, at);
            }
        }
    }
    assert!(places > 0, "no map of the mode in {}", dir.display());
    without.sort_unstable();
    let mut known = SHUT.to_vec();
    known.sort_unstable();
    assert_eq!(without, known, "of {places} places");
}
