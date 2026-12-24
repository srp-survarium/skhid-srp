//! Who killed whom, as a match's rules count it (0.26g `kd_stats_rule`, 0x3237E0, and `tdm_rule_core`, 0x31614E).

use crate::statistics::Team;

/// Who killed a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Killer {
    Nobody,
    Themselves,
    OfTeam(Team),
}

impl Killer {
    /// Whether they have a kill for a player of `team`.
    pub fn has_a_kill(self, team: Team) -> bool {
        matches!(self, Killer::OfTeam(own) if own != team)
    }

    pub fn is_teammate(self, team: Team) -> bool {
        self == Killer::OfTeam(team)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_other_side_gives_a_kill() {
        assert!(Killer::OfTeam(Team(1)).has_a_kill(Team(0)));
        for killer in [Killer::OfTeam(Team(0)), Killer::Themselves, Killer::Nobody] {
            assert!(!killer.has_a_kill(Team(0)), "{killer:?}");
        }
    }
}
