//! `ao-view <game> <project> <files>[:<files>] <out folder> <divide> <name>,<eye x,y,z>,<direction x,y,z> ...`: the
//! received share an eye sees, read from one bake and from another, and the second less the first: a PGM each.
use ao_bake::{
    bvh::{Bvh, Ray},
    math::Vec3,
    scene::{Resources, Scene},
    verify::Model,
};
use std::path::{Path, PathBuf};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut res = Resources::of_game(&PathBuf::from(&a[1]))
        .unwrap()
        .with_surfaces(Path::new(&a[2]));
    let scene = Scene::load(&mut res, &a[3]).unwrap();
    let models: Vec<Model> = a[4]
        .split(':')
        .map(|f| Model::load(Path::new(f), &a[3]).unwrap())
        .collect();
    let bvh = Bvh::build(&scene.faces, scene.holes.clone());
    let mut owner = vec![u32::MAX; scene.faces.len()];
    for (i, p) in scene
        .placed
        .iter()
        .enumerate()
        .filter(|(_, p)| p.lod == 0 && p.occludes)
    {
        owner[p.first..p.first + p.count].fill(i as u32);
    }
    let divide: usize = a[6].parse().unwrap();
    let (w, h) = (2560 / divide, 1440 / divide);
    for spec in &a[6..] {
        let (name, rest) = spec.split_once(',').unwrap();
        let n: Vec<f32> = rest.split(',').map(|v| v.parse().unwrap()).collect();
        let e = Vec3::new(n[0], n[1], n[2]);
        let f = Vec3::new(n[3], n[4], n[5]);
        let f = f * (1.0 / f.dot(f).sqrt());
        let right = Vec3::new(0.0, 1.0, 0.0).cross(f);
        let right = right * (1.0 / right.dot(right).sqrt());
        let up = f.cross(right);
        let tan = 32.5f32.to_radians().tan();
        let rows = ao_bake::threads::parallel(4, h, |y| {
            let mut cr = Vec::new();
            (0..w)
                .map(|x| {
                    let (sx, sy) = (
                        (x as f32 + 0.5) / w as f32 * 2.0 - 1.0,
                        1.0 - (y as f32 + 0.5) / h as f32 * 2.0,
                    );
                    let d = f + right * (sx * tan * 16.0 / 9.0) + up * (sy * tan);
                    let d = d * (1.0 / d.dot(d).sqrt());
                    bvh.crossings(e, d, 100.0, Ray::Eye, &mut cr);
                    // The first face drawn to this eye.
                    let Some(hit) = cr.iter().find(|c| c.distance > 0.05 && c.drawn_to(e)) else {
                        return [90, 90, 90];
                    };
                    let at = e + d * hit.distance;
                    let o = owner[hit.face as usize];
                    if o == u32::MAX {
                        return [128, 128, 128];
                    }
                    let p = &scene.placed[o as usize];
                    let g = |v: f32| (255.0 * v.clamp(0.0, 1.0)).round() as u8;
                    let r = |m: &Model| {
                        m.read(
                            m.record(p.visual, p.lod, p.place, hit.face - p.first as u32),
                            d.dot(hit.normal) > 0.0,
                            at,
                        )
                        .map_or(60, |r| g(r.received))
                    };
                    let (old, new) = (r(&models[0]), r(models.last().unwrap()));
                    [
                        old,
                        new,
                        (128 + (i32::from(new) - i32::from(old)) / 2).clamp(0, 255) as u8,
                    ]
                })
                .collect::<Vec<_>>()
        });
        let mut out = format!("P5 {} {h} 255\n", 3 * w + 8).into_bytes();
        for row in &rows {
            for k in 0..3 {
                out.extend(row.iter().map(|p| p[k]));
                if k < 2 {
                    out.extend([255; 4]);
                }
            }
        }
        std::fs::write(format!("{}/{name}.pgm", a[5]), out).unwrap();
        let dark = |k: usize| {
            rows.iter().flatten().filter(|p| p[k] < 6).count() as f32 / (w * h) as f32 * 100.0
        };
        println!(
            "{name}: pixels under 0.02: before {:.2} %, after {:.2} %",
            dark(0),
            dark(1)
        );
    }
}
