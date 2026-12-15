//! Keeper of the Artifacts' kinds (docs/notes/artefact-skills.md "Keeper of the Artifacts"):
//! the one table srp draws a match's kind from and the game takes it by.
//!
//! - srp draws one [`Kind`] a match, each kind for its [`SHARES`] of the matches, and writes its
//!   [`Kind::draw`] into modifier 40 bits 9..11 of every kit of the match (exe patch 109 parses
//!   it).
//! - Every map has the hidden Keeper anomaly (content edit list `artefact-keeper-1.json`): no
//!   container, a pool of [`POOL`] dormant artefacts of each kind, by [`Kind::dict_id`].
//! - A Keeper takes its place's one of the match's kind from that pool into its first empty
//!   container once a match, from the match's start (exe patch 109).

/// A kind Keeper gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Larkspur,
    Onyx,
    Spring,
    Sponge,
    Rattle,
    Coil,
}

/// Every kind, in draw order (draw 1 is the first).
pub const KINDS: [Kind; 6] = [Kind::Larkspur, Kind::Onyx, Kind::Spring, Kind::Sponge, Kind::Rattle, Kind::Coil];

/// One match-wide roll. Onyx stays rare and the five other kinds split the rest equally.
pub const SHARES: [(Kind, u32); KINDS.len()] = [
    (Kind::Larkspur, 19),
    (Kind::Onyx, 5),
    (Kind::Spring, 19),
    (Kind::Sponge, 19),
    (Kind::Rattle, 19),
    (Kind::Coil, 19),
];

/// Dormant artefacts of each kind in the hidden pool: one a place (20 places, one gift a place a
/// match; once given it is an artefact as any found one, kept through a death, never given again).
pub const POOL: u8 = 20;

impl Kind {
    /// The kind of a draw (modifier 40 bits 9..11); none for 0 or a draw past [`KINDS`].
    pub fn of_draw(draw: u8) -> Option<Kind> {
        KINDS.get(usize::from(draw).checked_sub(1)?).copied()
    }

    /// Its draw, 1..=6.
    pub fn draw(self) -> u8 {
        match self {
            Kind::Larkspur => 1,
            Kind::Onyx => 2,
            Kind::Spring => 3,
            Kind::Sponge => 4,
            Kind::Rattle => 5,
            Kind::Coil => 6,
        }
    }

    /// Its item in `gameplay/db_static_dictionaries`'s items_dict.
    pub fn dict_id(self) -> u16 {
        match self {
            Kind::Larkspur => 54,
            Kind::Onyx => 76,
            Kind::Spring => 74,
            Kind::Sponge => 758,
            Kind::Rattle => 759,
            Kind::Coil => 760,
        }
    }

    /// Its item's dictionary name (srp checks the dictionary has `dict_id` by it).
    pub fn item_name(self) -> &'static str {
        match self {
            Kind::Larkspur => "artefact_lifebone",
            Kind::Onyx => "artefact_onyx",
            Kind::Spring => "artefact_spring",
            Kind::Sponge => "artefact_sponge",
            Kind::Rattle => "artefact_rattle",
            Kind::Coil => "artefact_coil",
        }
    }

    /// For the logs.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Larkspur => "Larkspur",
            Kind::Onyx => "Onyx",
            Kind::Spring => "Spring",
            Kind::Sponge => "Sponge",
            Kind::Rattle => "Rattle",
            Kind::Coil => "Coil",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_name_each_kind_once() {
        for (n, kind) in KINDS.into_iter().enumerate() {
            assert_eq!(usize::from(kind.draw()), n + 1);
            assert_eq!(Kind::of_draw(kind.draw()), Some(kind));
        }
        assert_eq!(Kind::of_draw(0), None);
        assert_eq!(Kind::of_draw(7), None);
        let mut ids = KINDS.map(Kind::dict_id);
        ids.sort();
        assert!(ids.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn the_shares_name_each_kind_once_and_sum_to_100() {
        assert_eq!(SHARES.map(|(kind, _)| kind), KINDS);
        assert_eq!(SHARES.iter().map(|&(_, share)| share).sum::<u32>(), 100);
        assert!(SHARES.iter().all(|&(_, share)| share > 0));
    }
}
