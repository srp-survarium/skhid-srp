//! Patch 393's reads (`docs/notes/shot-sound-log.md`): a weapon's sound where its delayed
//! callbacks queue hands it to play_sound_callback (0x297E20) and where that makes its proxy
//! (0x297F7E), and the queue of a weapon whose holder dies.
//!
//! A weapon's sounds go through its delayed_callbacks_queue<64> (weapon+9FCh,
//! `docs/notes/weapon-death.md`): add (0x2454A0) invokes a sound at once, keeps it waiting (its
//! event time ahead of the game clock, or chained a clip's length behind its key's last one), or
//! drops it (a chain past its cap, 2 waiting for the local player's gun and 4 for another's, or
//! patch 25's full queue): play_sound_callback then gets 0 for "play" and returns.

use super::context::Context;
use super::types::Place;
use super::world::read;
use crate::raw;

/// Whose sound it is: its fire state's (a shot) or another state's (a reload, a draw, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shot,
    Other,
}

/// Whose gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The local player's own.
    Own(Place),
    Other(Place),
    /// A gun with no user (deactivated) or a place past the match's.
    Nobody,
}

impl Owner {
    /// How many of a key's sounds may wait behind its last one (play_from_event 0x298252).
    pub fn chain_cap(self) -> u32 {
        match self {
            Owner::Own(_) => 2,
            Owner::Other(_) | Owner::Nobody => 4,
        }
    }
}

/// A weapon sound play_sound_callback was handed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub kind: Kind,
    pub owner: Owner,
    /// Its animation event's simulation ms.
    pub event_ms: u32,
    /// The queue's time it is invoked at: the game clock's ms (add) or the weapon's last tick
    /// (process from weapon::draw).
    pub at_ms: u32,
}

/// The queue of the sound's weapon as the drop leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queue {
    /// At its 64 items: patch 25 drops every new sound of the weapon.
    Full,
    /// Room left: the drop was the chain's cap.
    Room { items: u32 },
}

/// Which view the made proxy plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The first view's hud sound (the local player's own gun, his camera in first person).
    First,
    /// The third view's point sound.
    Third,
}

/// What play_sound_callback made of a sound it was told to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proxy {
    Made,
    /// The scene gave no sound instance ("Can't allocate sound instance!", 0x298063).
    None,
}

/// The fire-state handlers are distinct from draw and reload sounds.
///
/// # Safety
/// The effect belongs to a live weapon sound handler state.
pub(super) unsafe fn kind(effect: raw::WeaponSoundEffect) -> Kind {
    // SAFETY: the handler contains the effect at +158h..+170h. These
    // words are both inside it, including on the shorter handlers.
    unsafe {
        if read(effect.handler_168()) == raw::image::FIRE_SOUND_HANDLER
            || matches!(
                read(effect.handler_170()),
                raw::image::DOUBLE_BARRELED_FIRE_SOUND_HANDLER | raw::image::PISTOL_FIRE_SOUND_HANDLER
            ) {
            Kind::Shot
        } else {
            Kind::Other
        }
    }
}

/// The effect's sound, its kind and owner.
///
/// # Safety
/// `effect` is the live effect play_sound_callback was called with, on the thread that drains
/// its weapon's queue (its weapon and user alive for the call, the game's own reads 0x297E44..).
unsafe fn sound(effect: raw::WeaponSoundEffect, event_ms: u32, at_ms: u32) -> Option<(Sound, raw::Weapon)> {
    // SAFETY: the live effect's weapon is its +30h.
    unsafe {
        let kind = kind(effect);
        let gun = effect.gun()?;
        let owner = match gun.user() {
            Some(player) => match Place::new(u32::from(read(player.place()))) {
                Some(place) if read(player.local()) != 0 => Owner::Own(place),
                Some(place) => Owner::Other(place),
                None => Owner::Nobody,
            },
            None => Owner::Nobody,
        };
        Some((Sound { kind, owner, event_ms, at_ms }, gun))
    }
}

/// A sound the queue dropped, at `weapon_sound.callback` (play_sound_callback's entry); None for
/// one it is told to play.
pub fn dropped(ctx: &Context<'_>) -> Option<(Sound, Queue)> {
    use raw::site::weapon_sound_callback as site;
    // SAFETY: the site's ECX, the effect, and ESP, its four stack arguments, alive for the call
    // on the thread that drains the weapon's queue (the game's or an mt_draw task's).
    unsafe {
        let call = site::call(ctx)?;
        if read(call.play()) != 0 {
            return None;
        }
        let (sound, gun) = sound(site::effect(ctx)?, read(call.event_time()), read(call.now()))?;
        // The queue's three words, written on that same thread only (add, process, ~weapon).
        let queue = gun.delayed();
        let (begin, end) = (queue.begin(), queue.end());
        let queue = if end.is_some() && end == queue.limit() {
            Queue::Full
        } else {
            let items = begin.zip(end).and_then(|(begin, end)| end.index_from(begin)).unwrap_or(0);
            Queue::Room { items: items as u32 }
        };
        Some((sound, queue))
    }
}

/// A sound play_sound_callback was told to play, at `weapon_sound.made`: the view it took and
/// whether it got a proxy.
pub fn made(ctx: &Context<'_>) -> Option<(Sound, View, Proxy)> {
    use raw::site::weapon_sound_made as site;
    // SAFETY: the site's frame ([esp+24h] the effect, [esp+0Fh] its view), EBP the callback's
    // frame (its arguments), EAX the slot the emit filled: all alive for the callback, on its
    // thread.
    unsafe {
        let frame = site::frame(ctx)?;
        let call = site::call(ctx)?;
        let (sound, _) = sound(frame.effect()?, read(call.event_time()), read(call.now()))?;
        let view = if read(frame.first_person()) != 0 { View::First } else { View::Third };
        let proxy = if site::slot(ctx)?.proxy().is_some() { Proxy::Made } else { Proxy::None };
        Some((sound, view, proxy))
    }
}

/// The weapon of a dying holder at `weapon.holder_death`, before patch 391 ends its queue: its
/// owner, how many of its sounds and effects still wait, and its last tick's ms.
pub fn waiting_at_death(ctx: &Context<'_>) -> Option<(Owner, u32, u32)> {
    // SAFETY: the site's ESI: the item weapon::on_player_death was called with (weapon+10h), the
    // live client weapon's, on the game's thread, which alone writes its queue.
    unsafe {
        let gun = raw::site::weapon_holder_death::item(ctx)?.weapon();
        let owner = match gun.user() {
            Some(player) => match Place::new(u32::from(read(player.place()))) {
                Some(place) if read(player.local()) != 0 => Owner::Own(place),
                Some(place) => Owner::Other(place),
                None => Owner::Nobody,
            },
            None => Owner::Nobody,
        };
        let queue = gun.delayed();
        let ms = read(gun.last_tick());
        let (Some(begin), Some(end)) = (queue.begin(), queue.end()) else { return Some((owner, 0, ms)) };
        let items = end.index_from(begin)?;
        let waiting = (0..items).filter(|&i| read(begin.at(i).functor()) != 0).count() as u32;
        Some((owner, waiting, ms))
    }
}
