//! The logic thread's pace against the render (patch 349,
//! docs/notes/low-latency.md): engine_world::logic (0x1A390) ticks a frame
//! (the input read at its start), then tests how far it is ahead of the
//! render: the render's frames ended (render world +160h's engine world
//! +28h, which the render thread adds one to when it has run a frame's
//! commands, its Present among them: end_frame_logic 0x1F1B3) plus one, and
//! it waits while its own frame id (+2ECh) is past that, polling with
//! Sleep(1) between the apc calls it runs (0x1A55D). So it may tick frame N+1
//! while the render still draws frame N.
//!
//! Here: the two tests seen as [`LeadTest`]s, whose allowed lead a patch
//! sets or which it makes wait (a tick held back), the render's end of a
//! frame told to the waiting logic by an event ([`Wake`]), so a wait for it
//! ends with it rather than at the next poll, and the render's frames ended
//! read at that end ([`frames_ended`]).

use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut};
use core::sync::atomic::{AtomicPtr, Ordering};

use super::context::{Context, Reg};
use super::hook::Thread;
use crate::raw;

/// How many frames the logic may tick past the render's last ended frame
/// before it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// The engine's own: one. The logic ticks frame N+1 (its input read)
    /// while the render draws frame N.
    OneFrame,
    /// None: the logic ticks a frame only once the render has ended the one
    /// before (its Present returned). Retail 0.69d0's "Minimize input lag".
    None,
}

impl Lead {
    /// The frames the logic may be past the render's frames ended.
    pub fn frames(self) -> u32 {
        match self {
            Lead::OneFrame => 1,
            Lead::None => 0,
        }
    }
}

/// engine_world::logic's test of its lead over the render, right before it
/// runs (`inc <reg>` / `cmp [ebp+2ECh],<reg>` / `jbe` on): the register holds
/// the render's frames ended, which the game adds one to.
pub struct LeadTest<'c, 't> {
    ctx: &'c mut Context<'t>,
    site: LeadSite,
}

/// Which of the two tests.
#[derive(Clone, Copy)]
enum LeadSite {
    AfterTick,
    InWait,
}

impl LeadSite {
    /// The register the test compares with.
    fn reg(self) -> Reg {
        match self {
            LeadSite::AfterTick => Reg::Edx,
            LeadSite::InWait => Reg::Eax,
        }
    }
}

impl<'c, 't> LeadTest<'c, 't> {
    /// After the tick (`engine.logic_lead`, 0x1A404: EDX).
    pub fn after_tick(ctx: &'c mut Context<'t>) -> LeadTest<'c, 't> {
        LeadTest { ctx, site: LeadSite::AfterTick }
    }

    /// In the wait, again after each poll (`engine.logic_lead_again`,
    /// 0x1A593: EAX).
    pub fn in_wait(ctx: &'c mut Context<'t>) -> LeadTest<'c, 't> {
        LeadTest { ctx, site: LeadSite::InWait }
    }

    pub fn thread(&self) -> &Thread {
        self.ctx.thread()
    }

    /// The render's frames ended.
    pub fn rendered(&self) -> u32 {
        self.ctx.reg(self.site.reg())
    }

    /// The logic's frames ticked (engine_world +2ECh).
    pub fn ticked(&self) -> Option<u32> {
        // SAFETY: EBP is engine_world::logic's engine world at both tests
        // (0x1A3A0 mov ebp,ecx, kept through the loop), alive while its
        // logic thread runs; its frame id is the logic thread's own.
        unsafe {
            let world = match self.site {
                LeadSite::AfterTick => raw::site::engine_logic_lead::world(self.ctx)?,
                LeadSite::InWait => raw::site::engine_logic_lead_again::world(self.ctx)?,
            };
            Some(*world.logic_frame_id())
        }
    }

    /// Whether the game's test, `lead` allowed, lets the logic tick on: its
    /// unsigned compare (`jbe`) of the frames ticked with the frames ended
    /// plus the lead, wrapping as the game's ids do.
    pub fn goes(&self, ticked: u32, lead: Lead) -> bool {
        ticked <= self.rendered().wrapping_add(lead.frames())
    }

    /// Makes the test wait whatever the render has ended (the tick held
    /// back): the register two under the frames ticked, so after the game's
    /// `inc` the compare (ticked at most ticked less one) fails. At frames
    /// ticked 0 no value does (the compare is unsigned): that tick goes.
    pub fn hold(&mut self, ticked: u32) {
        self.ctx.set_reg(self.site.reg(), ticked.wrapping_sub(2));
    }

    /// Lets the test allow `lead`: the game's `inc` then makes the compare
    /// the logic's frame id with the render's frames ended plus `lead`
    /// (wrapping as the game's ids do).
    pub fn allow(&mut self, lead: Lead) {
        match lead {
            Lead::OneFrame => {}
            Lead::None => {
                let rendered = self.rendered();
                self.ctx.set_reg(self.site.reg(), rendered.wrapping_sub(1));
            }
        }
    }
}

/// engine_world::logic's wait at its try of one apc call (`engine.logic_wait_poll`,
/// 0x1A4FF): with none queued the game polls (Sleep(1)) before its test again.
pub fn apc_call_queued(ctx: &Context<'_>) -> bool {
    // SAFETY: EDI is the logic thread's apc calls at this site (the apc
    // table's +30h, 0x1A4FC), a static of the engine's; its pending word is
    // the one the game reads here, on this thread (others queue a call and
    // set it).
    unsafe {
        raw::site::engine_logic_wait_poll::calls(ctx)
            .is_some_and(|calls| core::ptr::read_volatile(calls.pending()) != 0)
    }
}

/// The event the render sets at each end of a frame, once made: null until
/// then. Made by the logic thread ([`Wake::make`]), read by the render's.
static EVENT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// The render's end of a frame, told to the logic thread's wait: an
/// auto-reset event. Made once and kept for the process's life, so the
/// render's [`render_frame_ended`] may set it at any time.
#[derive(Clone, Copy)]
pub struct Wake(NonNull<c_void>);

impl Wake {
    /// Makes the event (CreateEventA: auto-reset, not set) and hands it to
    /// the render; None when Windows refuses. The one made before, if any.
    pub fn make(_: &Thread) -> Option<Wake> {
        if let Some(made) = NonNull::new(EVENT.load(Ordering::Acquire)) {
            return Some(Wake(made));
        }
        // SAFETY: the exe's import; no attributes, no name.
        let event = NonNull::new(unsafe { (raw::engine_create_event_a)(null_mut(), 0, 0, null()) })?;
        match EVENT.compare_exchange(null_mut(), event.as_ptr(), Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => Some(Wake(event)),
            Err(made) => {
                // SAFETY: ours, never handed out.
                unsafe { (raw::engine_close_handle)(event.as_ptr()) };
                NonNull::new(made).map(Wake)
            }
        }
    }

    /// Waits for the render's next end of a frame, at most `milliseconds`
    /// (the Sleep it stands for: the game's wait runs its apc calls between).
    /// An end that came since the last wait ends it at once.
    pub fn wait(self, _: &Thread, milliseconds: u32) {
        // SAFETY: the exe's import on the event this module made and never
        // closes.
        unsafe { (raw::engine_wait_for_single_object)(self.0.as_ptr(), milliseconds) };
    }
}

/// The render's frames ended, right after end_frame_logic counted one more
/// (`render.frame_ended`, 0x1F1B6).
pub fn frames_ended(ctx: &Context<'_>) -> Option<u32> {
    // SAFETY: EAX is end_frame_logic's render world +160h at this site
    // (0x1F1AD), the object whose +28h it has just added one to (0x1F1B3)
    // on this, the render thread; it lives as long as the render world.
    unsafe { raw::site::render_frame_ended::frames(ctx).map(|frames| *frames.ended()) }
}

/// The render ended a frame (its frames-ended count just went up): the
/// logic's wait is woken, once the event is made.
pub fn render_frame_ended(_: &Thread) {
    if let Some(event) = NonNull::new(EVENT.load(Ordering::Acquire)) {
        // SAFETY: the exe's import on the event Wake::make made and never
        // closes; SetEvent may be called from any thread.
        unsafe { raw::engine_set_event(event.as_ptr() as usize as u32) };
    }
}
