//! The keys of the bots' pre-built files as this build derives them, for `tools/checks/offline_keys.sh`: it runs this for
//! Linux and for the offline server's i686-pc-windows-msvc and wants the same lines from both (a key that moved with the
//! platform names files the other side does not have: 2026-12-17, every map's).
//!
//!   platform_keys [<map.mapdata | folder of them>...]
//!
//! Prints, for synthetic maps (thousands of placements at angles over and past the maps' range) and for each map file given:
//! the digest of the walker triangles as placed, the grid key ([`mapdata::World::map_grid_key`] of the clients' body) and the
//! sight key; then a digest of [`mapdata::math::sin_cos_portable`] over a spread of every `f32`.
use mapdata::digest::Digest;
use mapdata::{
    Body, BatterySpawner, CollisionFilter, Face, Library, MapData, Placement, Spawn, Triangle, Vec3, WalkerBehaviour, World,
};

/// xorshift64: the same numbers on every target.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// In [0, 1), from 24 bits: exact in an `f32`.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// An Euler angle as the maps write them: a third rounded to a thousandth of a radian (the maps' `0.095`), a third
    /// within pi, a third over the reductions' ranges (to 200 rad).
    fn angle(&mut self) -> f32 {
        match self.next() % 3 {
            0 => ((self.within(-std::f32::consts::PI, std::f32::consts::PI) * 1000.0) as i32) as f32 / 1000.0,
            1 => self.within(-std::f32::consts::PI, std::f32::consts::PI),
            _ => self.within(-200.0, 200.0),
        }
    }
}

/// A map of `placements` placements of two libraries (a tetrahedron, a quad), walker and bullet both, at random places and
/// angles.
fn synthetic(seed: u64, placements: usize) -> MapData {
    let mut n = Numbers(seed);
    let walker = WalkerBehaviour::default();
    let library = |name: &str, vertices: Vec<Vec3>, faces: &[[u32; 3]]| Library {
        name: name.into(),
        vertices,
        faces: faces.iter().map(|&corners| Face::unknown(corners, walker)).collect(),
        primitives: 0,
    };
    let tetra = library(
        "tetra",
        vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.5, 0.0, 0.25), Vec3::new(0.5, 0.0, 1.75), Vec3::new(0.5, 1.25, 0.5)],
        &[[0, 1, 2], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
    );
    let quad = library(
        "quad",
        vec![Vec3::new(-3.0, 0.0, -3.0), Vec3::new(3.0, 0.1, -3.0), Vec3::new(3.0, 0.0, 3.0), Vec3::new(-3.0, -0.1, 3.0)],
        &[[0, 1, 2], [0, 2, 3]],
    );
    let place = |n: &mut Numbers| Placement {
        library: (n.next() % 2) as u32,
        position: Vec3::new(n.within(-300.0, 300.0), n.within(-20.0, 60.0), n.within(-300.0, 300.0)),
        rotation: Vec3::new(n.angle(), n.angle(), n.angle()),
        // Met by the walker and the bullet ([`CollisionFilter`]).
        cgroup: CollisionFilter::WALKER.mask | CollisionFilter::BULLET.mask,
        cmask: CollisionFilter::WALKER.group | CollisionFilter::BULLET.group,
    };
    let spawn = |n: &mut Numbers, team| Spawn {
        position: Vec3::new(n.within(-250.0, 250.0), 1.0, n.within(-250.0, 250.0)),
        rotation: Vec3::new(0.0, n.angle(), 0.0),
        team,
        priority: 0,
        point_id: 0,
        layer: "default".into(),
    };
    MapData {
        project: format!("synthetic/{seed}"),
        levelmap_min: Vec3::new(-320.0, -30.0, -320.0),
        levelmap_max: Vec3::new(320.0, 80.0, 320.0),
        spawns: vec![spawn(&mut n, 0), spawn(&mut n, 1), spawn(&mut n, 1)],
        battery_spawners: vec![BatterySpawner {
            position: Vec3::new(10.0, 0.0, -10.0),
            item: Vec3::new(10.0, 0.5, -10.0),
            layer: "mode_2".into(),
        }],
        libraries: vec![tetra, quad],
        placements: (0..placements).map(|_| place(&mut n)).collect(),
        ..MapData::default()
    }
}

fn keys(name: &str, map: &MapData) {
    let walker = map.walker_triangles();
    let mut placed = Digest::new();
    for Triangle { v, .. } in &walker {
        for corner in v {
            for value in [corner.x, corner.y, corner.z] {
                placed.f32(value);
            }
        }
    }
    let body = Body::client();
    println!(
        "{name}: walker {} placed {:016x} grid {:016x} sight {:016x}",
        walker.len(),
        placed.finish(),
        World::map_grid_key(map, &walker, mapdata::CELL, body),
        map.bullet_mesh().key()
    );
}

fn main() {
    for seed in 1..=8u64 {
        keys(&format!("synthetic {seed}"), &synthetic(0x9e37_79b9_7f4a_7c15 ^ seed, 2_000));
    }
    let mut files = Vec::new();
    for arg in std::env::args().skip(1) {
        let path = std::path::PathBuf::from(arg);
        if path.is_dir() {
            let mut found: Vec<_> = std::fs::read_dir(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "mapdata"))
                .collect();
            found.sort();
            files.extend(found);
        } else {
            files.push(path);
        }
    }
    for path in files {
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let map = MapData::from_bytes(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        keys(&path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), &map);
    }
    // Every 257th f32 (all signs and exponents, NaN and infinity among them).
    let mut trig = Digest::new();
    let mut count = 0u64;
    for bits in (0..=u32::MAX).step_by(257) {
        let (s, c) = mapdata::math::sin_cos_portable(f32::from_bits(bits));
        trig.u32(s.to_bits());
        trig.u32(c.to_bits());
        count += 1;
    }
    println!("sin_cos_portable over {count} f32: {:016x}", trig.finish());
}
