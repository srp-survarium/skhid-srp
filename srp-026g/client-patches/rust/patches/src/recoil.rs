//! Patch 274: a weapon's recoil, the `recoil` crate's rule in place of the
//! game's shot (0x331C50) and tick (0x331A50) of its recoil calculator
//! (docs/notes/recoil.md).
//!
//! A kick arrives whole whatever the rate of fire, and the way back waits
//! until the weapon could have fired again and a delay more, so a held
//! trigger climbs shot by shot. A weapon's `recoil` config may say more
//! (`compensation_delay`, `recoil_limit`, `side_recoil_limit`,
//! `shake_recoil_limit`, `first_shot_recoil_scale`, `first_shot_reset_time`,
//! `aimed_recoil_scale`, `crouch_recoil_scale`, `kick_time`): read once when
//! the weapon is made, kept until it is destroyed. What a world saves of the
//! recoil is what it was.

#![forbid(unsafe_code)]

use ::recoil::{Tuning, Weapon};

use crate::vostok::log::{self, Piece};
use crate::vostok::recoil::{self as game, Shooting, Ticking};
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::{Context, Flow, Lock, NoExit, RecoilOnShotExit, RecoilOnTickExit, Thread};

/// The weapons alive whose config tunes its recoil: a match's are at most
/// its places' kits' two weapon slots (120), the lobby's and the previews'
/// a few more.
const WEAPONS: usize = 256;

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

    /// `weapon` is made with `tuning` (a weapon made anew at an address is
    /// nothing of the one before it). False when it is tuned and has no room.
    fn made(&mut self, weapon: WeaponId, tuning: Tuning) -> bool {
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

fn rule(thread: &Thread, weapon: WeaponId, kick: ::recoil::Kick) -> Weapon {
    Weapon { kick, tuning: TUNED.with(thread, |table| table.tuning(weapon)) }
}

/// weapon_core::weapon_core, its recoil loaded: the weapon's own values.
pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((weapon, keys)) = game::loaded(ctx) else { return Flow::Continue };
    let tuning = Tuning::parse(keys).unwrap_or_else(|key| {
        log::line(&[Piece::Text("recoil: a weapon's "), Piece::Text(key.name()),
            Piece::Text(" is no value; the weapon has none of the recoil's new keys")]);
        Tuning::STOCK
    });
    let said = TUNED.with(ctx.thread(), |table| {
        let room = table.made(weapon, tuning);
        let first = !room && !table.full;
        table.full |= !room;
        first
    });
    if said {
        log::line(&[Piece::Text("recoil: no room for another weapon with its own recoil values; it has none of them")]);
    }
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
    let rule = rule(ctx.thread(), shooting.weapon(), shooting.kick());
    let shot = shooting.shot();
    let fired = ::recoil::shot(shooting.before(), &rule, &shot, &shooting);
    shooting.finish(fired);
    Flow::Exit(RecoilOnShotExit::Returned)
}

/// The calculator's tick, whole: nothing for a weapon not fired since its reset.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<RecoilOnTickExit> {
    let Some(ticking) = Ticking::at(ctx) else { return Flow::Continue };
    if let Some(mut fired) = ticking.fired() {
        let rule = rule(ctx.thread(), ticking.weapon(), ticking.kick());
        fired.tick(&rule, ticking.from, ticking.now);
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
        assert!(table.made(first, tuned));
        assert!(table.made(second, Tuning::STOCK));
        assert_eq!((table.tuning(first), table.tuning(second)), (tuned, Tuning::STOCK));
        // made anew at the same address with a stock config
        assert!(table.made(first, Tuning::STOCK));
        assert_eq!(table.tuning(first), Tuning::STOCK);
        assert!(table.made(second, tuned));
        table.gone(second);
        assert_eq!(table.tuning(second), Tuning::STOCK);
    }
}
