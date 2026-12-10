//! What patch 342 (`rounds`) reads and writes of the game: a round's config
//! as its ammunition data is loaded, an item's end, and a chambering's clip
//! speed with the round its weapon fires (docs/notes/round-bonuses.md). Every
//! value is read here once, typed; the patch decides.

use super::config::ConfigValue;
use super::context::Context;
use super::world::read;
use crate::raw;

/// An ammunition data by its address (an ammo item's + 268h, or a weapon's
/// melee data): compared, never read through. A bullet's +40h is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmmoId(pub(in crate::vostok) u32);

#[cfg(test)]
impl AmmoId {
    pub const fn numbered(number: u32) -> AmmoId {
        AmmoId(number)
    }
}

impl AmmoId {
    /// The data of a bullet's round, its +40h (None: no data).
    ///
    /// # Safety
    /// `bullet` is alive.
    pub(in crate::vostok) unsafe fn of_bullet(bullet: raw::Bullet) -> Option<AmmoId> {
        // SAFETY: the caller's; the pointer is taken, its data compared,
        // never read.
        unsafe { bullet.ammo() }.map(|data| AmmoId(data.address()))
    }
}

/// What a round config's `data/<key>` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// The config has no such key (every round but those ammo.tsv gives one).
    Absent,
    Value(f32),
    /// A key that is no number.
    NotNumber,
}

/// A round config's two keys: `srp_wall_pierce` and `srp_chamber_time_k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys {
    pub wall: Key,
    pub chamber: Key,
}

/// The data ammo_data::load fills (`rounds.loaded`) and its config's keys.
pub fn loaded(ctx: &Context<'_>) -> Option<(AmmoId, Keys)> {
    // SAFETY: the site's EAX is the config ammo_data::load reads, alive for
    // the call; [esp+4] the data's address (identity).
    unsafe {
        let frame = raw::site::rounds_loaded::frame(ctx)?;
        let data = AmmoId(read(frame.data()));
        Some((data, raw::site::rounds_loaded::config(ctx).map_or(Keys { wall: Key::Absent, chamber: Key::Absent }, |root| keys(root))))
    }
}

/// # Safety
/// `root` is a live config's root.
unsafe fn keys(root: raw::EngineCfg) -> Keys {
    // SAFETY: the caller's.
    let data = unsafe { ConfigValue::read(root) }.ok().and_then(|root| root.table().ok())
        .and_then(|root| root.get(c"data").ok().flatten()).and_then(|value| value.table().ok());
    let key = |name| match data.as_ref().map(|data| data.get(name)) {
        None | Some(Ok(None)) => Key::Absent,
        Some(Ok(Some(value))) => value.number().map_or(Key::NotNumber, Key::Value),
        Some(Err(_)) => Key::NotNumber,
    };
    Keys { wall: key(c"srp_wall_pierce"), chamber: key(c"srp_chamber_time_k") }
}

/// An ammo item's data lies at +268h of the item (create_from_config
/// 0x31F7EB): the data of an item that goes (`rounds.item_gone`), whatever
/// kind of item it is.
pub fn gone(ctx: &Context<'_>) -> Option<AmmoId> {
    // SAFETY: the site's ESI is the item being destroyed; its address is
    // taken, nothing of it read.
    unsafe { raw::site::rounds_item_gone::item(ctx).map(|item| AmmoId(item.ammo_data().address())) }
}

/// The chamber state's clip speed (`rounds.chamber`, XMM0) and the round its
/// weapon fires.
pub struct Chambering {
    round: Option<AmmoId>,
    speed: f32,
}

impl Chambering {
    pub fn at(ctx: &Context<'_>) -> Chambering {
        // SAFETY: the site's EDI is the chamber state get_weapon_lexeme
        // builds the clip of, alive for the call, and its weapon (+120h) the
        // weapon it chambers, alive while its state is; the ammunition
        // (+538h) is an address, taken and compared.
        let round = unsafe {
            raw::site::rounds_chamber::state(ctx)
                .and_then(|state| state.weapon())
                .and_then(|weapon| weapon.retained_ammo())
                .map(|item| AmmoId(item.ammo_data().address()))
        };
        Chambering { round, speed: ctx.xmm_f32(0) }
    }

    /// The data the weapon's bullets take (None: the weapon has no ammunition).
    pub fn round(&self) -> Option<AmmoId> {
        self.round
    }

    /// The clip's speed: its length / chamber_a_round_time x max(0, 1 + S21).
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// The clip plays at `speed` in place of the game's.
    pub fn play_at(self, ctx: &mut Context<'_>, speed: f32) {
        ctx.set_xmm_f32(0, speed);
    }
}
