//! What becomes of a modification an owned item holds that the game data
//! no longer rolls for it, in two steps, at each start
//! (`session::v026g::items_rules::replace_retired_rolls`):
//!
//! 1. **A removed grade** ([`REMOVED`]): the owner, 2026-12-04, made every
//!    kind that rolled five strengths roll three, its three highest distinct
//!    values, and the data lost the other rows
//!    (`scripts/content-edit/three-grades-1.json`). An id the data lacks
//!    becomes the kept row [`REMOVED`] names: the same value, else the next
//!    one up, of the same kind. An own id the data lacks and [`REMOVED`] does
//!    not name stops srp, naming the item: never a bonus dropped unsaid.
//! 2. **A retired kind** ([`REPLACEMENTS`]): the game data took the kind off
//!    the item's `available_modifications_mask` (`scripts/content-edit/armor.tsv`),
//!    so the roll becomes the same grade of another kind.
//!
//! An item it changed holds rows of kinds it rolls, so a later start changes
//! nothing. A modification is rolled when its row has a `drop_weight`: one
//! without (pockets, ammo bags, the premium armour's bonuses) is only ever
//! given, and stays. Its grade is its place among its kind's rolled rows by
//! id (1092..1094 are regeneration's three). The item's
//! `default_modifications` are not its own and are never touched.

use super::game_data::{GameData, GameDataError};
use super::modifications::Modifications;

/// `(removed id, kept id)`: the rows `three-grades-1.json` takes out of the
/// data, each with the row of its kind an owned item holding it gets: the
/// same value where two grades had one (Armor, movement speed, weight limit,
/// back armour: xxx0 -> xxx1, xxx2 -> xxx3), else the lowest kept grade
/// (xxx0, xxx1 -> xxx2), stronger. Made once from the five-grade table of
/// 2026-12-04; the start's [`check`] holds it to the data.
#[rustfmt::skip]
pub const REMOVED: &[(u32, u32)] = &[
    (1000, 1001), (1002, 1003),
    (1020, 1022), (1021, 1022),
    (1060, 1062), (1061, 1062),
    (1070, 1072), (1071, 1072),
    (1080, 1082), (1081, 1082),
    (1090, 1092), (1091, 1092),
    (1100, 1102), (1101, 1102),
    (1110, 1111), (1112, 1113),
    (1120, 1121), (1122, 1123),
    (1130, 1132), (1131, 1132),
    (1140, 1142), (1141, 1142),
    (1150, 1152), (1151, 1152),
    (1160, 1162), (1161, 1162),
    (1180, 1182), (1181, 1182),
    (1190, 1192), (1191, 1192),
    (1360, 1362), (1361, 1362),
    (1370, 1372), (1371, 1372),
    (1380, 1382), (1381, 1382),
    (1390, 1392), (1391, 1392),
    (1400, 1402), (1401, 1402),
    (1410, 1412), (1411, 1412),
    (1420, 1422), (1421, 1422),
    (1430, 1431), (1432, 1433),
    (1450, 1452), (1451, 1452),
    (2000, 2002), (2001, 2002),
    (2010, 2012), (2011, 2012),
    (2020, 2022), (2021, 2022),
    (2030, 2032), (2031, 2032),
    (2040, 2042), (2041, 2042),
    (2050, 2052), (2051, 2052),
    (2060, 2062), (2061, 2062),
    (2070, 2072), (2071, 2072),
    (2080, 2082), (2081, 2082),
    (2110, 2112), (2111, 2112),
];

/// `(retired type, replacement type)`, by `type_mask` character: what an
/// item's rolled modification of a type its mask no longer takes becomes.
/// A retired type with no row stops srp at start, naming the item.
pub const REPLACEMENTS: &[(u8, u8)] = &[
    // The owner, 2026-12-03: backpacks no longer roll regeneration (21,
    // #3119); one they rolled becomes ammo crate refill time (54).
    (21, 54),
];

/// Why an own modification can not be kept or replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreplaced {
    /// The data has no row `id` and [`REMOVED`] does not name it.
    Unknown { id: u32 },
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
            Self::Unknown { id } => write!(
                f,
                "modification {id} is in no row of the game data, and retired_rolls::REMOVED \
                 names no row for it"
            ),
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
/// becomes: `None` when it stays (a row of a type the item takes, or one
/// never rolled).
pub fn replacement(table: &Modifications, takes: u64, id: u32) -> Result<Option<u32>, Unreplaced> {
    replacement_in(REMOVED, REPLACEMENTS, table, takes, id)
}

fn replacement_in(
    removed: &[(u32, u32)],
    replacements: &[(u8, u8)],
    table: &Modifications,
    takes: u64,
    id: u32,
) -> Result<Option<u32>, Unreplaced> {
    let kept = match table.modification(id) {
        Some(row) => row,
        None => removed
            .iter()
            .find(|&&(gone, _)| gone == id)
            .and_then(|&(_, kept)| table.modification(kept))
            .ok_or(Unreplaced::Unknown { id })?,
    };
    if kept.drop_weight <= 0.0 || takes & (1 << kept.kind) != 0 {
        return Ok((kept.id != id).then_some(kept.id));
    }
    let &(_, kind) = replacements
        .iter()
        .find(|&&(retired, _)| retired == kept.kind)
        .ok_or(Unreplaced::NoRow { id, kind: kept.kind })?;
    let grade = grades(table, kept.kind)
        .position(|grade| grade == kept.id)
        .expect("a rolled row is a grade of its type");
    let new = grades(table, kind)
        .nth(grade)
        .ok_or(Unreplaced::NoGrade { id, kind })?;
    if takes & (1 << kind) == 0 {
        return Err(Unreplaced::Unfit { id, kind });
    }
    Ok(Some(new))
}

/// [`REMOVED`] and [`REPLACEMENTS`] fit the data: each removed id is in no
/// row and its kept id is a rolled one; each row of [`REPLACEMENTS`] has its
/// two types in the data with as many grades. srp does not start on data
/// that does not fit, and `srp-check-game-data` refuses it before a release
/// ships it.
pub fn check(data: &GameData) -> Result<(), GameDataError> {
    check_in(REMOVED, REPLACEMENTS, Modifications::shared())
        .map_err(|why| GameDataError(format!("{}: retired rolls: {why}", data.origin)))
}

fn check_in(
    removed: &[(u32, u32)],
    replacements: &[(u8, u8)],
    table: &Modifications,
) -> Result<(), String> {
    for &(gone, kept) in removed {
        if table.modification(gone).is_some() {
            return Err(format!("modification {gone} is removed (REMOVED) but has a row"));
        }
        if !table.modification(kept).is_some_and(|row| row.drop_weight > 0.0) {
            return Err(format!("modification {gone} becomes {kept}, which is no rolled row"));
        }
    }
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

    /// A type of the test data other than regeneration (21) with five grades.
    fn other_of_five(table: &Modifications) -> u8 {
        (1..64)
            .find(|&kind| kind != 21 && grades(table, kind).count() == 5)
            .expect("another type of five")
    }

    /// On the test data (five grades a type), regeneration (21) replaced by
    /// another type: a regeneration of grade `i` becomes that type's grade
    /// `i` once the item's mask lacks 21, and nothing else changes.
    #[test]
    fn a_retired_roll_becomes_the_same_grade_of_its_replacement() {
        let table = Modifications::shared();
        let regeneration: Vec<u32> = grades(table, 21).collect();
        assert_eq!(regeneration, [1090, 1091, 1092, 1093, 1094]);
        let other = other_of_five(table);
        let replacements = [(21, other)];
        assert_eq!(check_in(&[], &replacements, table), Ok(()));
        let others: Vec<u32> = grades(table, other).collect();
        let takes = 1 << other;
        let replacement = |takes, id| replacement_in(&[], &replacements, table, takes, id);

        for (grade, &id) in regeneration.iter().enumerate() {
            assert_eq!(replacement(takes, id), Ok(Some(others[grade])));
            // Still rolled by the item: kept.
            assert_eq!(replacement(takes | 1 << 21, id), Ok(None));
        }
        // The replacement itself: kept.
        assert_eq!(replacement(takes, others[4]), Ok(None));
        // No row for the type, or a replacement the item does not take: refused.
        assert_eq!(
            replacement_in(&[], &[], table, takes, 1094),
            Err(Unreplaced::NoRow { id: 1094, kind: 21 })
        );
        assert_eq!(replacement(0, 1094), Err(Unreplaced::Unfit { id: 1094, kind: other }));
        // A replacement type the data lacks is refused at start.
        assert!(check_in(&[], &[(21, 63)], table).is_err());
    }

    /// The test data with each of two types' two lowest grades taken out, as
    /// `three-grades-1.json` does: a removed grade becomes its kept row, of
    /// its type; then, on an item that no longer rolls the type, that row's
    /// grade of the replacement. An own id in no row and not removed is
    /// refused, never dropped.
    #[test]
    fn a_removed_grade_becomes_its_kept_row_before_a_retired_kind_is_replaced() {
        let shared = Modifications::shared();
        let other = other_of_five(shared);
        let mut removed = Vec::new();
        for kind in [21, other] {
            let ids: Vec<u32> = grades(shared, kind).collect();
            removed.extend([(ids[0], ids[2]), (ids[1], ids[2])]);
        }
        let mut table = shared.clone();
        table.modifications.retain(|row| removed.iter().all(|&(gone, _)| gone != row.id));
        let replacements = [(21, other)];
        assert_eq!(check_in(&removed, &replacements, &table), Ok(()));
        let others: Vec<u32> = grades(&table, other).collect();
        assert_eq!(others.len(), 3);
        let replacement =
            |takes: u64, id| replacement_in(&removed, &replacements, &table, takes, id);

        // Taken: the kept row (1092), the same type.
        for id in [1090, 1091] {
            assert_eq!(replacement(1 << 21, id), Ok(Some(1092)));
        }
        assert_eq!(replacement(1 << 21, 1093), Ok(None));
        // Not taken: the kept row's grade (the first) of the replacement.
        assert_eq!(replacement(1 << other, 1090), Ok(Some(others[0])));
        assert_eq!(replacement(1 << other, 1094), Ok(Some(others[2])));
        // An id the data lacks that is not removed: refused.
        assert_eq!(replacement(1 << 21, 9_999_999), Err(Unreplaced::Unknown { id: 9_999_999 }));
        // A removed id the data still has, or a kept id it lacks: refused at start.
        assert!(check_in(&removed, &[], shared).is_err());
        assert!(check_in(&[(9_999_998, 9_999_999)], &[], &table).is_err());
    }
}
