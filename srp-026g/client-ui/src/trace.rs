//! Optional local diagnostics for the native transition. Only lifecycle
//! events, counts, address-space totals and aggregate rendering errors
//! enter the normal log. A separate local test option adds the positions
//! of a fixed set of controls. No method names, arguments,
//! account data, key presses or mouse coordinates.
#![forbid(unsafe_code)]

mod cost;
pub(crate) mod timing;
pub(crate) use cost::Work;

use std::{
    env,
    fs::{File, OpenOptions},
    io::{LineWriter, Write},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

// The UI threads and game may append concurrently. Assemble each
// complete, bounded diagnostic line before writing to the append handle.
static LOG: LazyLock<Option<Mutex<LineWriter<File>>>> = LazyLock::new(|| {
    if env::var_os("SKHID_RUST_UI_TRACE")?.as_os_str() != "1" {
        return None;
    }
    let exe = env::current_exe().ok()?;
    let user = exe.parent()?.parent()?.parent()?.join("user");
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(user.join("skhid-ui.log"))
        .ok()?;
    Some(Mutex::new(LineWriter::with_capacity(4096, file)))
});

pub(crate) struct Event {
    message: &'static str,
    count: AtomicU32,
}

impl Event {
    const fn new(message: &'static str) -> Self {
        Self {
            message,
            count: AtomicU32::new(0),
        }
    }
    pub fn record(&self) {
        let Some(log) = LOG.as_ref() else {
            return;
        };
        let n = self.count.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        if n.is_power_of_two()
            && let Ok(mut file) = log.try_lock()
        {
            let _ = writeln!(file, "{} {n}", self.message);
        }
    }
}

pub static LOADED: Event = Event::new("DLL loaded");
pub static OPEN: Event = Event::new("Cursor opened");
pub static ASSIGN: Event = Event::new("Movie handler assigned");
pub static RETIRED: Event = Event::new("Movie handler retired by game");
pub static ITEMS: Event = Event::new("Item dictionary received");
pub static INVENTORY: Event = Event::new("Inventory received");
pub static NO_SELLER: Event = Event::new("Inventory arrived before seller selection");
pub static MISSING_ROW: Event = Event::new("Inventory includes an undefined row");
pub static LABELS: Event = Event::new("Movie translations received");
pub static BOUND: Event = Event::new("Movie function bound");
pub static NATIVE_ACTION: Event = Event::new("Native notification delivered");
pub static NATIVE_CALL: Event = Event::new("Native function completed");
pub static INACTIVE: Event = Event::new("Inactive movie handler");
pub static EXPIRED: Event = Event::new("Unclaimed movie request expired");
pub static UNHANDLED: Event = Event::new("Unrecognized movie callback");
pub static QUERY: Event = Event::new("Movie value returned");
pub static RELEASED: Event = Event::new("Native movie released");
pub static SETUP: Event = Event::new("Unexpected movie settings");
pub static FALLBACK: Event = Event::new("Target unavailable");
pub static MOVE: Event = Event::new("Pointer updated");
pub static SELECT: Event = Event::new("Cursor selected");
pub static CLOSE: Event = Event::new("View closed");
pub static SCREEN: Event = Event::new("Screen opened");
pub static COMMAND: Event = Event::new("Movie updated");
pub static CALLBACK: Event = Event::new("Movie callback observed");
pub static INPUT: Event = Event::new("Input consumed");
static TIMING_FULL: Event = Event::new("Input timing sample skipped");
pub static SENT: Event = Event::new("Movie action delivered");
pub static REPLAY_SENT: Event = Event::new("Replay action delivered");
pub fn replay(action: ui_abi::ReplayAction) {
    use ui_abi::{Perspective, ReplayAction::*};
    static FIRST: Event = Event::new("Replay first person");
    static THIRD: Event = Event::new("Replay third person");
    static FREE: Event = Event::new("Replay free camera");
    static SMOOTH: Event = Event::new("Replay camera smoothing");
    static TOGGLE: Event = Event::new("Replay playback toggled");
    static SEEK: Event = Event::new("Replay seek");
    static SPEED: Event = Event::new("Replay speed");
    REPLAY_SENT.record();
    match action {
        Follow(_, Perspective::FirstPerson) => FIRST.record(),
        Follow(_, Perspective::ThirdPerson) => THIRD.record(),
        FreeView => FREE.record(),
        Smooth(_) => SMOOTH.record(),
        Toggle(_) => TOGGLE.record(),
        Seek(_) => SEEK.record(),
        Rate(_) => SPEED.record(),
        Sound(_) => (),
    }
}
pub static RASTER: Event = Event::new("Screen rasterized");
pub static REJECTED: Event = Event::new("Update rejected");
pub static UNKNOWN: Event = Event::new("Movie refused, it has no Rust view");
pub static NO_SAMPLE: Event = Event::new("Comparison unavailable");
pub static REPAINT_MISMATCH: Event = Event::new("Partial redraw mismatch");
pub static REDRAWS: Event = Event::new("Partial redraw matched fresh frame");
pub static UPLOADS: Event = Event::new("Partial upload matched complete frame");
pub static UPLOAD_MISMATCH: Event = Event::new("Partial upload mismatch");
pub static UPLOAD_UNAVAILABLE: Event = Event::new("Partial upload readback unavailable");

pub fn verify_draw() -> bool {
    static ENABLED: LazyLock<bool> =
        LazyLock::new(|| enabled() && env::var("SKHID_RUST_UI_VERIFY").as_deref() == Ok("1"));
    *ENABLED
}

pub fn created(movie: crate::Movie) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(file, "Native {movie:?} created");
    }
}

pub fn presented(movie: crate::Movie) {
    static DRAWS: [AtomicU32; crate::Movie::ALL.len()] =
        [const { AtomicU32::new(0) }; crate::Movie::ALL.len()];
    let Some(log) = LOG.as_ref() else { return };
    timing::displayed(movie);
    let n = DRAWS[movie as usize]
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1);
    if n.is_power_of_two()
        && let Ok(mut file) = log.try_lock()
    {
        let _ = writeln!(file, "{movie:?} presented {n}");
    }
}

pub fn opened(movie: crate::Movie, free: usize, region: usize) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(
            file,
            "{movie:?} requested, {} MiB free, largest region {} MiB",
            free >> 20,
            region >> 20
        );
    }
}

pub fn worker_finished(movie: crate::Movie) {
    let Some(log) = LOG.as_ref() else { return };
    // Player::run owns the view and all its asset handles. Measure only
    // after they have gone out of scope, on their original worker.
    let (free, region) = crate::ffi::space();
    if let Ok(mut file) = log.lock() {
        let _ = writeln!(
            file,
            "{movie:?} worker finished, {} MiB free, largest region {} MiB",
            free >> 20,
            region >> 20
        );
    }
}

pub fn enabled() -> bool {
    LOG.is_some()
}

pub fn unsupported(reason: ui_abi::Reason) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(file, "Unsupported operation, {reason:?}");
    }
}

pub fn rejected_member(source: Option<std::num::NonZeroU32>) {
    static MISSING: Event = Event::new("Member rejected, no source");
    let Some(source) = source else {
        return MISSING.record();
    };
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(file, "Member rejected, game return {source:x}");
    }
}

/// Report only the error category and fixed screen name. Caller-selected
/// path components, arguments and text never reach diagnostics.
pub(crate) fn fault(movie: crate::Movie, fault: ui_model::Fault) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(file, "Control failed, {movie:?} {fault:?}");
    }
}

pub fn failed(movie: crate::Movie, error: &crate::Error) {
    use crate::Error;
    let reason = match error {
        Error::Movie(_) | Error::Swf(_) => "unsupported movie",
        Error::Render(_) => "render",
        Error::Write(_) => "write",
        Error::Control(_) => "control",
        Error::Startup => "startup",
        Error::Unavailable => "unavailable",
        Error::Path => "unsupported path",
        Error::UnknownObject => "unknown object argument",
        Error::UnknownArray => "unknown array argument",
        Error::UnknownMemberTarget => "unknown member target",
        Error::ArrayMember => "named array member",
        Error::UnknownArrayTarget => "unknown array target",
        Error::Nesting => "cyclic or deeply nested arguments",
        Error::Rejected => "rejected control call",
        Error::Memory => "memory limit",
    };
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(file, "{movie:?} stopped, {reason}");
    }
}

pub fn align() -> bool {
    static MEASURE: LazyLock<bool> =
        LazyLock::new(|| enabled() && env::var("SKHID_RUST_UI_ALIGN").as_deref() == Ok("1"));
    *MEASURE
}

pub fn offsets(movie: crate::Movie, offsets: &[crate::difference::alignment::Alignment]) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        for item in offsets {
            let _ = writeln!(
                file,
                "{movie:?} alignment {:?}, {} differ by >64, Rust offset {:?}, error reduction {}%, bright {:?} {}%, amount {:?}",
                item.cell,
                item.large,
                item.all.offset,
                item.all.improvement,
                item.bright.offset,
                item.bright.improvement,
                item.amount
            );
        }
    }
}

pub fn difference(movie: crate::Movie, stats: &crate::difference::Difference) {
    if let Some(log) = LOG.as_ref()
        && let Ok(mut file) = log.lock()
    {
        let _ = writeln!(
            file,
            "{movie:?} compared {} pixels, {} differ by >8, mean RGB error {:.3}, peak {}",
            stats.pixels,
            stats.outside,
            stats.mean(),
            stats.peak
        );
        let _ = writeln!(
            file,
            "{movie:?} active {}, mean RGB error {:.3}, original only {}, Rust only {}, {} differ by >64 overall",
            stats.active,
            stats.active_mean(),
            stats.original_only,
            stats.rust_only,
            stats.large
        );
    }
}

/// One meter per worker. Time actual draws, including the view's
/// display-list walk. The interval also includes idle time and is not
/// a measure of game FPS.
pub(crate) struct Meter {
    kind: crate::Movie,
    start: std::time::Instant,
    timings: crate::screen::metrics::Samples<128>,
    next_space: Option<std::time::Instant>,
    layout: Option<Layout>,
}

struct Layout {
    after: std::time::Instant,
    previous: Vec<crate::ControlPoint>,
    panel: Option<Panel>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Hidden,
    Detached,
    Waiting,
    Empty,
    Unbuilt,
    Disabled,
    Ready,
    Inventory,
    Shop,
    Gameplay,
    Controls,
    Video,
    Audio,
}

fn panel(stage: &mut crate::Stage) -> Panel {
    use crate::Value::{Bool, Number};
    if stage.get("root.visible").ok() != Some(Bool(true)) {
        return Panel::Hidden;
    }
    if !matches!(stage.get("root.topMenu.stage.stageWidth"), Ok(Number(_))) {
        return Panel::Detached;
    }
    if stage.get("root.topMenu.initialized").ok() != Some(Bool(true)) {
        return Panel::Waiting;
    }
    if !matches!(stage.get("root.topMenu.tabPage.dataProvider.length"), Ok(Number(n)) if n >= 3.) {
        return Panel::Empty;
    }
    if stage.get("root.inventory_list.visible").ok() == Some(Bool(true)) {
        return match stage.get("root.topMenu.tabPage.selectedIndex") {
            Ok(Number(2.)) => Panel::Shop,
            _ => Panel::Inventory,
        };
    }
    match stage.inventory_tab() {
        Ok(Some(true)) => Panel::Ready,
        Ok(Some(false)) => Panel::Disabled,
        _ => Panel::Unbuilt,
    }
}

fn settings(stage: &mut crate::Stage) -> Panel {
    use crate::Value::{Bool, Number};
    if stage.get("root.settings_window.visible").ok() != Some(Bool(true)) {
        return Panel::Hidden;
    }
    match stage.get("root.settings_window.settings_content.currentFrame") {
        Ok(Number(1.)) => Panel::Gameplay,
        Ok(Number(2.)) => Panel::Controls,
        Ok(Number(3.)) => Panel::Video,
        Ok(Number(4.)) => Panel::Audio,
        _ => Panel::Waiting,
    }
}

impl Meter {
    pub fn new(kind: crate::Movie) -> Option<Self> {
        LOG.as_ref()?;
        let start = std::time::Instant::now();
        let layout = (matches!(
            kind,
            crate::Movie::LobbyMenu
                | crate::Movie::LoginMenu
                | crate::Movie::MainMenu
                | crate::Movie::ReplayPlayer
                | crate::Movie::Hud
        ) && env::var("SKHID_RUST_UI_LAYOUT").as_deref() == Ok("1"))
        .then(|| Layout {
            after: start,
            previous: Vec::new(),
            panel: None,
        });
        Some(Self {
            kind,
            start,
            timings: crate::screen::metrics::Samples::default(),
            next_space: (kind != crate::Movie::Cursor
                && env::var("SKHID_RUST_UI_SPACE").as_deref() == Ok("1"))
            .then_some(start),
            layout,
        })
    }

    pub fn frame(&mut self, stage: &mut crate::Stage, begin: std::time::Instant) {
        let now = std::time::Instant::now();
        if let Some(draw) = self.timings.push(now - begin) {
            if let Some(log) = LOG.as_ref()
                && let Ok(mut file) = log.try_lock()
            {
                let _ = writeln!(
                    file,
                    "{:?} rendered 128 frames in {} ms, mean draw {} us, p50 {} us, p95 {} us, p99 {} us, peak {} us",
                    self.kind,
                    (now - self.start).as_millis(),
                    draw.mean.as_micros(),
                    draw.median.as_micros(),
                    draw.p95.as_micros(),
                    draw.p99.as_micros(),
                    draw.peak.as_micros(),
                );
                cost::report(self.kind, &mut *file);
            }
            self.start = now;
        }
        // Querying the full address space can be slow. Keep this out
        // of latency runs, and include memory used after startup.
        if let Some(due) = self.next_space.as_mut().filter(|due| now >= **due) {
            *due = now + std::time::Duration::from_secs(10);
            let (free, region) = crate::ffi::space();
            if let Some(log) = LOG.as_ref()
                && let Ok(mut file) = log.try_lock()
            {
                let _ = writeln!(
                    file,
                    "{:?} drawing, {} MiB free, largest region {} MiB",
                    self.kind,
                    free >> 20,
                    region >> 20
                );
            }
        }
        let Some(layout) = self.layout.as_mut().filter(|l| now >= l.after) else {
            return;
        };
        layout.after = now + std::time::Duration::from_millis(250);
        if matches!(self.kind, crate::Movie::LobbyMenu | crate::Movie::MainMenu) {
            let (name, current) = match self.kind {
                crate::Movie::LobbyMenu => ("Lobby", panel(stage)),
                crate::Movie::MainMenu => ("Settings", settings(stage)),
                _ => return,
            };
            let bar = if layout.panel != Some(current) && current == Panel::Unbuilt {
                // A zero-size or uninitialized bar cannot fit even one
                // renderer. Only measure these two layout properties.
                let width = match stage.get("root.topMenu.tabPage.width") {
                    Ok(crate::Value::Number(n)) => Some(n as u32),
                    _ => None,
                };
                let ready = stage.get("root.topMenu.tabPage.initialized").ok()
                    == Some(crate::Value::Bool(true));
                Some((width, ready))
            } else {
                None
            };
            if layout.panel != Some(current)
                && let Some(log) = LOG.as_ref()
                && let Ok(mut file) = log.lock()
            {
                let _ = writeln!(file, "{name} panel {current:?}");
                if let Some((width, ready)) = bar {
                    let _ = writeln!(file, "Lobby tab width {width:?}, initialized {ready}");
                }
                layout.panel = Some(current);
            }
        }
        if let Ok(centres) = stage.controls()
            && centres != layout.previous
            && let Some(log) = LOG.as_ref()
            && let Ok(mut file) = log.lock()
        {
            let points: Vec<_> = centres
                .iter()
                .map(|p| (p.control, p.centre.0, p.centre.1))
                .collect();
            let hits: Vec<_> = centres
                .iter()
                .filter_map(|p| p.contains_pointer.then_some(p.control))
                .collect();
            let _ = writeln!(file, "{:?} controls {points:?} over {hits:?}", self.kind);
            layout.previous = centres;
        }
    }
}
