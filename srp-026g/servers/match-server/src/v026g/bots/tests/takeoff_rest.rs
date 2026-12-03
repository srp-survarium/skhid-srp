//! [take-off rest] The route jumps of the rev-75 local test (2026-11-28) that the press forecast spent with no press, on the
//! real maps: the grid's link, and the port's verdict of a press from a rest on the link's line at each lead.
//!
//! ```text
//! SRP_MAPDATA_DIR=<dir> SRP_GAME_DATA=<server-game-data.db> [SRP_BENCH_GRID_CACHE=<dir>] cargo test -p match-server --release takeoff_rest -- --ignored --nocapture
//! ```

use super::*;

use crate::v026g::bots::body::{AfterLanding, BodyTrack, Estimate, LinkLearned, PressMatch, PressOutcome, PressPlan, PressWorld, press_chain, press_forecast};
use crate::v026g::bots::motor::{Feel, Motor, Pose, PressFlyer, Walked};
use crate::v026g::bots::path::{self, Route};

/// The ten links of the exe batch (its exe check): name, project, take-off, landing.
const CASES: [(&str, &str, Vec3, Vec3); 10] = [
    ("vl-30", "level_07/day_2", Vec3::new(30.51, 20.78, -14.04), Vec3::new(31.01, 21.66, -13.54)),
    ("vl-65", "level_07/day_2", Vec3::new(65.01, 25.01, -30.04), Vec3::new(64.51, 26.10, -30.04)),
    ("vl-10", "level_07/day_2", Vec3::new(9.76, 20.76, -7.04), Vec3::new(9.26, 21.70, -6.54)),
    ("vl-m1", "level_07/day_2", Vec3::new(-1.24, 20.62, -4.79), Vec3::new(-1.74, 21.74, -4.79)),
    ("vl-4", "level_07/day_2", Vec3::new(4.26, 17.79, 4.21), Vec3::new(5.26, 19.04, 6.96)),
    ("mk-m10", "level_06/day_2", Vec3::new(-10.10, 29.04, 106.12), Vec3::new(-9.60, 30.33, 105.62)),
    ("mk-38", "level_06/day_2", Vec3::new(38.65, 30.50, 121.88), Vec3::new(38.15, 31.65, 121.88)),
    ("mk-35", "level_06/day_2", Vec3::new(35.15, 29.45, 123.38), Vec3::new(35.15, 31.59, 122.88)),
    ("mk-m2", "level_06/day_2", Vec3::new(-2.60, 28.77, 105.88), Vec3::new(-2.60, 30.17, 105.38)),
    ("mk-51", "level_06/day_2", Vec3::new(50.90, 31.12, 112.38), Vec3::new(47.90, 31.81, 112.38)),
];

fn world_of(project: &str) -> Arc<World> {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let t = Tuning::default();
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
    Arc::new(super::grid_cache::world(map, map_file, &mapdata::grid::controlled::HumanKept::default(), mapdata::CELL, t.grid_body(), t.off_mesh_links(), extras))
}

/// A body at rest at `feet` facing `yaw`, as the reckoning has it after a world's fix.
fn at_rest(feet: Vec3, yaw: f32, grid: &mapdata::WalkGrid, kin: &Kinematics) -> Estimate {
    let mut track = BodyTrack::default();
    let fix = Fix {
        fall: None,
        controller: None,
        gates: None,
        jump: None,
        carrying: None,
        time: 0,
        alive: true,
        inserted: 0,
        feet: Some(feet),
        yaw,
        pitch: 0.0,
        keys: 0,
        speed: Some(0.0),
    };
    track.fixed(fix, kin, Some(grid));
    for time in (50..=200).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, kin, Some(grid));
    }
    *track.estimate().expect("reckoned")
}

fn mark(outcome: PressOutcome) -> char {
    match outcome {
        PressOutcome::Lands { .. } => 'L',
        PressOutcome::Short { .. } => 'S',
        PressOutcome::Over { .. } => 'O',
        PressOutcome::NotDown { .. } => 'A',
        PressOutcome::NoFlight => 'N',
    }
}

#[test]
#[ignore = "a lab; needs SRP_MAPDATA_DIR and SRP_GAME_DATA"]
fn takeoff_rest_probe() {
    if super::real_maps::dir().is_none() {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    }
    let _ = super::real_maps::game_data();
    let t = Tuning::default();
    let kin = t.kin.clone();
    let mut worlds: Vec<(&str, Arc<World>)> = Vec::new();
    for (name, project, take_off, landing) in CASES {
        if !worlds.iter().any(|(p, _)| *p == project) {
            worlds.push((project, world_of(project)));
        }
        let world = &worlds.iter().find(|(p, _)| *p == project).unwrap().1;
        let grid = &world.grid;
        let (from, to) = (grid.locate(take_off, 0.3), grid.locate(landing, 0.3));
        let link = from.zip(to).and_then(|(a, b)| grid.links(a).find(|&(n, _)| n == b).map(|(_, kind)| kind));
        let (lead, least) = from.zip(to).map_or((None, None), |(a, b)| (grid.press_lead(a, b), grid.press_least(a, b)));
        let off = from.zip(to).and_then(|(a, b)| grid.off_link(a, b));
        eprintln!("TAKEOFF {name} nodes {from:?}->{to:?} link {link:?} press_lead {lead:?} least {least:?} off {off:?}");
        let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
        let l = dx.hypot(dz);
        let way = [dx / l, dz / l];
        let yaw = super::kin::yaw_of(way);
        let world_of = PressWorld { kin: &kin, level: 1.0, grid };
        for i in -2..=20 {
            let lead = 0.05 * i as f32;
            let p = Vec3::new(take_off.x - way[0] * lead, take_off.y + 0.3, take_off.z - way[1] * lead);
            let feet = grid.locate(p, 0.5).map_or(p, |node| Vec3::new(p.x, grid.position(node).y, p.z));
            let rest = at_rest(feet, yaw, grid, &kin);
            let marks: String = (0..=5)
                .map(|k| mark(press_forecast(&rest, &PressPlan { walk: key::FORWARD, press_in: k, take_off, landing, after: AfterLanding::Hold }, &world_of)))
                .collect();
            let before = -((rest.feet.x - take_off.x) * way[0] + (rest.feet.z - take_off.z) * way[1]);
            eprintln!(
                "TAKEOFF {name} lead {lead:.2}: rest ({:.3}, {:.3}, {:.3}) before {before:.3} still {:.4} steps 0-5 {marks}",
                rest.feet.x,
                rest.feet.y,
                rest.feet.z,
                rest.velocity[0].hypot(rest.velocity[1])
            );
        }
    }
}

/// [take-off rest] The motor's body model on a real map, as the driver's (`drive::PressFlyer`): the poll's one forecast.
struct MapFlyer<'a> {
    body: Estimate,
    world: PressWorld<'a>,
    press: &'a mut PressMatch,
}

impl PressFlyer for MapFlyer<'_> {
    fn ready(&self) -> bool {
        true
    }

    fn has_token(&self) -> bool {
        self.press.token.available()
    }

    fn body(&self) -> Option<Estimate> {
        Some(self.body)
    }

    fn chain(&mut self, from: &Estimate, keys: u32, ticks: u32) -> Option<Vec<Estimate>> {
        self.press.token.take().then(|| press_chain(from, keys, ticks, &self.world))
    }

    fn fly(&mut self, from: &Estimate, plan: &PressPlan) -> Option<PressOutcome> {
        self.press.token.take().then(|| press_forecast(from, plan, &self.world))
    }

    fn tap(&mut self, from: &Estimate, keys: u32, held: u32) -> Option<Estimate> {
        self.press.token.take().then(|| crate::v026g::bots::body::press_tap(from, keys, held, &self.world))
    }

    fn learned(&self, take_off: Vec3, landing: Vec3, cap: f32) -> LinkLearned {
        self.press.learned.get(take_off, landing, cap)
    }

    fn learn(&mut self, take_off: Vec3, landing: Vec3, cap: f32, learn: &mut dyn FnMut(&mut LinkLearned)) {
        self.press.learned.learn(take_off, landing, cap, learn);
    }
}

/// [take-off rest] What a motor walk to a link came to: the press (the body at its decision tick, the keys), the walk's ends and
/// the motor's nav lines.
struct Walk {
    press: Option<(Estimate, u32)>,
    /// The press's rest (at rest, no key) and the forward steps from it to the press; none for a press walked into.
    rest: Option<(Estimate, u32)>,
    ends: Vec<Walked>,
    lines: Vec<String>,
}

/// [take-off rest] The live motor (the tuning's feel, the press forecast on) walking the grid's own route from `start` (at rest,
/// facing `yaw`) to the link's landing, with the reckoning's own body as the world (no fixes): each tick the keys after the
/// drive's lining rule ([`Motor::lined_keys`]); it stops at the first press, a failed link or 30 s.
fn walk_to_link(world: &World, take_off: Vec3, landing: Vec3, start: Vec3, yaw: f32) -> Walk {
    let grid = &world.grid;
    let t = Tuning::default();
    let kin = t.kin.clone();
    let mut rng = Rng::new(7);
    let mut motor = Motor::new(Feel { press_forecast: true, ..t.feel.clone() }, &mut rng);
    // The case's own link, walked onto from the start: the start, the link's take-off node and its landing node, the jump labelled
    // as the planner labels it (`path::Leap::of_link` for a gap or rim link, a plain jump link's `Leap::Ledge`).
    let (from, to) = (grid.locate(take_off, 0.3).expect("take-off node"), grid.locate(landing, 0.3).expect("landing node"));
    let start_node = grid.locate(start, 0.6).expect("a start on the grid");
    let leap = match grid.links(from).find(|&(n, _)| n == to).map(|(_, kind)| kind) {
        Some(mapdata::grid::LinkKind::Jump) => path::Leap::Ledge,
        Some(kind) if kind.is_off_mesh() => grid.off_link(from, to).and_then(|l| path::Leap::of_link(&l)).expect("a flown press"),
        other => panic!("no jump link from the take-off to the landing: {other:?}"),
    };
    let point = |node: mapdata::NodeId, jump: Option<path::Leap>| path::Waypoint { at: grid.position(node), node, jump, low: false };
    // The walk from the start's own place (not its node's) to the take-off; none for a start within 0.3 m of it.
    let mut points = Vec::new();
    if start.distance_xz(grid.position(from)) > 0.3 {
        points.push(path::Waypoint { at: start, node: start_node, jump: None, low: false });
    }
    points.extend([point(from, None), point(to, Some(leap))]);
    let mut route = Route::new(points);
    eprintln!("TAKEOFF-ROUTE {:?} -> {:?} -> {:?}, {leap:?}", grid.position(start_node), grid.position(from), grid.position(to));
    let mut track = BodyTrack::default();
    let fix = Fix {
        fall: None,
        controller: None,
        gates: None,
        jump: None,
        carrying: None,
        time: 0,
        alive: true,
        inserted: 0,
        feet: Some(start),
        yaw,
        pitch: 0.0,
        keys: 0,
        speed: Some(0.0),
    };
    track.fixed(fix, &kin, Some(grid));
    let mut press = PressMatch::default();
    let mut walk = Walk { press: None, rest: None, ends: Vec::new(), lines: Vec::new() };
    let mut history: Vec<(Estimate, u32)> = Vec::new();
    for tick in 1..=600u32 {
        let time = tick * 50;
        let b = *track.estimate().expect("reckoned");
        let speed = b.velocity[0].hypot(b.velocity[1]);
        let pose = Pose { feet: b.feet, yaw: b.yaw, speed, velocity: b.velocity, known_at: b.time, seen_at: b.time, ..Default::default() };
        press.token.begin(time);
        let mut flyer = MapFlyer { body: b, world: PressWorld { kin: &kin, level: 1.0, grid }, press: &mut press };
        let (decision, walked) = motor.walk_with(&mut route, &pose, 5.0, |_| true, None, Some(&mut flyer));
        walk.lines.extend(motor.take_cast_line());
        if walked != Walked::OnTheWay {
            walk.ends.push(walked);
            if !matches!(walked, Walked::Off(_)) {
                return walk;
            }
        }
        let keys = motor.lined_keys(decision.keys);
        if keys & key::JUMP != 0 {
            walk.press = Some((b, keys));
            // The forward steps before the press back to a body at rest with no key held.
            let steps = history.iter().rev().take_while(|(_, k)| *k & key::FORWARD != 0).count();
            walk.rest = history
                .len()
                .checked_sub(steps)
                .map(|at| if steps == 0 { b } else { history[at].0 })
                .filter(|rest| rest.velocity[0].hypot(rest.velocity[1]) < 1e-3)
                .map(|rest| (rest, steps as u32));
            return walk;
        }
        history.push((b, keys));
        track.decided(time, keys, decision.turn, 0.0, &kin, Some(grid));
    }
    walk
}

/// [take-off rest] The ten links on the real maps (rev-75 map data): from a rest behind the take-off on the link's line (the
/// farthest of 0.6-2.5 m on its floor), and (Vector Laboratory's 1.12 m climb) from the bots' own rev-75 rests there (0.27 m
/// out, 0.13 m past, 0.46 m beside), the live motor walks to the link and presses; each press is the forecast's from the body
/// the motor pressed from, and lands in the port. Seven links press ([`PRESSED`]); the `TAKEOFF-REPLAY` rows are their presses
/// for the exe replay (rig_real_v3, `exe_rest_v1.py`). The other three are listed, not failed: Vector Laboratory's 1.12 m climb
/// lands from rest in the port only within 5 cm windows (0.00 m, not 0.05 m; 0.10 m with step 1 short), narrower than a tap; the
/// 2.14 m Mamayev Kurgan climb flies `SSSSSS` from its take-off rest on the sloped rock (OPEN: the exe's standing presses there
/// start 0.05-0.22 m off the floor); the 3 m gap needs a run-up its line does not have on the take-off's floor.
/// [take-off rest] The links of [`CASES`] the motor presses from the start behind them ([`takeoff_rest_presses_land_in_the_port`]).
const PRESSED: [&str; 7] = ["vl-30", "vl-65", "vl-10", "vl-4", "mk-m10", "mk-38", "mk-m2"];

#[test]
#[ignore = "a lab; needs SRP_MAPDATA_DIR and SRP_GAME_DATA"]
fn takeoff_rest_presses_land_in_the_port() {
    if super::real_maps::dir().is_none() {
        eprintln!("skipping: SRP_MAPDATA_DIR is not set");
        return;
    }
    let _ = super::real_maps::game_data();
    let t = Tuning::default();
    let kin = t.kin.clone();
    let mut worlds: Vec<(&str, Arc<World>)> = Vec::new();
    let mut pressed = 0;
    let mut missed = Vec::new();
    for (name, project, take_off, landing) in CASES {
        if !worlds.iter().any(|(p, _)| *p == project) {
            worlds.push((project, world_of(project)));
        }
        let world = &worlds.iter().find(|(p, _)| *p == project).unwrap().1;
        let grid = &world.grid;
        let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
        let l = dx.hypot(dz);
        let way = [dx / l, dz / l];
        let yaw = super::kin::yaw_of(way);
        // A point on a grid floor within 0.3 m of `p` flat and of the take-off's height, at that floor's height.
        let on_floor = |p: Vec3| {
            grid.locate(p, 0.4)
                .map(|node| grid.position(node))
                .filter(|at| at.distance_xz(p) <= 0.3 && (at.y - take_off.y).abs() <= 0.3)
                .map(|at| Vec3::new(p.x, at.y, p.z))
        };
        // The farthest start behind the take-off on the line, 0.6-2.5 m, on the take-off's own floor.
        let behind = [2.5f32, 2.0, 1.5, 1.2, 1.0, 0.8, 0.6]
            .into_iter()
            .find_map(|d| on_floor(Vec3::new(take_off.x - way[0] * d, take_off.y, take_off.z - way[1] * d)).map(|at| (d, at)));
        let Some((back, behind)) = behind else {
            eprintln!("TAKEOFF-NOSTART {name}: no floor 0.6-2.5 m behind the take-off at its height");
            missed.push(format!("{name} [no start]"));
            continue;
        };
        let behind_name = format!("behind {back:.1} m");
        let mut starts = vec![(behind_name.as_str(), behind)];
        if name == "vl-m1" {
            // The bots' own rests (the rev-75 log, 3326169b 182,950 / 268,200 / 291,300 ms), at their recorded heights.
            starts.push(("bot rest 0.27 m out", Vec3::new(-0.97, 20.61, -4.75)));
            starts.push(("bot rest 0.13 m past", Vec3::new(-1.37, 20.62, -4.73)));
            starts.push(("bot rest 0.46 m beside", Vec3::new(-1.10, 20.62, -5.25)));
        }
        for (start_name, start) in starts {
            let walk = walk_to_link(world, take_off, landing, start, yaw);
            for line in &walk.lines {
                eprintln!("TAKEOFF-LINE {name} [{start_name}] {line}");
            }
            let Some((at, keys)) = walk.press else {
                eprintln!("TAKEOFF-NOPRESS {name} [{start_name}] ends {:?}", walk.ends);
                assert!(!(PRESSED.contains(&name) && start_name.starts_with("behind")), "{name} [{start_name}]: no press");
                missed.push(format!("{name} [{start_name}]"));
                continue;
            };
            let world_of = PressWorld { kin: &kin, level: 1.0, grid };
            let outcome = press_forecast(&at, &PressPlan { walk: keys & !key::JUMP, press_in: 0, take_off, landing, after: AfterLanding::Hold }, &world_of);
            let before = -((at.feet.x - take_off.x) * way[0] + (at.feet.z - take_off.z) * way[1]);
            let side = (at.feet.x - take_off.x) * way[1] - (at.feet.z - take_off.z) * way[0];
            eprintln!(
                "TAKEOFF-PRESS\t{name}\t{project}\t{start_name}\t{:.4}\t{:.4}\t{:.4}\tspeed {:.3}\tkeys {keys:#x}\tbefore {before:.3}\tside {side:.3}\t{outcome:?}",
                at.feet.x,
                at.feet.y,
                at.feet.z,
                at.velocity[0].hypot(at.velocity[1])
            );
            // The exe replay's row (exe_rest_v1.py): the press as the client takes it. The press tick's keys move the body one more
            // ground step before its flight starts (the client's one-input lag, `body::press_forecast`), and the flight is the
            // client's short jump from that step's feet at its last flat travel (`motion::ClientBody::press_forward`), facing the
            // motor's heading: the replay puts the exe's body there at rest and flies that press. The rest and the walk-up's steps
            // the motor pressed after are on the row too.
            let start = press_chain(&at, keys & !key::JUMP, 1, &world_of)[1];
            let [hx, hz] = super::kin::forward(at.yaw);
            let (rest, steps) = walk.rest.map_or((Vec3::new(f32::NAN, f32::NAN, f32::NAN), u32::MAX), |(rest, steps)| (rest.feet, steps));
            eprintln!(
                "TAKEOFF-REPLAY\t{name}\t{project}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t0\t{hx:.6}\t{hz:.6}\t{:.4}\t{start_name}; rest ({:.3}, {:.3}, {:.3}) walk-up {steps}",
                take_off.x,
                take_off.y,
                take_off.z,
                landing.x,
                landing.y,
                landing.z,
                start.feet.x,
                start.feet.z,
                start.velocity[0].hypot(start.velocity[1]),
                rest.x,
                rest.y,
                rest.z
            );
            assert!(matches!(outcome, PressOutcome::Lands { .. }), "{name} [{start_name}]: the press does not land: {outcome:?}");
            pressed += 1;
        }
    }
    eprintln!("TAKEOFF-SUMMARY pressed {pressed}, no press {}: {missed:?}", missed.len());
}
