//! `map-slots --game <folder> --surfaces <folder> [--threads n] [--project <level>/<weather>_<mode>]...`: the hairline slots of maps that a
//! player sees the sky through (docs/notes/closed-seams.md), a tab-separated row each, the most seen first. Without
//! `--project`, every project the game holds.
use std::path::PathBuf;
use std::time::Instant;

use ao_bake::bvh::Bvh;
use ao_bake::eyes::Eyes;
use ao_bake::scene::{Resources, Scene};
use ao_bake::slots;
use ao_bake::volume::{Box3, Reach};
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// The game's folder: `resources.db` and its patches.
    #[arg(long)]
    game: PathBuf,
    /// The folder of the levels' surface data.
    #[arg(long)]
    surfaces: PathBuf,
    #[arg(long)]
    project: Vec<String>,
    #[arg(long, default_value_t = 2)]
    threads: usize,
}

const REACH: Reach = Reach {
    margin: 8.0,
    below: 12.0,
    above: 30.0,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = Arguments::parse();
    let mut resources = Resources::of_game(&arguments.game)?.with_surfaces(&arguments.surfaces);
    let projects = if arguments.project.is_empty() {
        resources.projects()
    } else {
        arguments.project
    };
    println!(
        "project\tverdict\thow\tone\tother\ttwo models\tplacements\tmetres\tpixels\twidth mm: least\tmiddle\tmost\tplace"
    );
    // The projects of one geometry and the same spawn points (a map's weathers) have the same slots.
    let mut seen: Vec<([u8; 16], Vec<ao_bake::math::Vec3>, String)> = Vec::new();
    for project in projects {
        let started = Instant::now();
        let scene = match Scene::load(&mut resources, &project) {
            Ok(scene) => scene,
            Err(error) => {
                eprintln!("{project}: {error}");
                continue;
            }
        };
        if let Some((.., same)) = seen
            .iter()
            .find(|(digest, spawns, _)| *digest == scene.digest && *spawns == scene.spawns)
        {
            println!("{project}\tas\t{same}");
            continue;
        }
        seen.push((scene.digest, scene.spawns.clone(), project.clone()));
        let Some(volume) = Box3::of_scene(&scene, REACH) else {
            eprintln!("{project}: no solid model");
            continue;
        };
        let bvh = Bvh::build(&scene.faces, scene.holes.clone());
        let eyes = Eyes::of(&scene.faces, &scene.holes, &scene.spawns, &volume);
        let mut slots: Vec<_> = slots::find(&scene, &bvh, &eyes, arguments.threads)
            .into_iter()
            .collect();
        slots.sort_by(|a, b| b.1.pixels.total_cmp(&a.1.pixels));
        for (between, slot) in &slots {
            let mm = |share: f32| {
                slot.widths[((slot.widths.len() - 1) as f32 * share) as usize] * 1000.0
            };
            println!(
                "{project}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2} {:.2} {:.2}",
                between.verdict,
                between.how,
                between.one,
                between.other,
                if between.two_models { "yes" } else { "no" },
                slot.placements.len(),
                slot.length,
                slot.pixels,
                mm(0.0),
                mm(0.5),
                mm(1.0),
                slot.place.x,
                slot.place.y,
                slot.place.z,
            );
        }
        eprintln!(
            "{project}: {} faces, {} eye cells, {} spawns, {} kinds of slot, {:.0} s",
            scene.faces.len(),
            eyes.count(),
            scene.spawns.len(),
            slots.len(),
            started.elapsed().as_secs_f32()
        );
    }
    Ok(())
}
