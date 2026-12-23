//! `census <game> <project> <a bake's files> <another's> <points a square metre>`: points over the surface an eye can
//! see, a line each: the side, the kind of skin, what the eyes see there (-1: what the nearest face gives), the model,
//! its surface, its number, the place, the normal, the received share in either bake, the nearest face's share, the
//! part of the rays that end on a back within 1 m, the median distance, the eyes, the part that sees the point directly.
use ao_bake::{
    beam::{Rays, Stack},
    bvh::{Bvh, Sides},
    eyes::{Eyes, Looking, Views, Went},
    math::Vec3,
    reuse::parallel,
    scene::{Resources, Scene},
    verify::Model,
    volume::{Box3, Reach},
};
use std::path::{Path, PathBuf};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut res = Resources::of_game(&PathBuf::from(&a[1])).unwrap();
    let scene = Scene::load(&mut res, &a[2]).unwrap();
    let old = Model::load(Path::new(&a[3]), &a[2]).unwrap();
    let new = Model::load(Path::new(&a[4]), &a[2]).unwrap();
    let per: f32 = a[5].parse().unwrap();
    let volume = Box3::of_scene(
        &scene,
        Reach {
            margin: 8.0,
            below: 12.0,
            above: 30.0,
        },
    )
    .unwrap();
    let bvh = Bvh::build(&scene.faces, scene.maps.clone());
    let eyes = Eyes::of(&scene.faces, &scene.maps, &scene.spawns, &volume);
    let views = Views::new(&scene.faces, &bvh, &eyes, 4);
    let all = ao_bake::bake::directions(512);
    let cosine = |ds: &[Vec3], n: Vec3, f: &dyn Fn(usize) -> f32| {
        ds.iter()
            .enumerate()
            .map(|(i, d)| d.dot(n) * f(i))
            .sum::<f32>()
            / ds.iter().map(|d| d.dot(n)).sum::<f32>()
    };
    let placed: Vec<_> = scene
        .placed
        .iter()
        .filter(|p| p.lod == 0 && p.occludes)
        .collect();
    let rows = parallel(4, placed.len(), |i| {
        let p = placed[i];
        let mut out = Vec::new();
        let (mut sum, mut seed) = (0.5f32, 77u32 + i as u32);
        let mut random = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        for t in 0..p.count {
            let f = &scene.faces[p.first + t];
            let [x, y, z] = f.corners;
            let n = (y - x).cross(z - x);
            let twice = n.dot(n).sqrt();
            if twice == 0.0 {
                continue;
            }
            let n = n * (1.0 / twice);
            sum += 0.5 * twice * per;
            while sum >= 1.0 {
                sum -= 1.0;
                let (mut u, mut v) = (random(), random());
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v)
                }
                if f.skin.passes(&scene.maps, u, v) {
                    continue;
                }
                let at = x + (y - x) * u + (z - x) * v;
                for (side, n) in [("front", n), ("back", n * -1.0)]
                    .into_iter()
                    .take(if f.sides == Sides::Both { 2 } else { 1 })
                {
                    let own: Vec<Vec3> = all.iter().copied().filter(|d| d.dot(n) > 0.02).collect();
                    let o = at + n * 0.002;
                    let e = views.eyes_of(o, &own, 0.0, 64);
                    if e.is_empty() {
                        continue;
                    }
                    let direct = e
                        .iter()
                        .filter(|&&e| {
                            let d = e - o;
                            let l = d.dot(d).sqrt();
                            !bvh.any(o, d * (1.0 / l), l)
                        })
                        .count();
                    let read = |m: &Model| {
                        m.read(m.record(p.visual, 0, p.place, t as u32), side == "back", at)
                            .map_or(-1.0, |r| r.received)
                    };
                    let mut hits: Vec<(f32, bool)> = own
                        .iter()
                        .map(|&d| {
                            bvh.nearest(o, d, 2.0)
                                .map_or((2.0, false), |h| (h.distance, h.from_inside))
                        })
                        .collect();
                    let open = |d: f32| {
                        let t = (d - 1.0).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                    let plain = cosine(&own, n, &|i| open(hits[i].0));
                    let back = cosine(&own, n, &|i| f32::from(hits[i].1 && hits[i].0 < 1.0));
                    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let looking = Looking {
                        full: 1.0,
                        reach: 2.0,
                        skip: 0.0,
                        sky: None,
                    };
                    let truth = views
                        .look(
                            &[o],
                            &[false],
                            None,
                            own.len(),
                            |direction, _| Rays::one(own[direction]),
                            &looking,
                            &mut Went::NOWHERE.clone(),
                            &mut Stack::new(),
                        )
                        .remove(0)
                        .map_or(-1.0, |t| cosine(&own, n, &|i| t.towards[i].open));
                    out.push(format!("{side}\t{:?}\t{truth:.3}\t{}\t{}\t{}\t{:.3},{:.3},{:.3}\t{:.2},{:.2},{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}", std::mem::discriminant(&f.skin), p.model, p.surface, p.visual, at.x, at.y, at.z, n.x, n.y, n.z,
                    read(&old), read(&new), plain, back, hits[hits.len() / 2].0, e.len() as f32, direct as f32 / e.len() as f32));
                }
            }
        }
        out
    });
    for row in rows.into_iter().flatten() {
        println!("{row}");
    }
}
