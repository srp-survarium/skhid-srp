//! `ao-bake`: a map project's ambient occlusion grid from the game's files (docs/notes/baked-ao.md).
//!
//! ```text
//! ao-bake --game <game folder>                                    the projects it holds
//! ao-bake --game <game folder> --project level_07/day_4           what it would bake
//! ao-bake --game <game folder> --project level_07/day_4 --texels 0.05 --out <folder> --games <file>
//!                                    <folder>/baked_ao/level_07/day_4.aogrid and .aosurf, and what it needs of the store
//! ao-bake --db <resources.db> --patch <resources.db.patch_97> ... --project ... --project ... --out <folder> ...
//! ao-bake --game <game folder> --check <folder>                   whether the bakes there are whole and of this game's models
//! ao-bake --game <game folder> --check-game                       whether every map a player can enter has one in it
//! ```
//!
//! The projects of a run (a level's weathers and modes) have one box, the one that holds each one's: what they share
//! then bakes to the same bytes, and is in the store once. Those with the same geometry are baked once.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use ao_bake::bake;
use ao_bake::blocks::Store;
use ao_bake::bvh::{Bvh, Face};
use ao_bake::card::{self, Card};
use ao_bake::charts::{Chart, Lattice};
use ao_bake::check::{self, Checked, Settings, Shared};
use ao_bake::eyes::Eyes;
use ao_bake::games::Games;
use ao_bake::join::{Comes, Join, Means};
use ao_bake::kept::{Checkpoint, Compared, Kept};
use ao_bake::lights::Lights;
use ao_bake::look::{Point, Way};
use ao_bake::math::Vec3;
use ao_bake::picture;
use ao_bake::scene::{self, Resources, Scene};
use ao_bake::shine::{Shade, Shine};
use ao_bake::sky::Sky;
use ao_bake::texels;
use ao_bake::threads::parallel;
use ao_bake::volume::{Box3, Reach};
use ao_grid::surface::{Block, BlockEntry, BundleEntry, Index, IndexHeader, occluder_bits};
use ao_grid::{Layout, Map};
use clap::Parser;
use survarium::v026g::game_data::LaidFiles;
use survarium::v026g::maps::played_projects;

type Error = Box<dyn std::error::Error>;

#[derive(Parser)]
struct Arguments {
    /// A game folder: its resources.db and every resources.db.patch_<n>, as the game mounts them.
    #[arg(long, conflicts_with_all = ["db", "patch"])]
    game: Option<PathBuf>,
    /// The folder of the levels' surface data (`<level>.surfaces`, which `surface-maker` makes): how the game draws the models'
    /// surfaces.
    #[arg(long)]
    surfaces: Option<PathBuf>,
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
    #[arg(long, requires = "games")]
    out: Option<PathBuf>,
    /// A file with the names of the games the bake goes slowly beside, one a line (`games.rs`).
    #[arg(long)]
    games: Option<PathBuf>,
    /// Only say what is wrong with the bakes in this folder (an `--out`): incomplete, damaged, of another format than this
    /// build's, or made of other geometry than the game data given has, which the game would draw with no occlusion.
    #[arg(long)]
    check: Option<PathBuf>,
    /// The same of the bakes the game data itself holds, and that every map version a player can enter has one: what a
    /// release asks (`release/check-bakes`).
    #[arg(long, conflicts_with = "check")]
    check_game: bool,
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
    /// How many faces after one another give the light on them back to what they close. 0: what is closed is black.
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(0..=4))]
    bounces: u32,
    /// Bake the map's own light too: what its lamps and its sun give the other faces, and its sky's.
    #[arg(long, requires_all = ["texels", "over"])]
    light: Option<Light>,
    /// How many faces after one another that light is followed over.
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=4))]
    light_faces: u32,
    /// The finished bake (an `--out`) of the same distances that `--light` lies over: the ambient light on a face that gives
    /// light back has the shade of this bake.
    #[arg(long, requires = "light")]
    over: Option<PathBuf>,
    /// How far off a face still darkens a texel by its nearness alone, metres: the contact shade (look.rs, `Way::contact`).
    /// 0: the texels hold the true light.
    #[arg(long, default_value_t = 0.0)]
    contact: f32,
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
    /// Save a cache for `--from` in this folder. For each distinct geometry the file is named
    /// after the first project with it (`<level>-<project>.aokept`). Keep these large files outside the game.
    #[arg(long, requires = "texels", requires = "out", conflicts_with_all = ["light", "sample"])]
    keep: Option<PathBuf>,
    /// Take over from this file, which `--keep` wrote for another project of the map or for this one before it was changed,
    /// each tile whose rays come to nothing that differs, and bake the others: the same bake, in less time.
    #[arg(long, requires = "texels", requires = "out", conflicts_with_all = ["light", "sample"])]
    from: Option<PathBuf>,
    /// Save completed batches here until the whole project is written. Rerun the same command after a stop.
    #[arg(long, requires = "texels", requires = "out", conflicts_with_all = ["light", "sample"])]
    checkpoint: Option<PathBuf>,
    /// Only name the rule this build bakes by: the SHA-256 of its sources (`build.rs`).
    #[arg(long)]
    rule: bool,
    /// Threads for the processor's part: a third of the machine's unless told otherwise (a bake runs beside other work).
    #[arg(long, default_value_t = std::thread::available_parallelism().map_or(4, |all| (usize::from(all) / 3).max(1)))]
    threads: usize,
}

/// How the map's own light is joined to the ambient light its authors gave it (`join.rs`).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum Light {
    /// The probes' light, spread anew by it: a room lit evenly keeps its brightness.
    Spread,
    /// It in place of the probes'.
    Alone,
}

fn lattice(spacing: f32, near: Box3, arguments: &Arguments) -> Lattice {
    Lattice {
        spacing,
        near,
        step: arguments.margin,
    }
}

fn main() -> Result<(), Error> {
    let arguments = Arguments::parse();
    if arguments.rule {
        println!("{} format {}", ao_bake::RULE, ao_grid::surface::VERSION);
        return Ok(());
    }
    if !arguments.writes_record.is_empty() {
        for path in &arguments.writes_record {
            let bytes = std::fs::read(path)?;
            println!(
                "{}\t{}",
                if ao_grid::surface::writes_record(check::program_of(&bytes)) {
                    "writes the record"
                } else {
                    "no record"
                },
                path.display()
            );
        }
        return Ok(());
    }
    let (layers, data) = match (&arguments.game, &arguments.db) {
        (Some(game), _) => (
            Resources::layers_of(game)?,
            format!("--game {}", game.display()),
        ),
        (None, Some(db)) => {
            let patches = arguments.patch.iter();
            let named = patches
                .clone()
                .map(|patch| format!(" --patch {}", patch.display()));
            let data = format!("--db {}{}", db.display(), named.collect::<String>());
            ([db].into_iter().chain(patches).cloned().collect(), data)
        }
        (None, None) => return Err("give --game or --db".into()),
    };
    let open = || {
        let resources = Resources::open(&layers)?;
        Ok(match &arguments.surfaces {
            Some(folder) => resources.with_surfaces(folder),
            None => resources,
        })
    };
    let mut resources = open()?;
    if let Some(folder) = &arguments.check {
        let has = |project: &String| {
            let file = |kind| folder.join(format!("baked_ao/{project}.{kind}"));
            file("aosurf").exists() || file("aogrid").exists()
        };
        let projects: Vec<_> = resources.projects().into_iter().filter(has).collect();
        if projects.is_empty() {
            return Err(format!("no bakes in {}", folder.display()).into());
        }
        let mut files = check::Folder(folder.clone());
        let checked = check::bakes(&mut files, open, &projects, arguments.threads)?;
        return report(&checked, &[], &data);
    }
    if arguments.check_game {
        let played = played_projects(&LaidFiles::read(&layers, None)?)?;
        if played.is_empty() {
            return Err("the game data has no map a player can enter".into());
        }
        let projects: Vec<_> = played.into_iter().collect();
        let shared = check::shared(&mut resources)?;
        let checked = check::bakes(&mut resources, open, &projects, arguments.threads)?;
        return report(&checked, &shared, &data);
    }
    if arguments.project.is_empty() {
        for project in resources.projects() {
            println!("{project}");
        }
        return Ok(());
    }
    let reach = Reach {
        margin: arguments.margin,
        below: arguments.below,
        above: arguments.above,
    };
    let of_scene =
        |scene: &Scene| Box3::of_scene(scene, reach).ok_or("the project places no solid model");
    let given = arguments.volume.as_ref().map(|v| Box3 {
        min: Vec3::new(v[0], v[1], v[2]),
        max: Vec3::new(v[3], v[4], v[5]),
    });
    // A level's projects have one box, the one that holds each one's, whichever of them this run bakes.
    let mut shared = given;
    if given.is_none() && !arguments.census {
        let mut all: BTreeSet<String> = arguments.project.iter().cloned().collect();
        let levels: BTreeSet<String> = (all.iter())
            .filter_map(|project| project.split('/').next().map(str::to_owned))
            .collect();
        for level in levels {
            all.extend(resources.played(&level)?);
        }
        for project in &all {
            let one = of_scene(&Scene::load(&mut resources, project)?)?;
            shared = Some(shared.map_or(one, |all| Box3 {
                min: all.min.min(one.min),
                max: all.max.max(one.max),
            }));
        }
    }
    let card = match &arguments.games {
        Some(names) if arguments.out.is_some() => {
            let games = Games::new(names.clone());
            Some(Card::open(Box::new(move || games.pace()))?)
        }
        _ => None,
    };
    let kept = arguments.from.as_deref().map(Kept::read).transpose()?;
    // By their geometry, the project whose files another's are.
    let mut baked: HashMap<[u8; 16], &String> = HashMap::new();
    let mut first_placements = None;
    for project in &arguments.project {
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
        let scene = Scene::load(&mut resources, project)?;
        println!("{project}: geometry {}", hex(&scene.digest));
        for (name, count) in &scene.counts {
            println!("  {count:>9} {name}");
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
        let volume = match shared {
            Some(shared) => shared,
            None => of_scene(&scene)?,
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
        let (Some(out), Some(card)) = (&arguments.out, &card) else {
            continue;
        };
        // Each project has a light of its own.
        let same = baked.get(&scene.digest);
        if let Some(same) = same.filter(|_| arguments.light.is_none()) {
            for kind in ["aosurf", "aogrid"] {
                let of = |project: &str| out.join(format!("baked_ao/{project}.{kind}"));
                if of(same).exists() {
                    save(&of(project), &std::fs::read(of(same))?)?;
                }
            }
            println!("  the same geometry as {same}'s: its files");
            continue;
        }
        bake_project(
            &arguments,
            card,
            project,
            &scene,
            &mut resources,
            &volume,
            &layout,
            kept.as_ref(),
            out,
        )?;
        if arguments.sample.is_none() {
            baked.insert(scene.digest, project);
        }
        println!("  whole in {:.1} s", started.elapsed().as_secs_f32());
    }
    Ok(())
}

/// Writes a file, whole or not at all: a run ended while it writes leaves none that looks done.
fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let writing = path.with_extension("writing");
    std::fs::write(&writing, bytes)?;
    std::fs::rename(&writing, path)
}

/// What a map never baked is to be baked with. A level with a map too large for the card at 5 cm, which its bake refuses,
/// is baked at 6 cm, all of it, and so on.
const SHIPPED: Settings = Settings {
    texels: 0.05,
    full: 0.25,
    reach: 1.0,
};
/// The contact shade of every map's bake, which no file names.
const SHIPPED_CONTACT: f32 = 0.25;

/// Names what is wrong with the bakes looked at, and for each level the run that mends it.
fn report(checked: &[Checked], shared: &[Shared], data: &str) -> Result<(), Error> {
    for fault in shared {
        println!("every map: {fault}");
    }
    let wrong: Vec<_> = checked
        .iter()
        .filter(|one| !one.faults.is_empty())
        .collect();
    if wrong.is_empty() && shared.is_empty() {
        println!("{} bakes, all whole and of this game data", checked.len());
        return Ok(());
    }
    let mut runs: BTreeMap<(&str, String), Vec<&str>> = BTreeMap::new();
    for Checked {
        project,
        settings,
        faults,
    } in &wrong
    {
        const SAID: usize = 4;
        for fault in faults.iter().take(SAID) {
            println!("{project}: {fault}");
        }
        if faults.len() > SAID {
            println!("{project}: and {} more", faults.len() - SAID);
        }
        let Settings {
            texels,
            full,
            reach,
        } = settings.unwrap_or(SHIPPED);
        let level = project.split('/').next().unwrap_or(project);
        let settings = format!("--texels {texels} --full {full} --reach {reach}");
        runs.entry((level, settings)).or_default().push(project);
    }
    if !runs.is_empty() {
        println!(
            "to mend: these runs, bake-share of what they write into the pack's files, then the pack baked-ao-maps (srp-026g/crates/ao-bake/pack.py) and its row of release/content.tsv; how: docs/notes/baked-ao.md, 2"
        );
        println!(
            "  data='{data}' surfaces=<the levels' surface data, by surface-maker> games=<file: docs/notes/baked-ao.md, 6.4> out=<folder>"
        );
    }
    for ((_, settings), projects) in runs {
        println!(
            "  ao-bake $data --surfaces $surfaces {settings} --contact {SHIPPED_CONTACT} --games $games --out $out --project {}",
            projects.join(" --project ")
        );
    }
    let of_all = match shared.len() {
        0 => String::new(),
        count => format!(", and {count} faults are every map's"),
    };
    Err(format!(
        "{} of {} map versions have no whole bake of this game data{of_all}",
        wrong.len(),
        checked.len()
    )
    .into())
}

/// The grids' settings, and the far grid's layout.
struct Grids {
    near: bake::Settings,
    far: bake::Settings,
    far_layout: Layout,
}

impl Grids {
    /// The far grid: every face of the map inside it, a cell of margin around them; its cells as small as its budget lets
    /// them be, each the mean of 2 x 2 x 2 points of the same field the near grid holds.
    fn new(arguments: &Arguments, layout: &Layout, [low, high]: [Vec3; 2]) -> Result<Self, Error> {
        let budget = (arguments.far_budget_mib * 1048576.0) as u64;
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
            .find(|layout| layout.len() <= budget)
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
        let near = bake::Settings {
            full: arguments.full,
            reach: arguments.reach,
            rays: arguments.rays,
            bounces: arguments.bounces,
            points: 1,
            side_reach: arguments.reach.max(8.0),
            side_step: 8,
            threads: arguments.threads,
        };
        Ok(Self {
            near,
            far: bake::Settings { points: 2, ..near },
            far_layout,
        })
    }
}

/// A project's own light, and how it is joined to the game's.
struct OwnLight {
    join: Light,
    shine: Shine,
}

impl OwnLight {
    /// Of a project; `own` are its models that are not among its faces.
    fn load(
        join: Light,
        arguments: &Arguments,
        resources: &mut Resources,
        project: &str,
        scene: &Scene,
        own: &[card::Own],
    ) -> Result<Self, Error> {
        let lights = Lights::load(resources, project)?;
        let sky = Sky::load(resources, project)?;
        let [_, highest] = scene.bounds();
        let faces: Vec<&Face> = (scene.faces.iter())
            .chain(own.iter().flat_map(|own| &own.faces))
            .collect();
        let shade = shade(arguments, project, scene)?;
        let shine = Shine::of(lights, &sky, highest.y, &faces, arguments.threads, shade)
            .map_err(|error| format!("{project}: {error}"))?;
        Ok(Self { join, shine })
    }
}

/// The shade of the finished bake `--over` names.
fn shade(arguments: &Arguments, project: &str, scene: &Scene) -> Result<Shade, scene::Error> {
    let refused = |why: String| Err(scene::Error(why));
    let Some(over) = &arguments.over else {
        return refused("--light lies over a finished bake: --over must name it".into());
    };
    let bake = match ao_bake::verify::Model::load(over, project) {
        Ok(bake) => bake,
        Err(error) => return refused(format!("the bake in {}: {error}", over.display())),
    };
    if bake.geometry != scene.digest || bake.distances != [arguments.full, arguments.reach] {
        return refused(format!(
            "the bake in {} is of other models or distances",
            over.display()
        ));
    }
    println!(
        "  the shade on what gives light back: the bake in {}",
        over.display()
    );
    let records = texels::records(&scene.placed, &bake);
    Ok(Shade { bake, records })
}

/// Bakes a project's files: its surfaces' texels with `--texels`, and its grids.
#[allow(clippy::too_many_arguments)]
fn bake_project(
    arguments: &Arguments,
    card: &Card,
    project: &str,
    scene: &Scene,
    resources: &mut Resources,
    volume: &Box3,
    layout: &Layout,
    kept: Option<&Kept>,
    out: &Path,
) -> Result<(), Error> {
    let bounds = scene.bounds();
    let grids = Grids::new(arguments, layout, bounds)?;
    let started = Instant::now();
    // The tree, reachable cells and surface charts each depend only on the source
    // scene. All three are needed even when very few tiles need new rays.
    let tree = || Bvh::build(&scene.faces, scene.holes.clone());
    let eye_threads = (arguments.threads / 2).clamp(1, 4);
    let flood = || {
        Eyes::with_threads(
            &scene.faces,
            &scene.holes,
            &scene.spawns,
            volume,
            eye_threads,
        )
    };
    let chart = |threads| {
        arguments.texels.map(|spacing| {
            let lattice = lattice(spacing, *volume, arguments);
            let charts = ao_bake::charts::of_scene(
                &scene.placed,
                &scene.faces,
                &scene.lesser,
                &lattice,
                threads,
            );
            (spacing, lattice, charts)
        })
    };
    let (bvh, eyes, surfaces) = if arguments.threads >= 3 {
        std::thread::scope(|scope| {
            let bvh = scope.spawn(tree);
            let eyes = scope.spawn(flood);
            let surfaces = chart(arguments.threads - eye_threads - 1);
            (bvh.join().unwrap(), eyes.join().unwrap(), surfaces)
        })
    } else {
        (tree(), flood(), chart(arguments.threads))
    };
    let meshes = texels::Meshes {
        faces: &scene.faces,
        normals: &scene.normals,
        gives: &scene.gives,
        lesser: &scene.lesser,
        lesser_normals: &scene.lesser_normals,
        lesser_gives: &scene.lesser_gives,
    };
    let own = texels::own_models(&scene.placed, &meshes);
    let light = (arguments.light)
        .map(|join| OwnLight::load(join, arguments, resources, project, scene, &own))
        .transpose()?;
    let light = light.as_ref();
    let settings = texels::Settings {
        full: arguments.full,
        reach: arguments.reach,
        rays: arguments.rays,
        bounces: arguments.bounces,
        lamps: light.map_or(0, |_| arguments.light_faces),
        contact: arguments.contact,
        threads: arguments.threads,
        every: arguments.sample.unwrap_or(1),
    };
    let mut ways: Vec<Way> = Vec::new();
    let of_texels = texels::Ways::new(&settings, &mut ways);
    let of_near = bake::Ways::new(&grids.near, &mut ways);
    let of_far = bake::Ways::new(&grids.far, &mut ways);
    let dark = Shine::none();
    let shine = light.map_or(&dark, |light| &light.shine);
    let traced = card::Scene::new(
        card,
        &scene.faces,
        &scene.gives,
        &scene.holes,
        &own,
        &eyes,
        shine,
        &ways,
        arguments.threads,
    )?;
    println!(
        "  {} cells where an eye can be, {} faces of {} looked through; on the card in {:.1} s",
        eyes.count(),
        traced.through().iter().filter(|&&through| through).count(),
        scene.faces.len(),
        started.elapsed().as_secs_f32()
    );
    let mut checkpoint = None;
    if let Some((spacing, lattice, charts)) = surfaces {
        let counts = ao_bake::charts::count(&scene.placed, &charts);
        let pages = ao_bake::blocks::pages(&scene.placed, &charts, &counts)
            .map_err(|error| format!("{project}: {error}"))?;
        println!(
            "  {} charts, {} tiles, {} fine texels, {} coarse; {} fine pages, {} coarse, {:.1} MB of video memory with the tables",
            counts.charts,
            counts.tiles,
            counts.fine,
            counts.coarse,
            pages[0],
            pages[1],
            counts.memory(pages) as f64 / 1e6
        );
        let means = light.map(|light| {
            let points = of_texels.spread(&scene.placed, &meshes, &scene.holes, EACH);
            let points = points.iter().zip(traced.seen(&points));
            let seen: Vec<_> = points
                .filter_map(|(point, seen)| seen.then_some(*point))
                .collect();
            let views = traced.look(&seen);
            (Means::of(&light.shine.lights, &seen, &views), seen, views)
        });
        let join = light.zip(means.as_ref()).map(|(light, (means, ..))| {
            let join = match light.join {
                Light::Spread => Join::Spread(means),
                Light::Alone => Join::Alone,
            };
            (&light.shine.lights, join)
        });
        if let (Some((lights, join)), Some((_, points, views))) = (join, &means) {
            say_light(points, |i| join.changes(lights, &points[i], &views[i]));
        }
        let holds = |at, normal, comes: &Comes| {
            let (lights, join) = join?;
            join.holds(lights, at, normal, comes)
        };
        let models = ao_bake::charts::models(&scene.placed, &charts);
        let near = [lattice.near.min.array(), lattice.near.max.array()].concat();
        let numbers = [arguments.rays as f32, arguments.bounces as f32];
        let distances = [arguments.full, arguments.reach, arguments.contact];
        let compared = Compared {
            scene,
            eyes: &eyes,
            traced: &traced,
            charts: &charts,
            models: &models,
            settings: &[&distances[..], &numbers, &[spacing, lattice.step], &near].concat(),
            threads: arguments.threads,
        };
        let started = Instant::now();
        let taken = (kept)
            .map(|kept| {
                // The first ray and one for each face after it, and what a point is off its face.
                let reach = arguments.reach * (1 + arguments.bounces) as f32 + 0.1;
                kept.taken(&compared, reach, arguments.reach + 0.1)
            })
            .transpose()
            .map_err(|error| format!("{project}: {error}"))?;
        if let Some((taken, differs)) = &taken {
            let (mut all, mut again) = ([0; 2], [0; 2]);
            for (chart, taken) in charts.iter().zip(&taken.tiles) {
                for (tile, taken) in chart
                    .tiles
                    .iter()
                    .zip(taken)
                    .filter(|(tile, _)| tile.from.is_none())
                {
                    let texels = chart.sides.count() * tile.fine.texels.len();
                    all = [all[0] + 1, all[1] + texels];
                    if taken.is_none() {
                        again = [again[0] + 1, again[1] + texels];
                    }
                }
            }
            println!(
                "  against the bake to take over from: {} models less and {} more, {} faces looked through in one alone, {} cells for an eye; {} tiles of {} are baked again, {:.1} % of the texels; found in {:.1} s",
                differs.removed,
                differs.added,
                differs.through,
                differs.cells,
                again[0],
                all[0],
                100.0 * again[1] as f64 / all[1].max(1) as f64,
                started.elapsed().as_secs_f32()
            );
        }
        let started = Instant::now();
        if let Some(folder) = &arguments.checkpoint {
            std::fs::create_dir_all(folder)?;
            let path = folder.join(format!("{}.aoturns", project.replace('/', "-")));
            checkpoint = Some(Checkpoint::open(path, &compared, arguments.keep.is_some())?);
        }
        let (values, rays) = texels::bake(
            &charts,
            &scene.placed,
            &lattice,
            meshes,
            &bvh,
            &traced,
            of_texels,
            &settings,
            light.map(|_| texels::Light { holds: &holds }),
            arguments.keep.is_some(),
            taken.as_ref().map(|(taken, _)| &taken.searches),
            checkpoint.as_mut(),
            |chart, tile| {
                let (kept, (taken, _)) = kept.zip(taken.as_ref())?;
                Some(kept.tile(taken.tiles[chart][tile]?, arguments.keep.is_some()))
            },
            |progress| println!("  texels: {progress}"),
        )?;
        println!(
            "  texels baked in {:.1} s; the card: {}",
            started.elapsed().as_secs_f32(),
            card.worked()
        );
        if let Some((taken, _)) = &taken {
            let [missed, narrow] = taken.searches.skipped();
            println!(
                "  skipped {missed} searches with no visible eye and {narrow} through narrow openings"
            );
            if arguments.keep.is_none() {
                println!(
                    "  {} fine texels unaffected by ties on those tiles",
                    taken.searches.unaffected()
                );
            }
        }
        if let Some(folder) = &arguments.keep {
            let started = Instant::now();
            std::fs::create_dir_all(folder)?;
            let path = folder.join(format!("{}.aokept", project.replace('/', "-")));
            Kept::write(&path, &compared, &values, &rays)?;
            println!(
                "  {} ({} bytes) written in {:.1} s",
                path.display(),
                std::fs::metadata(&path)?.len(),
                started.elapsed().as_secs_f32()
            );
        }
        if arguments.sample.is_some() {
            let tiles = values.iter().flatten();
            let mut file: Vec<u8> = tiles.clone().flat_map(|tile| &tile.fine).copied().collect();
            file.extend(tiles.flat_map(|tile| &tile.coarse).flatten());
            let name = format!("{}.sample", project.replace('/', "-"));
            save(&out.join(name), &file)?;
            return Ok(());
        }
        write_surfaces(
            arguments, project, scene, &lattice, &charts, &values, pages, out,
        )?;
    }
    write_grids(
        arguments,
        project,
        scene,
        &traced,
        volume,
        layout,
        &grids,
        [&of_near, &of_far],
        out,
    )?;
    if let Some(file) = checkpoint {
        file.finish()?;
    }
    Ok(())
}

/// One point to this many square metres of the surfaces is what the light's means are taken over.
const EACH: f32 = 0.5;

/// Says how many times as bright as in a bake without it the map's own light makes the points its means were taken over,
/// and where the most and the least.
fn say_light(points: &[Point], changes: impl Fn(usize) -> Option<f32>) {
    let mut held: Vec<(f32, Vec3)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, point)| Some((changes(i)?, point.at)))
        .collect();
    held.sort_by(|a, b| a.0.total_cmp(&b.0));
    let under = |times: f32| held.partition_point(|one| one.0 < times);
    let part = |count: usize| 100.0 * count as f64 / held.len() as f64;
    println!(
        "  the map's own light at {} of {} points an eye sees, over the bake without it: {:.2} % are under 0.05, {:.2} % under 0.2",
        held.len(),
        points.len(),
        part(under(0.05)),
        part(under(0.2))
    );
    for share in [0.01, 0.1, 0.5, 0.9, 0.99] {
        if let Some(one) = held.get((held.len() as f64 * share) as usize) {
            println!("    {:.2} at {} %", one.0, 100.0 * share);
        }
    }
    let ends = [&held[..under(0.5)], &held[under(2.0)..]];
    for (of, end) in ["under a half", "twice or more"].into_iter().zip(ends) {
        println!("    {of} at {:.2} %", part(end.len()));
        for (times, at) in end.iter().step_by((end.len() / 12).max(1)) {
            println!("      {times:.2} at {:.1} {:.1} {:.1}", at.x, at.y, at.z);
        }
    }
}

/// Puts the texels into the store's blocks, and writes the project's index of them.
#[allow(clippy::too_many_arguments)]
fn write_surfaces(
    arguments: &Arguments,
    project: &str,
    scene: &Scene,
    lattice: &Lattice,
    charts: &[Chart],
    values: &[Vec<texels::Values>],
    [fine_pages, coarse_pages]: [u32; 2],
    out: &Path,
) -> Result<(), Error> {
    let started = Instant::now();
    let models = ao_bake::charts::models(&scene.placed, charts);
    let mut store = Store::open(&out.join("baked_ao/store"))?;
    let mut blocks = Vec::new();
    for block in parallel(arguments.threads, models.len(), |at| {
        let ao_bake::charts::Model {
            visual,
            surfaces,
            charts: run,
        } = &models[at];
        ao_bake::blocks::of_visual(
            *visual,
            &scene.placed,
            surfaces.clone(),
            &charts[run.clone()],
            run.start,
            values,
        )
    }) {
        if let Some(block) = block? {
            // The game refuses a whole map for one block its reader does not take.
            Block::parse(&block.bytes).map_err(|error| {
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
    let (fine_places, _) =
        ao_bake::blocks::in_pages(&blocks.iter().map(|block| block.2).collect::<Vec<_>>());
    let (coarse_places, _) =
        ao_bake::blocks::in_pages(&blocks.iter().map(|block| block.3).collect::<Vec<_>>());
    let mut bundles: Vec<BundleEntry> = Vec::new();
    let models = scene.models();
    let mut entries = Vec::new();
    for (at, (visual, id, _, _, counts)) in blocks.iter().enumerate() {
        let ((bundle, len), offset) = store
            .find(id)
            .ok_or("a block that was put is not in the store")?;
        let index = bundles
            .iter()
            .position(|entry| entry.id == bundle)
            .unwrap_or_else(|| {
                bundles.push(BundleEntry { id: bundle, len });
                bundles.len() - 1
            });
        entries.push(BlockEntry {
            visual: *visual,
            position: scene.visuals[*visual as usize].array(),
            bundle: index as u32,
            offset,
            fine: fine_places[at],
            coarse: coarse_places[at],
            counts: *counts,
            model: models[visual].1,
            changes: [0, 0],
        });
    }
    let header = IndexHeader {
        geometry: scene.digest,
        spacing: lattice.spacing,
        step: lattice.step,
        near: [lattice.near.min.array(), lattice.near.max.array()],
        fine_pages,
        coarse_pages,
        visuals: scene.visuals.len() as u32,
        bundles: bundles.len() as u32,
        blocks: entries.len() as u32,
        full: arguments.full,
        reach: arguments.reach,
        changes: 0,
    };
    let mut file = header.bytes().to_vec();
    for bundle in &bundles {
        file.extend_from_slice(&bundle.bytes());
    }
    for entry in &entries {
        file.extend_from_slice(&entry.bytes());
    }
    file.extend(occluder_bits(&scene.occludes));
    Index::parse(&file)
        .map_err(|error| format!("the written index does not read back: {error}"))?;
    let path = out.join(format!("baked_ao/{project}.aosurf"));
    save(&path, &file)?;
    println!(
        "  {} blocks in {} bundles ({} bytes), {} new ({} bytes), {} already in the store ({} bytes); written in {:.1} s",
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
    Ok(())
}

/// Bakes the project's two grids and writes their file, and the pictures asked for.
#[allow(clippy::too_many_arguments)]
fn write_grids(
    arguments: &Arguments,
    project: &str,
    scene: &Scene,
    traced: &card::Scene<'_>,
    volume: &Box3,
    layout: &Layout,
    grids: &Grids,
    [of_near, of_far]: [&bake::Ways; 2],
    out: &Path,
) -> Result<(), Error> {
    let mut file = ao_grid::header(scene.digest).to_vec();
    let mut one = |name: &str, layout: &Layout, ways: &bake::Ways, settings: &bake::Settings| {
        let started = Instant::now();
        let directed = bake::directed_layout(layout);
        let baked = bake::bake(traced, &scene.faces, layout, &directed, ways, settings)?;
        println!(
            "  {name} grid baked in {:.1} s: {} cells far from everything, {} inside solids, {} shaded; {} directed cells, {} inside solids",
            started.elapsed().as_secs_f32(),
            baked.counts.far,
            baked.counts.inside,
            baked.counts.shaded,
            baked.directed.len(),
            baked.counts.directed_inside
        );
        file.extend_from_slice(&ao_grid::grid_header(settings.reach));
        let mut packed = Vec::new();
        for layer in baked.open.chunks(layout.layer_len()) {
            ao_grid::pack(layer, |piece| packed.extend_from_slice(piece));
        }
        file.extend_from_slice(&ao_grid::volume_header(
            layout,
            u32::try_from(packed.len())?,
        ));
        file.extend_from_slice(&packed);
        packed.clear();
        for layer in baked.directed.chunks(directed.layer_len()) {
            for value in 0..4 {
                let plane: Vec<u8> = layer.iter().map(|cell| cell[value]).collect();
                ao_grid::pack(&plane, |piece| packed.extend_from_slice(piece));
            }
        }
        file.extend_from_slice(&ao_grid::volume_header(
            &directed,
            u32::try_from(packed.len())?,
        ));
        file.extend_from_slice(&packed);
        Ok::<_, Error>(baked.open)
    };
    let cells = one("near", layout, of_near, &grids.near)?;
    one("far", &grids.far_layout, of_far, &grids.far)?;
    Map::parse(&file).map_err(|error| format!("the written file does not read back: {error}"))?;
    let path = out.join(format!("baked_ao/{project}.aogrid"));
    save(&path, &file)?;
    println!(
        "  {} ({} bytes for {} cells)",
        path.display(),
        file.len(),
        cells.len()
    );
    let [_, sy, sz] = layout.cells();
    for &y in &arguments.picture_y {
        let layer = ((y - volume.min.y) / layout.cell()).floor();
        if layer >= 0.0 && (layer as u32) < sy {
            let path = path.with_extension(format!("y{y:.2}.png"));
            std::fs::write(
                &path,
                picture::layer(&cells, layout.cells(), layer as u32, 2),
            )?;
            println!("  {}", path.display());
        }
    }
    for &z in &arguments.picture_z {
        let layer = ((z - volume.min.z) / layout.cell()).floor();
        if layer >= 0.0 && (layer as u32) < sz {
            let path = path.with_extension(format!("z{z:.2}.png"));
            std::fs::write(
                &path,
                picture::section(&cells, layout.cells(), layer as u32, 4),
            )?;
            println!("  {}", path.display());
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
