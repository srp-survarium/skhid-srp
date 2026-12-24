//! Who killed whom, as a match's rules count it (0.26g `kd_stats_rule`, 0x3237E0, and `tdm_rule_core`, 0x31614E), and what the
//! kill feed shows of it.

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

/// What the kill feed says of a death beside who killed whom, by its number there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cause {
    Other = 0,
    Headshot = 1,
    /// Nobody else had a hand in it.
    Alone = 3,
}

impl Cause {
    pub fn of(by_another: bool, headshot: bool) -> Cause {
        match (by_another, headshot) {
            (false, _) => Cause::Alone,
            (true, true) => Cause::Headshot,
            (true, false) => Cause::Other,
        }
    }
}

/// How a bullet came to whom it killed: how often it glanced off, and how often it changed its way at all, as it does when it
/// goes through something too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub ricochets: u8,
    pub changes: u32,
}

/// What of the parts of a body that a death hangs on is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Left {
    pub pain: f32,
    pub body: f32,
    pub head: f32,
}

/// What else the kill feed shows of a death (docs/notes/kill-feed-icons.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub wall: bool,
    pub ricochet: bool,
    /// They bore no more pain, and nothing else killed them.
    pub pain: bool,
}

impl Marks {
    /// `way` is that of another's bullet, if one killed them.
    pub fn of(way: Option<Way>, left: Left) -> Marks {
        let ricochet = way.is_some_and(|way| way.ricochets > 0);
        Marks {
            wall: !ricochet && way.is_some_and(|way| way.changes > 0),
            ricochet,
            pain: left.pain <= 0.0 && left.body > 0.0 && left.head > 0.0,
        }
    }

    pub fn bits(self) -> u8 {
        u8::from(self.wall) | u8::from(self.pain) << 1 | u8::from(self.ricochet) << 2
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

    #[test]
    fn a_death_is_marked_by_how_it_came() {
        assert_eq!([(false, true), (true, true), (true, false)].map(|(another, head)| Cause::of(another, head) as u8), [3, 1, 0]);
        let whole = Left { pain: 1.0, body: 1.0, head: 1.0 };
        let way = |ricochets, changes| Some(Way { ricochets, changes });
        assert_eq!([None, way(0, 0), way(0, 2), way(1, 2)].map(|way| Marks::of(way, whole).bits()), [0, 0, 1, 4]);
        let of_pain = Left { pain: 0.0, ..whole };
        assert_eq!([of_pain, Left { body: 0.0, ..of_pain }].map(|left| Marks::of(way(0, 1), left).bits()), [3, 1]);
    }
}
