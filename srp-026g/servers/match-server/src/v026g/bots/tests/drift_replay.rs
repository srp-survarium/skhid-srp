//! A304: the server's own reckoning replayed on a real client match, to measure and test position drift against the client itself
//! (the bench's stand-in body is not the client).
//!
//! A recording's tables (`srp-rec-table`: `rec_worlds.csv`, every uploaded world's player blocks with feet, yaw, keys and speed;
//! `rec_inputs.csv`, the inputs relayed for every place, the server's bots among them) drive one [`BodyTrack`] a bot place, as
//! `Bots` does: each input is the bot's decided tick ([`BodyTrack::decided`]), each world a fix ([`BodyTrack::fixed`]) taken once the
//! ticks up to [`WORLD_LATE_MS`] past it are in (the bots get a world that late). Before each fix the reckoning's feet at its tick
//! ([`BodyTrack::reckoned_at`]) are compared with the world's: the drift the server logs as `nav: drift` (A294), here for every world.
//!
//! `SRP_A304_WORLDS`, `SRP_A304_INPUTS`: the tables; `SRP_A304_MAP`: the project (`level_08/day_2`); `SRP_MAPDATA_DIR`: the map
//! data; `SRP_BENCH_TUNING`: the tuning patch (the server's file); `SRP_A304_HUMANS`: the human places (default `0`);
//! `SRP_A304_OUT`: the CSV written, one row a world of a bot life after its first. Ignored; it prints a summary.
//! `SRP_A304_TICKS` (with `SRP_A304_ROWS` and `SRP_A304_REC`) [A325]: the reckoning tick by tick over chosen intervals, for the
//! first-divergence classifier against the reference body (the client's movement code on the same keys). The world is the live one:
//! built through the server's map store (which drops the map's meshes, as live); `SRP_A304_BUILT=<dir>` [A325] adds the store's built
//! files, so a run with the same grid rules reads the grid back instead of building it. `SRP_A304_WORLD=meshes` (or `SRP_A304_SLOPE`,
//! which needs the walker triangles) builds the old test world that keeps the meshes instead: not the live world.
//! `SRP_A304_LEVELS=<rec_levels.csv>` [A332]: each place's speed level from its match profile (`srp-rec-table`'s table), the body's
//! prior until a world shows the life's own, as the server sets it; without it the prior is 1.
//! `SRP_A304_EXT=<wplayers.csv>` [2e]: the decoder's player table of the same worlds (`recent_hits`, `mags`): each world's recent
//! hits for the stagger ([`BodyTrack::set_hits`], as `game/driven.rs` hands them), and each bot's reloads, from its RELOAD press to
//! halfway between the last world before its magazines filled and the first after (the server has the reflex's own note); the
//! sights' time after AIM goes up `SRP_A304_AIM_MS` (default 300: the rifles' `aim_time` 0.2-0.35 s; the server has its gun's).

use std::collections::HashMap;
use std::sync::Arc;

use mapdata::{NodeId, Vec3, World};

use super::super::body::{self, BodyTrack, Fix};
use super::super::drive::RimWalk;
use super::super::legs::LegDamage;
use super::bench::bench_tuning;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::side::Side;

/// A world reaches the bots this long after its tick, ms (the bench's own delay; the live one is 200-400).
const WORLD_LATE_MS: u32 = 300;

/// [2e] Each (place, world time)'s recent hits, and each place's reloads (from, until) ms (`SRP_A304_EXT`).
type ExtHits = HashMap<(usize, u32), Vec<(u32, f32)>>;
type Reloads = HashMap<usize, Vec<(u32, u32)>>;

struct WorldRow {
    time: u32,
    place: usize,
    fix: Fix,
    /// [A334] The block's kit in use, weapon in hands and the speed factors the server hands for them (`srp-rec-table`'s
    /// `kit,hands,speeds` columns); `None` where the table has none.
    supplies: Option<(u8, Option<u8>, Vec<f32>)>,
}

fn read_csv(path: &str) -> Vec<HashMap<String, String>> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut lines = text.lines();
    let head: Vec<String> = lines.next().expect("a header").split(',').map(str::to_owned).collect();
    lines
        .map(|line| head.iter().cloned().zip(line.split(',').map(str::to_owned)).collect())
        .collect()
}

/// [A332] Each place's speed factors from its match profile (`srp-rec-table`'s `rec_levels.csv`, fx-review's A332 writer): the
/// first kit's (the server's `game/driven.rs` takes kit 0 until a world names the kit in use) level with no weapon term
/// (`bot_skills::profile_movement_level_in(.., false)`) plus each weapon slot's own `movement_speed_modifier` (the weapon in hands'
/// term, `weapon_core::initialize` 0x2E2C9C), the primary (slot 7) first, then the kit's other weapons, then none. The place's
/// latest roster counts. The loaded rounds are not in the table's weight.
fn kit_levels(path: &str) -> HashMap<usize, Vec<f32>> {
    let mut latest: HashMap<usize, (u32, Vec<f32>)> = HashMap::new();
    for r in read_csv(path) {
        let num = |k: &str| r.get(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
        let (Some(roster), Some(place), Some(level)) =
            (r.get("roster").and_then(|v| v.parse::<u32>().ok()), r.get("place").and_then(|v| v.parse::<usize>().ok()), num("level_none"))
        else {
            continue;
        };
        if r.get("kit").map(String::as_str) != Some("0") || latest.get(&place).is_some_and(|(seen, _)| *seen > roster) {
            continue;
        }
        let mut weapons: Vec<(bool, f32)> = r
            .get("weapons")
            .map_or("", String::as_str)
            .split(';')
            .filter_map(|w| {
                let (slot, modifier) = w.split_once(':')?;
                Some((slot == "7", modifier.parse::<f32>().ok()?))
            })
            .collect();
        weapons.sort_by_key(|&(primary, _)| !primary);
        let mut levels: Vec<f32> = weapons.iter().map(|&(_, modifier)| (level + modifier).max(0.0)).collect();
        levels.push(level);
        latest.insert(place, (roster, levels));
    }
    latest.into_iter().map(|(place, (_, levels))| (place, levels)).collect()
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0)
}

/// [MK A] The bench's world of a map from its grid cache (`SRP_BENCH_GRID_CACHE`, `grid_cache::world`), as the bench builds it.
fn cached_world(project: &str) -> Arc<World> {
    let dir = super::real_maps::dir().expect("SRP_MAPDATA_DIR");
    let t = super::bench::bench_tuning();
    let bytes = std::fs::read(std::path::Path::new(&dir).join(mapdata::format::file_name(project))).unwrap();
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
    Arc::new(super::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), extras))
}

#[test]
#[ignore = "A304: needs a recording's tables and the map data (SRP_A304_*, SRP_MAPDATA_DIR)"]
fn drift_on_a_real_match() {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let (Some(worlds), Some(inputs), Some(project), Some(dir)) =
        (var("SRP_A304_WORLDS"), var("SRP_A304_INPUTS"), var("SRP_A304_MAP"), super::real_maps::dir())
    else {
        eprintln!("skipping: SRP_A304_WORLDS, SRP_A304_INPUTS, SRP_A304_MAP and SRP_MAPDATA_DIR are needed");
        return;
    };
    let humans: Vec<usize> = var("SRP_A304_HUMANS").unwrap_or_else(|| "0".into()).split(',').filter_map(|p| p.parse().ok()).collect();
    let tuning = bench_tuning();
    let kin = tuning.kin.clone();
    let loading = std::time::Instant::now();
    // `SRP_A304_BUILT=<dir>` [A325, the fast case bench]: the world through the server's own map store and its built files (grid,
    // sight tree, tactics keyed by the map file and the grid rules, `maps::read_or_build`): a run whose grid rules are the last
    // run's reads the grid back in seconds; only a grid-rule change builds it again (and writes it for the next run).
    // The world is the LIVE one by default: the map store builds it as the server does (and drops the map's meshes after the grid and
    // the sight tree, as live: a rule that read the walker triangles would find none here either), with or without built files. Only
    // `SRP_A304_WORLD=meshes` (and `SRP_A304_SLOPE`, which needs the walker triangles) builds the old test world that keeps them.
    let meshes = var("SRP_A304_WORLD").as_deref() == Some("meshes") || var("SRP_A304_SLOPE").is_some();
    // `SRP_A304_WORLD=cache` [MK A]: the bench's world from its grid cache (`SRP_BENCH_GRID_CACHE`, the round's grids).
    let cached = var("SRP_A304_WORLD").as_deref() == Some("cache");
    let world = match (meshes, var("SRP_A304_BUILT")) {
        _ if cached => cached_world(&project),
        (false, built) => {
            let maps = super::super::maps::Maps::configured_for(
                Some(std::path::PathBuf::from(&dir)),
                1,
                1,
                built.map(std::path::PathBuf::from),
                super::super::maps::GridRules::of(&tuning),
                crate::v026g::bots::maps::AtLoad::Build,
            );
            loop {
                match maps.get(&project) {
                    super::super::maps::MapState::Ready(base) => break base.world.clone(),
                    super::super::maps::MapState::Absent(why) => panic!("{project}: {why}"),
                    _ => std::thread::sleep(std::time::Duration::from_millis(20)),
                }
            }
        }
        (true, _) => {
            let file = std::path::Path::new(&dir).join(mapdata::format::file_name(&project));
            let map = mapdata::MapData::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            Arc::new(World::build_with(
                map,
                mapdata::CELL,
                tuning.grid_body(),
                tuning.needs_wall_clearance(),
                tuning.needs_open_sides(),
            ))
        }
    };
    eprintln!("A325 world of {project} in {:.1} s", loading.elapsed().as_secs_f32());
    // `SRP_A304_RAMP_AT=x,z;x,z`: the ramp marks (`grid.ramp_faces`) of the floors within 2 m of each point, then nothing else.
    if let Some(points) = var("SRP_A304_RAMP_AT") {
        let g = &*world.grid;
        for point in points.split(';') {
            let Some((x, z)) = point.split_once(',').and_then(|(x, z)| Some((x.parse::<f32>().ok()?, z.parse::<f32>().ok()?))) else {
                continue;
            };
            let near: Vec<(f32, Option<f32>)> = (0..g.len() as NodeId)
                .map(|node| (g.position(node), node))
                .filter(|(p, _)| (p.x - x).hypot(p.z - z) <= 2.0)
                .map(|(p, node)| (p.y, g.ramp_slope_deg(node)))
                .collect();
            let marked: Vec<f32> = near.iter().filter_map(|&(_, d)| d).collect();
            let (low, high) = near.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &(y, _)| (lo.min(y), hi.max(y)));
            eprintln!(
                "A304 ramp at ({x}, {z}) {project}: {} floors within 2 m (y {low:.2}-{high:.2}), {} marked {marked:?}",
                near.len(),
                marked.len()
            );
        }
        return;
    }
    // `SRP_A304_FREE=1`: the reckoning with no walk grid (free space), to weigh what the grid adds.
    let grid: Option<&mapdata::WalkGrid> = var("SRP_A304_FREE").is_none().then_some(&*world.grid);
    // [A318] The jump arc's walls, as a match's view keeps them (`Tracker::arc_walls`): the walker mesh, while the switch is on.
    let arc_walls = grid.is_some().then(|| body::walker_walls(&world));
    // The inputs, by time; the worlds, by the time they reach the bots.
    let mut ticks: Vec<(u32, usize, u32, (f32, f32))> = read_csv(&inputs)
        .iter()
        .filter_map(|r| {
            let place: usize = r.get("place")?.parse().ok()?;
            (!humans.contains(&place)).then_some(())?;
            Some((r.get("time")?.parse().ok()?, place, hex(r.get("actions")?), (r.get("rot_a")?.parse().ok()?, r.get("rot_b")?.parse().ok()?)))
        })
        .collect();
    ticks.sort_by_key(|t| (t.0, t.1));
    // [A325f] Each world's legs' `leg_damage` ends (`rec_motion.csv` beside the worlds, `leg6_damage_until` / `leg7_damage_until`:
    // each leg's latest type-4 end, empty if none; fx-bench's tools/rec-anim 88de4271), as the server reads them from the world
    // (`motion::Damage::leg_damage_ends`). Tables without the columns leave the gate out.
    let leg_ends: HashMap<(usize, u32), Vec<u32>> = {
        let path = worlds.replace("rec_worlds.csv", "rec_motion.csv");
        let rows = if path != worlds && std::path::Path::new(&path).exists() { read_csv(&path) } else { Vec::new() };
        rows.iter()
            .filter(|r| r.get("upload").is_some_and(|u| u == "0") && r.contains_key("leg6_damage_until"))
            .filter_map(|r| {
                let key = (r.get("place")?.parse().ok()?, r.get("time")?.parse().ok()?);
                let ends = ["leg6_damage_until", "leg7_damage_until"].iter().filter_map(|c| r.get(*c)?.parse::<u32>().ok()).collect();
                Some((key, ends))
            })
            .collect()
    };
    // [A318] Each world's vertical speed (`Fix::fall`, the controller's `fall_and_slide_velocity` y): a `fall_y` column of the
    // worlds, else `rec_motion.csv` beside them (the client tests' tables), by (time, place). Without either, none (as before).
    let motion_falls: HashMap<(u32, usize), f32> = {
        let path = std::path::Path::new(&worlds).with_file_name("rec_motion.csv");
        if path.exists() {
            read_csv(path.to_str().unwrap_or_default())
                .iter()
                .filter_map(|r| {
                    let fall: f32 = r.get("fall_y")?.parse().ok().filter(|v: &f32| v.is_finite())?;
                    Some(((r.get("time")?.parse().ok()?, r.get("place")?.parse().ok()?), fall))
                })
                .collect()
        } else {
            HashMap::new()
        }
    };
    // [2e] `SRP_A304_EXT`: each (place, time) world's recent hits and the rounds in its magazines.
    let (ext_hits, reloads): (ExtHits, Reloads) = match var("SRP_A304_EXT") {
        None => Default::default(),
        Some(path) => {
            let mut hits = HashMap::new();
            let mut rounds: HashMap<usize, Vec<(u32, u32)>> = HashMap::new();
            for r in read_csv(&path) {
                let (Some(place), Some(time)) =
                    (r.get("place").and_then(|v| v.parse::<usize>().ok()), r.get("time").and_then(|v| v.parse::<u32>().ok()))
                else {
                    continue;
                };
                let list: Vec<(u32, f32)> = r
                    .get("recent_hits")
                    .map_or("", String::as_str)
                    .split(';')
                    .filter_map(|h| {
                        let (at, power) = h.split_once(':')?;
                        Some((at.parse().ok()?, power.parse().ok()?))
                    })
                    .collect();
                hits.insert((place, time), list);
                let loaded: u32 =
                    r.get("mags").map_or("", String::as_str).split(';').filter_map(|m| m.rsplit(':').next()?.parse::<u32>().ok()).sum();
                rounds.entry(place).or_default().push((time, loaded));
            }
            let mut presses: HashMap<usize, Vec<u32>> = HashMap::new();
            let mut held: HashMap<usize, bool> = HashMap::new();
            for &(time, place, keys, _) in &ticks {
                let down = keys & crate::v026g::drive::key::RELOAD != 0;
                if down && !held.get(&place).copied().unwrap_or(false) {
                    presses.entry(place).or_default().push(time);
                }
                held.insert(place, down);
            }
            let mut windows: HashMap<usize, Vec<(u32, u32)>> = HashMap::new();
            for (place, times) in presses {
                let Some(seen) = rounds.get_mut(&place) else { continue };
                seen.sort_unstable();
                for at in times {
                    let Some(k) = seen.iter().rposition(|&(t, _)| t <= at) else { continue };
                    let before = seen[k].1;
                    if let Some(j) = (k + 1..seen.len()).take_while(|&j| seen[j].0 <= at + 6_000).find(|&j| seen[j].1 > before) {
                        let until = (seen[j - 1].0.max(at) + seen[j].0) / 2;
                        windows.entry(place).or_default().push((at, until));
                    }
                }
            }
            let n: usize = windows.values().map(Vec::len).sum();
            eprintln!("2e ext: {} worlds' hits, {n} reloads from {path}", hits.len());
            (hits, windows)
        }
    };
    let aim_out_ms: u32 = var("SRP_A304_AIM_MS").and_then(|v| v.parse().ok()).unwrap_or(300);
    let mut rows: Vec<WorldRow> = read_csv(&worlds)
        .iter()
        .filter_map(|r| {
            (r.get("upload")? == "0").then_some(())?;
            let place: usize = r.get("place")?.parse().ok()?;
            (!humans.contains(&place)).then_some(())?;
            let num = |k: &str| r.get(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
            let alive = r.get("alive")? == "1";
            let feet = (alive).then(|| Some(Vec3::new(num("fx")?, num("fy")?, num("fz")?))).flatten();
            Some(WorldRow {
                time: r.get("time")?.parse().ok()?,
                place,
                fix: Fix {
                    fall: num("fall_y")
                        .or_else(|| Some(*motion_falls.get(&(r.get("time")?.parse().ok()?, place))?))
                        .map(|vy| -vy),
                    time: r.get("time")?.parse().ok()?,
                    alive,
                    inserted: r.get("inserted")?.parse().ok()?,
                    feet,
                    yaw: num("yaw").unwrap_or(0.0),
                    pitch: num("pitch").unwrap_or(0.0),
                    keys: hex(r.get("keys")?),
                    speed: num("speed"),
                    // The tables carry no controller block (its crouch flags, normals and slide).
                    controller: None,
                    gates: None,
                    jump: None,
                    carried: None,
                },
                supplies: r.get("kit").and_then(|kit| kit.parse::<u8>().ok()).and_then(|kit| {
                    let speeds: Vec<f32> = r.get("speeds")?.split(';').filter_map(|v| v.parse().ok()).collect();
                    (!speeds.is_empty()).then(|| (kit, r.get("hands").and_then(|h| h.parse().ok()), speeds))
                }),
            })
        })
        .collect();
    rows.sort_by_key(|w| (w.time, w.place));
    let mut tracks: HashMap<usize, BodyTrack> = HashMap::new();
    // [A334] Each place's (kit, hands slot) whose speed factors the reckoning was last handed (`driven.rs`'s `speed_kits`).
    let mut hands_sent: HashMap<usize, (u8, Option<u8>)> = HashMap::new();
    // `SRP_A304_LEVELS=<rec_levels.csv>` [A332]: each reckoned place's profile level, the primary in hands
    // ([`BodyTrack::set_prior_level`], as the server's `game/driven.rs` sets it), until a world shows the life's own. Without it the
    // prior is 1.
    if let Some(path) = var("SRP_A304_LEVELS") {
        let levels = kit_levels(&path);
        for (&place, levels) in levels.iter().filter(|(place, _)| !humans.contains(place)) {
            let track = tracks.entry(place).or_default();
            track.set_prior_level(levels.first().copied());
            track.set_speed_candidates(levels.clone());
            // Sent for kit 0 with the hands unknown, as the server starts.
            hands_sent.insert(place, (0, None));
        }
        eprintln!("A332 levels: {} places from {path}", levels.len());
    }
    let mut out = String::from("place,time,gap,flat,height,meant,moved,ticks,walk,held,rx,ry,rz,wx,wy,wz\n");
    let (mut k, mut n, mut over) = (0usize, 0u32, 0u32);
    let mut held_kinds: HashMap<(&str, &str), u32> = HashMap::new();
    // `SRP_A304_SLOPE=1` [A318]: each drifting world's ground under the client's feet, at it and at the world before, by the client's
    // slide rule (`standin_slide::Ground::slides`): what of the drift a slide in the reckoning could take.
    let grounds = var("SRP_A304_SLOPE").map(|_| {
        let triangles = world.map.walker_triangles();
        let all = Arc::new(mapdata::RayTree::from_corners(triangles.iter().map(|t| t.v)));
        super::standin_slide::Grounds::new(&triangles, all)
    });
    let mut slope_kinds: HashMap<&str, u32> = HashMap::new();
    // `SRP_A304_HOLD=1` [A318]: each 'faster' world the grid held the reckoning in (the client walked 1 m+ more than the keys meant):
    // the floor it was held on against the floor under the client's feet, and the grid's links between them.
    let hold_probe = var("SRP_A304_HOLD").is_some();
    let mut arc_rays: Vec<u64> = Vec::new();
    // [A318] The time of each tick's reckoning (`decided`), with a jump under way and without: the arc's cost per jumping tick.
    let (mut jump_us, mut other_us): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let trace: Option<(usize, u32, u32)> = var("SRP_A318_TRACE").and_then(|v| {
        let mut it = v.split(',').map(|s| s.trim().parse::<u32>().ok());
        Some((it.next()?? as usize, it.next()??, it.next()??))
    });
    let mut hold_kinds: HashMap<&str, u32> = HashMap::new();
    let a_exe: Option<(usize, u32, u32)> = var("SRP_A_EXE").and_then(|v| {
        let mut it = v.split(',').map(|s| s.trim().parse::<u32>().ok());
        Some((it.next()?? as usize, it.next()??, it.next()??))
    });
    // `SRP_A_ROUTE=x,y,z;x,y,z;...` [MK A, the gave-up rule]: a route planned on the grid through these points (`path::plan` leg by
    // leg), the bot's route then; the `SRP_A_GUARD` lines add the forecast's end of the asked keys and whether it is on its way.
    let a_route: Option<super::super::path::Route> = var("SRP_A_ROUTE").and_then(|v| {
        let g = grid?;
        let at: Vec<Vec3> = v
            .split(';')
            .filter_map(|p| {
                let c: Vec<f32> = p.split(',').map(|c| c.trim().parse().unwrap_or(f32::NAN)).collect();
                (c.len() == 3).then(|| Vec3::new(c[0], c[1], c[2]))
            })
            .collect();
        let mut points: Vec<super::super::path::Waypoint> = Vec::new();
        for w in at.windows(2) {
            // A point with no height (y "-") takes the floor nearest it flat (the higher on a tie).
            let floor = |p: Vec3| {
                if p.y.is_finite() {
                    return g.locate(p, 3.0);
                }
                (0..g.len() as NodeId).min_by(|&m, &n| {
                    let (pm, pn) = (g.position(m), g.position(n));
                    (pm.distance_xz(p) - pm.y * 1e-3).total_cmp(&(pn.distance_xz(p) - pn.y * 1e-3))
                })
            };
            let (a, b) = (floor(w[0])?, floor(w[1])?);
            let leg = super::super::path::plan(g, a, b)?;
            let skip = usize::from(!points.is_empty());
            points.extend(leg.points().iter().skip(skip).cloned());
        }
        eprintln!("MKA route {} points: {}", points.len(), points.iter().take(40).map(|p| format!("({:.1},{:.1},{:.1})", p.at.x, p.at.y, p.at.z)).collect::<Vec<_>>().join(" "));
        Some(super::super::path::Route::new(points))
    });
    let a_guard: Option<(usize, u32, u32)> = var("SRP_A_GUARD").and_then(|v| {
        let mut it = v.split(',').map(|s| s.trim().parse::<u32>().ok());
        Some((it.next()?? as usize, it.next()??, it.next()??))
    });
    // `SRP_A304_TICKS=<csv>` [A325, the first-divergence classifier]: the reckoning tick by tick over each interval of the windows of
    // `SRP_A304_ROWS` (lines `rec,place,t0,t1[,note]`, the rows of this recording `SRP_A304_REC`; every interval without it): the state
    // after each decided tick, joined with the reference body's (the client's movement code on the same keys) by (place, world_t, tick).
    let windows: Option<Vec<(usize, u32, u32)>> = var("SRP_A304_ROWS").map(|path| {
        let rec = var("SRP_A304_REC").unwrap_or_default();
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
            .lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split(',').map(str::trim).collect();
                (f.len() >= 4 && f[0] == rec).then_some(())?;
                Some((f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?))
            })
            .collect()
    });
    let ticks_out = var("SRP_A304_TICKS");
    // Columns: rec (`SRP_A304_REC`), the feet and the velocity over the tick, the grid node within 0.5 m (-1 none), its floor height
    // (empty for none) and whether the grid held the step. The intended velocity is the reference's (`ivx,ivz`: the same kin both sides).
    let tick_rec = var("SRP_A304_REC").unwrap_or_default();
    let mut tick_rows = String::from("rec,place,world_t,tick,t,x,y,z,vx,vy,vz,node,floor_y,held\n");
    for w in rows {
        while k < ticks.len() && ticks[k].0 <= w.time + WORLD_LATE_MS {
            let (time, place, keys, turn) = ticks[k];
            let track = tracks.entry(place).or_default();
            track.set_walls(arc_walls.clone());
            // [2e] The bot's own gates as the driver hands them (`think.rs`): its reloads begun by now, its sights' time.
            if let Some(windows) = reloads.get(&place) {
                for &(from, until) in windows.iter().filter(|&&(from, _)| from <= time) {
                    track.note_reload(from, until);
                }
                track.set_aim_out_ms(aim_out_ms);
            }
            // `SRP_A_EXE=place,t0,n` [MK A, the exe pair]: at that place's tick t0, the body played on from a copy of its reckoning
            // by two arms of n ticks: the recorded keys ("recorded"), and the same keys with the given-up guard's veto on each tick
            // ("veto": the plain guard's swap or brake where the keys' own forecast falls). Each step's walk input (the client body's
            // own `Tick::walk`, its sprint flag) and the port's feet, for the exe rig (`MKAEXE` lines).
            if let Some((p, t0, n)) = a_exe
                && place == p
                && time == t0
                && let Some(g) = grid
            {
                let arm_ticks: Vec<(u32, u32, (f32, f32))> =
                    ticks[k..].iter().filter(|t| t.1 == place).take(n as usize).map(|t| (t.0, t.2, t.3)).collect();
                for arm in ["recorded", "veto"] {
                    let mut copy = track.clone();
                    let Some(first) = copy.estimate().and_then(|e| e.client) else {
                        eprintln!("MKAEXE {arm} no client body at {t0}");
                        continue;
                    };
                    let put = first.feet();
                    eprintln!("MKAEXE {arm} put {:.4} {:.4} {:.4}", put.x, put.y, put.z);
                    for &(t, rec_keys, turn) in &arm_ticks {
                        let Some(e) = copy.estimate().cloned() else { break };
                        let keys = if arm == "veto" {
                            let me = super::super::view::PlaceView {
                                place,
                                side: Side::SECOND,
                                part: crate::v026g::bots::side::Part::Whole,
                                bot: true,
                                present: true,
                                alive: true,
                                feet: e.feet,
                                yaw: e.yaw,
                                pitch: e.pitch,
                                velocity: e.velocity,
                                keys: e.keys,
                                health: 1.0,
                                spawned: 0,
                                kills: 0,
                                deaths: 0,
                                streak: 0,
                                carried: Carried::Nothing,
                                seen_at: 0,
                                late_ms: 0,
                                known_at: e.time,
                                quiet_steps: 0.0,
                                capsule_crouched: false,
                                seat_height_m: None,
                                fix_feet: None,
                                colliding_with_player: false,
                                by_night: Default::default(),
                            };
                            let client = e.client.is_some().then(|| (e, copy.level()));
                            let rel = super::super::kin::wrap(turn.0 - e.yaw);
                            match super::super::drive::lip_guard_with(&RimWalk { kept: e.kept, client, ..RimWalk::from_view(g, &kin, &me, rel, rec_keys, &[], 2) }, false) {
                                super::super::drive::LipGuard::Swapped(to) | super::super::drive::LipGuard::Braked(to) => to,
                                _ => rec_keys,
                            }
                        } else {
                            rec_keys
                        };
                        let before = e.client;
                        copy.decided(t, keys, turn, 0.0, &kin, grid);
                        let Some(after) = copy.estimate().cloned() else { break };
                        // The step's input, replayed on the body before it: the same feet to the bit, or the line says so.
                        let walker = super::super::client_walker::GridWalker(g);
                        let ck = client_body::Kin { level: copy.level(), legs_broken: false };
                        let (walk, same) = match (before, after.client) {
                            (Some(mut b), Some(a)) => {
                                let step = b.tick(&walker, ck, client_body::Input { keys: after.keys, yaw: after.yaw });
                                (step.walk, step.feet == a.feet())
                            }
                            _ => ([0.0, 0.0], false),
                        };
                        let feet = after.client.map_or(after.feet, |c| c.feet());
                        let on = after.client.map(|c| (c.controller().on_ground(&client_body::SETTINGS), c.controller().jumping));
                        eprintln!(
                            "MKAEXE {arm} {t} keys {keys:#x} walk {:.6} {:.6} sprint {} crouch {} feet {:.4} {:.4} {:.4} ground {} jumping {} same {same}",
                            walk[0],
                            walk[1],
                            u8::from(client_body::sprints(keys)),
                            u8::from(keys & crate::v026g::drive::key::CROUCH != 0),
                            feet.x,
                            feet.y,
                            feet.z,
                            u8::from(on.is_some_and(|o| o.0)),
                            u8::from(on.is_some_and(|o| o.1)),
                        );
                    }
                }
            }
            // `SRP_A_GUARD=place,from,to` [MK A]: the lip guard asked, before this tick's keys run, on the reckoned body the drive's
            // `me` is built from (think.rs), with the recorded keys and with forward + sprint (0x201), as the drive asks it.
            if let Some((p, from, to)) = a_guard
                && place == p
                && (from..=to).contains(&time)
                && let (Some(g), Some(e)) = (grid, track.estimate())
            {
                let e = *e;
                let me = super::super::view::PlaceView {
                    place,
                    side: Side::SECOND,
                    part: crate::v026g::bots::side::Part::Whole,
                    bot: true,
                    present: true,
                    alive: true,
                    feet: e.feet,
                    yaw: e.yaw,
                    pitch: e.pitch,
                    velocity: e.velocity,
                    keys: e.keys,
                    health: 1.0,
                    spawned: 0,
                    kills: 0,
                    deaths: 0,
                    streak: 0,
                    carried: Carried::Nothing,
                    seen_at: 0,
                    late_ms: 0,
                    known_at: e.time,
                    quiet_steps: 0.0,
                    capsule_crouched: false,
                    seat_height_m: None,
                    fix_feet: None,
                    colliding_with_player: false,
                    by_night: Default::default(),
                };
                let client = e.client.is_some().then(|| (e, track.level()));
                let rel = super::super::kin::wrap(turn.0 - e.yaw);
                let margin = body::RECKONING_M;
                let ask = |k: u32| super::super::drive::lip_guard_with(&RimWalk { kept: e.kept, margin, client, ..RimWalk::from_view(g, &kin, &me, rel, k, &[], 2) }, true);
                let node = g.locate(e.feet, 1.5);
                if let Some(route) = &a_route {
                    let mut r = route.clone();
                    r.progress(e.feet);
                    let view = body::Estimate { kept: e.kept, ..body::Estimate::of_view(&me, node) };
                    let (at, level) = client.unwrap_or((view, 1.0));
                    let stop = body::Stop { kin: &kin, level, grid: g, planned: &[], hold: 2, margin };
                    for k in [keys, 0x201] {
                        let end = super::super::drive::gave_up_landing(g, *body::stop_path(&at, k, rel, &stop).last().unwrap());
                        let way = r.ends_on_way(r.segment(), e.feet, end, super::super::drive::GAVE_UP_WAY_AHEAD_M, super::super::drive::GAVE_UP_WAY_M, mapdata::grid::LIP_DROP_M);
                        let next = r.points().get(r.segment() + 1).map(|p| p.at);
                        eprintln!(
                            "MKA {time} way keys {k:#x}: end ({:.2},{:.2},{:.2}) on the way {way}; route leg {} next {next:?}",
                            end.x,
                            end.y,
                            end.z,
                            r.segment()
                        );
                    }
                }
                let lip = |n: Option<NodeId>| n.is_some_and(|n| g.near_lip(n) || g.is_lip(n) || g.near_open_side(n));
                let ahead = Vec3::new(e.feet.x + e.velocity[0] * 0.4, e.feet.y, e.feet.z + e.velocity[1] * 0.4);
                eprintln!(
                    "MKA {time} keys {keys:#x} feet ({:.2},{:.2},{:.2}) v ({:.2},{:.2}) node {node:?} lip {} ahead {} client {} kept {:?}: recorded {:?}, 0x201 {:?}, 0x1 {:?}",
                    e.feet.x,
                    e.feet.y,
                    e.feet.z,
                    e.velocity[0],
                    e.velocity[1],
                    lip(node),
                    lip(g.locate(ahead, 1.0)),
                    client.is_some(),
                    e.kept.as_ref().map(|k| k.airborne()),
                    ask(keys),
                    ask(0x201),
                    ask(0x1),
                );
            }
            let rays_before = super::super::jump_arc::RAYS.load(std::sync::atomic::Ordering::Relaxed);
            let started = std::time::Instant::now();
            track.decided(time, keys, turn, 0.0, &kin, grid);
            let us = started.elapsed().as_secs_f64() * 1e6;
            // [A318] The jump arc's rays and time on this tick, while a jump is under way (its cost per jumping tick).
            if track.estimate().is_some_and(|e| e.arc.is_some()) {
                arc_rays.push(super::super::jump_arc::RAYS.load(std::sync::atomic::Ordering::Relaxed) - rays_before);
                jump_us.push(us);
            } else {
                other_us.push(us);
            }
            // `SRP_A318_TRACE=place,from,to` [A318]: that place's reckoned body after each of its ticks in the window.
            if let Some((p, from, to)) = trace
                && place == p
                && (from..=to).contains(&time)
                && let Some(e) = track.estimate()
            {
                eprintln!(
                    "A318 trace {time} keys {keys:#x} feet ({:.2},{:.2},{:.2}) v ({:.2},{:.2}) node {:?} arc {:?}",
                    e.feet.x, e.feet.y, e.feet.z, e.velocity[0], e.velocity[1], e.node, e.arc
                );
            }
            k += 1;
        }
        let track = tracks.entry(w.place).or_default();
        let before = track.fix().filter(|f| f.alive && f.inserted == w.fix.inserted).and_then(|f| f.feet);
        let reckoned = track.reckoned_at(w.time);
        // [A325] The interval's ticks, before this world puts the track right.
        if let (Some(_), Some(start), Some(was)) = (&ticks_out, before, track.fix().map(|f| f.time)) {
            let wanted = windows.as_ref().is_none_or(|ws| ws.iter().any(|&(p, t0, t1)| p == w.place && (t0..=t1).contains(&w.time)));
            if wanted {
                let mut last = (was, start);
                for (i, (t, feet, held)) in track.trail_between(was, w.time).into_iter().enumerate() {
                    let dt = (t.saturating_sub(last.0)).max(1) as f32 / 1000.0;
                    let v = (feet - last.1) * (1.0 / dt);
                    let located = world.grid.locate(feet, 0.5);
                    let node = located.map_or(-1, i64::from);
                    let floor_y = located.map_or(String::new(), |n| format!("{:.3}", world.grid.position(n).y));
                    tick_rows.push_str(&format!(
                        "{tick_rec},{},{was},{},{t},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{node},{floor_y},{}\n",
                        w.place,
                        i + 1,
                        feet.x,
                        feet.y,
                        feet.z,
                        v.x,
                        v.y,
                        v.z,
                        u8::from(held)
                    ));
                    last = (t, feet);
                }
            }
        }
        // [A334] A new kit in use or weapon in hands: the speed factors the server hands for them (`driven.rs::observe_stock`).
        if let (Some(sent), Some((kit, hands, speeds))) = (hands_sent.get_mut(&w.place), &w.supplies)
            && *sent != (*kit, *hands)
        {
            *sent = (*kit, *hands);
            track.set_speed_candidates(speeds.clone());
        }
        // [A325f] The world's leg state, as `game/driven.rs` hands it (`Bots::hurt`).
        if let Some(ends) = leg_ends.get(&(w.place, w.time)) {
            track.set_leg_damage(LegDamage::of(ends, w.time));
        }
        // [2e] The world's recent hits on the body, as `game/driven.rs` hands them (`Bots::hits`).
        if let Some(hits) = ext_hits.get(&(w.place, w.time)) {
            track.set_hits(hits);
        }
        let feet = w.fix.feet;
        let speed = w.fix.speed;
        if let Some((p, from, to)) = a_guard
            && w.place == p
            && (from..=to).contains(&w.time)
        {
            eprintln!("MKA {} WORLD feet {feet:?} speed {speed:?} reckoned then {reckoned:?}", w.time);
        }
        let new_life = track.fixed(w.fix, &kin, grid);
        if let Some((p, from, to)) = trace
            && w.place == p
            && (from..=to).contains(&w.time)
        {
            eprintln!("A318 trace {} WORLD feet {feet:?} reckoned {reckoned:?} arc after fix {:?}", w.time, track.estimate().map(|e| e.arc));
        }
        let (Some(feet), Some(reckoned), Some(from), false) = (feet, reckoned, before, new_life) else {
            continue;
        };
        let flat = reckoned.distance_xz(feet);
        let height = reckoned.y - feet.y;
        n += 1;
        over += u32::from(flat >= 1.0 || height.abs() >= 1.0);
        if let (Some(g), true) = (&grounds, flat >= 1.0 || height.abs() >= 1.0) {
            use super::standin_slide::Ground;
            let still = speed.is_some_and(|s| s < 0.1);
            let (at, was) = (g.under(feet), g.under(from));
            let kind = if [at, was].iter().flatten().any(|ground| ground.slides(false)) {
                "the client's ground slides a body moving or not (by_slope over 55 deg, or dont_walk)"
            } else if [at, was].iter().flatten().any(|ground| ground.slides(true)) {
                if still { "still on by_slope ground of 45-55 deg (slides a body standing)" } else { "moving on by_slope ground of 45-55 deg (holds a moving body)" }
            } else if [at, was].iter().flatten().any(|ground| matches!(ground, Ground::Walk(deg) | Ground::Slope(deg) if *deg >= 30.0)) {
                "ground of 30 deg or more the client holds (walk face, or by_slope under 45)"
            } else if at.is_none() {
                "no face under the client's feet"
            } else {
                "ground under 30 deg"
            };
            // Whether the walk grid has a floor where the client stands (a floor the client cannot hold is a grid matter).
            let floored = world.grid.locate(feet, 0.5).is_some_and(|node| (world.grid.position(node).y - feet.y).abs() < 0.5);
            let kind: &str = match (kind.starts_with("the client's ground slides") || kind.starts_with("still on"), floored) {
                (true, true) => if kind.starts_with("still") { "still slide, the grid has a floor there" } else { "slide, the grid has a floor there" },
                (true, false) => if kind.starts_with("still") { "still slide, no grid floor there" } else { "slide, no grid floor there" },
                _ => kind,
            };
            let seen = slope_kinds.entry(kind).or_insert(0);
            *seen += 1;
            if kind.ends_with("the grid has a floor there") && *seen <= 4 {
                eprintln!("A318 slope sample: {kind} at ({:.2}, {:.2}, {:.2}) ground {at:?} before {was:?}", feet.x, feet.y, feet.z);
            }
        }
        let iv = track.last_interval().unwrap_or_default();
        // What the grid has where a held reckoning stopped and where the client's feet are (A304: what kind of hold).
        if hold_probe && iv.held_ticks > 0 && flat >= 1.0 && track.last_meant().is_some_and(|m| from.distance_xz(feet) - m >= 1.0) {
            let g = &*world.grid;
            let held = g.locate(reckoned, 1.0);
            let at = g.locate(feet, 0.5).filter(|&node| (g.position(node).y - feet.y).abs() < 0.5);
            let kind = match (held, at) {
                (None, _) => "the reckoning held off the grid",
                (_, None) => "no grid floor under the client's feet (the grid lacks the client's floor)",
                (Some(h), Some(a)) if h == a => "the client's floor is the held floor",
                (Some(h), Some(a)) => match (way_within(g, h, a, 12, true), way_within(g, h, a, 12, false)) {
                    (true, _) => "linked by walk links within 12 (the reckoning did not follow)",
                    (false, true) => "linked within 12 only through a drop or a jump",
                    (false, false) => "no way within 12 links (the grid lacks the link)",
                },
            };
            let seen = hold_kinds.entry(kind).or_insert(0);
            *seen += 1;
            if *seen <= 3 {
                eprintln!(
                    "A318 hold sample: {kind}: client ({:.2}, {:.2}, {:.2}), held ({:.2}, {:.2}, {:.2})",
                    feet.x, feet.y, feet.z, reckoned.x, reckoned.y, reckoned.z
                );
            }
        }
        if iv.held_ticks > 0 && flat >= 1.0 {
            let g = &*world.grid;
            let floor = |p: Vec3| g.locate(p, 2.0).map(|node| (node, g.position(node).distance_xz(p), (g.position(node).y - p.y).abs()));
            let at_world = match floor(feet) {
                None => "no floor within 2 m of the client's feet",
                Some((_, _, dy)) if dy > 0.6 => "the nearest floor to the client's feet is another level",
                Some((_, d, _)) if d > 0.4 => "the client's feet 0.4-2 m off any floor (eroded or missing)",
                Some(_) => "a floor under the client's feet",
            };
            let at_held = match floor(reckoned) {
                Some((node, _, _)) if g.is_lip(node) || g.near_lip(node) => "held at a lip",
                Some((node, _, _)) if g.near_fall(node) => "held by a fall's edge",
                Some(_) => "held on a plain floor (a wall or an edge)",
                None => "held off the grid",
            };
            *held_kinds.entry((at_held, at_world)).or_insert(0u32) += 1;
        }
        out.push_str(&format!(
            "{},{},{},{flat:.3},{height:.3},{:.3},{:.3},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}\n",
            w.place,
            w.time,
            track.gap_of(w.time).unwrap_or(0),
            track.last_meant().unwrap_or(f32::NAN),
            from.distance_xz(feet),
            iv.ticks,
            iv.walk_ticks,
            iv.held_ticks,
            reckoned.x,
            reckoned.y,
            reckoned.z,
            feet.x,
            feet.y,
            feet.z,
        ));
    }
    if let Some(path) = var("SRP_A304_OUT") {
        std::fs::write(&path, out).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    if !arc_rays.is_empty() {
        arc_rays.sort_unstable();
        let mean = arc_rays.iter().sum::<u64>() as f64 / arc_rays.len() as f64;
        let p99 = arc_rays[(arc_rays.len() * 99 / 100).min(arc_rays.len() - 1)];
        eprintln!(
            "A318 rays {project}: {} jumping ticks, rays a tick mean {mean:.1} p99 {p99} max {}",
            arc_rays.len(),
            arc_rays[arc_rays.len() - 1]
        );
    }
    let stats = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        (v.len(), mean, v.get((v.len() * 99 / 100).min(v.len().saturating_sub(1))).copied().unwrap_or(0.0))
    };
    let ((nj, mj, pj), (no, mo, po)) = (stats(&mut jump_us), stats(&mut other_us));
    eprintln!(
        "A318 cost {project}: {nj} jumping ticks, decided us mean {mj:.1} p99 {pj:.1}; {no} other ticks mean {mo:.1} p99 {po:.1}; client steps {}; client walker {} bytes",
        super::super::body::client_steps::total(),
        world.grid.client_walker_bytes()
    );
    if let Some(path) = &ticks_out {
        std::fs::write(path, tick_rows).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    eprintln!(
        "A304 replay {project}: {n} worlds of bots compared, {over} drifting (1 m+), {:.1} %",
        100.0 * over as f64 / n.max(1) as f64
    );
    let mut holds: Vec<_> = hold_kinds.into_iter().collect();
    holds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (kind, count) in holds {
        eprintln!("A318 hold drift: {count} {kind}");
    }
    let mut slopes: Vec<_> = slope_kinds.into_iter().collect();
    slopes.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (kind, count) in slopes {
        eprintln!("A318 slope drift: {count} {kind}");
    }
    let mut kinds: Vec<_> = held_kinds.into_iter().collect();
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for ((held, world), count) in kinds {
        eprintln!("A304 held drift: {count} {held}; {world}");
    }
}

/// [A318] Whether the walk grid has a way from `from` to `to` within `steps` links (only walk links with `walk_only`).
fn way_within(grid: &mapdata::WalkGrid, from: NodeId, to: NodeId, steps: usize, walk_only: bool) -> bool {
    let mut seen = std::collections::HashSet::from([from]);
    let mut front = vec![from];
    for _ in 0..steps {
        let mut next = Vec::new();
        for node in front {
            for (n, kind) in grid.links(node) {
                if walk_only && kind != mapdata::LinkKind::Walk {
                    continue;
                }
                if n == to {
                    return true;
                }
                if seen.insert(n) {
                    next.push(n);
                }
            }
        }
        front = next;
    }
    false
}

/// [A332] [`kit_levels`]: kit 0 of the place's latest roster, the primary in hands first, the kit's other weapons, then none.
#[test]
fn kit_levels_take_kit_zero_of_the_latest_roster() {
    let path = std::env::temp_dir().join(format!("a332-levels-{}.csv", std::process::id()));
    std::fs::write(
        &path,
        "match,roster,place,team,kit,level_none,weight,weapons\n\
         m,1,0,0,0,0.9000,30.000,7:0.000\n\
         m,2,0,0,0,0.9500,30.000,3:-0.020;7:0.010\n\
         m,2,0,0,1,0.8000,40.000,7:0.000\n\
         m,1,1,1,0,0.9700,20.000,\n",
    )
    .unwrap();
    let levels = kit_levels(path.to_str().unwrap());
    std::fs::remove_file(&path).ok();
    let near = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    assert!(near(&levels[&0], &[0.96, 0.93, 0.95]), "{:?}", levels[&0]);
    assert!(near(&levels[&1], &[0.97]), "{:?}", levels[&1]);
}
