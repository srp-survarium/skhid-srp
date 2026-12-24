//! Team Deathmatch (0.26g `tdm_rule_core`, 0x316090 to 0x316627): a team has so many tickets, and a death costs one. With
//! none left the team's dead stay dead, and with nobody alive then the match ends.

use engine_math::GameTime;

use crate::kills::Killer;
use crate::statistics::{Place, Team};

/// One of the match's two teams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Side {
    First,
    Second,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::First, Side::Second];

    pub fn of(team: Team) -> Option<Side> {
        Side::BOTH.into_iter().find(|&side| side as u32 == team.0)
    }
}

/// Who is ahead at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Leader {
    First,
    Second,
    Neither,
}

/// How long who is left goes on after the other team is gone, ms. Nothing hurts them.
pub const LAST_MOMENTS: u32 = 3_000;

/// What the match is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tickets {
    pub left: [u16; 2],
    /// The places that have not died for good, a bit each.
    pub alive: u32,
    /// The places in the match, a bit each. Who died for good and then left stays among them.
    pub in_match: u32,
}

impl Tickets {
    pub fn enter(&mut self, place: Place) {
        self.alive |= place.bit();
        self.in_match |= place.bit();
    }

    pub fn leave(&mut self, place: Place) {
        if self.is_alive(place) {
            self.in_match &= !place.bit();
        }
        self.alive &= !place.bit();
    }

    /// A death of `side`. Whether nobody of it comes back any more.
    pub fn death(&mut self, victim: Place, side: Side, killer: Killer) -> bool {
        let left = &mut self.left[side as usize];
        if *left == 0 {
            self.alive &= !victim.bit();
        } else if !killer.is_teammate(Team(side as u32)) {
            *left -= 1;
        }
        *left == 0
    }

    pub fn is_alive(&self, place: Place) -> bool {
        self.alive & place.bit() != 0
    }

    /// Who is ahead, with so many of each team alive.
    pub fn leader(&self, alive: [u8; 2]) -> Leader {
        let ahead = |[first, second]: [u16; 2]| match first.cmp(&second) {
            core::cmp::Ordering::Greater => Leader::First,
            core::cmp::Ordering::Less => Leader::Second,
            core::cmp::Ordering::Equal => Leader::Neither,
        };
        if self.left == [0, 0] { ahead(alive.map(u16::from)) } else { ahead(self.left) }
    }

    /// When the match ends, once a team is gone.
    pub fn end(&self, alive: [u8; 2], now: GameTime) -> Option<GameTime> {
        let gone = |side: Side| self.left[side as usize] == 0 && alive[side as usize] == 0;
        Side::BOTH.into_iter().any(gone).then(|| now.after(LAST_MOMENTS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(place: u8) -> Place {
        Place::new(place).unwrap()
    }

    #[test]
    fn a_teammate_costs_no_ticket() {
        let mut tickets = Tickets { left: [2, 5], alive: 0b11, in_match: 0b11 };
        assert!(!tickets.death(place(0), Side::First, Killer::OfTeam(Team(0))));
        assert!(!tickets.death(place(0), Side::First, Killer::OfTeam(Team(1))));
        assert!(tickets.death(place(0), Side::First, Killer::Themselves), "the last one");
        assert_eq!((tickets.left, tickets.alive), ([0, 5], 0b11));
        assert!(tickets.death(place(0), Side::First, Killer::OfTeam(Team(0))));
        assert_eq!((tickets.left, tickets.alive), ([0, 5], 0b10), "dead for good, whoever did it");
    }

    #[test]
    fn who_is_ahead() {
        let of = |left, alive| Tickets { left, alive: 0, in_match: 0 }.leader(alive);
        assert_eq!(of([3, 2], [0, 9]), Leader::First);
        assert_eq!(of([2, 2], [0, 9]), Leader::Neither);
        assert_eq!(of([0, 0], [0, 9]), Leader::Second);
        assert_eq!(of([0, 0], [4, 4]), Leader::Neither);
    }

    #[test]
    fn a_match_ends_when_a_team_is_gone() {
        let tickets = Tickets { left: [0, 4], alive: 0, in_match: 0 };
        assert_eq!(tickets.end([1, 0], GameTime(50)), None);
        assert_eq!(tickets.end([0, 3], GameTime(50)), Some(GameTime(3_050)));
    }

    #[test]
    fn who_leaves_dead_is_still_in_the_match() {
        let mut tickets = Tickets { left: [0, 0], alive: 0, in_match: 0 };
        for place in Place::all().take(3) {
            tickets.enter(place);
        }
        tickets.death(place(1), Side::First, Killer::Nobody);
        tickets.leave(place(1));
        tickets.leave(place(2));
        assert_eq!((tickets.alive, tickets.in_match), (0b001, 0b011));
    }
}
