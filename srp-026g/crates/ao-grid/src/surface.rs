//! A map's baked occlusion on its static surfaces (docs/notes/baked-ao.md, 6): the texels' files and the records
//! a pixel finds its texel by. `ao-bake` writes them, the game (client patch 446) reads them, both through this
//! module.
//!
//! A placed model's texels and records are one **block**, the same bytes in every project that places the model
//! among the same surroundings. Blocks lie in **bundles** of a few MiB, each a file named by its content
//! (`baked_ao/store/<id>.aobundle`), packed ([`crate::packed`]); a project's **index** (`baked_ao/<project>.aosurf`) lists its placed models'
//! blocks, the bundle each is in, and where its images go in the project's pages. Where another thing stands beside a
//! model than in the project its block was stored for, the index has the bytes that differ (its **changes**) and the block is
//! not stored again.
//!
//! ```text
//! index
//! 0    "SRPAOSRF"
//! 8    u32 version (8)
//! 12   [u8; 16] the digest of the geometry it was baked from (the grids' file has the same)
//! 28   f32 the finest spacing, metres; f32 the distance step of the levels, metres
//! 36   f32 x 6 the box players can be in: its lowest corner, its highest
//! 60   u32 fine pages; u32 coarse pages
//! 68   u32 the project's render visuals
//! 72   u32 bundles; u32 blocks
//! 80   f32 x 2 the bake's rule of distance: a face as near as the first closes its direction, one as far as the
//!      second leaves it open, a smooth step between
//! 88   u32 the changes' length in bytes
//! 92   the bundles, each: [u8; 16] id; u32 its file's length in bytes
//!      the blocks in the order their records take in the map's tables, each [`BLOCK_ENTRY_LEN`] bytes:
//!          u32 the render visual's index; f32 x 3 its position
//!          u32 its bundle's index; u32 where the block starts in the bundle, unpacked
//!          u32 the fine image's place in the pages; u32 the coarse images' place ([`Place`])
//!          u32 its surfaces; u32 its triangles; u32 its charts; u32 its tiles (the block's own header's)
//!          [u8; 8] the digest of the model as it was baked
//!          u32 where its changes start among the changes; u32 their length, 0: the block is as it is stored
//!      a bit for each render visual, the lowest of the first byte the first's: whether it is among the bake's
//!      occluders (the rest are what changes in play). A breakable fixture's visual is not, and has a block all the
//!      same: its texels hold what it sees while it stands, itself with it
//!      the changes, a block's in one piece: runs, each u32 where it starts in the block (its header counts); u32 its length;
//!          so many bytes, to be laid over the stored ones by exclusive or ([`Index::change`]). Laid over them once more they
//!          are gone: a stored block serves two placed models of a project, one with changes and one without, with no copy of it.
//!          The id in a block's header is among what changes, so the block that comes out has its own
//!
//! bundle, unpacked
//! 0    "SRPAOBND"
//! 8    u32 version (6, its own); u32 blocks
//! 16   the blocks, each:
//!      [u8; 16] id; u32 its length in bytes with this header ([`BLOCK_HEADER_LEN`])
//!      u32 surfaces; u32 triangles; u32 charts; u32 tiles
//!      u16 the fine image's width, height; u16 the coarse images' width, height (multiples of 4). An image higher than a
//!      page is a page wide and starts a page: it goes on over the pages after it ([`strips`]), and no rectangle of it
//!      lies across a page's line. A tile's page is counted from its image's first
//!      the surfaces, each: u8 the model's level; u8 0; u16 its place in the level's list; u32 its triangles
//!      the triangles' records (u32 each), a surface's after another's
//!      the charts' records (4 x u32 each)
//!      the tiles' records (4 x u32 each)
//!      the fine image, BC4: the received share
//!      the coarse image, BC5: the blocked directions' mean along the chart's u and v
//!      the coarse image, BC4: the open share by the faces alone
//!      the coarse image, BC6H without a sign: the received share's tint, its red, green and blue for a brightness of 1
//! ```
//!
//! Records, as the pixel program reads them from the map's three tables (a block's are relative to the block: its
//! charts and tiles count from 0, its places are inside its own images; the game adds the block's bases):
//!
//! - a triangle's: its chart's index + 1, with [`BOTH`] when the chart has texels for both sides, or [`BAKED`] for one
//!   that has none but is among the bake's occluders (one of no area); the game adds [`APART`] to those of a visual that
//!   is not among them; for what is not in the bake at all the game writes [`MOVER`], [`FIRST_PERSON`], a person's own
//!   ([`person`]) or 0;
//! - a chart's ([`Chart`]): the axis it is seen along, and either its one tile's four words in place, or its
//!   tiles' table (the first tile's indices, how many across and down, the first record);
//! - a tile's ([`Tile`]): the fine rectangle's place and level, its lattice points, the coarse rectangle's place,
//!   its lattice points.
//!
//! A surface drawn from both sides has texels for each: a tile's rectangle then lies in the pages twice, the side its
//! triangles' normals face first and the other right below it. Both have the one record, whose lattice points are one
//! rectangle's; a pixel that shows the other side reads as many texels lower as the rectangle has rows. Records are
//! below 2^31: the pixel's side goes in the bit above.

use core::cmp::Ordering;

use crate::Error;

pub const INDEX_MAGIC: [u8; 8] = *b"SRPAOSRF";
pub const BUNDLE_MAGIC: [u8; 8] = *b"SRPAOBND";
/// The index's version. 7 was the same with bundles that lay on the disk as they are, not packed.
pub const VERSION: u32 = 8;
/// The bundles' own: what is in them is as it was before an index had changes and before their files were packed.
pub const BUNDLE_VERSION: u32 = 6;
/// The record of a surface that has no texels and is among the bake's occluders: its shade on others is baked.
pub const BAKED: u32 = u32::MAX >> 1;
/// Set in the records of a baked surface that is not among the occluders (a breakable fixture's): its shape is a mover's,
/// and its texels have what it closes of itself already.
pub const APART: u32 = 1 << 30;
/// Set in the records of a surface drawn from both sides.
pub const BOTH: u32 = 1 << 29;
/// The record of a model that is not in the bake (a player, a prop, a door, a breakable lamp), and of the first
/// person's: the game writes them, no file holds them. 0 is a draw without a model (grass, particles).
pub const MOVER: u32 = BAKED - 1;
pub const FIRST_PERSON: u32 = BAKED - 2;
/// How many persons of a scene have a record of their own (`casting::Bodies`); one past them has [`MOVER`].
pub const PEOPLE: u32 = 64;
/// The record of person `number`'s model, 1 to [`PEOPLE`]: which body a pixel is of, so that it takes that one's shade.
pub const fn person(number: u32) -> u32 {
    FIRST_PERSON - number
}
/// The record of a surface whose model is not the one that was baked: no occlusion is known of it. The game writes it.
pub const ABSENT: u32 = FIRST_PERSON - PEOPLE - 1;
/// The most triangles a mesh of an occluding render visual has (the game's window of [`BAKED`] is as long).
pub const MOST_TRIANGLES: u32 = 1 << 17;
pub const INDEX_HEADER_LEN: usize = 92;
pub const BUNDLE_ENTRY_LEN: usize = 20;
pub const BLOCK_ENTRY_LEN: usize = 64;
/// A run of changes' head: where it starts in the block, how long it is.
pub const RUN_HEADER_LEN: usize = 8;
pub const BUNDLE_HEADER_LEN: usize = 16;
pub const BLOCK_HEADER_LEN: usize = 44;
pub const SURFACE_LEN: usize = 8;
/// A page's side in texels.
pub const PAGE: u32 = 4096;
/// The finest lattice's squares along a tile's side.
pub const TILE: u32 = 128;

/// Where a rectangle or an image starts in the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub page: u32,
    pub at: [u32; 2],
}

impl Place {
    /// x in bits 0..12, y in 12..24, the page in 24..29.
    pub fn word(self) -> u32 {
        self.at[0] | self.at[1] << 12 | self.page << 24
    }

    pub fn of_word(word: u32) -> Self {
        Self {
            page: word >> 24 & 31,
            at: [word & 4095, word >> 12 & 4095],
        }
    }

    /// This place moved by `by` (a block's image's place added to a rectangle's place inside the image); `None`
    /// past a page's side.
    pub fn moved(self, by: Place) -> Option<Self> {
        let at = [self.at[0] + by.at[0], self.at[1] + by.at[1]];
        (at[0] < PAGE && at[1] < PAGE && self.page + by.page < 32).then_some(Self {
            page: self.page + by.page,
            at,
        })
    }
}

/// The parts of an image of `size` at `place`, a page's each: where the part lies, its rows, and the rows before it in the
/// image; `None` when it is not a page wide or does not start a page and is higher than what is left of one, or leaves
/// the `pages`.
pub fn strips(
    place: Place,
    size: [u16; 2],
    pages: u32,
) -> Option<impl ExactSizeIterator<Item = (Place, u32, u32)>> {
    let [width, height] = size.map(u32::from);
    let one = place.at[0] + width <= PAGE && place.at[1] + height <= PAGE;
    let count = if one { 1 } else { height.div_ceil(PAGE) };
    let whole = one || (width == PAGE && place.at == [0, 0]);
    let aligned = place.at.iter().all(|at| at % 4 == 0);
    (whole && aligned && place.page + count <= pages).then(|| {
        (0..count).map(move |part| {
            let before = part * PAGE;
            let at = Place {
                page: place.page + part,
                at: place.at,
            };
            (at, (height - before).min(PAGE), before)
        })
    })
}

/// A rectangle's lattice points in its tile: the lowest (counted from the tile's first point) and how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Points {
    pub origin: [u8; 2],
    pub size: [u8; 2],
}

impl Points {
    pub fn word(self) -> u32 {
        u32::from_le_bytes([self.origin[0], self.origin[1], self.size[0], self.size[1]])
    }

    pub fn of_word(word: u32) -> Self {
        let [ox, oy, w, h] = word.to_le_bytes();
        Self {
            origin: [ox, oy],
            size: [w, h],
        }
    }
}

/// A tile's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub level: u8,
    pub fine: Place,
    pub fine_points: Points,
    pub coarse: Place,
    pub coarse_points: Points,
}

impl Tile {
    pub fn words(self) -> [u32; 4] {
        [
            self.fine.word() | u32::from(self.level) << 29,
            self.fine_points.word(),
            self.coarse.word(),
            self.coarse_points.word(),
        ]
    }

    pub fn of_words(words: [u32; 4]) -> Self {
        Self {
            level: (words[0] >> 29) as u8,
            fine: Place::of_word(words[0]),
            fine_points: Points::of_word(words[1]),
            coarse: Place::of_word(words[2]),
            coarse_points: Points::of_word(words[3]),
        }
    }

    /// The record with its rectangles' places moved by the images' places.
    pub fn moved(self, fine: Place, coarse: Place) -> Option<Self> {
        Some(Self {
            fine: self.fine.moved(fine)?,
            coarse: self.coarse.moved(coarse)?,
            ..self
        })
    }
}

/// A chart's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chart {
    /// All of it is in one tile.
    One { axis: u8, tile: Tile },
    /// Its tiles' table: `across * down` records from `first`, the tile of indices `origin` first, u fastest; a
    /// tile it does not reach has an empty record.
    Table {
        axis: u8,
        origin: [i32; 2],
        across: u32,
        down: u32,
        first: u32,
    },
}

impl Chart {
    /// Bits 0..2 of the first word the axis, bit 2 set for one tile. One tile: the coarse place in bits 3..32,
    /// then the tile's first, second and fourth words. A table: across in bits 3..17, down in 17..32, then the
    /// origin's two indices and the first record.
    pub fn words(self) -> [u32; 4] {
        match self {
            Self::One { axis, tile } => {
                let [fine, fine_points, coarse, coarse_points] = tile.words();
                [
                    u32::from(axis) | 4 | coarse << 3,
                    fine,
                    fine_points,
                    coarse_points,
                ]
            }
            Self::Table {
                axis,
                origin,
                across,
                down,
                first,
            } => [
                u32::from(axis) | across << 3 | down << 17,
                origin[0] as u32,
                origin[1] as u32,
                first,
            ],
        }
    }

    pub fn of_words(words: [u32; 4]) -> Self {
        let axis = (words[0] & 3) as u8;
        if words[0] & 4 != 0 {
            Self::One {
                axis,
                tile: Tile::of_words([words[1], words[2], words[0] >> 3, words[3]]),
            }
        } else {
            Self::Table {
                axis,
                origin: [words[1] as i32, words[2] as i32],
                across: words[0] >> 3 & 0x3FFF,
                down: words[0] >> 17,
                first: words[3],
            }
        }
    }

    /// The record of a block's chart as the map's tables hold it: its tile's places moved by the images' places,
    /// or its table's first record counted from the map's first.
    pub fn placed(self, fine: Place, coarse: Place, tiles: u32) -> Option<Self> {
        Some(match self {
            Self::One { axis, tile } => Self::One {
                axis,
                tile: tile.moved(fine, coarse)?,
            },
            Self::Table {
                axis,
                origin,
                across,
                down,
                first,
            } => Self::Table {
                axis,
                origin,
                across,
                down,
                first: first.checked_add(tiles)?,
            },
        })
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(word(bytes, at))
}

/// What a bundle's or a block's id is made of: the first 16 bytes of a digest of its content.
pub type Id = [u8; 16];

/// A project's index, parsed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Index<'a> {
    pub geometry: [u8; 16],
    pub spacing: f32,
    pub step: f32,
    /// The box players can be in: its lowest corner, its highest.
    pub near: [[f32; 3]; 2],
    pub fine_pages: u32,
    pub coarse_pages: u32,
    /// How many render visuals the project has.
    pub visuals: u32,
    /// The bake's rule of distance: how near a face closes its direction, how far it leaves it open (metres).
    pub full: f32,
    pub reach: f32,
    bundles: &'a [u8],
    blocks: &'a [u8],
    occluders: &'a [u8],
    changes: &'a [u8],
}

/// A bundle a project reads: its file's name and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundleEntry {
    pub id: Id,
    pub len: u32,
}

/// A placed model's block in a project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockEntry {
    pub visual: u32,
    /// The render visual's position, for the game to know the project is the baked one.
    pub position: [f32; 3],
    pub bundle: u32,
    /// Where the block starts in the bundle.
    pub offset: u32,
    pub fine: Place,
    pub coarse: Place,
    /// How many surfaces, triangles, charts and tiles it has: the map's tables hold the blocks' one after another.
    pub counts: Counts,
    /// The digest of the model as it was baked: `ao-bake --check` names the models that are others now.
    pub model: [u8; 8],
    /// Where the block's changes start among the index's, and their length; 0: it is as it is stored.
    pub changes: [u32; 2],
}

/// How many records of each kind a block has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub surfaces: u32,
    pub triangles: u32,
    pub charts: u32,
    pub tiles: u32,
}

impl Counts {
    /// The sum with `other`; `None` past what a table's index holds.
    pub fn and(self, other: Counts) -> Option<Counts> {
        Some(Counts {
            surfaces: self.surfaces.checked_add(other.surfaces)?,
            triangles: self.triangles.checked_add(other.triangles)?,
            charts: self.charts.checked_add(other.charts)?,
            tiles: self.tiles.checked_add(other.tiles)?,
        })
    }
}

/// An index's fixed part, for `ao-bake` to write.
pub struct IndexHeader {
    pub geometry: [u8; 16],
    pub spacing: f32,
    pub step: f32,
    pub near: [[f32; 3]; 2],
    pub fine_pages: u32,
    pub coarse_pages: u32,
    pub visuals: u32,
    pub bundles: u32,
    pub blocks: u32,
    pub full: f32,
    pub reach: f32,
    /// The changes' length in bytes.
    pub changes: u32,
}

/// After the blocks: a bit for each render visual, whether it is among the bake's occluders.
pub fn occluder_bits(occludes: &[bool]) -> impl Iterator<Item = u8> + '_ {
    occludes.chunks(8).map(|eight| {
        eight
            .iter()
            .enumerate()
            .fold(0, |byte, (at, &one)| byte | u8::from(one) << at)
    })
}

impl IndexHeader {
    pub fn bytes(&self) -> [u8; INDEX_HEADER_LEN] {
        let mut out = [0; INDEX_HEADER_LEN];
        out[..8].copy_from_slice(&INDEX_MAGIC);
        out[8..12].copy_from_slice(&VERSION.to_le_bytes());
        out[12..28].copy_from_slice(&self.geometry);
        out[28..32].copy_from_slice(&self.spacing.to_le_bytes());
        out[32..36].copy_from_slice(&self.step.to_le_bytes());
        for (at, value) in self.near.iter().flatten().enumerate() {
            out[36 + 4 * at..40 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        for (at, value) in [
            self.fine_pages,
            self.coarse_pages,
            self.visuals,
            self.bundles,
            self.blocks,
        ]
        .into_iter()
        .enumerate()
        {
            out[60 + 4 * at..64 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        out[80..84].copy_from_slice(&self.full.to_le_bytes());
        out[84..88].copy_from_slice(&self.reach.to_le_bytes());
        out[88..92].copy_from_slice(&self.changes.to_le_bytes());
        out
    }
}

impl BundleEntry {
    pub fn bytes(&self) -> [u8; BUNDLE_ENTRY_LEN] {
        let mut out = [0; BUNDLE_ENTRY_LEN];
        out[..16].copy_from_slice(&self.id);
        out[16..].copy_from_slice(&self.len.to_le_bytes());
        out
    }
}

impl BlockEntry {
    pub fn bytes(&self) -> [u8; BLOCK_ENTRY_LEN] {
        let mut out = [0; BLOCK_ENTRY_LEN];
        out[..4].copy_from_slice(&self.visual.to_le_bytes());
        for axis in 0..3 {
            out[4 + 4 * axis..8 + 4 * axis].copy_from_slice(&self.position[axis].to_le_bytes());
        }
        let counts = [
            self.counts.surfaces,
            self.counts.triangles,
            self.counts.charts,
            self.counts.tiles,
        ];
        for (at, value) in [
            self.bundle,
            self.offset,
            self.fine.word(),
            self.coarse.word(),
        ]
        .into_iter()
        .chain(counts)
        .enumerate()
        {
            out[16 + 4 * at..20 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        out[48..56].copy_from_slice(&self.model);
        out[56..60].copy_from_slice(&self.changes[0].to_le_bytes());
        out[60..].copy_from_slice(&self.changes[1].to_le_bytes());
        out
    }
}

impl<'a> Index<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header = bytes.get(..INDEX_HEADER_LEN).ok_or(Error::Short)?;
        if header[..8] != INDEX_MAGIC {
            return Err(Error::Magic);
        }
        match word(header, 8) {
            VERSION => {}
            other => return Err(Error::Version(other)),
        }
        let mut geometry = [0; 16];
        geometry.copy_from_slice(&header[12..28]);
        let (spacing, step) = (float(header, 28), float(header, 32));
        let near =
            [0, 1].map(|corner| [0, 1, 2].map(|axis| float(header, 36 + 4 * (3 * corner + axis))));
        let lengths = spacing.is_finite()
            && spacing > 0.0
            && step.is_finite()
            && step > 0.0
            && near.iter().flatten().all(|value| value.is_finite());
        let (full, reach) = (float(header, 80), float(header, 84));
        let lengths = lengths && full > 0.0 && reach > full && reach.is_finite();
        let (fine_pages, coarse_pages, visuals) =
            (word(header, 60), word(header, 64), word(header, 68));
        if !lengths || fine_pages > 32 || coarse_pages > 32 {
            return Err(Error::Layout);
        }
        let (bundles, blocks) = (word(header, 72) as usize, word(header, 76) as usize);
        let rest = &bytes[INDEX_HEADER_LEN..];
        let bundles_len = bundles.checked_mul(BUNDLE_ENTRY_LEN).ok_or(Error::Short)?;
        let blocks_len = blocks.checked_mul(BLOCK_ENTRY_LEN).ok_or(Error::Short)?;
        let bundle_bytes = rest.get(..bundles_len).ok_or(Error::Short)?;
        let block_bytes = rest[bundles_len..].get(..blocks_len).ok_or(Error::Short)?;
        let (occluders, changes) = rest[bundles_len + blocks_len..]
            .split_at_checked(visuals.div_ceil(8) as usize)
            .ok_or(Error::Short)?;
        match changes.len().cmp(&(word(header, 88) as usize)) {
            Ordering::Less => return Err(Error::Short),
            Ordering::Greater => return Err(Error::Long),
            Ordering::Equal => {}
        }
        let index = Self {
            geometry,
            spacing,
            step,
            near,
            fine_pages,
            coarse_pages,
            visuals,
            full,
            reach,
            bundles: bundle_bytes,
            blocks: block_bytes,
            occluders,
            changes,
        };
        // Every block names a visual and a bundle there is, and its images start inside the pages.
        let sound = index.blocks().all(|block| {
            block.visual < index.visuals
                && (block.bundle as usize) < bundles
                && block.fine.page < fine_pages.max(1)
                && block.coarse.page < coarse_pages.max(1)
                && block.position.iter().all(|value| value.is_finite())
                && index
                    .runs(&block)
                    .is_some_and(|mut runs| runs.all(|run| run.is_some()))
        });
        // The tables' sizes are sums a u32 holds.
        let sums = index
            .blocks()
            .try_fold(Counts::default(), |sum, block| sum.and(block.counts))
            .is_some();
        if sound && sums {
            Ok(index)
        } else {
            Err(Error::Layout)
        }
    }

    pub fn bundles(&self) -> impl ExactSizeIterator<Item = BundleEntry> + 'a {
        self.bundles.chunks_exact(BUNDLE_ENTRY_LEN).map(|entry| {
            let mut id = [0; 16];
            id.copy_from_slice(&entry[..16]);
            BundleEntry {
                id,
                len: word(entry, 16),
            }
        })
    }

    pub fn blocks(&self) -> impl ExactSizeIterator<Item = BlockEntry> + 'a {
        self.blocks
            .chunks_exact(BLOCK_ENTRY_LEN)
            .map(|entry| BlockEntry {
                visual: word(entry, 0),
                position: [float(entry, 4), float(entry, 8), float(entry, 12)],
                bundle: word(entry, 16),
                offset: word(entry, 20),
                fine: Place::of_word(word(entry, 24)),
                coarse: Place::of_word(word(entry, 28)),
                counts: Counts {
                    surfaces: word(entry, 32),
                    triangles: word(entry, 36),
                    charts: word(entry, 40),
                    tiles: word(entry, 44),
                },
                model: core::array::from_fn(|at| entry[48 + at]),
                changes: [word(entry, 56), word(entry, 60)],
            })
    }

    /// The runs of a block's changes: where each starts in the block, and its bytes. `None` for changes the index does not
    /// hold, and as the last run when they end inside one.
    fn runs(
        &self,
        block: &BlockEntry,
    ) -> Option<impl Iterator<Item = Option<(usize, &'a [u8])>> + 'a> {
        let [from, len] = block.changes.map(|value| value as usize);
        let mut left = self.changes.get(from..from.checked_add(len)?)?;
        Some(core::iter::from_fn(move || {
            if left.is_empty() {
                return None;
            }
            let run = left
                .split_at_checked(RUN_HEADER_LEN)
                .and_then(|(head, rest)| {
                    let (bytes, rest) = rest.split_at_checked(word(head, 4) as usize)?;
                    Some((word(head, 0) as usize, bytes, rest))
                });
            left = run.map_or(&[], |(_, _, rest)| rest);
            Some(run.map(|(at, bytes, _)| (at, bytes)))
        }))
    }

    /// Where in a block its last change ends; 0 for one without.
    pub fn changes_end(&self, block: &BlockEntry) -> usize {
        let runs = self.runs(block).into_iter().flatten().flatten();
        runs.map(|(at, bytes)| at.saturating_add(bytes.len()))
            .max()
            .unwrap_or(0)
    }

    /// Lays a block's changes over its stored bytes in `bundle`, its bundle's; the second time takes them away again.
    /// Refused, with some of them laid, when they reach past the bundle.
    pub fn change(&self, block: &BlockEntry, bundle: &mut [u8]) -> Result<(), Error> {
        let stored = bundle
            .get_mut(block.offset as usize..)
            .ok_or(Error::Short)?;
        for run in self.runs(block).ok_or(Error::Short)? {
            let (at, changes) = run.ok_or(Error::Short)?;
            let to = (stored.get_mut(at..))
                .and_then(|to| to.get_mut(..changes.len()))
                .ok_or(Error::Short)?;
            to.iter_mut()
                .zip(changes)
                .for_each(|(to, change)| *to ^= change);
        }
        Ok(())
    }

    /// Whether render visual `visual` is among the bake's occluders.
    pub fn occludes(&self, visual: u32) -> bool {
        visual < self.visuals && self.occluders[visual as usize / 8] >> (visual % 8) & 1 != 0
    }

    /// The sizes of the map's tables: every block's records.
    pub fn totals(&self) -> Counts {
        // `parse` summed them.
        self.blocks().fold(Counts::default(), |sum, block| {
            sum.and(block.counts).unwrap_or(sum)
        })
    }
}

/// A surface of a block's placed model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// The model's level of detail, 0 the most detailed.
    pub lod: u8,
    /// Its place in the level's list of surfaces.
    pub place: u16,
    pub triangles: u32,
}

impl Surface {
    pub fn bytes(&self) -> [u8; SURFACE_LEN] {
        let mut out = [0; SURFACE_LEN];
        out[0] = self.lod;
        out[2..4].copy_from_slice(&self.place.to_le_bytes());
        out[4..].copy_from_slice(&self.triangles.to_le_bytes());
        out
    }
}

impl BlockSizes {
    pub fn counts(&self) -> Counts {
        Counts {
            surfaces: self.surfaces,
            triangles: self.triangles,
            charts: self.charts,
            tiles: self.tiles,
        }
    }
}

/// A block's sizes, for `ao-bake` to write its header from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockSizes {
    pub surfaces: u32,
    pub triangles: u32,
    pub charts: u32,
    pub tiles: u32,
    pub fine: [u16; 2],
    pub coarse: [u16; 2],
}

impl BlockSizes {
    /// The bytes of a BC4 image of `size` (8 a block of 4 x 4).
    fn bc4(size: [u16; 2]) -> usize {
        usize::from(size[0] / 4) * usize::from(size[1] / 4) * 8
    }

    /// The block's parts after its header: the surfaces, the three tables, the four images; `None` for sizes no
    /// block has (an image's side not a multiple of 4, or past a page and not in whole pages).
    fn parts(&self) -> Option<[usize; 8]> {
        let sides = [self.fine, self.coarse].iter().all(|&size| {
            let origin = Place {
                page: 0,
                at: [0, 0],
            };
            size.iter().all(|side| side % 4 == 0) && strips(origin, size, 32).is_some()
        });
        sides.then_some([
            (self.surfaces as usize).checked_mul(SURFACE_LEN)?,
            (self.triangles as usize).checked_mul(4)?,
            (self.charts as usize).checked_mul(16)?,
            (self.tiles as usize).checked_mul(16)?,
            Self::bc4(self.fine),
            2 * Self::bc4(self.coarse),
            Self::bc4(self.coarse),
            2 * Self::bc4(self.coarse),
        ])
    }

    /// The whole block's length.
    pub fn len(&self) -> Option<usize> {
        self.parts()?
            .iter()
            .try_fold(BLOCK_HEADER_LEN, |sum, &part| sum.checked_add(part))
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn header(&self, id: Id) -> Option<[u8; BLOCK_HEADER_LEN]> {
        let mut out = [0; BLOCK_HEADER_LEN];
        out[..16].copy_from_slice(&id);
        out[16..20].copy_from_slice(&u32::try_from(self.len()?).ok()?.to_le_bytes());
        for (at, value) in [self.surfaces, self.triangles, self.charts, self.tiles]
            .into_iter()
            .enumerate()
        {
            out[20 + 4 * at..24 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        for (at, value) in self.fine.into_iter().chain(self.coarse).enumerate() {
            out[36 + 2 * at..38 + 2 * at].copy_from_slice(&value.to_le_bytes());
        }
        Some(out)
    }
}

/// A block of a bundle, parsed: its parts are known to be whole and its records to stay inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block<'a> {
    pub id: Id,
    pub sizes: BlockSizes,
    surfaces: &'a [u8],
    triangles: &'a [u8],
    charts: &'a [u8],
    tiles: &'a [u8],
    /// BC4, the fine image.
    pub fine: &'a [u8],
    /// BC5, the blocked directions.
    pub blocked: &'a [u8],
    /// BC4, the open share by the faces alone.
    pub open: &'a [u8],
    /// BC6H, the received share's tint.
    pub tint: &'a [u8],
}

fn words4(bytes: &[u8]) -> [u32; 4] {
    [
        word(bytes, 0),
        word(bytes, 4),
        word(bytes, 8),
        word(bytes, 12),
    ]
}

impl<'a> Block<'a> {
    /// The block at the front of `bytes`, and the bytes after it.
    pub fn parse(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Error> {
        let header = bytes.get(..BLOCK_HEADER_LEN).ok_or(Error::Short)?;
        let mut id = [0; 16];
        id.copy_from_slice(&header[..16]);
        let sizes = BlockSizes {
            surfaces: word(header, 20),
            triangles: word(header, 24),
            charts: word(header, 28),
            tiles: word(header, 32),
            fine: [half(header, 36), half(header, 38)],
            coarse: [half(header, 40), half(header, 42)],
        };
        let parts = sizes.parts().ok_or(Error::Layout)?;
        if sizes.len() != Some(word(header, 16) as usize) {
            return Err(Error::Layout);
        }
        let mut rest = &bytes[BLOCK_HEADER_LEN..];
        let mut part = |len: usize| -> Result<&'a [u8], Error> {
            let (front, back) = rest.split_at_checked(len).ok_or(Error::Short)?;
            rest = back;
            Ok(front)
        };
        let block = Self {
            id,
            sizes,
            surfaces: part(parts[0])?,
            triangles: part(parts[1])?,
            charts: part(parts[2])?,
            tiles: part(parts[3])?,
            fine: part(parts[4])?,
            blocked: part(parts[5])?,
            open: part(parts[6])?,
            tint: part(parts[7])?,
        };
        let inside = |tile: Tile| {
            let fits = |place: Place, points: Points, image: [u16; 2]| {
                let at = [place.at[0], place.page * PAGE + place.at[1]];
                place.at[1] + u32::from(points.size[1]) <= PAGE
                    && (0..2).all(|axis| {
                        at[axis] + u32::from(points.size[axis]) <= u32::from(image[axis])
                            && u32::from(points.origin[axis]) + u32::from(points.size[axis])
                                <= TILE + 2
                    })
            };
            u32::from(tile.level) < 8
                && fits(tile.fine, tile.fine_points, sizes.fine)
                && fits(tile.coarse, tile.coarse_points, sizes.coarse)
        };
        let sound = block
            .surfaces()
            .map(|surface| u64::from(surface.triangles))
            .sum::<u64>()
            == u64::from(sizes.triangles)
            && block
                .triangles()
                .all(|record| record == BAKED || (1..=sizes.charts).contains(&(record & !BOTH)))
            && sizes.charts < BOTH
            && block.tiles().all(inside)
            && block.charts().all(|chart| match chart {
                Chart::One { tile, .. } => inside(tile),
                Chart::Table {
                    across,
                    down,
                    first,
                    ..
                } => {
                    u64::from(across) * u64::from(down) + u64::from(first) <= u64::from(sizes.tiles)
                }
            });
        if sound {
            Ok((block, rest))
        } else {
            Err(Error::Layout)
        }
    }

    pub fn surfaces(&self) -> impl ExactSizeIterator<Item = Surface> + 'a {
        self.surfaces
            .chunks_exact(SURFACE_LEN)
            .map(|entry| Surface {
                lod: entry[0],
                place: half(entry, 2),
                triangles: word(entry, 4),
            })
    }

    /// The triangles' records: 0, or the block's chart + 1.
    pub fn triangles(&self) -> impl ExactSizeIterator<Item = u32> + 'a {
        self.triangles.chunks_exact(4).map(|record| word(record, 0))
    }

    pub fn charts(&self) -> impl ExactSizeIterator<Item = Chart> + 'a {
        self.charts
            .chunks_exact(16)
            .map(|record| Chart::of_words(words4(record)))
    }

    pub fn tiles(&self) -> impl ExactSizeIterator<Item = Tile> + 'a {
        self.tiles
            .chunks_exact(16)
            .map(|record| Tile::of_words(words4(record)))
    }
}

fn word_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// The families of pixel programs the G-buffer stage draws models, grass, particles and terrain with: each must write the
/// triangle's record into the fourth target (the pack surface-id, shaders/surface_id_pack.py).
pub const RECORDING: [&str; 5] = [
    "gbuffer_pass",
    "gbuffer_spec_aa",
    "gbuffer_nomaterial_pass",
    "terrain_gbuffer_pass",
    "terrain_gbuffer_spec_aa",
];

/// Whether a pixel program (DXBC) writes the triangle's record with the side it is seen from: its output signature has an
/// element `SV_Target` of index 3 at register 3, and its last instruction before the `ret` is the `xor` into it (the pack
/// surface-id's edit; its first version wrote the record alone). A container that does not read does not. The game
/// asks this of every G-buffer pixel program it makes.
pub fn writes_record(program: &[u8]) -> bool {
    /// `xor o3.x, r.x, v.x` begins with these; it is seven words, and the `ret` one.
    const XOR: [u32; 3] = [0x0700_0057, 0x0010_2012, 3];
    let chunk = |tag: &[u8; 4]| {
        (0..word_at(program, 28)? as usize).find_map(|chunk| {
            let at = word_at(program, 32 + 4 * chunk)? as usize;
            let data = at.checked_add(8)?;
            (program.get(at..data - 4)? == tag)
                .then(|| program.get(data..data.checked_add(word_at(program, at + 4)? as usize)?))?
        })
    };
    let turned = || {
        let code = chunk(b"SHDR")?;
        let from = code.len().checked_sub(4 * 8)?;
        Some((0..3).all(|at| word_at(code, from + 4 * at) == Some(XOR[at])))
    };
    let found = (|| {
        if program.get(..4)? != b"DXBC" {
            return None;
        }
        let data = chunk(b"OSGN")?;
        for element in 0..word_at(data, 0)? as usize {
            let entry = 8 + 24 * element;
            let name = data
                .get(word_at(data, entry)? as usize..)?
                .split(|&byte| byte == 0)
                .next()?;
            if name.eq_ignore_ascii_case(b"SV_Target")
                && word_at(data, entry + 4)? == 3
                && word_at(data, entry + 16)? == 3
            {
                return turned();
            }
        }
        Some(false)
    })();
    found == Some(true)
}

/// A bundle's first [`BUNDLE_HEADER_LEN`] bytes.
pub fn bundle_header(blocks: u32) -> [u8; BUNDLE_HEADER_LEN] {
    let mut out = [0; BUNDLE_HEADER_LEN];
    out[..8].copy_from_slice(&BUNDLE_MAGIC);
    out[8..12].copy_from_slice(&BUNDLE_VERSION.to_le_bytes());
    out[12..].copy_from_slice(&blocks.to_le_bytes());
    out
}

/// The block of a bundle's bytes that starts at `offset` (an index's [`BlockEntry::offset`]).
pub fn block_at(bundle: &[u8], offset: u32) -> Result<Block<'_>, Error> {
    let header = bundle.get(..BUNDLE_HEADER_LEN).ok_or(Error::Short)?;
    if header[..8] != BUNDLE_MAGIC {
        return Err(Error::Magic);
    }
    match word(header, 8) {
        BUNDLE_VERSION => {}
        other => return Err(Error::Version(other)),
    }
    let from = bundle
        .get(offset as usize..)
        .filter(|_| offset as usize >= BUNDLE_HEADER_LEN)
        .ok_or(Error::Short)?;
    Block::parse(from).map(|(block, _)| block)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    fn tile(x: u32) -> Tile {
        Tile {
            level: 3,
            fine: Place {
                page: 0,
                at: [x, 2],
            },
            fine_points: Points {
                origin: [1, 2],
                size: [3, 2],
            },
            coarse: Place {
                page: 0,
                at: [0, 0],
            },
            coarse_points: Points {
                origin: [0, 0],
                size: [2, 2],
            },
        }
    }

    #[test]
    fn records_pack_into_their_words_and_back() {
        let one = Chart::One {
            axis: 2,
            tile: tile(5),
        };
        assert_eq!(Chart::of_words(one.words()), one);
        let table = Chart::Table {
            axis: 1,
            origin: [-7, 12],
            across: 300,
            down: 2,
            first: 9,
        };
        assert_eq!(Chart::of_words(table.words()), table);
        assert_eq!(Tile::of_words(tile(4000).words()), tile(4000));
        // Placed in a project: the tile's rectangles move by the images' places, a table's first record by the base.
        let fine = Place {
            page: 3,
            at: [90, 4000],
        };
        let coarse = Place {
            page: 1,
            at: [8, 8],
        };
        let Some(Chart::One { tile: moved, .. }) = one.placed(fine, coarse, 50) else {
            panic!()
        };
        assert_eq!(
            (moved.fine, moved.coarse, moved.level),
            (
                Place {
                    page: 3,
                    at: [95, 4002]
                },
                coarse,
                3
            )
        );
        assert_eq!(
            table.placed(fine, coarse, 50),
            Some(Chart::Table {
                axis: 1,
                origin: [-7, 12],
                across: 300,
                down: 2,
                first: 59
            })
        );
        assert_eq!(
            Chart::One {
                axis: 0,
                tile: tile(4090)
            }
            .placed(fine, coarse, 0),
            None
        );
    }

    /// A block of one surface of two triangles in one chart with one tile, its images 8 x 4 and 4 x 4.
    fn block() -> Vec<u8> {
        let sizes = BlockSizes {
            surfaces: 1,
            triangles: 2,
            charts: 1,
            tiles: 0,
            fine: [8, 4],
            coarse: [4, 4],
        };
        let mut bytes = sizes.header([9; 16]).unwrap().to_vec();
        bytes.extend_from_slice(
            &Surface {
                lod: 1,
                place: 4,
                triangles: 2,
            }
            .bytes(),
        );
        for record in [1 | BOTH, BAKED] {
            bytes.extend_from_slice(&record.to_le_bytes());
        }
        for word in (Chart::One {
            axis: 2,
            tile: tile(5),
        })
        .words()
        {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.extend((0..16 + 16 + 8 + 16).map(|at| at as u8));
        assert_eq!(bytes.len(), sizes.len().unwrap());
        bytes
    }

    #[test]
    fn a_bundles_block_reads_back_and_a_broken_one_is_refused() {
        let mut bundle = bundle_header(1).to_vec();
        bundle.extend_from_slice(&block());
        let read = block_at(&bundle, BUNDLE_HEADER_LEN as u32).unwrap();
        assert_eq!(
            (
                read.id,
                read.sizes.fine,
                read.fine.len(),
                read.blocked.len(),
                read.open.len(),
                read.tint.len()
            ),
            ([9; 16], [8, 4], 16, 16, 8, 16)
        );
        assert_eq!(
            read.surfaces().collect::<Vec<_>>(),
            [Surface {
                lod: 1,
                place: 4,
                triangles: 2
            }]
        );
        assert_eq!(read.triangles().collect::<Vec<_>>(), [1 | BOTH, BAKED]);
        assert_eq!(
            read.charts().collect::<Vec<_>>(),
            [Chart::One {
                axis: 2,
                tile: tile(5)
            }]
        );
        assert_eq!(
            block_at(&bundle[..bundle.len() - 1], BUNDLE_HEADER_LEN as u32),
            Err(Error::Short)
        );
        assert_eq!(block_at(&bundle, 4), Err(Error::Short));
        // A triangle of a chart the block does not have, or of none; a rectangle past the image.
        let at = BUNDLE_HEADER_LEN + BLOCK_HEADER_LEN + SURFACE_LEN;
        for chart in [0, 2] {
            let mut broken = bundle.clone();
            broken[at] = chart;
            assert_eq!(
                block_at(&broken, BUNDLE_HEADER_LEN as u32),
                Err(Error::Layout)
            );
        }
        let mut broken = bundle.clone();
        broken[at + 8 + 4] = 6;
        assert_eq!(
            block_at(&broken, BUNDLE_HEADER_LEN as u32),
            Err(Error::Layout)
        );
    }

    #[test]
    fn a_program_writes_the_record_when_its_output_signature_has_the_fourth_target() {
        // A container of two chunks, OSGN with `targets` elements SV_Target 0.. at registers 0.., and a code that
        // ends as the pack's second version leaves it, or its first (an `ld` into the target).
        let program = |targets: u32, turned: bool| {
            let mut osgn = Vec::new();
            osgn.extend_from_slice(&targets.to_le_bytes());
            osgn.extend_from_slice(&8u32.to_le_bytes());
            let names = 8 + 24 * targets;
            for index in 0..targets {
                for value in [names, index, 0, 3, index, 0x0E01] {
                    osgn.extend_from_slice(&value.to_le_bytes());
                }
            }
            osgn.extend_from_slice(b"SV_Target\0\0\0");
            let mut bytes = b"DXBC".to_vec();
            bytes.extend_from_slice(&[0; 16]);
            let code: &[u32] = if turned {
                &[
                    0x40,
                    10,
                    0x0700_0057,
                    0x0010_2012,
                    3,
                    0x0010_000a,
                    0,
                    0x0010_101a,
                    2,
                    0x0100_003e,
                ]
            } else {
                &[
                    0x40,
                    10,
                    0x0700_002d,
                    0x0010_2012,
                    3,
                    0x0010_1006,
                    2,
                    0x0010_7e46,
                    126,
                    0x0100_003e,
                ]
            };
            let second = 40 + 8 + osgn.len() as u32;
            for value in [1u32, second + 8 + 4 * code.len() as u32, 2, 40, second] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(b"OSGN");
            bytes.extend_from_slice(&(osgn.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&osgn);
            bytes.extend_from_slice(b"SHDR");
            bytes.extend_from_slice(&(4 * code.len() as u32).to_le_bytes());
            code.iter()
                .for_each(|word| bytes.extend_from_slice(&word.to_le_bytes()));
            bytes
        };
        assert!(writes_record(&program(4, true)));
        assert!(!writes_record(&program(4, false)));
        assert!(!writes_record(&program(3, true)));
        assert!(!writes_record(&program(4, true)[..60]));
        assert!(!writes_record(b"not a program"));
    }

    #[test]
    fn a_blocks_changes_make_another_block_of_it_and_go_again() {
        let mut bundle = bundle_header(1).to_vec();
        bundle.extend_from_slice(&block());
        let stored = bundle.clone();
        // The id, and two bytes of the fine image.
        let fine = (BLOCK_HEADER_LEN + SURFACE_LEN + 2 * 4 + 16) as u32;
        let mut changes = Vec::new();
        for (at, bytes) in [(0, [0xFF; 16].as_slice()), (fine + 3, &[1, 2])] {
            changes.extend_from_slice(&u32::to_le_bytes(at));
            changes.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            changes.extend_from_slice(bytes);
        }
        let entry = BlockEntry {
            visual: 0,
            position: [0.0; 3],
            bundle: 0,
            offset: BUNDLE_HEADER_LEN as u32,
            fine: Place::of_word(0),
            coarse: Place::of_word(0),
            counts: Counts::default(),
            model: [0; 8],
            changes: [0, changes.len() as u32],
        };
        let file = |entry: BlockEntry, changes: &[u8]| {
            let header = IndexHeader {
                geometry: [3; 16],
                spacing: 0.05,
                step: 8.0,
                near: [[0.0; 3]; 2],
                fine_pages: 1,
                coarse_pages: 1,
                visuals: 1,
                bundles: 1,
                blocks: 1,
                full: 1.0,
                reach: 2.0,
                changes: changes.len() as u32,
            };
            let (id, len) = ([1; 16], stored.len() as u32);
            let parts: [&[u8]; 5] = [
                &header.bytes(),
                &BundleEntry { id, len }.bytes(),
                &entry.bytes(),
                &[1],
                changes,
            ];
            parts.concat()
        };
        let bytes = file(entry, &changes);
        let index = Index::parse(&bytes).unwrap();
        let read = index.blocks().next().unwrap();
        assert_eq!(read, entry);
        assert_eq!(index.changes_end(&read), fine as usize + 5);
        index.change(&read, &mut bundle).unwrap();
        let other = block_at(&bundle, read.offset).unwrap();
        assert_eq!(
            (other.id, &other.fine[..6]),
            ([9 ^ 0xFF; 16], &[0, 1, 2, 3 ^ 1, 4 ^ 2, 5][..])
        );
        index.change(&read, &mut bundle).unwrap();
        assert_eq!(bundle, stored);
        // Changes that end inside a run, that the index does not hold, or that reach past the bundle.
        for broken in [[0, 20], [0, 30], [8, changes.len() as u32]] {
            let entry = BlockEntry {
                changes: broken,
                ..entry
            };
            assert_eq!(
                Index::parse(&file(entry, &changes)),
                Err(Error::Layout),
                "{broken:?}"
            );
        }
        let short = bundle.len() - 60;
        assert_eq!(index.change(&read, &mut bundle[..short]), Err(Error::Short));
        assert_eq!(Index::parse(&bytes[..bytes.len() - 1]), Err(Error::Short));
        assert_eq!(
            Index::parse(&[bytes.as_slice(), &[0]].concat()),
            Err(Error::Long)
        );
    }

    #[test]
    fn an_index_reads_back_and_names_only_what_it_has() {
        let header = IndexHeader {
            geometry: [3; 16],
            spacing: 0.05,
            step: 8.0,
            near: [[-1.0, 0.0, -2.0], [5.0, 6.0, 7.0]],
            fine_pages: 6,
            coarse_pages: 1,
            visuals: 10,
            bundles: 1,
            blocks: 1,
            full: 1.0,
            reach: 2.0,
            changes: 0,
        };
        let occludes: Vec<bool> = (0..10).map(|visual| visual == 0 || visual == 9).collect();
        let counts = Counts {
            surfaces: 2,
            triangles: 300,
            charts: 20,
            tiles: 4,
        };
        let entry = BlockEntry {
            visual: 9,
            position: [1.0, 2.0, 3.0],
            bundle: 0,
            offset: 16,
            fine: Place {
                page: 5,
                at: [4, 8],
            },
            coarse: Place {
                page: 0,
                at: [0, 4],
            },
            counts,
            model: [7; 8],
            changes: [0, 0],
        };
        let file = |entry: BlockEntry| {
            let mut bytes = header.bytes().to_vec();
            bytes.extend_from_slice(
                &BundleEntry {
                    id: [1; 16],
                    len: 4000,
                }
                .bytes(),
            );
            bytes.extend_from_slice(&entry.bytes());
            bytes.extend(occluder_bits(&occludes));
            bytes
        };
        let bytes = file(entry);
        let index = Index::parse(&bytes).unwrap();
        assert_eq!(
            (
                index.spacing,
                index.near[1],
                index.fine_pages,
                index.visuals
            ),
            (0.05, [5.0, 6.0, 7.0], 6, 10)
        );
        assert_eq!(
            index.bundles().collect::<Vec<_>>(),
            [BundleEntry {
                id: [1; 16],
                len: 4000
            }]
        );
        assert_eq!(index.blocks().collect::<Vec<_>>(), [entry]);
        assert_eq!(index.totals(), counts);
        assert_eq!(
            (0..12)
                .map(|visual| index.occludes(visual))
                .collect::<Vec<_>>(),
            [occludes.as_slice(), &[false; 2]].concat()
        );
        // A block is of a visual the project has, an occluder or not (a fixture).
        assert_eq!(
            Index::parse(&file(BlockEntry { visual: 3, ..entry }))
                .map(|index| index.blocks().len()),
            Ok(1)
        );
        assert_eq!(
            Index::parse(&file(BlockEntry {
                visual: 10,
                ..entry
            })),
            Err(Error::Layout)
        );
        assert_eq!(
            Index::parse(&file(BlockEntry { bundle: 1, ..entry })),
            Err(Error::Layout)
        );
        assert_eq!(
            Index::parse(&file(BlockEntry {
                fine: Place {
                    page: 6,
                    at: [0, 0]
                },
                ..entry
            })),
            Err(Error::Layout)
        );
        assert_eq!(Index::parse(&bytes[..bytes.len() - 1]), Err(Error::Short));
    }
}
