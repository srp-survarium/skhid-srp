//! What becomes of a modification an item rolled when its type is one the
//! item no longer rolls: the game data took the type off the item's
//! `available_modifications_mask` (`scripts/content-edit/armor.tsv`), so an
//! owned item that rolled it before would keep it. [`REPLACEMENTS`] says what
//! it becomes instead: the same grade of another type. srp applies it to
//! every owned item at each start (`session::v026g::items_rules::replace_retired_rolls`);
//! an item it changed holds a type it rolls, so a later start changes nothing.
//!
//! A modification is rolled when its row has a `drop_weight`: one without
//! (pockets, ammo bags, the premium armour's bonuses) is only ever given, and
//! stays. Its grade is its place among its type's rolled rows by id (1090..1094
//! are regeneration's five). The item's `default_modifications` are not its
//! own and are never touched.

use super::game_data::{GameData, GameDataError};
use super::modifications::Modifications;

/// `(retired type, replacement type)`, by `type_mask` character: what an
/// item's rolled modification of a type its mask no longer takes becomes.
/// A retired type with no row stops srp at start, naming the item.
pub const REPLACEMENTS: &[(u8, u8)] = &[
    // The owner, 2026-12-03: backpacks no longer roll regeneration (21,
    // 1090..1094, #3119); one they rolled becomes ammo crate refill time
    // (54, 1450..1454).
    (21, 54),
];

/// Why a rolled modification an item no longer takes can not be replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreplaced {
    /// [`REPLACEMENTS`] names nothing for its type.
    NoRow { id: u32, kind: u8 },
    /// The replacement type has no row of that grade.
    NoGrade { id: u32, kind: u8 },
    /// The item does not take the replacement type either.
    Unfit { id: u32, kind: u8 },
}

impl std::fmt::Display for Unreplaced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::NoRow { id, kind } => write!(
                f,
                "modification {id} is of type {kind}, which the item no longer rolls, and \
                 retired_rolls::REPLACEMENTS names no replacement for it"
            ),
            Self::NoGrade { id, kind } => write!(
                f,
                "modification {id}: its replacement type {kind} has no row of its grade"
            ),
            Self::Unfit { id, kind } => write!(
                f,
                "modification {id}: the item does not roll its replacement type {kind} either"
            ),
        }
    }
}

impl std::error::Error for Unreplaced {}

/// The rolled rows of type `kind`, by id: its grades.
fn grades(table: &Modifications, kind: u8) -> impl Iterator<Item = u32> + '_ {
    table
        .modifications
        .iter()
        .filter(move |row| row.kind == kind && row.drop_weight > 0.0)
        .map(|row| row.id)
}

/// What `id`, an own modification of an item whose mask is `takes`
/// ([`ItemMods::modifications`](super::modifications::ItemMods::modifications)),
/// becomes: `None` when it stays (a type the item takes, a row never rolled,
/// or an id the data lacks, which the account's load refuses apart).
pub fn replacement(table: &Modifications, takes: u64, id: u32) -> Result<Option<u32>, Unreplaced> {
    replacement_in(REPLACEMENTS, table, takes, id)
}

fn replacement_in(
    replacements: &[(u8, u8)],
    table: &Modifications,
    takes: u64,
    id: u32,
) -> Result<Option<u32>, Unreplaced> {
    let Some(row) = table.modification(id) else {
        return Ok(None);
    };
    if row.drop_weight <= 0.0 || takes & (1 << row.kind) != 0 {
        return Ok(None);
    }
    let &(_, kind) = replacements
        .iter()
        .find(|&&(retired, _)| retired == row.kind)
        .ok_or(Unreplaced::NoRow { id, kind: row.kind })?;
    let grade = grades(table, row.kind)
        .position(|grade| grade == id)
        .expect("a rolled row is a grade of its type");
    let new = grades(table, kind)
        .nth(grade)
        .ok_or(Unreplaced::NoGrade { id, kind })?;
    if takes & (1 << kind) == 0 {
        return Err(Unreplaced::Unfit { id, kind });
    }
    Ok(Some(new))
}

/// Each row of [`REPLACEMENTS`] has its two types in the data with as many
/// grades: srp does not start on data without the replacement, and
/// `srp-check-game-data` refuses it before a release ships it.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    check_in(REPLACEMENTS, Modifications::shared())
        .map_err(|why| GameDataError(format!("{}: retired rolls: {why}", data.origin)))
}

fn check_in(replacements: &[(u8, u8)], table: &Modifications) -> Result<(), String> {
    for &(retired, kind) in replacements {
        let (from, to) = (grades(table, retired).count(), grades(table, kind).count());
        if from == 0 || from != to {
            return Err(format!(
                "type {retired} has {from} rolled grades and its replacement type {kind} {to}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the test data, regeneration (21) replaced by another type of five
    /// grades: a regeneration of grade `i` becomes that type's grade `i`
    /// once the item's mask lacks 21, and nothing else changes.
    #[test]
    fn a_retired_roll_becomes_the_same_grade_of_its_replacement() {
        let table = Modifications::shared();
        let regeneration: Vec<u32> = grades(table, 21).collect();
        assert_eq!(regeneration, [1090, 1091, 1092, 1093, 1094]);
        let five = |kind: u8| grades(table, kind).count() == 5;
        let other = (1..64).find(|&kind| kind != 21 && five(kind)).expect("another type of five");
        let replacements = [(21, other)];
        assert_eq!(check_in(&replacements, table), Ok(()));
        let others: Vec<u32> = grades(table, other).collect();
        let takes = 1 << other;

        for (grade, &id) in regeneration.iter().enumerate() {
            assert_eq!(replacement_in(&replacements, table, takes, id), Ok(Some(others[grade])));
            // Still rolled by the item: kept.
            assert_eq!(replacement_in(&replacements, table, takes | 1 << 21, id), Ok(None));
        }
        // The replacement itself, and an id the data lacks: kept.
        assert_eq!(replacement_in(&replacements, table, takes, others[4]), Ok(None));
        assert_eq!(replacement_in(&replacements, table, takes, 9_999_999), Ok(None));
        // No row for the type, or a replacement the item does not take: refused.
        assert_eq!(
            replacement_in(&[], table, takes, 1094),
            Err(Unreplaced::NoRow { id: 1094, kind: 21 })
        );
        assert_eq!(
            replacement_in(&replacements, table, 0, 1094),
            Err(Unreplaced::Unfit { id: 1094, kind: other })
        );
        // A replacement type the data lacks is refused at start.
        assert!(check_in(&[(21, 63)], table).is_err());
    }
}
