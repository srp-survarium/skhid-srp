//! The passes of the walk grid that had a switch until S10c steps 3 and 4, pinned: a small world that makes each of them work (its
//! build's counts say so), its grid digest fixed, and the file key of the default build fixed. A change that alters what a pass
//! builds fails here until the pin is moved, and moving the pin is the moment to raise the pass's constant (`GAP_LINKS_ALGO`,
//! `EXACT_EROSION_ALGO`, `HONEST_DROPS_ALGO`, `CLIENT_BODY_ALGO`): the stored grids are found by the file key, so a pass that
//! changes without its constant raised lets a stale file load. The default build is pinned by `grid.rs` (`PINNED_TWO_ROOMS`) too.

use mapdata::{
    Body, BuildStats, CLIENT_BODY_ALGO, EXACT_EROSION_ALGO, GAP_LINKS_ALGO, GRID_ALGO, HONEST_DROPS_ALGO, Triangle, Vec3, WalkGrid,
    WalkerBehaviour, grid_key,
};

fn quad(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> Vec<Triangle> {
    let (a, b, c, d) = (Vec3::new(x0, y, z0), Vec3::new(x1, y, z0), Vec3::new(x1, y, z1), Vec3::new(x0, y, z1));
    let walker = WalkerBehaviour::BySlope;
    vec![Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
}

/// A face across x at `x`, from z0 to z1, from y0 to y1.
fn face_x(x: f32, z0: f32, z1: f32, y0: f32, y1: f32) -> Vec<Triangle> {
    let (a, b, c, d) = (Vec3::new(x, y0, z0), Vec3::new(x, y0, z1), Vec3::new(x, y1, z1), Vec3::new(x, y1, z0));
    let walker = WalkerBehaviour::BySlope;
    vec![Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
}

/// A block from x0 to x1 (z 0 to 10), its top at `y`, standing on the ground at 0.
fn block(x0: f32, x1: f32, y: f32) -> Vec<Triangle> {
    let mut t = quad(x0, 0.0, x1, 10.0, y);
    t.extend(face_x(x0, 0.0, 10.0, 0.0, y));
    t.extend(face_x(x1, 0.0, 10.0, 0.0, y));
    t
}

/// Ground, a block 2 m high with a 1 m gap to a second, and a ramp from the second block's side back to the first: a gap jump
/// with a way back, a 3 m ledge (a drop) and a post in an opening for the exact erosion.
fn world() -> (Vec<Triangle>, [f32; 4]) {
    let mut t = quad(0.0, 0.0, 20.0, 20.0, 0.0);
    t.extend(block(2.0, 8.0, 2.0));
    t.extend(block(9.0, 14.0, 2.0));
    // A ledge in two falls, 1.5 m then 4.5 m more, for the honest drops (the second block's far side).
    t.extend(block(15.0, 16.0, 1.5));
    // A post 0.4 m wide in a 0.65 m opening of a wall across z at x 17..19.
    let wall = |z: f32, x0: f32, x1: f32| {
        let mut w = quad(x0, z, x1, z + 0.2, 3.0);
        w.extend(quad(x0, z, x1, z + 0.2, 0.0));
        w
    };
    t.extend(wall(10.0, 16.5, 18.0));
    t.extend(wall(10.0, 18.65, 20.0));
    // A box a sprint jump (1.2 m) up, with a run-up in front of it.
    t.extend(block(10.0, 11.0, 1.2).into_iter().map(|mut tr| {
        for v in &mut tr.v {
            v.z += 12.0;
        }
        tr
    }));
    (t, [0.0, 0.0, 20.0, 24.0])
}

/// The world's grid for `body`: its digest, its build's counts and its off-mesh links.
fn build(body: Body) -> (u64, BuildStats, usize) {
    let (t, area) = world();
    let (grid, stats) = WalkGrid::build_with_stats(&t, area, 0.25, body);
    (grid.digest(), stats, grid.off_links().len())
}

fn print(name: &str, value: u64) -> u64 {
    eprintln!("PIN {name} = {value}");
    value
}

/// The default build, with the passes every grid has (S10c step 3): the gap links (the walking and sprint jumps, the drops
/// walked off, the two-way filter), the exact erosion (the floors a wall comes nearer to than the radius less a quarter cell)
/// and the honest drops (a Drop kept only if the body that walks off comes down within the harmless fall). The world makes each
/// of them work. Since S10c step 4 it has the press rest and centre rules and the narrow jumps' teaching too
/// (`PRESS_REST_CENTRE_ALGO`, `JUMP_WINDOW_TAUGHT_ALGO`, in every key).
#[test]
fn the_gap_links_exact_erosion_and_honest_drops_are_pinned() {
    assert_eq!(GAP_LINKS_ALGO, 5, "raise GAP_LINKS_ALGO with the pin");
    assert_eq!(EXACT_EROSION_ALGO, 5, "raise EXACT_EROSION_ALGO with the pin");
    assert_eq!(HONEST_DROPS_ALGO, 1, "raise HONEST_DROPS_ALGO with the pin");
    let (d, stats, off) = build(Body::default());
    let d = print("default", d);
    assert!(off > 0, "the world makes gap links");
    assert!(stats.exact_eroded > 0, "the world has an opening the exact erosion takes floors of");
    assert!(stats.drops_deep > 0, "the world has a ledge in two falls the honest drops take away");
    assert_eq!(d, PIN_DEFAULT);
}

/// The clients' body (step 0.8, ground up to 55 degrees): the sprint jumps over the standing jump, the steep landings cut.
#[test]
fn the_client_body_pass_is_pinned() {
    assert_eq!(CLIENT_BODY_ALGO, 1, "raise CLIENT_BODY_ALGO with the pin");
    let d = print("client", build(Body::client()).0);
    assert_ne!(d, build(Body::default()).0, "the world differs on the clients' body");
    assert_eq!(d, PIN_CLIENT);
}

/// The file key of the default build, and the clients' body in its key.
#[test]
fn the_default_file_key_is_pinned() {
    assert_eq!(GRID_ALGO, 18);
    let (t, area) = world();
    let seeds = [Vec3::new(1.0, 0.0, 1.0)];
    let key = grid_key(&t, area, 0.25, Body::default(), &seeds);
    eprintln!("PIN key = {key}");
    assert_eq!(key, PIN_DEFAULT_KEY);
    assert_ne!(key, grid_key(&t, area, 0.25, Body::client(), &seeds));
}

const PIN_DEFAULT: u64 = 8_245_662_858_585_553_315;
const PIN_CLIENT: u64 = 9_306_013_360_525_874_290;
/// The default build's key (S10c step 4: the press rest and centre rules and the narrow jumps' teaching in every body's key;
/// GRID_ALGO 18: [tie-safe] a tie may take away, never promote, and a tied floor is taken only for a
/// fall; 17 was [tie-safe] an answer that turns on the order of a tie's contacts is the one that claims less; 16 was [content order] a box's walker faces in the order of their content; 15 a floor's
/// and a walk's room by the cell's centre, A364 C2; 14 was the up sweeps' hit
/// filter of the walk tick, 0x869D0, which the grid's controlled walks run; 13 the step for walks and walls again).
const PIN_DEFAULT_KEY: u64 = 3_637_050_412_705_616_485;
