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
    /// A cell's side, metres.
    #[arg(long, default_value_t = 0.25)]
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
    #[arg(long = "box", value_delimiter = ',', num_args = 6, allow_negative_numbers = true)]
    volume: Option<Vec<f32>>,
    /// Write a picture (PNG) of the layer at each of these heights beside --out.
    #[arg(long, allow_negative_numbers = true)]
    picture_y: Vec<f32>,
    /// And of the sections (x across, y up) at these z.
    #[arg(long, allow_negative_numbers = true)]
    picture_z: Vec<f32>,
    /// Only count the project's distinct models by level of detail and vertex layout.
    #[arg(long)]
    census: bool,
    /// Also say how much surface the box holds, sampled at each of these spacings in metres.
    #[arg(long)]
    surface: Vec<f32>,
    #[arg(long, default_value_t = std::thread::available_parallelism().map_or(4, usize::from))]
    threads: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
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
    for project in &arguments.project {
        if arguments.census {
            println!("{project}: {:?}", ao_bake::scene::census(&mut resources, project)?);
            continue;
        }
        let started = Instant::now();
        let scene = Scene::load(&mut resources, project)?;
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
        for (name, pick) in [("x", (|p: &Vec3| p.x) as fn(&Vec3) -> f32), ("y", |p: &Vec3| p.y), ("z", |p: &Vec3| p.z)] {
            println!("  {name}: models {:.0?}  spawns {:.0?}", ao_bake::volume::spread_of(scene.positions.iter().map(pick)), ao_bake::volume::spread_of(scene.spawns.iter().map(pick)));
        }
        let volume = match &arguments.volume {
            Some(v) => Box3 { min: Vec3::new(v[0], v[1], v[2]), max: Vec3::new(v[3], v[4], v[5]) },
            None => Box3::of_scene(&scene, Reach { margin: arguments.margin, below: arguments.below, above: arguments.above })
                .ok_or("the project places no solid model")?,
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
            volume.min.x, volume.max.x, volume.min.y, volume.max.y, volume.min.z, volume.max.z,
            layout.cell(), layout.len() as f64 / 1048576.0
        );
        println!("  loaded in {:.1} s", started.elapsed().as_secs_f32());
        for &spacing in &arguments.surface {
            for solid_only in [false, true] {
                let surface = ao_bake::surface::measure(&scene.faces, &volume, spacing, solid_only);
                println!(
                    "  {} surface in the box: {:.0} m2; at {spacing} m: {} samples (a cell and a facing), {} cells, {} blocks of 4 x 4 x 4 cells",
                    if solid_only { "solid" } else { "all" }, surface.area, surface.samples, surface.cells, surface.blocks
                );
            }
        }
        let Some(out) = &arguments.out else { continue };
        let out = out.join(format!("baked_ao/{project}.aogrid"));
        let settings = Settings {
            full: arguments.full,
            reach: arguments.reach,
            rays: arguments.rays,
            points: 1,
            side_reach: arguments.reach.max(8.0),
            side_step: 8,
            spread: 3,
            threads: arguments.threads,
        };
        // The far grid: every face of the map inside it, a cell of margin around them; its cells as small as its
        // budget lets them be, each the mean of 2 x 2 x 2 points of the same field the near grid holds.
        let (mut low, mut high) = (Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY), Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY));
        for corner in scene.faces.iter().flat_map(|face| face.corners) {
            low = low.min(corner);
            high = high.max(corner);
        }
        let far_budget = (arguments.far_budget_mib * 1048576.0) as u64;
        let far_layout = (0..2000u32)
            .filter_map(|step| {
                let cell = layout.cell() * 2.0 + step as f32 * 0.05;
                let margin = Vec3::new(cell, cell, cell);
                Box3 { min: low - margin, max: high + margin }.layout(cell)
            })
            .find(|layout| layout.len() <= far_budget)
            .ok_or("no cell up to 100 m larger brings the far grid within its budget")?;
        let [fx, fy, fz] = far_layout.cells();
        println!(
            "  far grid over every face, x {:.0}..{:.0}  y {:.0}..{:.0}  z {:.0}..{:.0}: {fx} x {fy} x {fz} cells of {:.2} m, {:.1} MiB",
            low.x, high.x, low.y, high.y, low.z, high.z, far_layout.cell(), far_layout.len() as f64 / 1048576.0
        );
        let mut key = ao_grid::grid_header(&layout, settings.reach, 0).to_vec();
        key.extend_from_slice(&scene.digest);
        if let Some(file) = baked.get(&key) {
            if let Some(folder) = out.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&out, file)?;
            println!("  {} (the same grid as a project before)", out.display());
            continue;
        }
        let started = Instant::now();
        let bvh = ao_bake::bvh::Bvh::build(&scene.faces, scene.maps);
        let (cells, counts) = bake::bake(&bvh, &scene.faces, &layout, &settings);
        println!(
            "  baked in {:.1} s: {} cells far from everything, {} inside solids ({} took their neighbours'), {} shaded",
            started.elapsed().as_secs_f32(), counts.far, counts.inside, counts.spread, counts.shaded
        );
        let started = Instant::now();
        let (far_cells, far_counts) = bake::bake(&bvh, &scene.faces, &far_layout, &Settings { points: 2, ..settings });
        println!(
            "  far grid baked in {:.1} s: {} cells far from everything, {} inside solids, {} shaded",
            started.elapsed().as_secs_f32(), far_counts.far, far_counts.inside, far_counts.shaded
        );
        let mut file = ao_grid::header(scene.digest).to_vec();
        for (layout, cells) in [(&layout, &cells), (&far_layout, &far_cells)] {
            let mut packed = Vec::new();
            for layer in cells.chunks(layout.layer_len()) {
                ao_grid::pack(layer, |piece| packed.extend_from_slice(piece));
            }
            file.extend_from_slice(&ao_grid::grid_header(layout, settings.reach, u32::try_from(packed.len())?));
            file.extend_from_slice(&packed);
        }
        Map::parse(&file).map_err(|error| format!("the written file does not read back: {error}"))?;
        if let Some(folder) = out.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(&out, &file)?;
        baked.insert(key, file.clone());
        println!("  {} ({} bytes for {} cells)", out.display(), file.len(), cells.len());
        for &y in &arguments.picture_y {
            let layer = ((y - volume.min.y) / layout.cell()).floor();
            if layer >= 0.0 && (layer as u32) < sy {
                let path = out.with_extension(format!("y{y:.2}.png"));
                std::fs::write(&path, picture::layer(&cells, layout.cells(), layer as u32, 2))?;
                println!("  {}", path.display());
            }
        }
        for &z in &arguments.picture_z {
            let layer = ((z - volume.min.z) / layout.cell()).floor();
            if layer >= 0.0 && (layer as u32) < sz {
                let path = out.with_extension(format!("z{z:.2}.png"));
                std::fs::write(&path, picture::section(&cells, layout.cells(), layer as u32, 4))?;
                println!("  {}", path.display());
            }
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
