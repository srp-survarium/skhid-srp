//! Charts: where each solid surface's texels are.
//!
//! A surface's baked values live on lattices fixed in the map: along each of the three axes, the points whose
//! other two coordinates are `(index + 0.5) * spacing`. A triangle belongs to the axis its normal leans to most,
//! and its texels are the lattice points of that axis under it, each at the triangle's own height over the point.
//! Nothing is unwrapped and no model is changed: a pixel finds its texel from the triangle it shows (which chart)
//! and its place in the world (which lattice point).
//!
//! A chart is a set of a placed surface's triangles of one axis and side that touch along edges and lie over
//! distinct lattice points. The map is cut in square tiles along each axis ([`Lattice::tile`] metres), and a chart
//! holds, for each tile it reaches, the rectangle of lattice points a bilinear read anywhere on its triangles
//! there takes. A tile's lattice has the spacing of its level: the finest where players can be, twice as coarse
//! with each doubling of the distance from there ([`Lattice::level`]), so a ground that runs to the horizon costs
//! what is seen of it. Two charts of one axis and level that meet hold the same lattice points there, so the
//! values across their seam are the same by construction; a less detailed model level's charts hold the same
//! points as the detailed one's, each at its own mesh's height.
//!
//! Each tile has two rectangles: the fine one at its level's spacing, and the coarse one at four times that, for
//! the values that vary slowly.
//!
//! A model's less detailed levels are other meshes of the same surfaces. Where such a mesh lies on the detailed
//! one (the same placed model, axis, side and tile, every point it needs held by one chart of the detailed level
//! within [`SAME`] spacings of the same height), its tile has no texels of its own and reads that chart's: the
//! picture at the switch of levels is the same by construction. Elsewhere it has its own.

use std::collections::{BTreeMap, HashMap};

use crate::bvh::{Face, Sides};
use crate::math::Vec3;
use crate::scene::Placed;
use crate::threads::parallel;
use crate::volume::Box3;

/// A page's side in texels.
pub const PAGE: u32 = 4096;
/// The finest lattice's squares along a tile's side.
pub const TILE: u32 = 128;
/// How many levels there are: the coarsest lattice has `TILE >> (LEVELS - 1)` squares a tile.
pub const LEVELS: u8 = 6;
/// A tile's coarse rectangle is this many levels above its fine one.
pub const COARSE: u8 = 2;
/// A less detailed mesh within this many spacings of the detailed one's height over a point is the same surface
/// there.
pub const SAME: f32 = 2.0;

/// The lattices of leaves are this many levels coarser than a wall's at their distance. They are most of a map's
/// surface by far, and a leaf's shade changes little across it.
pub const THIN: u8 = 2;

/// The map's lattices.
#[derive(Clone, Copy, Debug)]
pub struct Lattice {
    /// The finest spacing, metres.
    pub spacing: f32,
    /// Where players can be: surfaces within `step` of it have the finest lattice.
    pub near: Box3,
    /// The distance from `near` at which the spacing first doubles, metres; it doubles again at 3, 7, 15... times
    /// that.
    pub step: f32,
}

impl Lattice {
    /// A tile's side, metres.
    pub fn tile(&self) -> f32 {
        self.spacing * TILE as f32
    }

    /// The level of a surface `distance` metres from where players can be.
    pub fn level(&self, distance: f32) -> u8 {
        let doublings = (1.0 + (distance / self.step).max(0.0)).log2().floor();
        (doublings as u8).min(LEVELS - 1)
    }

    /// A level's spacing, metres.
    pub fn spacing_of(&self, level: u8) -> f32 {
        self.spacing * f32::from(1u16 << level)
    }
}

/// What a rectangle holds at a lattice point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texel {
    /// No read of the chart takes it.
    Unused,
    /// Read from beside a triangle, with none over it.
    Border,
    /// Under the chart's triangle of this index in its surface.
    Covered(u32),
}

/// The lattice points of one spacing a chart needs in a tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    /// The lowest point, counted from the tile's first (the one before its first square's).
    pub origin: [u8; 2],
    pub size: [u8; 2],
    /// `size[0] * size[1]`, u fastest.
    pub texels: Vec<Texel>,
}

#[derive(Clone, Debug)]
pub struct Tile {
    /// The tile's index along the chart's u and v: it spans `at * tile` to `(at + 1) * tile` metres.
    pub at: [i32; 2],
    pub level: u8,
    /// The points it needs.
    pub fine: Rect,
    pub coarse: Rect,
    /// The chart and its tile (of the same placed model's detailed level) whose texels it reads; `None`: its own.
    pub from: Option<[u32; 2]>,
    /// The chart's triangles that reach the tile.
    pub triangles: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Chart {
    /// The placed surface's index.
    pub surface: u32,
    /// The axis it is seen along: 0 x, 1 y, 2 z. Its `u` is the next axis in turn, its `v` the one after.
    pub axis: u8,
    /// Whether its triangles' normals point down the axis.
    pub down: bool,
    /// The sides its triangles are drawn from: each has texels, the back's right below the front's in the pages.
    pub sides: Sides,
    /// The surface's triangles in it.
    pub triangles: Vec<u32>,
    /// By `at`, v then u.
    pub tiles: Vec<Tile>,
}

impl Chart {
    /// What a rectangle of its tiles takes in the pages: its texels for each side, one below the other.
    pub fn held(&self, rect: &Rect) -> [u32; 2] {
        let [width, height] = rect.size.map(u32::from);
        [width, self.sides.count() as u32 * height]
    }
}

/// A placed model: which of the placed surfaces are its own, and which of the charts.
#[derive(Clone, Debug)]
pub struct Model {
    /// The render visual's index in the project.
    pub visual: u32,
    pub surfaces: std::ops::Range<usize>,
    pub charts: std::ops::Range<usize>,
}

/// A model's surfaces are a run of the placed ones, its charts a run of the charts.
pub fn models(placed: &[Placed], charts: &[Chart]) -> Vec<Model> {
    let (mut surface, mut chart) = (0, 0);
    (placed.chunk_by(|a, b| a.visual == b.visual))
        .map(|own| {
            let surfaces = surface..surface + own.len();
            let run = (charts[chart..].iter())
                .take_while(|one| surfaces.contains(&(one.surface as usize)))
                .count();
            (surface, chart) = (surfaces.end, chart + run);
            Model {
                visual: own[0].visual,
                surfaces,
                charts: chart - run..chart,
            }
        })
        .collect()
}

/// A triangle seen along its axis, in metres.
struct Flat {
    /// 0..6: the axis, and whether the normal points down it.
    class: u8,
    corners: [[f32; 2]; 3],
    /// The height over `(u, v)`: `height[0] + height[1] * u + height[2] * v`.
    height: [f32; 3],
    /// The lowest and highest of its corners' heights.
    span: [f32; 2],
}

impl Flat {
    fn new(face: &Face) -> Option<Self> {
        let [a, b, c] = face.corners;
        let normal = (b - a).cross(c - a).array();
        let axis = (0..3).max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))?;
        if normal[axis] == 0.0 || !normal[axis].is_finite() {
            return None;
        }
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let corners = face
            .corners
            .map(|corner| [corner.array()[u], corner.array()[v]]);
        let heights = face.corners.map(|corner| corner.array()[axis]);
        // n · (p - a) = 0 for p = (u, v, h).
        let a = a.array();
        let (su, sv) = (-normal[u] / normal[axis], -normal[v] / normal[axis]);
        Some(Self {
            class: (axis * 2 + usize::from(normal[axis] < 0.0)) as u8,
            corners,
            height: [a[axis] - su * a[u] - sv * a[v], su, sv],
            span: [
                heights.iter().copied().fold(f32::INFINITY, f32::min),
                heights.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            ],
        })
    }

    /// Twice the signed area of (q, r, p).
    fn edge(q: [f32; 2], r: [f32; 2], p: [f32; 2]) -> f32 {
        (r[0] - q[0]) * (p[1] - q[1]) - (r[1] - q[1]) * (p[0] - q[0])
    }

    fn holds(&self, p: [f32; 2]) -> bool {
        let [a, b, c] = self.corners;
        let (e0, e1, e2) = (
            Self::edge(a, b, p),
            Self::edge(b, c, p),
            Self::edge(c, a, p),
        );
        (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0)
    }

    fn bound(&self, axis: usize) -> [f32; 2] {
        self.corners
            .iter()
            .fold([f32::INFINITY, f32::NEG_INFINITY], |[min, max], c| {
                [min.min(c[axis]), max.max(c[axis])]
            })
    }

    /// Whether it touches the rectangle from `low` to `high` (separating axes: the rectangle's two, the three
    /// edges').
    fn touches(&self, low: [f32; 2], high: [f32; 2]) -> bool {
        for axis in 0..2 {
            let [min, max] = self.bound(axis);
            if max < low[axis] || min > high[axis] {
                return false;
            }
        }
        let rectangle = [low, [high[0], low[1]], high, [low[0], high[1]]];
        let [a, b, c] = self.corners;
        for (q, r, other) in [(a, b, c), (b, c, a), (c, a, b)] {
            let side = Self::edge(q, r, other);
            // The rectangle is wholly on the side of the edge's line away from the third corner.
            if side != 0.0 && rectangle.iter().all(|&p| Self::edge(q, r, p) * side < 0.0) {
                return false;
            }
        }
        true
    }

    fn height_at(&self, p: [f32; 2]) -> f32 {
        (self.height[0] + self.height[1] * p[0] + self.height[2] * p[1])
            .clamp(self.span[0], self.span[1])
    }

    /// The lattice points of `spacing` its reads inside tile `at` take, counted from the tile's first point (the
    /// one before its first square's), with whether it covers each.
    fn points(&self, at: [i32; 2], tile: f32, spacing: f32, mut each: impl FnMut([u8; 2], bool)) {
        let squares = (tile / spacing).round() as i32;
        let low = [at[0] as f32 * tile, at[1] as f32 * tile];
        let high = [low[0] + tile, low[1] + tile];
        // The square of index q spans its two points, (q + 0.5) and (q + 1.5) spacings; a read at coordinate c is
        // in the square floor(c / spacing - 0.5). The tile's first point is `at * squares - 1`.
        let first = [at[0] * squares - 1, at[1] * squares - 1];
        let range = |axis: usize| {
            let [min, max] = self.bound(axis);
            let (min, max) = (min.max(low[axis]), max.min(high[axis]));
            let (from, to) = (
                (min / spacing - 0.5).floor() as i32,
                (max / spacing - 0.5).floor() as i32,
            );
            (from.max(first[axis]), to.min(first[axis] + squares))
        };
        let ((u0, u1), (v0, v1)) = (range(0), range(1));
        for v in v0..=v1 {
            for u in u0..=u1 {
                // The part of the square inside the tile.
                let from = [
                    ((u as f32 + 0.5) * spacing).max(low[0]),
                    ((v as f32 + 0.5) * spacing).max(low[1]),
                ];
                let to = [
                    ((u as f32 + 1.5) * spacing).min(high[0]),
                    ((v as f32 + 1.5) * spacing).min(high[1]),
                ];
                if self.touches(from, to) {
                    for point in [[u, v], [u + 1, v], [u, v + 1], [u + 1, v + 1]] {
                        let covered = self.holds([
                            (point[0] as f32 + 0.5) * spacing,
                            (point[1] as f32 + 0.5) * spacing,
                        ]);
                        each(
                            [(point[0] - first[0]) as u8, (point[1] - first[1]) as u8],
                            covered,
                        );
                    }
                }
            }
        }
    }
}

/// A point of a tile while its chart grows: the height where a triangle covers it, and that triangle; a point only
/// read from beside has none.
type Points = HashMap<[u8; 2], Option<(f32, u32)>>;

#[derive(Default)]
struct Growing {
    /// Levels added to its tiles'.
    coarser: u8,
    /// By tile: its level, its fine points, its coarse ones and the triangles that reach it.
    tiles: BTreeMap<[i32; 2], (u8, Points, Points, Vec<u32>)>,
    triangles: Vec<u32>,
}

/// Two triangles' heights over one lattice point farther apart than this are two sheets, not one surface, metres.
const SHEET: f32 = 0.002;

impl Growing {
    /// The tiles the triangle reaches.
    fn tiles_of(flat: &Flat, tile: f32, mut each: impl FnMut([i32; 2])) {
        let range = |axis: usize| {
            let [min, max] = flat.bound(axis);
            ((min / tile).floor() as i32, (max / tile).floor() as i32)
        };
        let ((u0, u1), (v0, v1)) = (range(0), range(1));
        for v in v0..=v1 {
            for u in u0..=u1 {
                let low = [u as f32 * tile, v as f32 * tile];
                if flat.touches(low, [low[0] + tile, low[1] + tile]) {
                    each([u, v]);
                }
            }
        }
    }

    /// How far the triangle's part in tile `at` is from where players can be.
    fn distance(flat: &Flat, at: [i32; 2], lattice: &Lattice) -> f32 {
        let tile = lattice.tile();
        let axis = usize::from(flat.class / 2);
        let (mut low, mut high) = ([0.0f32; 3], [0.0f32; 3]);
        let mut heights = [f32::INFINITY, f32::NEG_INFINITY];
        let mut corners = [[0.0f32; 2]; 2];
        for k in 0..2 {
            let [min, max] = flat.bound(k);
            corners[k] = [
                min.max(at[k] as f32 * tile),
                max.min((at[k] + 1) as f32 * tile),
            ];
            low[(axis + 1 + k) % 3] = corners[k][0];
            high[(axis + 1 + k) % 3] = corners[k][1];
        }
        for u in corners[0] {
            for v in corners[1] {
                let height = flat.height_at([u, v]);
                heights = [heights[0].min(height), heights[1].max(height)];
            }
        }
        (low[axis], high[axis]) = (heights[0], heights[1]);
        let (near_low, near_high) = (lattice.near.min.array(), lattice.near.max.array());
        (0..3)
            .map(|k| (near_low[k] - high[k]).max(low[k] - near_high[k]).max(0.0))
            .map(|d| d * d)
            .sum::<f32>()
            .sqrt()
    }

    /// Adds the triangle unless it lies over a point another of the chart's covers at another height.
    fn add(&mut self, index: u32, flat: &Flat, lattice: &Lattice) -> bool {
        let tile = lattice.tile();
        let mut fits = true;
        Self::tiles_of(flat, tile, |at| {
            let Some((level, fine, _, _)) = self.tiles.get(&at) else {
                return;
            };
            let spacing = lattice.spacing_of(*level);
            let first = [
                (at[0] * (TILE as i32 >> level) - 1) as f32,
                (at[1] * (TILE as i32 >> level) - 1) as f32,
            ];
            flat.points(at, tile, spacing, |point, covered| {
                if covered && let Some(Some((height, _))) = fine.get(&point) {
                    let place = [
                        (first[0] + f32::from(point[0]) + 0.5) * spacing,
                        (first[1] + f32::from(point[1]) + 0.5) * spacing,
                    ];
                    fits &= (height - flat.height_at(place)).abs() <= SHEET;
                }
            });
        });
        if !fits {
            return false;
        }
        let coarser = self.coarser;
        Self::tiles_of(flat, tile, |at| {
            let (level, fine, coarse, triangles) = self.tiles.entry(at).or_insert_with(|| {
                (
                    (lattice.level(Self::distance(flat, at, lattice)) + coarser).min(LEVELS - 1),
                    Points::new(),
                    Points::new(),
                    Vec::new(),
                )
            });
            triangles.push(index);
            for (points, level) in [(fine, *level), (coarse, *level + COARSE)] {
                let spacing = lattice.spacing_of(level);
                let first = [
                    (at[0] * (TILE as i32 >> level) - 1) as f32,
                    (at[1] * (TILE as i32 >> level) - 1) as f32,
                ];
                flat.points(at, tile, spacing, |point, covered| {
                    let held = points.entry(point).or_insert(None);
                    if covered && held.is_none() {
                        let place = [
                            (first[0] + f32::from(point[0]) + 0.5) * spacing,
                            (first[1] + f32::from(point[1]) + 0.5) * spacing,
                        ];
                        *held = Some((flat.height_at(place), index));
                    }
                });
            }
        });
        self.triangles.push(index);
        true
    }

    fn rect(points: Points) -> Rect {
        let (mut low, mut high) = ([u8::MAX; 2], [0u8; 2]);
        for point in points.keys() {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        if points.is_empty() {
            return Rect {
                origin: [0, 0],
                size: [0, 0],
                texels: Vec::new(),
            };
        }
        let size = [high[0] - low[0] + 1, high[1] - low[1] + 1];
        let mut texels = vec![Texel::Unused; usize::from(size[0]) * usize::from(size[1])];
        for (point, held) in points {
            texels[usize::from(point[1] - low[1]) * usize::from(size[0])
                + usize::from(point[0] - low[0])] = match held {
                Some((_, triangle)) => Texel::Covered(triangle),
                None => Texel::Border,
            };
        }
        Rect {
            origin: low,
            size,
            texels,
        }
    }

    fn finish(self, surface: u32, class: u8, sides: Sides) -> Chart {
        let mut tiles: Vec<Tile> = self
            .tiles
            .into_iter()
            .map(|(at, (level, fine, coarse, triangles))| Tile {
                at,
                level,
                fine: Self::rect(fine),
                coarse: Self::rect(coarse),
                from: None,
                triangles,
            })
            .filter(|tile| !tile.fine.texels.is_empty())
            .collect();
        tiles.sort_by_key(|tile| (tile.at[1], tile.at[0]));
        Chart {
            surface,
            axis: class / 2,
            down: class % 2 == 1,
            sides,
            triangles: self.triangles,
            tiles,
        }
    }
}

/// The charts of one placed surface, whose triangles are `faces` in the mesh's order. A triangle with no area has
/// none: no pixel shows it.
pub fn of_surface(surface: u32, faces: &[Face], lattice: &Lattice, coarser: u8) -> Vec<Chart> {
    let flats: Vec<Option<Flat>> = faces.iter().map(Flat::new).collect();
    // The triangles at each edge, by the corners' exact places.
    let key = |corner: Vec3| corner.array().map(f32::to_bits);
    let mut edges: HashMap<([u32; 3], [u32; 3]), Vec<u32>> = HashMap::new();
    for (index, face) in faces.iter().enumerate() {
        let [a, b, c] = face.corners.map(key);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges
                .entry(if p <= q { (p, q) } else { (q, p) })
                .or_default()
                .push(index as u32);
        }
    }
    let mut charted = vec![false; faces.len()];
    let mut charts = Vec::new();
    for seed in 0..faces.len() {
        let Some(flat) = &flats[seed] else { continue };
        if charted[seed] {
            continue;
        }
        let mut growing = Growing {
            coarser,
            ..Growing::default()
        };
        growing.add(seed as u32, flat, lattice);
        charted[seed] = true;
        let mut queue = vec![seed as u32];
        while let Some(at) = queue.pop() {
            let [a, b, c] = faces[at as usize].corners.map(key);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                for &other in &edges[&if p <= q { (p, q) } else { (q, p) }] {
                    let Some(beside) = &flats[other as usize] else {
                        continue;
                    };
                    if charted[other as usize] || beside.class != flat.class {
                        continue;
                    }
                    if growing.add(other, beside, lattice) {
                        charted[other as usize] = true;
                        queue.push(other);
                    }
                }
            }
        }
        // A surface has one material: its triangles are all drawn from the same sides.
        charts.push(growing.finish(surface, flat.class, faces[seed].sides));
    }
    charts
}

/// Where a rectangle is in the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub page: u32,
    pub at: [u32; 2],
}

/// Places the rectangles `sizes` in pages of [`PAGE`], rows of the tallest first; returns each one's place and the
/// number of pages. One higher than a page (and then a page wide) starts a page and goes on over the next.
pub fn pack(sizes: &[[u32; 2]]) -> (Vec<Place>, u32) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| {
        (
            std::cmp::Reverse(sizes[index][1]),
            std::cmp::Reverse(sizes[index][0]),
            index,
        )
    });
    let mut places = vec![
        Place {
            page: 0,
            at: [0, 0]
        };
        sizes.len()
    ];
    // The open row of each height: (page, y, the next free x). Rectangles come tallest first, so a row is filled
    // by those of its own height before a lower one opens; the last row of a height takes lower ones too.
    let mut open: Option<(u32, u32, u32, u32)> = None;
    let (mut page, mut top) = (0u32, 0u32);
    for index in order {
        let [width, height] = sizes[index];
        if width == 0 || height == 0 {
            continue;
        }
        if height > PAGE {
            if top > 0 {
                page += 1;
            }
            places[index] = Place { page, at: [0, 0] };
            page += (height - 1) / PAGE;
            top = (height - 1) % PAGE + 1;
            continue;
        }
        let row = match open {
            Some((row_page, y, row_height, x)) if row_height >= height && PAGE - x >= width => {
                (row_page, y, row_height, x)
            }
            _ => {
                if PAGE - top < height {
                    page += 1;
                    top = 0;
                }
                let row = (page, top, height, 0);
                top += height;
                row
            }
        };
        places[index] = Place {
            page: row.0,
            at: [row.3, row.1],
        };
        open = Some((row.0, row.1, row.2, row.3 + width));
    }
    (
        places,
        if sizes.iter().any(|size| size[0] > 0 && size[1] > 0) {
            page + 1
        } else {
            0
        },
    )
}

/// What a scene's charts come to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub surfaces: usize,
    pub triangles: usize,
    pub charts: usize,
    pub tiles: usize,
    /// Tiles, and their fine rectangles' texels, by level.
    pub by_level: [(usize, u64); LEVELS as usize],
    pub covered: u64,
    pub border: u64,
    /// Tiles that read another's texels, and the fine texels they would have had.
    pub shared: (usize, u64),
    /// The fine and the coarse rectangles' texels, used or not.
    pub fine: u64,
    pub coarse: u64,
    /// The entries of the charts' tile tables: the bounding rectangle of each one's tiles, when it has more than one.
    pub table: u64,
}

/// The most video memory a project's surface may take. The game is a 32-bit process with other things to hold: a map that
/// needs more is to be looked at, not shipped.
pub const MOST_MEMORY: u64 = 256 << 20;

impl Counts {
    /// The video memory the game makes for it: whole pages (the fine one's BC4; the coarse one's BC5, BC4 and BC6H) and
    /// the three tables.
    pub fn memory(&self, [fine, coarse]: [u32; 2]) -> u64 {
        let page = u64::from(PAGE) * u64::from(PAGE) / 2;
        let pages = (u64::from(fine) + 5 * u64::from(coarse)) * page;
        pages + 16 * (self.charts as u64 + self.table) + 4 * self.triangles as u64
    }
}

/// A rectangle's texel at a point of its tile, if the rectangle reaches it.
fn texel(rect: &Rect, point: [u8; 2]) -> Texel {
    let inside = (0..2).all(|axis| {
        point[axis] >= rect.origin[axis] && point[axis] - rect.origin[axis] < rect.size[axis]
    });
    if !inside {
        return Texel::Unused;
    }
    rect.texels[usize::from(point[1] - rect.origin[1]) * usize::from(rect.size[0])
        + usize::from(point[0] - rect.origin[0])]
}

/// Whether every point `needs` takes is held by `has`, and where both are under a triangle, within `within` metres
/// of the same height (`height` gives a triangle's at a point, for each side's own triangles).
fn held(needs: &Rect, has: &Rect, within: f32, height: impl Fn(bool, u32, [u8; 2]) -> f32) -> bool {
    (0..needs.size[1]).all(|v| {
        (0..needs.size[0]).all(|u| {
            let point = [needs.origin[0] + u, needs.origin[1] + v];
            match (texel(needs, point), texel(has, point)) {
                (Texel::Unused, _) => true,
                (_, Texel::Unused) => false,
                (Texel::Covered(ours), Texel::Covered(theirs)) => {
                    (height(true, ours, point) - height(false, theirs, point)).abs() <= within
                }
                _ => true,
            }
        })
    })
}

/// Every placed surface's charts, in the surfaces' order. A less detailed level's tile reads the detailed level's
/// texels where it lies on it (see the module's head).
pub fn of_scene(
    placed: &[Placed],
    faces: &[Face],
    lesser: &[Face],
    lattice: &Lattice,
    threads: usize,
) -> Vec<Chart> {
    // A placed model's surfaces are a run of the placed ones, and none of their charts names another model's.
    let mut models = Vec::new();
    let mut first = 0;
    for run in placed.chunk_by(|a, b| a.visual == b.visual) {
        models.push(first..first + run.len());
        first += run.len();
    }
    let mut charts: Vec<Chart> = Vec::new();
    for own in parallel(threads, models.len(), |at| {
        let model = models[at].clone();
        of_model(&placed[model.clone()], model.start, faces, lesser, lattice)
    }) {
        let base = charts.len() as u32;
        charts.extend(own.into_iter().map(|mut chart| {
            for tile in &mut chart.tiles {
                if let Some([other, _]) = &mut tile.from {
                    *other += base;
                }
            }
            chart
        }));
    }
    charts
}

/// The charts of one placed model, whose surfaces are `placed`, the first of them the scene's `first`; the charts
/// their tiles read are counted from its own first.
fn of_model(
    placed: &[Placed],
    first_surface: usize,
    faces: &[Face],
    lesser: &[Face],
    lattice: &Lattice,
) -> Vec<Chart> {
    let mut charts: Vec<Chart> = Vec::new();
    // The detailed level's tiles: (axis, down, at) to (chart, tile).
    let mut detailed: HashMap<(u8, bool, [i32; 2]), Vec<[u32; 2]>> = HashMap::new();
    let of = |surface: &Placed| surface.of(faces, lesser);
    for (index, surface) in placed.iter().enumerate() {
        let first = charts.len();
        charts.extend(of_surface(
            (first_surface + index) as u32,
            of(surface),
            lattice,
            if surface.thin { THIN } else { 0 },
        ));
        if surface.lod == 0 {
            for (chart_index, chart) in charts.iter().enumerate().skip(first) {
                for (tile_index, tile) in chart.tiles.iter().enumerate() {
                    detailed
                        .entry((chart.axis, chart.down, tile.at))
                        .or_default()
                        .push([chart_index as u32, tile_index as u32]);
                }
            }
            continue;
        }
        for chart_index in first..charts.len() {
            for tile_index in 0..charts[chart_index].tiles.len() {
                let chart = &charts[chart_index];
                let tile = &chart.tiles[tile_index];
                let Some(candidates) = detailed.get(&(chart.axis, chart.down, tile.at)) else {
                    continue;
                };
                let axis = usize::from(chart.axis);
                let from = candidates.iter().copied().find(|&[other, other_tile]| {
                    let theirs = &charts[other as usize];
                    let has = &theirs.tiles[other_tile as usize];
                    if has.level != tile.level || theirs.sides.count() < chart.sides.count() {
                        return false;
                    }
                    let their_faces = of(&placed[theirs.surface as usize - first_surface]);
                    let same = |level: u8, needs: &Rect, has: &Rect| {
                        let spacing = lattice.spacing_of(level);
                        let squares = (lattice.tile() / spacing).round() as i32;
                        held(needs, has, SAME * spacing, |ours, triangle, point| {
                            let face = if ours {
                                &of(surface)[triangle as usize]
                            } else {
                                &their_faces[triangle as usize]
                            };
                            let place = [0, 1].map(|k| {
                                ((tile.at[k] * squares - 1 + i32::from(point[k])) as f32 + 0.5)
                                    * spacing
                            });
                            Flat::new(face).map_or(f32::NAN, |flat| {
                                if usize::from(flat.class / 2) == axis {
                                    flat.height_at(place)
                                } else {
                                    f32::NAN
                                }
                            })
                        })
                    };
                    same(tile.level, &tile.fine, &has.fine)
                        && same(tile.level + COARSE, &tile.coarse, &has.coarse)
                });
                charts[chart_index].tiles[tile_index].from = from;
            }
        }
    }
    charts
}

pub fn count(placed: &[Placed], charts: &[Chart]) -> Counts {
    let mut counts = Counts {
        surfaces: placed.len(),
        triangles: placed.iter().map(|surface| surface.count).sum(),
        charts: charts.len(),
        ..Counts::default()
    };
    for chart in charts {
        let bound = |axis: usize| {
            let (min, max) = chart
                .tiles
                .iter()
                .fold((i32::MAX, i32::MIN), |(min, max), tile| {
                    (min.min(tile.at[axis]), max.max(tile.at[axis]))
                });
            if chart.tiles.is_empty() {
                0
            } else {
                (max - min + 1) as u64
            }
        };
        if chart.tiles.len() > 1 {
            counts.table += bound(0) * bound(1);
        }
        for tile in &chart.tiles {
            counts.tiles += 1;
            if tile.from.is_some() {
                counts.shared.0 += 1;
                counts.shared.1 += tile.fine.texels.len() as u64;
                continue;
            }
            let sides = chart.sides.count();
            counts.by_level[usize::from(tile.level)].0 += 1;
            counts.by_level[usize::from(tile.level)].1 += (sides * tile.fine.texels.len()) as u64;
            counts.fine += (sides * tile.fine.texels.len()) as u64;
            counts.coarse += (sides * tile.coarse.texels.len()) as u64;
            counts.covered += tile
                .fine
                .texels
                .iter()
                .filter(|texel| matches!(texel, Texel::Covered(_)))
                .count() as u64
                * sides as u64;
            counts.border += tile
                .fine
                .texels
                .iter()
                .filter(|&&texel| texel == Texel::Border)
                .count() as u64
                * sides as u64;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bvh::{Sides, Skin};

    fn face(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Face {
        Face {
            corners: [a, b, c].map(Vec3::from_array),
            skin: Skin::Solid,
            sides: Sides::Front,
        }
    }

    /// 0.25 m points, 32 m tiles, players within 10 m of the origin, the spacing doubling 8 m out.
    fn lattice() -> Lattice {
        Lattice {
            spacing: 0.25,
            near: Box3 {
                min: Vec3::new(-10.0, -10.0, -10.0),
                max: Vec3::new(10.0, 10.0, 10.0),
            },
            step: 8.0,
        }
    }

    /// A floor (y = 1) of 1 m by 0.5 m in two triangles, and a wall (x = 0) standing on its edge.
    fn floor_and_wall() -> Vec<Face> {
        vec![
            face([0.0, 1.0, 0.0], [0.0, 1.0, 0.5], [1.0, 1.0, 0.5]),
            face([0.0, 1.0, 0.0], [1.0, 1.0, 0.5], [1.0, 1.0, 0.0]),
            face([0.0, 1.0, 0.0], [0.0, 2.0, 0.0], [0.0, 2.0, 0.5]),
            face([0.0, 1.0, 0.0], [0.0, 2.0, 0.5], [0.0, 1.0, 0.5]),
        ]
    }

    fn covered(rect: &Rect) -> usize {
        rect.texels
            .iter()
            .filter(|texel| matches!(texel, Texel::Covered(_)))
            .count()
    }

    #[test]
    fn a_floor_and_a_wall_are_two_charts_on_the_maps_lattice() {
        let charts = of_surface(7, &floor_and_wall(), &lattice(), 0);
        assert_eq!(charts.len(), 2);
        let floor = &charts[0];
        // Seen along y: u is z (0..0.5: its points 0 and 1 of the map), v is x (0..1: points 0..3), and a ring of
        // points beside. It touches the tiles' corner at the origin: its reads in the tile from 0 take the points
        // -1.. (the tile's points 0..), and nothing of it is inside the three tiles beside.
        assert_eq!(
            (floor.surface, floor.axis, floor.triangles.clone()),
            (7, 1, vec![0, 1])
        );
        let tile = floor.tiles.iter().find(|tile| tile.at == [0, 0]).unwrap();
        assert_eq!(
            (tile.level, tile.fine.origin, tile.fine.size),
            (0, [0, 0], [4, 6])
        );
        assert_eq!(
            (
                covered(&tile.fine),
                tile.fine
                    .texels
                    .iter()
                    .filter(|&&texel| texel == Texel::Border)
                    .count()
            ),
            (8, 16)
        );
        // The coarse points are 1 m apart: one covered point, and the ring (its far edge at z = 0.5 is on a point's
        // line, so the square past it counts as touched).
        assert_eq!(
            (tile.coarse.origin, tile.coarse.size, covered(&tile.coarse)),
            ([0, 0], [3, 3], 1)
        );

        let wall = &charts[1];
        assert_eq!((wall.axis, wall.triangles.clone()), (0, vec![2, 3]));
        // Seen along x: u is y (1..2: the map's points 4..7, the tile's 5..8 after its first), v is z.
        let tile = wall.tiles.iter().find(|tile| tile.at == [0, 0]).unwrap();
        assert_eq!((tile.fine.origin, tile.fine.size), ([4, 0], [6, 4]));
    }

    #[test]
    fn a_sheet_folded_over_itself_is_two_charts() {
        // Two floors one over the other joined along an edge: the same lattice points at two heights.
        let faces = vec![
            face([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0]),
            face([0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.5, 1.0]),
        ];
        assert_eq!(of_surface(0, &faces, &lattice(), 0).len(), 2);
    }

    #[test]
    fn a_ground_that_runs_far_gets_coarser_tiles() {
        // One triangle from where players are to 400 m out.
        let faces = vec![face([0.0, 0.0, 0.0], [0.0, 0.0, 30.0], [400.0, 0.0, 0.0])];
        let charts = of_surface(0, &faces, &lattice(), 0);
        assert_eq!(charts.len(), 1);
        let level = |x: i32| {
            charts[0]
                .tiles
                .iter()
                .find(|tile| tile.at == [0, x])
                .map(|tile| tile.level)
        };
        // v is x: the tile at 0..32 m is partly where players are; the one from 384 m is 374 m away, past 31 steps.
        assert_eq!((level(0), level(1), level(12)), (Some(0), Some(1), Some(5)));
        let far = charts[0]
            .tiles
            .iter()
            .find(|tile| tile.at == [0, 12])
            .unwrap();
        // 8 m points: the tile's four squares and their ring.
        assert!(
            far.fine.size[0] <= 6 && far.fine.size[1] <= 6,
            "{:?}",
            far.fine.size
        );
        let near = charts[0]
            .tiles
            .iter()
            .find(|tile| tile.at == [0, 0])
            .unwrap();
        assert_eq!(near.fine.size, [122, 130]);
    }

    #[test]
    fn a_less_detailed_level_reads_the_detailed_ones_texels_where_it_lies_on_it() {
        let placed = |lod: u8, first: usize, count: usize| Placed {
            visual: 0,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod,
            place: 0,
            first,
            count,
            thin: false,
            occludes: true,
        };
        let faces = floor_and_wall();
        // The floor as one triangle fewer (it lies on the detailed floor), and a floor 1 m lower (it does not).
        let lesser = vec![
            face([0.0, 1.0, 0.0], [0.0, 1.0, 0.5], [1.0, 1.0, 0.5]),
            face([0.0, 0.0, 0.0], [0.0, 0.0, 0.5], [1.0, 0.0, 0.5]),
        ];
        let charts = of_scene(
            &[placed(0, 0, 4), placed(1, 0, 1), placed(2, 1, 1)],
            &faces,
            &lesser,
            &lattice(),
            2,
        );
        assert_eq!(charts.len(), 4);
        let from = |chart: usize| {
            charts[chart]
                .tiles
                .iter()
                .find(|tile| tile.at == [0, 0])
                .unwrap()
                .from
        };
        assert_eq!(
            (from(0), from(1), from(2), from(3)),
            (None, None, Some([0, 0]), None)
        );
        assert_eq!(charts[0].tiles.len(), 1);
        let counts = count(
            &[placed(0, 0, 4), placed(1, 0, 1), placed(2, 1, 1)],
            &charts,
        );
        assert_eq!(counts.shared.0, 1);
    }

    #[test]
    fn rectangles_pack_into_rows_and_pages() {
        let (places, pages) = pack(&[
            [PAGE, PAGE - 10],
            [100, 10],
            [PAGE - 100, 10],
            [5, 11],
            [0, 0],
        ]);
        assert_eq!(pages, 2);
        assert_eq!(
            places[0],
            Place {
                page: 0,
                at: [0, 0]
            }
        );
        // The 11-high one opens the second page's first row, where the wide 10-high one goes beside it; the other
        // no longer fits that row and opens the next.
        assert_eq!(
            places[3],
            Place {
                page: 1,
                at: [0, 0]
            }
        );
        assert_eq!(
            (places[2], places[1]),
            (
                Place {
                    page: 1,
                    at: [5, 0]
                },
                Place {
                    page: 1,
                    at: [0, 11]
                }
            )
        );
    }
}
