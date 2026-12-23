//! `ao-bake`: a map project's ambient occlusion grid from the game's files (docs/notes/baked-ao.md).
//!
//! ```text
//! ao-bake --game <game folder>                                    the projects it holds
//! ao-bake --game <game folder> --project level_07/day_4           what it would bake
//! ao-bake --game <game folder> --project level_07/day_4 --out <folder>   <folder>/baked_ao/level_07/day_4.aogrid
//! ao-bake --db <resources.db> --patch <resources.db.patch_97> ... --project ... --project ... --out <folder>
//! ```

use std::path::PathBuf;
use std::time::Instant;

use ao_bake::bake::{self, Settings};
use ao_bake::math::Vec3;
use ao_bake::picture;
use ao_bake::reuse::{self, Past};
use ao_bake::scene::{Resources, Scene};
use ao_bake::volume::{Box3, Reach};
use ao_grid::Map;
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// A game folder: its resources.db and every resources.db.patch_<n>, as the game mounts them.
    #[arg(long, conflicts_with_all = ["db", "patch"])]
    game: Option<PathBuf>,
    #[arg(long)]
    db: Option<PathBuf>,
    /// Patches over --db, in mount order.
    #[arg(long)]
    patch: Vec<PathBuf>,
    /// <level>/<weather>_<mode>, as under projects/.
    #[arg(long)]
    project: Vec<String>,
    /// The folder the grids go to, each at its path in resources.db (`baked_ao/<project>.aogrid`); without it, only
    /// the counts are printed.
    #[arg(long)]
    out: Option<PathBuf>,
    /// A cell's side, metres: the grids are what moving things read at their place, so half a metre.
    #[arg(long, default_value_t = 0.5)]
    cell: f32,
    /// A face nearer than this closes a direction in full, metres.
    #[arg(long, default_value_t = 1.0)]
    full: f32,
    /// A face from this far on does not occlude, metres.
    #[arg(long, default_value_t = 2.0)]
    reach: f32,
    /// The most video memory a grid may take, MiB: a box that needs more at --cell gets larger cells.
    #[arg(long, default_value_t = 48.0)]
    budget_mib: f64,
    /// The most video memory the far grid (every face of the map, coarse cells) may take, MiB.
    #[arg(long, default_value_t = 16.0)]
    far_budget_mib: f64,
    #[arg(long, default_value_t = 256)]
    rays: usize,
    /// How far past the placed models' middle the grid reaches along x and z, metres.
    #[arg(long, default_value_t = 8.0)]
    margin: f32,
    /// How far under the lowest spawn point the grid reaches, metres.
    #[arg(long, default_value_t = 12.0)]
    below: f32,
    /// How far over the highest spawn point the grid reaches, metres.
    #[arg(long, default_value_t = 30.0)]
    above: f32,
    /// The grid's box instead of the scene's own: min x, y, z, max x, y, z.
    #[arg(
        long = "box",
        value_delimiter = ',',
        num_args = 6,
        allow_negative_numbers = true
    )]
    volume: Option<Vec<f32>>,
    /// Write a picture (PNG) of the layer at each of these heights beside --out.
    #[arg(long, allow_negative_numbers = true)]
    picture_y: Vec<f32>,
    /// And of the sections (x across, y up) at these z.
    #[arg(long, allow_negative_numbers = true)]
    picture_z: Vec<f32>,
    /// Also bake the solid surfaces' texels at this finest spacing, metres, into the store and the project's index
    /// under `--out` (`baked_ao/store/`, `baked_ao/<project>.aosurf`).
    #[arg(long)]
    texels: Option<f32>,
    /// Only say of each of these shader files (as resources.db holds them: the include records, then the program)
    /// whether the game would take it for a G-buffer program that writes the triangle's record.
    #[arg(long, num_args = 1..)]
    writes_record: Vec<PathBuf>,
    /// Only chart the project's solid surfaces at this texel spacing, metres, and say what the charts come to.
    #[arg(long)]
    charts: Option<f32>,
    /// Only count the project's distinct models by level of detail and vertex layout.
    #[arg(long)]
    census: bool,
    /// Also say how much surface the box holds, sampled at each of these spacings in metres.
    #[arg(long)]
    surface: Vec<f32>,
    /// Only bake every this many tiles of the projects' texels, say how long it took, and write their values to a file
    /// a project (`<level>-<project>.sample`) in the folder `--out`: to time and compare builds.
    #[arg(long, requires = "texels", requires = "out")]
    sample: Option<usize>,
    /// What a run keeps of its last project's texels, in this file, for the next run to start from: only what changed
    /// since is traced. The next run must have the same box (the same projects, or --box) to take anything over.
    #[arg(long, requires = "texels", requires = "out")]
    past: Option<PathBuf>,
    /// Only name the rule this build bakes by: the SHA-256 of its sources (`build.rs`).
    #[arg(long)]
    rule: bool,
    /// Threads to cast rays on: a third of the machine's unless told otherwise (a bake runs beside other work).
    #[arg(long, default_value_t = std::thread::available_parallelism().map_or(4, |all| (usize::from(all) / 3).max(1)))]
    threads: usize,
}

/// The texels of the project before, for one of the same models, faces and eyes.
struct Seen {
    models: Vec<[u8; 32]>,
    values: Vec<Vec<ao_bake::texels::Values>>,
}

fn lattice(spacing: f32, near: Box3, arguments: &Arguments) -> ao_bake::charts::Lattice {
    ao_bake::charts::Lattice {
        spacing,
        near,
        step: arguments.margin,
    }
}

/// A render visual, which of the placed surfaces are its own and which of the charts.
type Model = (u32, std::ops::Range<usize>, std::ops::Range<usize>);

/// A render visual's surfaces are a run of the placed ones, its charts a run of the charts.
fn models(placed: &[ao_bake::scene::Placed], charts: &[ao_bake::charts::Chart]) -> Vec<Model> {
    let mut models = Vec::new();
    let (mut surface, mut chart) = (0, 0);
    while surface < placed.len() {
        let visual = placed[surface].visual;
        let own = placed[surface..]
            .iter()
            .take_while(|placed| placed.visual == visual)
            .count();
        let surfaces = surface..surface + own;
        let run = charts[chart..]
            .iter()
            .take_while(|one| surfaces.contains(&(one.surface as usize)))
            .count();
        models.push((visual, surfaces.clone(), chart..chart + run));
        (surface, chart) = (surfaces.end, chart + run);
    }
    models
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    if arguments.rule {
        println!("{} format {}", reuse::RULE, ao_grid::surface::VERSION);
        return Ok(());
    }
    if !arguments.writes_record.is_empty() {
        for path in &arguments.writes_record {
            let bytes = std::fs::read(path)?;
            // The file starts with its include records' count, each record 264 bytes.
            let program = bytes
                .get(..4)
                .map(|count| 4 + 264 * u32::from_le_bytes(count.try_into().unwrap()) as usize)
                .and_then(|at| bytes.get(at..))
                .unwrap_or(&[]);
            println!(
                "{}\t{}",
                if ao_grid::surface::writes_record(program) {
                    "writes the record"
                } else {
                    "no record"
                },
                path.display()
            );
        }
        return Ok(());
    }
    let mut resources = match (&arguments.game, &arguments.db) {
        (Some(game), _) => Resources::of_game(game)?,
        (None, Some(db)) => {
            let mut layers = vec![db.clone()];
            layers.extend(arguments.patch.iter().cloned());
            Resources::open(&layers)?
        }
        (None, None) => return Err("give --game or --db".into()),
    };
    if arguments.project.is_empty() {
        for project in resources.projects() {
            println!("{project}");
        }
        return Ok(());
    }
    // Projects of one geometry and box (a map's weathers) are baked once.
    let mut baked: std::collections::HashMap<Vec<u8>, Vec<u8>> = std::collections::HashMap::new();
    let mut first_placements = None;
    let reach = Reach {
        margin: arguments.margin,
        below: arguments.below,
        above: arguments.above,
    };
    let of_scene =
        |scene: &Scene| Box3::of_scene(scene, reach).ok_or("the project places no solid model");
    let mut seen: Option<Seen> = None;
    let mut past = match &arguments.past {
        Some(path) if path.exists() => {
            let past = Past::load(path).map_err(|error| format!("{}: {error}", path.display()))?;
            println!("{}: {} placed models", path.display(), past.models.len());
            Some(past)
        }
        _ => None,
    };
    // The projects of a run (a level's weathers and modes) have one box, the one that holds each one's: their
    // lattices are then the same, and what they share bakes to the same bytes.
    // They are baked in the order in which each differs least from the one before.
    let mut projects = arguments.project.clone();
    let shared =
        if arguments.volume.is_none() && arguments.project.len() > 1 && arguments.out.is_some() {
            let mut all: Option<Box3> = None;
            let mut sets = Vec::new();
            // One project of each geometry: a level's weathers can share one.
            let mut geometries: Vec<(_, &String)> = Vec::new();
            for project in &arguments.project {
                let scene = Scene::load(&mut resources, project)?;
                let one = of_scene(&scene)?;
                sets.push(reuse::set(reuse::digests(&scene.faces, &scene.maps)));
                if geometries.iter().all(|(digest, _)| *digest != scene.digest) {
                    geometries.push((scene.digest, project));
                }
                all = Some(all.map_or(one, |all| Box3 {
                    min: all.min.min(one.min),
                    max: all.max.max(one.max),
                }));
            }
            projects = reuse::order(
                &sets,
                past.as_ref()
                    .map(|past| reuse::set(past.digests.clone()))
                    .as_deref(),
            )
            .into_iter()
            .map(|at| arguments.project[at].clone())
            .collect();
            println!("in this order: {}", projects.join(" "));
            // What the files cannot hold ends the run now, not after its rays.
            if let (Some(spacing), Some(near)) = (arguments.texels, all)
                && arguments.sample.is_none()
            {
                let lattice = lattice(spacing, near, &arguments);
                for (_, project) in geometries {
                    let scene = Scene::load(&mut resources, project)?;
                    let charts = ao_bake::charts::of_scene(
                        &scene.placed,
                        &scene.faces,
                        &scene.lesser,
                        &lattice,
                        arguments.threads,
                    );
                    let counts = ao_bake::charts::count(&scene.placed, &charts);
                    ao_bake::blocks::pages(&scene.placed, &charts, &counts)
                        .map_err(|error| format!("{project}: {error}"))?;
                }
                println!("every project's pages and video memory are in bounds");
            }
            all
        } else {
            None
        };
    for project in &projects {
        if arguments.census {
            let mut census = ao_bake::scene::census(&mut resources, project)?;
            let placements = std::mem::take(&mut census.placements);
            println!("{project}: {census:?}");
            if let Some(first) = &first_placements {
                println!(
                    "  placements: {} of its {} are the first project's too (of {})",
                    placements.intersection(first).count(),
                    placements.len(),
                    first.len()
                );
            } else {
                first_placements = Some(placements);
            }
            continue;
        }
        let started = Instant::now();
        let mut scene = Scene::load(&mut resources, project)?;
        println!("{project}: geometry {}", hex(&scene.digest));
        for (name, count) in &scene.counts {
            println!("  {count:>9} {name}");
        }
        for (texture, why) in &scene.unread {
            println!("  alpha not read, taken for solid: {texture} ({why})");
        }
        let spawn_heights = scene.spawns.iter().map(|spawn| spawn.y);
        println!(
            "  {} spawn points, heights {:.1}..{:.1}",
            scene.spawns.len(),
            spawn_heights.clone().fold(f32::INFINITY, f32::min),
            spawn_heights.fold(f32::NEG_INFINITY, f32::max)
        );
        for (name, pick) in [
            ("x", (|p: &Vec3| p.x) as fn(&Vec3) -> f32),
            ("y", |p: &Vec3| p.y),
            ("z", |p: &Vec3| p.z),
        ] {
            println!(
                "  {name}: models {:.0?}  spawns {:.0?}",
                ao_bake::volume::spread_of(scene.positions.iter().map(pick)),
                ao_bake::volume::spread_of(scene.spawns.iter().map(pick))
            );
        }
        let volume = match (&arguments.volume, &shared) {
            (Some(v), _) => Box3 {
                min: Vec3::new(v[0], v[1], v[2]),
                max: Vec3::new(v[3], v[4], v[5]),
            },
            (None, Some(shared)) => *shared,
            (None, None) => of_scene(&scene)?,
        };
        // The cell grows by centimetres until the grid is within the budget (and a 3D texture's 2048 a side).
        let budget = (arguments.budget_mib * 1048576.0) as u64;
        let layout = (0..400u32)
            .filter_map(|step| volume.layout(arguments.cell + step as f32 * 0.01))
            .find(|layout| layout.len() <= budget)
            .ok_or("no cell up to 4 m larger brings the box within the budget")?;
        let [sx, sy, sz] = layout.cells();
        println!(
            "  box x {:.1}..{:.1}  y {:.1}..{:.1}  z {:.1}..{:.1}: {sx} x {sy} x {sz} cells of {} m, {:.1} MiB",
            volume.min.x,
            volume.max.x,
            volume.min.y,
            volume.max.y,
            volume.min.z,
            volume.max.z,
            layout.cell(),
            layout.len() as f64 / 1048576.0
        );
        println!("  loaded in {:.1} s", started.elapsed().as_secs_f32());
        if let Some(spacing) = arguments.charts {
            let started = Instant::now();
            let lattice = lattice(spacing, volume, &arguments);
            let charts = ao_bake::charts::of_scene(
                &scene.placed,
                &scene.faces,
                &scene.lesser,
                &lattice,
                arguments.threads,
            );
            let counts = ao_bake::charts::count(&scene.placed, &charts);
            println!(
                "  charts of {spacing} m in {:.1} s: {} solid surfaces ({} of level 0), {} triangles, {} charts, {} tiles, {} table entries",
                started.elapsed().as_secs_f32(),
                counts.surfaces,
                scene
                    .placed
                    .iter()
                    .filter(|surface| surface.lod == 0)
                    .count(),
                counts.triangles,
                counts.charts,
                counts.tiles,
                counts.table
            );
            let pages = ao_bake::blocks::pages(&scene.placed, &charts, &counts)
                .map_err(|error| format!("{project}: {error}"))?;
            println!(
                "  fine texels {} ({} covered, {} beside) in {} pages of {}; coarse texels {} in {} pages; {} tiles read a detailed level's texels (in place of {} of their own)",
                counts.fine,
                counts.covered,
                counts.border,
                pages[0],
                ao_bake::charts::PAGE,
                counts.coarse,
                pages[1],
                counts.shared.0,
                counts.shared.1
            );
            println!(
                "  {:.1} MB of video memory",
                counts.memory(pages) as f64 / 1e6
            );
            for (level, (tiles, texels)) in counts.by_level.iter().enumerate() {
                println!(
                    "    level {level} ({:.2} m): {tiles} tiles, {texels} texels",
                    lattice.spacing_of(level as u8)
                );
            }
            continue;
        }
        for &spacing in &arguments.surface {
            for solid_only in [false, true] {
                let surface = ao_bake::surface::measure(&scene.faces, &volume, spacing, solid_only);
                println!(
                    "  {} surface in the box: {:.0} m2; at {spacing} m: {} samples (a cell and a facing), {} cells, {} blocks of 4 x 4 x 4 cells",
                    if solid_only { "solid" } else { "all" },
                    surface.area,
                    surface.samples,
                    surface.cells,
                    surface.blocks
                );
            }
        }
        let Some(out) = &arguments.out else { continue };
        let maps = std::mem::take(&mut scene.maps);
        let bvh = ao_bake::bvh::Bvh::build(&scene.faces, maps.clone());
        let eyes = ao_bake::eyes::Eyes::of(&scene.faces, &maps, &scene.spawns, &volume);
        let digests = reuse::digests(&scene.faces, &maps);
        // Before `past` is taken.
        let through = past.as_ref().and_then(|past| past.through(&digests, &eyes));
        let as_before = through.is_some();
        // Made at its first use: a project like the one before needs none.
        let views = std::cell::LazyCell::new(|| {
            let started = Instant::now();
            let views = match through {
                Some(through) => ao_bake::eyes::Views::known(&scene.faces, &bvh, &eyes, through),
                None => ao_bake::eyes::Views::new(&scene.faces, &bvh, &eyes, arguments.threads),
            };
            println!(
                "  {} cells where an eye can be, {} faces of {} looked through, in {:.1} s",
                eyes.count(),
                views.count(),
                scene.faces.len(),
                started.elapsed().as_secs_f32()
            );
            views
        });
        if let Some(spacing) = arguments.texels {
            let started = Instant::now();
            let lattice = lattice(spacing, volume, &arguments);
            let charts = ao_bake::charts::of_scene(
                &scene.placed,
                &scene.faces,
                &scene.lesser,
                &lattice,
                arguments.threads,
            );
            let counts = ao_bake::charts::count(&scene.placed, &charts);
            println!(
                "  {} charts, {} tiles, {} fine texels, {} coarse, charted in {:.1} s",
                counts.charts,
                counts.tiles,
                counts.fine,
                counts.coarse,
                started.elapsed().as_secs_f32()
            );
            let [fine_pages, coarse_pages] =
                ao_bake::blocks::pages(&scene.placed, &charts, &counts)
                    .map_err(|error| format!("{project}: {error}"))?;
            println!(
                "  {fine_pages} fine pages, {coarse_pages} coarse, {:.1} MB of video memory with the tables",
                counts.memory([fine_pages, coarse_pages]) as f64 / 1e6
            );
            let started = Instant::now();
            // No face is farther from a face than the scene is long; the same for every scene of a run, whose texels it
            // is one of the marks of.
            let mut sky_reach = 4096.0f32;
            let faces = scene.faces.iter().flat_map(|face| face.corners);
            let (low, high) = faces.fold(
                (
                    Vec3::from_array([f32::INFINITY; 3]),
                    Vec3::from_array([f32::NEG_INFINITY; 3]),
                ),
                |(low, high), corner| (low.min(corner), high.max(corner)),
            );
            while sky_reach < (high - low).dot(high - low).sqrt() {
                sky_reach *= 2.0;
            }
            let settings = ao_bake::texels::Settings {
                full: arguments.full,
                reach: arguments.reach,
                rays: arguments.rays,
                sky_reach,
                threads: arguments.threads,
                every: arguments.sample.unwrap_or(1),
            };
            let meshes = ao_bake::texels::Meshes {
                faces: &scene.faces,
                normals: &scene.normals,
                lesser: &scene.lesser,
                lesser_normals: &scene.lesser_normals,
            };
            let models = models(&scene.placed, &charts);
            let keys = reuse::parallel(arguments.threads, models.len(), |at| {
                let own: Vec<_> = scene.placed[models[at].1.clone()]
                    .iter()
                    .map(|placed| (placed, meshes.of(placed)))
                    .collect();
                ao_bake::texels::key(&lattice, &settings, &own)
            });
            let same = seen
                .take()
                .filter(|seen| as_before && seen.models == keys)
                .map(|seen| seen.values);
            let (values, shares) = if let Some(values) = same {
                // What is kept of the project before is this one's too.
                let whole = ao_bake::texels::Shares {
                    whole: 1,
                    ..Default::default()
                };
                (values, whole)
            } else {
                // What each model's charts kept from the project before, and what differs from it.
                let changes = match &past {
                    Some(past) => past.changes(&scene.faces, &maps, &digests, &eyes, &views),
                    None => ao_bake::texels::Changes::none(),
                };
                println!(
                    "  {} faces the project before had not, {} it alone had; {}",
                    changes.added.len(),
                    changes.removed.len(),
                    match &changes.sights {
                        Some(sights) => format!(
                            "{} are looked through in one alone, {} blocks of cells with other eyes",
                            sights.turned.len(),
                            sights.cells.len() / 12
                        ),
                        None => "its eyes are in another box".to_owned(),
                    }
                );
                let mut before = past.take().map(|past| past.models).unwrap_or_default();
                let kept: Vec<_> = models
                    .iter()
                    .zip(&keys)
                    .flat_map(|((_, _, run), key)| match before.remove(key) {
                        Some(tiles) => tiles.into_iter().map(Some).collect(),
                        None => vec![None; run.len()],
                    })
                    .collect();
                let (values, kept, shares) = ao_bake::texels::bake(
                    &charts,
                    &scene.placed,
                    &lattice,
                    meshes,
                    &views,
                    &settings,
                    kept,
                    &changes,
                    |progress| println!("  texels: {progress}"),
                );
                let mut kept = kept.into_iter();
                past = Some(Past {
                    faces: scene.faces.clone(),
                    maps: maps.clone(),
                    digests: digests.clone(),
                    models: models
                        .iter()
                        .zip(&keys)
                        .map(|((_, _, run), key)| (*key, kept.by_ref().take(run.len()).collect()))
                        .collect(),
                    eyes: eyes.clone(),
                    through: views.through().to_vec(),
                });
                (values, shares)
            };
            let all = (shares.traced + shares.sky + shares.whole).max(1) as f64;
            println!(
                "  texels baked in {:.1} s; of their fine ones {:.2} % traced, {:.2} % kept with their sky looked over, {:.2} % kept whole; {:.2} % looked at for the eyes",
                started.elapsed().as_secs_f32(),
                100.0 * shares.traced as f64 / all,
                100.0 * shares.sky as f64 / all,
                100.0 * shares.whole as f64 / all,
                100.0 * shares.looked as f64 / all
            );
            // Kept from the first project on; not written again where nothing differed.
            if let (Some(path), Some(past)) = (&arguments.past, &past)
                && shares.traced + shares.sky + shares.looked > 0
            {
                let started = Instant::now();
                // Whole or not at all: a run ended while it writes leaves the file as it was.
                let whole = path.with_extension("writing");
                past.save(&whole)?;
                std::fs::rename(&whole, path)?;
                println!(
                    "  {} ({} bytes), kept in {:.1} s",
                    path.display(),
                    std::fs::metadata(path)?.len(),
                    started.elapsed().as_secs_f32()
                );
            }
            if arguments.sample.is_some() {
                println!("  sample baked in {:.2} s", started.elapsed().as_secs_f32());
                let mut file = Vec::new();
                for tile in values.iter().flatten() {
                    file.extend_from_slice(&tile.fine);
                }
                file.extend(
                    values
                        .iter()
                        .flatten()
                        .flat_map(|tile| &tile.coarse)
                        .flatten(),
                );
                std::fs::write(
                    out.join(format!("{}.sample", project.replace('/', "-"))),
                    file,
                )?;
                continue;
            }
            let started = Instant::now();
            let mut store = ao_bake::blocks::Store::open(&out.join("baked_ao/store"))?;
            let mut blocks = Vec::new();
            for block in reuse::parallel(arguments.threads, models.len(), |at| {
                let (visual, surfaces, run) = &models[at];
                ao_bake::blocks::of_visual(
                    *visual,
                    &scene.placed,
                    surfaces.clone(),
                    &charts[run.clone()],
                    run.start,
                    &values,
                )
            }) {
                if let Some(block) = block? {
                    // The game refuses a whole map for one block its reader does not take.
                    ao_grid::surface::Block::parse(&block.bytes).map_err(|error| {
                        format!(
                            "the block of visual {} does not read back: {error}",
                            block.visual
                        )
                    })?;
                    store.put(&block)?;
                    blocks.push((
                        block.visual,
                        block.id,
                        block.fine,
                        block.coarse,
                        block.counts,
                    ));
                }
            }
            store.finish()?;
            seen = Some(Seen {
                models: keys,
                values,
            });
            let (fine_places, _) =
                ao_bake::charts::pack(&blocks.iter().map(|block| block.2).collect::<Vec<_>>());
            let (coarse_places, _) =
                ao_bake::charts::pack(&blocks.iter().map(|block| block.3).collect::<Vec<_>>());
            let mut bundles: Vec<ao_grid::surface::BundleEntry> = Vec::new();
            let mut entries = Vec::new();
            for (at, (visual, id, _, _, counts)) in blocks.iter().enumerate() {
                let ((bundle, len), offset) = store
                    .find(id)
                    .ok_or("a block that was put is not in the store")?;
                let index = bundles
                    .iter()
                    .position(|entry| entry.id == bundle)
                    .unwrap_or_else(|| {
                        bundles.push(ao_grid::surface::BundleEntry { id: bundle, len });
                        bundles.len() - 1
                    });
                let place = |place: ao_bake::charts::Place| ao_grid::surface::Place {
                    page: place.page,
                    at: place.at,
                };
                entries.push(ao_grid::surface::BlockEntry {
                    visual: *visual,
                    position: scene.visuals[*visual as usize].array(),
                    bundle: index as u32,
                    offset,
                    fine: place(fine_places[at]),
                    coarse: place(coarse_places[at]),
                    counts: *counts,
                });
            }
            let header = ao_grid::surface::IndexHeader {
                geometry: scene.digest,
                spacing,
                step: lattice.step,
                near: [volume.min.array(), volume.max.array()],
                fine_pages,
                coarse_pages,
                visuals: scene.visuals.len() as u32,
                bundles: bundles.len() as u32,
                blocks: entries.len() as u32,
                full: arguments.full,
                reach: arguments.reach,
            };
            let mut file = header.bytes().to_vec();
            for bundle in &bundles {
                file.extend_from_slice(&bundle.bytes());
            }
            for entry in &entries {
                file.extend_from_slice(&entry.bytes());
            }
            file.extend(ao_grid::surface::occluder_bits(&scene.occludes));
            ao_grid::surface::Index::parse(&file)
                .map_err(|error| format!("the written index does not read back: {error}"))?;
            let path = out.join(format!("baked_ao/{project}.aosurf"));
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&path, &file)?;
            println!(
                "  {} blocks in {} bundles ({} bytes), {} new ({} bytes), {} already in the store ({} bytes); {fine_pages} fine pages, {coarse_pages} coarse; written in {:.1} s",
                entries.len(),
                bundles.len(),
                bundles
                    .iter()
                    .map(|bundle| u64::from(bundle.len))
                    .sum::<u64>(),
                store.added.0,
                store.added.1,
                store.reused.0,
                store.reused.1,
                started.elapsed().as_secs_f32()
            );
            println!("  {} ({} bytes)", path.display(), file.len());
        }
        let out = out.join(format!("baked_ao/{project}.aogrid"));
        let settings = Settings {
            full: arguments.full,
            reach: arguments.reach,
            rays: arguments.rays,
            points: 1,
            side_reach: arguments.reach.max(8.0),
            side_step: 8,
            sky_reach: 0.0,
            threads: arguments.threads,
        };
        // The far grid: every face of the map inside it, a cell of margin around them; its cells as small as its
        // budget lets them be, each the mean of 2 x 2 x 2 points of the same field the near grid holds.
        let (mut low, mut high) = (
            Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        );
        for corner in scene.faces.iter().flat_map(|face| face.corners) {
            low = low.min(corner);
            high = high.max(corner);
        }
        let far_budget = (arguments.far_budget_mib * 1048576.0) as u64;
        let far_layout = (0..2000u32)
            .filter_map(|step| {
                let cell = layout.cell() * 2.0 + step as f32 * 0.05;
                let margin = Vec3::new(cell, cell, cell);
                Box3 {
                    min: low - margin,
                    max: high + margin,
                }
                .layout(cell)
            })
            .find(|layout| layout.len() <= far_budget)
            .ok_or("no cell up to 100 m larger brings the far grid within its budget")?;
        let [fx, fy, fz] = far_layout.cells();
        println!(
            "  far grid over every face, x {:.0}..{:.0}  y {:.0}..{:.0}  z {:.0}..{:.0}: {fx} x {fy} x {fz} cells of {:.2} m, {:.1} MiB",
            low.x,
            high.x,
            low.y,
            high.y,
            low.z,
            high.z,
            far_layout.cell(),
            far_layout.len() as f64 / 1048576.0
        );
        // No face is farther from a point of the far grid than the grid is long.
        let settings = Settings {
            sky_reach: far_layout
                .size()
                .iter()
                .map(|side| side * side)
                .sum::<f32>()
                .sqrt(),
            ..settings
        };
        let mut key = ao_grid::volume_header(&layout, 0).to_vec();
        key.extend_from_slice(&settings.reach.to_le_bytes());
        key.extend_from_slice(&scene.digest);
        key.extend_from_slice(&eyes.digest().to_le_bytes());
        if let Some(file) = baked.get(&key) {
            if let Some(folder) = out.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&out, file)?;
            println!("  {} (the same grid as a project before)", out.display());
            continue;
        }
        let started = Instant::now();
        let directed = bake::directed_layout(&layout);
        let near = bake::bake(&views, &scene.faces, &layout, &directed, &settings)?;
        println!(
            "  baked in {:.1} s: {} cells far from everything, {} inside solids, {} shaded; {} directed cells, {} inside solids",
            started.elapsed().as_secs_f32(),
            near.counts.far,
            near.counts.inside,
            near.counts.shaded,
            near.directed.len(),
            near.counts.directed_inside
        );
        let started = Instant::now();
        let far_directed = bake::directed_layout(&far_layout);
        let far = bake::bake(
            &views,
            &scene.faces,
            &far_layout,
            &far_directed,
            &Settings {
                points: 2,
                ..settings
            },
        )?;
        println!(
            "  far grid baked in {:.1} s: {} cells far from everything, {} inside solids, {} shaded; {} directed cells, {} inside solids",
            started.elapsed().as_secs_f32(),
            far.counts.far,
            far.counts.inside,
            far.counts.shaded,
            far.directed.len(),
            far.counts.directed_inside
        );
        let mut file = ao_grid::header(scene.digest).to_vec();
        for (open, directed, baked) in [
            (&layout, &directed, &near),
            (&far_layout, &far_directed, &far),
        ] {
            file.extend_from_slice(&ao_grid::grid_header(settings.reach));
            let mut packed = Vec::new();
            for layer in baked.open.chunks(open.layer_len()) {
                ao_grid::pack(layer, |piece| packed.extend_from_slice(piece));
            }
            file.extend_from_slice(&ao_grid::volume_header(open, u32::try_from(packed.len())?));
            file.extend_from_slice(&packed);
            let mut packed = Vec::new();
            for layer in baked.directed.chunks(directed.layer_len()) {
                for value in 0..4 {
                    let plane: Vec<u8> = layer.iter().map(|cell| cell[value]).collect();
                    ao_grid::pack(&plane, |piece| packed.extend_from_slice(piece));
                }
            }
            file.extend_from_slice(&ao_grid::volume_header(
                directed,
                u32::try_from(packed.len())?,
            ));
            file.extend_from_slice(&packed);
        }
        let cells = &near.open;
        Map::parse(&file)
            .map_err(|error| format!("the written file does not read back: {error}"))?;
        if let Some(folder) = out.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&out, &file)?;
        baked.insert(key, file.clone());
        println!(
            "  {} ({} bytes for {} cells)",
            out.display(),
            file.len(),
            cells.len()
        );
        for &y in &arguments.picture_y {
            let layer = ((y - volume.min.y) / layout.cell()).floor();
            if layer >= 0.0 && (layer as u32) < sy {
                let path = out.with_extension(format!("y{y:.2}.png"));
                std::fs::write(
                    &path,
                    picture::layer(cells, layout.cells(), layer as u32, 2),
                )?;
                println!("  {}", path.display());
            }
        }
        for &z in &arguments.picture_z {
            let layer = ((z - volume.min.z) / layout.cell()).floor();
            if layer >= 0.0 && (layer as u32) < sz {
                let path = out.with_extension(format!("z{z:.2}.png"));
                std::fs::write(
                    &path,
                    picture::section(cells, layout.cells(), layer as u32, 4),
                )?;
                println!("  {}", path.display());
            }
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
