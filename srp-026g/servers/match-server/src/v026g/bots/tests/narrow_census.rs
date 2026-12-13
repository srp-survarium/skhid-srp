//! [nav-pocket] The census of `mapdata::grid::narrow`'s two rules on grids already built (read back, nothing rebuilt): per grid,
//! the pocket exits no usable client press lands and the pockets that leaves shut (rule (a), every grid's since S10c step 3), and the
//! narrow jump links taught a usable press or cut (rule (b), `Body::jump_window_cut`), each with its places, for the exe's check.
//!
//! ```text
//! SRP_MAPDATA_DIR=<mapdata dir> SRP_NARROW_GRIDS="level_06/day_2=<grid .bin> ..." cargo test -p match-server --release --lib \
//!     narrow_census -- --ignored --nocapture
//! ```
//!
//! A grid file's key is the 16 hex digits at the end of its name (`bench-grid-<src>-<key>.bin`). The grids carry the build's
//! sizes only: the census flies with the default tuning's body ([`Tuning::grid_body`]), checked against them.

use crate::v026g::bots::tuning::Tuning;

/// [notches, props] The map's placements and the grid's floors around points (`SRP_NARROW_OBJECTS`: `<project> x y z r`, `;`
/// between points; `SRP_MAPDATA_DIR`; the grids of `SRP_NARROW_GRIDS`): each placement within `r` m flat of the point with its
/// library's name, the library the walker meets in its place (`MapData::libraries_met`), whether the walker's filter meets it,
/// its faces; then each grid floor within `r` with its links. Read only.
#[test]
#[ignore = "needs SRP_NARROW_OBJECTS, SRP_MAPDATA_DIR and SRP_NARROW_GRIDS"]
fn narrow_objects() {
    let (Some(dir), Ok(points)) = (super::real_maps::dir(), std::env::var("SRP_NARROW_OBJECTS")) else {
        eprintln!("skipping: SRP_MAPDATA_DIR or SRP_NARROW_OBJECTS is not set");
        return;
    };
    let grids: std::collections::HashMap<String, String> = std::env::var("SRP_NARROW_GRIDS")
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|p| p.split_once('=').map(|(a, b)| (a.to_owned(), b.to_owned())))
        .collect();
    let body = Tuning::default().grid_body();
    for spec in points.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let w: Vec<&str> = spec.split_whitespace().collect();
        let project = w[0];
        let v = |i: usize| w[i].parse::<f32>().expect("a number");
        let (p, r) = (mapdata::Vec3::new(v(1), v(2), v(3)), v(4));
        let map = mapdata::MapData::from_bytes(&std::fs::read(dir.join(mapdata::format::file_name(project))).expect("the map file")).expect("a map");
        let walker = mapdata::project::CollisionFilter::WALKER;
        let met = map.libraries_met(walker);
        println!("objects {project} ({:.2}, {:.2}, {:.2}) r {r}:", p.x, p.y, p.z);
        for (i, pl) in map.placements.iter().enumerate() {
            if pl.position.distance_xz(p) > r {
                continue;
            }
            let lib = &map.libraries[pl.library as usize];
            let m = &map.libraries[met[pl.library as usize] as usize];
            println!(
                "objects {project}   placement {i} at ({:.2}, {:.2}, {:.2}) cgroup {} cmask {} walker {} library {} ({} faces) met as {} ({} faces)",
                pl.position.x,
                pl.position.y,
                pl.position.z,
                pl.cgroup,
                pl.cmask,
                walker.meets(pl.cgroup, pl.cmask),
                lib.name,
                lib.faces.len(),
                m.name,
                m.faces.len()
            );
        }
        let Some(path) = grids.get(project) else { continue };
        let path = std::path::Path::new(path);
        let name = path.file_stem().and_then(|n| n.to_str()).expect("a grid file name");
        let key = u64::from_str_radix(&name[name.len() - 16..], 16).expect("the grid key at the name's end");
        let grid = mapdata::WalkGrid::read(path, key, body).expect("the grid");
        for n in (0..grid.len() as mapdata::NodeId).filter(|&n| grid.position(n).distance_xz(p) <= r && (grid.position(n).y - p.y).abs() <= 2.0) {
            let at = grid.position(n);
            let links: Vec<String> = grid
                .links(n)
                .map(|(t, k)| {
                    let q = grid.position(t);
                    format!("{k:?}->({:.2}, {:.2}, {:.2})", q.x, q.y, q.z)
                })
                .collect();
            println!(
                "objects {project}   floor {n} ({:.2}, {:.2}, {:.2}) reached {} pocket {} links {}",
                at.x,
                at.y,
                at.z,
                grid.reached(n),
                grid.in_pocket(n),
                links.join(" ")
            );
        }
    }
}

/// The surfaces of the game's shapes in vertical columns (`SRP_NARROW_MAPFILES`: map files; `SRP_NARROW_COLUMNS`: `x0 z0 x1 z1
/// step y_low y_high`): a 5 cm sphere swept down each column from `y_high` to `y_low`, each surface it meets (height, normal's
/// y), for laying two map files' shapes side by side at one place.
#[test]
#[ignore = "needs SRP_NARROW_MAPFILES and SRP_NARROW_COLUMNS"]
fn narrow_columns() {
    let (Ok(files), Ok(columns)) = (std::env::var("SRP_NARROW_MAPFILES"), std::env::var("SRP_NARROW_COLUMNS")) else {
        eprintln!("skipping: SRP_NARROW_MAPFILES or SRP_NARROW_COLUMNS is not set");
        return;
    };
    let c: Vec<f32> = columns.split_whitespace().map(|x| x.parse().expect("a number")).collect();
    let [x0, z0, x1, z1, step, low, high] = c[..] else { panic!("x0 z0 x1 z1 step y_low y_high") };
    for file in files.split_whitespace() {
        let map = mapdata::MapData::from_bytes(&std::fs::read(file).expect("the map file")).expect("a map");
        let world = mapdata::controller::Collision::build_exe(&map).expect("the game's shapes");
        let mut x = x0;
        while x <= x1 + 1e-4 {
            let mut z = z0;
            while z <= z1 + 1e-4 {
                let (mut y, mut hits) = (high, Vec::new());
                while y > low && hits.len() < 8 {
                    let shape = mapdata::controller::Shape::Sphere { centre: mapdata::Vec3::new(x, y, z), radius: 0.05 };
                    let mut first: Option<mapdata::controller::Contact> = None;
                    world.sweep_each_to(shape, mapdata::Vec3::new(x, low, z), |c| {
                        if first.as_ref().is_none_or(|f| c.t < f.t) {
                            first = Some(c);
                        }
                    });
                    let Some(hit) = first else { break };
                    hits.push(format!("{:.2}/{:.2}/{:?}", hit.point.y, hit.normal.y, hit.object));
                    y = hit.point.y - 0.12;
                }
                println!("column {file} ({x:.2}, {z:.2}): {}", hits.join(" "));
                z += step;
            }
            x += step;
        }
    }
}

/// The builder's flight of one press, step by step (`SRP_NARROW_FEED`: `<map file> fx fy fz tx ty tz <gait> <lead m>`, gait
/// `walk`, `stand`, `slow=<n>`, `sprint`; `;` between presses): the flyer's own `press_flights` at the default tuning's body on
/// the game's shapes, every variant, each step's feet, ground and jump flags, for laying against `jump-feed-tip`'s feed and the
/// exe's steps.
#[test]
#[ignore = "needs SRP_NARROW_FEED"]
fn narrow_feed() {
    let Ok(feeds) = std::env::var("SRP_NARROW_FEED") else {
        eprintln!("skipping: SRP_NARROW_FEED is not set");
        return;
    };
    use mapdata::controller::jump::{self, Kind, Kits, Neighbour};
    let body = Tuning::default().grid_body();
    let (_, s) = body.controller();
    let kits = Kits { body: jump::WALK_CAP_MS, fastest: body.fastest_walk_cap };
    // SRP_NARROW_GROUND=<n>: that many ground steps after the landing instead of the builder's FallOn.
    let ground = match std::env::var("SRP_NARROW_GROUND").ok().and_then(|n| n.parse().ok()) {
        Some(n) => jump::Ground::Steps(n),
        None => jump::Ground::FallOn { drop: body.max_drop + body.max_jump },
    };
    for feed in feeds.split(';').map(str::trim).filter(|f| !f.is_empty()) {
        let w: Vec<&str> = feed.split_whitespace().collect();
        let map = mapdata::MapData::from_bytes(&std::fs::read(w[0]).expect("the map file")).expect("a map");
        // The game's shapes as the build flies them (`MapData::grid_*`: `Collision::build_exe` alone; `with_caster` would put the
        // walker triangles back in their place).
        let world = mapdata::controller::Collision::build_exe(&map).expect("the game's shapes");
        let v = |i: usize| w[i].parse::<f32>().expect("a number");
        let (a, b) = (mapdata::Vec3::new(v(1), v(2), v(3)), mapdata::Vec3::new(v(4), v(5), v(6)));
        let len = a.distance_xz(b).max(1e-4);
        let way = ((b.x - a.x) / len, (b.z - a.z) / len);
        let kind = match w[7] {
            "walk" => Kind::Walk,
            "stand" => Kind::Slow(0),
            "sprint" => Kind::Sprint,
            g => Kind::Slow(g.strip_prefix("slow=").expect("a gait").parse().expect("a step count")),
        };
        let n = Neighbour { lead: 0.0, side: 0.0, turn: 0.0, dy: 0.0, fastest: false };
        let flights = mapdata::motion::flights::press_flights(&world, &s, a, way, kind, v(8), n, kits, ground);
        println!("feed {feed}: {} flights", flights.as_ref().map_or(0, Vec::len));
        for (k, steps) in flights.iter().flatten().enumerate() {
            for st in steps {
                println!(
                    "feed {k} step {} feet {:.4} {:.4} {:.4} ground {} jumping {}",
                    st.n,
                    st.feet.x,
                    st.feet.y,
                    st.feet.z,
                    u8::from(st.on_ground),
                    u8::from(st.in_jump)
                );
            }
            // A body put still where the flight ends, stepped with no walk (`ClientBody::at_rest_or_wedged`): does it stay?
            if let Some(end) = steps.last() {
                let rest = mapdata::motion::ClientBody::at_rest_or_wedged(&mapdata::motion::Pass { world: &world, settings: &s }, end.feet, 0.0);
                let at = rest.body().map(|b| b.feet());
                println!("feed {k} put-still {:?}", at.map(|f| (f.x, f.y, f.z)));
            }
        }
    }
}

#[test]
#[ignore = "needs SRP_MAPDATA_DIR and SRP_NARROW_GRIDS"]
fn narrow_census() {
    let (Some(dir), Ok(grids)) = (super::real_maps::dir(), std::env::var("SRP_NARROW_GRIDS")) else {
        eprintln!("skipping: SRP_MAPDATA_DIR or SRP_NARROW_GRIDS is not set");
        return;
    };
    let body = Tuning::default().grid_body();
    for pair in grids.split_whitespace() {
        let (project, path) = pair.split_once('=').expect("<project>=<grid file>");
        let path = std::path::Path::new(path);
        let name = path.file_stem().and_then(|n| n.to_str()).expect("a grid file name");
        let key = u64::from_str_radix(&name[name.len() - 16..], 16).expect("the grid key at the name's end");
        let bytes = std::fs::read(dir.join(mapdata::format::file_name(project))).expect("the map file");
        let map = mapdata::MapData::from_bytes(&bytes).expect("a map");
        let started = std::time::Instant::now();
        let mut grid = mapdata::WalkGrid::read(path, key, body).expect("the grid");
        grid.narrow_census_body(body);
        // The probes (`SRP_NARROW_PROBES`, a TSV of the match's press-forecast tries: forecast_links_v1.py): each try's link on
        // this grid, its stored press and mask, and whether its press is usable.
        if let Ok(probes) = std::env::var("SRP_NARROW_PROBES") {
            for row in std::fs::read_to_string(&probes).expect("the probes").lines().skip(1) {
                let w: Vec<&str> = row.split('\t').collect();
                if w.len() < 12 || w[1] != project {
                    continue;
                }
                let v = |i: usize| w[i].parse::<f32>().expect("a number");
                let (a, b) = (mapdata::Vec3::new(v(6), v(7), v(8)), mapdata::Vec3::new(v(9), v(10), v(11)));
                let near = |n: mapdata::NodeId, p: mapdata::Vec3| grid.position(n).distance_xz(p) <= 0.06 && (grid.position(n).y - p.y).abs() <= 0.06;
                let what = match grid.off_links().iter().find(|l| near(l.from, a) && near(l.to, b)) {
                    Some(l) => {
                        let mask = l.share.mask();
                        format!(
                            "{:?} {:?} mask {:#06x} usable {}",
                            l.kind,
                            l.press,
                            mask.map_or(0, |m| m.bits()),
                            mask.is_some_and(mapdata::grid::narrow::usable)
                        )
                    }
                    None => "no off link".to_owned(),
                };
                println!("probe {project}\t{}\t{}\t{}\t{}\t{}\t{what}", w[0], w[2], w[3], w[5], &row[row.find(w[6]).unwrap_or(0)..]);
            }
        }
        if std::env::var("SRP_NARROW_PROBES_ONLY").is_ok() {
            continue;
        }
        let (_, s) = body.controller();
        // The game's shapes as the build flies them (`MapData::grid_*`: `Collision::build_exe` alone; `with_caster` would put the
        // walker triangles back in their place).
        let world = mapdata::controller::Collision::build_exe(&map).expect("the game's shapes");
        // The exits to fly by hand (`SRP_NARROW_EXITS`, `<project> fx fy fz tx ty tz` split by `;`): each pair's floors, whether the
        // take-off is in a pocket and links to the landing, and the flights' verdict as a pocket exit.
        for spec in std::env::var("SRP_NARROW_EXITS").unwrap_or_default().split(';').filter(|s| s.trim().starts_with(project)) {
            let v: Vec<f32> = spec.split_whitespace().skip(1).map(|x| x.parse().expect("a number")).collect();
            let (a, b) = (mapdata::Vec3::new(v[0], v[1], v[2]), mapdata::Vec3::new(v[3], v[4], v[5]));
            let (Some(from), Some(to)) = (grid.locate(a, 0.3), grid.locate(b, 0.3)) else {
                println!("exit {project} {a:?} -> {b:?}: no floor");
                continue;
            };
            let (p, q) = (grid.position(from), grid.position(to));
            let exit = mapdata::grid::PocketExit {
                from,
                to,
                rise: q.y - p.y,
                across: q.distance_xz(p),
                jump: mapdata::ExitJump::Standing,
                reach: mapdata::ExitReach::Takes,
            };
            println!(
                "exit {project} {p:?} -> {q:?}: in pocket {} shut {} returns {} linked {:?}: {:?}",
                grid.in_pocket(from),
                grid.in_shut_pocket(from),
                grid.returns(from),
                grid.links(from).find(|&(n, _)| n == to).map(|(_, k)| k),
                grid.exit_flight(&exit, &world, &s)
            );
        }
        // The links to score press by press (`SRP_NARROW_LINKS`, `<project> fx fy fz tx ty tz` split by `;`): the off link there,
        // its verdict, and each press's rest floor and mask.
        for spec in std::env::var("SRP_NARROW_LINKS").unwrap_or_default().split(';').filter(|s| s.trim().starts_with(project)) {
            let v: Vec<f32> = spec.split_whitespace().skip(1).map(|x| x.parse().expect("a number")).collect();
            let (a, b) = (mapdata::Vec3::new(v[0], v[1], v[2]), mapdata::Vec3::new(v[3], v[4], v[5]));
            let near = |n: mapdata::NodeId, p: mapdata::Vec3| grid.position(n).distance_xz(p) <= 0.06 && (grid.position(n).y - p.y).abs() <= 0.06;
            let Some(l) = grid.off_links().iter().find(|l| near(l.from, a) && near(l.to, b)).copied() else {
                println!("link {project} {a:?} -> {b:?}: no off link");
                continue;
            };
            println!("link {project} {l:?}: {:?}", grid.judge_narrow(&l, &world, &s));
            println!("link {project} drop: {:?}", grid.judge_drop(&l, &world, &s));
            for (k, (feet, on_ground, floor)) in grid.drop_rests(&l, &world, &s).into_iter().enumerate() {
                println!("link {project}   flight {k} ends {feet:?} on_ground {on_ground} floor {floor:?}");
            }
            if std::env::var("SRP_NARROW_NO_MASKS").is_ok() {
                continue;
            }
            for (kind, lead, to, bits) in grid.press_masks(&l, &world, &s) {
                println!("link {project}   {kind:?} {lead:.1} rests on {to:?} mask {bits:#06x} usable {}", mapdata::grid::Mask::of_bits(bits).is_some_and(mapdata::grid::narrow::usable));
            }
        }
        if std::env::var("SRP_NARROW_EXITS_ONLY").is_ok() {
            continue;
        }
        let exits = grid.exit_census(&world, &s);
        println!(
            "census {project}: pockets {} exits flown {} no press {} narrow {} pockets shut by the flights {} ({} floors) [{:.0} s]",
            exits.pockets,
            exits.flown,
            exits.no_press,
            exits.narrow,
            exits.shut_by_flights,
            exits.shut_floors,
            started.elapsed().as_secs_f32()
        );
        println!("census {project}: pockets shut with no exit to fly {} ({} floors)", exits.shut_unflown, exits.shut_unflown_floors);
        println!("census {project}: exits counted by the walk-on {}", exits.walked_on.len());
        for (a, b, keys) in &exits.walked_on {
            println!("census {project}:   exit walked on ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) keys {keys:#x}", a.x, a.y, a.z, b.x, b.y, b.z);
        }
        for at in &exits.shut_unflown_at {
            println!("census {project}: shut pocket with no exit to fly at ({:.2}, {:.2}, {:.2})", at.x, at.y, at.z);
        }
        for (at, judged) in &exits.shut {
            println!("census {project}: shut pocket at ({:.2}, {:.2}, {:.2}), {} exits", at.x, at.y, at.z, judged.len());
            for (a, b, pressed) in judged {
                println!(
                    "census {project}:   exit ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) {}",
                    a.x,
                    a.y,
                    a.z,
                    b.x,
                    b.y,
                    b.z,
                    if matches!(pressed, mapdata::grid::narrow::Pressed::Narrow) { "narrow" } else { "no press" }
                );
            }
        }
        // [drop landings] The pressed down-gap links flown (`SRP_NARROW_DROPS`).
        if std::env::var("SRP_NARROW_DROPS").is_ok() {
            use mapdata::grid::narrow::DropVerdict as D;
            let started = std::time::Instant::now();
            let drops: Vec<_> = grid.drop_census(&world, &s).into_iter().filter(|(_, v)| v.is_some()).collect();
            let count = |f: fn(&D) -> bool| drops.iter().filter(|(_, v)| v.as_ref().is_some_and(f)).count();
            println!(
                "census {project}: drops off their landing {} re-pressed {} (walk-on {}) moved {} cut {} [{:.0} s]",
                drops.len(),
                count(|v| matches!(v, D::RePressed(_))),
                count(|v| matches!(v, D::RePressed(p) if p.walk_on.is_some())),
                count(|v| matches!(v, D::Moved(_))),
                count(|v| matches!(v, D::Cut { .. })),
                started.elapsed().as_secs_f32()
            );
            for (l, v) in &drops {
                let (a, b) = (grid.position(l.from), grid.position(l.to));
                let what = match v {
                    Some(D::RePressed(p)) => format!("re-pressed {:?} walk-on {:?}", p.press, p.walk_on),
                    Some(D::Moved(m)) => format!("moved onto {:?}", grid.position(m.to)),
                    Some(D::Cut { rest }) => format!("cut (rests on {rest:?})"),
                    None => String::new(),
                };
                println!("census {project}:   drop ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) {:?}: {what}", a.x, a.y, a.z, b.x, b.y, b.z, l.press);
            }
        }
        // [window leads] The windows trimmed to the leads that land (`SRP_NARROW_WINDOWS`), before the narrow links' rule.
        if std::env::var("SRP_NARROW_WINDOWS").is_ok() {
            let started = std::time::Instant::now();
            let windows = grid.window_census(&world, &s);
            let trimmed: Vec<_> = windows.iter().filter(|(_, t)| t.is_some()).collect();
            println!("census {project}: windows judged {} trimmed {} [{:.0} s]", windows.len(), trimmed.len(), started.elapsed().as_secs_f32());
            for (l, t) in &trimmed {
                let (a, b) = (grid.position(l.from), grid.position(l.to));
                let after = t.and_then(|t| t.mask()).map_or(0, |m| m.bits());
                println!(
                    "census {project}:   window ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) {:?} {:?} mask {:#06x} -> {after:#06x}",
                    a.x, a.y, a.z, b.x, b.y, b.z, l.kind, l.press, l.share.mask().map_or(0, |m| m.bits())
                );
            }
        }
        // [press rest] The stored presses against the rest and centre rules (`SRP_NARROW_RECOUNT`): flagged (rest off the take-off's
        // floor, or an end of its lead run), changed, and left with no usable press (the link keeps its press).
        if std::env::var("SRP_NARROW_RECOUNT").is_ok() {
            let started = std::time::Instant::now();
            let _ = mapdata::grid::press_choice::take_rests();
            let all = grid.press_rest_census_all(&world, &s);
            let (settled, hits, settling) = mapdata::grid::press_choice::take_rests();
            println!(
                "census {project}: recount rests settled {settled} from the cache {hits}, {settling:.0} s settling (summed over threads) of {:.0} s",
                started.elapsed().as_secs_f32()
            );
            let flagged: Vec<_> = all.iter().filter_map(|(l, v)| v.as_ref().map(|v| (l, v))).collect();
            let usable = |p: &mapdata::grid::narrow::PressFound| p.share.mask().is_some_and(mapdata::grid::narrow::usable);
            let changed = |v: &(bool, Option<mapdata::grid::narrow::PressFound>), l: &mapdata::OffLink| {
                v.1.as_ref().is_some_and(|p| usable(p) && p.press != l.press)
            };
            println!(
                "census {project}: recount jump and drop links {} flagged {} (rest off {}) changed {} (rest off {}) no usable press {} [{:.0} s]",
                all.iter().filter(|(l, _)| matches!(l.kind, mapdata::LinkKind::GapJump | mapdata::LinkKind::GapDrop)).count(),
                flagged.len(),
                flagged.iter().filter(|(_, v)| v.0).count(),
                flagged.iter().filter(|(l, v)| changed(v, l)).count(),
                flagged.iter().filter(|(l, v)| v.0 && changed(v, l)).count(),
                flagged.iter().filter(|(_, v)| !v.1.as_ref().is_some_and(usable)).count(),
                started.elapsed().as_secs_f32()
            );
            for (l, v) in &flagged {
                let (a, b) = (grid.position(l.from), grid.position(l.to));
                let now = match &v.1 {
                    Some(p) if usable(p) => format!("{:?} mask {:#06x}", p.press, p.share.mask().map_or(0, |m| m.bits())),
                    Some(p) => format!("no usable ({:?} mask {:#06x}): kept", p.press, p.share.mask().map_or(0, |m| m.bits())),
                    None => "no press onto its top: kept".to_owned(),
                };
                println!(
                    "census {project}:   recount ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) {:?} {:?} mask {:#06x} rest {} -> {now}",
                    a.x,
                    a.y,
                    a.z,
                    b.x,
                    b.y,
                    b.z,
                    l.kind,
                    l.press,
                    l.share.mask().map_or(0, |m| m.bits()),
                    if v.0 { "off" } else { "on" }
                );
            }
        }
        if std::env::var("SRP_NARROW_SKIP_LINKS").is_ok() {
            continue;
        }
        let started = std::time::Instant::now();
        let links = grid.narrow_census(&world, &s);
        let judged: Vec<_> = links.iter().filter(|(_, v)| v.is_some()).collect();
        let cut: Vec<_> = judged.iter().filter(|(_, v)| !matches!(v, Some(mapdata::grid::narrow::Pressed::Usable(_)))).collect();
        let gap_jumps = links.iter().filter(|(l, _)| l.kind == mapdata::LinkKind::GapJump).count();
        println!(
            "census {project}: off links {} gap jumps {gap_jumps} narrow {} re-pressed {} cut {} [{:.0} s]",
            links.len(),
            judged.len(),
            judged.len() - cut.len(),
            cut.len(),
            started.elapsed().as_secs_f32()
        );
        for (l, v) in &judged {
            let (a, b) = (grid.position(l.from), grid.position(l.to));
            let what = match v {
                Some(mapdata::grid::narrow::Pressed::Usable(p)) => {
                    let onto = if grid.own_top(l.to, p.to) { "its top".to_owned() } else { format!("{:?}", grid.position(p.to)) };
                    format!("re-pressed {:?} mask {:#06x} onto {onto} walk-on {:?}", p.press, p.share.mask().map_or(0, |m| m.bits()), p.walk_on)
                }
                Some(mapdata::grid::narrow::Pressed::Narrow) => "cut (narrow)".to_owned(),
                _ => "cut (no press)".to_owned(),
            };
            println!(
                "census {project}:   link ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}) {:?} aim {:?} mask {:#06x}: {what}",
                a.x,
                a.y,
                a.z,
                b.x,
                b.y,
                b.z,
                l.press,
                l.aim,
                l.share.mask().map_or(0, |m| m.bits())
            );
        }
    }
}
