//! What no call of the game says of its items: tables of the game data the
//! players have, and of this repository. `build_items.rs` writes each row as
//! a value of a type here at every build. A number of the game's goes through
//! one of the small functions below, so that a wrong one fails the build.
//!
//! Built without the game data (`SKHID_UI_TABLES`) its tables are empty, and
//! no lobby opens.
use super::super::ids::{BranchId, DictId, ModifierId, PropertyId};
use super::attachment::{Attachment, PartPlace};
use super::category::Piece;
use super::filter::{Filter, Tab};
use super::fit::Place;
use std::num::NonZeroU16;

/// A filter's button. The rows stand in the order of the buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct FilterButton {
    pub tab: Tab,
    pub filter: Filter,
    /// Its picture: 300 and this is the frame of `FilterItem`'s icon.
    pub icon: u32,
    /// The text key of its tip.
    pub tip: &'static str,
}

/// An item that is another form of one: a helmet with its visor closed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct OtherForm {
    pub form: DictId,
    pub of: DictId,
    /// The menu's switch is `st_srp_form_<name>` on the plain item, and with
    /// `_back` on this one.
    pub name: &'static str,
}

/// The sides of a weapon a sight goes on as its second one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sides {
    Left,
    Right,
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SecondSight {
    pub weapon: DictId,
    pub sight: DictId,
    pub sides: Sides,
}

/// A place a weapon has for parts of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PartSlot {
    pub weapon: DictId,
    pub place: PartPlace,
    /// The text key of its label.
    pub label: &'static str,
}

/// What a magazine makes of its weapon's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Magazine {
    pub rounds: u16,
    pub reload_ms: u32,
    pub empty_reload_ms: u32,
}

/// A part a weapon takes. The game tells a fitted one as a modification of
/// the weapon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct WeaponPart {
    pub weapon: DictId,
    pub modification: ModifierId,
    pub part: DictId,
    pub place: PartPlace,
    /// `None` for a part that only looks different.
    pub magazine: Option<Magazine>,
}

/// What a part does to another thing of its weapon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PartEffect {
    /// Only one of the two is on.
    Excludes,
    /// The thing is on only with the part.
    Carries,
}

/// A part that leaves a weapon's other places not all as they were.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PartRule {
    pub weapon: DictId,
    pub part: DictId,
    pub part_place: PartPlace,
    pub effect: PartEffect,
    pub thing: DictId,
    pub place: Place,
}

/// A line of a muzzle device's or a grip's card.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct ModuleLine {
    pub module: DictId,
    pub icon: u32,
    pub effect: ModuleEffect,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum ModuleEffect {
    /// A share of the weapon's own value, shown as a bonus of `property` with
    /// the name of `named`.
    Bonus {
        property: PropertyId,
        share: f64,
        named: PropertyId,
    },
    /// A text key alone.
    Text(&'static str),
}

/// A reload with the paired magazine, in frames of 30 a second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PairedReload {
    pub icon: u32,
    /// Its text key.
    pub label: &'static str,
    pub frames: u32,
    /// The same with a single magazine.
    pub single_frames: u32,
}

/// The magazine `PAIRED_RELOADS` is of.
pub(crate) const PAIRED_MAGAZINE: DictId = dict(2682);

/// What a bonus is of. The possible modifications stand in this order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum BonusGroup {
    AmmoBags,
    Damage,
    Accuracy,
    Handling,
    Distance,
    Armor,
    Speed,
    Regen,
    Weight,
    Artifacts,
    Devices,
    Boosters,
}

/// A property's place among an item's built-in bonuses: that of its row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct BonusLine {
    pub property: PropertyId,
    pub group: BonusGroup,
    /// What the search finds it by in every language: its English name and
    /// the words players type.
    pub name: &'static str,
    pub words: &'static str,
    /// The text key of what it does.
    pub tip: &'static str,
}

/// A kind of modification. An item has at most one of a kind.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct RollKindId(pub u8);

/// The kinds an item can get.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ItemRolls {
    pub item: DictId,
    pub kinds: &'static [RollKindId],
}

/// What a kind of modification gives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct RollKind {
    pub id: RollKindId,
    pub property: PropertyId,
    pub icon: u32,
    /// The weakest first.
    pub values: &'static [f64],
}

/// A modification of the game, in the order the server draws from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Modification {
    pub id: ModifierId,
    pub kind: RollKindId,
    /// Its share of a draw, 0 for one no draw gives.
    pub weight: u32,
    pub icon: u32,
    pub property: PropertyId,
    pub value: f64,
}

/// What a set of armour worn whole adds to the player.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SetBonus {
    pub icon: u32,
    pub property: PropertyId,
    pub value: f64,
    /// The player's modifier it is added to, and how much: of the 68 a kit
    /// comes with.
    pub modifier: usize,
    pub adds: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SkillPoints {
    pub tree: BranchId,
    pub points: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct ArmourSet {
    /// What its text keys end with.
    pub name: &'static str,
    pub pieces: &'static [DictId],
    pub skill_points: Option<SkillPoints>,
    pub bonuses: &'static [SetBonus],
}

/// An item that counts as a piece of a set: the piece, or a copy or another
/// form of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SetPiece {
    pub item: DictId,
    pub set: &'static ArmourSet,
    pub piece: Piece,
    /// Other pieces of the set it stands for.
    pub covers: &'static [Piece],
}

/// What a weapon or a round gives a bullet against walls. Single precision,
/// as the game reckons with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Piercing {
    pub item: DictId,
    pub pierce: f32,
    /// The share a wall weighs less.
    pub wall: f32,
}

/// A wall a bullet gets through or not, the softest first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct WallTier {
    /// Its text key.
    pub name: &'static str,
    pub armour: f32,
}

/// How far others clearly hear a shot, in metres.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ShotReach {
    pub weapon: DictId,
    pub metres: u32,
    /// With a device in place of the silencer the weapon comes with.
    pub with_muzzle: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Regeneration {
    /// Seconds after a hit.
    pub delay: f64,
    /// Shares of the health: a second's, and where it stops.
    pub speed: f64,
    pub limit: f64,
}

const fn dict(id: u16) -> DictId {
    DictId(NonZeroU16::new(id).unwrap())
}

/// The game data numbers the trees from 1, and the game's calls from 0.
const fn tree(number: u32) -> BranchId {
    BranchId(number - 1)
}

const fn piece(slot: usize) -> Piece {
    Piece::ALL[slot]
}

const fn part_place(place: usize) -> PartPlace {
    PartPlace::ALL[place - PartPlace::Magazine as usize]
}

const fn weapon_place(code: usize) -> Place {
    Place::WEAPON[code]
}

const fn sides(mask: u8) -> Sides {
    match mask {
        1 => Sides::Left,
        2 => Sides::Right,
        3 => Sides::Both,
        _ => panic!("a second sight goes on one side or on both"),
    }
}

#[allow(
    clippy::approx_constant,
    reason = "a value of the game may look like one of mathematics"
)]
mod rows {
    use super::super::filter::named::*;
    use super::*;

    include!(concat!(env!("OUT_DIR"), "/item_tables.rs"));
}
pub(crate) use rows::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_of_the_game_data_is_read_as_the_game_means_it() {
        assert_eq!((tree(1), tree(5)), (BranchId(0), BranchId(4)));
        assert_eq!((piece(1), piece(4)), (Piece::Mask, Piece::Legs));
        assert_eq!(part_place(11), PartPlace::Forend);
        assert_eq!(weapon_place(6), Place::SecondSight);
        assert_eq!(
            [1, 2, 3].map(sides),
            [Sides::Left, Sides::Right, Sides::Both]
        );
    }

    /// What the parts look up by a search or count on, over any game data.
    #[test]
    fn the_tables_are_as_their_readers_take_them() {
        assert!(ATTACHMENTS.is_sorted_by_key(|&(dict, _)| dict));
        let mut parts = WEAPON_PARTS.iter();
        assert!(parts.all(|row| {
            let slot = |slot: &&PartSlot| (slot.weapon, slot.place) == (row.weapon, row.place);
            Attachment::of(row.part, None) == Attachment::Part(row.place)
                && PART_SLOTS.iter().filter(slot).count() == 1
        }));
        let known = |id: &RollKindId| ROLL_KINDS.iter().any(|kind| kind.id == *id);
        assert!(ITEM_ROLLS.iter().flat_map(|row| row.kinds).all(known));
        assert!(ROLL_KINDS.iter().all(|kind| !kind.values.is_empty()));
        assert!(WALL_TIERS.is_sorted_by(|softer, harder| softer.armour < harder.armour));
    }
}
