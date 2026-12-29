//! How much of a man the map's leaves and grass hide from an eye.
//!
//! A plant the map draws is in the bullet mesh (`mapdata::sight`), which is all the bots' sight and the bullets know, with its
//! trunk at most, but for a few hedges: a bot sees and shoots through its leaves, a player's eye is stopped by them. The game
//! has no rule for it (`default.player`'s `stealth_params` hold stance and sound factors only). [`Leaves::hidden`] tells the
//! share of a body that leaves and grass (`grass.rs`) stand before; what a bot makes of it is `think.rs`'s.
//!
//! `bot-leaves.bin`, made from the game's data by `scripts/foliage-volumes/foliage_volumes.py`, holds per project the leaves of
//! every plant the map draws, trees too, as cells of [`CELL_M`]: how much of a line a metre of the cell stops ([`Plants`]).
//! Hidden is what leaves and grass stop of three lines from the eye, to the thighs, the chest and the head ([`LINES`]). Measured
//! against the leaves as the client draws them on 29,667 looks of live matches: 1.0 % of them are called at least half hidden
//! where under 30 % is, 1.4 % the other way round.
//!
//! Like the route table the file is private data read from the mapdata folder (`SRP_BOT_LEAVES` names another file; empty or
//! `off`: none, and no leaf hides anyone). A project it does not list, or a folder without it, is an error, never a map
//! without leaves: the server does not play such a map against bots (`match_server::v026g::bot_map_files`). A map with no
//! plants is listed with no cells. A release's file is checked before it ships (`foliage_volumes.py --check`).

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mapdata::Vec3;

use super::grass::Grass;

/// The file's name in the mapdata folder (`SRP_MAPDATA_DIR`), read when
/// `SRP_BOT_LEAVES` is unset.
pub const DEFAULT_FILE: &str = "bot-leaves.bin";

/// A line to a body ends at his chest, metres over his feet.
pub(super) const CHEST_M: f32 = 1.2;

/// The lines to a body: where each ends, by the body's height, and the share of him it stands for.
const LINES: [(f32, f32); 3] = [(0.25, 0.40), (0.60, 0.35), (0.92, 0.25)];
/// The lines for unalarmed mission guards, who only inspect chest and head (down-weights ankle/knee-high grass).
const UPPER_LINES: [(f32, f32); 3] = [(0.25, 0.10), (0.60, 0.50), (0.92, 0.40)];

/// A body's height, metres, standing and crouched (the hit model's head: 1.68 and 1.22).
const STANDING_M: f32 = 1.7;
const CROUCHED_M: f32 = 1.2;

/// The leaves this near before him, metres, do not hide him: they are round him, and as much behind as before.
const ROUND_HIM_M: f32 = 0.25;

/// What the file's density and a metre of grass weigh ([`stopped`]). By the density alone (1.0) and 0.2 for the grass the share
/// comes nearest to what is drawn, but its mistakes hide men who are seen twice as often as the other way round; so both weigh
/// less, and a bot errs on the side of seeing.
const LEAF_WEIGHT: f32 = 0.8;
const GRASS_WEIGHT: f32 = 0.15;

/// The side of a cell, metres, and of a brick, cells.
const CELL_M: f32 = 0.5;
const BRICK: i32 = 8;

/// The density a metre that a cell's byte 255 stands for; a byte `b` is `(b / 255)^2` of it.
const DENSEST: f32 = 8.0;

/// A point on the face between two cells is read this far past it, metres.
const PAST_M: f32 = 1e-3;

/// The file's first bytes and its version.
const MAGIC: &[u8] = b"SRPLEAVE";
const VERSION: u32 = 1;

/// Where a file of what hides a man comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// The variable (`SRP_BOT_LEAVES`) names a file.
    Set(PathBuf),
    /// The variable unset, and the mapdata folder has the file (`bot-leaves.bin`).
    Default(PathBuf),
    /// The variable empty or `off`, or unset with no file in the mapdata folder.
    None,
}

impl Source {
    /// `var` is `SRP_BOT_LEAVES`, `mapdata` the mapdata folder.
    pub(crate) fn choose(var: Option<&OsStr>, mapdata: Option<&Path>) -> Self {
        Self::choose_file(var, mapdata, DEFAULT_FILE)
    }

    /// The same for another file of the mapdata folder (`bot-grass.json`):
    /// `var` names one, empty or `off` none, unset the folder's `file`.
    pub fn choose_file(var: Option<&OsStr>, mapdata: Option<&Path>, file: &str) -> Self {
        match var {
            Some(var) if var.is_empty() || var == "off" => Self::None,
            Some(var) => Self::Set(PathBuf::from(var)),
            None => match mapdata.map(|dir| dir.join(file)) {
                Some(path) if path.is_file() => Self::Default(path),
                _ => Self::None,
            },
        }
    }
}

/// The leaves file of a match: the one `var` (`SRP_BOT_LEAVES`) names, else the mapdata folder's; `None` where the variable is
/// empty or `off`. The folder's is given whether it is there or not: one that is missing fails to load, with its name.
pub(crate) fn file(var: Option<&OsStr>, mapdata: &Path) -> Option<PathBuf> {
    match Source::choose(var, Some(mapdata)) {
        Source::Set(path) | Source::Default(path) => Some(path),
        Source::None if var.is_none() => Some(mapdata.join(DEFAULT_FILE)),
        Source::None => None,
    }
}

/// What hides a man on the match's map ([module](self)); the default hides nobody.
#[derive(Clone, Debug, Default)]
pub(crate) struct Leaves {
    plants: Arc<Plants>,
    grass: Arc<Grass>,
    /// What [`Leaves::hiding`] says of every man.
    #[cfg(test)]
    told: Option<f32>,
}

impl Leaves {
    pub(crate) fn new(plants: Arc<Plants>, grass: Arc<Grass>) -> Self {
        Self {
            plants,
            grass,
            #[cfg(test)]
            told: None,
        }
    }

    /// TEST ONLY: leaves that hide `share` of everybody.
    #[cfg(test)]
    pub(crate) fn hiding(share: f32) -> Self {
        Self { told: Some(share), ..Self::default() }
    }

    /// The share of the body standing (or crouched) at `feet` that leaves and grass hide from `eye`: 0 nothing, 1 all of him.
    /// Walls and smoke are not asked.
    pub(super) fn hidden(&self, eye: Vec3, feet: Vec3, crouched: bool) -> f32 {
        self.hidden_with(eye, feet, crouched, &LINES)
    }

    /// Like [`Self::hidden`], but down-weights the thigh/leg ray for unalarmed mission guards who check chest and head only.
    pub(super) fn hidden_upper(&self, eye: Vec3, feet: Vec3, crouched: bool) -> f32 {
        self.hidden_with(eye, feet, crouched, &UPPER_LINES)
    }

    fn hidden_with(&self, eye: Vec3, feet: Vec3, crouched: bool, lines: &[(f32, f32); 3]) -> f32 {
        #[cfg(test)]
        if let Some(share) = self.told {
            return share;
        }
        let tall = if crouched { CROUCHED_M } else { STANDING_M };
        lines
            .iter()
            .map(|&(height, share)| {
                let to = feet + Vec3::new(0.0, height * tall, 0.0);
                share * stopped(self.plants.crossed(eye, to), self.grass.metres(eye, to))
            })
            .sum()
    }
}

/// The share of a line that `leaves` (density times metres) and `grass` (metres) stop.
fn stopped(leaves: f32, grass: f32) -> f32 {
    1.0 - (-(LEAF_WEIGHT * leaves + GRASS_WEIGHT * grass)).exp()
}

/// One map's leaves: cells of [`CELL_M`] in bricks of [`BRICK`] a side, only the bricks that hold any and only their cells with
/// leaves (1 MB a map as a rule, 4 at most).
#[derive(Debug, Default)]
pub(crate) struct Plants {
    /// The first column of bricks, x and z, and how many there are each way.
    low: [i32; 2],
    wide: [i32; 2],
    /// Where each column's bricks begin in `bricks`, by x, then z; one more at the end.
    columns: Vec<u32>,
    /// By x, z and y.
    bricks: Vec<Brick>,
    /// A byte a cell with leaves, brick by brick ([`DENSEST`]).
    cells: Vec<u8>,
}

/// A brick with leaves.
#[derive(Clone, Copy, Debug)]
struct Brick {
    y: i16,
    /// Where its cells begin in [`Plants::cells`].
    first: u32,
    /// Its cells with leaves: a word an x, in it the bit `z * 8 + y`.
    words: [u64; BRICK as usize],
    /// How many there are in the words before each.
    before: [u16; BRICK as usize],
}

impl Brick {
    /// Where the cell (x, y, z in the brick) lies in [`Plants::cells`]; none without leaves.
    fn index(&self, [x, y, z]: [usize; 3]) -> Option<usize> {
        let bit = 1u64 << (z * BRICK as usize + y);
        let word = self.words[x];
        (word & bit != 0).then(|| self.first as usize + usize::from(self.before[x]) + (word & (bit - 1)).count_ones() as usize)
    }
}

impl Plants {
    /// `project`'s leaves in the file at `path`; an error when the file does not list it. Reads its map only.
    pub(crate) fn load(path: &Path, project: &str) -> Result<Self, String> {
        opened(path, |file| Self::read(file, project))
    }

    fn read(mut file: impl Read + Seek, project: &str) -> Result<Self, String> {
        let index = Index::read(&mut file)?;
        let Some(&(_, map)) = index.projects.iter().find(|(name, _)| name == project) else {
            return Err(format!("it does not list {project}, whose bots would see through the leaves (scripts/foliage-volumes)"));
        };
        let &Packed { at, packed, whole } = index.maps.get(map as usize).ok_or_else(|| format!("{project} has map {map} of {}", index.maps.len()))?;
        let failed = |error: std::io::Error| format!("the leaves of {project}: {error}");
        file.seek(SeekFrom::Start(at)).map_err(failed)?;
        let mut bytes = Vec::new();
        // One byte more than it should have is enough to tell a wrong map.
        let mut map = flate2::read::ZlibDecoder::new(file.take(u64::from(packed))).take(u64::from(whole) + 1);
        map.read_to_end(&mut bytes).map_err(failed)?;
        if bytes.len() != whole as usize {
            return Err(format!("the leaves of {project} are {} bytes, not {whole}", bytes.len()));
        }
        Self::of(&bytes).map_err(|why| format!("the leaves of {project}: {why}"))
    }

    /// A map as the file has it (`leaf_cells.packed`): the numbers of bricks and cells; the bricks' x, z and y; their bits; the cells.
    fn of(bytes: &[u8]) -> Result<Self, String> {
        let mut bytes = Bytes(bytes);
        let (bricks, cells) = (bytes.u32()? as usize, bytes.u32()? as usize);
        let mut places = [bytes.take(2 * bricks)?, bytes.take(2 * bricks)?, bytes.take(2 * bricks)?]
            .map(|raw| raw.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])));
        let places: Vec<[i16; 3]> = std::iter::from_fn(|| Some([places[0].next()?, places[1].next()?, places[2].next()?])).collect();
        let bits = bytes.take(64 * bricks)?;
        let cells = bytes.take(cells)?.to_vec();
        if !bytes.0.is_empty() {
            return Err(format!("{} bytes too many", bytes.0.len()));
        }
        if places.windows(2).any(|two| two[0] >= two[1]) {
            return Err("its bricks are not in order".into());
        }
        let bounds = |k: usize| {
            let all = || places.iter().map(|place| i32::from(place[k]));
            (all().min().unwrap_or(0), all().max().unwrap_or(-1))
        };
        let ((x0, x1), (z0, z1)) = (bounds(0), bounds(1));
        let mut plants = Self {
            low: [x0, z0],
            wide: [x1 - x0 + 1, z1 - z0 + 1],
            columns: Vec::new(),
            bricks: Vec::with_capacity(bricks),
            cells,
        };
        let mut first = 0u32;
        for (&[x, z, y], bits) in places.iter().zip(bits.chunks_exact(64)) {
            let column = ((i32::from(x) - x0) * plants.wide[1] + i32::from(z) - z0) as usize;
            plants.columns.resize(column + 1, plants.bricks.len() as u32);
            let mut brick = Brick { y, first, words: [0; BRICK as usize], before: [0; BRICK as usize] };
            let mut sum = 0;
            for (k, word) in bits.chunks_exact(8).enumerate() {
                brick.words[k] = word.iter().rev().fold(0, |all, &byte| all << 8 | u64::from(byte));
                brick.before[k] = sum;
                sum += brick.words[k].count_ones() as u16;
            }
            first += u32::from(sum);
            plants.bricks.push(brick);
        }
        if first as usize != plants.cells.len() {
            return Err(format!("{} cells, its bricks have {first}", plants.cells.len()));
        }
        plants.columns.resize((plants.wide[0] * plants.wide[1]) as usize + 1, plants.bricks.len() as u32);
        Ok(plants)
    }

    fn brick(&self, [x, y, z]: [i32; 3]) -> Option<&Brick> {
        let (x, z) = (x - self.low[0], z - self.low[1]);
        if x < 0 || z < 0 || x >= self.wide[0] || z >= self.wide[1] {
            return None;
        }
        let column = (x * self.wide[1] + z) as usize;
        let column = &self.bricks[self.columns[column] as usize..self.columns[column + 1] as usize];
        column.iter().find(|brick| i32::from(brick.y) == y)
    }

    fn density(&self, brick: &Brick, cell: [i32; 3]) -> f32 {
        let place = cell.map(|c| c.rem_euclid(BRICK) as usize);
        brick.index(place).map_or(0.0, |at| {
            let share = f32::from(self.cells[at]) / 255.0;
            share * share * DENSEST
        })
    }

    /// The leaves on the line `from`-`to`, up to [`ROUND_HIM_M`] before its end: the density of each cell it crosses times the
    /// metres it runs in it. From cell to cell, and over a brick without leaves in one step.
    fn crossed(&self, from: Vec3, to: Vec3) -> f32 {
        let length = (to - from).length();
        let end = length - ROUND_HIM_M;
        if self.bricks.is_empty() || end <= 0.0 {
            return 0.0;
        }
        let way = (to - from) * (1.0 / length);
        let (from, way) = ([from.x, from.y, from.z], [way.x, way.y, way.z]);
        // How far along the line it leaves the box `place` of `side` metres.
        let left = |place: [i32; 3], side: f32| {
            (0..3).fold(f32::INFINITY, |at, k| {
                if way[k].abs() < 1e-6 {
                    return at;
                }
                let face = if way[k] > 0.0 { place[k] + 1 } else { place[k] };
                at.min((face as f32 * side - from[k]) / way[k])
            })
        };
        let (mut at, mut sum) = (0.0f32, 0.0f32);
        let mut inside: Option<([i32; 3], Option<&Brick>)> = None;
        while at < end {
            let cell: [i32; 3] = std::array::from_fn(|k| ((from[k] + way[k] * (at + PAST_M)) / CELL_M).floor() as i32);
            let place = cell.map(|c| c.div_euclid(BRICK));
            let brick = match inside {
                Some((last, brick)) if last == place => brick,
                _ => self.brick(place),
            };
            inside = Some((place, brick));
            let next = match brick {
                None => left(place, CELL_M * BRICK as f32),
                Some(_) => left(cell, CELL_M),
            }
            .max(at + PAST_M)
            .min(end);
            if let Some(brick) = brick {
                sum += self.density(brick, cell) * (next - at);
            }
            at = next;
        }
        sum
    }
}

/// `read` of the file at `path`; an error names it.
fn opened<T>(path: &Path, read: impl FnOnce(BufReader<File>) -> Result<T, String>) -> Result<T, String> {
    let file = File::open(path).map_err(|error| error.to_string());
    file.and_then(|file| read(BufReader::new(file))).map_err(|why| format!("{}: {why}", path.display()))
}

/// The projects the file at `path` lists.
pub(crate) fn listed(path: &Path) -> Result<Vec<String>, String> {
    let index = opened(path, |mut file| Index::read(&mut file))?;
    Ok(index.projects.into_iter().map(|(name, _)| name).collect())
}

/// The file's head: its projects, each with the number of its map (projects whose plants stand alike share one), and its maps.
struct Index {
    projects: Vec<(String, u32)>,
    maps: Vec<Packed>,
}

/// Where a map lies in the file, and its bytes there (zlib) and unpacked.
struct Packed {
    at: u64,
    packed: u32,
    whole: u32,
}

impl Index {
    fn read(file: &mut (impl Read + Seek)) -> Result<Self, String> {
        if bytes(file, MAGIC.len())? != MAGIC {
            return Err("not a file of leaves".into());
        }
        let version = number(file)?;
        if version != VERSION {
            return Err(format!("version {version} (this reads {VERSION})"));
        }
        let (projects, maps) = (number(file)?, number(file)?);
        let projects = (0..projects)
            .map(|_| {
                let size = bytes(file, 2)?;
                let name = bytes(file, usize::from(u16::from_le_bytes([size[0], size[1]])))?;
                Ok((String::from_utf8(name).map_err(|error| error.to_string())?, number(file)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let sizes = (0..maps).map(|_| Ok((number(file)?, number(file)?))).collect::<Result<Vec<_>, String>>()?;
        let mut at = file.stream_position().map_err(|error| error.to_string())?;
        let maps = sizes
            .into_iter()
            .map(|(packed, whole)| {
                let map = Packed { at, packed, whole };
                at += u64::from(packed);
                map
            })
            .collect();
        // Whoever reads the head alone ([`listed`]) is told of a file cut short in its maps.
        let size = file.seek(SeekFrom::End(0)).map_err(|error| error.to_string())?;
        if size != at {
            return Err(format!("{size} bytes, its maps end at {at}"));
        }
        Ok(Self { projects, maps })
    }
}

/// The next `count` bytes of the file.
fn bytes(file: &mut impl Read, count: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0; count];
    file.read_exact(&mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn number(file: &mut impl Read) -> Result<u32, String> {
    let mut four = [0; 4];
    file.read_exact(&mut four).map_err(|error| error.to_string())?;
    Ok(u32::from_le_bytes(four))
}

/// Bytes read from the front.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or_else(|| format!("it ends {} bytes short", count - self.0.len()))?;
        self.0 = rest;
        Ok(taken)
    }

    fn u32(&mut self) -> Result<u32, String> {
        let four = self.take(4)?;
        Ok(u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{Cursor, Write as _};

    /// A map's bytes with these cells (x, y, z) and their bytes, as `leaf_cells.packed` writes them.
    fn packed(cells: &[([i32; 3], u8)]) -> Vec<u8> {
        let mut bricks = BTreeMap::<[i32; 3], BTreeMap<usize, u8>>::new();
        for &([x, y, z], byte) in cells {
            let place = [x, z, y].map(|c| c.div_euclid(BRICK));
            let [x, z, y] = [x, z, y].map(|c| c.rem_euclid(BRICK) as usize);
            bricks.entry(place).or_default().insert(x * 64 + z * 8 + y, byte);
        }
        let mut out = Vec::new();
        out.extend((bricks.len() as u32).to_le_bytes());
        out.extend((cells.len() as u32).to_le_bytes());
        for k in 0..3 {
            out.extend(bricks.keys().flat_map(|place| (place[k] as i16).to_le_bytes()));
        }
        for cells in bricks.values() {
            let mut bits = [0u8; 64];
            for bit in cells.keys() {
                bits[bit / 8] |= 1 << (bit % 8);
            }
            out.extend(bits);
        }
        out.extend(bricks.values().flat_map(|cells| cells.values()));
        out
    }

    /// A file of these projects, each with a map of its own.
    fn file_of(projects: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for n in [VERSION, projects.len() as u32, projects.len() as u32] {
            out.extend(n.to_le_bytes());
        }
        for (k, (name, _)) in projects.iter().enumerate() {
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(name.bytes());
            out.extend((k as u32).to_le_bytes());
        }
        let maps: Vec<Vec<u8>> = projects
            .iter()
            .map(|(_, cells)| {
                let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                packer.write_all(cells).unwrap();
                packer.finish().unwrap()
            })
            .collect();
        for (map, (_, cells)) in maps.iter().zip(projects) {
            out.extend((map.len() as u32).to_le_bytes());
            out.extend((cells.len() as u32).to_le_bytes());
        }
        out.extend(maps.concat());
        out
    }

    fn leaves(cells: &[([i32; 3], u8)]) -> Leaves {
        Leaves::new(Arc::new(Plants::of(&packed(cells)).unwrap()), Arc::default())
    }

    /// Cells of density `(byte / 255)^2 * 8` in a wall across x, from `x` on `thick` cells deep and `y` high.
    fn wall(x: i32, thick: i32, y: std::ops::Range<i32>, byte: u8) -> Vec<([i32; 3], u8)> {
        (x..x + thick).flat_map(|x| y.clone().flat_map(move |y| (-6..6).map(move |z| ([x, y, z], byte)))).collect()
    }

    /// The same numbers as `test_foliage_volumes.py`'s: the script writes what this reads.
    const FROM_THE_SCRIPT: &str = "0200000003000000ffff0000ffff000000000000000000000000000000000000000000000000000000000000000000000000000000000000\
        0000000000000000000000000000000000000000000000000000008001000000000000000100000000000000000000000000000000000000\
        000000000000000000000000000000000000000000000000000000000000000000000000ff5a2d";

    #[test]
    fn a_map_the_script_wrote_is_read_cell_by_cell() {
        let bytes: Vec<u8> = (0..FROM_THE_SCRIPT.len() / 2).map(|k| u8::from_str_radix(&FROM_THE_SCRIPT[2 * k..2 * k + 2], 16).unwrap()).collect();
        let plants = Plants::of(&bytes).unwrap();
        let at = |cell: [i32; 3]| plants.brick(cell.map(|c| c.div_euclid(BRICK))).map_or(0.0, |brick| plants.density(brick, cell));
        assert_eq!(at([-1, 7, -1]), DENSEST);
        assert!((at([0, 0, 0]) - DENSEST * (90.0f32 / 255.0).powi(2)).abs() < 1e-5);
        assert!((at([1, 0, 0]) - DENSEST * (45.0f32 / 255.0).powi(2)).abs() < 1e-5);
        assert_eq!((at([0, 1, 0]), at([2, 0, 0]), at([-1, 6, -1]), at([80, 0, 0])), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(bytes, packed(&[([-1, 7, -1], 255), ([0, 0, 0], 90), ([1, 0, 0], 45)]));
    }

    /// A line counts each cell by the metres it runs in it.
    #[test]
    fn a_line_counts_the_leaves_it_crosses_by_their_metres() {
        // 2 m of density 2 (half of 255, squared, of 8), 10 m off.
        let l = leaves(&wall(20, 4, 0..8, 128));
        let density = DENSEST * (128.0f32 / 255.0).powi(2);
        let along = |from: Vec3, to: Vec3| l.plants.crossed(from, to);
        assert!((along(Vec3::new(0.0, 1.0, 0.1), Vec3::new(20.0, 1.0, 0.1)) - 2.0 * density).abs() < 1e-3);
        // The way back, over it, beside it, short of it.
        assert!((along(Vec3::new(20.0, 1.0, 0.1), Vec3::new(0.0, 1.0, 0.1)) - 2.0 * density).abs() < 1e-3);
        assert_eq!(along(Vec3::new(0.0, 4.5, 0.1), Vec3::new(20.0, 4.5, 0.1)), 0.0);
        assert_eq!(along(Vec3::new(0.0, 1.0, 3.5), Vec3::new(20.0, 1.0, 3.5)), 0.0);
        assert_eq!(along(Vec3::new(0.0, 1.0, 0.1), Vec3::new(9.0, 1.0, 0.1)), 0.0);
        // He stands in it, a metre deep: the last 25 cm before him do not count.
        assert!((along(Vec3::new(0.0, 1.0, 0.1), Vec3::new(11.0, 1.0, 0.1)) - 0.75 * density).abs() < 1e-3);
    }

    /// Cell to cell is what a walk in small steps finds, on lines of all directions over bricks full, thin and empty.
    #[test]
    fn a_line_finds_what_small_steps_find() {
        let mut seed = 12345u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let mut cells = BTreeMap::new();
        for _ in 0..4000 {
            let near = |v: f32| ((v * v - 0.3) * 60.0) as i32;
            cells.insert([near(next()), near(next()) / 3, near(next())], 1 + (next() * 200.0) as u8);
        }
        let cells: Vec<_> = cells.into_iter().collect();
        let l = leaves(&cells);
        let of: BTreeMap<_, _> = cells.iter().copied().collect();
        for _ in 0..300 {
            let mut point = || Vec3::new(next() * 50.0 - 15.0, next() * 12.0 - 4.0, next() * 50.0 - 15.0);
            let (a, b) = (point(), point());
            let length = (b - a).length();
            let steps = ((length - ROUND_HIM_M) / 0.002) as u32;
            let sum: f64 = (0..steps)
                .map(|k| {
                    let p = a + (b - a) * ((k as f32 + 0.5) * 0.002 / length);
                    let cell = [p.x, p.y, p.z].map(|v| (v / CELL_M).floor() as i32);
                    of.get(&cell).map_or(0.0, |&byte| f64::from(DENSEST) * (f64::from(byte) / 255.0).powi(2) * 0.002)
                })
                .sum();
            let found = f64::from(l.plants.crossed(a, b));
            assert!((found - sum).abs() < 0.02 + 0.02 * sum, "{a:?} {b:?}: {found} {sum}");
        }
    }

    /// Thick leaves hide him whole, half as high only his legs, and none hide nothing.
    #[test]
    fn each_line_hides_its_share_of_him() {
        let (eye, feet) = (Vec3::new(0.0, 1.6, 0.1), Vec3::new(20.0, 0.0, 0.1));
        assert_eq!(leaves(&[]).hidden(eye, feet, false), 0.0);
        assert_eq!(Leaves::hiding(0.6).hidden(eye, feet, false), 0.6);
        assert!(leaves(&wall(30, 4, 0..8, 255)).hidden(eye, feet, false) > 0.99);
        // Under 1 m, 5 m before him: the line to his thighs (0.43 m) and no other.
        let low = leaves(&wall(30, 4, 0..2, 255));
        assert!((low.hidden(eye, feet, false) - LINES[0].1).abs() < 0.01);
        // Crouched he is behind it but for his head.
        assert!((low.hidden(eye, feet, true) - (LINES[0].1 + LINES[1].1)).abs() < 0.01);
        // One metre of density 1: exp(-0.8) gets through each line.
        let thin = leaves(&wall(30, 2, 0..8, 90)).hidden(eye, feet, false);
        let density = DENSEST * (90.0f32 / 255.0).powi(2);
        assert!((thin - (1.0 - (-LEAF_WEIGHT * density).exp())).abs() < 0.01, "{thin}");
    }

    /// Grass is asked with the leaves, and hides him by its metres.
    #[test]
    fn grass_hides_him_with_the_leaves() {
        let path = std::env::temp_dir().join(format!("srp-leaves-grass-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"version":1,"levels":{"level_01":{"cells":[[10,0,0.0,150,3],[11,0,0.0,150,3]]}}}"#).unwrap();
        let grass = Arc::new(Grass::load(&path, "level_01/day_2").unwrap());
        std::fs::remove_file(&path).unwrap();
        let (eye, feet) = (Vec3::new(0.0, 0.5, 0.5), Vec3::new(20.0, 0.0, 0.5));
        let alone = Leaves::new(Arc::default(), grass.clone()).hidden(eye, feet, true);
        // 2 m of it, give or take a step of the grass's own sampling.
        let near = |share: f32, leaves: f32| stopped(leaves, 1.7) < share && share < stopped(leaves, 2.3);
        assert!(near(alone, 0.0), "{alone}");
        let plants = Arc::new(Plants::of(&packed(&wall(30, 2, 0..8, 90))).unwrap());
        let both = Leaves::new(plants, grass).hidden(eye, feet, true);
        assert!(near(both, DENSEST * (90.0f32 / 255.0).powi(2)), "{both}");
    }

    /// Not listed is an error with the project's name; listed with no plants is a map without leaves.
    #[test]
    fn a_project_the_file_does_not_list_is_an_error() {
        let (some, none) = (packed(&wall(30, 1, 0..1, 9)), packed(&[]));
        let file = file_of(&[("level_01/day_2", &some), ("level_03/day_2", &none)]);
        assert_eq!(Plants::read(Cursor::new(&file), "level_01/day_2").unwrap().cells.len(), 12);
        let empty = Plants::read(Cursor::new(&file), "level_03/day_2").unwrap();
        assert_eq!(empty.crossed(Vec3::ZERO, Vec3::new(50.0, 0.0, 0.0)), 0.0);
        assert!(Plants::read(Cursor::new(&file), "level_09/day_2").unwrap_err().contains("does not list level_09/day_2"));
        let path = std::env::temp_dir().join(format!("srp-leaves-{}.bin", std::process::id()));
        std::fs::write(&path, &file).unwrap();
        assert_eq!(listed(&path).unwrap(), ["level_01/day_2", "level_03/day_2"]);
        for wrong in [&file[..file.len() - 1], &[&file[..], b"x"].concat()] {
            std::fs::write(&path, wrong).unwrap();
            assert!(listed(&path).unwrap_err().contains("its maps end at"), "the head is whole, a map is not");
        }
        std::fs::remove_file(&path).unwrap();
        assert!(listed(&path).unwrap_err().contains("srp-leaves-"), "a missing file is named");
    }

    /// Every file cut short, one of another version and one that is something else are refused; none panics.
    #[test]
    fn a_broken_file_is_refused() {
        let cells = packed(&wall(30, 1, 0..1, 9));
        let file = file_of(&[("a", &cells)]);
        for end in 0..file.len() {
            assert!(Plants::read(Cursor::new(&file[..end]), "a").is_err(), "cut at {end}");
        }
        for end in 0..cells.len() {
            assert!(Plants::of(&cells[..end]).is_err(), "a map cut at {end}");
        }
        let mut other = file.clone();
        other[MAGIC.len()] = 2;
        assert!(Plants::read(Cursor::new(&other), "a").unwrap_err().contains("version 2"));
        assert!(Plants::read(Cursor::new(b"{\"version\": 1, \"projects\": {}}"), "a").unwrap_err().contains("not a file of leaves"));
        let mut more = cells.clone();
        *more.last_mut().unwrap() = 1;
        more.push(1);
        assert!(Plants::of(&more).is_err(), "bytes left over");
    }

    /// The file is read from the mapdata folder unless `SRP_BOT_LEAVES` says otherwise: a path, or empty or `off` for none. The
    /// folder's that is missing is still named, so that it is an error and not a match without leaves.
    #[test]
    fn the_file_is_the_mapdata_folders_unless_the_variable_says_otherwise() {
        let with = std::env::temp_dir().join(format!("srp-leaves-source-{}", std::process::id()));
        let without = with.join("empty");
        std::fs::create_dir_all(&without).unwrap();
        let default = with.join(DEFAULT_FILE);
        std::fs::write(&default, file_of(&[])).unwrap();
        assert_eq!(Source::choose(None, Some(&with)), Source::Default(default.clone()));
        assert_eq!(Source::choose(None, Some(&without)), Source::None);
        assert_eq!(Source::choose(None, None), Source::None);
        assert_eq!(file(None, &with), Some(default.clone()));
        assert_eq!(file(None, &without), Some(without.join(DEFAULT_FILE)));
        for off in ["", "off"] {
            assert_eq!(Source::choose(Some(OsStr::new(off)), Some(&with)), Source::None);
            assert_eq!(file(Some(OsStr::new(off)), &with), None);
        }
        let elsewhere = Some(OsStr::new("/elsewhere/leaves.bin"));
        assert_eq!(Source::choose(elsewhere, Some(&with)), Source::Set("/elsewhere/leaves.bin".into()));
        assert_eq!(file(elsewhere, &with), Some("/elsewhere/leaves.bin".into()));
        std::fs::remove_file(&default).unwrap();
        std::fs::remove_dir(&without).unwrap();
        std::fs::remove_dir(&with).unwrap();
    }

    /// The cost of a question on a real map (`SRP_BOT_LEAVES`, `MK_PROJECT`, default Rudnya): men 20, 50 and 100 m from eyes at
    /// random over its plants. `cargo test -p match-server --release leaves_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement; needs SRP_BOT_LEAVES"]
    fn leaves_cost() {
        let path = std::env::var_os("SRP_BOT_LEAVES").expect("SRP_BOT_LEAVES");
        let project = std::env::var("MK_PROJECT").unwrap_or("level_01/day_2".into());
        let started = std::time::Instant::now();
        let plants = Arc::new(Plants::load(Path::new(&path), &project).unwrap());
        let loaded = started.elapsed().as_secs_f64() * 1e3;
        let mut seed = 99u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let eyes: Vec<Vec3> = (0..20_000)
            .map(|_| {
                let column = (next() * (plants.columns.len() - 1) as f32) as usize;
                let brick = &plants.bricks[(next() * plants.bricks.len() as f32) as usize];
                let (x, z) = (column as i32 / plants.wide[1] + plants.low[0], column as i32 % plants.wide[1] + plants.low[1]);
                Vec3::new(x as f32, f32::from(brick.y), z as f32) * (CELL_M * BRICK as f32)
            })
            .collect();
        println!("{project}: {} bricks, {} cells, loaded in {loaded:.1} ms", plants.bricks.len(), plants.cells.len());
        let l = Leaves::new(plants, Arc::default());
        for far in [20.0f32, 50.0, 100.0] {
            let started = std::time::Instant::now();
            let sum: f32 = eyes
                .iter()
                .enumerate()
                .map(|(k, &eye)| {
                    let angle = k as f32;
                    l.hidden(eye, eye + Vec3::new(angle.cos() * far, -1.6, angle.sin() * far), k % 2 == 0)
                })
                .sum();
            let us = started.elapsed().as_secs_f64() * 1e6 / eyes.len() as f64;
            println!("leaves_cost: {far:.0} m: {us:.2} us a question (hidden {:.3} on average)", sum / eyes.len() as f32);
        }
    }
}
