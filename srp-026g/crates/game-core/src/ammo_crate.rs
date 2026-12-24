//! An ammo crate of a map, which fills up what a player carries from what they own (0.26g `resupply_zone_core`, 0x2F8080 to
//! 0x2F81C6).

/// The team of a crate that everybody can use.
const ANYBODYS: u32 = 2;

/// Whether a crate of one team serves a player of another or the same.
pub fn serves(crates: u32, players: u32) -> bool {
    crates == ANYBODYS || crates == players
}

/// What a crate has for a player whom it serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Something that they carry less of than they could.
    Supplies,
    /// They own no more of what they lack.
    NothingLeft,
    /// They lack nothing.
    Full,
}

impl Offer {
    /// What the game's inventory says of a player's things.
    pub fn parse(word: u32) -> Option<Self> {
        match word {
            0 => Some(Offer::Supplies),
            1 => Some(Offer::NothingLeft),
            2 => Some(Offer::Full),
            _ => None,
        }
    }
}

/// How far a player is with a crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filling {
    /// Which share of it is done.
    GoesOn(f32),
    Over,
}

/// A player has been at a crate for some time, ms, of the time that it takes.
pub fn filling(passed: u32, takes: u32) -> Filling {
    if passed < takes { Filling::GoesOn(passed as f32 / takes as f32) } else { Filling::Over }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_serves_its_team_or_everybody() {
        assert!(serves(0, 0) && serves(1, 1) && serves(2, 0) && serves(2, 1));
        assert!(!serves(0, 1) && !serves(1, 0));
        // Three is the team of a crate that has read no config.
        assert!(!serves(3, 0) && !serves(3, 1));
    }

    #[test]
    fn it_takes_its_time() {
        assert_eq!(filling(750, 3000), Filling::GoesOn(0.25));
        assert_eq!(filling(3000, 3000), Filling::Over);
        assert_eq!(filling(0, 0), Filling::Over);
    }
}
