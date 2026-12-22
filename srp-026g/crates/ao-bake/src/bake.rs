//! The bake: what each cell of a grid sees of the scene's faces around it, from rays.
//!
//! From a point, `rays` directions spread evenly over the sphere each look for the nearest face. One found within
//! `full` metres closes its direction, one at `reach` or farther leaves it open, with a smooth step between. A cell
//! of the open volume keeps the open share of the sphere. A cell of the directed volume keeps the mean of the
//! directions weighted by how open each is (nothing around: no direction; on a flat surface: a quarter of its
//! normal), and the share of the upper half's directions that meet no face at all up to `sky_reach`.
//!
//! With the two, a surface of normal `n` at the cell receives `open + 2 * dot(mean, n)` of an even ambient light:
//! the cosine-weighted share of the half sphere over it, for openness that varies with direction no faster than a
//! plane's. A floor or a wall alone gives 1, the two where they meet 0.5.
//!
//! A cell inside a solid (most of the faces its rays meet, they meet from inside) has no meaning of its own, and the
//! texture's filter mixes it into the surface beside it: it takes the mean of the cells with a meaning beside it,
//! and so on inwards until every cell has a value.

use std::collections::VecDeque;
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
    /// A point with no face within `reach` asks every `side_step`th direction this far which side of the geometry it
    /// is on, metres.
    pub side_reach: f32,
    pub side_step: usize,
    /// How far a direction of the upper half looks for a face before it is the sky's, metres: the scene's size.
    pub sky_reach: f32,
    pub threads: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    /// Cells of the open volume with no face within `reach` of their block: open, no ray cast.
    pub far: usize,
    /// Cells of the open volume inside a solid, which took the values beside them.
    pub inside: usize,
    /// Cells of the open volume that are not fully open.
    pub shaded: usize,
    /// Cells of the directed volume inside a solid.
    pub directed_inside: usize,
}

/// A grid's two volumes, each x fastest, then y, then z.
pub struct Baked {
    /// The open share of the sphere, 255 all of it.
    pub open: Vec<u8>,
    /// The mean open direction (`128 + 508 * v` an axis) and the sky's share.
    pub directed: Vec<[u8; 4]>,
    pub counts: Counts,
}

/// No cell of a volume is outside the solids: there is nothing to give the others a value.
#[derive(Debug)]
pub struct AllInside;

impl std::fmt::Display for AllInside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("every cell of the volume is inside a solid")
    }
}

impl std::error::Error for AllInside {}

/// `count` unit vectors spread evenly over the sphere (a Fibonacci lattice).
pub fn directions(count: usize) -> Vec<Vec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|index| {
            let y = 1.0 - (2.0 * index as f64 + 1.0) / count as f64;
            let ring = (1.0 - y * y).sqrt();
            let turn = golden * index as f64;
            Vec3::new(
                (turn.cos() * ring) as f32,
                y as f32,
                (turn.sin() * ring) as f32,
            )
        })
        .collect()
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a point sees.
#[derive(Clone, Copy, Default)]
struct Seen {
    open: f32,
    mean: Vec3,
    sky: f32,
}

/// What of a point is asked.
#[derive(Clone, Copy)]
struct Asked {
    /// Whether a face may be within `reach` of it.
    faces: bool,
    sky: bool,
}

/// What a point sees along every `step`th direction from `first`; `None` inside a solid.
fn point(
    bvh: &Bvh,
    at: Vec3,
    directions: &[Vec3],
    first: usize,
    step: usize,
    settings: &Settings,
    asked: Asked,
) -> Option<Seen> {
    let mut seen = Seen {
        open: 1.0,
        ..Seen::default()
    };
    if asked.faces {
        let (mut open, mut mean, mut hits, mut inside, mut rays) =
            (0.0f32, Vec3::default(), 0usize, 0usize, 0usize);
        for &direction in directions.iter().skip(first).step_by(step) {
            rays += 1;
            let share = match bvh.nearest(at, direction, settings.reach) {
                Some(hit) => {
                    hits += 1;
                    inside += usize::from(hit.from_inside);
                    smoothstep(settings.full, settings.reach, hit.distance)
                }
                None => 1.0,
            };
            open += share;
            mean = mean + direction * share;
        }
        if hits == 0 {
            // Nothing within reach: open, unless it is deep in a solid, whose cells nearer the surface must not
            // take this one for the open air.
            for &direction in directions.iter().step_by(settings.side_step.max(1)) {
                if let Some(hit) = bvh.nearest(at, direction, settings.side_reach) {
                    hits += 1;
                    inside += usize::from(hit.from_inside);
                }
            }
        }
        if inside * 2 > hits {
            return None;
        }
        let rays = rays.max(1) as f32;
        seen.open = open / rays;
        seen.mean = mean * (1.0 / rays);
    }
    if asked.sky {
        let (mut up, mut clear) = (0usize, 0usize);
        for &direction in directions
            .iter()
            .skip(first)
            .step_by(step)
            .filter(|direction| direction.y > 0.0)
        {
            up += 1;
            clear += usize::from(!bvh.any(at, direction, settings.sky_reach));
        }
        seen.sky = clear as f32 / up.max(1) as f32;
    }
    Some(seen)
}

/// The mean of what the cell's `points`³ points see; `None` when all are inside a solid.
fn cell(
    bvh: &Bvh,
    centre: Vec3,
    side: f32,
    directions: &[Vec3],
    settings: &Settings,
    asked: Asked,
) -> Option<Seen> {
    let n = settings.points.max(1);
    let step = (n * n * n) as usize;
    let (mut sum, mut count) = (Seen::default(), 0u32);
    for index in 0..n * n * n {
        // The centres of the cell's n x n x n parts.
        let part = |k: u32| ((k as f32 + 0.5) / n as f32 - 0.5) * side;
        let at = centre + Vec3::new(part(index % n), part(index / n % n), part(index / (n * n)));
        if let Some(seen) = point(
            bvh,
            at,
            directions,
            index as usize % step,
            step,
            settings,
            asked,
        ) {
            sum = Seen {
                open: sum.open + seen.open,
                mean: sum.mean + seen.mean,
                sky: sum.sky + seen.sky,
            };
            count += 1;
        }
    }
    let share = 1.0 / count as f32;
    (count > 0).then(|| Seen {
        open: sum.open * share,
        mean: sum.mean * share,
        sky: sum.sky * share,
    })
}

fn byte(share: f32) -> u8 {
    (255.0 * share).round().clamp(0.0, 255.0) as u8
}

/// An axis of a mean direction, at most a quarter long.
fn axis(value: f32) -> u8 {
    (128.0 + 508.0 * value).round().clamp(0.0, 255.0) as u8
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
        Self {
            block,
            sides,
            marks,
        }
    }

    fn holds(&self, [x, y, z]: [u32; 3]) -> bool {
        let [x, y, z] = [x / self.block, y / self.block, z / self.block];
        self.marks[((z * self.sides[1] + y) * self.sides[0] + x) as usize]
    }
}

/// The directed volume of a grid whose open volume is `open`: the same corner, cells twice as large.
pub fn directed_layout(open: &Layout) -> Layout {
    Layout::new(
        open.cells().map(|side| side.div_ceil(2)),
        open.corner(),
        open.cell() * 2.0,
    )
    .expect("half a layout's sides")
}

/// Every cell of `layout` by `value`, a z layer a turn on `threads` threads; `None` is a cell inside a solid.
fn cells<const N: usize>(
    layout: &Layout,
    threads: usize,
    value: impl Fn([u32; 3]) -> Option<[u8; N]> + Sync,
) -> Vec<Option<[u8; N]>> {
    let [sx, sy, sz] = layout.cells();
    let slice = sx as usize * sy as usize;
    let mut cells = vec![None; slice * sz as usize];
    let next = AtomicUsize::new(0);
    {
        // A layer's lock is taken once, by the thread that drew its number.
        let layers: Vec<Mutex<&mut [Option<[u8; N]>]>> =
            cells.chunks_mut(slice).map(Mutex::new).collect();
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| {
                    loop {
                        let z = next.fetch_add(1, Ordering::Relaxed);
                        let Some(layer) = layers.get(z) else { break };
                        let mut layer = layer.lock().unwrap();
                        for y in 0..sy {
                            for x in 0..sx {
                                layer[(y * sx + x) as usize] = value([x, y, z as u32]);
                            }
                        }
                    }
                });
            }
        });
    }
    cells
}

/// Gives every cell inside a solid the mean of the cells beside it (of its six) that have a value, those next to
/// the outside first and then inwards; returns how many there were.
fn fill<const N: usize>(
    cells: &mut [Option<[u8; N]>],
    [sx, sy, sz]: [u32; 3],
) -> Result<usize, AllInside> {
    let at =
        |x: u32, y: u32, z: u32| (z as usize * sy as usize + y as usize) * sx as usize + x as usize;
    let beside = |index: usize| {
        let (x, y, z) = (
            (index % sx as usize) as u32,
            (index / sx as usize % sy as usize) as u32,
            (index / (sx as usize * sy as usize)) as u32,
        );
        [
            (x > 0).then(|| at(x - 1, y, z)),
            (x + 1 < sx).then(|| at(x + 1, y, z)),
            (y > 0).then(|| at(x, y - 1, z)),
            (y + 1 < sy).then(|| at(x, y + 1, z)),
            (z > 0).then(|| at(x, y, z - 1)),
            (z + 1 < sz).then(|| at(x, y, z + 1)),
        ]
    };
    let inside = cells.iter().filter(|cell| cell.is_none()).count();
    if inside == cells.len() {
        return Err(AllInside);
    }
    // The cells to fill this round: inside, beside a cell with a value. A round reads the values of the rounds
    // before it only.
    let mut queued = vec![false; cells.len()];
    let mut round: VecDeque<usize> = VecDeque::new();
    for index in 0..cells.len() {
        if cells[index].is_none()
            && beside(index)
                .into_iter()
                .flatten()
                .any(|other| cells[other].is_some())
        {
            queued[index] = true;
            round.push_back(index);
        }
    }
    while !round.is_empty() {
        let values: Vec<[u8; N]> = round
            .iter()
            .map(|&index| {
                let (mut sum, mut count) = ([0u32; N], 0u32);
                for value in beside(index)
                    .into_iter()
                    .flatten()
                    .filter_map(|other| cells[other])
                {
                    for lane in 0..N {
                        sum[lane] += u32::from(value[lane]);
                    }
                    count += 1;
                }
                sum.map(|sum| ((sum + count / 2) / count) as u8)
            })
            .collect();
        let mut next = VecDeque::new();
        for (&index, value) in round.iter().zip(values) {
            cells[index] = Some(value);
        }
        for &index in &round {
            for other in beside(index).into_iter().flatten() {
                if cells[other].is_none() && !queued[other] {
                    queued[other] = true;
                    next.push_back(other);
                }
            }
        }
        round = next;
    }
    Ok(inside)
}

/// A grid's two volumes over `layout` and `directed`, and what was counted.
pub fn bake(
    bvh: &Bvh,
    faces: &[Face],
    layout: &Layout,
    directed: &Layout,
    settings: &Settings,
) -> Result<Baked, AllInside> {
    let directions = directions(settings.rays);
    // A cell's points lie up to half its diagonal from its centre.
    let reach = |layout: &Layout| {
        settings.reach
            + if settings.points > 1 {
                layout.cell()
            } else {
                0.0
            }
    };
    let near = Near::new(layout, faces, reach(layout));
    let far = AtomicUsize::new(0);
    let mut open = cells(layout, settings.threads, |index| {
        if !near.holds(index) {
            far.fetch_add(1, Ordering::Relaxed);
            return Some([255]);
        }
        let asked = Asked {
            faces: true,
            sky: false,
        };
        cell(
            bvh,
            Vec3::from_array(layout.centre(index)),
            layout.cell(),
            &directions,
            settings,
            asked,
        )
        .map(|seen| [byte(seen.open)])
    });
    let near = Near::new(directed, faces, reach(directed));
    let mut both = cells(directed, settings.threads, |index| {
        let asked = Asked {
            faces: near.holds(index),
            sky: true,
        };
        cell(
            bvh,
            Vec3::from_array(directed.centre(index)),
            directed.cell(),
            &directions,
            settings,
            asked,
        )
        .map(|seen| {
            [
                axis(seen.mean.x),
                axis(seen.mean.y),
                axis(seen.mean.z),
                byte(seen.sky),
            ]
        })
    });
    let mut counts = Counts {
        far: far.into_inner(),
        ..Counts::default()
    };
    counts.inside = fill(&mut open, layout.cells())?;
    counts.directed_inside = fill(&mut both, directed.cells())?;
    let open: Vec<u8> = open
        .into_iter()
        .map(|cell| cell.expect("filled")[0])
        .collect();
    counts.shaded = open.iter().filter(|&&value| value < 255).count();
    Ok(Baked {
        open,
        directed: both.into_iter().map(|cell| cell.expect("filled")).collect(),
        counts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::Skin;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
        [
            Face {
                corners: [a, b, c],
                skin: Skin::Solid,
            },
            Face {
                corners: [a, c, d],
                skin: Skin::Solid,
            },
        ]
    }

    fn settings() -> Settings {
        Settings {
            full: 1.0,
            reach: 2.0,
            rays: 512,
            points: 1,
            side_reach: 8.0,
            side_step: 8,
            sky_reach: 100.0,
            threads: 2,
        }
    }

    /// A floor (y = 0, facing up) and a wall (x = 0, facing +x), each 40 m wide, far larger than the reach.
    fn floor_and_wall() -> Vec<Face> {
        let v = Vec3::new;
        let mut faces = Vec::new();
        // (b - a) × (c - a) = (0, 0, 40) × (40, 0, 40) = (0, 1600, 0): up.
        faces.extend(quad(
            v(-20.0, 0.0, -20.0),
            v(-20.0, 0.0, 20.0),
            v(20.0, 0.0, 20.0),
            v(20.0, 0.0, -20.0),
        ));
        // (0, 20, 0) × (0, 20, 40) = (800, 0, 0): to +x.
        faces.extend(quad(
            v(0.0, 0.0, -20.0),
            v(0.0, 20.0, -20.0),
            v(0.0, 20.0, 20.0),
            v(0.0, 0.0, 20.0),
        ));
        faces
    }

    /// What a surface of `normal` receives at open cell (x, y) of layer 4 and the directed cell over it.
    fn received(baked: &Baked, sides: [usize; 2], x: usize, y: usize, normal: [f32; 3]) -> f32 {
        let open = f32::from(baked.open[(4 * sides[1] + y) * sides[0] + x]) / 255.0;
        let [dx, dy] = sides.map(|side| side.div_ceil(2));
        let mean = baked.directed[(2 * dy + y / 2) * dx + x / 2];
        open + 2.0
            * (0..3)
                .map(|lane| (f32::from(mean[lane]) - 128.0) / 508.0 * normal[lane])
                .sum::<f32>()
    }

    #[test]
    fn a_floor_is_lit_and_its_corner_with_a_wall_is_half_shaded() {
        // 0.25 m cells over x 0..6, y 0..6, z -1..1 (the wall at x = 0, the floor at y = 0).
        let layout = Layout::new([24, 24, 8], [0.0, 0.0, -1.0], 0.25).unwrap();
        let faces = floor_and_wall();
        let baked = bake(
            &Bvh::build(&faces, Vec::new()),
            &faces,
            &layout,
            &directed_layout(&layout),
            &settings(),
        )
        .unwrap();
        let open = |x: usize, y: usize| baked.open[(4 * 24 + y) * 24 + x];
        // Over the floor 5 m from the wall half the sphere is open (and a little of the lower half: the centre is
        // 12.5 cm up, so the floor is past `full` at a slant), and the floor is lit in full.
        assert!((126..=142).contains(&open(20, 0)), "{}", open(20, 0));
        let lit = received(&baked, [24, 24], 20, 0, [0.0, 1.0, 0.0]);
        assert!((0.95..=1.05).contains(&lit), "{lit}");
        // In the open, 5 m from both.
        assert_eq!(open(20, 20), 255);
        // In the corner a quarter of the sphere, and each surface gets about half (the cells' centres are off both).
        assert!((60..=85).contains(&open(0, 0)), "{}", open(0, 0));
        for normal in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]] {
            let corner = received(&baked, [24, 24], 0, 0, normal);
            assert!((0.45..=0.7).contains(&corner), "{corner}");
        }
        // The floor's shade falls off away from the wall.
        let along: Vec<f32> = [0, 2, 6]
            .map(|x| received(&baked, [24, 24], x, 0, [0.0, 1.0, 0.0]))
            .to_vec();
        assert!(along[0] < along[1] && along[1] < along[2], "{along:?}");
        assert_eq!(baked.counts.inside, 0);
        // The wall hides a part of the sky from the floor beside it, and less of it 5 m away.
        let sky = |x: usize| baked.directed[(2 * 12) * 12 + x][3];
        assert!(
            sky(0) < sky(10) && sky(10) < 255 && sky(0) > 100,
            "{} {}",
            sky(0),
            sky(10)
        );
    }

    #[test]
    fn a_cell_inside_a_solid_takes_the_value_outside_it() {
        // The same corner, seen by a grid that also reaches 0.5 m behind the wall and under the floor.
        let layout = Layout::new([26, 26, 8], [-0.5, -0.5, -1.0], 0.25).unwrap();
        let faces = floor_and_wall();
        let baked = bake(
            &Bvh::build(&faces, Vec::new()),
            &faces,
            &layout,
            &directed_layout(&layout),
            &settings(),
        )
        .unwrap();
        let open = |x: usize, y: usize| baked.open[(4 * 26 + y) * 26 + x];
        assert!(baked.counts.inside > 0 && baked.counts.directed_inside > 0);
        // Under the floor 5 m out: the floor's cell above it, each round a little rounding at most.
        assert!(open(22, 1).abs_diff(open(22, 2)) <= 1 && open(22, 0).abs_diff(open(22, 2)) <= 2);
        // Behind the wall beside the corner: the corner's shade, not the open air's.
        assert!(open(1, 2) < 110, "{}", open(1, 2));
    }

    #[test]
    fn under_a_roof_there_is_no_sky() {
        let v = Vec3::new;
        let mut faces = floor_and_wall();
        // A ceiling 3 m up, facing down.
        faces.extend(quad(
            v(-20.0, 3.0, -20.0),
            v(20.0, 3.0, -20.0),
            v(20.0, 3.0, 20.0),
            v(-20.0, 3.0, 20.0),
        ));
        let layout = Layout::new([8, 8, 8], [4.0, 0.0, -1.0], 0.25).unwrap();
        let baked = bake(
            &Bvh::build(&faces, Vec::new()),
            &faces,
            &layout,
            &directed_layout(&layout),
            &settings(),
        )
        .unwrap();
        // Only the directions under 10 degrees pass the roof's edge, 14 m away at the nearest.
        assert!(
            baked.directed.iter().all(|cell| cell[3] < 50),
            "{:?}",
            baked.directed.iter().map(|cell| cell[3]).max()
        );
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
