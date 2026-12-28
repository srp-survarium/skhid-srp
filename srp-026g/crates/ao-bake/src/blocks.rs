//! Blocks: a placed model's texels and records as the files hold them (`ao_grid::surface`), and the store of
//! bundles a level's projects share.
//!
//! A block is made of the model's charts alone: its rectangles are packed into images of its own, its records
//! count its own charts and tiles. Two projects that place the model among the same surroundings make the same
//! bytes, and the store keeps them once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ao_grid::surface::{self, BUNDLE_HEADER_LEN, BlockSizes, Id, PAGE, Place, Points, Surface};
use sha2::{Digest, Sha256};

use crate::bc6h::{bc6h, half};
use crate::bvh::Sides;
use crate::charts::{Chart, Counts, MOST_MEMORY, Rect, Texel, Tile, pack};
use crate::packing;
use crate::scene::Placed;
use crate::texels::Values;

#[derive(Debug)]
pub enum Error {
    /// A placed model whose rectangles do not fit the most pages an image has.
    TooLarge {
        visual: u32,
        texels: u64,
    },
    /// A project over the pages the records name or over [`MOST_MEMORY`].
    TooMuch {
        pages: [u32; 2],
        bytes: u64,
    },
    Io(std::io::Error),
    /// A bundle of the store that does not read.
    Store(PathBuf, ao_grid::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { visual, texels } => write!(
                f,
                "render visual {visual}'s {texels} texels do not fit an image of {PAGE} x {ROWS}"
            ),
            Self::TooMuch {
                pages: [fine, coarse],
                bytes,
            } => write!(
                f,
                "the project's surface takes {fine} fine and {coarse} coarse pages, {:.1} MB of video memory with its tables: over {PAGES} pages of a kind or {:.1} MB; nothing was baked",
                *bytes as f64 / 1e6,
                MOST_MEMORY as f64 / 1e6
            ),
            Self::Io(error) => write!(f, "{error}"),
            Self::Store(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// One 4 x 4 block of BC4: the two ends (the highest value first: the mode of eight steps) and each texel's step.
fn bc4_block(texels: [u8; 16]) -> [u8; 8] {
    let (high, low) = texels.iter().fold((0u8, 255u8), |(high, low), &value| {
        (high.max(value), low.min(value))
    });
    let mut out = [high, low, 0, 0, 0, 0, 0, 0];
    if high == low {
        return out;
    }
    // Step k of 0..=7 from the high end is index 0, 2, 3, 4, 5, 6, 7, 1.
    let mut bits = 0u64;
    let span = u32::from(high - low);
    for (at, &value) in texels.iter().enumerate() {
        let step = (u32::from(high - value) * 7 + span / 2) / span;
        let index = match step {
            0 => 0,
            7 => 1,
            step => u64::from(step) + 1,
        };
        bits |= index << (3 * at);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// A `width` x `height` image (multiples of 4) of one value a texel, as BC4.
pub fn bc4(image: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width / 4 * (height / 4) * 8);
    for by in (0..height).step_by(4) {
        for bx in (0..width).step_by(4) {
            let texels = core::array::from_fn(|at| image[(by + at / 4) * width + bx + at % 4]);
            out.extend_from_slice(&bc4_block(texels));
        }
    }
    out
}

/// What BC4 gives back for a block, for the tests and the error it makes.
pub fn bc4_decode(block: [u8; 8]) -> [u8; 16] {
    let (high, low) = (u32::from(block[0]), u32::from(block[1]));
    let mut bits = [0u8; 8];
    bits[..6].copy_from_slice(&block[2..]);
    let bits = u64::from_le_bytes(bits);
    core::array::from_fn(|at| {
        let index = (bits >> (3 * at) & 7) as u32;
        let value = match index {
            0 => high,
            1 => low,
            // The eight-step mode (high > low): index k is (8 - k) parts high and (k - 1) parts low, of 7.
            index if high > low => ((8 - index) * high + (index - 1) * low) / 7,
            index if index < 6 => ((6 - index) * high + (index - 1) * low) / 5,
            6 => 0,
            _ => 255,
        };
        value as u8
    })
}

/// Places rectangles in a strip `width` wide, rows of the tallest first; each one's corner, and the strip's height.
fn strip(sizes: &[[u32; 2]], width: u32) -> (Vec<[u32; 2]>, u32) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| {
        (
            std::cmp::Reverse(sizes[index][1]),
            std::cmp::Reverse(sizes[index][0]),
            index,
        )
    });
    let mut places = vec![[0, 0]; sizes.len()];
    let (mut x, mut y, mut row) = (0, 0, 0);
    for index in order {
        let [w, h] = sizes[index];
        if w == 0 || h == 0 {
            continue;
        }
        if x + w > width {
            y += row;
            (x, row) = (0, 0);
        }
        places[index] = [x, y];
        x += w;
        row = row.max(h);
    }
    (places, y + row)
}

/// An image of a block: its rectangles' corners in it, and its size, a multiple of 4 each way.
struct Image {
    places: Vec<[u32; 2]>,
    size: [u32; 2],
}

/// The most rows an image has: its height is a u16.
const ROWS: u32 = 15 * PAGE;

impl Image {
    /// One the rectangles `sizes` fit in: at most about twice as long one way as the other, or when that is more than a
    /// page, a page wide and as many pages high as they take, none across a page's line. Its width is a power of two,
    /// so that the pages take the images with no gap between them ([`in_pages`]). `None` past [`ROWS`].
    fn of(sizes: &[[u32; 2]]) -> Option<Self> {
        let area: u64 = sizes
            .iter()
            .map(|size| u64::from(size[0]) * u64::from(size[1]))
            .sum();
        let widest = sizes.iter().map(|size| size[0]).max().unwrap_or(0);
        let mut width = ((area as f64).sqrt() as u32)
            .max(widest)
            .max(4)
            .next_power_of_two()
            .min(PAGE);
        loop {
            let (places, height) = strip(sizes, width);
            if height <= PAGE {
                let size = [width, height.max(4).next_multiple_of(4)];
                return Some(Self { places, size });
            }
            if width == PAGE {
                break;
            }
            width = (width * 2).min(PAGE);
        }
        let (places, _) = pack(sizes);
        let places: Vec<[u32; 2]> = places
            .iter()
            .map(|place| [place.at[0], place.page * PAGE + place.at[1]])
            .collect();
        let rows = places.iter().zip(sizes).map(|(at, size)| at[1] + size[1]);
        let height = rows.max().unwrap_or(0).next_multiple_of(4);
        (height <= ROWS).then_some(Self {
            places,
            size: [PAGE, height],
        })
    }

    /// Where its rectangle `index` is, as a tile's record has it.
    fn place(&self, index: usize) -> Place {
        let [x, y] = self.places[index];
        Place {
            page: y / PAGE,
            at: [x, y % PAGE],
        }
    }
}

/// Where a placed model's texels go in its block's images: known from its charts, before any is baked.
pub struct Plan {
    /// The tiles with texels of their own: (chart, tile).
    own: Vec<(usize, usize)>,
    fine: Image,
    coarse: Image,
}

impl Plan {
    /// Of render visual `visual`, whose charts are `charts`; `None` for one with no texels.
    pub fn of(visual: u32, charts: &[Chart]) -> Result<Option<Self>, Error> {
        let own: Vec<(usize, usize)> = charts
            .iter()
            .enumerate()
            .flat_map(|(c, chart)| (0..chart.tiles.len()).map(move |t| (c, t)))
            .filter(|&(c, t)| charts[c].tiles[t].from.is_none())
            .collect();
        if own.is_empty() {
            return Ok(None);
        }
        let image = |rect: fn(&Tile) -> &Rect| {
            let sizes: Vec<[u32; 2]> = own
                .iter()
                .map(|&(c, t)| charts[c].held(rect(&charts[c].tiles[t])))
                .collect();
            Image::of(&sizes).ok_or_else(|| Error::TooLarge {
                visual,
                texels: sizes
                    .iter()
                    .map(|size| u64::from(size[0]) * u64::from(size[1]))
                    .sum(),
            })
        };
        let (fine, coarse) = (image(|tile| &tile.fine)?, image(|tile| &tile.coarse)?);
        Ok(Some(Self { own, fine, coarse }))
    }

    /// The fine and the coarse images' sizes.
    pub fn sizes(&self) -> [[u32; 2]; 2] {
        [self.fine.size, self.coarse.size]
    }
}

/// Copies a rectangle's values, each side's below the one before, into an image and marks its read texels.
fn blit<T: Copy>(
    image: &mut [T],
    used: &mut [bool],
    width: u32,
    at: [u32; 2],
    rect: &Rect,
    values: &[T],
) {
    let across = usize::from(rect.size[0]).max(1);
    for (from, &value) in values.iter().enumerate() {
        let (u, v) = ((from % across) as u32, (from / across) as u32);
        let to = ((at[1] + v) * width + at[0] + u) as usize;
        image[to] = value;
        used[to] = rect.texels[from % rect.texels.len()] != Texel::Unused;
    }
}

/// Gives the texels no read takes the value of a read one beside them (the one before in its row, else the one
/// after): a packed block then spans only values that are read.
fn spread<T: Copy>(image: &mut [T], used: &[bool], width: usize) {
    for (row, marks) in image.chunks_mut(width).zip(used.chunks(width)) {
        let mut last = None;
        for (texel, &mark) in row.iter_mut().zip(marks) {
            match (mark, last) {
                (true, _) => last = Some(*texel),
                (false, Some(value)) => *texel = value,
                (false, None) => {}
            }
        }
        let first = marks.iter().position(|&mark| mark);
        if let Some(first) = first {
            let value = row[first];
            row[..first].fill(value);
        }
    }
}

/// A placed model's block, whole: its bytes as a bundle holds them, and what a project's index says of it.
pub struct Block {
    pub visual: u32,
    pub id: Id,
    pub bytes: Vec<u8>,
    pub fine: [u32; 2],
    pub coarse: [u32; 2],
    pub counts: surface::Counts,
}

/// Places the blocks' images in pages of [`PAGE`]; returns each one's place and the number of pages. The widest come first,
/// each at a multiple of its width: widths are powers of two, so what is above one's columns ends at one height, and
/// only a page's end stays empty. One higher than a page starts a page and goes on over the next.
pub fn in_pages(sizes: &[[u32; 2]]) -> (Vec<Place>, u32) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| (std::cmp::Reverse(sizes[index]), index));
    let mut places = vec![
        Place {
            page: 0,
            at: [0, 0]
        };
        sizes.len()
    ];
    // Each page's used rows, by column of 4 texels.
    let mut used: Vec<Vec<u32>> = Vec::new();
    for index in order {
        let [width, height] = sizes[index];
        assert!(
            width.is_power_of_two() && (4..=PAGE).contains(&width),
            "an image {width} wide"
        );
        if height > PAGE {
            places[index].page = used.len() as u32;
            for part in 0..height.div_ceil(PAGE) {
                let rows = (height - part * PAGE).min(PAGE);
                used.push(vec![rows; (PAGE / 4) as usize]);
            }
            continue;
        }
        let columns = (width / 4) as usize;
        let room = used.iter().enumerate().find_map(|(page, used)| {
            used.chunks(columns)
                .enumerate()
                .map(|(at, chunk)| (chunk[0], at))
                .min()
                .filter(|&(rows, _)| rows + height <= PAGE)
                .map(|(rows, at)| (page, at, rows))
        });
        let (page, at, rows) = room.unwrap_or_else(|| {
            used.push(vec![0; (PAGE / 4) as usize]);
            (used.len() - 1, 0, 0)
        });
        used[page][at * columns..][..columns].fill(rows + height);
        places[index] = Place {
            page: page as u32,
            at: [at as u32 * width, rows],
        };
    }
    (places, used.len() as u32)
}

/// The most pages of a kind the records name.
const PAGES: u32 = 32;

/// A project's fine and coarse pages, known before any texel is baked. A project the game could not hold is refused.
pub fn pages(placed: &[Placed], charts: &[Chart], counts: &Counts) -> Result<[u32; 2], Error> {
    let mut sizes = [Vec::new(), Vec::new()];
    for own in charts
        .chunk_by(|a, b| placed[a.surface as usize].visual == placed[b.surface as usize].visual)
    {
        if let Some(plan) = Plan::of(placed[own[0].surface as usize].visual, own)? {
            for (sizes, size) in sizes.iter_mut().zip(plan.sizes()) {
                sizes.push(size);
            }
        }
    }
    let pages = sizes.map(|sizes| in_pages(&sizes).1);
    let bytes = counts.memory(pages);
    if pages.iter().any(|&pages| pages > PAGES) || bytes > MOST_MEMORY {
        return Err(Error::TooMuch { pages, bytes });
    }
    Ok(pages)
}

/// The block of render visual `visual`, whose solid surfaces are `placed[surfaces]` and whose charts are
/// `charts[first..]` up to the next visual's (the charts' `surface` says which); `None` for one with no texels.
pub fn of_visual(
    visual: u32,
    placed: &[Placed],
    surfaces: std::ops::Range<usize>,
    charts: &[Chart],
    first: usize,
    values: &[Vec<Values>],
) -> Result<Option<Block>, Error> {
    let Some(plan) = Plan::of(visual, charts)? else {
        return Ok(None);
    };
    let [fine_size, coarse_size] = plan.sizes();
    // The images.
    let mut fine = vec![0u8; (fine_size[0] * fine_size[1]) as usize];
    let mut fine_used = vec![false; fine.len()];
    let mut coarse = vec![[128u8, 128, 0]; (coarse_size[0] * coarse_size[1]) as usize];
    let mut coarse_used = vec![false; coarse.len()];
    let mut tint = vec![[half(1.0); 3]; coarse.len()];
    let mut records: HashMap<(usize, usize), surface::Tile> = HashMap::new();
    for (at, &(c, t)) in plan.own.iter().enumerate() {
        let (tile, held) = (&charts[c].tiles[t], &values[first + c][t]);
        blit(
            &mut fine,
            &mut fine_used,
            fine_size[0],
            plan.fine.places[at],
            &tile.fine,
            &held.fine,
        );
        blit(
            &mut coarse,
            &mut coarse_used,
            coarse_size[0],
            plan.coarse.places[at],
            &tile.coarse,
            &held.coarse,
        );
        blit(
            &mut tint,
            &mut coarse_used,
            coarse_size[0],
            plan.coarse.places[at],
            &tile.coarse,
            &held.tint,
        );
        let points = |rect: &Rect| Points {
            origin: rect.origin,
            size: rect.size,
        };
        records.insert(
            (c, t),
            surface::Tile {
                level: tile.level,
                fine: plan.fine.place(at),
                fine_points: points(&tile.fine),
                coarse: plan.coarse.place(at),
                coarse_points: points(&tile.coarse),
            },
        );
    }
    spread(&mut fine, &fine_used, fine_size[0] as usize);
    spread(&mut coarse, &coarse_used, coarse_size[0] as usize);
    spread(&mut tint, &coarse_used, coarse_size[0] as usize);
    // A tile's record: its own, or the one of the detailed level's tile it reads (a chart of this same model).
    let record = |c: usize, t: usize| match charts[c].tiles[t].from {
        None => records[&(c, t)],
        Some([other, tile]) => records[&(other as usize - first, tile as usize)],
    };
    let empty = surface::Tile {
        level: 0,
        fine: Place {
            page: 0,
            at: [0, 0],
        },
        fine_points: Points {
            origin: [0, 0],
            size: [0, 0],
        },
        coarse: Place {
            page: 0,
            at: [0, 0],
        },
        coarse_points: Points {
            origin: [0, 0],
            size: [0, 0],
        },
    };
    let (mut chart_records, mut tile_records) = (Vec::new(), Vec::new());
    for (c, chart) in charts.iter().enumerate() {
        chart_records.push(match chart.tiles.as_slice() {
            [_] => surface::Chart::One {
                axis: chart.axis,
                tile: record(c, 0),
            },
            tiles => {
                let bound = |axis: usize| {
                    tiles.iter().fold((i32::MAX, i32::MIN), |(min, max), tile| {
                        (min.min(tile.at[axis]), max.max(tile.at[axis]))
                    })
                };
                let ((u0, u1), (v0, v1)) = (bound(0), bound(1));
                let (across, down) = ((u1 - u0 + 1) as u32, (v1 - v0 + 1) as u32);
                let first_record = tile_records.len();
                tile_records.resize(first_record + (across * down) as usize, empty);
                for (t, tile) in tiles.iter().enumerate() {
                    tile_records[first_record
                        + ((tile.at[1] - v0) as u32 * across + (tile.at[0] - u0) as u32)
                            as usize] = record(c, t);
                }
                surface::Chart::Table {
                    axis: chart.axis,
                    origin: [u0, v0],
                    across,
                    down,
                    first: first_record as u32,
                }
            }
        });
    }
    // The triangles' records, a surface's after another's.
    let mut triangle_records = Vec::new();
    let mut surface_table = Vec::new();
    for index in surfaces {
        let surface = &placed[index];
        let base = triangle_records.len();
        triangle_records.resize(base + surface.count, surface::BAKED);
        for (c, chart) in charts
            .iter()
            .enumerate()
            .filter(|(_, chart)| chart.surface as usize == index)
        {
            let both = match chart.sides {
                Sides::Both => surface::BOTH,
                Sides::Front | Sides::Paint => 0,
            };
            for &triangle in &chart.triangles {
                triangle_records[base + triangle as usize] = both | (c as u32 + 1);
            }
        }
        surface_table.push(Surface {
            lod: surface.lod,
            place: surface.place,
            triangles: surface.count as u32,
        });
    }
    let sizes = BlockSizes {
        surfaces: surface_table.len() as u32,
        triangles: triangle_records.len() as u32,
        charts: chart_records.len() as u32,
        tiles: tile_records.len() as u32,
        fine: fine_size.map(|side| side as u16),
        coarse: coarse_size.map(|side| side as u16),
    };
    let mut body = Vec::new();
    for surface in &surface_table {
        body.extend_from_slice(&surface.bytes());
    }
    for record in &triangle_records {
        body.extend_from_slice(&record.to_le_bytes());
    }
    for word in chart_records
        .iter()
        .flat_map(|record| record.words())
        .chain(tile_records.iter().flat_map(|record| record.words()))
    {
        body.extend_from_slice(&word.to_le_bytes());
    }
    let plane =
        |image: &[[u8; 3]], lane: usize| image.iter().map(|texel| texel[lane]).collect::<Vec<u8>>();
    let (cw, ch) = (coarse_size[0] as usize, coarse_size[1] as usize);
    body.extend_from_slice(&bc4(&fine, fine_size[0] as usize, fine_size[1] as usize));
    // BC5 is two BC4 blocks a block, the first value's then the second's.
    for (u, v) in bc4(&plane(&coarse, 0), cw, ch)
        .chunks(8)
        .zip(bc4(&plane(&coarse, 1), cw, ch).chunks(8))
    {
        body.extend_from_slice(u);
        body.extend_from_slice(v);
    }
    body.extend_from_slice(&bc4(&plane(&coarse, 2), cw, ch));
    body.extend_from_slice(&bc6h(&tint, cw, ch));
    let mut hasher = Sha256::new();
    hasher.update(sizes.header([0; 16]).expect("images within a page"));
    hasher.update(&body);
    let mut id = [0; 16];
    id.copy_from_slice(&hasher.finalize()[..16]);
    let mut bytes = sizes.header(id).expect("images within a page").to_vec();
    bytes.extend_from_slice(&body);
    debug_assert_eq!(bytes.len(), sizes.len().unwrap());
    Ok(Some(Block {
        visual,
        id,
        bytes,
        fine: fine_size,
        coarse: coarse_size,
        counts: sizes.counts(),
    }))
}

fn hex(id: &Id) -> String {
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A bundle's file name in the store.
pub fn bundle_name(id: &Id) -> String {
    format!("{}.aobundle", hex(id))
}

/// A bundle's name for its file's bytes.
pub fn bundle_id(file: &[u8]) -> Id {
    let mut id = [0; 16];
    id.copy_from_slice(&Sha256::digest(file)[..16]);
    id
}

/// An unpacked bundle's blocks, one after another to its end: each one's id, where it starts and what records it has.
pub fn blocks_of(bundle: &[u8]) -> Result<Vec<(Id, u32, surface::BlockSizes)>, ao_grid::Error> {
    let mut blocks = Vec::new();
    let mut at = BUNDLE_HEADER_LEN;
    while at < bundle.len() {
        let block = surface::block_at(bundle, at as u32)?;
        blocks.push((block.id, at as u32, block.sizes));
        at += block.sizes.len().expect("a parsed block has a length");
    }
    Ok(blocks)
}

/// The bundles of a folder (`baked_ao/store`), and where each block they hold is.
pub struct Store {
    folder: PathBuf,
    /// A bundle's id and its file's length.
    bundles: Vec<(Id, u32)>,
    /// A block's bundle (an index into `bundles`) and where it starts in it.
    blocks: HashMap<Id, (usize, u32)>,
    /// The bundle being filled, not yet written.
    open: Vec<u8>,
    open_blocks: Vec<Id>,
    /// What this run added: blocks and their bytes.
    pub added: (usize, u64),
    pub reused: (usize, u64),
}

/// A bundle is closed once it holds this much.
const BUNDLE: usize = 4 << 20;

impl Store {
    /// Reads what the folder already holds.
    pub fn open(folder: &Path) -> Result<Self, Error> {
        std::fs::create_dir_all(folder)?;
        let mut store = Self {
            folder: folder.to_owned(),
            bundles: Vec::new(),
            blocks: HashMap::new(),
            open: Vec::new(),
            open_blocks: Vec::new(),
            added: (0, 0),
            reused: (0, 0),
        };
        let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "aobundle"))
            .collect();
        paths.sort();
        for path in paths {
            let file = std::fs::read(&path)?;
            (store.know(&file)).map_err(|error| Error::Store(path, error))?;
        }
        Ok(store)
    }

    /// The blocks of a bundle's `file` are the store's.
    fn know(&mut self, file: &[u8]) -> Result<Id, ao_grid::Error> {
        let blocks = packing::unpack(file).and_then(|bundle| blocks_of(&bundle))?;
        let (id, bundle) = (bundle_id(file), self.bundles.len());
        let placed = blocks.into_iter().map(|(id, at, _)| (id, (bundle, at)));
        self.blocks.extend(placed);
        self.bundles.push((id, file.len() as u32));
        Ok(id)
    }

    /// Takes a bundle's file into the store as it is.
    pub fn keep(&mut self, file: &[u8]) -> Result<(), Error> {
        let known = self.know(file);
        let id = known.map_err(|error| Error::Store(self.folder.clone(), error))?;
        std::fs::write(self.folder.join(bundle_name(&id)), file)?;
        Ok(())
    }

    fn close(&mut self) -> Result<(), Error> {
        if self.open_blocks.is_empty() {
            return Ok(());
        }
        let mut bytes = surface::bundle_header(self.open_blocks.len() as u32).to_vec();
        bytes.append(&mut self.open);
        let file = packing::pack(&bytes);
        let id = bundle_id(&file);
        std::fs::write(self.folder.join(bundle_name(&id)), &file)?;
        let bundle = self.bundles.len();
        self.bundles.push((id, file.len() as u32));
        for block in self.open_blocks.drain(..) {
            // Until now the block's bundle was the one being filled.
            self.blocks
                .get_mut(&block)
                .expect("an open block is known")
                .0 = bundle;
        }
        Ok(())
    }

    /// Keeps the block (once) and says where it is: a token to turn into a bundle after [`Store::finish`].
    pub fn put(&mut self, block: &Block) -> Result<(), Error> {
        if self.blocks.contains_key(&block.id) {
            self.reused = (self.reused.0 + 1, self.reused.1 + block.bytes.len() as u64);
            return Ok(());
        }
        if !self.open_blocks.is_empty() && self.open.len() + block.bytes.len() > BUNDLE {
            self.close()?;
        }
        self.blocks.insert(
            block.id,
            (usize::MAX, (BUNDLE_HEADER_LEN + self.open.len()) as u32),
        );
        self.open.extend_from_slice(&block.bytes);
        self.open_blocks.push(block.id);
        self.added = (self.added.0 + 1, self.added.1 + block.bytes.len() as u64);
        Ok(())
    }

    /// Whether a block is kept already.
    pub fn has(&self, id: &Id) -> bool {
        self.blocks.contains_key(id)
    }

    /// Writes the bundle being filled.
    pub fn finish(&mut self) -> Result<(), Error> {
        self.close()
    }

    /// Where a block put before the last [`Store::finish`] is: its bundle's id and its file's length, and its offset.
    pub fn find(&self, id: &Id) -> Option<((Id, u32), u32)> {
        let &(bundle, offset) = self.blocks.get(id)?;
        Some((*self.bundles.get(bundle)?, offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bc4_keeps_a_ramp_within_a_step() {
        let texels: [u8; 16] = core::array::from_fn(|at| 40 + 9 * at as u8);
        let back = bc4_decode(bc4_block(texels));
        // 135 over seven steps: no value is more than half a step (10) off.
        assert!(
            texels.iter().zip(&back).all(|(a, b)| a.abs_diff(*b) <= 10),
            "{back:?}"
        );
        assert_eq!((back[0], back[15]), (40, 175));
        assert_eq!(bc4_decode(bc4_block([77; 16])), [77; 16]);
        // An image of two blocks side by side.
        let image: Vec<u8> = (0..32)
            .map(|at| if at % 8 < 4 { 10 } else { 200 })
            .collect();
        let packed = bc4(&image, 8, 4);
        assert_eq!(
            (
                packed.len(),
                bc4_decode(packed[..8].try_into().unwrap()),
                bc4_decode(packed[8..].try_into().unwrap())
            ),
            (16, [10; 16], [200; 16])
        );
    }

    #[test]
    fn rectangles_fit_an_image_a_power_of_two_wide() {
        let sizes = [[100, 50], [30, 50], [60, 20], [0, 0], [130, 10]];
        let Image { places, size } = Image::of(&sizes).unwrap();
        assert!(size[0].is_power_of_two() && size[1] % 4 == 0 && size[0] >= 130);
        for (a, (pa, sa)) in places.iter().zip(&sizes).enumerate() {
            assert!(pa[0] + sa[0] <= size[0] && pa[1] + sa[1] <= size[1]);
            for (pb, sb) in places.iter().zip(&sizes).skip(a + 1) {
                let apart = pa[0] + sa[0] <= pb[0]
                    || pb[0] + sb[0] <= pa[0]
                    || pa[1] + sa[1] <= pb[1]
                    || pb[1] + sb[1] <= pa[1];
                assert!(apart || sa[0] == 0 || sb[0] == 0);
            }
        }
    }

    #[test]
    fn an_image_of_more_than_a_page_goes_on_over_the_next_and_no_rectangle_across_the_line() {
        // 31 by 31 of them fill a page.
        let sizes = vec![[130, 130]; 2 * 31 * 31 + 1];
        let image = Image::of(&sizes).unwrap();
        assert_eq!(image.size, [PAGE, 2 * PAGE + 132]);
        for (at, [x, y]) in image.places.iter().enumerate() {
            assert_eq!(y / PAGE, (y + 129) / PAGE, "{at}");
            assert_eq!(
                (image.place(at).page, image.place(at).at),
                (y / PAGE, [*x, y % PAGE])
            );
        }
        // Beside a smaller block's: the small one goes under the large one's last part.
        let (places, pages) = in_pages(&[[256, 300], image.size]);
        assert_eq!((places[1].page, places[1].at, pages), (0, [0, 0], 3));
        assert_eq!((places[0].page, places[0].at), (2, [0, 132]));
        assert!(Image::of(&vec![[130, 130]; 16 * 31 * 31]).is_none());
    }

    #[test]
    fn images_fill_the_pages_with_none_over_another() {
        let sizes: Vec<[u32; 2]> = (0..600u32)
            .map(|at| [4 << (at * 7 % 11), 4 + 4 * (at * 37 % 400)])
            .chain([[PAGE, PAGE + 40], [PAGE, 3000]])
            .collect();
        let (places, pages) = in_pages(&sizes);
        let mut taken = vec![vec![false; (PAGE * PAGE / 16) as usize]; pages as usize];
        for (place, [width, height]) in places.iter().zip(&sizes) {
            for y in (0..*height).step_by(4) {
                let (page, y) = (place.page + y / PAGE, (place.at[1] + y % PAGE) / 4);
                for x in place.at[0] / 4..(place.at[0] + width) / 4 {
                    let at = &mut taken[page as usize][(y * PAGE / 4 + x) as usize];
                    assert!(!std::mem::replace(at, true));
                }
            }
        }
        let texels: u32 = sizes.iter().map(|size| size[0] * size[1]).sum();
        assert!(pages <= texels.div_ceil(PAGE * PAGE) + 1, "{pages} pages");
    }
}
