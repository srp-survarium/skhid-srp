//! The bake: how open each cell of a grid is to ambient light, from rays against the scene's faces.
//!
//! From a cell's centre, `rays` directions spread evenly over the sphere each look for the nearest face. One found
//! within `full` metres closes its direction, one at `reach` or farther leaves it open, with a smooth step between.
//! A cell on a flat surface has half its directions closed by that surface and is lit in full, so a cell's value is
//! twice its open share, at most 1: the share of the ambient light a surface at that cell receives. A wall and a
//! floor meeting leave a quarter of the directions open, 0.5.
//!
//! A cell inside a solid (most of the faces its rays meet, they meet from inside) has no meaning of its own, and the
//! texture's filter mixes it into the surface beside it: it takes the mean of the cells with a meaning around it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ao_grid::Layout;

use crate::bvh::{Bvh, Face};
use crate::math::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// A face nearer than this closes its direction in full, metres.
    pub full: f32,
    /// A face from here on leaves it open, metres.
    pub reach: f32,
    /// Directions a cell.
    pub rays: usize,
    /// Points a cell along each axis (1: its centre): a cell far larger than the reach holds the mean of the points'
    /// values, the same field a finer grid holds, averaged over the cell. The directions are shared among them.
    pub points: u32,
    /// A cell with no face within `reach` asks every `side_step`th direction this far which side of the geometry it
    /// is on, metres.
    pub side_reach: f32,
    pub side_step: usize,
    /// How many cells deep into a solid the cells outside it are spread.
    pub spread: usize,
    pub threads: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    /// Cells with no face within `reach` of their block: open, no ray cast.
    pub far: usize,
    /// Cells inside a solid.
    pub inside: usize,
    /// Of those, the ones that took their neighbours' value.
    pub spread: usize,
    /// Cells that are not fully open.
    pub shaded: usize,
}

/// A cell after its rays.
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Open(u8),
    Inside,
}

/// `count` unit vectors spread evenly over the sphere (a Fibonacci lattice).
pub fn directions(count: usize) -> Vec<Vec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|index| {
            let y = 1.0 - (2.0 * index as f64 + 1.0) / count as f64;
            let ring = (1.0 - y * y).sqrt();
            let turn = golden * index as f64;
            Vec3::new((turn.cos() * ring) as f32, y as f32, (turn.sin() * ring) as f32)
        })
        .collect()
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A point's open share doubled, at most 1; `None` inside a solid. Every `step`th direction from `first`.
fn point(bvh: &Bvh, at: Vec3, directions: &[Vec3], first: usize, step: usize, settings: &Settings) -> Option<f32> {
    let (mut closed, mut hits, mut inside, mut rays) = (0.0f32, 0usize, 0usize, 0usize);
    for &direction in directions.iter().skip(first).step_by(step) {
        rays += 1;
        if let Some(hit) = bvh.nearest(at, direction, settings.reach) {
            hits += 1;
            inside += usize::from(hit.from_inside);
            closed += 1.0 - smoothstep(settings.full, settings.reach, hit.distance);
        }
    }
    if hits == 0 {
        // Nothing within reach: open, unless it is deep in a solid, whose cells nearer the surface must not take
        // this one for the open air.
        for &direction in directions.iter().step_by(settings.side_step.max(1)) {
            if let Some(hit) = bvh.nearest(at, direction, settings.side_reach) {
                hits += 1;
                inside += usize::from(hit.from_inside);
            }
        }
        return (inside * 2 <= hits).then_some(1.0);
    }
    if inside * 2 > hits {
        return None;
    }
    Some((2.0 * (1.0 - closed / rays.max(1) as f32)).min(1.0))
}

fn cell(bvh: &Bvh, centre: Vec3, side: f32, directions: &[Vec3], settings: &Settings) -> Cell {
    let n = settings.points.max(1);
    let step = (n * n * n) as usize;
    let (mut sum, mut count) = (0.0f32, 0u32);
    for index in 0..n * n * n {
        // The centres of the cell's n x n x n parts.
        let part = |k: u32| ((k as f32 + 0.5) / n as f32 - 0.5) * side;
        let at = centre + Vec3::new(part(index % n), part(index / n % n), part(index / (n * n)));
        if let Some(open) = point(bvh, at, directions, index as usize % step, step, settings) {
            sum += open;
            count += 1;
        }
    }
    if count == 0 { Cell::Inside } else { Cell::Open((255.0 * sum / count as f32).round() as u8) }
}

/// Which blocks of cells have a face within `reach` of them: only their cells cast rays.
struct Near {
    block: u32,
    sides: [u32; 3],
    marks: Vec<bool>,
}

impl Near {
    fn new(layout: &Layout, faces: &[Face], reach: f32) -> Self {
        // Blocks of about a metre.
        let block = (1.0 / layout.cell()).ceil().max(1.0) as u32;
        let sides = layout.cells().map(|side| side.div_ceil(block));
        let mut marks = vec![false; sides.iter().map(|&side| side as usize).product()];
        let size = block as f32 * layout.cell();
        let corner = layout.corner();
        'faces: for face in faces {
            let (mut low, mut high) = ([0u32; 3], [0u32; 3]);
            for axis in 0..3 {
                let values = face.corners.map(|vertex| vertex.array()[axis]);
                let min = values.iter().copied().fold(f32::INFINITY, f32::min) - reach;
                let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max) + reach;
                let first = ((min - corner[axis]) / size).floor();
                let last = ((max - corner[axis]) / size).floor();
                if last < 0.0 || first >= sides[axis] as f32 {
                    continue 'faces;
                }
                low[axis] = first.max(0.0) as u32;
                high[axis] = (last as u32).min(sides[axis] - 1);
            }
            for z in low[2]..=high[2] {
                for y in low[1]..=high[1] {
                    let row = ((z * sides[1] + y) * sides[0]) as usize;
                    marks[row + low[0] as usize..=row + high[0] as usize].fill(true);
                }
            }
        }
        Self { block, sides, marks }
    }

    fn holds(&self, [x, y, z]: [u32; 3]) -> bool {
        let [x, y, z] = [x / self.block, y / self.block, z / self.block];
        self.marks[((z * self.sides[1] + y) * self.sides[0] + x) as usize]
    }
}

/// The grid's cells, one byte each (x fastest, then y, then z), and what was counted.
pub fn bake(bvh: &Bvh, faces: &[Face], layout: &Layout, settings: &Settings) -> (Vec<u8>, Counts) {
    // A cell's points lie up to half its diagonal from its centre.
    let near = Near::new(layout, faces, settings.reach + if settings.points > 1 { layout.cell() } else { 0.0 });
    let directions = directions(settings.rays);
    let [sx, sy, sz] = layout.cells();
    let slice = sx as usize * sy as usize;
    let mut cells = vec![Cell::Open(255); slice * sz as usize];
    let next = AtomicUsize::new(0);
    let far = AtomicUsize::new(0);
    {
        // One z layer a turn: a layer's lock is taken once, by the thread that drew its number.
        let layers: Vec<Mutex<&mut [Cell]>> = cells.chunks_mut(slice).map(Mutex::new).collect();
        std::thread::scope(|scope| {
            for _ in 0..settings.threads.max(1) {
                scope.spawn(|| {
                    loop {
                        let z = next.fetch_add(1, Ordering::Relaxed);
                        let Some(layer) = layers.get(z) else { break };
                        let mut layer = layer.lock().unwrap();
                        let mut skipped = 0;
                        for y in 0..sy {
                            for x in 0..sx {
                                let index = [x, y, z as u32];
                                if near.holds(index) {
                                    layer[(y * sx + x) as usize] = cell(bvh, Vec3::from_array(layout.centre(index)), layout.cell(), &directions, settings);
                                } else {
                                    skipped += 1;
                                }
                            }
                        }
                        far.fetch_add(skipped, Ordering::Relaxed);
                    }
                });
            }
        });
    }
    let mut counts = Counts { far: far.into_inner(), ..Counts::default() };
    counts.inside = cells.iter().filter(|&&cell| cell == Cell::Inside).count();
    // Each round, a cell inside a solid with a cell beside it (of its six) that has a value takes their mean.
    let at = |x: u32, y: u32, z: u32| (z as usize * sy as usize + y as usize) * sx as usize + x as usize;
    for _ in 0..settings.spread {
        let before = cells.clone();
        for z in 0..sz {
            for y in 0..sy {
                for x in 0..sx {
                    if before[at(x, y, z)] != Cell::Inside {
                        continue;
                    }
                    let beside = [
                        (x > 0).then(|| at(x - 1, y, z)),
                        (x + 1 < sx).then(|| at(x + 1, y, z)),
                        (y > 0).then(|| at(x, y - 1, z)),
                        (y + 1 < sy).then(|| at(x, y + 1, z)),
                        (z > 0).then(|| at(x, y, z - 1)),
                        (z + 1 < sz).then(|| at(x, y, z + 1)),
                    ];
                    let (mut sum, mut count) = (0u32, 0u32);
                    for index in beside.into_iter().flatten() {
                        if let Cell::Open(value) = before[index] {
                            sum += u32::from(value);
                            count += 1;
                        }
                    }
                    if let Some(mean) = (sum + count / 2).checked_div(count) {
                        cells[at(x, y, z)] = Cell::Open(mean as u8);
                        counts.spread += 1;
                    }
                }
            }
        }
    }
    let bytes: Vec<u8> = cells
        .iter()
        .map(|cell| match cell {
            Cell::Open(value) => *value,
            // Deeper in a solid than the spread reaches: no surface's filter reads it.
            Cell::Inside => 255,
        })
        .collect();
    counts.shaded = bytes.iter().filter(|&&value| value < 255).count();
    (bytes, counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::Skin;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
        [Face { corners: [a, b, c], skin: Skin::Solid }, Face { corners: [a, c, d], skin: Skin::Solid }]
    }

    fn settings() -> Settings {
        Settings { full: 1.0, reach: 2.0, rays: 512, points: 1, side_reach: 8.0, side_step: 8, spread: 3, threads: 2 }
    }

    /// A floor (y = 0, facing up) and a wall (x = 0, facing +x), each 40 m wide, far larger than the reach.
    fn floor_and_wall() -> Vec<Face> {
        let v = Vec3::new;
        let mut faces = Vec::new();
        // (b - a) × (c - a) = (0, 0, 40) × (40, 0, 40) = (0, 1600, 0): up.
        faces.extend(quad(v(-20.0, 0.0, -20.0), v(-20.0, 0.0, 20.0), v(20.0, 0.0, 20.0), v(20.0, 0.0, -20.0)));
        // (0, 20, 0) × (0, 20, 40) = (800, 0, 0): to +x.
        faces.extend(quad(v(0.0, 0.0, -20.0), v(0.0, 20.0, -20.0), v(0.0, 20.0, 20.0), v(0.0, 0.0, 20.0)));
        faces
    }

    #[test]
    fn a_floor_is_lit_and_its_corner_with_a_wall_is_half_shaded() {
        // 0.25 m cells over x 0..6, y 0..6, z -1..1 (the wall at x = 0, the floor at y = 0).
        let layout = Layout::new([24, 24, 8], [0.0, 0.0, -1.0], 0.25).unwrap();
        let faces = floor_and_wall();
        let (cells, counts) = bake(&Bvh::build(&faces, Vec::new()), &faces, &layout, &settings());
        let at = |x: usize, y: usize| cells[(4 * 24 + y) * 24 + x];
        // On the floor 5 m from the wall: lit in full.
        assert_eq!(at(20, 0), 255);
        // In the open, 5 m from both.
        assert_eq!(at(20, 20), 255);
        // In the corner: about half (a quarter of the directions open; the cell's centre is 12.5 cm off both).
        assert!((120..=165).contains(&at(0, 0)), "{}", at(0, 0));
        // The shade falls off along the floor away from the wall, and is gone past the reach.
        assert!(at(0, 0) < at(2, 0) && at(2, 0) < at(5, 0), "{} {} {}", at(0, 0), at(2, 0), at(5, 0));
        assert_eq!(at(9, 0), 255);
        assert_eq!(counts.inside, 0);
    }

    #[test]
    fn a_cell_inside_a_solid_takes_the_value_outside_it() {
        // The same corner, seen by a grid that also reaches 0.5 m behind the wall and under the floor.
        let layout = Layout::new([26, 26, 8], [-0.5, -0.5, -1.0], 0.25).unwrap();
        let faces = floor_and_wall();
        let (cells, counts) = bake(&Bvh::build(&faces, Vec::new()), &faces, &layout, &settings());
        let at = |x: usize, y: usize| cells[(4 * 26 + y) * 26 + x];
        assert!(counts.inside > 0);
        // Under the lit floor 5 m out: lit, as the floor's cell above it.
        assert_eq!(at(22, 1), 255);
        assert_eq!(at(22, 0), 255);
        // Behind the wall beside the corner: the corner's shade, not light.
        assert!(at(1, 2) < 200, "{}", at(1, 2));
    }

    #[test]
    fn the_directions_cover_the_sphere_evenly() {
        let directions = directions(256);
        let sum = directions.iter().fold(Vec3::default(), |sum, &d| sum + d);
        assert!(sum.dot(sum).sqrt() < 0.1, "{sum:?}");
        assert!(directions.iter().all(|d| (d.dot(*d) - 1.0).abs() < 1e-5));
        assert_eq!(directions.iter().filter(|d| d.y > 0.0).count(), 128);
    }
}
