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
//! A cell inside a solid (most of the faces its rays meet, they meet from inside, or it is closed all round, and no eye
//! sees it) has no meaning of its own, and the texture's filter mixes it into the surface beside it: it takes the mean of the cells with a meaning beside it,
//! and so on inwards until every cell has a value.

use std::collections::VecDeque;
use std::simd::cmp::{SimdPartialEq, SimdPartialOrd};
use std::simd::num::SimdFloat;
use std::simd::{Select, f32x8};

use ao_grid::Layout;

use crate::beam::{Beam, Eight, Lanes, Rays, Stack, WIDTH, Wide, eight_wide};
use crate::bvh::Face;
use crate::eyes::{CLOSED, Looking, Sight, Views, Went};
use crate::math::Vec3;
use crate::reuse::parallel;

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

/// What a point sees.
#[derive(Clone, Copy, Default)]
struct Seen {
    open: f32,
    mean: Vec3,
    sky: f32,
}

/// What eight points beside each other see along every `step`th direction from `first`;
/// `None` inside a solid. `faces`: those that may have a face within `reach`; `sky`: whether to look for it.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn points(
    wide: &Wide,
    at: &[Vec3; WIDTH],
    directions: impl Iterator<Item = Vec3> + Clone,
    every: &[Vec3],
    settings: &Settings,
    faces: Lanes,
    sky: bool,
    stack: &mut Stack,
) -> [Option<Seen>; WIDTH] {
    let (zero, one) = (f32x8::splat(0.0), f32x8::splat(1.0));
    let rays = |direction: Vec3, asked: Lanes, reach: f32| {
        [Rays {
            direction: Eight::splat(direction.array()),
            asked,
            distance: f32x8::splat(reach),
            inside: Lanes::splat(false),
        }]
    };
    let [mut open, mut hits, mut inside, mut count] = [zero; 4];
    let mut mean = Eight::default();
    let (mut up, mut clear) = (0usize, zero);
    let near = Beam::new(wide, at, settings.reach, None);
    let far = sky.then(|| Beam::new(wide, at, settings.sky_reach, None));
    let (full, reach) = (f32x8::splat(settings.full), f32x8::splat(settings.reach));
    for direction in directions {
        let mut along = rays(direction, faces, settings.reach);
        if faces.any() && !near.is_clear() {
            near.walk::<false>(&mut along, 0.0, stack);
        }
        let [met] = along;
        // No face met: the distance is the reach, whose share is 1.
        let t = ((met.distance - full) / (reach - full)).simd_clamp(zero, one);
        let share = t * t * (f32x8::splat(3.0) - f32x8::splat(2.0) * t);
        count += one;
        open += share;
        mean.x += met.direction.x * share;
        mean.y += met.direction.y * share;
        mean.z += met.direction.z * share;
        let hit = met.distance.simd_lt(reach);
        hits += hit.select(one, zero);
        inside += met.inside.select(one, zero);
        if let Some(far) = &far
            && direction.y > 0.0
        {
            up += 1;
            // What met a face within reach does not see the sky.
            let mut along = rays(direction, !hit, settings.sky_reach);
            if along[0].asked.any() && !far.is_clear() {
                far.walk::<true>(&mut along, 0.0, stack);
            }
            clear += along[0].asked.select(one, zero);
        }
    }
    let none = faces & hits.simd_eq(zero);
    if none.any() {
        // Nothing within reach: open, unless it is deep in a solid, whose cells nearer the surface must not take this
        // one for the open air.
        let around = Beam::new(wide, at, settings.side_reach, None);
        if !around.is_clear() {
            for &direction in every.iter().step_by(settings.side_step.max(1)) {
                let mut along = rays(direction, none, settings.side_reach);
                around.walk::<false>(&mut along, 0.0, stack);
                let [met] = along;
                let hit = none & met.distance.simd_lt(f32x8::splat(settings.side_reach));
                hits += hit.select(one, zero);
                inside += met.inside.select(one, zero);
            }
        }
    }
    let within = faces & (inside * f32x8::splat(2.0)).simd_gt(hits);
    core::array::from_fn(|lane| {
        if within.test(lane) {
            return None;
        }
        let mut seen = Seen {
            open: 1.0,
            ..Seen::default()
        };
        if faces.test(lane) {
            let rays = count[lane].max(1.0);
            seen.open = open[lane] / rays;
            seen.mean = Vec3::new(mean.x[lane], mean.y[lane], mean.z[lane]) * (1.0 / rays);
        }
        if sky {
            seen.sky = clear[lane] / up.max(1) as f32;
        }
        Some(seen)
    })
}

/// The means of what the `points`³ points of each of eight cells see; `None` when all of a cell's are inside a solid.
#[allow(clippy::too_many_arguments)]
fn eight_cells(
    wide: &Wide,
    centres: &[Vec3; WIDTH],
    side: f32,
    directions: &[Vec3],
    settings: &Settings,
    faces: Lanes,
    sky: bool,
    stack: &mut Stack,
) -> [Option<Seen>; WIDTH] {
    let n = settings.points.max(1);
    let step = (n * n * n) as usize;
    let mut sums = [(Seen::default(), 0u32); WIDTH];
    for index in 0..n * n * n {
        // The centres of the cell's n x n x n parts.
        let part = |k: u32| ((k as f32 + 0.5) / n as f32 - 0.5) * side;
        let off = Vec3::new(part(index % n), part(index / n % n), part(index / (n * n)));
        let at = centres.map(|centre| centre + off);
        let own = directions
            .iter()
            .copied()
            .skip(index as usize)
            .step_by(step);
        let seen = eight_wide(
            #[inline(always)]
            || points(wide, &at, own, directions, settings, faces, sky, stack),
        );
        for ((sum, count), seen) in sums.iter_mut().zip(seen) {
            if let Some(seen) = seen {
                *sum = Seen {
                    open: sum.open + seen.open,
                    mean: sum.mean + seen.mean,
                    sky: sum.sky + seen.sky,
                };
                *count += 1;
            }
        }
    }
    sums.map(|(sum, count)| {
        let share = 1.0 / count as f32;
        (count > 0).then(|| Seen {
            open: sum.open * share,
            mean: sum.mean * share,
            sky: sum.sky * share,
        })
    })
}

/// What eight cells of one point each see for the eyes that see that point, beside what [`points`] says of them
/// (`seen`), which it takes the place of where the two differ.
fn for_eyes(
    views: &Views<'_>,
    at: &[Vec3; WIDTH],
    directions: &[Vec3],
    settings: &Settings,
    sky: bool,
    seen: &mut [Option<Seen>; WIDTH],
    stack: &mut Stack,
) {
    // A cell in a solid by its rays, or closed all round, is buried unless an eye sees it.
    let wanted = seen.map(|seen| seen.is_none_or(|seen| seen.open < CLOSED));
    let sights = views.look(
        at,
        &wanted,
        None,
        directions.len(),
        #[inline(always)]
        |direction, _| Rays {
            direction: Eight::splat(directions[direction].array()),
            asked: Lanes::splat(true),
            distance: f32x8::splat(settings.reach),
            inside: Lanes::splat(false),
        },
        &Looking {
            full: settings.full,
            reach: settings.reach,
            skip: 0.0,
            sky: sky.then_some(settings.sky_reach),
        },
        &mut Went::NOWHERE.clone(),
        stack,
    );
    for ((out, sight), wanted) in seen.iter_mut().zip(sights).zip(wanted) {
        let Some(Sight { towards, .. }) = sight else {
            if wanted {
                *out = None;
            }
            continue;
        };
        let mut up = 0.0f32;
        let mut seen = Seen::default();
        for (&direction, toward) in directions.iter().zip(&towards) {
            seen.open += toward.open;
            seen.mean = seen.mean + direction * toward.open;
            seen.sky += toward.sky;
            up += f32::from(u8::from(direction.y > 0.0));
        }
        let scale = 1.0 / directions.len() as f32;
        *out = Some(Seen {
            open: seen.open * scale,
            mean: seen.mean * scale,
            sky: seen.sky / up.max(1.0),
        });
    }
}

fn byte(share: f32) -> u8 {
    (255.0 * share).round().clamp(0.0, 255.0) as u8
}

/// An axis of a mean direction, at most a quarter long.
fn axis(value: f32) -> u8 {
    (128.0 + 508.0 * value).round().clamp(0.0, 255.0) as u8
}

/// Which blocks of cells have a face within `reach` of them: only their cells cast rays.
#[derive(Clone)]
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

/// Every cell of `layout` by `value`, which is given two cells along each axis at once (x fastest; past the grid's end,
/// the last ones again), on `threads` threads; `None` is a cell inside a solid.
fn cells<const N: usize>(
    layout: &Layout,
    threads: usize,
    value: impl Fn([[u32; 3]; WIDTH], &mut Stack) -> [Option<[u8; N]>; WIDTH] + Sync,
) -> Vec<Option<[u8; N]>> {
    let [sx, sy, sz] = layout.cells();
    // A turn: two rows of two layers.
    let (rows, layers) = (sy.div_ceil(2), sz.div_ceil(2));
    let turns = parallel(threads, (rows * layers) as usize, |turn| {
        let (y, z) = (turn as u32 % rows * 2, turn as u32 / rows * 2);
        let mut stack = Stack::new();
        (0..sx.div_ceil(2))
            .map(|x| {
                let at = core::array::from_fn(|lane| {
                    let lane = lane as u32;
                    [
                        (2 * x + (lane & 1)).min(sx - 1),
                        (y + (lane >> 1 & 1)).min(sy - 1),
                        (z + (lane >> 2)).min(sz - 1),
                    ]
                });
                (at, value(at, &mut stack))
            })
            .collect::<Vec<_>>()
    });
    let mut cells = vec![None; sx as usize * sy as usize * sz as usize];
    for (at, values) in turns.into_iter().flatten() {
        for ([x, y, z], value) in at.into_iter().zip(values) {
            cells[((z * sy + y) * sx + x) as usize] = value;
        }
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

/// A grid's two volumes over `layout` and `directed`, and what was counted. The cells of one point are looked at for the
/// eyes that see them; a cell of several is far larger than what an eye looks through.
pub fn bake(
    views: &Views<'_>,
    faces: &[Face],
    layout: &Layout,
    directed: &Layout,
    settings: &Settings,
) -> Result<Baked, AllInside> {
    let bvh = views.bvh();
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
    let wide = Wide::new(bvh);
    let volume = |layout: &Layout, near: &Near, sky: bool| {
        let (layout, near) = (*layout, near.clone());
        let (wide, directions) = (&wide, &directions);
        move |at: [[u32; 3]; WIDTH], stack: &mut Stack| {
            let faces = Lanes::from_array(at.map(|index| near.holds(index)));
            if !faces.any() && !sky {
                return [Some(Seen {
                    open: 1.0,
                    ..Seen::default()
                }); WIDTH];
            }
            let centres = at.map(|index| Vec3::from_array(layout.centre(index)));
            let mut seen = eight_cells(
                wide,
                &centres,
                layout.cell(),
                directions,
                settings,
                faces,
                sky,
                stack,
            );
            if settings.points <= 1 {
                for_eyes(views, &centres, directions, settings, sky, &mut seen, stack);
            }
            seen
        }
    };
    let near = Near::new(layout, faces, reach(layout));
    let [sx, sy, sz] = layout.cells();
    let far = (0..sz)
        .flat_map(|z| (0..sy).flat_map(move |y| (0..sx).map(move |x| [x, y, z])))
        .filter(|&index| !near.holds(index))
        .count();
    let seen = volume(layout, &near, false);
    let mut open = cells(layout, settings.threads, |at, stack| {
        seen(at, stack).map(|seen| seen.map(|seen| [byte(seen.open)]))
    });
    let near = Near::new(directed, faces, reach(directed));
    let seen = volume(directed, &near, true);
    let mut both = cells(directed, settings.threads, |at, stack| {
        seen(at, stack).map(|seen| {
            seen.map(|seen| {
                [
                    axis(seen.mean.x),
                    axis(seen.mean.y),
                    axis(seen.mean.z),
                    byte(seen.sky),
                ]
            })
        })
    });
    let mut counts = Counts {
        far,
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
    use crate::bvh::{Bvh, Sides, Skin};
    use crate::eyes::Eyes;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [Face; 2] {
        [
            Face {
                corners: [a, b, c],
                skin: Skin::Solid,
                sides: Sides::Front,
            },
            Face {
                corners: [a, c, d],
                skin: Skin::Solid,
                sides: Sides::Front,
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
            &Views::new(&[], &Bvh::build(&faces, Vec::new()), &Eyes::nowhere(), 1),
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
            &Views::new(&[], &Bvh::build(&faces, Vec::new()), &Eyes::nowhere(), 1),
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
    fn a_cell_shut_in_by_two_sided_faces_takes_the_value_outside_it() {
        // A box over the floor, its faces' normals inwards: no ray says that its cells are inside something.
        let v = Vec3::new;
        let corner = |x: f32, y: f32, z: f32| v(3.0 + x, 1.0 + y, z);
        let mut faces = Vec::new();
        for near in [0.0, 1.0] {
            faces.extend(quad(
                corner(near, 0.0, 0.0),
                corner(near, 1.0, 0.0),
                corner(near, 1.0, 1.0),
                corner(near, 0.0, 1.0),
            ));
            faces.extend(quad(
                corner(0.0, near, 0.0),
                corner(0.0, near, 1.0),
                corner(1.0, near, 1.0),
                corner(1.0, near, 0.0),
            ));
            faces.extend(quad(
                corner(0.0, 0.0, near),
                corner(1.0, 0.0, near),
                corner(1.0, 1.0, near),
                corner(0.0, 1.0, near),
            ));
        }
        let middle = v(3.5, 1.5, 0.5);
        for face in &mut faces {
            face.sides = Sides::Both;
            let [a, b, c] = face.corners;
            if (b - a).cross(c - a).dot(middle - a) < 0.0 {
                face.corners = [a, c, b];
            }
        }
        faces.extend(floor_and_wall());
        let volume = crate::volume::Box3 {
            min: v(-1.0, -1.0, -5.0),
            max: v(9.0, 5.0, 5.0),
        };
        let eyes = Eyes::of(&faces, &[], &[v(6.0, 0.0, 0.0)], &volume);
        let layout = Layout::new([12, 12, 12], [2.0, 0.0, -1.0], 0.25).unwrap();
        let baked = bake(
            &Views::new(&faces, &Bvh::build(&faces, Vec::new()), &eyes, 1),
            &faces,
            &layout,
            &directed_layout(&layout),
            &settings(),
        )
        .unwrap();
        let open = |x: usize| baked.open[(6 * 12 + 6) * 12 + x];
        // The four cells across the box, between those beside it.
        let beside = open(3).min(open(8));
        assert!(beside > 100, "{beside}");
        assert!(
            (4..8).all(|x| open(x) >= beside - 30),
            "{:?}",
            [4, 5, 6, 7].map(open)
        );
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
            &Views::new(&[], &Bvh::build(&faces, Vec::new()), &Eyes::nowhere(), 1),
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
