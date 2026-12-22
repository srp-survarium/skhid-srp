//! Patch 494's reads and writes (client-patches/README.md, "Sounds already over are not started
//! after a stall"):
//!
//! - [`Frame`]: `game.frame_clock`, a frame's clock and whether it came after a stall;
//! - [`step_end`]: `world_core.step`, the end of the step being simulated;
//! - [`Play`]: `sound_scene.order_made`, a play's order on its way to the sound thread, and its stamp;
//! - [`emitted`]: `sound_scene.emit`, the stamp of the order the sound thread emits;
//! - [`Layer`]: `single_sound.emit`, a layer about to get its propagator;
//! - [`Made`]: `single_sound.propagator_made`, a layer's new propagator, started into its life.

use core::num::NonZeroU32;

use super::context::Context;
use super::types::GameTime;
use super::world::read;
use crate::raw;

/// How a frame came: game+586Bh, which game::tick's frame-delta test writes every frame (0 at
/// 0x1ECA46, 1 at 0x1ECB4F with its "eating time" line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    OnTime,
    /// More than 2000 ms after the frame before: its world catches up the whole gap.
    AfterStall,
}

/// A frame at `game.frame_clock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The clock the frame moves its world to (read_replay_to, game_world::tick).
    pub clock: GameTime,
    pub came: Came,
}

impl Frame {
    pub fn at(ctx: &Context<'_>) -> Option<Frame> {
        use raw::site::game_frame_clock as site;
        // SAFETY: the site's EBX is the game, ticking on this thread; ESP game::tick's frame,
        // whose [esp+10h] is the clock every way to the site has written (0x1EC9F3).
        unsafe {
            let stalled = read(site::game(ctx)?.stalled());
            let clock = GameTime(read(site::frame(ctx)?.now()));
            Some(Frame { clock, came: if stalled == 1 { Came::AfterStall } else { Came::OnTime } })
        }
    }

    #[cfg(test)]
    pub const fn made_up(clock: u32, came: Came) -> Frame {
        Frame { clock: GameTime(clock), came }
    }
}

/// The end of the step `world_core.step` is about to simulate (the world's time once its tick
/// lists have run).
pub fn step_end(ctx: &Context<'_>) -> GameTime {
    // SAFETY: the site's EDI, a value.
    GameTime(unsafe { raw::site::world_core_step::end(ctx) })
}

/// How long after the step that made it a sound is played, in ms: never 0, the order's "on time"
/// (the game writes 0 into every order it makes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lateness(NonZeroU32);

impl Lateness {
    pub fn new(ms: u32) -> Option<Lateness> {
        NonZeroU32::new(ms).map(Lateness)
    }

    pub fn ms(self) -> u32 {
        self.0.get()
    }
}

/// A proxy's playback, as its play writes it (+2Ch: 0 once, 1 looped, 2 stopped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Once,
    Looped,
    Other,
}

impl Playback {
    fn of(mode: u32) -> Playback {
        match mode {
            0 => Playback::Once,
            1 => Playback::Looped,
            _ => Playback::Other,
        }
    }
}

/// A play at `sound_scene.order_made`: its order's data on the playing thread's stack, before the
/// order is built from it and posted to the sound thread.
pub struct Play {
    playback: Playback,
    frame: raw::OrderMadeFrame,
}

impl Play {
    pub fn at(ctx: &Context<'_>) -> Option<Play> {
        use raw::site::sound_scene_order_made as site;
        // SAFETY: the site's EBX is the proxy play was called on, its mode written by play
        // (0x5ABA8) on this thread; ESP emit_sound_propagators' frame, its order's data there.
        unsafe {
            let playback = Playback::of(read(site::proxy(ctx)?.mode()));
            Some(Play { playback, frame: site::frame(ctx)? })
        }
    }

    pub fn playback(&self) -> Playback {
        self.playback
    }

    /// The order carries `lateness` to the sound thread (the data's +24h, 0 as the game wrote it).
    pub fn stamp(&self, lateness: Lateness) {
        // SAFETY: the dword of the order's data the game wrote 0 (0x5CEEC) and reads nowhere;
        // the data is this frame's until it is copied into the order (0x5CF41..0x5CF91).
        unsafe { self.frame.lateness().write(lateness.ms()) }
    }
}

/// The stamp of the order the sound thread emits at `sound_scene.emit`: None for 0, every order
/// the game makes (a play's, a loop's repeat).
pub fn emitted(ctx: &Context<'_>) -> Option<Lateness> {
    // SAFETY: the site's EAX is the order's data, alive while emit_sound_propagators_impl runs
    // on this thread.
    unsafe { Lateness::new(read(raw::site::sound_scene_emit::order(ctx)?.lateness())) }
}

/// A layer of a sound: its start delay after the play and its sample's length, in ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub delay_ms: u32,
    pub length_ms: u32,
}

impl Layer {
    /// The layer `single_sound.emit` is about to make a propagator for.
    pub fn at(ctx: &Context<'_>) -> Option<Layer> {
        use raw::site::single_sound_emit as site;
        // SAFETY: the site's ECX is the single sound's propagator emitter, alive with the proxy
        // that holds its sound; its encoded sound and length are what create_sound_propagator's
        // constructor reads next on this thread (0x5CB49..0x5CB53). ESP the call's arguments.
        unsafe {
            let length_ms = read(site::sound(ctx)?.encoded()?.length());
            let delay_ms = read(site::call(ctx)?.delay());
            Some(Layer { delay_ms, length_ms })
        }
    }
}

/// A layer's new propagator at `single_sound.propagator_made`, not yet in its proxy's list.
pub struct Made(raw::NewSoundPropagator);

impl Made {
    pub fn at(ctx: &Context<'_>) -> Option<Made> {
        // SAFETY: the site's EAX, the propagator create_sound_propagator has just made.
        unsafe { raw::site::single_sound_propagator_made::propagator(ctx).map(Made) }
    }

    /// Its delay and length, as its emit wrote them.
    pub fn layer(&self) -> Layer {
        // SAFETY: the new propagator, this thread's: 0x642B0 wrote its delay, the constructor
        // its length.
        unsafe { Layer { delay_ms: read(self.0.delay()), length_ms: read(self.0.length()) } }
    }

    /// Starts it `lateness` into its life: audible at once when past its delay, its voice
    /// played from elapsed - delay into the sample (sound_voice::start 0x63243), ended at
    /// length + delay as any other. It stays new (state 3): the proxy's first tick adds it no
    /// time and keeps this elapsed (`NEW_PROPAGATOR_ELAPSED`, 0x5B521).
    pub fn start_into(&self, lateness: Lateness) {
        // SAFETY: the new propagator, this thread's, linked nowhere yet: no tick has read it.
        unsafe { self.0.elapsed().write(lateness.ms()) }
    }
}
