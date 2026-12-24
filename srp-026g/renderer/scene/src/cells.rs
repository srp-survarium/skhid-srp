// SPDX-License-Identifier: GPL-3.0-or-later
//! Which lights a place of the map has: cells of the world, each with a list of all that reach into it, made once when
//! the map is loaded. A wall, a glass pane and a spark at one place find the same lights wherever the eye is.

use shaders::cells::{CellRow, GridRow, LightKind};

use crate::TooMany;
use crate::space::WorldBox;

/// The numbers and lists as they lie on the card.
#[derive(Clone, Debug, PartialEq)]
pub struct Cells {
    pub grid: GridRow,
    /// Along x, then y, then z, and at the end the one of all places outside.
    pub rows: Box<[CellRow]>,
    pub entries: Box<[u32]>,
}

/// Where a light gives any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    Ball {
        middle: [f32; 3],
        radius: f32,
    },
    Box {
        middle: [f32; 3],
        /// Of length 1 and square to one another.
        axes: [[f32; 3]; 3],
        half: [f32; 3],
    },
}

/// Of one [`LightKind`]: its row, and where it is. In the order that the cells list them in.
pub type Reaching = Vec<(u32, Volume)>;

/// In metres. A map mostly has a probe or two that light all of it, mountains included, and rooms with many in them. So
/// where cells of this side would be more than [`MOST_CELLS`], those that reach furthest have no part in where the cells
/// end: a light is listed in each cell that it touches, and past the cells in the one of all other places.
const SIDE: f64 = 4.0;
const MOST_CELLS: f64 = (1 << 20) as f64;

/// What a volume grows by, in metres. The shader finds a place's cell with 24 bits a number, and a volume's own numbers
/// have as many: on a map of 8 km that is half a millimetre each.
const ROUNDING: f64 = 1.0 / 256.0;

impl Cells {
    /// `drawn` holds all that stands on the map. Past it the cells end, for a light can reach kilometres further.
    pub fn new(
        drawn: Option<WorldBox>,
        lights: &[Reaching; LightKind::ALL.len()],
    ) -> Result<Self, TooMany> {
        let all = lights.iter().flatten();
        let bounds: Vec<_> = all.map(|(_, volume)| volume.bounds()).collect();
        let grid = Grid::over(&bounds, drawn.map(|drawn| Bounds::of(&drawn)));

        let mut hits = Vec::new();
        let kinds = LightKind::ALL.iter().zip(lights);
        let kinds = kinds.flat_map(|(kind, lights)| lights.iter().map(|light| (*kind, light)));
        for ((kind, (row, volume)), bounds) in kinds.zip(&bounds) {
            let hit = |cell| Hit {
                cell,
                kind,
                row: *row,
            };
            hits.extend(grid.touched(volume, bounds).map(hit));
            if !grid.holds(bounds) {
                hits.push(hit(grid.outside()));
            }
        }
        // It keeps the order of those in one cell.
        hits.sort_by_key(|hit| hit.cell);
        let mut rows = Vec::with_capacity(grid.outside() as usize + 1);
        let mut rest = &hits[..];
        for cell in 0..=grid.outside() {
            let (here, further) = rest.split_at(rest.partition_point(|hit| hit.cell == cell));
            rows.push(CellRow {
                first: (hits.len() - rest.len()) as u32,
                counts: counts(here)?,
            });
            rest = further;
        }
        Ok(Self {
            grid: grid.row(),
            rows: rows.into(),
            entries: hits.iter().map(|hit| hit.row).collect(),
        })
    }
}

struct Hit {
    cell: u32,
    kind: LightKind,
    row: u32,
}

fn counts(here: &[Hit]) -> Result<u32, TooMany> {
    let mut counts = [0; 4];
    for (count, kind) in counts.iter_mut().zip(LightKind::ALL) {
        let of_kind = here.iter().filter(|hit| hit.kind == kind).count();
        *count = u8::try_from(of_kind).map_err(|_| TooMany {
            what: "lights of one kind that reach into one cell",
            most: CellRow::MOST,
        })?;
    }
    Ok(u32::from_le_bytes(counts))
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    least: [f64; 3],
    most: [f64; 3],
}

impl Bounds {
    const POINT: Self = Self {
        least: [0.0; 3],
        most: [0.0; 3],
    };

    fn of(world: &WorldBox) -> Self {
        let at = |axis: usize, side: f64| {
            f64::from(world.middle[axis]) + side * f64::from(world.half[axis])
        };
        Self {
            least: std::array::from_fn(|axis| at(axis, -1.0)),
            most: std::array::from_fn(|axis| at(axis, 1.0)),
        }
    }

    fn join(self, other: Self) -> Self {
        Self {
            least: std::array::from_fn(|axis| self.least[axis].min(other.least[axis])),
            most: std::array::from_fn(|axis| self.most[axis].max(other.most[axis])),
        }
    }

    fn longest(&self) -> f64 {
        let sides = self
            .most
            .iter()
            .zip(self.least)
            .map(|(most, least)| most - least);
        sides.fold(0.0, f64::max)
    }

    /// A point where they do not meet.
    fn meet(self, other: Self) -> Self {
        let least = std::array::from_fn(|axis| self.least[axis].max(other.least[axis]));
        Self {
            least,
            most: std::array::from_fn(|axis| {
                self.most[axis].min(other.most[axis]).max(least[axis])
            }),
        }
    }
}

impl Volume {
    fn bounds(&self) -> Bounds {
        let (middle, half) = match self {
            Self::Ball { middle, radius } => (middle, [f64::from(*radius); 3]),
            Self::Box { middle, axes, half } => {
                let along = |axis: usize| {
                    let sides = axes.iter().zip(half);
                    let sides =
                        sides.map(|(to, half)| f64::from(to[axis].abs()) * f64::from(*half));
                    sides.sum::<f64>()
                };
                (middle, std::array::from_fn(along))
            }
        };
        let at = |axis: usize, side: f64| f64::from(middle[axis]) + side * (half[axis] + ROUNDING);
        Bounds {
            least: std::array::from_fn(|axis| at(axis, -1.0)),
            most: std::array::from_fn(|axis| at(axis, 1.0)),
        }
    }

    /// Whether any place of it is within `half` of `cell` along each axis of the map.
    fn touches(&self, cell: [f64; 3], half: f64) -> bool {
        match self {
            Self::Ball { middle, radius } => {
                let beside =
                    |axis: usize| ((cell[axis] - f64::from(middle[axis])).abs() - half).max(0.0);
                let square: f64 = (0..3).map(|axis| beside(axis).powi(2)).sum();
                square <= (f64::from(*radius) + ROUNDING).powi(2)
            }
            Self::Box {
                middle,
                axes,
                half: own,
            } => {
                let axes = axes.map(|axis| axis.map(f64::from));
                let own = own.map(|half| f64::from(half) + ROUNDING);
                let away = std::array::from_fn(|axis| cell[axis] - f64::from(middle[axis]));
                let of_map = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                let edges = (of_map.iter()).flat_map(|one| axes.map(|other| cross(*one, other)));
                let mut ways = of_map.into_iter().chain(axes).chain(edges);
                // Two boxes are apart if and only if they are along one of these fifteen ways.
                !ways.any(|way| {
                    let boxes: f64 = (axes.iter().zip(own))
                        .map(|(axis, half)| dot(*axis, way).abs() * half)
                        .sum();
                    let cells = way.iter().map(|part| part.abs() * half).sum::<f64>();
                    // Two edges with one direction have no way between them but one of rounding errors.
                    dot(way, way) > 1e-9 && dot(away, way).abs() > boxes + cells
                })
            }
        }
    }
}

fn dot(one: [f64; 3], other: [f64; 3]) -> f64 {
    one.iter().zip(other).map(|(one, other)| one * other).sum()
}

fn cross([a, b, c]: [f64; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

/// Its corner is at whole numbers of metres, so 24 bits have it as it is.
struct Grid {
    least: [f64; 3],
    count: [u32; 3],
}

impl Grid {
    fn over(lights: &[Bounds], drawn: Option<Bounds>) -> Self {
        let mut lights: Vec<_> = (lights.iter())
            .map(|light| drawn.map_or(*light, |drawn| light.meet(drawn)))
            .collect();
        lights.sort_by(|one, other| one.longest().total_cmp(&other.longest()));
        // Around the narrowest, the two narrowest and so on.
        let around = lights
            .into_iter()
            .scan(None, |around: &mut Option<Bounds>, light| {
                *around = Some(around.map_or(light, |around| around.join(light)));
                *around
            });
        let grids = std::iter::once(Bounds::POINT).chain(around).map(Self::of);
        let fits = grids.take_while(|(_, count)| count.iter().product::<f64>() <= MOST_CELLS);
        let (least, count) = fits.last().expect("a point has one cell");
        Self {
            least,
            count: count.map(|count| count as u32),
        }
    }

    /// The corner and the count of the cells over a box.
    fn of(within: Bounds) -> ([f64; 3], [f64; 3]) {
        let least = within.least.map(|least| (least / SIDE).floor() * SIDE);
        let count =
            std::array::from_fn(|axis| ((within.most[axis] - least[axis]) / SIDE).ceil().max(1.0));
        (least, count)
    }

    fn outside(&self) -> u32 {
        self.count.iter().product()
    }

    fn holds(&self, bounds: &Bounds) -> bool {
        (0..3).all(|axis| {
            let most = self.least[axis] + SIDE * f64::from(self.count[axis]);
            self.least[axis] <= bounds.least[axis] && bounds.most[axis] <= most
        })
    }

    /// The cells that the volume, which these bounds hold, has a place in.
    fn touched(&self, volume: &Volume, bounds: &Bounds) -> impl Iterator<Item = u32> {
        let cells = |axis: usize| {
            let at = |place: f64| ((place - self.least[axis]) / SIDE).floor();
            let first = at(bounds.least[axis]).max(0.0) as u32;
            let end = (at(bounds.most[axis]) + 1.0).clamp(0.0, f64::from(self.count[axis])) as u32;
            first..end
        };
        let ([x, y, z], [wide, high, _]) = (std::array::from_fn(cells), self.count);
        let all = z.flat_map(move |z| {
            let x = x.clone();
            (y.clone()).flat_map(move |y| x.clone().map(move |x| [x, y, z]))
        });
        all.filter(|cell| {
            let middle = |axis: usize| self.least[axis] + SIDE * (f64::from(cell[axis]) + 0.5);
            volume.touches(std::array::from_fn(middle), SIDE / 2.0)
        })
        .map(move |[x, y, z]| (z * high + y) * wide + x)
    }

    fn row(&self) -> GridRow {
        GridRow {
            least: self.least.map(|least| least as f32),
            cells_per_metre: (1.0 / SIDE) as f32,
            count: self.count,
            outside: self.outside(),
        }
    }
}
