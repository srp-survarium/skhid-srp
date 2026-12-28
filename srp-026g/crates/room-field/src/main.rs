//! `room-field`: a field that spreads through a map's rooms from one source, for the demo of that name
//! (docs/notes/room-field.md, client patch 900).
//!
//! ```text
//! room-field --game <game folder> --out <folder>      <folder>/demo_field/level_07, and the numbers along a walk
//! room-field --game <game folder> --walks 20000       the walk's numbers beside those of random walks, with no grid
//! ```
//!
//! The walls are the map's own collision for bullets (`mapdata`), read from the game's files. What it writes is made
//! from the game's content: keep it out of the repository.

mod grid;
mod threads;
mod walk;

use std::path::{Path, PathBuf};
use std::time::Instant;

use ao_grid::field::{Door, OPEN, Source, header};
use ao_grid::{Layout, pack, volume_header};
use clap::Parser;
use mapdata::{MapData, Materials, RayTree, Resources, Vec3};

use grid::{Cells, LEAST, Strength, Volume, Walls};

#[derive(Parser)]
#[command(about = "Work out the room field of the anomaly demo")]
struct Cli {
    /// A game folder: its resources.db and every resources.db.patch_<n>, as the game mounts them.
    #[arg(long)]
    game: PathBuf,
    /// The folder the file goes to, at its path in resources.db.
    #[arg(long)]
    out: Option<PathBuf>,
    /// The project whose collision the walls are.
    #[arg(long, default_value = "level_07/day_4")]
    project: String,
    /// The cells' side, metres.
    #[arg(long, default_value_t = 0.25)]
    cell: f32,
    /// How far the field comes in a corridor until it is 1/e of what it was, metres.
    #[arg(long, default_value_t = 10.0)]
    reach: f32,
    /// Also ask so many random walks at each place of the walk.
    #[arg(long, default_value_t = 0)]
    walks: usize,
}

/// Vector Laboratory: the room of the two pressure chambers (hatches with a wheel), at the west end of the corridor with
/// the windows. Its three doorways lead north to the long room, west to the hall of the tanks and east to that corridor;
/// stairs go up along its south wall. The ball is in the air whole, 0.2 m over the floor.
const SOURCE: Source = Source { middle: [28.5, 22.1, -18.7], radius: 1.0 };
/// The north doorway (x 35.46 to 37.62, y 20.91 to 23.45, the wall from z -16.93 to -16.62), and a little of what is around it.
const DOOR: Door = Door { low: [35.3, 20.8, -16.8], high: [37.75, 23.6, -16.7] };
/// Where the field is worked out: far past where anything of it is left.
const LOW: Vec3 = Vec3::new(-16.0, 12.0, -46.0);
const HIGH: Vec3 = Vec3::new(72.0, 38.0, 18.0);

/// A walk from the source: at eye height, 1.6 m over the floors.
const WALK: [(&str, Vec3); 17] = [
    ("at the source", Vec3::new(28.5, 22.5, -18.7)),
    ("the same room, 3 m on", Vec3::new(31.8, 22.5, -18.2)),
    ("the same room, by the north door", Vec3::new(36.5, 22.5, -17.8)),
    ("in the north door", Vec3::new(36.5, 22.5, -17.0)),
    ("through it, 2 m on", Vec3::new(36.5, 22.5, -14.7)),
    ("the long room, 8 m on", Vec3::new(37.5, 22.5, -8.7)),
    ("around the corner, in the corridor", Vec3::new(28.0, 22.5, -2.2)),
    ("the corridor's far end", Vec3::new(17.0, 22.5, -2.2)),
    ("around two corners, in the office", Vec3::new(18.0, 22.5, -6.5)),
    ("BEHIND THE NORTH WALL, 3.4 m from the source", Vec3::new(28.5, 22.5, -15.3)),
    ("the same room, by the west door", Vec3::new(25.7, 22.5, -22.0)),
    ("through the west door", Vec3::new(23.7, 22.5, -22.0)),
    ("BEHIND THE WEST WALL, 4.8 m from the source", Vec3::new(23.7, 22.5, -18.2)),
    ("the same room, by the east door", Vec3::new(37.6, 22.5, -27.2)),
    ("the glass corridor, 4 m on", Vec3::new(42.5, 22.5, -27.4)),
    ("OUTSIDE, BEHIND THE EAST WALL", Vec3::new(39.6, 22.5, -21.0)),
    ("ON THE ROOF, over the source", Vec3::new(28.5, 24.7, -18.7)),
];

fn main() {
    if let Err(why) = run(&Cli::parse()) {
        eprintln!("room-field: {why}");
        std::process::exit(1);
    }
}

fn layers(game: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut patches = Vec::new();
    for entry in std::fs::read_dir(game)? {
        let entry = entry?;
        let name = entry.file_name();
        let number = name.to_str().and_then(|name| name.strip_prefix("resources.db.patch_")?.parse::<u32>().ok());
        patches.extend(number.map(|number| (number, entry.path())));
    }
    patches.sort();
    Ok(std::iter::once(game.join("resources.db")).chain(patches.into_iter().map(|(_, path)| path)).collect())
}

fn run(cli: &Cli) -> Result<(), Box<dyn std::error::Error>> {
    let mut resources = Resources::open_layers(&layers(&cli.game)?)?;
    let materials = Materials::load(&mut resources)?;
    let map = MapData::load(&mut resources, &materials, &cli.project)?;
    let faces = map.bullet_mesh().build_tree();
    println!("{}: {} faces", cli.project, faces.triangle_count());

    let began = Instant::now();
    let cells = Cells::over(LOW, HIGH, cli.cell);
    let open_walls = Walls::of(cells, &faces);
    let shut_walls = open_walls.with(&DOOR);
    let cut = open_walls.cuts.iter().flatten().filter(|&&cut| cut != OPEN).count();
    println!(
        "{:?} cells of {} m, {cut} ways cut by walls, {:.1} s",
        cells.count, cli.cell, began.elapsed().as_secs_f32()
    );
    let mut volumes = Vec::new();
    for (state, walls) in [("open", &open_walls), ("shut", &shut_walls)] {
        let began = Instant::now();
        let strength = grid::solve(walls, &faces, &SOURCE, cli.reach);
        println!(
            "door {state}: reaches {} cells, {} of them over {LEAST:.6}; {} steps, {:.1} s",
            strength.reached,
            strength.values.iter().filter(|&&u| u > LEAST).count(),
            strength.steps, began.elapsed().as_secs_f32()
        );
        leaks(&strength, walls, &faces);
        volumes.push(Volume::of(&strength, walls));
    }
    let [open, shut] = [&volumes[0], &volumes[1]];
    let (low, high) = Volume::shared_box(open, shut);
    let (open, shut) = (open.part(low, high), shut.part(low, high));

    if let Some(out) = &cli.out {
        let mut bytes = header(&SOURCE, &DOOR).to_vec();
        for volume in [&open, &shut] {
            write(volume, &mut bytes)?;
        }
        ao_grid::field::Field::parse(&bytes).map_err(|why| format!("the file it made: {why}"))?;
        let level = cli.project.split('/').next().unwrap_or(&cli.project);
        let path = out.join("demo_field").join(level);
        std::fs::create_dir_all(out.join("demo_field"))?;
        std::fs::write(&path, &bytes)?;
        println!("{}: {:?} cells from {:?}, {} bytes", path.display(), open.cells.count, open.cells.corner, bytes.len());
    }

    println!("\n{:<46} {:>8} {:>8}{}", "", "open", "shut", if cli.walks > 0 { "   random walks: open, shut" } else { "" });
    for (name, at) in WALK {
        print!("{name:<46} {:>8.4} {:>8.4}", open.read(at), shut.read(at));
        if cli.walks > 0 {
            for door in [None, Some(DOOR)] {
                let world = walk::World { faces: &faces, door, source: SOURCE, reach: cli.reach };
                let (strength, off) = world.strength(at, cli.walks);
                print!("   {strength:.4} +- {off:.4}");
            }
        }
        println!();
    }
    Ok(())
}

fn write(volume: &Volume, bytes: &mut Vec<u8>) -> Result<(), Box<dyn std::error::Error>> {
    let Cells { corner, count, side } = volume.cells;
    let layout = Layout::new(count.map(|k| k as u32), corner.to_array(), side).ok_or("a box no texture holds")?;
    let mut layers = Vec::new();
    for layer in volume.values.chunks(layout.layer_len()) {
        for value in 0..4 {
            let plane: Vec<u8> = layer.iter().map(|cell| cell[value]).collect();
            pack(&plane, |piece| layers.extend_from_slice(piece));
        }
    }
    bytes.extend_from_slice(&volume_header(&layout, u32::try_from(layers.len())?));
    bytes.extend_from_slice(&layers);
    Ok(())
}

/// The nearest to a wall that a picture's program reads the field, metres.
const CLEAR: f32 = 0.03;

/// What a read may be over its own side before it counts, of the source's strength.
const OVER: f32 = 0.005;

fn near_a_face(faces: &RayTree, at: Vec3) -> bool {
    let ways = (0..27).map(|k| Vec3::from_array([k % 3, k / 3 % 3, k / 9].map(|k| k as f32 - 1.0)));
    ways.filter(|way| way.length() > 0.0).any(|way| faces.ray_hits(at, way * (1.0 / way.length()), CLEAR))
}

/// Reads the field as the game does at a place beside every wall there is, [`CLEAR`] off it, and says where that is more than any cell
/// has whose middle sees the place: what shows through a wall. The places in the air are told apart from those shut in
/// (inside a wall, a cupboard or a floor), where the field never comes and nothing that is seen ever is.
fn leaks(strength: &Strength, walls: &Walls, faces: &RayTree) {
    let volume = Volume::of(strength, walls);
    let cells = strength.cells;
    let mut found = vec![[Tally::default(); 2]; cells.count[2]];
    threads::each_chunk(&mut found, 1, |z, found| {
        let mut seed = z as u64 + 1;
        let mut dice = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        for index in z * cells.stride(2)..(z + 1) * cells.stride(2) {
            let cell = cells.at(index);
            let edge = (0..3).any(|k| cell[k] < 1 || cell[k] + 2 >= cells.count[k]);
            if edge || walls.cuts[index] == [OPEN; 3] {
                continue;
            }
            let at = cells.middle(cell) + Vec3::new(dice(), dice(), dice()) * cells.side;
            if near_a_face(faces, at) {
                continue;
            }
            let highest = (0..8)
                .map(|k| [cell[0] + (k & 1), cell[1] + (k >> 1 & 1), cell[2] + (k >> 2)])
                .filter(|&near| faces.visible(at, cells.middle(near)))
                .map(|near| strength.values[cells.index(near)])
                .reduce(f32::max);
            let Some(highest) = highest else { continue };
            let tally = &mut found[0][usize::from(highest == 0.0)];
            let more = volume.read(at) - highest;
            tally.asked += 1;
            tally.over += u32::from(more > OVER);
            if more > tally.most {
                (tally.most, tally.at, tally.has) = (more, at, highest);
            }
        }
    });
    for (kind, name) in ["in the air", "shut in"].into_iter().enumerate() {
        let mut all = Tally::default();
        for tally in found.iter().map(|two| two[kind]) {
            all.asked += tally.asked;
            all.over += tally.over;
            if tally.most > all.most {
                (all.most, all.at, all.has) = (tally.most, tally.at, tally.has);
            }
        }
        let Vec3 { x, y, z } = all.at;
        println!(
            "  {name}, beside a wall: {} places, {} have over {OVER} more than their own side; the most {:.4} (over {:.4}, at {x:.2} {y:.2} {z:.2})",
            all.asked, all.over, all.most, all.has
        );
        if kind == 0 {
            for tally in found.iter().map(|two| two[kind]).filter(|tally| tally.over > 0) {
                println!("    {:.2} {:.2} {:.2}: {:.4} over {:.4}", tally.at.x, tally.at.y, tally.at.z, tally.most, tally.has);
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Tally {
    asked: u32,
    over: u32,
    /// The most a place has over its own side, where that is, and what its side has.
    most: f32,
    at: Vec3,
    has: f32,
}
