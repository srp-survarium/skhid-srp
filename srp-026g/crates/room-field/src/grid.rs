//! The field on a grid.
//!
//! The strength `u` spreads and is lost on its way: `L² ∇²u = u` in the air, 1 in the source, and nothing passes a wall.
//! On cells of side `c` that is, for each cell, the sum over the open ways to its six neighbours of `their u - its u`
//! equal to `(c/L)² u`.
//!
//! **What is a wall** is asked of the way, not of the cell: from a cell's middle to the next one's, against the map's own
//! collision faces. A cell that straddles a thin wall belongs to the side its middle is on, and as every way between the
//! two sides meets the wall, none of them is open, however thin it is. Where two pieces of a wall end a few centimetres
//! apart a way could still slip through; one with a face close by on two opposite sides counts as shut ([`SLOT`]).
//!
//! The place where a way meets the wall is kept ([`Cut`]), so that a reader between two cells knows which side it is on.

use ao_grid::field::{Door, OPEN, Source};
use mapdata::{RayTree, Vec3};

use crate::threads;

/// How far to its sides a way is looked at for a slot too narrow to be an opening, metres.
const SLOT: f32 = 0.05;
/// A strength under this is none in the file: far less than a picture shows, and it ends the box the file holds.
pub const LEAST: f32 = 0.001;

/// The cells: where they are and how many.
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    pub corner: Vec3,
    pub count: [usize; 3],
    pub side: f32,
}

impl Cells {
    /// Those whose middles are in a box, on the lattice of whole multiples of `side`.
    pub fn over(low: Vec3, high: Vec3, side: f32) -> Self {
        let from = low.to_array().map(|k| (k / side).floor());
        let to = high.to_array().map(|k| (k / side).ceil());
        Self {
            corner: Vec3::from_array(from.map(|k| k * side)),
            count: std::array::from_fn(|axis| (to[axis] - from[axis]) as usize),
            side,
        }
    }

    pub fn len(&self) -> usize {
        self.count.iter().product()
    }

    pub fn stride(&self, axis: usize) -> usize {
        [1, self.count[0], self.count[0] * self.count[1]][axis]
    }

    pub fn at(&self, index: usize) -> [usize; 3] {
        let [w, h, _] = self.count;
        [index % w, index / w % h, index / (w * h)]
    }

    pub fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.count[1] + y) * self.count[0] + x
    }

    pub fn middle(&self, cell: [usize; 3]) -> Vec3 {
        self.corner + Vec3::from_array(cell.map(|k| (k as f32 + 0.5) * self.side))
    }
}

/// Where the way to the next cell along an axis meets a wall, as the file holds it.
pub type Cut = u8;

pub fn axis(axis: usize) -> Vec3 {
    [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)][axis]
}

/// For each cell and axis, the cut of its way to the next cell.
#[derive(Clone)]
pub struct Walls {
    pub cells: Cells,
    pub cuts: Vec<[Cut; 3]>,
}

impl Walls {
    /// Of the map's faces.
    pub fn of(cells: Cells, faces: &RayTree) -> Self {
        let layer = cells.stride(2);
        let mut cuts = vec![[OPEN; 3]; cells.len()];
        threads::each_chunk(&mut cuts, layer, |z, cuts| {
            for (k, cut) in cuts.iter_mut().enumerate() {
                let middle = cells.middle([k % cells.count[0], k / cells.count[0], z]);
                *cut = std::array::from_fn(|along| cut_of(faces, middle, along, cells.side));
            }
        });
        Self { cells, cuts }
    }

    /// The same with a door shut: a way that meets its box is cut there.
    pub fn with(&self, door: &Door) -> Self {
        let mut shut = self.clone();
        // A door is thin the way one goes through it.
        let thick = |k: usize| door.high[k] - door.low[k];
        let along = (0..3).min_by(|&a, &b| thick(a).total_cmp(&thick(b))).expect("three axes");
        for (index, cuts) in shut.cuts.iter_mut().enumerate() {
            let from = self.cells.middle(self.cells.at(index)).to_array();
            let through = (0..3).filter(|&k| k != along).all(|k| (door.low[k]..=door.high[k]).contains(&from[k]));
            let middle = (0.5 * (door.low[along] + door.high[along]) - from[along]) / self.cells.side;
            if through && (0.0..1.0).contains(&middle) && cuts[along] == OPEN {
                cuts[along] = held(middle);
            }
        }
        shut
    }

    pub fn open(&self, index: usize, axis: usize) -> bool {
        self.cuts[index][axis] == OPEN
    }

    /// The cells beside one that the field passes to.
    pub fn beside(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let cell = self.cells.at(index);
        (0..3).flat_map(move |axis| {
            let stride = self.cells.stride(axis);
            let up = (cell[axis] + 1 < self.cells.count[axis] && self.open(index, axis)).then(|| index + stride);
            let down = (cell[axis] > 0 && self.open(index - stride, axis)).then(|| index - stride);
            [up, down].into_iter().flatten()
        })
    }
}

fn held(share: f32) -> Cut {
    (share * 254.0).round().clamp(0.0, 254.0) as Cut
}

/// The cut of the way from `from` over `side` metres along an axis.
fn cut_of(faces: &RayTree, from: Vec3, along: usize, side: f32) -> Cut {
    let way = axis(along);
    if let Some(near) = faces.ray_cast(from, way, side) {
        // Between the wall's two faces, as seen from either end.
        let far = faces.ray_cast(from + way * side, -way, side).map_or(near, |back| side - back);
        return held(0.5 * (near + far) / side);
    }
    let meets = |to: Vec3| faces.ray_cast(from + to * SLOT, way, side);
    for across in (0..3).filter(|&k| k != along) {
        if let (Some(a), Some(b)) = (meets(axis(across)), meets(-axis(across))) {
            return held(0.5 * (a + b) / side);
        }
    }
    OPEN
}

/// The strength in every cell's middle, 0 where the field does not come.
pub struct Strength {
    pub cells: Cells,
    pub values: Vec<f32>,
    /// How many cells it reaches, and in how many steps it was found.
    pub reached: usize,
    pub steps: usize,
}

/// Works the field out by conjugate gradients, until what is left of the equations' sides is `1e-9` of what it was.
pub fn solve(walls: &Walls, faces: &RayTree, source: &Source, reach: f32) -> Strength {
    let cells = walls.cells;
    let middle = Vec3::from_array(source.middle);
    // The source is what its middle sees of its ball: it does not reach through a wall beside it itself.
    let own = |index: usize| {
        let at = cells.middle(cells.at(index));
        (at - middle).length() <= source.radius && faces.visible(middle, at)
    };
    const NONE: u32 = u32::MAX;
    // A number for each cell the field reaches; the source's cells have the first.
    let mut number = vec![NONE; cells.len()];
    let mut reached: Vec<usize> = (0..cells.len()).filter(|&index| own(index)).collect();
    let held = reached.len();
    assert!(held > 0, "no cell's middle is in the source");
    for (n, &index) in reached.iter().enumerate() {
        number[index] = n as u32;
    }
    let mut next = 0;
    while next < reached.len() {
        for beside in walls.beside(reached[next]) {
            if number[beside] == NONE {
                number[beside] = reached.len() as u32;
                reached.push(beside);
            }
        }
        next += 1;
    }
    let ways: Vec<[u32; 6]> = (reached.iter())
        .map(|&index| {
            let mut ways = [NONE; 6];
            for (way, beside) in ways.iter_mut().zip(walls.beside(index)) {
                *way = number[beside];
            }
            ways
        })
        .collect();
    // The way out of the box is open too, to where there is nothing left of the field.
    let out: Vec<f64> = (reached.iter())
        .map(|&index| {
            let cell = cells.at(index);
            (0..3).map(|k| f64::from(u8::from(cell[k] == 0) + u8::from(cell[k] + 1 == cells.count[k]))).sum()
        })
        .collect();
    let loss = f64::from(cells.side / reach).powi(2);
    let free = reached.len() - held;
    let apply = |of: &[f64], to: &mut [f64]| {
        threads::each_chunk(to, 1 << 14, |chunk, to| {
            for (k, to) in to.iter_mut().enumerate() {
                let n = held + (chunk << 14) + k;
                let own = of[n - held];
                let mut sum = (loss + out[n]) * own;
                for &way in ways[n].iter().take_while(|&&way| way != NONE) {
                    sum += own - (way as usize).checked_sub(held).map_or(0.0, |other| of[other]);
                }
                *to = sum;
            }
        });
    };
    let from_source = |n: usize| ways[held + n].iter().filter(|&&way| (way as usize) < held).count() as f64;
    let mut u = vec![0.0; free];
    let mut left: Vec<f64> = (0..free).map(from_source).collect();
    let mut way = left.clone();
    let mut moved = vec![0.0; free];
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    let first = dot(&left, &left);
    let (mut square, mut steps) = (first, 0);
    while square > first * 1e-18 && steps < 20_000 {
        apply(&way, &mut moved);
        let far = square / dot(&way, &moved);
        for n in 0..free {
            u[n] += far * way[n];
            left[n] -= far * moved[n];
        }
        let now = dot(&left, &left);
        for n in 0..free {
            way[n] = left[n] + now / square * way[n];
        }
        square = now;
        steps += 1;
    }
    let mut values = vec![0.0; cells.len()];
    for (n, &index) in reached.iter().enumerate() {
        values[index] = if n < held { 1.0 } else { u[n - held] as f32 };
    }
    Strength { cells, values, reached: reached.len(), steps }
}

/// The two as the file holds them: a cell's root of the strength and its three cuts.
pub struct Volume {
    pub cells: Cells,
    pub values: Vec<[u8; 4]>,
}

impl Volume {
    pub fn of(strength: &Strength, walls: &Walls) -> Self {
        let values = (strength.values.iter().zip(&walls.cuts))
            .map(|(&u, &[x, y, z])| {
                let kept = if u < LEAST { 0.0 } else { u.min(1.0) };
                [(kept.sqrt() * 255.0).round() as u8, x, y, z]
            })
            .collect();
        Self { cells: strength.cells, values }
    }

    /// The least box of cells that holds every value over 0 of both, with a cell around it.
    pub fn shared_box(a: &Volume, b: &Volume) -> ([usize; 3], [usize; 3]) {
        let (mut low, mut high) = (a.cells.count, [0; 3]);
        for (index, _) in a.values.iter().zip(&b.values).enumerate().filter(|(_, (a, b))| a[0] > 0 || b[0] > 0) {
            for (k, at) in a.cells.at(index).into_iter().enumerate() {
                low[k] = low[k].min(at.saturating_sub(1));
                high[k] = high[k].max((at + 2).min(a.cells.count[k]));
            }
        }
        (low, high)
    }

    /// The cells from `low` up to `high`.
    pub fn part(&self, low: [usize; 3], high: [usize; 3]) -> Self {
        let count = std::array::from_fn(|k| high[k] - low[k]);
        let corner = self.cells.corner + Vec3::from_array(low.map(|k| k as f32 * self.cells.side));
        let cells = Cells { corner, count, side: self.cells.side };
        let values = (0..cells.len())
            .map(|index| {
                let at = cells.at(index);
                self.values[self.cells.index(std::array::from_fn(|k| at[k] + low[k]))]
            })
            .collect();
        Self { cells, values }
    }

    /// The strength at a place, as `field.ps` reads it (`field_at`), step for step.
    pub fn read(&self, at: Vec3) -> f32 {
        let place: [f32; 3] =
            std::array::from_fn(|k| (at.axis(k) - self.cells.corner.axis(k)) / self.cells.side - 0.5);
        let low = place.map(f32::floor);
        let t: [f32; 3] = std::array::from_fn(|k| place[k] - low[k]);
        // Outside the texture a read gives 0: no strength, and a wall.
        let cell = |x: usize, y: usize, z: usize| -> [f32; 4] {
            let to = [low[0] + x as f32, low[1] + y as f32, low[2] + z as f32];
            let inside = (0..3).all(|k| to[k] >= 0.0 && to[k] < self.cells.count[k] as f32);
            if !inside {
                return [0.0; 4];
            }
            self.values[self.cells.index(to.map(|k| k as usize))].map(|byte| f32::from(byte) / 255.0)
        };
        // Along x, then y, then z: two cells with an open way between them are mixed, of two with a wall between
        // them the one on the place's side is taken; and the next axis asks the way beside the cell last taken.
        let side = |cut: f32, t: f32| if cut < 1.0 { t * (254.0 / 255.0) > cut } else { t > 0.5 };
        let mix = |cut: f32, t: f32, a: f32, b: f32| match cut < 1.0 {
            true if side(cut, t) => b,
            true => a,
            false => a + (b - a) * t,
        };
        let row = |y: usize, z: usize| {
            let (a, b) = (cell(0, y, z), cell(1, y, z));
            let near = if side(a[1], t[0]) { b } else { a };
            (mix(a[1], t[0], a[0], b[0]), near[2], near[3])
        };
        let sheet = |z: usize| {
            let (a, b) = (row(0, z), row(1, z));
            let near = if side(a.1, t[1]) { b } else { a };
            (mix(a.1, t[1], a.0, b.0), near.2)
        };
        let (a, b) = (sheet(0), sheet(1));
        let root = mix(a.1, t[2], a.0, b.0);
        root * root
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const SOURCE: Source = Source { middle: [-2.0, 1.5, 0.0], radius: 0.6 };

    /// The two triangles of the rectangle from `a` over `along` and `up`.
    fn sheet(a: Vec3, along: Vec3, up: Vec3) -> [[Vec3; 3]; 2] {
        [[a, a + along, a + along + up], [a, a + along + up, a + up]]
    }

    /// Two rooms, 4 by 3 by 4 m each, with one sheet of no thickness between them at `x = at`, and an opening in it from
    /// z = 0 `door` metres wide, 2 m high.
    pub fn rooms(at: f32, door: f32) -> RayTree {
        rooms_at(Vec3::ZERO, at, door)
    }

    /// The same with their middle elsewhere.
    pub fn rooms_at(middle: Vec3, at: f32, door: f32) -> RayTree {
        let v = Vec3::new;
        let (x, y, z) = (v(8.0, 0.0, 0.0), v(0.0, 3.0, 0.0), v(0.0, 0.0, 4.0));
        let low = v(-4.0, 0.0, -2.0);
        let mut faces = Vec::new();
        for (from, a, b) in [(low, x, z), (low + y, x, z), (low, x, y), (low + z, x, y), (low, z, y), (low + x, z, y)] {
            faces.extend(sheet(from, a, b));
        }
        faces.extend(sheet(v(at, 0.0, -2.0), v(0.0, 0.0, 2.0), y));
        faces.extend(sheet(v(at, 0.0, door), v(0.0, 0.0, 2.0 - door), y));
        faces.extend(sheet(v(at, 2.0, 0.0), v(0.0, 0.0, door), v(0.0, 1.0, 0.0)));
        RayTree::from_corners(faces.into_iter().map(|face| face.map(|corner| corner + middle)))
    }

    pub fn field(faces: &RayTree, door: Option<Door>) -> Volume {
        let walls = Walls::of(Cells::over(Vec3::new(-5.0, -1.0, -3.0), Vec3::new(5.0, 4.0, 3.0), 0.25), faces);
        let walls = door.map_or(walls.clone(), |door| walls.with(&door));
        Volume::of(&solve(&walls, faces, &SOURCE, 8.0), &walls)
    }

    /// The most of the field anywhere past `x`, right up to the sheet.
    fn past(volume: &Volume, x: f32) -> f32 {
        let places = (0..60).flat_map(|i| (0..30).flat_map(move |j| (0..40).map(move |k| (i, j, k))));
        places
            .map(|(i, j, k)| Vec3::new(x + 0.001 + 0.06 * i as f32, 0.05 + 0.097 * j as f32, -1.95 + 0.097 * k as f32))
            .map(|at| volume.read(at))
            .fold(0.0, f32::max)
    }

    #[test]
    fn nothing_shows_through_a_sheet_wherever_it_lies_in_its_cells() {
        for step in 0..9 {
            let at = 0.03 * step as f32 + 0.004;
            let volume = field(&rooms(at, 0.0), None);
            assert_eq!(past(&volume, at), 0.0, "the sheet at {at}");
            // On its own side it is there right up to the sheet.
            assert!(volume.read(Vec3::new(at - 0.002, 1.5, 0.0)) > 0.3);
        }
    }

    #[test]
    fn a_crack_is_shut_and_a_door_is_open() {
        assert_eq!(past(&field(&rooms(0.07, 0.04), None), 0.07), 0.0);
        let through = field(&rooms(0.07, 1.0), None);
        let [near, beyond, corner] =
            [Vec3::new(-0.5, 1.0, 0.5), Vec3::new(0.7, 1.0, 0.5), Vec3::new(0.3, 1.0, -1.7)].map(|at| through.read(at));
        assert!(near > beyond && beyond > corner && corner > 0.05, "{near} {beyond} {corner}");
    }

    #[test]
    fn a_shut_door_is_a_wall() {
        let door = Door { low: [0.05, -0.1, -0.1], high: [0.15, 2.1, 1.1] };
        assert_eq!(past(&field(&rooms(0.1, 1.0), Some(door)), 0.1), 0.0);
    }

    /// In a long narrow shaft the field is one along each cross-section, and falls as cosh of the way left to the shut end.
    #[test]
    fn a_shaft_s_field_is_the_equation_s() {
        let v = Vec3::new;
        let (x, y, z) = (v(12.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0));
        let faces: Vec<_> = [(Vec3::ZERO, x, z), (y, x, z), (Vec3::ZERO, x, y), (z, x, y), (Vec3::ZERO, z, y), (x, z, y)]
            .into_iter()
            .flat_map(|(from, a, b)| sheet(from, a, b))
            .collect();
        let faces = RayTree::from_corners(faces);
        let walls = Walls::of(Cells::over(v(-1.0, -1.0, -1.0), v(13.0, 2.0, 2.0), 0.25), &faces);
        let source = Source { middle: [0.5, 0.5, 0.5], radius: 0.9 };
        let volume = Volume::of(&solve(&walls, &faces, &source, 5.0), &walls);
        let at = |x: f32| volume.read(v(x, 0.5, 0.5));
        let share = |x: f32| ((12.0 - x) / 5.0).cosh() / ((12.0f32 - 3.0) / 5.0).cosh();
        for x in [4.0, 6.0, 9.0, 11.5] {
            let (found, right) = (at(x) / at(3.0), share(x));
            assert!((found / right - 1.0).abs() < 0.03, "at {x}: {found} for {right}");
        }
    }
}
