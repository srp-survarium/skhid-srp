//! A magazine reload (patch 205, docs/notes/reload-commit.md): how long it takes, which of its clips it goes on with, and what
//! it loads where that is no magazine: a paired sight's or a mechanism's.
//!
//! The game's own loads the magazine once, at its clip's end: left before that, it had loaded nothing, however far its clip
//! went. Here it is loaded when it sits in the gun, which its clip tells on a channel of its own, `reload_commit`
//! (content_edit.py), and again at the clip's end, which changes nothing ([`super::gun_states`]).

use ::second_sight::PairReload;
use super::second_sight::{self, WeaponId};
use super::config::ConfigValue;
use super::context::Context;
use super::gun::InHand;
use super::hook::Thread;
use super::mechanism;
use super::world::{Player, read};
use crate::raw;

/// The separate multiplier contributed by the fitted magazine. The standard
/// reload_time key already includes any roll or defect on this copy.
pub fn magazine_factor(ctx: &Context<'_>) -> Option<f32> {
    // SAFETY: this is reload.magazine_time at 0x30B368, where EAX was just
    // loaded from the cook's saved parameters node ([ebp-4]).
    let parameters = unsafe { raw::site::reload_magazine_time::parameters(ctx) }?;
    // SAFETY: query_weapon_states retains the weapon config until 0x30B97B.
    // EAX is its parameters table, which the next call also reads.
    let table = unsafe { ConfigValue::read(parameters) }.ok()?.table().ok()?;
    let factor = table.required(c"srp_reload_factor").ok()?.number().ok()?;
    (factor.is_finite() && factor > 0.0).then_some(factor)
}

/// `reload_commit`'s one value (content_edit.py RELOAD_COMMIT_SEATED): the magazine sits in the gun.
pub(super) const SEATED: u8 = 1;

/// An animation event's parameters, as the game hands them to a subscriber.
pub struct AnimationEvent<'t> {
    params: Option<raw::AnimationCallbackParams>,
    _thread: &'t Thread,
}

impl<'t> AnimationEvent<'t> {
    pub(super) fn parameters(&self) -> Option<raw::AnimationCallbackParams> {
        self.params
    }

    pub(super) fn raw(&self) -> raw::AnimationCallbackParams {
        self.params.expect("an event of an animation")
    }

    /// # Safety
    /// The parameters the game passes the callback, alive for it.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, params: Option<raw::AnimationCallbackParams>) -> AnimationEvent<'t> {
        AnimationEvent { params, _thread: thread }
    }
}

/// Don't look up a player or inventory until the constructor has
/// identified a paired config.
///
/// # Safety
/// The weapon belongs to this live reload on the game's thread.
unsafe fn pair_holder(thread: &Thread, weapon: raw::Weapon) -> Option<second_sight::Holder> {
    if !crate::second_sights::paired(thread, WeaponId(weapon.address())) {
        return None;
    }
    // SAFETY: the live reload's weapon and its user, as promised above.
    Some(unsafe { second_sight::holder(thread, weapon)? }.0)
}

/// Whether this clip of a mechanism's is a stroke of its pump, a crank or a ratchet (patch 420), which loads nothing.
///
/// # Safety
/// `InHand::of`'s contract; `state` is its magazine reload.
pub(super) unsafe fn is_stroke(hands: InHand<'_>, state: raw::WeaponState) -> bool {
    // SAFETY: the caller's.
    mechanism::snapshot(hands.thread, hands.weapon.address()).is_some() && unsafe { waited_pair(state) } == Some(PairReload::Replace)
}

/// Whether what this reload loads is counted already, or here: a pump's stroke, and the other half of a pair of sights'. The
/// clip says which half it began with, in a world too: once they changed places its end only finishes it.
///
/// # Safety
/// As [`is_stroke`].
pub(super) unsafe fn keeps_counts(hands: InHand<'_>, state: raw::WeaponState) -> bool {
    use crate::second_sights::{self, PairLoad};
    let InHand { weapon, thread, .. } = hands;
    // SAFETY: the caller's: a gun keeps the item it is loaded from.
    unsafe {
        if read(weapon.chamber_on_reload()) != 0 {
            return false;
        }
        if is_stroke(hands, state) {
            return true;
        }
        let Some(holder) = pair_holder(thread, weapon) else { return false };
        let (Some(clip), Some(stack)) = (waited_pair(state), weapon.retained_ammo()) else { return false };
        let (loaded, reserve) = (read(weapon.loaded()), read(stack.count()));
        match PairLoad::plan(second_sights::reload(thread, &holder, None), clip, loaded, read(weapon.capacity()), reserve) {
            PairLoad::TopUp(seated) => {
                second_sights::reload(thread, &holder, Some(seated));
                return false;
            }
            PairLoad::Exchange { seated, incoming } => {
                weapon.loaded().write(incoming);
                stack.count().write(loaded.into());
                if loaded != incoming
                    && let Some(inventory) = stack.inventory()
                {
                    inventory.weight_dirty().write(1);
                }
                second_sights::reload(thread, &holder, Some(seated));
            }
            PairLoad::AlreadySeated => {}
        }
    }
    true
}

/// One of the two clip sets a two-clip reload chooses between, as its picks
/// (get_weapon_lexeme and the hands') index them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloadClip {
    /// State 314's tactical clips; state 311's one shell's.
    First,
    /// State 314's empty clips; state 311's two shells'.
    Second,
}

impl ReloadClip {
    fn of(second: bool) -> ReloadClip {
        if second { ReloadClip::Second } else { ReloadClip::First }
    }

    fn bit(self) -> u32 {
        match self {
            ReloadClip::First => 0,
            ReloadClip::Second => 1,
        }
    }
}

/// The reload classes' clip table: the state's own +144h, four pairs of
/// handles, pick (0 or 1) + 2 * posture (every constructor: 0x30E2FA,
/// 0x30F6AC, 0x30FF8C).
const PICKS_OFFSET: u32 = 0x144;
const PICK_BYTES: u32 = 8;
const PICKS: u32 = 4;
/// m_index_of_animation_to_wait before a reload's first pick (initialize
/// 0x30DA60, finalize 0x30E476).
const NOT_PICKED: u8 = 0xFF;

/// The clip set a reload state's m_index_of_animation_to_wait (+134h) names:
/// what its get_weapon_lexeme wrote, `(pick * 8 + state + 144h - [+130h]) >> 2`
/// (0x30FEE4, 0x30F5FA), the world's byte after a deserialize (0x30DC7C).
/// None before the reload's first pick (0FFh), or for an index that is not a
/// pick of the table.
fn saved_clip(index: u8, handles: u32, state: u32) -> Option<ReloadClip> {
    if index == NOT_PICKED {
        return None;
    }
    let offset = (u32::from(index) * 4).wrapping_add(handles).wrapping_sub(state.wrapping_add(PICKS_OFFSET));
    if offset % PICK_BYTES != 0 || offset / PICK_BYTES >= PICKS {
        return None;
    }
    Some(ReloadClip::of((offset / PICK_BYTES) & 1 == 1))
}

/// For paired configs only, the two normally identical posture banks
/// hold the quick and slow takes. The saved handle owns both choices.
fn saved_pair(index: u8, handles: u32, state: u32) -> Option<PairReload> {
    saved_clip(index, handles, state)?;
    let offset = (u32::from(index) * 4).wrapping_add(handles).wrapping_sub(state.wrapping_add(PICKS_OFFSET));
    Some(if offset < 2 * PICK_BYTES { PairReload::Swap } else { PairReload::Replace })
}

/// What [`saved_clip`] and [`saved_pair`] read of a reload.
///
/// # Safety
/// `state` is a live magazine reload, on the thread that ticks its gun.
unsafe fn waited(state: raw::WeaponState) -> (u8, u32, u32) {
    // SAFETY: the caller's.
    unsafe { (read(state.awaited()), state.clips() as usize as u32, state.address()) }
}

/// # Safety
/// As [`waited`].
unsafe fn waited_pair(state: raw::WeaponState) -> Option<PairReload> {
    // SAFETY: the caller's.
    let (index, handles, state) = unsafe { waited(state) };
    saved_pair(index, handles, state)
}

/// Where a two-clip reload picks a clip set, and the register its pick is in
/// there (sites_026g.tsv's reload.pick_*).
#[derive(Clone, Copy)]
enum PickSite {
    /// 314's weapon clips (reload.pick_empty): EBX, before +134h is written.
    Magazine,
    /// 314's hands (reload.pick_empty_hands): EAX, after.
    MagazineHands,
    /// 311's weapon clips (reload.pick_two_shells): ECX, before.
    Shells,
    /// 311's hands (reload.pick_two_shells_hands): ESI, after.
    ShellHands,
}

/// A two-clip reload's pick at one of its sites: the game's own (from the
/// weapon's rounds now) in a register, and the clip set the reload picked
/// before, which the game keeps in +134h (and in a world).
pub struct ClipPick<'c, 't> {
    ctx: &'c mut Context<'t>,
    register: super::Reg,
    saved: Option<ReloadClip>,
    pair: Option<PairReload>,
    pump_high: Option<bool>,
    loaded: u8,
}

impl<'c, 't> ClipPick<'c, 't> {
    fn at(ctx: &'c mut Context<'t>, site: PickSite) -> Option<ClipPick<'c, 't>> {
        use super::Reg;
        // SAFETY: the context is this site's, EDI the live reload state the
        // pick reads (every site's code reads +120h, +130h, +134h of it the
        // same way); its weapon the game's.
        let (state, register) = unsafe {
            match site {
                PickSite::Magazine => (raw::site::reload_pick_empty::state(ctx)?, Reg::Ebx),
                PickSite::MagazineHands => (raw::site::reload_pick_empty_hands::state(ctx)?, Reg::Eax),
                PickSite::Shells => (raw::site::reload_pick_two_shells::state(ctx)?, Reg::Ecx),
                PickSite::ShellHands => (raw::site::reload_pick_two_shells_hands::state(ctx)?, Reg::Esi),
            }
        };
        // SAFETY: as above.
        let ((index, handles, address), loaded) = unsafe { (waited(state), read(state.gun()?.loaded())) };
        let saved = saved_clip(index, handles, address);
        let (pair, pump_high) = match site {
            // SAFETY: state 314 and its weapon are alive for both sites.
            PickSite::Magazine | PickSite::MagazineHands => unsafe {
                let weapon = state.gun()?;
                let saved_bank = saved_pair(index, handles, address);
                if mechanism::snapshot(ctx.thread(), weapon.address()).is_some() {
                    let is_pump = match saved_bank {
                        Some(PairReload::Replace) => true,
                        Some(PairReload::Swap | PairReload::ReplaceEmpty | PairReload::Returned) => false,
                        None => mechanism::wants_pump(ctx.thread(), weapon),
                    };
                    if is_pump {
                        (Some(PairReload::Replace), Some(mechanism::pump_high_pressure(ctx.thread(), weapon.address())))
                    } else {
                        (Some(PairReload::Swap), None)
                    }
                } else {
                    let pair = pair_holder(ctx.thread(), weapon).map(|holder| {
                        saved_bank.unwrap_or_else(|| {
                            crate::second_sights::reload(ctx.thread(), &holder, None)
                        })
                    });
                    (pair, None)
                }
            },
            PickSite::Shells | PickSite::ShellHands => (None, None),
        };
        Some(ClipPick { ctx, register, saved, loaded, pair, pump_high })
    }

    /// At `reload.pick_empty`: 314's weapon clips, before this pick is saved.
    pub fn magazine(ctx: &'c mut Context<'t>) -> Option<ClipPick<'c, 't>> {
        ClipPick::at(ctx, PickSite::Magazine)
    }

    /// At `reload.pick_empty_hands`: 314's hands, after the weapon's pick is saved.
    pub fn magazine_hands(ctx: &'c mut Context<'t>) -> Option<ClipPick<'c, 't>> {
        ClipPick::at(ctx, PickSite::MagazineHands)
    }

    /// At `reload.pick_two_shells`: 311's weapon clips, before this pick is saved.
    pub fn shells(ctx: &'c mut Context<'t>) -> Option<ClipPick<'c, 't>> {
        ClipPick::at(ctx, PickSite::Shells)
    }

    /// At `reload.pick_two_shells_hands`: 311's hands, after the weapon's pick is saved.
    pub fn shell_hands(ctx: &'c mut Context<'t>) -> Option<ClipPick<'c, 't>> {
        ClipPick::at(ctx, PickSite::ShellHands)
    }

    /// The clip set +134h names: at the weapon sites the reload's last pick
    /// (None at its first), at the hands sites this rebuild's weapon pick.
    pub fn saved(&self) -> Option<ReloadClip> {
        self.saved
    }

    /// The weapon's rounds in the magazine now (+5E5h).
    pub fn loaded(&self) -> u8 {
        self.loaded
    }

    /// State 314 picks the pair of hands at +144h first (EBX for the
    /// empty take, ECX for the bank). The item at +164h follows (EAX).
    pub fn choose_magazine(self) {
        use super::Reg;
        let empty = self.saved.unwrap_or_else(|| {
            self.pump_high.map_or_else(|| ReloadClip::of(self.loaded == 0), ReloadClip::of)
        });
        match (self.register, self.pair) {
            (Reg::Ebx, Some(pair)) => {
                self.ctx.set_reg(Reg::Ecx, u32::from(pair.second()));
                self.choose(empty);
            }
            (Reg::Eax, Some(pair)) => self.choose(ReloadClip::of(pair.second())),
            _ => self.choose(empty),
        }
    }

    /// The pick the game's code goes on with.
    pub fn choose(self, clip: ReloadClip) {
        self.ctx.set_reg(self.register, clip.bit());
    }
}

impl Player<'_> {
    /// The gun in its hands is in a round-by-round reload (the pump and bolt
    /// guns' state 306, weapon_core_shotgun_reload_state): the reload that a
    /// fire or aim bit in the input ends once a round is in (its one_round ->
    /// finish transition, 0x339DE0).
    pub fn reloading_round_by_round(&self) -> bool {
        // SAFETY: the live player's held object (+128h), 0 for none.
        let Some(held) = (unsafe { self.this.held_item() }) else { return false };
        // SAFETY: an item's vtable, its first dword.
        let class = unsafe { read(held.vtable()) };
        if class != raw::image::WEAPON_VTABLE && class != raw::image::WEAPON_CORE_VTABLE {
            return false;
        }
        // SAFETY: a weapon (its vtable says so): the state it is in (+330h),
        // its state machine's current one, alive with the weapon.
        let Some(state) = (unsafe { held.weapon().state() }) else { return false };
        // SAFETY: a state's vtable, its first dword.
        unsafe { read(state.vtable()) == raw::image::SHOTGUN_RELOAD_STATE_VTABLE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_clip_of_each_index() {
        let state = 0x3000_0000;
        let handles = state + PICKS_OFFSET;
        // pick + 2 * posture, as 0x30FEE4 writes it: (pick * 8) >> 2
        assert_eq!(saved_clip(0, handles, state), Some(ReloadClip::First));
        assert_eq!(saved_clip(2, handles, state), Some(ReloadClip::Second));
        assert_eq!(saved_clip(4, handles, state), Some(ReloadClip::First));
        assert_eq!(saved_clip(6, handles, state), Some(ReloadClip::Second));
        assert_eq!(saved_clip(NOT_PICKED, handles, state), None);
        assert_eq!(saved_pair(0, handles, state), Some(PairReload::Swap));
        assert_eq!(saved_pair(2, handles, state), Some(PairReload::Swap));
        assert_eq!(saved_pair(4, handles, state), Some(PairReload::Replace));
        assert_eq!(saved_pair(6, handles, state), Some(PairReload::Replace));
        assert_eq!(saved_pair(NOT_PICKED, handles, state), None);
        for index in [1, 3, 5, 7, 8, 0x20] {
            assert_eq!(saved_clip(index, handles, state), None, "{index}");
        }
        // a table elsewhere: the index is relative to it
        assert_eq!(saved_clip(4, handles - 8, state), Some(ReloadClip::Second));
    }
}
