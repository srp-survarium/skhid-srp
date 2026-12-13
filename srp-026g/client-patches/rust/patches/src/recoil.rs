//! Patch 274: a weapon's recoil, the `recoil` crate's rule in place of the
//! game's shot (0x331C50) and tick (0x331A50) of its recoil calculator
//! (docs/notes/recoil.md).
//!
//! A kick arrives whole whatever the rate of fire, and the way back waits
//! until the weapon could have fired again and a delay more, so a held
//! trigger climbs shot by shot. A weapon's `recoil` config may say more
//! (`compensation_delay`, `recoil_limit`, `side_recoil_limit`,
//! `shake_recoil_limit`, `first_shot_recoil_scale`, `first_shot_reset_time`,
//! `top_`, `left_` and `right_recoil_growth` and their `_limit`,
//! `aimed_recoil_scale`, `crouch_recoil_scale`, `kick_time`): read once
//! when the weapon is made, kept until it is destroyed. A world saves the
//! recoil's own fields and, after a shot's, the run's streak ([`Streak`],
//! the weapon's place in its run of shots): kept here for a weapon with its
//! own values, 0 for another (whose kicks it does not change).

#![forbid(unsafe_code)]

use ::recoil::{Streak, Tuning, Weapon};

use crate::vostok::log::{self, Piece};
use crate::vostok::recoil::{self as game, Loading, Saving, Shooting, Ticking};
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::{Context, Flow, Lock, NoExit, RecoilOnShotExit, RecoilOnTickExit, Thread};

/// The weapons alive whose config tunes its recoil: a match's are at most
/// its places' kits' two weapon slots (120), the lobby's and the previews'
/// a few more.
const WEAPONS: usize = 256;

/// A weapon with its own values, and where in its run its last shot was.
#[derive(Clone, Copy)]
struct Tuned {
    weapon: WeaponId,
    tuning: Tuning,
    streak: Streak,
}

struct Table {
    tuned: [Option<Tuned>; WEAPONS],
    /// A tuned weapon had no room (said once in the log).
    full: bool,
}

impl Table {
    const NEW: Table = Table { tuned: [None; WEAPONS], full: false };

    fn row(&mut self, weapon: WeaponId) -> Option<&mut Tuned> {
        self.tuned.iter_mut().flatten().find(|row| row.weapon == weapon)
    }

    /// `weapon`'s values and its streak (stock and the first for a weapon with none).
    fn of(&self, weapon: WeaponId) -> (Tuning, Streak) {
        let row = self.tuned.iter().flatten().find(|row| row.weapon == weapon);
        row.map_or((Tuning::STOCK, Streak::FIRST), |row| (row.tuning, row.streak))
    }

    /// `weapon`'s streak now `streak` (kept for a weapon with its own values only).
    fn set_streak(&mut self, weapon: WeaponId, streak: Streak) {
        if let Some(row) = self.row(weapon) {
            row.streak = streak;
        }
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
                *at = Some(Tuned { weapon, tuning, streak: Streak::FIRST });
                true
            }
            None => false,
        }
    }

    fn gone(&mut self, weapon: WeaponId) {
        for at in self.tuned.iter_mut().filter(|at| at.is_some_and(|row| row.weapon == weapon)) {
            *at = None;
        }
    }
}

static TUNED: Lock<Table> = Lock::new(Table::NEW);

/// `weapon`'s rule and its streak.
fn rule(thread: &Thread, weapon: WeaponId, kick: ::recoil::Kick) -> (Weapon, Streak) {
    let (tuning, streak) = TUNED.with(thread, |table| table.of(weapon));
    (Weapon { kick, tuning }, streak)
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
    let weapon = shooting.weapon();
    let (rule, streak) = rule(ctx.thread(), weapon, shooting.kick());
    let shot = shooting.shot();
    let fired = ::recoil::shot(shooting.before(streak), &rule, &shot, &shooting);
    TUNED.with(ctx.thread(), |table| table.set_streak(weapon, fired.streak));
    shooting.finish(fired);
    Flow::Exit(RecoilOnShotExit::Returned)
}

/// The calculator's tick, whole: nothing for a weapon not fired since its reset.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<RecoilOnTickExit> {
    let Some(ticking) = Ticking::at(ctx) else { return Flow::Continue };
    let (rule, streak) = rule(ctx.thread(), ticking.weapon(), ticking.kick());
    if let Some(mut fired) = ticking.fired(streak) {
        fired.tick(&rule, ticking.from, ticking.now);
        ticking.finish(fired);
    }
    Flow::Exit(RecoilOnTickExit::Returned)
}

/// recoil_calculator::serialize's end: the streak after a shot's fields.
pub fn on_saved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(saving) = Saving::at(ctx) {
        let (_, streak) = TUNED.with(ctx.thread(), |table| table.of(saving.weapon()));
        saving.finish(streak);
    }
    Flow::Continue
}

/// recoil_calculator::deserialize after a shot's fields: the streak the
/// saving game had (a late join, a resync, a rollback).
pub fn on_world_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(loading) = Loading::at(ctx) {
        let weapon = loading.weapon();
        let streak = loading.streak().unwrap_or(Streak::FIRST);
        TUNED.with(ctx.thread(), |table| table.set_streak(weapon, streak));
    }
    Flow::Continue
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
        assert_eq!((table.of(first), table.of(second)), ((tuned, Streak::FIRST), (Tuning::STOCK, Streak::FIRST)));
        // a tuned weapon keeps its streak, another none
        table.set_streak(first, Streak::saved(3));
        table.set_streak(second, Streak::saved(3));
        assert_eq!((table.of(first).1, table.of(second).1), (Streak::saved(3), Streak::FIRST));
        // made anew at the same address with a stock config
        assert!(table.made(first, Tuning::STOCK));
        assert_eq!(table.of(first), (Tuning::STOCK, Streak::FIRST));
        assert!(table.made(second, tuned));
        table.gone(second);
        assert_eq!(table.of(second).0, Tuning::STOCK);
    }
}
