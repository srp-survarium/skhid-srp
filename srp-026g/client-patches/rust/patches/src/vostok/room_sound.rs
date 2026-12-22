//! The sites of patch 269, the room acoustics (docs/notes/room-acoustics.md):
//!
//! - [`ItemRead`]: `composite_sound.item_read`, a composite's item as its
//!   cook reads it: its `sound_environment` tag, and the byte of the item
//!   where its room is kept (padding the game copies and never reads);
//! - [`ItemPlay`]: `composite_sound.item_play`, an item about to play: its
//!   room, and where the sound is heard from (a hud sound at the listener,
//!   any other at its proxy);
//! - [`FirstEmit`]: `sound_scene.emit`, a proxy's sound about to make its
//!   propagators for the first time: where it is heard from, and the byte of
//!   the proxy where its force_mono is kept (its tail padding);
//! - [`ForcedStereo`]: `sound_scene.voice_matrix`, the mixer about to give a
//!   voice its output matrix: a stereo sample's, of a proxy forced to mono;
//! - [`Listening`]: `game_world.listener`, every frame of a game world: the
//!   listener's position and the local player's feet while he is alive.

use core::ffi::CStr;

use super::config::ConfigValue;
use super::context::Context;
use super::world::{floats, read, write_floats, GameWorld};
use crate::raw;

/// A proxy's sound type that is not placed: heard the same wherever the
/// listener is (calculate_3d_pan 0x57D88: 3 hud).
const HUD: u32 = 3;

/// Apply the retail panning flag only to samples under the converted sound namespace.
pub fn read_donor_panning(ctx: &Context<'_>) {
    // SAFETY: single_sound.options runs on the cook thread with the name copied and
    // terminated in its frame and the complete options config still held by the cook.
    let Some(frame) = (unsafe { raw::site::single_sound_options::frame(ctx) }) else { return };
    for (offset, expected) in b"v069d/".iter().enumerate() {
        // SAFETY: the cook copied a terminated name to the frame. A short name
        // exits at its terminator before this loop could read past it.
        if unsafe { frame.request_name().add(offset).read() } != *expected {
            return;
        }
    }
    // SAFETY: 0x61304..0x61327 copies the referenced config node into this frame.
    let value = unsafe { ConfigValue::read(frame.options()) };
    let flag = value.and_then(|node| node.table()?.get(c"pan_3d"));
    if let Ok(Some(value)) = flag
        && let Ok(pan) = value.boolean()
    {
        // SAFETY: this is the cook's initialized pan byte, private until publication.
        unsafe { frame.pan_3d().write_volatile(u8::from(pan)) };
    }
}

/// A composite's item as its cook reads it.
pub struct ItemRead<'t> {
    tag: Option<&'t CStr>,
    frame: raw::CompositeItemFrame,
}

impl<'t> ItemRead<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<ItemRead<'t>> {
        use raw::site::composite_sound_item_read as site;
        // SAFETY: the site's EBX is the item's config table, a node of the
        // composite's config the cook holds loaded while it runs; ESP its
        // frame, on the cook's thread.
        unsafe {
            let frame = site::frame(ctx)?;
            let tag = site::item(ctx)
                .and_then(|node| ConfigValue::read(node).ok())
                .and_then(|value| value.table().ok())
                .and_then(|table| table.get(c"sound_environment").ok().flatten())
                .and_then(|value| value.text().ok());
            Some(ItemRead { tag, frame })
        }
    }

    /// Its `sound_environment`, if it has one as a text.
    pub fn tag(&self) -> Option<&'t CStr> {
        self.tag
    }

    /// Keeps `room` with the item (0: none). Written at every item, so no
    /// item keeps a byte of the stack.
    pub fn set_room(&self, room: u8) {
        // SAFETY: the byte after the item's `enabled` in the cook's frame,
        // copied with it into the composite's item (0x63F30).
        unsafe { self.frame.room().write_volatile(room) }
    }
}

/// The constructor owns every byte of this proxy until it publishes it.
pub enum Constructor { Point, Hud, Cone }

pub fn clear_foot_room(ctx: &Context<'_>, constructor: Constructor) {
    // SAFETY: ESI is the proxy under construction at all three sites.
    let proxy = unsafe {
        match constructor {
            Constructor::Point => raw::site::sound_proxy_construct_point::proxy(ctx),
            Constructor::Hud => raw::site::sound_proxy_construct::proxy(ctx),
            Constructor::Cone => raw::site::sound_proxy_construct_cone::proxy(ctx),
        }
    };
    if let Some(proxy) = proxy {
        // SAFETY: tail padding is ours. Zero means use the native position, and the native pitch: the proxies come from a
        // pool, so a loop's pitch would stay for the next sound that takes its block.
        unsafe {
            proxy.foot_room().write(0);
            proxy.pitch_byte().write(0);
        }
    }
}

pub struct QuietFoot {
    proxy: raw::SoundInstanceProxy,
    pub physical: [f32; 3],
}

impl QuietFoot {
    pub fn at(ctx: &Context<'_>) -> Option<Self> {
        use raw::site::sound_proxy_place_once as site;
        // SAFETY: EBP addresses the live call frame. Its position is only
        // compared with the game's thread-local step scratch pointer.
        let position = unsafe { site::arguments(ctx)?.position() };
        let physical = super::step::physical_step(ctx.thread(), position)?;
        // SAFETY: EBX owns the new proxy until after play at 0x658FD.
        Some(Self { proxy: unsafe { site::proxy(ctx)? }, physical })
    }

    pub fn keep(&self, room: core::num::NonZeroU8, forced: bool) {
        // SAFETY: this proxy has not been posted to the sound thread yet.
        unsafe {
            self.proxy.foot_cross_room().write(u8::from(forced));
            self.proxy.foot_room().write(room.get());
        }
    }
}

/// Read on the sound thread after the play order has published this proxy.
unsafe fn foot_room(proxy: raw::SoundInstanceProxy) -> Option<Heard> {
    // SAFETY: all three constructors initialize the tag, and a quiet step sets its
    // mono decision before writing the tag and posting its play order.
    let room = core::num::NonZeroU8::new(unsafe { read(proxy.foot_room()) })?;
    Some(Heard::AtFoot(room, unsafe { read(proxy.foot_cross_room()) } != 0))
}

/// Where a sound is heard from, for its room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    /// A hud sound (first person, not placed): in the listener's room.
    AtListener,
    /// A placed sound: at its source.
    AtSource([f32; 3]),
    AtFoot(core::num::NonZeroU8, bool),
}

/// A composite's item about to play.
pub struct ItemPlay {
    room: u8,
    heard: Heard,
}

impl ItemPlay {
    pub fn at(ctx: &Context<'_>) -> Option<ItemPlay> {
        use raw::site::composite_sound_item_play as site;
        // SAFETY: the site's EDX is the composite's items, EBP the byte
        // offset of one of them (a multiple of its size, below the end: the
        // loop's bound, 0x63EAF); ESP the emit's frame with the positions it
        // computed and its proxy, alive while it runs.
        unsafe {
            let frame = site::frame(ctx)?;
            let offset = site::offset(ctx) as usize;
            let item = site::items(ctx)?.at(offset / raw::CompositeItem::SIZE);
            let proxy = frame.proxy()?;
            let heard = if let Some(foot) = foot_room(proxy) {
                foot
            } else if read(proxy.sound_type()) == HUD {
                Heard::AtListener
            } else {
                Heard::AtSource(floats(frame.emitter()))
            };
            Some(ItemPlay { room: read(item.room()), heard })
        }
    }

    /// Its room tag (0: none).
    pub fn room(&self) -> u8 {
        self.room
    }

    pub fn heard(&self) -> Heard {
        self.heard
    }
}

/// A proxy's sound about to be emitted for the first time.
pub struct FirstEmit {
    proxy: raw::SoundInstanceProxy,
    heard: Heard,
}

impl FirstEmit {
    /// None at the repeat of a looped proxy: what is kept with it was taken
    /// at its first emit.
    pub fn at(ctx: &Context<'_>) -> Option<FirstEmit> {
        use raw::site::sound_scene_emit as site;
        // SAFETY: the site's EBX is the order's proxy and EAX the order,
        // alive while emit_sound_propagators_impl runs, on the sound thread;
        // get_position (0x5C1F0) reads the proxy's position as the game's
        // own emit does (0x5D03B) and writes the three floats given.
        unsafe {
            let proxy = site::proxy(ctx)?;
            if read(site::order(ctx)?.repeat()) != 0 {
                return None;
            }
            let heard = if let Some(foot) = foot_room(proxy) {
                foot
            } else if read(proxy.sound_type()) == HUD {
                Heard::AtListener
            } else {
                let mut position = [0.0_f32; 3];
                raw::engine_proxy_position(Some(proxy), position.as_mut_ptr());
                Heard::AtSource(position)
            };
            Some(FirstEmit { proxy, heard })
        }
    }

    pub fn heard(&self) -> Heard {
        self.heard
    }

    /// Keeps with the proxy whether its stereo samples play their left
    /// channel alone. Written at every first emit, before the proxy has a
    /// propagator, so the mixer never reads a byte nobody wrote.
    pub fn set_force_mono(&self, forced: bool) {
        // SAFETY: the proxy's tail padding (fields_026g.tsv), which the game
        // neither reads nor writes.
        unsafe { self.proxy.force_mono().write_volatile(u8::from(forced)) }
    }
}

/// A stereo sample's voice about to be given its output matrix, its proxy
/// forced to mono.
pub struct ForcedStereo {
    frame: raw::NotifyFrame,
}

impl ForcedStereo {
    /// None for a mono sample's voice, and for a proxy not forced.
    pub fn at(ctx: &Context<'_>) -> Option<ForcedStereo> {
        use raw::site::sound_scene_voice_matrix as site;
        // SAFETY: the site's ESP is notify_listener2's frame and EDI the
        // propagator it mixes, alive with its proxy while the sound thread
        // ticks the scene; the proxy's byte was written at its first emit,
        // which made every propagator it has.
        unsafe {
            let frame = site::frame(ctx)?;
            if read(frame.channels()) != 2 {
                return None;
            }
            let proxy = site::propagator(ctx)?.proxy()?;
            (read(proxy.force_mono()) != 0).then_some(ForcedStereo { frame })
        }
    }

    /// [left to left, right to left, left to right, right to right].
    pub fn matrix(&self) -> [f32; 4] {
        // SAFETY: the frame's four floats, written on every path to the site
        // for a stereo sample (0x5C401..0x5C419, 0x5C62F..0x5C641).
        unsafe { floats(self.frame.matrix()) }
    }

    pub fn set_matrix(&self, matrix: [f32; 4]) {
        // SAFETY: as `matrix`; the game reads them after the site (0x5C6EA,
        // 0x5C707).
        unsafe { write_floats(self.frame.matrix(), matrix) }
    }
}

/// A game world's frame, as it gives its scene the listener.
pub struct Listening {
    pub listener: [f32; 3],
    /// The local player's feet, while he is in the match and alive.
    pub alive_player: Option<[f32; 3]>,
}

impl Listening {
    pub fn at(ctx: &Context<'_>) -> Option<Listening> {
        // SAFETY: the site's ESI is the game world, ticking on the game's
        // thread; its listener's three floats are its own.
        let world = unsafe { raw::site::game_world_listener::world(ctx) }?;
        let listener = unsafe { floats(world.listener()) };
        let alive_player = GameWorld::of(world, ctx.thread())
            .network_client()
            .and_then(|client| client.local_player())
            .filter(|player| player.inserted() && player.alive())
            .map(|player| player.feet());
        Some(Listening { listener, alive_player })
    }
}
