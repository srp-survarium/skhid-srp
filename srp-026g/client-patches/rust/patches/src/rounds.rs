//! Patch 342: a round's own bonuses (docs/notes/round-bonuses.md), the
//! 12.7x54 PT's today. A round config's `data/srp_wall_pierce` r adds to its
//! weapon's wall penetration (patch 317 weighs a wall's armour as
//! A / (1 + w + r) for its bullets); its `data/srp_chamber_time_k` k is the
//! factor of a chambering's time while it is its weapon's ammunition (the
//! chamber clip plays at its speed / k).
//!
//! The values are read once when an ammunition's data is loaded (its item
//! made) and kept by the data's address until the item is destroyed; a bullet
//! finds its round by its data (+40h), a chambering by its weapon's
//! ammunition (+538h). Nothing is saved: a late joiner's game makes the same
//! items from the same configs.

#![forbid(unsafe_code)]

use crate::vostok::collection::BoundedVec;
use crate::vostok::log::{self, Piece};
use crate::vostok::rounds::{self as game, AmmoId, Chambering, Key};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The ammunition items alive with a bonus: a match's every kit's ammo
/// stacks of such a round (eight slots a kit), the lobby's and the shop's.
const ROUNDS: usize = 2048;

/// A round's own wall penetration r, what it adds to its weapon's: finite and
/// above 0 (so 1 + w + r stays above 0 for every weapon's w above -1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallShare(f32);

impl WallShare {
    pub fn get(self) -> f32 {
        self.0
    }

    #[cfg(test)]
    pub fn of_test(r: f32) -> WallShare {
        wall_share(Key::Value(r)).ok().flatten().expect("a share above 0")
    }
}

/// The factor of a chambering's time: finite, above 0, not 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChamberTime(f32);

impl ChamberTime {
    /// The chamber clip's speed for a game's `speed`: the time x k.
    fn speed(self, speed: f32) -> f32 {
        speed / self.0
    }
}

/// What a round gives: at least one of the two (a round of neither is not kept).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bonus {
    Wall(WallShare),
    Chamber(ChamberTime),
    Both(WallShare, ChamberTime),
}

impl Bonus {
    fn of(wall: Option<WallShare>, chamber: Option<ChamberTime>) -> Option<Bonus> {
        match (wall, chamber) {
            (None, None) => None,
            (Some(wall), None) => Some(Bonus::Wall(wall)),
            (None, Some(chamber)) => Some(Bonus::Chamber(chamber)),
            (Some(wall), Some(chamber)) => Some(Bonus::Both(wall, chamber)),
        }
    }

    fn wall(self) -> Option<WallShare> {
        match self {
            Bonus::Wall(wall) | Bonus::Both(wall, _) => Some(wall),
            Bonus::Chamber(_) => None,
        }
    }

    fn chamber(self) -> Option<ChamberTime> {
        match self {
            Bonus::Chamber(chamber) | Bonus::Both(_, chamber) => Some(chamber),
            Bonus::Wall(_) => None,
        }
    }
}

/// Why a round's key gives it nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Refused {
    NotNumber,
    OutOfRange,
}

fn wall_share(key: Key) -> Result<Option<WallShare>, Refused> {
    match key {
        Key::Absent => Ok(None),
        Key::NotNumber => Err(Refused::NotNumber),
        Key::Value(0.0) => Ok(None),
        Key::Value(r) if r.is_finite() && r > 0.0 => Ok(Some(WallShare(r))),
        Key::Value(_) => Err(Refused::OutOfRange),
    }
}

fn chamber_time(key: Key) -> Result<Option<ChamberTime>, Refused> {
    match key {
        Key::Absent => Ok(None),
        Key::NotNumber => Err(Refused::NotNumber),
        Key::Value(1.0) => Ok(None),
        Key::Value(k) if k.is_finite() && k > 0.0 => Ok(Some(ChamberTime(k))),
        Key::Value(_) => Err(Refused::OutOfRange),
    }
}

struct Table {
    rounds: BoundedVec<(AmmoId, Bonus), ROUNDS>,
}

impl Table {
    const NEW: Table = Table { rounds: BoundedVec::new() };

    fn bonus(&self, ammo: AmmoId) -> Option<Bonus> {
        self.rounds.iter().find(|(kept, _)| *kept == ammo).map(|(_, bonus)| *bonus)
    }

    /// `ammo` is loaded with `bonus` (data loaded anew at an address is
    /// nothing of the one before it). A full table is a crash: every game
    /// must weigh a bullet's walls alike.
    fn loaded(&mut self, ammo: AmmoId, bonus: Option<Bonus>) {
        self.gone(ammo);
        if let Some(bonus) = bonus {
            assert!(self.rounds.push((ammo, bonus)).is_ok(), "rounds: more than {ROUNDS} ammunition items with a bonus");
        }
    }

    fn gone(&mut self, ammo: AmmoId) {
        let at = self.rounds.iter().position(|(kept, _)| *kept == ammo);
        if let Some(at) = at {
            self.rounds.swap_remove(at);
        }
    }
}

static ROUND_TABLE: Lock<Table> = Lock::new(Table::NEW);

/// The wall share of the round whose data is `ammo` (patch 317's try_pierce).
pub fn wall_share_of(thread: &Thread, ammo: AmmoId) -> Option<WallShare> {
    ROUND_TABLE.with(thread, |table| table.bonus(ammo)).and_then(Bonus::wall)
}

fn said(refused: Refused, key: &str) {
    log::line(&[
        Piece::Text("rounds: a round's "),
        Piece::Text(key),
        Piece::Text(match refused {
            Refused::NotNumber => " is no number; the round has none",
            Refused::OutOfRange => " is out of its range; the round has none",
        }),
    ]);
}

/// ammo_data::load's entry: the round's bonus, read from its config.
pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some((ammo, keys)) = game::loaded(ctx) else { return Flow::Continue };
    let wall = wall_share(keys.wall).unwrap_or_else(|refused| {
        said(refused, "srp_wall_pierce");
        None
    });
    let chamber = chamber_time(keys.chamber).unwrap_or_else(|refused| {
        said(refused, "srp_chamber_time_k");
        None
    });
    ROUND_TABLE.with(ctx.thread(), |table| table.loaded(ammo, Bonus::of(wall, chamber)));
    Flow::Continue
}

/// An inventory item's destructor: an ammunition's data goes with it.
pub fn on_gone(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(ammo) = game::gone(ctx) {
        ROUND_TABLE.with(ctx.thread(), |table| table.gone(ammo));
    }
    Flow::Continue
}

/// The chamber state's clip speed: its weapon's round's factor.
pub fn on_chamber(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let chambering = Chambering::at(ctx);
    let Some(ammo) = chambering.round() else { return Flow::Continue };
    if let Some(time) = ROUND_TABLE.with(ctx.thread(), |table| table.bonus(ammo)).and_then(Bonus::chamber) {
        let speed = time.speed(chambering.speed());
        chambering.play_at(ctx, speed);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_gives_a_bonus_only_when_it_is_one() {
        assert_eq!(wall_share(Key::Absent), Ok(None));
        assert_eq!(wall_share(Key::Value(0.0)), Ok(None));
        assert_eq!(wall_share(Key::Value(0.3)), Ok(Some(WallShare(0.3))));
        assert_eq!(wall_share(Key::Value(-0.1)), Err(Refused::OutOfRange));
        assert_eq!(wall_share(Key::Value(f32::INFINITY)), Err(Refused::OutOfRange));
        assert_eq!(wall_share(Key::NotNumber), Err(Refused::NotNumber));
        assert_eq!(chamber_time(Key::Absent), Ok(None));
        assert_eq!(chamber_time(Key::Value(1.0)), Ok(None));
        assert_eq!(chamber_time(Key::Value(0.75)), Ok(Some(ChamberTime(0.75))));
        assert_eq!(chamber_time(Key::Value(0.0)), Err(Refused::OutOfRange));
        assert_eq!(chamber_time(Key::Value(f32::NAN)), Err(Refused::OutOfRange));
        assert_eq!(Bonus::of(None, None), None);
    }

    #[test]
    fn a_round_keeps_its_bonus_until_its_item_is_gone() {
        let mut table = Table::NEW;
        let (pt, other) = (AmmoId::numbered(0x1268), AmmoId::numbered(0x2268));
        let both = Bonus::of(Some(WallShare(0.3)), Some(ChamberTime(0.75)));
        table.loaded(pt, both);
        table.loaded(other, None);
        assert_eq!((table.bonus(pt), table.bonus(other)), (both, None));
        assert_eq!(table.bonus(pt).and_then(Bonus::chamber).map(|k| k.speed(1.5)), Some(2.0));
        // loaded anew at the same address without one
        table.loaded(pt, None);
        assert_eq!(table.bonus(pt), None);
        table.loaded(other, both);
        table.gone(other);
        assert_eq!(table.bonus(other), None);
    }
}
