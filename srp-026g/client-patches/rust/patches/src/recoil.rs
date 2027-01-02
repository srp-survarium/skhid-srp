//! Patch 274: a weapon's recoil, the `recoil` crate's rule in place of the
//! game's shot and tick (called by a gun's, `vostok::gun_life` and `vostok::gun`) of its recoil calculator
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
use crate::vostok::recoil::{self as game, Shooting, Ticking};
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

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

/// Every gun's tick asks here, and most guns have stock values and no row: the rows past `used` are free, so that answer is
/// as long as the tuned guns are many.
struct Table {
    tuned: [Option<Tuned>; WEAPONS],
    /// One past the last row that is taken.
    used: usize,
    /// A tuned weapon had no room (said once in the log).
    full: bool,
}

impl Table {
    const NEW: Table = Table { tuned: [None; WEAPONS], used: 0, full: false };

    fn row(&mut self, weapon: WeaponId) -> Option<&mut Tuned> {
        self.tuned.iter_mut().take(self.used).flatten().find(|row| row.weapon == weapon)
    }

    /// `weapon`'s values and its streak (stock and the first for a weapon with none).
    fn of(&self, weapon: WeaponId) -> (Tuning, Streak) {
        let row = self.tuned.iter().take(self.used).flatten().find(|row| row.weapon == weapon);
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
        match self.tuned.iter().position(|at| at.is_none()) {
            Some(free) => {
                self.tuned[free] = Some(Tuned { weapon, tuning, streak: Streak::FIRST });
                self.used = self.used.max(free + 1);
                true
            }
            None => false,
        }
    }

    fn gone(&mut self, weapon: WeaponId) {
        for at in self.tuned.iter_mut().take(self.used).filter(|at| at.is_some_and(|row| row.weapon == weapon)) {
            *at = None;
        }
        while self.used > 0 && self.tuned[self.used - 1].is_none() {
            self.used -= 1;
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
    // the server's game data check reads every weapon's keys by the same parse and refuses a value it cannot read
    let tuning = Tuning::parse(keys).unwrap_or_else(|key| panic!("recoil: a weapon's {} is no value", key.name()));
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

/// A weapon's shot.
pub fn shoot(thread: &Thread, mut shooting: Shooting<'_>) {
    let weapon = shooting.weapon();
    let (rule, streak) = rule(thread, weapon, shooting.kick());
    let shot = shooting.shot();
    let fired = ::recoil::shot(shooting.before(streak), &rule, &shot, &shooting);
    set_streak(thread, weapon, fired.streak);
    shooting.finish(fired);
}

/// A weapon's tick: nothing for one not fired since its reset.
pub fn tick(thread: &Thread, ticking: Ticking) {
    // most ticks: its values are not looked up
    if !ticking.has_fired() {
        return;
    }
    let (rule, streak) = rule(thread, ticking.weapon(), ticking.kick());
    if let Some(mut fired) = ticking.fired(streak) {
        fired.tick(&rule, ticking.from, ticking.now);
        ticking.finish(fired);
    }
}

/// Where in its run `weapon` is, which a world saves after a shot's fields,
pub fn streak(thread: &Thread, weapon: WeaponId) -> Streak {
    TUNED.with(thread, |table| table.of(weapon).1)
}

/// and is again where a world says (a late join, a resync, a rollback).
pub fn set_streak(thread: &Thread, weapon: WeaponId, streak: Streak) {
    TUNED.with(thread, |table| table.set_streak(weapon, streak));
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
