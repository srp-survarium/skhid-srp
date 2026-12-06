//! Patch 286: the measurements a player collects with the launcher's "Measure
//! performance" (`srp_perf_collect on` in user.cfg, which its settings gear's
//! menu writes; docs/notes/perf-readout.md, "Collected"). Patch 285 measures
//! the seconds; this writes every second of a match to a file of its own in
//! `game\logs` and, at the match's end, sends the server a summary (client
//! report kind 6, `srp_validate::perf_report`), which the server logs.
//!
//! - A match's options read (`static_info.options_read`, the logic thread;
//!   never a replay's): with the setting on, a match is recorded: its file
//!   made (`srp_perf.<its start>.log`, the oldest of the kind deleted past
//!   100 files or 500 MiB: `run_log`), its header waiting for the first
//!   second (the renderer is known then).
//! - Each match frame's player icons update (`player_icons.update_start`):
//!   every second patch 285 measured since the last one written, a row of the
//!   file and a count of the match's summary.
//! - The match closing (`match_recovery.close`): the summary sent (once,
//!   while the link is up) and logged, then the whole record of its seconds
//!   (client report kind 7, `srp_validate::perf_record`: 13 bytes a second,
//!   the first 78 minutes at most, in up to 134 carriers), the file closed.
//!   The seconds are kept for it in 64 KiB of pages of their own, taken at
//!   the options read and given back with the recording.
//!
//! The file: a header line (`srp_perf 1`, the match, its map, the exe's
//! revision, the renderer, resolution, preset and graphics settings, the
//! start), the columns'
//! names, then a row a second of small numbers: fps, frame time in tenths of
//! a ms, worst frame ms, render %, game %, GPU wait %, in Present %, video
//! memory MiB (0 unknown), the limit's letter (`limit_letter`), and `!` after
//! it for a drop. About 30 bytes a second: a 15-minute match is about 27 KB.

#![forbid(unsafe_code)]

use crate::hud_options::PERF_COLLECT;
use crate::perf_readout::{self, Judged, Limit, Readout, Run};
use crate::vostok::baker::revision;
use crate::vostok::clock::FileTime;
use crate::vostok::files::File;
use crate::vostok::log::{Piece::{Dec, Hex, Text}, line};
use crate::vostok::memory_profile::{Room, reserve};
use crate::vostok::packet_recovery::Connection;
use crate::vostok::perf::Presenter;
use crate::vostok::render_stage::{GraphicsOptions, graphics_options};
use crate::vostok::run_log::{Kind, Stamp};
use crate::vostok::{Context, Flow, Lock, NoExit, OptionsRead};
use srp_validate::perf_report::{
    AmbientOcclusion, AntiAliasing, Decorations, Geometry, LimitSeconds, MAX_WORST_MS, Preset, Renderer, Resolution,
    Settings, Shadows, Summary, Textures, Values,
};
use srp_validate::perf_record::{self, Row};
use srp_validate::report::Report;

/// A frame rate counted in the histogram, at most (one above is counted here).
const FPS_ROOM: usize = 512;

/// A match's numbers so far, for its summary.
struct Tally {
    /// Seconds by their frame rate (0..FPS_ROOM - 1, the last one and above).
    fps: [u16; FPS_ROOM],
    limits: LimitSeconds,
    drops: u16,
    /// The worst frame, ms; one of a minute or more (the game minimised, a
    /// load, a long hitch) is counted as the report's [`MAX_WORST_MS`], so it
    /// still has its summary: "a minute or more".
    worst_ms: u16,
    renderer: Option<Renderer>,
}

impl Tally {
    const EMPTY: Tally =
        Tally { fps: [0; FPS_ROOM], limits: LimitSeconds { frame_cap: 0, video_memory: 0, gpu: 0, game_thread: 0,
                                                           render_thread: 0, none: 0 },
                drops: 0, worst_ms: 0, renderer: None };

    fn count(&mut self, r: &Readout) {
        let slot = (r.fps as usize).min(FPS_ROOM - 1);
        self.fps[slot] = self.fps[slot].saturating_add(1);
        let l = &mut self.limits;
        let bucket = match r.limit {
            Limit::FrameCap | Limit::Vsync | Limit::Outside => &mut l.frame_cap,
            Limit::VideoMemory => &mut l.video_memory,
            Limit::Gpu | Limit::GpuOrVsync => &mut l.gpu,
            Limit::GameThread => &mut l.game_thread,
            Limit::RenderThread => &mut l.render_thread,
            Limit::None => &mut l.none,
        };
        *bucket = bucket.saturating_add(1);
        if r.judged == Judged::Drop {
            self.drops = self.drops.saturating_add(1);
        }
        self.worst_ms = self.worst_ms.max(r.worst_ms.min(u32::from(MAX_WORST_MS)) as u16);
        self.renderer.get_or_insert(renderer_of(r.presenter));
    }

    fn seconds(&self) -> u32 {
        self.fps.iter().map(|&n| u32::from(n)).sum()
    }

    /// The frame rate of the second at `per_mille` of the seconds ordered by
    /// frame rate (500: the median, 10: the 1 % low).
    fn fps_at(&self, per_mille: u32) -> u16 {
        let rank = self.seconds() * per_mille / 1000;
        let mut seen = 0;
        for (fps, &n) in self.fps.iter().enumerate() {
            seen += u32::from(n);
            if seen > rank {
                return fps as u16;
            }
        }
        (FPS_ROOM - 1) as u16
    }

    fn summary(&self, setup: &Setup) -> Option<Summary> {
        Summary::new(Values {
            revision: setup.revision,
            fps_median: self.fps_at(500),
            fps_low: self.fps_at(10),
            worst_ms: self.worst_ms,
            limits: self.limits,
            drops: self.drops,
            renderer: self.renderer?,
            resolution: setup.resolution,
            preset: setup.preset,
            settings: setup.settings,
        })
    }
}

fn renderer_of(presenter: Presenter) -> Renderer {
    match presenter {
        Presenter::Dxgi => Renderer::DirectX11,
        Presenter::Dxvk => Renderer::Vulkan,
    }
}

/// The limit as the record names it.
fn record_limit(limit: Limit) -> perf_record::Limit {
    match limit {
        Limit::FrameCap => perf_record::Limit::FrameCap,
        Limit::VideoMemory => perf_record::Limit::VideoMemory,
        Limit::Gpu => perf_record::Limit::Gpu,
        Limit::GpuOrVsync => perf_record::Limit::GpuOrVsync,
        Limit::Vsync => perf_record::Limit::Vsync,
        Limit::Outside => perf_record::Limit::Outside,
        Limit::GameThread => perf_record::Limit::GameThread,
        Limit::RenderThread => perf_record::Limit::RenderThread,
        Limit::None => perf_record::Limit::None,
    }
}

/// The limit's letter in the file (the server's file has the same).
pub fn limit_letter(limit: Limit) -> u8 {
    record_limit(limit).letter()
}

/// A second's row of the record.
fn record_row(r: &Readout) -> Row {
    Row::clamped(perf_record::Values {
        fps: r.fps,
        frame_tenths: r.frame_tenths,
        worst_ms: r.worst_ms,
        render: r.render.get(),
        game: r.game.get(),
        gpu_wait: r.gpu_wait.get(),
        in_present: r.in_present.get(),
        video_memory_mib: r.memory.map(|m| m.used),
        limit: record_limit(r.limit),
        judged: match r.judged {
            Judged::Steady => perf_record::Judged::Steady,
            Judged::Drop => perf_record::Judged::Drop,
        },
    })
}

/// The match's seconds for its record: the first
/// [`perf_record::MAX_SECONDS`] of them.
struct Seconds {
    room: Room<Row>,
    len: usize,
}

impl Seconds {
    fn new(thread: &crate::vostok::Thread) -> Option<Seconds> {
        reserve(thread, usize::from(perf_record::MAX_SECONDS)).map(|room| Seconds { room, len: 0 })
    }

    fn push(&mut self, row: Row) {
        if let Some(slot) = self.room.items().get_mut(self.len) {
            *slot = row;
            self.len += 1;
        }
    }

    fn rows(&mut self) -> &[Row] {
        let len = self.len;
        self.room.items().get(..len).unwrap_or_default()
    }
}

/// What a match's header says beside its seconds: the render options'
/// resolution, preset and graphics settings at its start (what the game runs
/// with: menu Apply, the console and user.cfg all set them), the match, its
/// map, its start.
#[derive(Clone, Copy)]
struct Setup {
    revision: u8,
    match_id: u32,
    map: u16,
    stamp: Stamp,
    resolution: Option<Resolution>,
    preset: Option<Preset>,
    settings: Settings,
}

/// A match being recorded: its file (None: none could be made; the summary
/// still counts), its seconds for the record (None: no pages for them; the
/// summary still goes), whether its header is written, the last second
/// written.
struct Recording {
    setup: Setup,
    file: Option<File>,
    seconds: Option<Seconds>,
    header: Header,
    written: Option<(Run, u32)>,
    tally: Tally,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    Waiting,
    Written,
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

/// A line of text built in place (a row, the header).
struct Buffer {
    bytes: [u8; 256],
    len: usize,
}

impl Buffer {
    fn new() -> Buffer {
        Buffer { bytes: [0; 256], len: 0 }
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

    fn hex(&mut self, n: u32) -> &mut Buffer {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        self.push(b"0x");
        for shift in (0..8).rev() {
            self.push(&[DIGITS[(n >> (shift * 4) & 0xF) as usize]]);
        }
        self
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// A second's row.
fn row(r: &Readout) -> Buffer {
    let mut t = Buffer::new();
    for n in [r.fps, r.frame_tenths, r.worst_ms, r.render.get(), r.game.get(), r.gpu_wait.get(), r.in_present.get(),
              r.memory.map_or(0, |m| m.used)] {
        t.dec(n).push(b"\t");
    }
    t.push(&[limit_letter(r.limit)]);
    if r.judged == Judged::Drop {
        t.push(b"!");
    }
    t.push(b"\r\n");
    t
}

/// The header's two lines.
fn header(setup: &Setup, renderer: Renderer) -> Buffer {
    let mut t = Buffer::new();
    t.push(b"srp_perf 1\tmatch ").hex(setup.match_id).push(b"\tmap ").dec(u32::from(setup.map));
    t.push(b"\trevision ").dec(u32::from(setup.revision)).push(b"\t").push(renderer.word().as_bytes());
    match setup.resolution {
        Some(r) => t.push(b"\t").dec(u32::from(r.width())).push(b"x").dec(u32::from(r.height())),
        None => t.push(b"\tresolution ?"),
    };
    match setup.preset {
        Some(p) => t.push(b"\tpreset ").dec(u32::from(p.get())),
        None => t.push(b"\tpreset ?"),
    };
    let s = setup.settings;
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
    t.push(b"\tstart ").push(&setup.stamp.text());
    t.push(b"\r\nfps\tframe10\tworst\trender\tgame\tgpu\tpresent\tvram\tlimit\r\n");
    t
}

pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if !PERF_COLLECT.on(thread) {
        RECORDING.with(thread, |recording| *recording = None);
        return Flow::Continue;
    }
    let Some(options) = OptionsRead::at_static_info(ctx) else { return Flow::Continue };
    let game = options.context(false);
    let Some(stamp) = FileTime::now(thread).local(thread).and_then(Stamp::of) else { return Flow::Continue };
    let (resolution, preset, settings) = graphics_options().map_or((None, None, Settings::default()), |o| setup_of(&o));
    let setup = Setup { revision: revision(), match_id: game.id, map: game.map.get(), stamp, resolution, preset, settings };
    let file = Kind::PERF.create_next(stamp);
    if file.is_none() {
        line(&[Text("perf collect: no file made in game\\logs; the match's summary is still counted")]);
    }
    let seconds = Seconds::new(thread);
    if seconds.is_none() {
        line(&[Text("perf collect: no room for the match's seconds; its summary still goes, no record")]);
    }
    RECORDING.with(thread, |recording| {
        *recording =
            Some(Recording { setup, file, seconds, header: Header::Waiting, written: None, tally: Tally::EMPTY });
    });
    Flow::Continue
}


pub fn on_update_icons(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(seconds) = perf_readout::seconds(thread) else { return Flow::Continue };
    RECORDING.with(thread, |recording| {
        let Some(rec) = recording else { return };
        let told = rec.written.filter(|&(run, _)| run == seconds.run).map(|(_, number)| number);
        for number in seconds.after(told) {
            let Some(readout) = seconds.get(number) else { continue };
            if rec.header == Header::Waiting {
                let head = header(&rec.setup, renderer_of(readout.presenter));
                if let Some(file) = &mut rec.file {
                    file.write(head.as_bytes());
                }
                rec.header = Header::Written;
            }
            if let Some(file) = &mut rec.file {
                file.write(row(&readout).as_bytes());
            }
            rec.tally.count(&readout);
            if let Some(kept) = &mut rec.seconds {
                kept.push(record_row(&readout));
            }
            rec.written = Some((seconds.run, number));
        }
    });
    Flow::Continue
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mut rec) = RECORDING.with(thread, Option::take) else { return Flow::Continue };
    let Some(summary) = rec.tally.summary(&rec.setup) else {
        match rec.tally.seconds() {
            0 => line(&[Text("perf collect: the match closed with no second measured")]),
            // the one bound the tally can pass: the report's four hours
            seconds => line(&[Text("perf collect: the match's "), Dec(seconds),
                              Text(" seconds are past the report's four hours: no summary")]),
        }
        return Flow::Continue;
    };
    let connection = Connection::at_close(ctx);
    let told = connection.as_ref().is_some_and(|c| c.tell(&Report::Perf(summary)));
    let l = summary.limits();
    line(&[Text("perf collect: match "), Hex(rec.setup.match_id), Text(", "), Dec(u32::from(summary.seconds())),
           Text(" s, fps median "), Dec(u32::from(summary.fps_median())), Text(" low "),
           Dec(u32::from(summary.fps_low())), Text(", worst "), Dec(u32::from(summary.worst_ms())),
           Text(" ms, seconds by limit: cap "), Dec(u32::from(l.frame_cap)), Text(" memory "),
           Dec(u32::from(l.video_memory)), Text(" gpu "), Dec(u32::from(l.gpu)), Text(" game "),
           Dec(u32::from(l.game_thread)), Text(" render "), Dec(u32::from(l.render_thread)), Text(" none "),
           Dec(u32::from(l.none)), Text(", drops "), Dec(u32::from(summary.drops())),
           Text(if told { "; told the server" } else { "; not told (no link or no room)" })]);
    let header = perf_record::Header {
        revision: rec.setup.revision,
        renderer: summary.renderer(),
        resolution: rec.setup.resolution,
        preset: rec.setup.preset,
        settings: rec.setup.settings,
    };
    let Some(kept) = &mut rec.seconds else { return Flow::Continue };
    let seconds = kept.len as u32;
    let Some(record) = perf_record::Record::new(header, kept.rows()) else { return Flow::Continue };
    let report = Report::PerfRecord(record);
    let sent = told && connection.as_ref().is_some_and(|c| c.tell(&report));
    line(&[Text("perf collect: the record of "), Dec(seconds), Text(" s in "), Dec(u32::from(report.parts())),
           Text(if sent { " parts; told the server" } else { " parts; not told (no link or no room)" })]);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf_readout::Percent;

    fn readout(fps: u32, worst_ms: u32, limit: Limit, judged: Judged) -> Readout {
        Readout {
            fps,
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

    #[test]
    fn a_row_is_small_numbers_and_a_letter() {
        let r = readout(143, 21, Limit::Gpu, Judged::Steady);
        assert_eq!(row(&r).as_bytes(), b"143\t69\t21\t40\t60\t30\t2\t0\tG\r\n");
        let d = readout(38, 85, Limit::GameThread, Judged::Drop);
        assert_eq!(row(&d).as_bytes(), b"38\t263\t85\t40\t60\t30\t2\t0\tT!\r\n");
        assert!(row(&r).as_bytes().len() <= 32);
    }

    #[test]
    fn a_seconds_record_row_is_its_file_row() {
        let d = readout(38, 85, Limit::GameThread, Judged::Drop);
        let r = record_row(&d);
        assert_eq!((r.fps(), r.frame_tenths(), r.worst_ms()), (38, 263, 85));
        assert_eq!((r.render().get(), r.game().get(), r.gpu_wait().get(), r.in_present().get()), (40, 60, 30, 2));
        assert_eq!((r.video_memory_mib(), r.limit().letter(), r.judged()), (None, b'T', perf_record::Judged::Drop));
        // past the record's bounds: taken to them
        let fast = record_row(&readout(9000, 70_000, Limit::Outside, Judged::Steady));
        assert_eq!((fast.fps(), fast.worst_ms(), fast.limit().letter()), (2000, 60_000, b'O'));
        let limits = [Limit::FrameCap, Limit::VideoMemory, Limit::Gpu, Limit::GpuOrVsync, Limit::Vsync, Limit::Outside,
                      Limit::GameThread, Limit::RenderThread, Limit::None];
        assert_eq!(limits.map(limit_letter), *b"CMGDVOTRN");
    }

    #[test]
    fn the_header_names_the_match() {
        let setup = Setup {
            revision: 85,
            match_id: 0x1a2b_3c4d,
            map: 39,
            stamp: Stamp::parse(b"2026-12-05_01-02-03").unwrap(),
            resolution: Resolution::new(2560, 1440),
            preset: Preset::new(3),
            settings: setup_of(&options()).2,
        };
        let text = header(&setup, Renderer::DirectX11);
        let text = core::str::from_utf8(text.as_bytes()).unwrap();
        assert!(text.starts_with("srp_perf 1\tmatch 0x1a2b3c4d\tmap 39\trevision 85\t"), "{text}");
        assert!(text.contains("\tdx11\t2560x1440\tpreset 3\taa 2xtaa\tao ssdo\tshadows high\ttextures high\t\
                               geometry medium\tdecorations ?\tstart 2026-12-05_01-02-03\r\nfps\t"), "{text}");
    }

    #[test]
    fn the_tally_sums_a_match() {
        let mut tally = Tally::EMPTY;
        for _ in 0..90 {
            tally.count(&readout(120, 12, Limit::Gpu, Judged::Steady));
        }
        for _ in 0..9 {
            tally.count(&readout(60, 30, Limit::Vsync, Judged::Steady));
        }
        tally.count(&readout(20, 90, Limit::GameThread, Judged::Drop));
        let setup = Setup { revision: 85, match_id: 1, map: 1, stamp: Stamp::parse(b"2026-12-05_01-02-03").unwrap(),
                            resolution: None, preset: None, settings: Settings::default() };
        let s = tally.summary(&setup).unwrap();
        assert_eq!((s.seconds(), s.fps_median(), s.fps_low(), s.worst_ms(), s.drops()), (100, 120, 60, 90, 1));
        let l = s.limits();
        assert_eq!((l.gpu, l.frame_cap, l.game_thread), (90, 9, 1));
        // a frame rate past the histogram is counted at its top
        let mut fast = Tally::EMPTY;
        fast.count(&readout(900, 2, Limit::None, Judged::Steady));
        assert_eq!(fast.fps_at(500), (FPS_ROOM - 1) as u16);
        // nothing measured: no summary
        assert!(Tally::EMPTY.summary(&setup).is_none());
    }

    #[test]
    fn a_frame_of_a_minute_or_more_keeps_the_summary() {
        let setup = Setup { revision: 85, match_id: 1, map: 1, stamp: Stamp::parse(b"2026-12-05_01-02-03").unwrap(),
                            resolution: None, preset: None, settings: Settings::default() };
        let mut tally = Tally::EMPTY;
        for _ in 0..30 {
            tally.count(&readout(120, 12, Limit::Gpu, Judged::Steady));
        }
        tally.count(&readout(0, 70_000, Limit::None, Judged::Drop)); // the game minimised for 70 s
        let s = tally.summary(&setup).unwrap();
        assert_eq!((s.seconds(), s.worst_ms(), s.drops()), (31, MAX_WORST_MS, 1));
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
        // values outside each set unknown, a resolution past a u16 too
        let odd = GraphicsOptions { antialiasing: 3, ambient_occlusion: 100, shadows: 4, textures: 3, geometry: 2,
                                    preset: 99, width: 70_000, ..options() };
        assert_eq!(setup_of(&odd), (None, None, Settings::default()));
    }
}
