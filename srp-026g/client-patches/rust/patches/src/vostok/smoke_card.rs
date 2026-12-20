//! The interval in append_particles between the initializers and the
//! transform. This hook owns the new card until the game links it.

use super::Context;
use super::world::{read, write_floats};
use crate::raw::site::smoke_card_start as site;
use crate::smoke_pattern::Burst;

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
    ) {
        return;
    }
    // SAFETY: the loop counter is live throughout this append iteration.
    let Some(frame) = (unsafe { site::frame(ctx) }) else { return };
    // SAFETY: the counter was initialized before the first allocation.
    let Some(card) = kind.card(unsafe { read(frame.index()) }) else { return };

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
