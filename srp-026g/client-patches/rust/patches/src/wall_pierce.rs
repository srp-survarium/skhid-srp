//! Patch 317: a weapon's wall penetration (the rolls 2112-2114,
//! docs/notes/weapon-rolls.md "Wall penetration"). Its bullets weigh a wall's
//! armour as A / (1 + w + r), w the weapon's cooked `parameters/srp_wall_pierce`
//! and r their round's own (patch 342, `rounds.rs`; 0 for most): which walls
//! they get through (P > A / (1 + w + r)) and what a wall leaves them (patch
//! 175's k of that A). A body's armour, the bullet's own piercing and
//! everything a world saves are untouched.
//!
//! The value is read once when the weapon is made and kept until it is
//! destroyed; a bullet finds it by the weapon that fired it, and its round's
//! by its ammunition data.

#![forbid(unsafe_code)]

use crate::rounds::{self, WallShare};
use crate::vostok::log::{self, Piece};
use crate::vostok::second_sight::{self, WeaponId};
use crate::vostok::rounds::AmmoId;
use crate::vostok::wall_pierce::{self as game, WallKey};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The weapons alive with a wall bonus: a match's are at most its places'
/// kits' two weapon slots, the lobby's and the previews' a few more (as
/// patch 206's table).
const WEAPONS: usize = 512;

/// 1 + w (+ r): what a wall's armour is divided by. Finite and above 0; a
/// weapon's own never 1 (a weapon without a bonus is not kept).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Factor(f32);

/// Why a weapon's key gives it no bonus.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Refused {
    NotNumber,
    /// 1 + w not a finite number above 0.
    OutOfRange,
}

impl Factor {
    /// The bonus a weapon's key gives it: none for no key or 0.
    fn parse(key: WallKey) -> Result<Option<Factor>, Refused> {
        match key {
            WallKey::Absent => Ok(None),
            WallKey::NotNumber => Err(Refused::NotNumber),
            WallKey::Value(w) => {
                let factor = 1.0 + w;
                if !(factor.is_finite() && factor > 0.0) {
                    Err(Refused::OutOfRange)
                } else if factor == 1.0 {
                    Ok(None)
                } else {
                    Ok(Some(Factor(factor)))
                }
            }
        }
    }

    /// A bullet's: its weapon's with its round's share added, (1 + w) + r.
    /// None for a bullet of neither.
    fn of_bullet(weapon: Option<Factor>, round: Option<WallShare>) -> Option<Factor> {
        match (weapon, round) {
            (weapon, None) => weapon,
            (weapon, Some(round)) => Some(Factor(weapon.map_or(1.0, |weapon| weapon.0) + round.get())),
        }
    }

    /// The armour this weapon's bullets weigh a wall of `armour` at.
    fn weighed(self, armour: f32) -> f32 {
        armour / self.0
    }
}

struct Table {
    weapons: [Option<(WeaponId, Factor)>; WEAPONS],
    /// A weapon with a bonus had no room (said once in the log).
    full: bool,
}

impl Table {
    const NEW: Table = Table { weapons: [None; WEAPONS], full: false };

    fn factor(&self, weapon: WeaponId) -> Option<Factor> {
        self.weapons.iter().flatten().find(|(kept, _)| *kept == weapon).map(|(_, factor)| *factor)
    }

    /// `weapon` is made with `factor` (a weapon made anew at an address is
    /// nothing of the one before it). False when it has one and no room.
    fn made(&mut self, weapon: WeaponId, factor: Option<Factor>) -> bool {
        self.gone(weapon);
        let Some(factor) = factor else { return true };
        match self.weapons.iter_mut().find(|at| at.is_none()) {
            Some(at) => {
                *at = Some((weapon, factor));
                true
            }
            None => false,
        }
    }

    fn gone(&mut self, weapon: WeaponId) {
        for at in self.weapons.iter_mut().filter(|at| at.is_some_and(|(kept, _)| kept == weapon)) {
            *at = None;
        }
    }
}

static WALLS: Lock<Table> = Lock::new(Table::NEW);

/// weapon_core::weapon_core's entry: the weapon's own wall bonus.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((weapon, key)) = game::made(ctx) else { return Flow::Continue };
    let factor = Factor::parse(key).unwrap_or_else(|refused| {
        log::line(&[Piece::Text(match refused {
            Refused::NotNumber => "wall_pierce: a weapon's srp_wall_pierce is no number; the weapon has no wall bonus",
            Refused::OutOfRange => "wall_pierce: a weapon's srp_wall_pierce is -1 or less; the weapon has no wall bonus",
        })]);
        None
    });
    let said = WALLS.with(ctx.thread(), |table| {
        let room = table.made(weapon, factor);
        let first = !room && !table.full;
        table.full |= !room;
        first
    });
    if said {
        log::line(&[Piece::Text("wall_pierce: no room for another weapon with a wall bonus; it has none")]);
    }
    Flow::Continue
}

/// ~weapon_core.
pub fn on_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(weapon) = second_sight::destroyed(ctx) {
        WALLS.with(ctx.thread(), |table| table.gone(weapon));
    }
    Flow::Continue
}

/// What a wall's armour is divided by for a bullet of this weapon and this round, 1 + w + r; 1 for one of neither. Fixed
/// with the two: the match's setup holds it with the round (`match_state::setup::Strike::walls`), read once.
pub fn factor(thread: &Thread, weapon: WeaponId, round: AmmoId) -> f32 {
    let weapon = WALLS.with(thread, |table| table.factor(weapon));
    let round = rounds::wall_share_of(thread, round);
    Factor::of_bullet(weapon, round).map_or(1.0, |factor| factor.0)
}

/// What a bullet whose walls are divided by `walls` ([`factor`]) weighs a wall of `armour` at. One of no bonus weighs it
/// as it is.
pub fn weighed(walls: f32, armour: f32) -> f32 {
    if walls == 1.0 { armour } else { Factor(walls).weighed(armour) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_gives_a_bonus_only_when_it_is_one() {
        assert_eq!(Factor::parse(WallKey::Absent), Ok(None));
        assert_eq!(Factor::parse(WallKey::Value(0.0)), Ok(None));
        assert_eq!(Factor::parse(WallKey::Value(0.1)), Ok(Some(Factor(1.1))));
        assert_eq!(Factor::parse(WallKey::Value(-1.0)), Err(Refused::OutOfRange));
        assert_eq!(Factor::parse(WallKey::Value(f32::NAN)), Err(Refused::OutOfRange));
        assert_eq!(Factor::parse(WallKey::NotNumber), Err(Refused::NotNumber));
    }

    #[test]
    fn a_round_adds_its_share_to_its_weapons() {
        let round = Some(WallShare::of_test(0.3));
        assert_eq!(Factor::of_bullet(None, None), None);
        assert_eq!(Factor::of_bullet(Some(Factor(1.1)), None), Some(Factor(1.1)));
        assert_eq!(Factor::of_bullet(None, round), Some(Factor(1.3)));
        assert_eq!(Factor::of_bullet(Some(Factor(1.1)), round), Some(Factor(1.1 + 0.3)));
    }

    #[test]
    fn a_weapon_keeps_its_bonus_until_it_is_gone() {
        let mut table = Table::NEW;
        let (first, second) = (WeaponId::numbered(1), WeaponId::numbered(2));
        let bonus = Some(Factor(1.08));
        assert!(table.made(first, bonus));
        assert!(table.made(second, None));
        assert_eq!((table.factor(first), table.factor(second)), (bonus, None));
        // made anew at the same address without one
        assert!(table.made(first, None));
        assert_eq!(table.factor(first), None);
        assert!(table.made(second, bonus));
        table.gone(second);
        assert_eq!(table.factor(second), None);
    }
}
