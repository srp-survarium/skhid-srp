//! `census <game> <surfaces> <games file> <project> <full> <reach> <points a square metre> <a bake's files>...`: each bake against
//! rays, at points spread over the surfaces the players' eyes can see. What a pixel there reads is compared with the
//! received share of 1024 rays from the very point, by the bakes' `--full` and `--reach`: the mean difference, and how
//! many points are darker and lighter by more than 0.1 and 0.25.
use std::path::{Path, PathBuf};

use ao_bake::card::{Card, Scene as Traced};
use ao_bake::eyes::Eyes;
use ao_bake::games::Games;
use ao_bake::look::{Point, Way, seeking};
use ao_bake::math::Vec3;
use ao_bake::scene::{Placed, Resources, Scene};
use ao_bake::shine::Shine;
use ao_bake::texels::hemisphere;
use ao_bake::threads::parallel;
use ao_bake::verify::Model;
use ao_bake::volume::{Box3, Reach};

const THREADS: usize = 4;

/// A place on a surface: the triangle of it, and whether it is its back.
struct Place {
    triangle: u32,
    back: bool,
    at: Vec3,
    normal: Vec3,
}

/// `per` a square metre of a placed surface, the holes in it left out.
fn places(scene: &Scene, placed: &Placed, seed: u32, per: f32) -> Vec<Place> {
    let mut places = Vec::new();
    let (mut sum, mut seed) = (0.5f32, seed);
    let mut random = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    for triangle in 0..placed.count {
        let face = &scene.faces[placed.first + triangle];
        let [a, b, c] = face.corners;
        let normal = (b - a).cross(c - a);
        let twice = normal.dot(normal).sqrt();
        if twice == 0.0 {
            continue;
        }
        let normal = normal * (1.0 / twice);
        sum += 0.5 * twice * per;
        while sum >= 1.0 {
            sum -= 1.0;
            let (mut u, mut v) = (random(), random());
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            if face.skin.stops(&scene.holes, u, v) <= 0.0 {
                continue;
            }
            let at = a + (b - a) * u + (c - a) * v;
            let sides = 1 + usize::from(face.sides == ao_bake::bvh::Sides::Both);
            for (back, normal) in [(false, normal), (true, normal * -1.0)]
                .into_iter()
                .take(sides)
            {
                places.push(Place {
                    triangle: triangle as u32,
                    back,
                    at,
                    normal,
                });
            }
        }
    }
    places
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [game, surfaces, games, project, full, reach, per, files @ ..] = arguments.as_slice()
    else {
        return Err("census <game> <surfaces> <games file> <project> <full> <reach> <points a square metre> <a bake's files>...".into());
    };
    let [full, reach, per] = [full.parse()?, reach.parse()?, per.parse::<f32>()?];
    let mut resources = Resources::of_game(Path::new(game))?.with_surfaces(Path::new(surfaces));
    let scene = Scene::load(&mut resources, project)?;
    let bakes = files
        .iter()
        .map(|files| Model::load(Path::new(files), project))
        .collect::<Result<Vec<_>, _>>()?;
    let around = Reach {
        margin: 8.0,
        below: 12.0,
        above: 30.0,
    };
    let volume = Box3::of_scene(&scene, around).ok_or("the project places no solid model")?;
    let eyes = Eyes::of(&scene.faces, &scene.holes, &scene.spawns, &volume);
    let way = Way {
        directions: hemisphere(1024),
        over: 0.02,
        full,
        reach,
        eyes: seeking(&hemisphere(1024), &[]),
        about: Vec::new(),
        bounces: 2,
        lamps: 0,
        contact: 0.0,
    };
    let games = Games::new(PathBuf::from(games));
    let card = Card::open(Box::new(move || games.pace()))?;
    let traced = Traced::new(
        &card,
        &scene.faces,
        &scene.gives,
        &scene.holes,
        &[],
        &eyes,
        &Shine::none(),
        &[way],
        THREADS,
    )?;
    let placed: Vec<&Placed> = (scene.placed.iter())
        .filter(|placed| placed.lod == 0 && placed.occludes)
        .collect();
    let rows = parallel(THREADS, placed.len(), |index| {
        let placed = placed[index];
        let places = places(&scene, placed, 77 + index as u32, per);
        let point = |place: &Place| Point {
            at: place.at + place.normal * 0.002,
            skip: 0.0,
            normal: place.normal,
            way: 0,
            face: place.normal,
            model: 0,
        };
        let points: Vec<Point> = places.iter().map(point).collect();
        let (seen, views) = (traced.seen(&points), traced.look(&points));
        let mut rows = Vec::new();
        for ((place, seen), view) in places.iter().zip(seen).zip(views) {
            let read: Option<Vec<f32>> = bakes
                .iter()
                .map(|bake| {
                    let record = bake.record(placed.visual, 0, placed.place, place.triangle);
                    let read = bake.read(record, place.back, place.at);
                    read.map(|read| read.received)
                })
                .collect();
            if let Some(read) = read.filter(|_| seen) {
                rows.push((view.light, read));
            }
        }
        rows
    })
    .concat();
    println!("{project}: {} points", rows.len());
    for (at, bake) in files.iter().enumerate() {
        let off = || rows.iter().map(|(truth, read)| read[at] - truth);
        let share = |count: usize| 100.0 * count as f64 / rows.len() as f64;
        let mean = off().map(|off| f64::from(off.abs())).sum::<f64>() / rows.len() as f64;
        println!(
            "  {bake}: mean error {mean:.4}; darker by over 0.1 {:.3} %, 0.25 {:.3} %; lighter {:.3} %, {:.3} %",
            share(off().filter(|&off| off < -0.1).count()),
            share(off().filter(|&off| off < -0.25).count()),
            share(off().filter(|&off| off > 0.1).count()),
            share(off().filter(|&off| off > 0.25).count())
        );
    }
    Ok(())
}
