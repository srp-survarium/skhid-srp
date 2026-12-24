//! Ammo crates in the game's memory, for patch 514 (ammo_crate): one fills up what a player of its team carries from what
//! their profile says that they own. What it lacks and what it fills is the game's inventory's still. A player with a gun
//! that they picked up is served as with their own (weapon_pickup).

use engine_math::GameTime;
use game_core::ammo_crate::{Filling, Offer, filling, serves};

use super::context::{Context, Reg};
use super::hook::Thread;
use super::input::ActionMask;
use super::srp_modifiers;
use super::technical;
use super::world::{Player, read};
use crate::raw::{self, image, site};
use crate::srp_modifiers::{SrpModifier, crate_refill_ms};
use crate::weapon_pickup::{AtCrate, at_crate, refilled};

struct AmmoCrate<'t> {
    raw: raw::ResupplyZone,
    thread: &'t Thread,
}

impl<'t> AmmoCrate<'t> {
    /// # Safety
    /// `raw` is a live crate, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::ResupplyZone>, thread: &'t Thread) -> Self {
        AmmoCrate { raw: raw.expect("ammo crate: which"), thread }
    }

    /// What it has for a player who asks; None for one of the other team.
    fn offers(&self, asks: raw::Player) -> Option<Offer> {
        // SAFETY: `of`'s contract; who looks at it lives, with a profile and an inventory.
        unsafe {
            let profile = asks.profile().expect("ammo crate: a player's profile");
            if !serves(read(self.raw.team()), read(profile.team())) {
                return None;
            }
            let carried = match at_crate(&Player { this: asks, thread: self.thread }) {
                AtCrate::Lacks => return Some(Offer::Supplies),
                AtCrate::Carries(view) => Some(view.inventory()),
                AtCrate::CarriesOwn => asks.inventory(),
            };
            let answer = raw::engine_inventory_lacks(read(asks.kit()).into(), carried, Some(profile));
            Some(Offer::parse(answer).expect("ammo crate: what a player lacks"))
        }
    }

    /// A tick of a player who is at it: whether it goes on. One that is over fills up what they carry.
    fn use_goes_on(&self, user: raw::UsableUser, now: GameTime) -> bool {
        // SAFETY: `of`'s contract; who is at it is a live player.
        unsafe {
            let player = user.player().expect("ammo crate: who is at it");
            if read(player.actions()) & ActionMask::USE.bits() == 0 {
                return false;
            }
            let passed = technical::skills(player).crate_ms(now.elapsed(GameTime(read(user.started()))));
            let passed = crate_refill_ms(passed, srp_modifiers::of(self.thread, player, SrpModifier::CrateRefillTime));
            match filling(passed, read(self.raw.takes())) {
                Filling::GoesOn(done) => {
                    user.progress().write(done);
                    true
                }
                Filling::Over => {
                    raw::engine_ammo_crate_fills(Some(self.raw), Some(player.inventory_holder()));
                    false
                }
            }
        }
    }
}

/// What a player carries is filled up.
///
/// # Safety
/// `player` is live, with a profile and an inventory, on the thread that ticks its world.
unsafe fn fill(player: raw::Player, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe {
        let carried = refilled(&Player { this: player, thread }).map(|view| view.inventory()).or(player.inventory());
        raw::engine_inventory_fill(carried, player.profile(), read(player.kit()).into());
    }
}

/// Whether a player can use one.
pub fn can_use(ctx: &mut Context<'_>) {
    use site::ammo_crate_can_use as at;
    // SAFETY: at can_use's start ECX is a crate and who asks is on the stack.
    let offer = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).and_then(|user| user.player());
        AmmoCrate::of(at::ammo_crate(ctx), ctx.thread()).offers(asks.expect("ammo crate: who asks"))
    };
    ctx.set_reg(Reg::Eax, u32::from(offer == Some(Offer::Supplies)));
}

/// The key of the text that a player who looks at it reads.
pub fn use_info(ctx: &mut Context<'_>) {
    use site::ammo_crate_use_info as at;
    // SAFETY: as `can_use`.
    let offer = unsafe {
        let asks = at::arguments(ctx).and_then(|told| told.user()).and_then(|user| user.player());
        AmmoCrate::of(at::ammo_crate(ctx), ctx.thread()).offers(asks.expect("ammo crate: who asks"))
    };
    ctx.set_reg(Reg::Eax, match offer {
        None => image::EMPTY_TEXT,
        Some(Offer::Supplies) => image::USE_AMMO_CRATE_KEY,
        Some(Offer::NothingLeft) => image::AMMO_CRATE_NOTHING_LEFT_KEY,
        Some(Offer::Full) => image::AMMO_CRATE_FULL_KEY,
    });
}

/// A tick of a player who is at one, or no more: what they look at now may be another thing.
pub fn update_use(ctx: &mut Context<'_>) {
    use site::ammo_crate_use as at;
    // SAFETY: at update_use's start ECX is a crate and the rest on the stack.
    let goes_on = unsafe {
        let told = at::arguments(ctx).expect("ammo crate: update_use's arguments");
        let ammo_crate = AmmoCrate::of(at::ammo_crate(ctx), ctx.thread());
        told.found() == Some(ammo_crate.raw.usable())
            && ammo_crate.use_goes_on(told.user().expect("ammo crate: who is at it"), GameTime(read(told.time())))
    };
    ctx.set_reg(Reg::Eax, goes_on.into());
}

/// A player's time at one is over.
pub fn fills(ctx: &mut Context<'_>) {
    use site::ammo_crate_fills as at;
    // SAFETY: at finish_use's start who was at the crate is on the stack: a live player.
    unsafe {
        let player = at::arguments(ctx).and_then(|told| told.object()).expect("ammo crate: whom it fills up").player();
        fill(player, ctx.thread());
    }
}

/// The same in the game's own class, which then tells the player at this screen of it.
pub fn client_fills(ctx: &mut Context<'_>) {
    // SAFETY: at the site EAX is the live player who was at the crate.
    unsafe { fill(site::ammo_crate_client_fills::player(ctx).expect("ammo crate: whom it fills up"), ctx.thread()) }
}
