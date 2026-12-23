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

use ao_grid::Layout;

use crate::bvh::Face;
use crate::card::Scene;
use crate::look::{Point, View, Way};
use crate::math::Vec3;
use crate::threads::parallel;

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

/// The ways the points of a grid's two volumes look, among a scene's.
pub struct Ways {
    /// Those of the points of a cell, which share the directions.
    open: Vec<u32>,
    directed: Vec<u32>,
    side: u32,
    /// The sum of each part's directions over their count, which is next to nothing.
    means: Vec<Vec3>,
}

impl Ways {
    /// Puts them among a scene's `ways`.
    pub fn new(settings: &Settings, ways: &mut Vec<Way>) -> Self {
        let mut add = |directions: Vec<Vec3>, reach: f32, sky: Option<f32>, eyes: bool| {
            ways.push(Way {
                directions,
                // A cell is on no face.
                over: -1.0,
                full: settings.full,
                reach,
                sky,
                eyes,
            });
            ways.len() as u32 - 1
        };
        let all = directions(settings.rays);
        let every = |first: usize, step: usize| -> Vec<Vec3> {
            all.iter().copied().skip(first).step_by(step).collect()
        };
        let points = settings.points.max(1).pow(3) as usize;
        let parts: Vec<Vec<Vec3>> = (0..points).map(|part| every(part, points)).collect();
        // A cell of one point is looked at for the eyes that see it; one of several is far larger than what an eye looks
        // through.
        let mut volume = |sky: Option<f32>| -> Vec<u32> {
            let part = |part: &Vec<Vec3>| add(part.clone(), settings.reach, sky, points == 1);
            parts.iter().map(part).collect()
        };
        Self {
            open: volume(None),
            directed: volume(Some(settings.sky_reach)),
            side: add(
                every(0, settings.side_step),
                settings.side_reach,
                None,
                false,
            ),
            means: parts
                .iter()
                .map(|part| {
                    let sum = part.iter().fold(Vec3::default(), |sum, &d| sum + d);
                    sum * (1.0 / part.len() as f32)
                })
                .collect(),
        }
    }
}

/// What a cell holds, before it is made bytes.
#[derive(Clone, Copy, Default)]
struct Seen {
    open: f32,
    mean: Vec3,
    sky: f32,
}

/// The received share under which a cell is closed all round. One that no eye sees either says nothing of the surfaces
/// beside it, whichever way the faces around it are wound and drawn.
const CLOSED: f32 = 0.05;

/// The cells `cells` of `layout`, whose points look `ways`; `None`: inside a solid.
fn seen(
    scene: &Scene<'_>,
    layout: &Layout,
    near: &Near,
    cells: &[[u32; 3]],
    ways: &Ways,
    parts: &[u32],
) -> Vec<Option<Seen>> {
    let side = (parts.len() as f32).cbrt().round() as u32;
    // The centres of a cell's side x side x side parts.
    let along = |k: u32| ((k as f32 + 0.5) / side as f32 - 0.5) * layout.cell();
    let point = |cell: [u32; 3], part: u32| Point {
        at: Vec3::from_array(layout.centre(cell))
            + Vec3::new(
                along(part % side),
                along(part / side % side),
                along(part / (side * side)),
            ),
        skip: 0.0,
        normal: Vec3::new(0.0, 0.0, 1.0),
        way: parts[part as usize],
        face: Vec3::default(),
        model: 0,
    };
    let points: Vec<Point> = cells
        .iter()
        .flat_map(|&cell| (0..parts.len() as u32).map(move |part| point(cell, part)))
        .collect();
    let views = scene.look(&points);
    // A point that meets nothing within reach is in the open, unless it is deep in a solid, whose cells nearer the
    // surface must not take this one for the open air.
    let of = |at: usize| cells[at / parts.len()];
    let alone: Vec<usize> = (0..points.len())
        .filter(|&at| views[at].met == 0 && near.holds(of(at)))
        .collect();
    let around: Vec<Point> = alone
        .iter()
        .map(|&at| Point {
            way: ways.side,
            ..points[at]
        })
        .collect();
    let mostly_inside = |view: &View| 2 * view.inside > view.met;
    let mut inside: Vec<bool> = views.iter().map(mostly_inside).collect();
    for (at, view) in alone.into_iter().zip(scene.look(&around)) {
        inside[at] = mostly_inside(&view);
    }
    if parts.len() == 1 {
        // By its rays, or closed all round, unless an eye sees it.
        let unsure: Vec<usize> = (0..points.len())
            .filter(|&at| views[at].eyes == 0 && (inside[at] || views[at].open < CLOSED))
            .collect();
        let asked: Vec<Point> = unsure.iter().map(|&at| points[at]).collect();
        inside.fill(false);
        for (at, seen) in unsure.into_iter().zip(scene.seen(&asked)) {
            inside[at] = !seen;
        }
    }
    (views.chunks(parts.len()).zip(inside.chunks(parts.len())))
        .map(|(views, inside)| {
            let mut sum = Seen::default();
            let mut count = 0.0;
            for ((view, inside), mean) in views.iter().zip(inside).zip(&ways.means) {
                if !inside {
                    sum.open += view.open;
                    sum.mean = sum.mean + *mean - view.blocked;
                    sum.sky += view.sky;
                    count += 1.0;
                }
            }
            (count > 0.0).then(|| Seen {
                open: sum.open / count,
                mean: sum.mean * (1.0 / count),
                sky: sum.sky / count,
            })
        })
        .collect()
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

/// Every cell of `layout`, a layer a thread's turn; `None` is a cell inside a solid.
fn cells(
    scene: &Scene<'_>,
    layout: &Layout,
    near: &Near,
    ways: &Ways,
    parts: &[u32],
    sky: bool,
    threads: usize,
) -> Vec<Option<Seen>> {
    let [sx, sy, sz] = layout.cells();
    parallel(threads, sz as usize, |z| {
        let layer: Vec<[u32; 3]> = (0..sy)
            .flat_map(|y| (0..sx).map(move |x| [x, y, z as u32]))
            .collect();
        // One with no face within reach is open, no ray cast.
        let asked = |cell: &[u32; 3]| sky || near.holds(*cell);
        let some: Vec<[u32; 3]> = layer.iter().copied().filter(asked).collect();
        let mut some = seen(scene, layout, near, &some, ways, parts).into_iter();
        let open = Seen {
            open: 1.0,
            ..Seen::default()
        };
        let value = |cell: &[u32; 3]| match asked(cell) {
            true => some.next().expect("a value a cell"),
            false => Some(open),
        };
        layer.iter().map(value).collect::<Vec<_>>()
    })
    .concat()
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
    scene: &Scene<'_>,
    faces: &[Face],
    layout: &Layout,
    directed: &Layout,
    ways: &Ways,
    settings: &Settings,
) -> Result<Baked, AllInside> {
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
    let [sx, sy, sz] = layout.cells();
    let far = (0..sz)
        .flat_map(|z| (0..sy).flat_map(move |y| (0..sx).map(move |x| [x, y, z])))
        .filter(|&index| !near.holds(index))
        .count();
    let threads = settings.threads;
    let open = cells(scene, layout, &near, ways, &ways.open, false, threads);
    let mut open: Vec<Option<[u8; 1]>> = open
        .into_iter()
        .map(|seen| seen.map(|seen| [byte(seen.open)]))
        .collect();
    let near = Near::new(directed, faces, reach(directed));
    let both = cells(scene, directed, &near, ways, &ways.directed, true, threads);
    let mut both: Vec<Option<[u8; 4]>> = both
        .into_iter()
        .map(|seen| {
            seen.map(|Seen { mean, sky, .. }| [axis(mean.x), axis(mean.y), axis(mean.z), byte(sky)])
        })
        .collect();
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
    use crate::bvh::{Sides, Skin};
    use crate::card::tests::CARD;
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

    fn baked(faces: &[Face], eyes: &Eyes, layout: &Layout) -> Baked {
        let settings = settings();
        let mut all = Vec::new();
        let ways = Ways::new(&settings, &mut all);
        let scene = Scene::new(&CARD, faces, &[], &[], eyes, &all, 1).unwrap();
        bake(
            &scene,
            faces,
            layout,
            &directed_layout(layout),
            &ways,
            &settings,
        )
        .unwrap()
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
        let baked = baked(&faces, &Eyes::nowhere(), &layout);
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
        let baked = baked(&faces, &Eyes::nowhere(), &layout);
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
        let baked = baked(&faces, &eyes, &layout);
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
        let baked = baked(&faces, &Eyes::nowhere(), &layout);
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
