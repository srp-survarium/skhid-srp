//! Patch 274: a weapon's recoil, the `recoil` crate's rule in place of the
//! game's shot (0x331C50) and tick (0x331A50) of its recoil calculator
//! (docs/notes/recoil.md).
//!
//! A kick arrives whole whatever the rate of fire, and the way back waits
//! until the weapon could have fired again and a delay more, so a held
//! trigger climbs shot by shot. A weapon's `recoil` config may say more
//! (`compensation_delay`, `recoil_limit`, `first_shot_recoil_scale`,
//! `first_shot_reset_time`, `aimed_recoil_scale`, `crouch_recoil_scale`,
//! `kick_time`): read once when the weapon is made, kept until it is
//! destroyed or the weapon lab (patch 330) tunes it ([`tune`]). What a
//! world saves of the recoil is what it was.

#![forbid(unsafe_code)]

use ::recoil::{Tuning, Weapon};

use crate::vostok::log::{self, Piece};
use crate::vostok::recoil::{self as game, Shooting, Ticking};
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::{Context, Flow, Lock, NoExit, RecoilOnShotExit, RecoilOnTickExit, Thread};

/// The weapons alive at once whose tuning is not the stock one. Every game
/// must have room for each of its match's: a weapon left without its
/// tuning in one game and not in another plays otherwise. A match's
/// weapons are at most its registry's 255 and the picked copies a gun is
/// swapped for (the weapon lab's room, 320), all of them tuned when the
/// lab changes every kind; a game's lobby and previews add a few.
const WEAPONS: usize = 512;

struct Table {
    tuned: [Option<(WeaponId, Tuning)>; WEAPONS],
    /// A tuned weapon had no room (said once in the log).
    full: bool,
}

impl Table {
    const NEW: Table = Table { tuned: [None; WEAPONS], full: false };

    fn tuning(&self, weapon: WeaponId) -> Tuning {
        self.tuned.iter().flatten().find(|(tuned, _)| *tuned == weapon).map_or(Tuning::STOCK, |(_, tuning)| *tuning)
    }

    /// `weapon`'s tuning from now on, whatever it had (a weapon made anew
    /// at an address is nothing of the one before it). False when it is
    /// not the stock one and has no room: the weapon has the stock one.
    fn set(&mut self, weapon: WeaponId, tuning: Tuning) -> bool {
        self.gone(weapon);
        if tuning == Tuning::STOCK {
            return true;
        }
        match self.tuned.iter_mut().find(|at| at.is_none()) {
            Some(at) => {
                *at = Some((weapon, tuning));
                true
            }
            None => false,
        }
    }

    fn gone(&mut self, weapon: WeaponId) {
        for at in self.tuned.iter_mut().filter(|at| at.is_some_and(|(tuned, _)| tuned == weapon)) {
            *at = None;
        }
    }
}

static TUNED: Lock<Table> = Lock::new(Table::NEW);

/// `weapon` has `tuning` from its next shot and tick until it is destroyed
/// or tuned again: its config's when it is made, the weapon lab's (patch
/// 270) at a switch.
pub fn tune(thread: &Thread, weapon: WeaponId, tuning: Tuning) {
    let said = TUNED.with(thread, |table| {
        let room = table.set(weapon, tuning);
        let first = !room && !table.full;
        table.full |= !room;
        first
    });
    if said {
        log::line(&[Piece::Text("recoil: no room for another weapon with its own recoil values; it has none of them")]);
    }
}

/// `weapon`'s tuning now: what its config made it, or what the weapon lab
/// set since.
pub fn tuning(thread: &Thread, weapon: WeaponId) -> Tuning {
    TUNED.with(thread, |table| table.tuning(weapon))
}

fn rule(thread: &Thread, weapon: WeaponId, kick: ::recoil::Kick) -> Weapon {
    Weapon { kick, tuning: tuning(thread, weapon) }
}

/// weapon_core::weapon_core, its recoil loaded: the weapon's own values.
pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((weapon, keys)) = game::loaded(ctx) else { return Flow::Continue };
    let tuning = Tuning::parse(keys).unwrap_or_else(|key| {
        log::line(&[Piece::Text("recoil: a weapon's "), Piece::Text(key.name()),
            Piece::Text(" is no value; the weapon has none of the recoil's new keys")]);
        Tuning::STOCK
    });
    tune(ctx.thread(), weapon, tuning);
    Flow::Continue
}
/// ~weapon_core.
pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(weapon) = second_sight::destroyed(ctx) {
        TUNED.with(ctx.thread(), |table| table.gone(weapon));
    }
    Flow::Continue
}

/// The calculator's shot, whole.
pub fn on_shot(ctx: &mut Context<'_>) -> Flow<RecoilOnShotExit> {
    let Some(mut shooting) = Shooting::at(ctx) else { return Flow::Continue };
    let fired = match crate::weapon_lab::pattern(ctx.thread(), shooting.weapon()) {
        Some(pattern) => {
            let shot = shooting.pattern_shot(ctx.thread());
            let (fired, spread) = pattern.shot_with(
                shooting.before(), shooting.kick().interval_s, shot, &shooting,
                |selected| crate::weapon_lab::edit_step(ctx.thread(), shooting.weapon(), selected),
            );
            shooting.spread(spread);
            fired
        }
        None => {
            let rule = rule(ctx.thread(), shooting.weapon(), shooting.kick());
            let shot = shooting.shot();
            ::recoil::shot(shooting.before(), &rule, &shot, &shooting)
        }
    };
    shooting.finish(fired);
    Flow::Exit(RecoilOnShotExit::Returned)
}

/// The calculator's tick, whole: nothing for a weapon not fired since its reset.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<RecoilOnTickExit> {
    let Some(ticking) = Ticking::at(ctx) else { return Flow::Continue };
    if let Some(mut fired) = ticking.fired() {
        match crate::weapon_lab::pattern(ctx.thread(), ticking.weapon()) {
            Some(pattern) => pattern.tick(
                &mut fired, ticking.kick().interval_s, ticking.aim(ctx.thread()), ticking.from, ticking.now,
            ),
            None => {
                let rule = rule(ctx.thread(), ticking.weapon(), ticking.kick());
                fired.tick(&rule, ticking.from, ticking.now);
            }
        }
        ticking.finish(fired);
    }
    Flow::Exit(RecoilOnTickExit::Returned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_keeps_its_values_until_it_is_gone() {
        let mut table = Table::NEW;
        let (first, second) = (WeaponId::numbered(1), WeaponId::numbered(2));
        let tuned = Tuning { delay_ms: 120, ..Tuning::STOCK };
        assert!(table.set(first, tuned));
        assert!(table.set(second, Tuning::STOCK));
        assert_eq!((table.tuning(first), table.tuning(second)), (tuned, Tuning::STOCK));
        // made anew at the same address with a stock config
        assert!(table.set(first, Tuning::STOCK));
        assert_eq!(table.tuning(first), Tuning::STOCK);
        assert!(table.set(second, tuned));
        table.gone(second);
        assert_eq!(table.tuning(second), Tuning::STOCK);
    }
}
