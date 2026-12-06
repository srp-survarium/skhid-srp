//! Client-report kind 7: a match's per-second performance record (client
//! patch 286, `docs/notes/perf-readout.md`, "Sent: the record"), every
//! second of the match as the game's `srp_perf.<start>.log` holds it, sent
//! once at the match's end beside its summary (kind 6) by a game whose
//! player ticked the launcher's "Measure performance". The server assembles
//! the parts, refuses the whole record on anything wrong and stores it as a
//! file of its own (match-server `perf_records`).
//!
//! ```text
//! each part:  u8 rows  [part 0: head]  rows x row
//! head (16):  u8 version (1)  u8 revision  u8 renderer  u8 preset (0..=10, FFh none)
//!             u16 width  u16 height (both 0: unknown)  u8 settings[6]  u16 seconds
//! row (13):   u16 fps (<= 2000)  u16 frame time, tenths of a ms  u16 worst frame ms (<= 60000)
//!             u8 render %  u8 game %  u8 GPU wait %  u8 in Present % (each <= 100)
//!             u16 video memory MiB (0 unknown)  u8 limit (0..=8) | 80h a drop
//! ```
//! Little-endian; the head's fields are the summary's (`perf_report`). Part
//! 0 holds the first [`FIRST_ROWS`] seconds, every other part [`PART_ROWS`],
//! the last the rest: every part but the last is full, so the seconds alone
//! give the parts ([`parts_for`]). At most [`MAX_SECONDS`] seconds (78 min):
//! a longer match's record is its first ones.

use core::num::NonZeroU16;

use crate::perf_report::{MAX_FPS, MAX_WORST_MS, Preset, Renderer, Resolution, Settings};

/// This format's version.
pub const VERSION: u8 = 1;
/// A row's bytes.
pub const ROW: usize = 13;
/// The head's bytes (part 0).
const HEAD: usize = 16;
/// A part's body at most: one carrier less the report's header.
pub(crate) const MAX_BODY: usize = 465;
/// The rows of part 0 and of each other part.
pub const FIRST_ROWS: usize = (MAX_BODY - 1 - HEAD) / ROW;
pub const PART_ROWS: usize = (MAX_BODY - 1) / ROW;
/// A record's seconds at most: its rows fit 64 KiB in the game (14 bytes a
/// row there), 134 carriers on the wire.
pub const MAX_SECONDS: u16 = 4680;
/// A record's parts at most.
pub const MAX_PARTS: u8 = parts_for(MAX_SECONDS);
/// A record's bytes at most, its head and rows (60 856).
pub const MAX_BYTES: usize = HEAD + MAX_SECONDS as usize * ROW;

const _: () = assert!(FIRST_ROWS == 34 && PART_ROWS == 35 && MAX_PARTS == 134);

/// The carriers a record of `seconds` (1..=[`MAX_SECONDS`]) goes in.
#[allow(clippy::arithmetic_side_effects)] // const: bounded by MAX_SECONDS
pub const fn parts_for(seconds: u16) -> u8 {
    let seconds = seconds as usize;
    if seconds <= FIRST_ROWS {
        1
    } else {
        (1 + (seconds - FIRST_ROWS).div_ceil(PART_ROWS)) as u8
    }
}

/// What limited a second's frame rate (the readout's verdict).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Limit {
    FrameCap,
    VideoMemory,
    Gpu,
    /// Held in Present under DXVK: the GPU or the vertical sync.
    GpuOrVsync,
    Vsync,
    /// A frame limit or vsync outside the game.
    Outside,
    GameThread,
    RenderThread,
    #[default]
    None,
}

impl Limit {
    /// Its letter in the game's file and the server's.
    pub fn letter(self) -> u8 {
        match self {
            Limit::FrameCap => b'C',
            Limit::VideoMemory => b'M',
            Limit::Gpu => b'G',
            Limit::GpuOrVsync => b'D',
            Limit::Vsync => b'V',
            Limit::Outside => b'O',
            Limit::GameThread => b'T',
            Limit::RenderThread => b'R',
            Limit::None => b'N',
        }
    }

    fn byte(self) -> u8 {
        match self {
            Limit::FrameCap => 0,
            Limit::VideoMemory => 1,
            Limit::Gpu => 2,
            Limit::GpuOrVsync => 3,
            Limit::Vsync => 4,
            Limit::Outside => 5,
            Limit::GameThread => 6,
            Limit::RenderThread => 7,
            Limit::None => 8,
        }
    }

    fn of(byte: u8) -> Option<Limit> {
        Some(match byte {
            0 => Limit::FrameCap,
            1 => Limit::VideoMemory,
            2 => Limit::Gpu,
            3 => Limit::GpuOrVsync,
            4 => Limit::Vsync,
            5 => Limit::Outside,
            6 => Limit::GameThread,
            7 => Limit::RenderThread,
            8 => Limit::None,
            _ => return None,
        })
    }
}

/// Whether the readout judged the second a drop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Judged {
    #[default]
    Steady,
    Drop,
}

const DROP: u8 = 0x80;

/// A share of the second, 0..=100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Percent(u8);

impl Percent {
    pub fn new(value: u8) -> Option<Percent> {
        (value <= 100).then_some(Percent(value))
    }

    fn clamped(value: u32) -> Percent {
        Percent(value.min(100) as u8)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// A second's numbers, as the game measures them (any values: a row takes
/// each to its bound).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub fps: u32,
    pub frame_tenths: u32,
    pub worst_ms: u32,
    pub render: u32,
    pub game: u32,
    pub gpu_wait: u32,
    pub in_present: u32,
    pub video_memory_mib: Option<u32>,
    pub limit: Limit,
    pub judged: Judged,
}

/// A second of the record, every field within its bound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    fps: u16,
    frame_tenths: u16,
    worst_ms: u16,
    render: Percent,
    game: Percent,
    gpu_wait: Percent,
    in_present: Percent,
    video_memory_mib: Option<NonZeroU16>,
    limit: Limit,
    judged: Judged,
}

impl Row {
    /// The row of a second's values, each taken to its bound: a frame rate
    /// of [`MAX_FPS`] or more, a frame time of 6.5 s or more, a worst frame
    /// of a minute or more, video memory of 64 GiB or more.
    pub fn clamped(v: Values) -> Row {
        let word = |value: u32, most: u16| value.min(u32::from(most)) as u16;
        Row {
            fps: word(v.fps, MAX_FPS),
            frame_tenths: word(v.frame_tenths, u16::MAX),
            worst_ms: word(v.worst_ms, MAX_WORST_MS),
            render: Percent::clamped(v.render),
            game: Percent::clamped(v.game),
            gpu_wait: Percent::clamped(v.gpu_wait),
            in_present: Percent::clamped(v.in_present),
            video_memory_mib: v.video_memory_mib.and_then(|mib| NonZeroU16::new(word(mib, u16::MAX))),
            limit: v.limit,
            judged: v.judged,
        }
    }

    pub fn fps(&self) -> u16 {
        self.fps
    }
    pub fn frame_tenths(&self) -> u16 {
        self.frame_tenths
    }
    pub fn worst_ms(&self) -> u16 {
        self.worst_ms
    }
    pub fn render(&self) -> Percent {
        self.render
    }
    pub fn game(&self) -> Percent {
        self.game
    }
    pub fn gpu_wait(&self) -> Percent {
        self.gpu_wait
    }
    pub fn in_present(&self) -> Percent {
        self.in_present
    }
    pub fn video_memory_mib(&self) -> Option<NonZeroU16> {
        self.video_memory_mib
    }
    pub fn limit(&self) -> Limit {
        self.limit
    }
    pub fn judged(&self) -> Judged {
        self.judged
    }

    fn bytes(&self) -> [u8; ROW] {
        let [f0, f1] = self.fps.to_le_bytes();
        let [t0, t1] = self.frame_tenths.to_le_bytes();
        let [w0, w1] = self.worst_ms.to_le_bytes();
        let [m0, m1] = self.video_memory_mib.map_or(0, NonZeroU16::get).to_le_bytes();
        let limit = self.limit.byte() | if self.judged == Judged::Drop { DROP } else { 0 };
        [f0, f1, t0, t1, w0, w1, self.render.0, self.game.0, self.gpu_wait.0, self.in_present.0, m0, m1, limit]
    }

    fn parse(bytes: &[u8; ROW]) -> Option<Row> {
        let [f0, f1, t0, t1, w0, w1, render, game, gpu_wait, in_present, m0, m1, limit] = *bytes;
        let fps = u16::from_le_bytes([f0, f1]);
        let worst_ms = u16::from_le_bytes([w0, w1]);
        if fps > MAX_FPS || worst_ms > MAX_WORST_MS {
            return None;
        }
        Some(Row {
            fps,
            frame_tenths: u16::from_le_bytes([t0, t1]),
            worst_ms,
            render: Percent::new(render)?,
            game: Percent::new(game)?,
            gpu_wait: Percent::new(gpu_wait)?,
            in_present: Percent::new(in_present)?,
            video_memory_mib: NonZeroU16::new(u16::from_le_bytes([m0, m1])),
            limit: Limit::of(limit & !DROP)?,
            judged: if limit & DROP == 0 { Judged::Steady } else { Judged::Drop },
        })
    }
}

/// What the record says of the whole match: the summary's setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub revision: u8,
    pub renderer: Renderer,
    pub resolution: Option<Resolution>,
    pub preset: Option<Preset>,
    pub settings: Settings,
}

impl Header {
    fn bytes(&self, seconds: u16) -> [u8; HEAD] {
        let [w0, w1] = self.resolution.map_or(0, Resolution::width).to_le_bytes();
        let [h0, h1] = self.resolution.map_or(0, Resolution::height).to_le_bytes();
        let [a, b, c, d, e, f] = self.settings.bytes();
        let [s0, s1] = seconds.to_le_bytes();
        let preset = self.preset.map_or(0xFF, Preset::get);
        [VERSION, self.revision, self.renderer.byte(), preset, w0, w1, h0, h1, a, b, c, d, e, f, s0, s1]
    }

    /// The head and its seconds (1..=[`MAX_SECONDS`]).
    fn parse(bytes: &[u8; HEAD]) -> Option<(Header, u16)> {
        let [version, revision, renderer, preset, w0, w1, h0, h1, a, b, c, d, e, f, s0, s1] = *bytes;
        if version != VERSION {
            return None;
        }
        let resolution = match (u16::from_le_bytes([w0, w1]), u16::from_le_bytes([h0, h1])) {
            (0, 0) => None,
            (width, height) => Some(Resolution::new(width, height)?),
        };
        let preset = match preset {
            0xFF => None,
            value => Some(Preset::new(value)?),
        };
        let seconds = u16::from_le_bytes([s0, s1]);
        if !(1..=MAX_SECONDS).contains(&seconds) {
            return None;
        }
        let settings = Settings::parse([a, b, c, d, e, f])?;
        Some((Header { revision, renderer: Renderer::of(renderer)?, resolution, preset, settings }, seconds))
    }
}

/// A whole record as the game sends it: its header and its seconds.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    header: Header,
    rows: &'a [Row],
}

impl<'a> Record<'a> {
    /// The record of `rows`: 1..=[`MAX_SECONDS`] of them.
    pub fn new(header: Header, rows: &'a [Row]) -> Option<Record<'a>> {
        (!rows.is_empty() && rows.len() <= usize::from(MAX_SECONDS)).then_some(Record { header, rows })
    }

    fn seconds(&self) -> u16 {
        self.rows.len() as u16
    }

    pub fn parts(&self) -> u8 {
        parts_for(self.seconds())
    }

    /// Part `part`'s body into `body`, and its length.
    pub(crate) fn put_part(&self, part: u8, body: &mut [u8]) -> Option<usize> {
        if part >= self.parts() {
            return None;
        }
        let (start, room) = match usize::from(part).checked_sub(1) {
            None => (0, FIRST_ROWS),
            Some(after) => (FIRST_ROWS.checked_add(after.checked_mul(PART_ROWS)?)?, PART_ROWS),
        };
        let rows = self.rows.get(start..)?;
        let rows = rows.get(..rows.len().min(room))?;
        let (count, mut out) = body.split_first_mut()?;
        *count = rows.len() as u8;
        let mut len = 1usize;
        if part == 0 {
            let (head, rest) = out.split_first_chunk_mut::<HEAD>()?;
            *head = self.header.bytes(self.seconds());
            out = rest;
            len = len.checked_add(HEAD)?;
        }
        for (row, slot) in rows.iter().zip(out.chunks_exact_mut(ROW)) {
            slot.copy_from_slice(&row.bytes());
            len = len.checked_add(ROW)?;
        }
        Some(len)
    }
}

/// The bytes of part `part`'s body that starts `body` (its rows' count
/// read), whatever follows it; `None` past a part's room or cut short.
pub(crate) fn body_len(part: u8, body: &[u8]) -> Option<usize> {
    let rows = usize::from(*body.first()?);
    let (head, room) = if part == 0 { (HEAD, FIRST_ROWS) } else { (0, PART_ROWS) };
    if rows > room {
        return None;
    }
    let len = 1usize.checked_add(head)?.checked_add(rows.checked_mul(ROW)?)?;
    (body.len() >= len).then_some(len)
}

/// One part as the server reads it: part 0 has the header and the
/// record's seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    head: Option<(Header, u16)>,
    rows: [Row; PART_ROWS],
    count: u8,
}

impl Part {
    /// Exactly part `part` of `parts`: part 0's head within its bounds and
    /// its seconds giving `parts`; every part but the last full, the last
    /// at least a row; every row within its bounds.
    pub(crate) fn parse(body: &[u8], part: u8, parts: u8) -> Option<Part> {
        let (&count, mut rest) = body.split_first()?;
        let last = part.checked_add(1)? == parts;
        let head = if part == 0 {
            let (head, after) = rest.split_first_chunk::<HEAD>()?;
            rest = after;
            Some(Header::parse(head)?)
        } else {
            None
        };
        let rows = usize::from(count);
        let fits = match head {
            Some((_, seconds)) => parts_for(seconds) == parts && rows == usize::from(seconds).min(FIRST_ROWS),
            None if last => (1..=PART_ROWS).contains(&rows),
            None => rows == PART_ROWS,
        };
        if !fits || rest.len() != rows.checked_mul(ROW)? {
            return None;
        }
        let mut out = [Row::default(); PART_ROWS];
        for (slot, bytes) in out.iter_mut().zip(rest.chunks_exact(ROW)) {
            *slot = Row::parse(bytes.try_into().ok()?)?;
        }
        Some(Part { head, rows: out, count })
    }

    /// Part 0's header and the record's seconds.
    pub fn head(&self) -> Option<(Header, u16)> {
        self.head
    }

    pub fn rows(&self) -> &[Row] {
        self.rows.get(..usize::from(self.count)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf_report::{AmbientOcclusion, AntiAliasing, Geometry, Shadows, Textures};
    use crate::report::{Body, Carrier, MAX_SIZE, Report, carrier_len};
    use std::vec::Vec;

    fn header() -> Header {
        Header {
            revision: 85,
            renderer: Renderer::Vulkan,
            resolution: Resolution::new(2560, 1440),
            preset: Preset::new(3),
            settings: Settings {
                antialiasing: Some(AntiAliasing::Taa),
                ambient_occlusion: Some(AmbientOcclusion::Ssdo),
                shadows: Some(Shadows::High),
                textures: Some(Textures::High),
                geometry: Some(Geometry::Medium),
                decorations: None,
            },
        }
    }

    fn values(n: u32) -> Values {
        Values {
            fps: 100 + n % 50,
            frame_tenths: 70 + n % 13,
            worst_ms: 9 + n % 40,
            render: n % 101,
            game: 60,
            gpu_wait: 30,
            in_present: 2,
            video_memory_mib: (n % 3 != 0).then_some(2900),
            limit: if n % 2 == 0 { Limit::Gpu } else { Limit::GameThread },
            judged: if n % 17 == 0 { Judged::Drop } else { Judged::Steady },
        }
    }

    fn rows(seconds: u32) -> Vec<Row> {
        (0..seconds).map(|n| Row::clamped(values(n))).collect()
    }

    fn carriers(record: &Record<'_>) -> Vec<Vec<u8>> {
        let report = Report::PerfRecord(*record);
        (0..report.parts()).map(|part| {
            let (bytes, len) = report.part(0x1234_5678, part).unwrap();
            assert!(len <= MAX_SIZE);
            bytes[..len].to_vec()
        }).collect()
    }

    /// The record the server reads back from the carriers, in any order.
    fn read(carriers: &[Vec<u8>]) -> Option<(Header, Vec<Row>)> {
        let mut head = None;
        let mut parts: Vec<(u8, Vec<Row>)> = Vec::new();
        for bytes in carriers {
            let carrier = Carrier::parse(bytes)?;
            let Body::PerfRecord(part) = carrier.body else { return None };
            assert_eq!(carrier.key(), (7, 0, carrier.part));
            if let Some(h) = part.head() {
                head = Some(h);
            }
            parts.push((carrier.part, part.rows().to_vec()));
        }
        parts.sort_by_key(|(n, _)| *n);
        let (header, seconds) = head?;
        let rows: Vec<Row> = parts.into_iter().flat_map(|(_, rows)| rows).collect();
        (rows.len() == usize::from(seconds)).then_some((header, rows))
    }

    #[test]
    fn a_record_round_trips_in_its_parts() {
        for seconds in [1, 34, 35, 69, 70, 900, u32::from(MAX_SECONDS)] {
            let rows = rows(seconds);
            let record = Record::new(header(), &rows).unwrap();
            let carriers = carriers(&record);
            assert_eq!(carriers.len(), usize::from(parts_for(seconds as u16)), "{seconds}");
            for bytes in &carriers {
                assert_eq!(carrier_len(bytes), Some(bytes.len()));
                let mut joined = bytes.clone();
                joined.extend([0xe1, 0xff]);
                assert_eq!(carrier_len(&joined), Some(bytes.len()));
            }
            let mut shuffled = carriers.clone();
            shuffled.reverse();
            assert_eq!(read(&shuffled), Some((header(), rows)), "{seconds}");
        }
        // a 15-minute match: 26 carriers, 13 bytes a second
        let minutes = rows(900);
        let wire: usize = carriers(&Record::new(header(), &minutes).unwrap()).iter().map(Vec::len).sum();
        assert_eq!(parts_for(900), 26);
        assert!(wire <= 900 * ROW + 26 * 16 + HEAD, "{wire}");
        assert_eq!(MAX_BYTES, 60_856);
        assert!(usize::from(MAX_PARTS) * MAX_SIZE <= 64 * 1024);
        assert!(Record::new(header(), &[]).is_none());
        assert!(Record::new(header(), &rows(u32::from(MAX_SECONDS) + 1)).is_none());
    }

    #[test]
    fn a_row_takes_each_value_to_its_bound() {
        let row = Row::clamped(Values {
            fps: 5000,
            frame_tenths: 900_000,
            worst_ms: 70_000,
            render: 140,
            game: 101,
            gpu_wait: 100,
            in_present: 0,
            video_memory_mib: Some(0),
            limit: Limit::Outside,
            judged: Judged::Drop,
        });
        assert_eq!((row.fps(), row.frame_tenths(), row.worst_ms()), (MAX_FPS, u16::MAX, MAX_WORST_MS));
        assert_eq!((row.render().get(), row.game().get(), row.video_memory_mib()), (100, 100, None));
        assert_eq!(Row::parse(&row.bytes()), Some(row));
        assert_eq!(row.bytes()[12], 5 | DROP);
    }

    #[test]
    fn a_malformed_part_is_refused() {
        let rows = rows(100);
        let good = carriers(&Record::new(header(), &rows).unwrap());
        assert_eq!(good.len(), 3);
        let refused = |what: &str, bytes: Vec<u8>| assert_eq!(Carrier::parse(&bytes), None, "{what}");
        let set = |part: usize, at: usize, byte: u8| {
            let mut bad = good[part].clone();
            bad[at] = byte;
            bad
        };
        // past the report's header (15): the rows' count, then part 0's head
        const B: usize = 15;
        refused("version 2", set(0, B + 1, 2));
        refused("renderer 2", set(0, B + 3, 2));
        refused("preset 11", set(0, B + 4, 11));
        refused("anti-aliasing 3", set(0, B + 9, 3));
        refused("seconds 0", { let mut b = set(0, B + 15, 0); b[B + 16] = 0; b });
        refused("seconds past the most", { let mut b = good[0].clone(); b[B + 15..B + 17].copy_from_slice(&(MAX_SECONDS + 1).to_le_bytes()); b });
        // seconds that give other parts than the carrier says
        refused("seconds 30", { let mut b = good[0].clone(); b[B + 15..B + 17].copy_from_slice(&30u16.to_le_bytes()); b });
        // a row out of bounds: fps, worst frame, a share, the limit, a stray bit
        let row0 = B + 17;
        refused("fps", { let mut b = good[0].clone(); b[row0..row0 + 2].copy_from_slice(&(MAX_FPS + 1).to_le_bytes()); b });
        refused("worst", { let mut b = good[0].clone(); b[row0 + 4..row0 + 6].copy_from_slice(&(MAX_WORST_MS + 1).to_le_bytes()); b });
        refused("render 101", set(0, row0 + 6, 101));
        refused("limit 9", set(0, row0 + 12, 9));
        refused("bit 40h", set(0, row0 + 12, 0x42));
        // a middle part not full, the last one empty, a count past the room
        refused("middle short", { let mut b = set(1, B, 34); b.truncate(b.len() - ROW); b });
        refused("last empty", { let mut b = set(2, B, 0); b.truncate(B + 1); b });
        refused("count 36", set(1, B, 36));
        // cut short or one byte more, more parts than a record has
        refused("short", good[1][..good[1].len() - 1].to_vec());
        refused("longer", { let mut b = good[2].clone(); b.push(0); b });
        refused("parts", { let mut b = good[1].clone(); b[14] = MAX_PARTS + 1; b[13] = 1; b });
        assert!((0..good[0].len()).all(|cut| carrier_len(&good[0][..cut]).is_none()));
    }
}
