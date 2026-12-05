//! What holds a body stuck under the client's capsule rule (A191): each "is stuck at" note of a bench run, with the route's next
//! waypoint it carries, sorted by the geometry at the spot. A measurement, not a test of the bots: run it on the notes of the runs
//! with the capsule on and off.
//!
//! The classes, in the order they are tried:
//! - `beside`: a body (friend or enemy) within 1.2 m;
//! - `inside`: the spot is within the capsule's reach of a wall (a clearance under 0.36 m): a floor the grid has that the capsule does
//!   not fit;
//! - `line_blocked_waypoint_inside`: the same sweep meets a wall, and the next waypoint itself has no point the capsule fits within
//!   0.5 m (a floor the grid has that the capsule does not fit);
//! - `line_blocked_no_way`: the capsule swept from the spot toward the next waypoint meets a wall within 3 m of it, and there is no
//!   way for the capsule (clearance 0.38 m or more at every 0.1 m step of a floor) from the spot to the waypoint inside a 8 m square:
//!   the route goes through a gap narrower than the capsule;
//! - `line_blocked_way`: the same sweep meets a wall, but a way for the capsule exists: the body steers into a wall it could go round
//!   (a corner cut by a straight line, a door jamb);
//! - `line_free`: nothing in the sweep: the cause is not the wall (a ledge, a jump, a lift, the recovery itself);
//! - `no_waypoint`: the note names none.
//!
//! Each note is also counted `humans` when live players have stood within 1 m of the spot (5 or more samples of the 12+ human matches
//! at the same height, `SRP_HUMAN_DIR`): a place players use.
//!
//! `SRP_MAPDATA_DIR=<maps> SRP_STUCK_NOTES=<tsv> cargo test -p match-server --release stuck_causes -- --ignored --nocapture`, the tsv of
//! `arm<TAB>project<TAB>x<TAB>y<TAB>z<TAB>nx<TAB>ny<TAB>nz<TAB>beside<TAB>heading_off` per note (`nan` for no waypoint).
//!
//! [NV1] And what the stuck ladder presses at a spot that holds a body: a stand-in of the live Fort wedge through `Bots::fixed`
//! (a test), and the ladder's tests at the live wedges on the bench's grids (a measurement).

use std::collections::{HashMap, VecDeque};

use super::*;
use super::standin_capsule::{RADIUS_M, Seg, Sections, nearest, sweep};

/// How near a wall the spot of a body "inside" is, m.
const INSIDE_M: f32 = 0.36;
/// The sweep toward the next waypoint, m.
const LOOK_M: f32 = 3.0;
/// The square the way is looked for in, half its side, m, and its step.
const BOX_M: f32 = 4.0;
const STEP_M: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Cause {
    Beside,
    Inside,
    LineBlockedWaypointInside,
    LineBlockedNoWay,
    LineBlockedWay,
    LineFree,
    NoWaypoint,
}

/// What the search for a way for the capsule found.
enum Way {
    Yes,
    No,
    /// The waypoint's surroundings have no point the capsule fits.
    GoalInside,
}

/// What a note with nothing in the sweep to the waypoint is about, by the route's next waypoint and the grid at the spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum FreeKind {
    /// The next waypoint is 0.6-1.11 m higher: a lift or a standing jump.
    UpLow,
    /// The next waypoint is over 1.11 m higher: a jump up.
    UpHigh,
    /// The next waypoint is 0.5 m or more lower: a drop, the spot a lip floor or near a lip or a fall.
    DownLip,
    /// The same, the spot away from a lip.
    Down,
    /// The spot is a lip floor or near a lip or a fall, on the level.
    Lip,
    /// None of these, within 0.45 m of a wall: pressed along a wall (the slide's speed under the stuck watch's?).
    LevelWall,
    /// None of these, in the open.
    Level,
}

fn clearance(sections: &Sections, segs: &mut Vec<Seg>, at: (f32, f32), y: f32) -> f32 {
    sections.near(at, y, false, 1.0, segs);
    segs.iter().map(|s| nearest(s, at).1).fold(1.0f32, f32::min)
}

/// Whether the capsule can walk from `from` to `to` inside the box: a breadth-first search over the 0.1 m lattice of the points
/// with a floor within 1 m of `y` and a wall clearance of the capsule's radius.
fn way_for_the_capsule(world: &World, sections: &Sections, from: (f32, f32), to: (f32, f32), y: f32) -> Way {
    let grid = &world.grid;
    let n = (2.0 * BOX_M / STEP_M) as i32 + 1;
    let cell = |p: (f32, f32)| (((p.0 - (from.0 - BOX_M)) / STEP_M).round() as i32, ((p.1 - (from.1 - BOX_M)) / STEP_M).round() as i32);
    let point = |c: (i32, i32)| (from.0 - BOX_M + c.0 as f32 * STEP_M, from.1 - BOX_M + c.1 as f32 * STEP_M);
    let mut segs = Vec::new();
    let mut fits: HashMap<(i32, i32), bool> = HashMap::new();
    let mut fit = |c: (i32, i32), segs: &mut Vec<Seg>| -> bool {
        if c.0 < 0 || c.1 < 0 || c.0 >= n || c.1 >= n {
            return false;
        }
        *fits.entry(c).or_insert_with(|| {
            let (px, pz) = point(c);
            grid.floors_in([px, pz, px, pz]).any(|f| (grid.position(f).y - y).abs() <= 1.0) && clearance(sections, segs, (px, pz), y) >= RADIUS_M - 0.01
        })
    };
    // The spot itself may be inside a wall's reach: start from the fitting cells within 0.5 m of it, end within 0.5 m of the waypoint.
    let (start, goal) = (cell(from), cell(to));
    let near = |c: (i32, i32), r: i32| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dz| (c.0 + dx, c.1 + dz)));
    let goals: Vec<(i32, i32)> = near(goal, 5).filter(|&c| fit(c, &mut segs)).collect();
    if goals.is_empty() {
        return Way::GoalInside;
    }
    let mut seen = std::collections::HashSet::new();
    let mut queue = VecDeque::new();
    for c in near(start, 5) {
        if fit(c, &mut segs) && seen.insert(c) {
            queue.push_back(c);
        }
    }
    while let Some(c) = queue.pop_front() {
        if goals.contains(&c) {
            return Way::Yes;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let next = (c.0 + dx, c.1 + dz);
            if !seen.contains(&next) && fit(next, &mut segs) {
                seen.insert(next);
                queue.push_back(next);
            }
        }
    }
    Way::No
}

/// The live alive samples of a map (x, feet, z) that were on the ground, from `SRP_HUMAN_DIR/<level>_<weather>_<n>.tsv`.
fn humans_of(project: &str) -> Vec<[f32; 3]> {
    let Ok(dir) = std::env::var("SRP_HUMAN_DIR") else { return Vec::new() };
    let path = std::path::Path::new(&dir).join(format!("{}.tsv", project.replace('/', "_")));
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let c: Vec<&str> = line.split('\t').collect();
            (c.len() >= 10 && c[8] == "0").then(|| Some([c[3].parse().ok()?, c[4].parse().ok()?, c[5].parse().ok()?])).flatten()
        })
        .collect()
}

#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR and SRP_STUCK_NOTES"]
fn stuck_causes() {
    let (Some(maps), Ok(notes)) = (super::real_maps::dir(), std::env::var("SRP_STUCK_NOTES")) else {
        eprintln!("skipping: SRP_MAPDATA_DIR or SRP_STUCK_NOTES is not set");
        return;
    };
    type Row = (String, [f32; 3], Option<[f32; 3]>, bool, String);
    let mut by_project: HashMap<String, Vec<Row>> = HashMap::new();
    for line in std::fs::read_to_string(&notes).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 10 {
            continue;
        }
        let num = |i: usize| f[i].parse::<f32>().unwrap_or(f32::NAN);
        let next = (!num(5).is_nan()).then(|| [num(5), num(6), num(7)]);
        by_project.entry(f[1].to_string()).or_default().push((f[0].to_string(), [num(2), num(3), num(4)], next, f[8] == "1", f.get(11).copied().unwrap_or("?").to_string()));
    }
    let mut totals: HashMap<(String, Cause), u32> = HashMap::new();
    let mut human_totals: HashMap<(String, Cause), u32> = HashMap::new();
    let mut free_totals: HashMap<(String, FreeKind), u32> = HashMap::new();
    let mut level_recovery: HashMap<(String, String), u32> = HashMap::new();
    let mut projects: Vec<_> = by_project.into_iter().collect();
    projects.sort_by(|a, b| a.0.cmp(&b.0));
    for (project, rows) in projects {
        let map = mapdata::MapData::read(&std::path::Path::new(&maps).join(mapdata::format::file_name(&project))).unwrap();
        let sections = Sections::new(&map.walker_triangles(), mapdata::Body::client().min_ground_normal_y);
        let links = Tuning::default().grid.off_mesh_links();
        let world = World::build_with_links(map, mapdata::CELL, mapdata::Body::default(), links);
        let mut segs = Vec::new();
        let mut per: HashMap<(String, Cause), u32> = HashMap::new();
        let humans = humans_of(&project);
        let mut free_per: HashMap<(String, FreeKind), u32> = HashMap::new();
        for (arm, at, next, beside, recovery) in rows {
            let here = (at[0], at[2]);
            let clear = clearance(&sections, &mut segs, here, at[1]);
            let cause = if beside {
                Cause::Beside
            } else if clear < INSIDE_M {
                Cause::Inside
            } else if let Some(next) = next {
                let (dx, dz) = (next[0] - here.0, next[2] - here.1);
                let len = dx.hypot(dz);
                if len < 1e-3 {
                    Cause::LineFree
                } else {
                    let k = (LOOK_M / len).min(1.0);
                    sections.near(here, at[1], false, LOOK_M + 1.0, &mut segs);
                    if sweep(&segs, here, (dx * k, dz * k), RADIUS_M).is_some() {
                        match way_for_the_capsule(&world, &sections, here, (next[0], next[2]), at[1]) {
                            Way::Yes => Cause::LineBlockedWay,
                            Way::No => Cause::LineBlockedNoWay,
                            Way::GoalInside => Cause::LineBlockedWaypointInside,
                        }
                    } else {
                        Cause::LineFree
                    }
                }
            } else {
                Cause::NoWaypoint
            };
            if cause == Cause::LineFree {
                let rise = next.map_or(0.0, |n| n[1] - at[1]);
                let node = world.grid.locate(mapdata::Vec3::new(at[0], at[1], at[2]), 1.0);
                let kind = if rise > 1.11 {
                    FreeKind::UpHigh
                } else if rise > 0.6 {
                    FreeKind::UpLow
                } else if rise < -0.5 {
                    if node.is_some_and(|n| world.grid.is_lip(n) || world.grid.near_lip(n) || world.grid.near_fall(n)) {
                        FreeKind::DownLip
                    } else {
                        FreeKind::Down
                    }
                } else if node.is_some_and(|n| world.grid.is_lip(n) || world.grid.near_lip(n) || world.grid.near_fall(n)) {
                    FreeKind::Lip
                } else if clear < 0.45 {
                    FreeKind::LevelWall
                } else {
                    FreeKind::Level
                };
                *free_per.entry((arm.clone(), kind)).or_default() += 1;
                *free_totals.entry((arm.clone(), kind)).or_default() += 1;
                if matches!(kind, FreeKind::Level | FreeKind::LevelWall) {
                    *level_recovery.entry((arm.clone(), recovery.clone())).or_default() += 1;
                }
            }
            let used = humans.iter().filter(|h| (h[0] - at[0]).hypot(h[2] - at[2]) <= 1.0 && (h[1] - at[1]).abs() <= 1.5).count() >= 5;
            if used {
                *human_totals.entry((arm.clone(), cause)).or_default() += 1;
            }
            *per.entry((arm.clone(), cause)).or_default() += 1;
            *totals.entry((arm, cause)).or_default() += 1;
        }
        let mut keys: Vec<_> = per.keys().cloned().collect();
        keys.sort();
        println!("{project}: {}", keys.iter().map(|k| format!("{} {:?} {}", k.0, k.1, per[k])).collect::<Vec<_>>().join(", "));
        let mut fkeys: Vec<_> = free_per.keys().cloned().collect();
        fkeys.sort();
        println!("    nothing in the sweep: {}", fkeys.iter().map(|k| format!("{} {:?} {}", k.0, k.1, free_per[k])).collect::<Vec<_>>().join(", "));
    }
    let mut keys: Vec<_> = totals.keys().cloned().collect();
    keys.sort();
    let mut fkeys: Vec<_> = free_totals.keys().cloned().collect();
    fkeys.sort();
    println!("FREE ALL: {}", fkeys.iter().map(|k| format!("{} {:?} {}", k.0, k.1, free_totals[k])).collect::<Vec<_>>().join(", "));
    let mut rkeys: Vec<_> = level_recovery.keys().cloned().collect();
    rkeys.sort();
    println!("FREE LEVEL RECOVERY: {}", rkeys.iter().map(|k| format!("{} {} {}", k.0, k.1, level_recovery[k])).collect::<Vec<_>>().join(", "));
    println!("ALL: {}", keys.iter().map(|k| format!("{} {:?} {} (humans use the spot {})", k.0, k.1, totals[k], human_totals.get(k).copied().unwrap_or(0))).collect::<Vec<_>>().join(", "));
}

/// How many of a map's floors the capsule does not fit, and how many live players stood on such floors (`SRP_PROJECTS="level_04/day_2;.."`,
/// `SRP_MAPDATA_DIR`, `SRP_HUMAN_DIR`): the floors by their wall clearance (under 0.30, 0.30-0.36, 0.36-0.38, 0.38 and over), the
/// live ground samples by the clearance of the floor under them (the nearest within 0.5 m). A measurement.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR and SRP_PROJECTS"]
fn grid_floor_clearance() {
    let (Some(maps), Ok(projects)) = (super::real_maps::dir(), std::env::var("SRP_PROJECTS")) else {
        eprintln!("skipping: SRP_MAPDATA_DIR or SRP_PROJECTS is not set");
        return;
    };
    let band = |c: f32| usize::from(c >= 0.30) + usize::from(c >= 0.36) + usize::from(c >= RADIUS_M);
    for project in projects.split(';').filter(|p| !p.trim().is_empty()) {
        let map = mapdata::MapData::read(&std::path::Path::new(&maps).join(mapdata::format::file_name(project))).unwrap();
        let sections = Sections::new(&map.walker_triangles(), mapdata::Body::client().min_ground_normal_y);
        let links = Tuning::default().grid.off_mesh_links();
        let world = World::build_with_links(map, mapdata::CELL, mapdata::Body::default(), links);
        let grid = &world.grid;
        let mut segs = Vec::new();
        let (mut floors, mut sample_bands) = ([0u32; 4], [0u32; 4]);
        let mut clear_of: Vec<Option<f32>> = Vec::new();
        for f in 0..grid.len() as u32 {
            let p = grid.position(f);
            let c = clearance(&sections, &mut segs, (p.x, p.z), p.y);
            floors[band(c)] += 1;
            clear_of.push(Some(c));
        }
        for h in humans_of(project) {
            let near = grid.floors_in([h[0] - 0.5, h[2] - 0.5, h[0] + 0.5, h[2] + 0.5]).filter(|&f| (grid.position(f).y - h[1]).abs() <= 1.0).min_by(|&a, &b| grid.position(a).distance_xz(Vec3::new(h[0], 0.0, h[2])).total_cmp(&grid.position(b).distance_xz(Vec3::new(h[0], 0.0, h[2]))));
            if let Some(c) = near.and_then(|f| clear_of[f as usize]) {
                sample_bands[band(c)] += 1;
            }
        }
        let share = |a: [u32; 4]| {
            let t: u32 = a.iter().sum();
            a.map(|n| format!("{:.2} %", 100.0 * f64::from(n) / f64::from(t.max(1)))).join(" / ")
        };
        println!("{project}: floors {} (<0.30 / 0.30-0.36 / 0.36-0.38 / >=0.38): {}; live samples on them: {}", grid.len(), share(floors), share(sample_bands));
    }
}

/// A picture of a place the capsule holds bodies at (`SRP_SPOTS="<level_NN/weather_n> <x> <z> <y>;..."`, `SRP_MAPDATA_DIR`, and
/// `SRP_HUMAN_DIR` for the live samples): 5 m square at 0.1 m: `.` where a floor is and the capsule fits (0.38 m from every wall), `x`
/// where a floor is and it does not, a blank where there is no floor; the live players' samples within 1.5 m of it and how near
/// the walls they stood. A measurement.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR and SRP_SPOTS"]
fn capsule_spot_report() {
    let (Some(dir), Ok(spots)) = (super::real_maps::dir(), std::env::var("SRP_SPOTS")) else {
        eprintln!("skipping: SRP_MAPDATA_DIR or SRP_SPOTS is not set");
        return;
    };
    for spot in spots.split(';').filter(|s| !s.trim().is_empty()) {
        let f: Vec<&str> = spot.split_whitespace().collect();
        let (project, x, z, y) = (f[0], f[1].parse::<f32>().unwrap(), f[2].parse::<f32>().unwrap(), f[3].parse::<f32>().unwrap());
        let map = mapdata::MapData::read(&dir.join(mapdata::format::file_name(project))).unwrap();
        let sections = Sections::new(&map.walker_triangles(), mapdata::Body::client().min_ground_normal_y);
        let links = Tuning::default().grid.off_mesh_links();
        let world = Arc::new(World::build_with_links(map, mapdata::CELL, mapdata::Body::default(), links));
        let grid = &world.grid;
        let clearance = |px: f32, pz: f32, py: f32| {
            let mut segs = Vec::new();
            sections.near((px, pz), py, false, 1.0, &mut segs);
            segs.iter().map(|s| nearest(s, (px, pz)).1).fold(1.0f32, f32::min)
        };
        println!("{project} spot ({x}, {y}, {z}): rows are z {:.1}..{:.1} (down), columns x {:.1}..{:.1}", z - 2.5, z + 2.5, x - 2.5, x + 2.5);
        for k in 0..=50 {
            let pz = z - 2.5 + k as f32 * 0.1;
            let mut row = String::new();
            for i in 0..=50 {
                let px = x - 2.5 + i as f32 * 0.1;
                let floor = grid.floors_in([px, pz, px, pz]).map(|n| grid.position(n).y).find(|fy| (fy - y).abs() <= 2.0);
                row.push(match floor {
                    None => ' ',
                    Some(fy) if clearance(px, pz, fy) >= RADIUS_M => '.',
                    Some(_) => 'x',
                });
            }
            if !row.trim().is_empty() {
                println!("{pz:7.1} {row}");
            }
        }
        if let Ok(humans) = std::env::var("SRP_HUMAN_DIR") {
            let stem = project.replace('/', "_");
            let path = std::path::Path::new(&humans).join(format!("{stem}.tsv"));
            let (mut n, mut moving, mut least) = (0, 0, f32::MAX);
            if let Ok(text) = std::fs::read_to_string(&path) {
                for line in text.lines().skip(1) {
                    let c: Vec<&str> = line.split('\t').collect();
                    if c.len() < 10 {
                        continue;
                    }
                    let (Ok(sx), Ok(sy), Ok(sz), Ok(speed)) = (c[3].parse::<f32>(), c[4].parse::<f32>(), c[5].parse::<f32>(), c[9].parse::<f32>()) else { continue };
                    if (sx - x).hypot(sz - z) <= 1.5 && (sy - y).abs() <= 1.5 {
                        n += 1;
                        moving += usize::from(speed > 1.0);
                        least = least.min(clearance(sx, sz, sy));
                    }
                }
            }
            println!("  live samples within 1.5 m: {n} ({moving} over 1 m/s), the least wall clearance among them {least:.2} m");
        }
    }
}

/// [NV1] The live wedge of Tarakanovsky Fort (70351f98, bots 12 and 13, 33 s and 69 s) as a stand-in: a body held at one spot of a
/// top 0.5 m wide and 8 m over the floor below (no step back or aside has a floor under it, and no drop off it is harmless), a
/// ledge 1.14 m up 2 m ahead (the take-off it never reached). The worlds show it still with FORWARD held, and its route is laid
/// again after each step, as the planner did there. Every step of the ladder hops forward along the top (before, no step had
/// a key to press: no unstick was armed and FORWARD went on, as live).
#[test]
fn a_body_wedged_on_a_top_with_no_escape_arms_a_hop_along_it() {
    use crate::v026g::bots::tactics::tests::field_with_solids;
    use crate::v026g::bots::body::tests::floor;
    let mut solids = floor(50.0, 9.75, 60.0, 10.25, 8.0).to_vec();
    solids.extend(floor(54.0, 9.75, 60.0, 10.25, 9.14));
    let world = field_with_solids(&solids, |_| {});
    let feet = Vec3::new(52.0, 8.0, 10.0);
    let yaw = super::kin::yaw_of([1.0, 0.0]);
    let route = || {
        let point = |x: f32, y: f32| super::path::Waypoint { at: Vec3::new(x, y, 10.0), node: world.grid.locate(Vec3::new(x, y, 10.0), 1.0).unwrap(), jump: None, low: false };
        (super::path::Route::new(vec![point(52.0, 8.0), point(53.5, 8.0)]), Vec3::new(53.5, 8.0, 10.0))
    };
    let run = || {
        let tuning = Tuning::default();
        let teams = [0u8, 1];
        let mut bots = Bots::new(0x4E51, survarium::v026g::maps::RuleMode::TeamDeathmatch, 0, &teams, &[true, false], &[None, None], Arc::new(tuning), Trace::none(0));
        bots.map_ready(world.clone());
        bots.entered(0, true, 0);
        let mut armed = Vec::new();
        let mut notes = Vec::new();
        for k in 0..40u32 {
            let time = 1_000 + k * 1_000;
            if let Some(bot) = bots.bots[0].as_mut()
                && bot.route.is_none()
                && k > 0
            {
                bot.route = Some(route());
            }
            let fix = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None, time, alive: true, inserted: 1, feet: Some(feet), yaw, pitch: 0.0, keys: key::FORWARD, speed: Some(0.0) };
            for note in bots.fixed(0, fix, Some(1.0)) {
                if note.text.starts_with("is stuck at") {
                    let bot = bots.bots[0].as_ref().unwrap();
                    armed.push(bot.unstick.map(|u| u.keys));
                }
                notes.push(note.text);
            }
        }
        (armed, notes)
    };
    let (armed, notes) = run();
    assert!(armed.len() >= 3, "the ladder's steps: {notes:#?}");
    for keys in &armed {
        assert_eq!(*keys, Some(key::FORWARD | key::JUMP), "a forward hop at each step: {notes:#?}");
    }
    assert!(notes.iter().any(|n| n.starts_with("unstick: hop forward (keys 0x11) after a turn of +0 deg: no escape had a floor under its way")), "{notes:#?}");
    assert!(notes.iter().any(|n| n.contains(": Hop")), "the third catch is the hop's step: {notes:#?}");
}

/// [NV1] What the stuck ladder presses at the live wedges of 2026-12-04, on the live map files and the bench's grids: for each
/// spot (feet from the stuck notes) and each catch of its ladder (the body's yaw in the recording then), each escape's way (zone and
/// floor tests, `Bots::fixed`), the ledge jump's test, and each hop's (`stuck::hop_lands`). A measurement:
/// `SRP_MAPDATA_DIR=<maps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test -p match-server --release
/// live_wedges_ladder_keys -- --ignored --nocapture` (with the bench's `offered.env`, so the grids are the bench's).
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn live_wedges_ladder_keys() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    // Feet from the stuck notes; at each catch of the ladder (ms), the body's yaw in the recording's world of that time
    // (`rec_worlds.csv`, upload 0), which is the yaw `Bots::fixed` turns the escape and hop keys by.
    /// A map, the feet, the catches (ms, yaw) and what it is.
    type Wedge = (&'static str, [f32; 3], &'static [(u32, f32)], &'static str);
    let spots: [Wedge; 2] = [
        (
            "level_05/day_4",
            [6.234909, 5.439295, 11.791391],
            &[(606_150, -4.4246), (613_200, -4.4350), (617_200, -4.4215)],
            "Tarakanovsky Fort 70351f98 bot 12, 598-624 s",
        ),
        (
            "level_08/day_4",
            [40.00246, 33.670227, 27.504675],
            &[(138_850, 1.5525), (142_900, 1.4879), (160_950, 1.5111), (182_000, 1.5175), (192_050, 1.5393)],
            "Cologne 523b7c79 bot 12, 136-272 s",
        ),
    ];
    for (project, feet, catches, what) in spots {
        let (world, tactics) = bench_world(&dir, project);
        let grid = &world.grid;
        let feet = Vec3::from_array(feet);
        let node = grid.locate(feet, 1.5);
        println!(
            "WEDGE {what} ({project}) feet {:?}: floor {:?} at {:?} can_stand {:?} lip {:?}",
            feet.to_array(),
            node,
            node.map(|n| grid.position(n).to_array()),
            node.map(|n| grid.can_stand(n)),
            node.map(|n| grid.is_lip(n) || grid.near_lip(n))
        );
        for &(at, yaw) in catches {
            println!("  catch at {at} ms, yaw {yaw}: ledge ahead (the ledge jump) {:?}", tactics.ledge_ahead(feet, yaw));
            for keys in [key::LEFT, key::BACK | key::LEFT, key::BACK | key::RIGHT, key::RIGHT] {
                let way = super::unstick_step(keys, yaw);
                let reach = feet + way * stuck::ESCAPE_REACH;
                println!(
                    "    escape {keys:#x}: zone free {}, floor free {}, drop {:?}",
                    tactics.zone_free_step(feet, reach, 0),
                    tactics.floor_free_step(feet, reach),
                    tactics.drop_free_step(feet, reach)
                );
            }
            println!(
                "    hop: turned {:?} deg",
                stuck::hop_way(grid, feet, yaw, |way| tactics.zone_free_step(feet, feet + way * stuck::HOP_REACH_M, 0))
                    .map(|along| crate::v026g::bots::kin::wrap(along - yaw).to_degrees())
            );
        }
    }
}

/// [NV1] A bench map's world, as the bench builds its grid (read from the bench's grid cache with its env), and its tactics.
fn bench_world(dir: &std::path::Path, project: &str) -> (Arc<mapdata::World>, super::tactics::Tactics) {
    let t = super::bench::bench_tuning();
    let bytes = std::fs::read(dir.join(mapdata::format::file_name(project))).unwrap();
    let map_file = {
        let mut digest = mapdata::digest::Digest::new();
        digest.bytes(&bytes);
        digest.finish()
    };
    let map = mapdata::MapData::from_bytes(&bytes).unwrap();
    let extras = mapdata::GridExtras {
        wall_clearance: t.needs_wall_clearance(),
        open_sides: t.needs_open_sides(),
        pull_hold: None,
        pull_walk: true,
        walker_shapes: true,
    };
    let world = Arc::new(super::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), t.off_mesh_links(), extras));
    let tactics = super::tactics::Tactics::new(world.clone(), super::hazards::Marking::of(&t.hazard));
    (world, tactics)
}

/// [NV1] The side hops that fell on the nav bench of 2026-12-05 (rev84, all-ways hops 1ffd7f97f, rerun with each falling hop's
/// records): the body at rest pressed LEFT or RIGHT and the jump and came down 0.3-1.1 m out, 2.1-4.8 m lower. For each: the
/// floors under the flight's way every 0.1 m out to 1.5 m, the old check (`hop_lands` given `drive::unstick_step`'s 1.5 m way,
/// samples 0.75 m apart from 0.75 m out), the new one (a unit way, samples 0.5 m apart from 0.5 m out), and the turned hop's
/// way there (`stuck::hop_way`). A measurement: the bench's env as `live_wedges_ladder_keys`, then `bench_side_hops_that_fell`.
#[test]
#[ignore = "a measurement; needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
fn bench_side_hops_that_fell() {
    let Some(dir) = super::real_maps::dir() else {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    };
    /// A map, the cell, the feet, the hop's keys, the body's yaw, where it came down.
    type Fell = (&'static str, &'static str, [f32; 3], u32, f32, [f32; 3]);
    let fell: [Fell; 4] = [
        ("level_01/day_2", "batt-m1-s1 bot 12 53.1 s", [-53.32, 24.98, -84.16], key::LEFT, -2.290, [-53.60, 22.86, -84.07]),
        ("level_02/day_2", "batt-m2-s2 bot 12 43.1 s", [5.63, 20.69, 84.04], key::LEFT, 5.579, [5.26, 16.37, 84.41]),
        ("level_06/day_2", "batt-m6-s3 bot 3 84.1 s", [0.02, 31.49, 107.80], key::RIGHT, 4.034, [-0.15, 27.62, 107.36]),
        ("level_04/day_4", "tdm-m4-s2 bot 9 89.1 s", [109.36, 11.36, 76.90], key::RIGHT, -8.634, [110.39, 6.59, 76.51]),
    ];
    for (project, what, feet, keys, yaw, down) in fell {
        let (world, tactics) = bench_world(&dir, project);
        let grid = &world.grid;
        let feet = Vec3::from_array(feet);
        let long = super::unstick_step(keys, yaw);
        let unit = long * (1.0 / long.length());
        let down = Vec3::from_array(down);
        println!("FELL {what} ({project}) feet {:?} keys {keys:#x}: came down {:.2} m out, {:.2} m lower", feet.to_array(), down.distance_xz(feet), feet.y - down.y);
        for k in 1..=15 {
            let point = feet + unit * (k as f32 * 0.1);
            let floors: Vec<String> = grid
                .floors_in([point.x - 0.3, point.z - 0.3, point.x + 0.3, point.z + 0.3])
                .filter(|&node| grid.position(node).distance_xz(point) <= 0.3 && grid.can_stand(node))
                .map(|node| format!("{:+.2}", grid.position(node).y - feet.y))
                .collect();
            println!("    {:.1} m: floors within 0.3 m {:?}", k as f32 * 0.1, floors);
        }
        println!(
            "    old check (1.5 m way) {}, new check (unit way) {}, turned hop {:?} deg",
            stuck::hop_lands(grid, feet, long),
            stuck::hop_lands(grid, feet, unit),
            stuck::hop_way(grid, feet, yaw, |way| tactics.zone_free_step(feet, feet + way * stuck::HOP_REACH_M, 0))
                .map(|along| crate::v026g::bots::kin::wrap(along - yaw).to_degrees())
        );
    }
}
