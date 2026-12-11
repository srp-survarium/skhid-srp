//! Patch 286: the measurements a player collects with the launcher's "Measure
//! performance" (`srp_perf_collect on` in user.cfg, which its settings gear's
//! menu writes; docs/notes/perf-readout.md, "Collected"). Patch 285 measures
//! the seconds; this writes every second of a match to a file of its own in
//! `game\logs` and tells the server a summary of the match
//! (`srp_validate::perf_report`) and its hit registration
//! (`srp_validate::hit_report`, `hit_registration`), both cumulative, once a
//! minute while the match's link is up and once more at its close, which the
//! server keeps the newest of and logs. A match that plays the confirmed-view
//! trial has patch 324's counters in its hit registration's trial block
//! (`confirmed_view::counts`); any other match's block is "none".
//!
//! - A match's options read (`static_info.options_read`, the logic thread; a
//!   replay's `replay.options_read`): with the setting on, a match is
//!   recorded: its file made (`srp_perf.<its start>.log`, the oldest of the
//!   kind deleted past 100 files or 500 MiB: `run_log`), its header waiting
//!   for the first second (the renderer is known then).
//! - The join: the seconds before the match's first world is in
//!   (`world_load.loaded`) and the [`JOIN_TAIL_SECONDS`] after it (a replay's
//!   world is in at its start: its first ten); kept apart from the played
//!   seconds, which every other number is of.
//! - Each match frame's player icons update (`player_icons.update_start`):
//!   every second patch 285 measured since the last one written, a row of the
//!   file and a count of the match's summary, with the players present (the
//!   core's places in the match) as the frame finds them.
//! - Each frame (`game.tick`), a minute after the last: the summaries told,
//!   when the link is up; else (a replay, a link gone) logged as at the end.
//! - The match closing (`match_recovery.close`): the summaries told and
//!   logged, the file closed; packet_recovery's last close hook hands them to
//!   the link before the close drops it. A recording the close did not end (a
//!   replay's) ends at the match's end (`game_world.finish`) or when its scene
//!   is left (`game_world.deactivate`): logged, with the summaries' carriers
//!   in hex.
//!
//! The file: a header line (`srp_perf 2`, the match, its map, the exe's
//! revision, the renderer, resolution, preset and graphics settings, the
//! start), the columns' names, then a row a second of small numbers: fps,
//! frame time in tenths of a ms, worst frame ms, render %, game %, GPU wait %,
//! in Present %, video memory MiB (0 unknown), the limit's letter
//! (`limit_letter`) and `!` after it for a drop, the players present (`?`
//! unknown), the render thread's wait for the game thread %, the game
//! thread's CPU ms a frame in tenths (`?` with no game frame), rollbacks,
//! re-run ticks, frames over 33 ms, and `J` for a second of the join (`-`
//! played). About 45 bytes a second: a 15-minute match is about 40 KB.

#![forbid(unsafe_code)]

use crate::confirmed_view::counts as trial_counts;
use crate::hit_registration::{self, Event};
use crate::hud_options::PERF_COLLECT;
use crate::perf_readout::{self, Judged, Limit, Readout, Run};
use crate::vostok::baker::revision;
use crate::vostok::clock::FileTime;
use crate::vostok::files::{File, tick_count};
use crate::vostok::hit_marker;
use crate::vostok::log::{Piece::{Dec, Hex, Text}, line};
use crate::vostok::packet_recovery::Connection;
use crate::vostok::perf::Presenter;
use crate::vostok::render_stage::{GraphicsOptions, graphics_options};
use crate::vostok::run_log::{Kind, Stamp};
use crate::vostok::world::GameWorld;
use crate::vostok::world_event::{sealed_hit, sealed_kill};
use crate::vostok::{Context, Flow, GameWorldUi, Lock, NoExit, OptionsRead, Thread};
use srp_validate::hit_report::confirmed::{Class, Counters, Frame, Side};
use srp_validate::hit_report::{Summary as HitSummary, Trial};
use srp_validate::modules::Minute;
use srp_validate::perf_report::{
    AmbientOcclusion, AntiAliasing, BUCKETS, Bucket, Capped, Centre, Decorations, FrameCounts, GameThread, Geometry,
    JOIN_TAIL_SECONDS, Join, LimitSeconds, MAX_FPS, MAX_GAME_TENTHS, MAX_RERUN_TENTHS, MAX_ROLLBACK_TENTHS,
    MAX_SECONDS, MAX_WORST_MS, Played, PlayedValues, Preset, Rate, Renderer, Resolution, Settings, Setup, Shadows,
    Summary, Textures, When,
};
use srp_validate::report::Report;

/// A histogram of small numbers in 256 bins: exact below 128, 4 wide to
/// 384, 32 wide to 2432, and the last bin all above (a frame rate, a game
/// frame's tenths of a ms, a share).
#[derive(Clone, Copy)]
struct Histogram {
    bins: [u16; 256],
}

impl Histogram {
    const EMPTY: Histogram = Histogram { bins: [0; 256] };

    fn bin(value: u32) -> usize {
        match value {
            0..128 => value as usize,
            128..384 => 128 + (value as usize - 128) / 4,
            384..2432 => 192 + (value as usize - 384) / 32,
            _ => 255,
        }
    }

    /// The least value of a bin.
    fn value(bin: usize) -> u32 {
        let bin = bin as u32;
        match bin {
            0..128 => bin,
            128..192 => 128 + (bin - 128) * 4,
            _ => 384 + (bin - 192) * 32,
        }
    }

    fn add(&mut self, value: u32) {
        let slot = &mut self.bins[Histogram::bin(value)];
        *slot = slot.saturating_add(1);
    }

    fn count(&self) -> u32 {
        self.bins.iter().map(|&n| u32::from(n)).sum()
    }

    /// The value at `per_mille` of the counted ones in order (500 the median,
    /// 10 the 1st percentile); None with none counted.
    fn at(&self, per_mille: u32) -> Option<u32> {
        let count = self.count();
        let rank = (count * per_mille / 1000).min(count.checked_sub(1)?);
        let mut seen = 0;
        self.bins.iter().position(|&n| {
            seen += u32::from(n);
            seen > rank
        }).map(Histogram::value)
    }
}

fn u16_of(value: u32, most: u16) -> u16 {
    value.min(u32::from(most)) as u16
}

/// A count a second over a minute of played seconds: the current minute's
/// and the worst full or partial one so far.
#[derive(Clone, Copy, Default)]
struct Minutes {
    total: u32,
    minute: u32,
    seconds_in_minute: u32,
    worst_tenths: u32,
}

impl Minutes {
    fn add(&mut self, count: u32) {
        self.total = self.total.saturating_add(count);
        self.minute = self.minute.saturating_add(count);
        self.seconds_in_minute += 1;
        if self.seconds_in_minute == 60 {
            self.worst_tenths = self.worst_tenths.max(self.minute_tenths());
            (self.minute, self.seconds_in_minute) = (0, 0);
        }
    }

    /// (No 64-bit division in the game's build: the counts times ten fit 32 bits.)
    fn minute_tenths(&self) -> u32 {
        self.minute.saturating_mul(10) / self.seconds_in_minute.max(1)
    }

    /// The mean over `seconds` and the worst minute, the current partial one too.
    fn rate(&self, seconds: u32, most: u16) -> Rate {
        let mean = self.total.saturating_mul(10) / seconds.max(1);
        let current = if self.seconds_in_minute > 0 { self.minute_tenths() } else { 0 };
        Rate { mean_tenths: u16_of(mean, most), worst_minute_tenths: u16_of(self.worst_tenths.max(current), most) }
    }
}

/// The played seconds' numbers so far.
#[derive(Clone, Copy)]
struct Tally {
    fps: Histogram,
    limits: LimitSeconds,
    drops: u16,
    /// The worst frame, ms; one of a minute or more (the game minimised, a
    /// long hitch) is counted as the report's [`MAX_WORST_MS`]: "a minute or more".
    worst_ms: u16,
    frames: FrameCounts,
    buckets: [Histogram; BUCKETS],
    game_tenths: Histogram,
    waits: Histogram,
    rollbacks: Minutes,
    reruns: Minutes,
    capped: Capped,
}

impl Tally {
    const EMPTY: Tally = Tally {
        fps: Histogram::EMPTY,
        limits: LimitSeconds { frame_cap: 0, video_memory: 0, gpu: 0, game_thread: 0, render_thread: 0, none: 0 },
        drops: 0,
        worst_ms: 0,
        frames: FrameCounts { frames: 0, over_33: 0, over_50: 0, over_100: 0 },
        buckets: [Histogram::EMPTY; BUCKETS],
        game_tenths: Histogram::EMPTY,
        waits: Histogram::EMPTY,
        rollbacks: Minutes { total: 0, minute: 0, seconds_in_minute: 0, worst_tenths: 0 },
        reruns: Minutes { total: 0, minute: 0, seconds_in_minute: 0, worst_tenths: 0 },
        capped: Capped { render: [0; 5], gpu: [0; 5] },
    };

    fn count(&mut self, r: &Readout, players: Option<u8>) {
        self.fps.add(r.fps);
        let l = &mut self.limits;
        let (bucket, capped) = match r.limit {
            Limit::FrameCap | Limit::Vsync | Limit::Outside => (&mut l.frame_cap, true),
            Limit::VideoMemory => (&mut l.video_memory, false),
            Limit::Gpu | Limit::GpuOrVsync => (&mut l.gpu, false),
            Limit::GameThread => (&mut l.game_thread, false),
            Limit::RenderThread => (&mut l.render_thread, false),
            Limit::None => (&mut l.none, false),
        };
        *bucket = bucket.saturating_add(1);
        if capped {
            let render = &mut self.capped.render[Capped::bin(r.render.get())];
            *render = render.saturating_add(1);
            let gpu = &mut self.capped.gpu[Capped::bin(r.gpu_wait.get())];
            *gpu = gpu.saturating_add(1);
        }
        if r.judged == Judged::Drop {
            self.drops = self.drops.saturating_add(1);
        }
        self.worst_ms = self.worst_ms.max(u16_of(r.worst_ms, MAX_WORST_MS));
        let f = &mut self.frames;
        let fps_most = u32::from(MAX_FPS);
        f.frames = f.frames.saturating_add(r.frames.min(fps_most));
        let [o33, o50, o100] = r.over;
        // never more long frames than a second can hold (a frame minimised over seconds counts once)
        f.over_33 = f.over_33.saturating_add(o33.min(31));
        f.over_50 = f.over_50.saturating_add(o50.min(20).min(o33.min(31)));
        f.over_100 = f.over_100.saturating_add(o100.min(10).min(o50.min(20)).min(o33.min(31)));
        if let Some(index) = players.and_then(Bucket::of) {
            self.buckets[index].add(r.fps);
        }
        if let Some(tenths) = r.game_frame_tenths {
            self.game_tenths.add(tenths);
        }
        self.waits.add(r.logic_wait.get());
        self.rollbacks.add(r.rollbacks);
        self.reruns.add(r.reruns);
    }

    fn seconds(&self) -> u32 {
        self.fps.count()
    }

    fn played(&self) -> Option<Played> {
        let seconds = self.seconds();
        let fps = |h: &Histogram, at| u16_of(h.at(at).unwrap_or(0), MAX_FPS);
        let buckets = self.buckets.map(|h| Bucket { seconds: h.count() as u16, fps_median: fps(&h, 500) });
        let frame_tenths = self.game_tenths.at(500).zip(self.game_tenths.at(900)).map(|(median, p90)| Centre {
            median: u16_of(median, MAX_GAME_TENTHS),
            p90: u16_of(p90, MAX_GAME_TENTHS),
        });
        let share = |at| self.waits.at(at).unwrap_or(0).min(100) as u8;
        Played::new(PlayedValues {
            fps_median: fps(&self.fps, 500),
            fps_low: fps(&self.fps, 10),
            worst_ms: self.worst_ms,
            limits: self.limits,
            drops: self.drops,
            frames: self.frames,
            buckets,
            game: GameThread { frame_tenths, wait_mean: share(500), wait_p90: share(900) },
            rollbacks: self.rollbacks.rate(seconds, MAX_ROLLBACK_TENTHS),
            reruns: self.reruns.rate(seconds, MAX_RERUN_TENTHS),
            capped: self.capped,
        })
    }
}

fn renderer_of(presenter: Presenter) -> Renderer {
    match presenter {
        Presenter::Dxgi => Renderer::DirectX11,
        Presenter::Dxvk => Renderer::Vulkan,
    }
}

/// The limit's letter in the file.
pub fn limit_letter(limit: Limit) -> u8 {
    match limit {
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

/// What a match's header says beside its seconds: the render options'
/// resolution, preset and graphics settings at its start (what the game runs
/// with: menu Apply, the console and user.cfg all set them), the match, its
/// map, its start.
#[derive(Clone, Copy)]
struct Head {
    revision: u8,
    match_id: u32,
    map: u16,
    stamp: Stamp,
    resolution: Option<Resolution>,
    preset: Option<Preset>,
    settings: Settings,
}

/// Where a match's seconds are: in the join (before its first world, then
/// the seconds left of its tail) or played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Loading,
    Tail(u16),
    Played,
}

impl Phase {
    /// The phase after the first world is in.
    fn loaded(self) -> Phase {
        match self {
            Phase::Loading => Phase::Tail(JOIN_TAIL_SECONDS),
            kept => kept,
        }
    }

    /// The phase after a second of this one.
    fn after_second(self) -> Phase {
        match self {
            Phase::Tail(1) | Phase::Played => Phase::Played,
            Phase::Tail(left) => Phase::Tail(left - 1),
            Phase::Loading => Phase::Loading,
        }
    }
}

/// When the next minute's summaries go: a minute after `at` (the tick count).
#[derive(Clone, Copy)]
struct Cadence {
    at: u32,
    next: Option<Minute>,
}

/// A match being recorded: its file (None: none could be made; the summary
/// still counts), the last second written, its numbers, its minutes.
struct Recording {
    file: Option<File>,
    written: Option<(Run, u32)>,
    measured: Measured,
    cadence: Cadence,
}

/// What a recording has measured: its head, the renderer (from its first
/// second), whether the file's header is written, the join and the played
/// seconds.
#[derive(Clone, Copy)]
struct Measured {
    head: Head,
    renderer: Option<Renderer>,
    header: Header,
    phase: Phase,
    join: Join,
    tally: Tally,
}

/// The file's lines a second makes: the header before its first.
struct Lines {
    header: Option<Buffer>,
    row: Buffer,
}

impl Recording {
    fn second(&mut self, readout: &Readout, players: Option<u8>) {
        let lines = self.measured.second(readout, players);
        if let Some(file) = &mut self.file {
            if let Some(head) = &lines.header {
                file.write(head.as_bytes());
            }
            file.write(lines.row.as_bytes());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    Waiting,
    Written,
}

impl Measured {
    fn new(head: Head, phase: Phase) -> Measured {
        Measured { head, renderer: None, header: Header::Waiting, phase, join: Join::default(), tally: Tally::EMPTY }
    }

    /// The match's summary at `moment`; None with no second measured yet.
    fn summary(&self, moment: When) -> Option<Summary> {
        let h = &self.head;
        let setup = Setup {
            revision: h.revision,
            renderer: self.renderer?,
            resolution: h.resolution,
            preset: h.preset,
            settings: h.settings,
        };
        Summary::new(moment, setup, self.join, self.tally.played())
    }

    /// A second measured: counted, in the join or played; its file's lines.
    fn second(&mut self, readout: &Readout, players: Option<u8>) -> Lines {
        let renderer = *self.renderer.get_or_insert(renderer_of(readout.presenter));
        let head = (self.header == Header::Waiting).then(|| header(&self.head, renderer));
        self.header = Header::Written;
        let join = self.phase != Phase::Played;
        let lines = Lines { header: head, row: row(readout, players, join) };
        if join {
            let j = &mut self.join;
            if u32::from(j.seconds) + self.tally.seconds() < u32::from(MAX_SECONDS) {
                j.seconds += 1;
            }
            j.worst_ms = j.worst_ms.max(u16_of(readout.worst_ms, MAX_WORST_MS));
        } else if self.tally.seconds() + u32::from(self.join.seconds) < u32::from(MAX_SECONDS) {
            self.tally.count(readout, players);
        }
        self.phase = self.phase.after_second();
        lines
    }
}

/// The match recorded now, if any.
static RECORDING: Lock<Option<Recording>> = Lock::new(None);

/// The render options as the summary takes them: each a closed set, a value
/// outside it unknown.
fn setup_of(o: &GraphicsOptions) -> (Option<Resolution>, Option<Preset>, Settings) {
    let resolution =
        u16::try_from(o.width).ok().zip(u16::try_from(o.height).ok()).and_then(|(w, h)| Resolution::new(w, h));
    let preset = u8::try_from(o.preset).ok().and_then(Preset::new);
    let settings = Settings {
        antialiasing: AntiAliasing::of(o.antialiasing),
        ambient_occlusion: AmbientOcclusion::of(o.ambient_occlusion),
        shadows: Shadows::of(o.shadows),
        textures: Textures::of(o.textures),
        geometry: Geometry::of(o.geometry),
        decorations: Decorations::of(o.decorations),
    };
    (resolution, preset, settings)
}

/// A line of text built in place (a row, the header, a carrier's hex).
struct Buffer {
    bytes: [u8; 320],
    len: usize,
}

impl Buffer {
    fn new() -> Buffer {
        Buffer { bytes: [0; 320], len: 0 }
    }

    fn push(&mut self, part: &[u8]) -> &mut Buffer {
        for &b in part {
            if let Some(slot) = self.bytes.get_mut(self.len) {
                *slot = b;
                self.len += 1;
            }
        }
        self
    }

    fn dec(&mut self, n: u32) -> &mut Buffer {
        let mut digits = [0u8; 10];
        let (mut n, mut at) = (n, digits.len());
        loop {
            at -= 1;
            digits[at] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.push(&digits[at..])
    }

    fn hex_bytes(&mut self, bytes: &[u8]) -> &mut Buffer {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        for &b in bytes {
            self.push(&[DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 0xF)]]);
        }
        self
    }

    fn hex(&mut self, n: u32) -> &mut Buffer {
        self.push(b"0x").hex_bytes(&n.to_be_bytes())
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn text(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

/// A second's row.
fn row(r: &Readout, players: Option<u8>, join: bool) -> Buffer {
    let mut t = Buffer::new();
    for n in [r.fps, r.frame_tenths, r.worst_ms, r.render.get(), r.game.get(), r.gpu_wait.get(), r.in_present.get(),
              r.memory.map_or(0, |m| m.used)] {
        t.dec(n).push(b"\t");
    }
    t.push(&[limit_letter(r.limit)]);
    if r.judged == Judged::Drop {
        t.push(b"!");
    }
    t.push(b"\t");
    match players {
        Some(p) => t.dec(u32::from(p)),
        None => t.push(b"?"),
    };
    t.push(b"\t").dec(r.logic_wait.get()).push(b"\t");
    match r.game_frame_tenths {
        Some(tenths) => t.dec(tenths),
        None => t.push(b"?"),
    };
    t.push(b"\t").dec(r.rollbacks).push(b"\t").dec(r.reruns).push(b"\t").dec(r.over[0]).push(b"\t");
    t.push(if join { b"J" } else { b"-" }).push(b"\r\n");
    t
}

/// The header's two lines.
fn header(head: &Head, renderer: Renderer) -> Buffer {
    let mut t = Buffer::new();
    t.push(b"srp_perf 2\tmatch ").hex(head.match_id).push(b"\tmap ").dec(u32::from(head.map));
    t.push(b"\trevision ").dec(u32::from(head.revision)).push(b"\t").push(renderer.word().as_bytes());
    match head.resolution {
        Some(r) => t.push(b"\t").dec(u32::from(r.width())).push(b"x").dec(u32::from(r.height())),
        None => t.push(b"\tresolution ?"),
    };
    match head.preset {
        Some(p) => t.push(b"\tpreset ").dec(u32::from(p.get())),
        None => t.push(b"\tpreset ?"),
    };
    let s = head.settings;
    for (name, word) in [
        (&b"aa"[..], s.antialiasing.map(AntiAliasing::word)),
        (b"ao", s.ambient_occlusion.map(AmbientOcclusion::word)),
        (b"shadows", s.shadows.map(Shadows::word)),
        (b"textures", s.textures.map(Textures::word)),
        (b"geometry", s.geometry.map(Geometry::word)),
        (b"decorations", s.decorations.map(Decorations::word)),
    ] {
        t.push(b"\t").push(name).push(b" ").push(word.map_or(&b"?"[..], str::as_bytes));
    }
    t.push(b"\tstart ").push(&head.stamp.text());
    t.push(b"\r\nfps\tframe10\tworst\trender\tgame\tgpu\tpresent\tvram\tlimit");
    t.push(b"\tplayers\twait\tgame10\trollbacks\treruns\tover33\tjoin\r\n");
    t
}

/// A recording begins: its file made, the hit registration started.
fn begin(thread: &Thread, match_id: u32, map: u16, phase: Phase) {
    let Some(stamp) = FileTime::now(thread).local(thread).and_then(Stamp::of) else { return };
    let (resolution, preset, settings) = graphics_options().map_or((None, None, Settings::default()), |o| setup_of(&o));
    let head = Head { revision: revision(), match_id, map, stamp, resolution, preset, settings };
    let file = Kind::PERF.create_next(stamp);
    if file.is_none() {
        line(&[Text("perf collect: no file made in game\\logs; the match's summary is still counted")]);
    }
    RECORDING.with(thread, |recording| {
        *recording = Some(Recording {
            file,
            written: None,
            measured: Measured::new(head, phase),
            cadence: Cadence { at: tick_count(), next: Some(Minute::FIRST) },
        });
    });
    hit_registration::start(thread, true);
}

pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !PERF_COLLECT.on(thread) {
        RECORDING.with(thread, |recording| *recording = None);
        hit_registration::start(thread, false);
        return Flow::Continue;
    }
    let Some(options) = OptionsRead::at_static_info(ctx) else { return Flow::Continue };
    let game = options.context(false);
    begin(thread, game.id, game.map.get(), Phase::Loading);
    Flow::Continue
}

/// A replay's options read: its world is in at its start, so its join is the tail.
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !PERF_COLLECT.on(thread) {
        RECORDING.with(thread, |recording| *recording = None);
        hit_registration::start(thread, false);
        return Flow::Continue;
    }
    let Some(options) = OptionsRead::at_replay(ctx) else { return Flow::Continue };
    let game = options.context(false);
    begin(thread, game.id, game.map.get(), Phase::Loading.loaded());
    Flow::Continue
}

/// A world loaded (the first, or a resync's): the join's tail starts at the first.
pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    RECORDING.with(ctx.thread(), |recording| {
        if let Some(rec) = recording {
            rec.measured.phase = rec.measured.phase.loaded();
        }
    });
    Flow::Continue
}

pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(seconds) = perf_readout::seconds(thread) else { return Flow::Continue };
    let players = GameWorldUi::at_update_icons(ctx)
        .and_then(|ui| ui.game_world(thread))
        .and_then(|world| world.places_in_match())
        .and_then(|places| u8::try_from(places.count()).ok());
    RECORDING.with(thread, |recording| {
        let Some(rec) = recording else { return };
        let told = rec.written.filter(|&(run, _)| run == seconds.run).map(|(_, number)| number);
        let range = seconds.after(told);
        if range.is_empty() {
            return;
        }
        for number in range {
            let Some(readout) = seconds.get(number) else { continue };
            rec.second(&readout, players);
            rec.written = Some((seconds.run, number));
        }
    });
    Flow::Continue
}

/// The summaries of the recording at `moment`, if it has a second.
fn summaries(rec: &Recording, thread: &Thread, moment: When) -> Option<(Summary, Option<HitSummary>)> {
    let perf = rec.measured.summary(moment)?;
    let hits =
        hit_registration::counts(thread).and_then(|counts| HitSummary::new(moment, counts, trial_counts::block(thread)));
    Some((perf, hits))
}

/// Each frame: a minute after the last, the summaries told while the link is up.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let due = RECORDING.with(thread, |recording| {
        let rec = recording.as_mut()?;
        let minute = rec.cadence.next?;
        let now = tick_count();
        if now.wrapping_sub(rec.cadence.at) < 60_000 {
            return None;
        }
        rec.cadence = Cadence { at: now, next: minute.next() };
        Some((rec.measured.head.match_id, summaries(rec, thread, When::Minute(minute))?))
    });
    let Some((match_id, (perf, hits))) = due else { return Flow::Continue };
    let told = Connection::at_game_tick(ctx).is_some_and(|connection| {
        let told = connection.tell(&Report::Perf(perf));
        if let Some(hits) = hits {
            connection.tell(&Report::Hits(hits));
        }
        told
    });
    // no link (a replay's, a link gone): the minute's summaries in the log, the newest of them the match's so far
    if !told {
        log_end(match_id, &perf, hits.as_ref(), false);
    }
    Flow::Continue
}

/// The recording's end: its summaries logged (and their carriers in hex
/// when no link took them), `told` whether the server was told.
fn log_end(match_id: u32, perf: &Summary, hits: Option<&HitSummary>, told: bool) {
    let j = perf.join();
    match perf.moment() {
        When::Minute(minute) => line(&[Text("perf collect: match "), Hex(match_id), Text(", minute "), Dec(u32::from(minute.get()))]),
        When::Ended => line(&[Text("perf collect: match "), Hex(match_id), Text(", ended")]),
    }
    match perf.played() {
        Some(p) => {
            let (l, g, r, x) = (p.limits(), p.game(), p.rollbacks(), p.reruns());
            line(&[Text("perf collect: match "), Hex(match_id), Text(", join "), Dec(u32::from(j.seconds)),
                   Text(" s worst "), Dec(u32::from(j.worst_ms)), Text(" ms, played "), Dec(u32::from(p.seconds())),
                   Text(" s, fps median "), Dec(u32::from(p.fps_median())), Text(" low "), Dec(u32::from(p.fps_low())),
                   Text(", worst "), Dec(u32::from(p.worst_ms())), Text(" ms, seconds by limit: cap "),
                   Dec(u32::from(l.frame_cap)), Text(" memory "), Dec(u32::from(l.video_memory)), Text(" gpu "),
                   Dec(u32::from(l.gpu)), Text(" game "), Dec(u32::from(l.game_thread)), Text(" render "),
                   Dec(u32::from(l.render_thread)), Text(" none "), Dec(u32::from(l.none)), Text(", drops "),
                   Dec(u32::from(p.drops())), Text(", over 33/50/100 ms "), Dec(p.frames().over_33), Text("/"),
                   Dec(p.frames().over_50), Text("/"), Dec(p.frames().over_100), Text(", game frame tenths median "),
                   Dec(g.frame_tenths.map_or(0, |c| u32::from(c.median))), Text(" p90 "),
                   Dec(g.frame_tenths.map_or(0, |c| u32::from(c.p90))), Text(", waits for game "),
                   Dec(u32::from(g.wait_mean)), Text("% p90 "), Dec(u32::from(g.wait_p90)),
                   Text("%, rollbacks/s tenths "), Dec(u32::from(r.mean_tenths)), Text(" worst minute "),
                   Dec(u32::from(r.worst_minute_tenths)), Text(", re-run ticks/s tenths "), Dec(u32::from(x.mean_tenths)),
                   Text(" worst minute "), Dec(u32::from(x.worst_minute_tenths)),
                   Text(if told { "; told the server" } else { "; not told (no link or no room)" })]);
            for (index, b) in p.buckets().iter().enumerate().filter(|(_, b)| b.seconds > 0) {
                let (first, last) = Bucket::players(index);
                line(&[Text("perf collect: players "), Dec(u32::from(first)), Text("-"), Dec(u32::from(last)), Text(": "),
                       Dec(u32::from(b.seconds)), Text(" s, fps median "), Dec(u32::from(b.fps_median))]);
            }
        }
        None => line(&[Text("perf collect: match "), Hex(match_id), Text(", join "), Dec(u32::from(j.seconds)),
                       Text(" s, nothing played after it")]),
    }
    if let Some(h) = hits {
        let c = h.counts();
        line(&[Text("hit registration: shots "), Dec(c.shots), Text(", markers "), Dec(c.markers), Text(", confirmed "),
               Dec(c.confirmed), Text(", markers without a confirmed hit "), Dec(c.markers_unconfirmed),
               Text(", confirmed without a marker "), Dec(c.confirmed_unmarked), Text(", unsettled "),
               Dec(u32::from(c.markers_unsettled)), Text(", kills "), Dec(u32::from(c.kills)), Text(", deaths "),
               Dec(u32::from(c.deaths)), Text(", both died "), Dec(u32::from(c.both_died))]);
        if let Trial::ConfirmedView(counters) = h.trial() {
            log_trial(&counters);
        }
    }
    if !told {
        for report in [Some(Report::Perf(*perf)), hits.map(|h| Report::Hits(*h))].into_iter().flatten() {
            if let Some((bytes, len)) = report.part(match_id, 0) {
                // a carrier with the trial's counters is longer than a line: in pieces, in order
                for (piece, part) in bytes[..len].chunks(CARRIER_PIECE).enumerate() {
                    let mut hex = Buffer::new();
                    hex.push(if piece == 0 { &b"carrier "[..] } else { &b"carrier, on "[..] }).hex_bytes(part);
                    line(&[Text("perf collect: "), Text(hex.text())]);
                }
            }
        }
    }
}

/// A carrier's bytes a log line: every report but a hit registration with the trial's counters is one.
const CARRIER_PIECE: usize = 144;

/// The confirmed view's counters, a line a part (`srp_validate::hit_report::confirmed`).
fn log_trial(counters: &Counters) {
    let slashed = |t: &mut Buffer, numbers: &[u32]| {
        for (index, &n) in numbers.iter().enumerate() {
            if index > 0 {
                t.push(b"/");
            }
            t.dec(n);
        }
    };
    let said = |t: &Buffer| line(&[Text("confirmed view: "), Text(t.text())]);
    let mut t = Buffer::new();
    t.push(b"seconds by age ");
    slashed(&mut t, &counters.seconds().map(u32::from));
    said(&t);
    for class in Class::ALL {
        let spread = counters.shown_of(class);
        let mut t = Buffer::new();
        t.push(b"shown ").push(class.word().as_bytes()).push(b" ");
        slashed(&mut t, &spread.bins());
        t.push(b" sum ").dec(spread.sum_mm()).push(b" mm");
        said(&t);
    }
    let moved = counters.moved();
    let mut t = Buffer::new();
    t.push(b"greatest ").dec(u32::from(counters.greatest_mm())).push(b" mm, under ");
    slashed(&mut t, &counters.under());
    t.push(b", moved ").dec(moved.ticks).push(b" ticks ").dec(moved.sum_cm).push(b" cm, steps");
    for frame in Frame::ALL {
        t.push(b" ").push(frame.word().as_bytes()).push(b" ");
        slashed(&mut t, &counters.steps().of(frame));
    }
    said(&t);
    for side in Side::ALL {
        let r = counters.rewound_of(side);
        let mut t = Buffer::new();
        t.push(side.word().as_bytes()).push(b" levels ");
        slashed(&mut t, &r.by_level().map(u32::from));
        t.push(b" declared ").dec(r.declared_ms()).push(b" ms, mm ");
        slashed(&mut t, &r.bins().map(u32::from));
        let lower = r.lower();
        t.push(b" sum ").dec(r.sum_mm()).push(b" cover ").dec(u32::from(r.behind_cover())).push(b", lower ");
        t.dec(u32::from(lower.hits)).push(b" sum ").dec(lower.sum_mm).push(b" cover ").dec(u32::from(lower.behind_cover));
        said(&t);
    }
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(rec) = RECORDING.with(thread, Option::take) else { return Flow::Continue };
    let Some((perf, hits)) = summaries(&rec, thread, When::Ended) else {
        line(&[Text("perf collect: the match closed with no second measured")]);
        end_hits(thread);
        return Flow::Continue;
    };
    end_hits(thread);
    let connection = Connection::at_close(ctx);
    let told = connection.as_ref().is_some_and(|c| c.tell(&Report::Perf(perf)));
    if let (Some(c), Some(hits)) = (&connection, hits) {
        c.tell(&Report::Hits(hits));
    }
    log_end(rec.measured.head.match_id, &perf, hits.as_ref(), told);
    Flow::Continue
}

/// The match's end (`game_world.finish`) or its scene left (`game_world.deactivate`) with a
/// recording no close ended (a replay's): logged.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(rec) = RECORDING.with(thread, Option::take) else { return Flow::Continue };
    if let Some((perf, hits)) = summaries(&rec, thread, When::Ended) {
        log_end(rec.measured.head.match_id, &perf, hits.as_ref(), false);
    }
    end_hits(thread);
    Flow::Continue
}

/// A recording ended: its hit registration and the trial's counters with it.
fn end_hits(thread: &Thread) {
    hit_registration::start(thread, false);
    trial_counts::stop(thread);
}

/// The match's end (`game_world.finish`): as its scene's leaving.
pub fn on_finish(ctx: &mut Context<'_>) -> Flow<NoExit> {
    on_deactivate(ctx)
}

/// A bullet emitted (`bullet.emitted`): a shot of the player's, maybe.
pub fn on_emitted(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(e) = hit_marker::emitted(ctx) {
        hit_registration::step(ctx.thread(), Event::Emitted { shooter: e.shooter, fired: e.fired });
    }
    Flow::Continue
}

/// A bullet's hit into its shooter's collector (`damage_collector.hit`).
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(hit) = hit_marker::collector_hit(ctx) {
        let (victim, time) = (hit.collected.victim(), hit.collected.time());
        hit_registration::step(ctx.thread(), Event::Hit { shooter: hit.shooter, victim, time });
        trial_counts::collected(ctx.thread(), hit.shooter, victim, time);
    }
    Flow::Continue
}

/// A hit event the hud's walker handed (`hud.world_event_hit`): counted when sealed.
pub fn on_world_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(hit) = sealed_hit(ctx) {
        hit_registration::step(ctx.thread(), Event::Sealed { shooter: hit.shooter, victim: hit.victim, time: hit.time });
        trial_counts::sealed(ctx.thread(), hit.shooter, hit.victim, hit.time);
    }
    Flow::Continue
}

/// A kill event the hud's walker handed (`kill_feed.line`): sealed.
pub fn on_kill(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(kill) = sealed_kill(ctx) {
        hit_registration::step(ctx.thread(), Event::Killed { killer: kill.killer, victim: kill.victim, time: kill.time });
    }
    Flow::Continue
}

/// game_world::tick after its move (`game_world.after_move`): the player and
/// the time the world is sealed to, for this frame's walker.
pub fn on_after_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let player = world.network_client().and_then(|c| c.local_place()).and_then(|p| crate::vostok::types::Place::new(u32::from(p)));
    hit_registration::step(thread, Event::Frame { player, sealed: world.sealed_time() });
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf_readout::Percent;

    fn readout(fps: u32, worst_ms: u32, limit: Limit, judged: Judged) -> Readout {
        Readout {
            fps,
            frames: fps,
            over: [u32::from(worst_ms > 33), u32::from(worst_ms > 50), u32::from(worst_ms > 100)],
            logic_wait: Percent::test(10),
            game_frame_tenths: Some(60),
            rollbacks: 50,
            reruns: 110,
            frame_tenths: 10_000 / fps.max(1),
            worst_ms,
            render: Percent::test(40),
            game: Percent::test(60),
            gpu_wait: Percent::test(30),
            in_present: Percent::test(2),
            memory: None,
            limit,
            presenter: Presenter::Dxgi,
            judged,
        }
    }

    fn head() -> Head {
        Head { revision: 92, match_id: 1, map: 1, stamp: Stamp::parse(b"2026-12-05_01-02-03").unwrap(), resolution: None,
               preset: None, settings: Settings::default() }
    }

    fn recording() -> Measured {
        Measured::new(head(), Phase::Loading)
    }

    #[test]
    fn a_row_is_small_numbers_and_letters() {
        let r = readout(143, 21, Limit::Gpu, Judged::Steady);
        assert_eq!(row(&r, Some(16), false).as_bytes(), b"143\t69\t21\t40\t60\t30\t2\t0\tG\t16\t10\t60\t50\t110\t0\t-\r\n");
        let d = Readout { game_frame_tenths: None, ..readout(38, 85, Limit::GameThread, Judged::Drop) };
        assert_eq!(row(&d, None, true).as_bytes(), b"38\t263\t85\t40\t60\t30\t2\t0\tT!\t?\t10\t?\t50\t110\t1\tJ\r\n");
    }

    #[test]
    fn the_header_names_the_match() {
        let h = Head { match_id: 0x1a2b_3c4d, map: 39, resolution: Resolution::new(2560, 1440), preset: Preset::new(3),
                       settings: setup_of(&options()).2, ..head() };
        let text = header(&h, Renderer::DirectX11);
        let text = core::str::from_utf8(text.as_bytes()).unwrap();
        assert!(text.starts_with("srp_perf 2\tmatch 0x1a2b3c4d\tmap 39\trevision 92\t"), "{text}");
        assert!(text.contains("\tdx11\t2560x1440\tpreset 3\taa 2xtaa\tao ssdo\tshadows high\ttextures high\t\
                               geometry medium\tdecorations ?\tstart 2026-12-05_01-02-03\r\nfps\t"), "{text}");
        assert!(text.ends_with("\tlimit\tplayers\twait\tgame10\trollbacks\treruns\tover33\tjoin\r\n"), "{text}");
    }

    #[test]
    fn the_join_is_kept_apart_and_the_played_seconds_summed() {
        let mut rec = recording();
        // loading: a long load frame and a slow second, then the first world and its tail
        let first = rec.second(&readout(5, 2757, Limit::None, Judged::Steady), None);
        assert!(first.header.is_some() && first.row.as_bytes().ends_with(b"\tJ\r\n"));
        let next = rec.second(&readout(40, 300, Limit::RenderThread, Judged::Steady), Some(1));
        assert!(next.header.is_none());
        rec.phase = rec.phase.loaded();
        for _ in 0..JOIN_TAIL_SECONDS {
            rec.second(&readout(90, 120, Limit::Gpu, Judged::Steady), Some(16));
        }
        assert_eq!(rec.phase, Phase::Played);
        // a resync's load later starts no join
        rec.phase = rec.phase.loaded();
        assert_eq!(rec.phase, Phase::Played);
        for _ in 0..90 {
            rec.second(&readout(120, 12, Limit::Gpu, Judged::Steady), Some(16));
        }
        for _ in 0..9 {
            rec.second(&readout(60, 30, Limit::Vsync, Judged::Steady), Some(3));
        }
        rec.second(&readout(20, 90, Limit::GameThread, Judged::Drop), None);
        let s = rec.summary(When::Ended).unwrap();
        assert_eq!((s.join().seconds, s.join().worst_ms), (12, 2757));
        let p = s.played().unwrap();
        assert_eq!((p.seconds(), p.fps_median(), p.fps_low(), p.worst_ms(), p.drops()), (100, 120, 60, 90, 1));
        let l = p.limits();
        assert_eq!((l.gpu, l.frame_cap, l.game_thread), (90, 9, 1));
        let b = p.buckets();
        assert_eq!((b[0].seconds, b[0].fps_median, b[3].seconds, b[3].fps_median), (9, 60, 90, 120));
        assert_eq!(p.frames(), FrameCounts { frames: 90 * 120 + 9 * 60 + 20, over_33: 1, over_50: 1, over_100: 0 });
        assert_eq!(p.game().frame_tenths, Some(Centre { median: 60, p90: 60 }));
        assert_eq!((p.rollbacks().mean_tenths, p.rollbacks().worst_minute_tenths), (500, 500));
        assert_eq!(p.capped(), Capped { render: [0, 0, 9, 0, 0], gpu: [0, 9, 0, 0, 0] });
        // the carrier round-trips through the server's parse
        let (bytes, len) = Report::Perf(s).part(1, 0).unwrap();
        let carrier = srp_validate::report::Carrier::parse(&bytes[..len]).unwrap();
        assert_eq!(carrier.body, srp_validate::report::Body::Perf(s));
        // only the join so far: a summary with no played seconds
        let mut early = recording();
        early.second(&readout(5, 900, Limit::None, Judged::Steady), None);
        assert_eq!(early.summary(When::Minute(Minute::FIRST)).unwrap().played(), None);
        assert_eq!(recording().summary(When::Ended), None);
    }

    #[test]
    fn histograms_and_minutes() {
        let mut h = Histogram::EMPTY;
        assert_eq!(h.at(500), None);
        for v in [10, 300, 301, 302, 2000, 50_000] {
            h.add(v);
        }
        assert_eq!((h.at(0), h.at(500), h.at(1000)), (Some(10), Some(300), Some(Histogram::value(255))));
        assert!((0..256).all(|b| Histogram::bin(Histogram::value(b)) == b));
        let mut m = Minutes::default();
        for second in 0..150 {
            m.add(if second < 60 { 10 } else { 40 });
        }
        // 60 s at 10, 60 at 40, 30 at 40: mean 28, worst minute 40
        assert_eq!(m.rate(150, 1000), Rate { mean_tenths: 280, worst_minute_tenths: 400 });
    }

    /// The render options of a player at 2560x1440, preset 3, with
    /// decorations at a value the menu does not set.
    fn options() -> GraphicsOptions {
        GraphicsOptions {
            antialiasing: 2,
            ambient_occlusion: 3,
            shadows: 2,
            textures: 2,
            geometry: 0,
            decorations: 7,
            preset: 3,
            width: 2560,
            height: 1440,
        }
    }

    #[test]
    fn the_render_options_give_the_setup() {
        let (resolution, preset, settings) = setup_of(&options());
        assert_eq!((resolution, preset), (Resolution::new(2560, 1440), Preset::new(3)));
        assert_eq!(settings, Settings {
            antialiasing: Some(AntiAliasing::Taa),
            ambient_occlusion: Some(AmbientOcclusion::Ssdo),
            shadows: Some(Shadows::High),
            textures: Some(Textures::High),
            geometry: Some(Geometry::Medium),
            decorations: None,
        });
        let odd = GraphicsOptions { antialiasing: 3, ambient_occlusion: 100, shadows: 4, textures: 3, geometry: 2,
                                    preset: 99, width: 70_000, ..options() };
        assert_eq!(setup_of(&odd), (None, None, Settings::default()));
    }
}
