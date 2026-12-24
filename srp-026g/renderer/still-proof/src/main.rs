// SPDX-License-Identifier: GPL-3.0-or-later
//! Holds what the renderer draws of a still map to a plain ray caster over the same scene, and the textures that its
//! programs see to the files.
//!
//! `VK_DRIVER_FILES=<lavapipe's lvp_icd.*.json> cargo run --release -p still-proof -- <folder with resources.db>
//! <level>/<variant> [<folder of files in the place of the archives'>]`
//!
//! It draws on the processor. For every pixel the caster lists all surfaces that its ray meets or nearly meets, each
//! with the distance to its nearest edge. A pixel is right if the picture's still model, side and depth are the nearest
//! of them, once no edge is moved by more than half a pixel. Holes that the card's filter decides count for neither
//! side, and are counted. Ends with 1 where a pixel or a texel is wrong.

#![forbid(unsafe_code)]

mod caster;
mod decals;
mod footprint;
mod outline;
mod places;
mod texels;
mod tree;
mod triangles;
mod upload;
mod vector;
mod verdict;

use std::process::ExitCode;
use std::time::Instant;

use anyhow::{Context, Result};
use frame::{Camera, Detail, Eye, Frame, Lens, Plan, Shot, Size, Stripes, passes};
use game_files::Path;
use gpu::{Card, Choice, Host, Renderer};
use host::{GameFiles, processor};
use scene::draws::Level;
use scene::space::World;
use scene::{Changing, Map};
use shaders::show::Show;
use shaders::surface::Radians;
use shaders::target::Target;
use shaders::view::Seconds;

use caster::Caster;
use decals::Decals;
use footprint::Surfaces;
use tree::Tree;
use triangles::Normals;
use verdict::{Pictures, Scene, Tally};

const THREADS: u32 = 6;

fn main() -> Result<ExitCode> {
    const USAGE: &str =
        "still-proof <folder with resources.db> <level>/<variant> [<files over it>]";
    let mut given = std::env::args().skip(1);
    let game = given.next().context(USAGE)?;
    let project = given.next().context(USAGE)?;
    let over = given.next();
    let cameras = places::of(&project).with_context(|| format!("no cameras for {project}"))?;
    processor::is_the_only_card()?;

    let mut files = GameFiles::open(game.as_ref(), over.as_ref().map(|over| over.as_ref()))?;
    let path = Path::new(format!("projects/{project}/client_project"))?;
    let built = scene::build(&mut files, &path)?;
    let map = &built.map;
    let surfaces = Surfaces {
        textures: texels::read(map, &mut files)?,
    };

    let size = Size::new(1280, 720).expect("it has pixels");
    let card = pollster::block_on(Card::alone(Choice::Processor))?;
    let plan = Plan::of(&passes(), &[Target::Shown])?;
    let back = [
        Target::Surface,
        Target::Depth,
        Target::Albedo,
        Target::Normal,
        Target::Shown,
    ];
    let lacking = map.materials().keys.map(|_, _| false);
    let renderer = pollster::block_on(Renderer::prepare(
        &card,
        map,
        &mut files,
        &lacking,
        plan,
        Host::Reads(&back),
        size,
    ))?;
    println!("{project}, by {}", card.name());
    let mut holds = upload::check(map, &renderer, &surfaces.textures)? == 0;

    let changing = Changing::at_first(map);
    let there = &changing.there().stills;
    let normals = Normals::new(map);
    let mut world = None;
    for camera in cameras {
        let pose = camera.pose;
        let eye = Eye::looking(World(pose.at), pose.look).context("a direction")?;
        let lens = Lens::new(size, Radians(pose.fov.to_radians())).context("an angle")?;
        let shot = Shot {
            camera: Camera { eye, lens },
            time: Seconds(0.0),
            detail: camera.detail,
            show: Some(Show::Still),
            gamma: 1.0,
            stripes: Stripes::Off,
        };
        let frame = Frame::new(map, there, shot);
        renderer.draw(&frame);
        let pictures = Pictures {
            surface: renderer.read(Target::Surface)?,
            depth: renderer.read(Target::Depth)?,
            albedo: renderer.read(Target::Albedo)?,
            normal: renderer.read(Target::Normal)?,
            stills: renderer.read(Target::Shown)?,
            colours: frame.colours(),
        };

        // A model that the frame has left out is asked for too, at its most detailed level.
        let levels: Vec<_> = (map.stills().models.iter())
            .map(|(still, _)| {
                let level = frame.level(still).unwrap_or(Level::Zero);
                there.has(still).then_some(level)
            })
            .collect();
        if camera.detail != Detail::Maximum {
            world = None;
        }
        let (triangles, tree) = world.get_or_insert_with(|| grow(map, &levels));
        let began = Instant::now();
        let caster = Caster::new(map, triangles, tree, &surfaces, &pose, size);
        let decals = Decals::new(map, &surfaces);
        let tally = std::thread::scope(|scope| {
            let judges: Vec<_> = (0..THREADS)
                .map(|first| {
                    let rows = (first..size.height.get()).step_by(THREADS as usize);
                    let (scene, pictures) = (Scene::new(&caster, &normals, &decals), &pictures);
                    scope.spawn(move || verdict::judge(&scene, pictures, rows))
                })
                .collect();
            let mut all = Tally::default();
            for judge in judges {
                all.join(judge.join().expect("a judge does not panic"));
            }
            all
        });
        println!(
            "  {}, {:?}: at {:?} along {:?}, {:.0} s\n{tally}",
            camera.name,
            camera.detail,
            pose.at,
            pose.look,
            began.elapsed().as_secs_f64()
        );
        holds &= tally.holds();
    }
    Ok(if holds {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn grow(map: &Map, levels: &[Option<Level>]) -> (Vec<triangles::Triangle>, Tree) {
    let triangles = triangles::of(map, levels);
    let [with, against] = triangles::fronts(map, &triangles);
    println!("{with} triangles have their front where the author's normals point, {against} not");
    let tree = Tree::new(&triangles);
    (triangles, tree)
}
