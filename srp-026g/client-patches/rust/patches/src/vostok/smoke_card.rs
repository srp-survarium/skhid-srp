//! The interval in append_particles between the initializers and the
//! transform. This hook owns the new card until the game links it.

use super::world::{read, write_floats};
use super::world::Player;
use super::{Context, Lock, Thread};
use crate::raw::{self, site::smoke_card_start as site};
use crate::smoke_pattern::{Burst, Layout, Layouts};

// The identity is never converted back to a game pointer.
#[derive(Clone, Copy, Eq, PartialEq)]
struct Instance(u32);

static LAYOUTS: Lock<Layouts<Instance>> = Lock::new(Layouts::new());

/// Where the clouds that were set off lie, for the fog volumes (patch 590):
/// the latest, until their grenades are gone.
static CLOUDS: Lock<[Option<(Instance, [f32; 3])>; crate::fog_volumes::CLOUDS]> = Lock::new([None; crate::fog_volumes::CLOUDS]);

/// Each cloud's place, the newest first.
pub(crate) fn clouds(thread: &Thread) -> impl Iterator<Item = [f32; 3]> {
    CLOUDS.with(thread, |clouds| *clouds).into_iter().flatten().map(|(_, at)| at)
}

/// Only on the game's thread, inside grenade::explode, before the queued
/// play. Use the level ray of Return to Sender. A grenade and the players
/// cannot block a card. Never call physics from the particle append.
pub(super) fn prepare(ctx: &Context<'_>, system: raw::ParticleSystemInstance, owner: Option<raw::Player>, origin: [f32; 3]) {
    let layout = Player::of(ctx, owner).and_then(|player| {
        let physics = player.physics_world()?;
        Layout::trace(origin, |start, dir, len| physics.ray_test(start, dir, len, 0x24, 2).map(|hit| hit.point))
    });
    let key = Instance(system.address());
    LAYOUTS.with(ctx.thread(), |all| all.replace(key, layout));
    CLOUDS.with(ctx.thread(), |clouds| {
        // The newest first; it takes its own old place, else the oldest's.
        let last = clouds.iter().position(|cloud| cloud.is_some_and(|(own, _)| own == key)).unwrap_or(clouds.len() - 1);
        clouds[..=last].rotate_right(1);
        clouds[0] = Some((key, origin));
    });
}

pub(super) fn forget(thread: &Thread, system: raw::ParticleSystemInstance) {
    let key = Instance(system.address());
    LAYOUTS.with(thread, |all| all.replace(key, None));
    CLOUDS.with(thread, |clouds| {
        clouds.iter_mut().filter(|cloud| cloud.is_some_and(|(own, _)| own == key)).for_each(|cloud| *cloud = None);
    });
}

pub(crate) fn arrange(ctx: &Context<'_>) {
    // SAFETY: EAX is this append's live emitter definition. Its WorldSpace
    // byte is the next native read. The burst array belongs to the emitter.
    let Some(emitter) = (unsafe { site::emitter(ctx) }) else { return };
    // SAFETY: both fields are initialized on every emitter.
    if unsafe { read(emitter.world_space()) == 0 || read(emitter.burst_count()) != 1 } {
        return;
    }
    // SAFETY: a single burst is present, and EBP is the particle just initialized.
    let (Some(burst), Some(particle)) = (unsafe { (emitter.bursts(), site::particle(ctx)) }) else { return };
    // SAFETY: live burst record and the duration assigned before the action loop.
    let profile = unsafe { (read(burst.count()), read(burst.variance()), read(particle.duration())) };
    let kind = match profile {
        (5, 0, 25.0) => Burst::Centre,
        (50, 0, 29.0) => Burst::Body,
        _ => return,
    };
    // SAFETY: Material is a terminated inline array of 128 bytes. Read
    // through the terminator only, before leaving this emitter's append.
    let Some(material) = (unsafe { super::ui::c_string(emitter.material().cast_const(), 128) }) else { return };
    if !matches!(
        material.to_bytes(),
        b"fx/explosions/smoke_grenade_no_light" | b"fx/explosions/smoke_grenade_no_light_toxic"
            | b"fx/explosions/smoke_grenade_lit" | b"fx/explosions/smoke_grenade_lit_toxic"
    ) {
        return;
    }
    // SAFETY: the loop counter is live throughout this append iteration.
    let Some(frame) = (unsafe { site::frame(ctx) }) else { return };
    // SAFETY: the counter was initialized before the first allocation.
    let Some(mut card) = kind.card(unsafe { read(frame.index()) }) else { return };

    // SAFETY: EBX holds the particle_emitter_instance throughout its
    // append loop. Its system is the same owner read by tick at 0x35EECE.
    if let Some(system) = unsafe { site::running(ctx).and_then(|e| e.system()) } {
        LAYOUTS.with(ctx.thread(), |all| all.apply(Instance(system.address()), &mut card));
    }
    let size = [card.side, card.side, 0.0];
    let rate = [card.turns_per_second, 0.0, 0.0];
    // SAFETY: the particle belongs exclusively to this append. These
    // float3 fields are the same fields the domain, size and rate actions
    // just set. The tick restores size and rate from their initial values.
    unsafe {
        write_floats(particle.initial_position(), card.centre);
        write_floats(particle.position(), card.centre);
        write_floats(particle.previous_position(), card.centre);
        write_floats(particle.initial_size(), size);
        // The initializer adds to set_defaults' unit size. The first
        // tick restores initial_size before drawing.
        write_floats(particle.size_now(), [card.side + 1.0, card.side + 1.0, 1.0]);
        write_floats(particle.rotation(), [card.radians, 0.0, 0.0]);
        write_floats(particle.initial_turn_rate(), rate);
        write_floats(particle.turn_rate(), rate);
    }
    // SAFETY: this is the new particle's own seed (normally QPC plus its
    // address), independent of the two shared generators.
    unsafe { *particle.seed() = card.seed };
}
