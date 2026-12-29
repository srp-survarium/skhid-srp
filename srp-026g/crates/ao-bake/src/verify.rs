//! A model of what the game makes of a project's surface files and of how its pixel program reads them: the
//! tables and pages as patch 446 fills them (`vostok/baked_surface.rs`), and the read of `baked_ao_resolve.ps`.
//! It is the check that the three agree: the bake's texels, the files' records and the program's arithmetic. And it is what a
//! bake of the map's own light has of the finished bake it lies over (`shine.rs`, `Shade`).

use std::collections::HashMap;
use std::path::Path;

use ao_grid::surface::{self, Chart, Counts, Index, PAGE, TILE, Tile};

use crate::bc6h;
use crate::blocks::bc4_decode;
use crate::charts::COARSE;
use crate::math::Vec3;
use crate::packing;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    File(ao_grid::Error),
    Bundle(packing::Error),
    /// A block that is not the one the index says, or a record that leaves the pages.
    Block(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::File(error) => write!(f, "{error}"),
            Self::Bundle(error) => write!(f, "{error}"),
            Self::Block(visual) => write!(
                f,
                "render visual {visual}'s block is not the one the index names"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// A page's side in blocks of 4 x 4 texels.
const SIDE: u32 = PAGE / 4;

/// One kind of page: its packed blocks, row by row and page after page, and what one reads as.
struct Pages<const BLOCK: usize, const PARTS: usize> {
    blocks: Vec<[u8; BLOCK]>,
    decode: fn([u8; BLOCK]) -> [[f32; PARTS]; 16],
}

fn share(block: [u8; 8]) -> [[f32; 1]; 16] {
    bc4_decode(block).map(|value| [f32::from(value) / 255.0])
}

fn pair(block: [u8; 16]) -> [[f32; 2]; 16] {
    let [u, v] = [0, 8].map(|at| share(core::array::from_fn(|byte| block[at + byte])));
    core::array::from_fn(|texel| [u[texel][0], v[texel][0]])
}

fn colour(block: [u8; 16]) -> [[f32; 3]; 16] {
    let texels = bc6h::decode(block).expect("a block of ours");
    texels.map(|texel| texel.map(bc6h::value))
}

impl<const BLOCK: usize, const PARTS: usize> Pages<BLOCK, PARTS> {
    fn new(pages: u32, decode: fn([u8; BLOCK]) -> [[f32; PARTS]; 16]) -> Self {
        Self {
            blocks: vec![[0; BLOCK]; (pages * SIDE * SIDE) as usize],
            decode,
        }
    }

    /// Puts a packed image of `size` texels at `place`, a page's part after another, as the game does.
    fn put(&mut self, place: surface::Place, size: [u16; 2], packed: &[u8]) -> Option<()> {
        let across = usize::from(size[0] / 4);
        let pages = self.blocks.len() as u32 / (SIDE * SIDE);
        for (place, rows, before) in surface::strips(place, size, pages)? {
            let part = &packed[before as usize / 4 * across * BLOCK..];
            let part = &part[..rows as usize / 4 * across * BLOCK];
            let first = Self::at(place.page, place.at[0], place.at[1]);
            for (row, bytes) in part.chunks_exact(across * BLOCK).enumerate() {
                let to = &mut self.blocks[first + row * SIDE as usize..][..across];
                to.as_flattened_mut().copy_from_slice(bytes);
            }
        }
        Some(())
    }

    /// The block a texel is in.
    fn at(page: u32, x: u32, y: u32) -> usize {
        ((page * SIDE + y / 4) * SIDE + x / 4) as usize
    }

    /// What a block's 16 texels read as; one nothing was put in reads 0, as an empty page does.
    fn texels(&self, block: [u8; BLOCK]) -> [[f32; PARTS]; 16] {
        if block == [0; BLOCK] {
            [[0.0; PARTS]; 16]
        } else {
            (self.decode)(block)
        }
    }

    /// The texel at whole coordinates.
    fn texel(&self, page: u32, x: u32, y: u32) -> [f32; PARTS] {
        self.texels(self.blocks[Self::at(page, x, y)])[(y % 4 * 4 + x % 4) as usize]
    }

    /// A bilinear read at texel coordinates (a texel's centre at its index + 0.5), as the sampler's.
    fn sample(&self, page: u32, at: [f32; 2]) -> [f32; PARTS] {
        let (x, y) = (at[0] - 0.5, at[1] - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let texel = |dx: u32, dy: u32| {
            self.texel(
                page,
                (x0.max(0.0) as u32 + dx).min(PAGE - 1),
                (y0.max(0.0) as u32 + dy).min(PAGE - 1),
            )
        };
        let four = [texel(0, 0), texel(1, 0), texel(0, 1), texel(1, 1)];
        core::array::from_fn(|part| {
            let [a, b, c, d] = four.map(|texel| texel[part]);
            (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
        })
    }
}

/// What the game holds of a project's surface.
pub struct Model {
    /// The digest of the geometry it was baked of (`scene.rs`, `Scene::digest`).
    pub geometry: [u8; 16],
    /// How near a face closes a direction in full, and from how far on it leaves it open, metres.
    pub distances: [f32; 2],
    /// The finest lattice's.
    pub spacing: f32,
    triangles: Vec<u32>,
    /// The records of its charts and of their tiles, as its tables hold them.
    pub charts: Vec<[u32; 4]>,
    pub tiles: Vec<[u32; 4]>,
    fine: Pages<8, 1>,
    blocked: Pages<16, 2>,
    open: Pages<8, 1>,
    tint: Pages<16, 3>,
    /// The render visuals among the bake's occluders.
    occludes: Vec<bool>,
    /// A surface's window of the triangle table, by its render visual, model level and place in the level's list.
    windows: HashMap<(u32, u8, u16), (u32, u32)>,
}

/// What a pixel reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Read {
    pub received: f32,
    /// The blocked directions' parts along the chart's u and v.
    pub blocked: [f32; 2],
    /// The open share by the faces alone.
    pub open: f32,
    /// The received share's red, green and blue for a brightness of 1.
    pub tint: [f32; 3],
    /// The axis of the chart it was read from.
    pub axis: u8,
}

impl Model {
    /// Loads `project`'s index and its bundles from `out` (the folder `ao-bake --out` wrote into), as the game does.
    pub fn load(out: &Path, project: &str) -> Result<Self, Error> {
        let bytes =
            std::fs::read(out.join(format!("baked_ao/{project}.aosurf"))).map_err(Error::Io)?;
        let index = Index::parse(&bytes).map_err(Error::File)?;
        let totals = index.totals();
        let [fine, coarse] = [index.fine_pages, index.coarse_pages];
        let mut model = Self {
            geometry: index.geometry,
            distances: [index.full, index.reach],
            spacing: index.spacing,
            triangles: vec![0; totals.triangles as usize],
            charts: vec![[0; 4]; totals.charts as usize],
            tiles: vec![[0; 4]; totals.tiles as usize],
            fine: Pages::new(fine, share),
            blocked: Pages::new(coarse, pair),
            open: Pages::new(coarse, share),
            tint: Pages::new(coarse, colour),
            occludes: (0..index.visuals)
                .map(|visual| index.occludes(visual))
                .collect(),
            windows: HashMap::new(),
        };
        let mut bundles: Vec<Vec<u8>> = index
            .bundles()
            .map(|bundle| packing::read(out, &bundle.id))
            .collect::<Result<_, _>>()
            .map_err(Error::Bundle)?;
        let mut base = Counts::default();
        for entry in index.blocks() {
            let bundle = &mut bundles[entry.bundle as usize];
            index.change(&entry, bundle).map_err(Error::File)?;
            let block = surface::block_at(bundle, entry.offset).map_err(Error::File)?;
            if block.sizes.counts() != entry.counts {
                return Err(Error::Block(entry.visual));
            }
            let ([fine, coarse], place) = ([block.sizes.fine, block.sizes.coarse], entry.coarse);
            (model.fine.put(entry.fine, fine, block.fine))
                .and_then(|()| model.blocked.put(place, coarse, block.blocked))
                .and_then(|()| model.open.put(place, coarse, block.open))
                .and_then(|()| model.tint.put(place, coarse, block.tint))
                .ok_or(Error::Block(entry.visual))?;
            for (to, record) in block.triangles().enumerate() {
                model.triangles[base.triangles as usize + to] = if record == surface::BAKED {
                    record
                } else {
                    record + base.charts
                };
            }
            for (to, chart) in block.charts().enumerate() {
                model.charts[base.charts as usize + to] = chart
                    .placed(entry.fine, entry.coarse, base.tiles)
                    .ok_or(Error::Block(entry.visual))?
                    .words();
            }
            for (to, tile) in block.tiles().enumerate() {
                model.tiles[base.tiles as usize + to] = tile
                    .moved(entry.fine, entry.coarse)
                    .ok_or(Error::Block(entry.visual))?
                    .words();
            }
            let mut first = base.triangles;
            for one in block.surfaces() {
                model
                    .windows
                    .insert((entry.visual, one.lod, one.place), (first, one.triangles));
                first += one.triangles;
            }
            base = base.and(entry.counts).ok_or(Error::Block(entry.visual))?;
            index.change(&entry, bundle).map_err(Error::File)?;
        }
        Ok(model)
    }

    /// The record the G-buffer pass writes for triangle `triangle` of a drawn surface: what its window holds there,
    /// or that of an occluder without texels, or nothing.
    pub fn record(&self, visual: u32, lod: u8, place: u16, triangle: u32) -> u32 {
        match self.windows.get(&(visual, lod, place)) {
            Some(&(first, count)) if triangle < count => {
                self.triangles[(first + triangle) as usize]
            }
            Some(_) => 0,
            None if self.occludes.get(visual as usize) == Some(&true) => surface::BAKED,
            None => 0,
        }
    }

    /// The packed blocks of the open share's pages, row by row and page after page; and of the received share's.
    pub fn open(&self) -> &[[u8; 8]] {
        &self.open.blocks
    }

    pub fn received(&self) -> &[[u8; 8]] {
        &self.fine.blocks
    }

    /// The tint's texels, a block's 16 after another's.
    pub fn tints(&self) -> impl Iterator<Item = [f32; 3]> {
        (self.tint.blocks.iter()).flat_map(|&block| self.tint.texels(block))
    }

    /// `baked_ao_resolve.ps`'s `texel`: where a rectangle is read for the place `within` its tile.
    fn texel(
        back: bool,
        within: [f32; 2],
        place: u32,
        points: u32,
        spacing: f32,
        squares: f32,
    ) -> (u32, [f32; 2]) {
        let place = surface::Place::of_word(place);
        let points = surface::Points::of_word(points);
        let at = [0, 1].map(|axis| {
            let mut local = within[axis] / spacing + 0.5 - f32::from(points.origin[axis]);
            let count = f32::from(points.size[axis]);
            if local <= -1.0 {
                local += squares;
            } else if local >= count {
                local -= squares;
            }
            let lower = if back && axis == 1 { count } else { 0.0 };
            place.at[axis] as f32 + lower + local.clamp(0.0, count - 1.0) + 0.5
        });
        (place.page, at)
    }

    /// What the program reads for a pixel that shows a triangle of `record` at `world`; `None` for no record, or a
    /// place far from its chart's tiles. `back`: it shows the side the triangle's normal does not face; one drawn from the
    /// front alone has that side's.
    pub fn read(&self, record: u32, back: bool, world: Vec3) -> Option<Read> {
        let back = back && record & surface::BOTH != 0;
        let chart = *self
            .charts
            .get((record & !surface::BOTH).checked_sub(1)? as usize)?;
        let axis = (chart[0] & 3) as usize;
        let w = world.array();
        let uv = [w[(axis + 1) % 3], w[(axis + 2) % 3]];
        let side = self.spacing * TILE as f32;
        let mut tile = [(uv[0] / side).floor(), (uv[1] / side).floor()];
        let places = match Chart::of_words(chart) {
            Chart::One { tile, .. } => tile.words(),
            Chart::Table {
                origin,
                across,
                down,
                first,
                ..
            } => {
                let size = [across as i32, down as i32];
                let home: [i32; 2] =
                    [0, 1].map(|k| (tile[k] as i32 - origin[k]).clamp(0, size[k] - 1));
                // A place a hair past its tile's line may be in one its chart does not reach: then the next one over the
                // nearest line, over the other, or over both.
                let off = [0, 1].map(|k| uv[k] - ((origin[k] + home[k]) as f32 + 0.5) * side);
                let nearest = usize::from(off[0].abs() <= off[1].abs());
                let over = |k: usize| if off[k] < 0.0 { -1 } else { 1 };
                (0..4).find_map(|turn| {
                    let mut at = home;
                    for (bit, k) in [nearest, 1 - nearest].into_iter().enumerate() {
                        if turn >> bit & 1 != 0 {
                            at[k] = (at[k] + over(k)).clamp(0, size[k] - 1);
                        }
                    }
                    tile = [0, 1].map(|k| (origin[k] + at[k]) as f32);
                    let entry = first + at[1] as u32 * across + at[0] as u32;
                    let words = *self.tiles.get(entry as usize)?;
                    (words[1] >> 16 != 0).then_some(words)
                })?
            }
        };
        let record = Tile::of_words(places);
        let within = [uv[0] - tile[0] * side, uv[1] - tile[1] * side];
        let spacing = self.spacing * f32::from(1u16 << record.level);
        let (page, at) = Self::texel(
            back,
            within,
            places[0],
            places[1],
            spacing,
            (TILE >> record.level) as f32,
        );
        let [received] = self.fine.sample(page, at);
        let (page, at) = Self::texel(
            back,
            within,
            places[2],
            places[3],
            spacing * f32::from(1u16 << COARSE),
            (TILE >> (record.level + COARSE)) as f32,
        );
        let blocked = self.blocked.sample(page, at);
        let [open] = self.open.sample(page, at);
        Some(Read {
            received,
            blocked: blocked.map(|part| part * (255.0 / 127.0) - 128.0 / 127.0),
            open,
            tint: self.tint.sample(page, at),
            axis: axis as u8,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::blocks::{self, Store};
    use crate::bvh::{Face, Sides, Skin};
    use crate::charts::{self, Lattice};
    use crate::eyes::Eyes;
    use crate::paint::Gives;
    use crate::scene::Placed;
    use crate::texels::{self, Settings};
    use crate::volume::Box3;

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

    /// The `count` triangles from `first` on, as a surface of a render visual.
    pub fn surface(visual: u32, place: u16, first: usize, count: usize, occludes: bool) -> Placed {
        Placed {
            visual,
            model: String::new(),
            surface: String::new(),
            material: String::new(),
            lod: 0,
            place,
            first,
            count,
            thin: false,
            occludes,
        }
    }

    /// The surfaces of a list of triangles, `counts` of them each, all of render visual 3.
    fn model_of(
        name: &str,
        faces: &[Face],
        gives: &[Gives],
        counts: &[usize],
        occludes: bool,
    ) -> Model {
        let mut first = 0;
        let placed: Vec<Placed> = (0..)
            .zip(counts)
            .map(|(place, &count)| {
                first += count;
                surface(3, place, first - count, count, occludes)
            })
            .collect();
        let mut lists: [(&[Face], &[Gives]); 2] = [(faces, gives), (&[], &[])];
        if !occludes {
            lists.reverse();
        }
        baked(
            name,
            &placed,
            lists,
            // Tiles of 16 m.
            0.125,
            [1.0, 2.0],
            &[true, false, true, occludes],
        )
    }

    /// Bakes `placed`, whose triangles are those of the occluders and then of the others, each with what it gives back,
    /// alone, writes them as a project's files and reads those as the game and its program do. The texels are `spacing`
    /// apart.
    pub fn baked(
        name: &str,
        placed: &[Placed],
        [occluders, others]: [(&[Face], &[Gives]); 2],
        spacing: f32,
        [full, reach]: [f32; 2],
        occludes: &[bool],
    ) -> Model {
        let v = Vec3::new;
        let normals = |faces: &[Face]| -> Vec<[Vec3; 3]> {
            let normal = |face: &Face| {
                let [a, b, c] = face.corners;
                (b - a).cross(c - a)
            };
            faces.iter().map(|face| [normal(face); 3]).collect()
        };
        let lattice = Lattice {
            spacing,
            near: Box3 {
                min: v(-50.0, -50.0, -50.0),
                max: v(50.0, 50.0, 50.0),
            },
            step: 8.0,
        };
        let charts = charts::of_scene(placed, occluders.0, others.0, &lattice, 2);
        let settings = Settings {
            full,
            reach,
            rays: 128,
            bounces: 1,
            lamps: 0,
            contact: 0.0,
            threads: 2,
            every: 1,
        };
        let meshes = texels::Meshes {
            faces: occluders.0,
            normals: &normals(occluders.0),
            gives: occluders.1,
            lesser: others.0,
            lesser_normals: &normals(others.0),
            lesser_gives: others.1,
        };
        let nowhere = Eyes::nowhere();
        let values = texels::tests::bake(&charts, placed, &lattice, meshes, &nowhere, &settings);
        let out =
            std::env::temp_dir().join(format!("ao-bake-verify-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let mut store = Store::open(&out.join("baked_ao/store")).unwrap();
        let (mut blocks, mut surfaces, mut first) = (Vec::new(), 0..0, 0);
        for run in placed.chunk_by(|a, b| a.visual == b.visual) {
            surfaces = surfaces.end..surfaces.end + run.len();
            let own = charts[first..].iter();
            let own = own.take_while(|chart| surfaces.contains(&(chart.surface as usize)));
            let own = &charts[first..first + own.count()];
            let visual = run[0].visual;
            let block = blocks::of_visual(visual, placed, surfaces.clone(), own, first, &values)
                .unwrap()
                .unwrap();
            store.put(&block).unwrap();
            blocks.push(block);
            first += own.len();
        }
        store.finish().unwrap();
        // The blocks' images at places of their own in the pages, as a project with other blocks before them has.
        const APART: u32 = 1024;
        let entry = |(at, block): (u32, &blocks::Block)| {
            assert!(block.fine[0] <= APART && block.coarse[0] <= APART);
            let (_, offset) = store.find(&block.id).unwrap();
            surface::BlockEntry {
                visual: block.visual,
                position: [0.0; 3],
                bundle: 0,
                offset,
                fine: surface::Place {
                    page: 1,
                    at: [64 + APART * at, 128],
                },
                coarse: surface::Place {
                    page: 0,
                    at: [8 + APART * at, 4],
                },
                counts: block.counts,
                model: [0; 8],
                changes: [0, 0],
            }
        };
        let entries: Vec<_> = (0..).zip(&blocks).map(entry).collect();
        let ((bundle, len), _) = store.find(&blocks[0].id).unwrap();
        let header = surface::IndexHeader {
            geometry: [0; 16],
            spacing,
            step: 8.0,
            near: [[-50.0; 3], [50.0; 3]],
            fine_pages: 2,
            coarse_pages: 1,
            visuals: occludes.len() as u32,
            bundles: 1,
            blocks: entries.len() as u32,
            full,
            reach,
            changes: 0,
        };
        let mut file = header.bytes().to_vec();
        file.extend_from_slice(&surface::BundleEntry { id: bundle, len }.bytes());
        for entry in entries {
            file.extend_from_slice(&entry.bytes());
        }
        file.extend(surface::occluder_bits(occludes));
        std::fs::create_dir_all(out.join("baked_ao/test")).unwrap();
        std::fs::write(out.join("baked_ao/test/day.aosurf"), &file).unwrap();
        let model = Model::load(&out, "test/day").unwrap();
        std::fs::remove_dir_all(&out).unwrap();
        model
    }

    /// A floor of 40 m by 8 m (more than a tile long: its chart has a table) and a wall on its long edge, read back.
    #[test]
    fn a_pixel_reads_what_the_bake_put_at_its_place() {
        let v = Vec3::new;
        let mut faces = Vec::new();
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(0.0, 0.0, 4.0),
            v(40.0, 0.0, 4.0),
            v(40.0, 0.0, -4.0),
        ));
        // (40, 0, 0) × (40, 6, 0) = (0, 0, 240): the wall faces the floor.
        faces.extend(quad(
            v(0.0, 0.0, -4.0),
            v(40.0, 0.0, -4.0),
            v(40.0, 6.0, -4.0),
            v(0.0, 6.0, -4.0),
        ));
        // The floor is black, the wall red.
        let red = Gives {
            back: 0.1,
            through: 0.0,
            tint: v(2.9, 0.48, 0.48),
        };
        let gives = [Gives::default(), Gives::default(), red, red];
        let model = model_of("floor", &faces, &gives, &[2, 2], true);

        // The floor's two triangles are one chart, the wall's another; a surface the bake has no
        // texels of reads BAKED, one that is no occluder 0.
        let floor = model.record(3, 0, 0, 0);
        assert!(
            floor != 0 && model.record(3, 0, 0, 1) == floor && model.record(3, 0, 1, 0) != floor
        );
        assert_eq!(
            (
                model.record(3, 0, 0, 2),
                model.record(3, 1, 0, 0),
                model.record(2, 0, 0, 0),
                model.record(1, 0, 0, 0)
            ),
            (0, surface::BAKED, surface::BAKED, 0)
        );
        // On the floor, across from the wall at z = -4: dark at its foot, lit 3 m out, the same in every tile
        // along the wall (x 5, 20 and 37 are in three tiles of 16 m), and smooth across a tile's line (x = 16).
        let at = |x: f32, z: f32| model.read(floor, false, v(x, 0.0, z)).unwrap();
        for x in [5.0, 15.99, 16.01, 20.0, 37.0] {
            let (foot, out) = (at(x, -3.9), at(x, -1.0));
            assert!(
                (0.4..0.62).contains(&foot.received),
                "{x}: {}",
                foot.received
            );
            assert!(out.received > 0.97, "{x}: {}", out.received);
            assert_eq!(foot.axis, 1);
            // The wall gives back a tenth, about half of which is lit there: 0.04 of the light at its foot, red. Where it is
            // far the light is white.
            let ([r, g, b], [clear, ..]) = (foot.tint, out.tint);
            assert!(
                (1.06..1.1).contains(&r) && (0.97..0.99).contains(&g),
                "{x}: {:?}",
                foot.tint
            );
            assert!(
                (g - b).abs() < 0.01 && (clear - 1.0).abs() < 0.02,
                "{x}: {:?}",
                out.tint
            );
            // The blockers are towards -z, the chart's u (seen along y: u is z, v is x).
            assert!(
                at(x, -3.5).blocked[0] < -0.1 && at(x, -3.5).blocked[1].abs() < 0.05,
                "{x}: {:?}",
                at(x, -3.5).blocked
            );
        }
        assert!((at(15.99, -3.0).received - at(16.01, -3.0).received).abs() < 0.02);
        // The shade grows towards the wall without a step: every 5 cm less or equal, within the packing's steps.
        let mut last = 1.0f32;
        for step in 0..60 {
            let now = at(9.3, -1.0 - 0.05 * step as f32).received;
            assert!(now <= last + 0.03, "{step}: {now} after {last}");
            last = now;
        }
        // The wall's chart is seen along z; half-way up it reads its own values, darker at its foot.
        let wall = model.record(3, 0, 1, 0);
        let (low, high) = (
            model.read(wall, false, v(9.0, 0.1, -4.0)).unwrap(),
            model.read(wall, false, v(9.0, 3.0, -4.0)).unwrap(),
        );
        assert!(
            low.axis == 2 && low.received < 0.62 && high.received > 0.97,
            "{low:?} {high:?}"
        );
    }

    /// A sheet 1.1 m over a floor, drawn from both sides: over it nothing, under it the floor. Read from above it is
    /// lit, from below it has the floor's shade, both by one record; as a fixture's it takes its own model's shade too.
    #[test]
    fn a_pixel_of_a_two_sided_sheet_reads_its_own_side() {
        let v = Vec3::new;
        let level = |y: f32| {
            quad(
                v(-3.0, y, -3.0),
                v(-3.0, y, 3.0),
                v(3.0, y, 3.0),
                v(3.0, y, -3.0),
            )
        };
        let sheet = level(1.1).map(|face| Face {
            sides: Sides::Both,
            ..face
        });
        let faces: Vec<Face> = sheet.into_iter().chain(level(0.0)).collect();
        for occludes in [true, false] {
            let gives = [Gives::default(); 4];
            let model = model_of(
                &format!("sheet-{occludes}"),
                &faces,
                &gives,
                &[2, 2],
                occludes,
            );
            let record = model.record(3, 0, 0, 0);
            let at = |back: bool| model.read(record, back, v(0.4, 1.1, -0.7)).unwrap();
            let (over, under) = (at(false), at(true));
            assert_ne!(record & surface::BOTH, 0);
            assert!(over.received > 0.99, "{occludes}: {over:?}");
            assert!(
                (0.3..0.8).contains(&under.received),
                "{occludes}: {under:?}"
            );
            assert_eq!(over.axis, under.axis);
        }
    }
}
