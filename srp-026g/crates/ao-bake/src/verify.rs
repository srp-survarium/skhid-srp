//! A model of what the game makes of a project's surface files and of how its pixel program reads them: the
//! tables and pages as patch 446 fills them (`vostok/baked_surface.rs`), and the read of `baked_ao_resolve.ps`.
//! It is the check that the three agree: the bake's texels, the files' records and the program's arithmetic.

use std::collections::HashMap;
use std::path::Path;

use ao_grid::surface::{self, Chart, Counts, Index, PAGE, TILE, Tile};

use crate::blocks::{bc4_decode, bundle_name};
use crate::charts::COARSE;
use crate::math::Vec3;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    File(ao_grid::Error),
    /// A block that is not the one the index says, or a record that leaves the pages.
    Block(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::File(error) => write!(f, "{error}"),
            Self::Block(visual) => write!(
                f,
                "render visual {visual}'s block is not the one the index names"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// One kind of page: its packed blocks of 4 x 4 texels by page and block coordinates.
#[derive(Default)]
struct Pages(HashMap<(u32, u32, u32), [u8; 8]>);

impl Pages {
    /// Puts a packed image of `size` texels at `place`, as the game's UpdateSubresource does.
    fn put(
        &mut self,
        place: surface::Place,
        size: [u16; 2],
        packed: &[u8],
        block: usize,
        lane: usize,
    ) {
        let across = usize::from(size[0] / 4);
        for (at, bytes) in packed.chunks_exact(block).enumerate() {
            let key = (
                place.page,
                place.at[0] / 4 + (at % across) as u32,
                place.at[1] / 4 + (at / across) as u32,
            );
            self.0
                .insert(key, bytes[8 * lane..8 * lane + 8].try_into().unwrap());
        }
    }

    /// The texel at whole coordinates; a block nothing was put in reads 0, as an empty page does.
    fn texel(&self, page: u32, x: u32, y: u32) -> f32 {
        let value = self
            .0
            .get(&(page, x / 4, y / 4))
            .map_or(0, |block| bc4_decode(*block)[(y % 4 * 4 + x % 4) as usize]);
        f32::from(value) / 255.0
    }

    /// A bilinear read at texel coordinates (a texel's centre at its index + 0.5), as the sampler's.
    fn sample(&self, page: u32, at: [f32; 2]) -> f32 {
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
        (texel(0, 0) * (1.0 - fx) + texel(1, 0) * fx) * (1.0 - fy)
            + (texel(0, 1) * (1.0 - fx) + texel(1, 1) * fx) * fy
    }
}

/// What the game holds of a project's surface.
pub struct Model {
    spacing: f32,
    triangles: Vec<u32>,
    charts: Vec<[u32; 4]>,
    tiles: Vec<[u32; 4]>,
    fine: Pages,
    blocked: [Pages; 2],
    sky: Pages,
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
    pub sky: f32,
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
        let mut model = Self {
            spacing: index.spacing,
            triangles: vec![0; totals.triangles as usize],
            charts: vec![[0; 4]; totals.charts as usize],
            tiles: vec![[0; 4]; totals.tiles as usize],
            fine: Pages::default(),
            blocked: [Pages::default(), Pages::default()],
            sky: Pages::default(),
            occludes: (0..index.visuals)
                .map(|visual| index.occludes(visual))
                .collect(),
            windows: HashMap::new(),
        };
        let bundles: Vec<Vec<u8>> = index
            .bundles()
            .map(|bundle| std::fs::read(out.join("baked_ao/store").join(bundle_name(&bundle.id))))
            .collect::<Result<_, _>>()
            .map_err(Error::Io)?;
        let mut base = Counts::default();
        for entry in index.blocks() {
            let block = surface::block_at(&bundles[entry.bundle as usize], entry.offset)
                .map_err(Error::File)?;
            if block.sizes.counts() != entry.counts {
                return Err(Error::Block(entry.visual));
            }
            model
                .fine
                .put(entry.fine, block.sizes.fine, block.fine, 8, 0);
            for lane in 0..2 {
                model.blocked[lane].put(entry.coarse, block.sizes.coarse, block.blocked, 16, lane);
            }
            model
                .sky
                .put(entry.coarse, block.sizes.coarse, block.sky, 8, 0);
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

    /// `baked_ao_resolve.ps`'s `texel`: where a rectangle is read for the place `within` its tile.
    fn texel(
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
            }
            if local >= count {
                local -= squares;
            }
            place.at[axis] as f32 + local.clamp(0.0, count - 1.0) + 0.5
        });
        (place.page, at)
    }

    /// What the program reads for a pixel that shows a triangle of `record` at `world`; `None` for no record, or a
    /// tile its chart does not reach.
    pub fn read(&self, record: u32, world: Vec3) -> Option<Read> {
        let chart = *self.charts.get(record.checked_sub(1)? as usize)?;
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
                let at = [
                    (tile[0] as i32 - origin[0]).clamp(0, across as i32 - 1),
                    (tile[1] as i32 - origin[1]).clamp(0, down as i32 - 1),
                ];
                tile = [(origin[0] + at[0]) as f32, (origin[1] + at[1]) as f32];
                *self
                    .tiles
                    .get((first + at[1] as u32 * across + at[0] as u32) as usize)?
            }
        };
        if places[1] >> 16 == 0 {
            return None;
        }
        let record = Tile::of_words(places);
        let within = [uv[0] - tile[0] * side, uv[1] - tile[1] * side];
        let spacing = self.spacing * f32::from(1u16 << record.level);
        let (page, at) = Self::texel(
            within,
            places[0],
            places[1],
            spacing,
            (TILE >> record.level) as f32,
        );
        let received = self.fine.sample(page, at);
        let (page, at) = Self::texel(
            within,
            places[2],
            places[3],
            spacing * f32::from(1u16 << COARSE),
            (TILE >> (record.level + COARSE)) as f32,
        );
        let blocked = [0, 1]
            .map(|lane| self.blocked[lane].sample(page, at) * (255.0 / 127.0) - 128.0 / 127.0);
        Some(Read {
            received,
            blocked,
            sky: self.sky.sample(page, at),
            axis: axis as u8,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{self, Store};
    use crate::bvh::{Bvh, Face, Sides, Skin};
    use crate::charts::{self, Lattice};
    use crate::eyes::{Eyes, Views};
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

    /// A floor of 40 m by 8 m (more than a tile long: its chart has a table) and a wall on its long edge, baked,
    /// written as a project's files and read back as the game and its program do.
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
        let normals: Vec<[Vec3; 3]> = faces
            .iter()
            .map(|face| {
                [(face.corners[1] - face.corners[0]).cross(face.corners[2] - face.corners[0]); 3]
            })
            .collect();
        let placed = vec![
            Placed {
                visual: 3,
                model: String::new(),
                surface: String::new(),
                material: String::new(),
                lod: 0,
                place: 0,
                first: 0,
                count: 2,
            },
            Placed {
                visual: 3,
                model: String::new(),
                surface: String::new(),
                material: String::new(),
                lod: 0,
                place: 1,
                first: 2,
                count: 2,
            },
        ];
        // 12.5 cm points, 16 m tiles.
        let lattice = Lattice {
            spacing: 0.125,
            near: Box3 {
                min: v(-50.0, -50.0, -50.0),
                max: v(50.0, 50.0, 50.0),
            },
            step: 8.0,
        };
        let charts = charts::of_scene(&placed, &faces, &[], &lattice, 2);
        let bvh = Bvh::build(&faces, Vec::new());
        let settings = Settings {
            full: 1.0,
            reach: 2.0,
            rays: 128,
            sky_reach: 100.0,
            threads: 2,
            every: 1,
        };
        let meshes = texels::Meshes {
            faces: &faces,
            normals: &normals,
            lesser: &[],
            lesser_normals: &[],
        };
        let nowhere = Eyes::nowhere();
        let views = Views::new(&faces, &bvh, &nowhere, 1);
        let (values, _, _) = texels::bake(
            &charts,
            &placed,
            &lattice,
            meshes,
            &views,
            &settings,
            Vec::new(),
            &texels::Changes::none(),
            |_| (),
        );
        let out = std::env::temp_dir().join(format!("ao-bake-verify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let mut store = Store::open(&out.join("baked_ao/store")).unwrap();
        let block = blocks::of_visual(3, &placed, 0..2, &charts, 0, &values)
            .unwrap()
            .unwrap();
        store.put(&block).unwrap();
        store.finish().unwrap();
        let ((bundle, len), offset) = store.find(&block.id).unwrap();
        let header = surface::IndexHeader {
            geometry: [0; 16],
            spacing: 0.125,
            step: 8.0,
            near: [[-50.0; 3], [50.0; 3]],
            fine_pages: 2,
            coarse_pages: 1,
            visuals: 4,
            bundles: 1,
            blocks: 1,
            full: 1.0,
            reach: 2.0,
        };
        // The block's images at places of their own in the pages, as a project with other blocks before it has.
        let entry = surface::BlockEntry {
            visual: 3,
            position: [0.0; 3],
            bundle: 0,
            offset,
            fine: surface::Place {
                page: 1,
                at: [64, 128],
            },
            coarse: surface::Place {
                page: 0,
                at: [8, 4],
            },
            counts: block.counts,
        };
        let mut file = header.bytes().to_vec();
        file.extend_from_slice(&surface::BundleEntry { id: bundle, len }.bytes());
        file.extend_from_slice(&entry.bytes());
        file.extend(surface::occluder_bits(&[true, false, true, true]));
        std::fs::create_dir_all(out.join("baked_ao/test")).unwrap();
        std::fs::write(out.join("baked_ao/test/day.aosurf"), &file).unwrap();
        let model = Model::load(&out, "test/day").unwrap();
        std::fs::remove_dir_all(&out).unwrap();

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
        let at = |x: f32, z: f32| model.read(floor, v(x, 0.0, z)).unwrap();
        for x in [5.0, 15.99, 16.01, 20.0, 37.0] {
            let (foot, out) = (at(x, -3.9), at(x, -1.0));
            assert!(
                (0.4..0.62).contains(&foot.received),
                "{x}: {}",
                foot.received
            );
            assert!(out.received > 0.97, "{x}: {}", out.received);
            assert_eq!(foot.axis, 1);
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
            model.read(wall, v(9.0, 0.1, -4.0)).unwrap(),
            model.read(wall, v(9.0, 3.0, -4.0)).unwrap(),
        );
        assert!(
            low.axis == 2 && low.received < 0.62 && high.received > 0.97,
            "{low:?} {high:?}"
        );
    }
}
