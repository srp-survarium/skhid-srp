//! How far a replay reads its records this frame (`replay.read_until`, read_replay_to 0x1EDEF0):
//! the game reads every record before `(frame time / 50 + 1) * 50` and applies each at once, at
//! its own time (replay_sur.md, "Playing"). A lower bound leaves the later records for a later
//! frame, whose world is then past them: each is applied in the past, as a late input in a match
//! (change_input -> insert_impl 0x2D1100 lowers the valid mark; game_world_core::move 0x2D2E40
//! loads the kept world before it at 0x2D2FF0 and plays the ticks again).
use core::sync::atomic::{AtomicBool, Ordering};

use super::{Context, InstallRefused, Reg};
use crate::raw;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Why [`start_forced_rollback`] wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefused {
    NotTheStart,
    Site(InstallRefused),
}

/// Writes patch 292's replay hooks (`forced_rollback.toml`'s on-demand sites: replay.read_until,
/// replay.seek_due, replay.move_to_cursor), at memory.arenas_ready alone, once: there only the main
/// thread runs the game's code (vostok::memory_profile's start, whose check this is), so no thread
/// runs the sites while they are written. Not called, the exe keeps the game's bytes there.
pub fn start_forced_rollback(ctx: &Context<'_>) -> Result<(), StartRefused> {
    if !super::memory_profile::at_start(ctx) || STARTED.swap(true, Ordering::AcqRel) {
        return Err(StartRefused::NotTheStart);
    }
    let sites = super::forced_rollback_on_demand();
    // SAFETY: checked above: inside allocate_region at the start, the main thread alone runs the
    // game's code until the jumps are written.
    let unlocked = unsafe { super::hook::unlock_on_demand(ctx.thread(), &sites) }.map_err(StartRefused::Site)?;
    unlocked.write();
    Ok(())
}

/// The match time (ms) the replay reads its records up to, this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadUntil(u32);

impl ReadUntil {
    /// At `replay.read_until`.
    pub fn at(ctx: &Context<'_>) -> ReadUntil {
        use raw::site::replay_read_until as site;
        // SAFETY: the site's EDX, a plain u32 the function just computed.
        ReadUntil(unsafe { site::until(ctx) })
    }

    pub fn ms(self) -> u32 {
        self.0
    }

    /// The records read up to `ms` instead (never later than the game's own bound: a record read
    /// early is applied early, which this is not for).
    pub fn lower_to(self, ctx: &mut Context<'_>, ms: u32) {
        if ms < self.0 {
            ctx.set_reg(Reg::Edx, ms);
        }
    }
}

/// The replay frame's key-frame test (`replay.seek_due`, 0x218C47..0x218C5D): the seek to the next
/// key frame fires only when the frame's `(clock / 50 + 1) * 50` equals its time, so a frame that
/// steps past it (a long frame) takes neither it nor any later one until the clock is 10 s past.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyFrameTest {
    clock: u32,
    next: u32,
}

impl KeyFrameTest {
    /// The ms past which the game gives a missed key frame up (0x218C39, its own 10 s test).
    const GIVEN_UP_MS: u32 = 10_000;

    /// At `replay.seek_due`.
    pub fn at(ctx: &Context<'_>) -> KeyFrameTest {
        use raw::site::replay_seek_due as site;
        // SAFETY: the site's ESI and ECX, plain u32 the frame just loaded.
        unsafe { KeyFrameTest { clock: site::clock(ctx), next: site::next(ctx) } }
    }

    /// A key frame this frame stepped past (within the game's 10 s) taken now: EDX made what the
    /// replayed `shr edx,4 / inc edx / imul edx,edx,32h` turn into the key frame's time, so the
    /// test that follows finds it equal and seeks to it (the clock set back to it).
    pub fn take_missed(self, ctx: &mut Context<'_>) -> bool {
        let tick = 50;
        let target = (self.clock / tick + 1) * tick;
        let missed = self.next >= tick && self.next.is_multiple_of(tick) && target > self.next
            && target - self.next < Self::GIVEN_UP_MS;
        if missed {
            ctx.set_reg(Reg::Edx, (self.next / tick - 1) << 4);
        }
        missed
    }
}
