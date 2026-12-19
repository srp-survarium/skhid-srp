//! Patch 422's views (frame_warp_stats.rs; docs/notes/frame-warp.md,
//! "Measure"): its sites written at the process's start, and a poll of the
//! mouse as the logic thread made it.

use core::ptr::read;
use core::sync::atomic::{AtomicBool, Ordering};

use super::{Context, InstallRefused};
use crate::raw;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Writes patch 422's sites (`frame_warp_stats.toml`'s hooks installed on
/// demand: mouse.polled, renderer.present_ok, renderer.gpu_waited), at
/// memory.arenas_ready alone, once: there only the main thread runs the
/// game's code (vostok::memory_profile's start, whose check this is), so no
/// thread runs the sites while they are written. Not called, the exe keeps
/// the game's bytes there.
pub fn start(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::frame_warp_stats_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main
    // thread alone runs the game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// A poll of the mouse that read it (`mouse.polled`: its state just copied
/// into the mouse), on the thread that runs engine_world::logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MousePoll {
    /// The logic's frames ticked (engine world +2ECh) during the tick that
    /// polls: logic_tick increments it after game::tick returns (0x1A104),
    /// so the tick's frame is the next.
    pub ticked: u32,
    /// The buttons held at this poll, a bit each (bit 0 the left button).
    pub held: u8,
    /// The same at the poll before (the poll's start copies them aside,
    /// 0x3B96B9..0x3B96C7).
    pub before: u8,
}

impl MousePoll {
    pub fn at(ctx: &Context<'_>) -> Option<MousePoll> {
        // SAFETY: ESI is mouse::execute's mouse at this site (0x3B968C, kept
        // to the returns), its lock held (taken at 0x3B96A9, released by the
        // site's own bytes): its two button bytes, which this thread wrote at
        // the poll's start and in 0x3B9610 just before.
        let (held, before) = unsafe {
            let mouse = raw::site::mouse_polled::mouse(ctx)?;
            (read(mouse.buttons()), read(mouse.last_buttons()))
        };
        // SAFETY: the engine world's global, set before engine_world::logic
        // runs (0x1881A) and cleared after; mouse::execute runs only inside
        // its tick (input_world::tick from game::tick, 0x1ECB67), on the
        // thread that runs it (the logic thread; the main one on one core),
        // the frame id's one writer.
        let ticked = unsafe { read(raw::image::engine_world().world()?.logic_frame_id()) };
        Some(MousePoll { ticked, held, before })
    }
}
