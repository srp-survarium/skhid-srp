//! Who brought a battery to its container (0.26g `victory_item_event_manager`, 0x334810 to 0x335337). The way from the first
//! team's container to the second's is measured from 0 to 1. A player is worth the part of it by which they brought a
//! battery nearer to their own team's container than it had been, and its delivery is shared out by that.

use engine_math::floor;

use crate::statistics::{Cell, Event, Kit, Place, Team};
use crate::tickets::Side;

/// The way between the two teams' containers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    from: [f32; 3],
    along: [f32; 3],
}

impl Way {
    pub fn between(first: [f32; 3], second: [f32; 3]) -> Way {
        Way { from: first, along: core::array::from_fn(|axis| second[axis] - first[axis]) }
    }

    /// How far along it a battery lies when the match begins.
    pub fn starts(&self, at: [f32; 3]) -> f32 {
        let ([x, y, z], [dx, dy, dz]) = (self.along, self.off(at));
        (x * dx + y * dy + z * dz) / self.square()
    }

    /// How far along it something is done with a battery. The sum goes another way round than at the start, which the last
    /// bit can tell.
    pub fn is_at(&self, at: [f32; 3]) -> f32 {
        let ([x, y, z], [dx, dy, dz]) = (self.along, self.off(at));
        (z * dz + x * dx + y * dy) / self.square()
    }

    fn off(&self, at: [f32; 3]) -> [f32; 3] {
        core::array::from_fn(|axis| at[axis] - self.from[axis])
    }

    fn square(&self) -> f32 {
        let [x, y, z] = self.along;
        z * z + y * y + x * x
    }
}

/// How far along the way a team's container is.
fn end(side: Side) -> f32 {
    match side {
        Side::First => 0.0,
        Side::Second => 1.0,
    }
}

/// What a player does with a battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Puts it into their container.
    Put,
    /// Takes it out of one.
    Take,
    /// Sees it first.
    Find,
    /// Picks it up, or lets it fall.
    Other,
}

impl Deed {
    /// By the number the game tells the statistics.
    pub fn of(event: u32) -> Deed {
        match event {
            0 => Deed::Put,
            1 => Deed::Take,
            4 => Deed::Find,
            _ => Deed::Other,
        }
    }
}

/// The places of a match and their teams.
#[derive(Clone, Copy, Debug)]
pub struct Teams {
    pub of: [Team; Place::COUNT],
    /// The match's own number of places.
    pub places: u8,
}

impl Teams {
    fn there(&self) -> impl Iterator<Item = Place> + Clone {
        Place::all().take(usize::from(self.places))
    }

    fn team(&self, place: Place) -> Team {
        self.of[place.index()]
    }
}

/// A battery, since it was last put into a container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    /// How much of the way each player brought it, in each kit.
    pub carried: [[f32; Kit::COUNT]; Place::COUNT],
    /// Where on the way it has been the nearest to each team's container.
    pub nearest: [f32; 2],
    /// Whose container it was put into last.
    pub owner: Option<Team>,
    /// Who saw it first.
    pub finder: Option<Place>,
    /// Who took it out of a container last.
    pub taker: Option<Place>,
}

impl Battery {
    pub const NOT_CARRIED: [[f32; Kit::COUNT]; Place::COUNT] = [[0.0; Kit::COUNT]; Place::COUNT];

    /// Somebody of a team does something with it. `count` hears of each event that is counted for a player, and how often.
    /// Says whether it was delivered.
    pub fn told(
        &mut self,
        deed: Deed,
        cell: Cell,
        side: Side,
        at: impl FnOnce() -> f32,
        teams: &Teams,
        count: &mut impl FnMut(Cell, Event, u16),
    ) -> bool {
        match deed {
            Deed::Find if self.finder.is_none() => {
                count(cell, Event::VictoryItemFound, 1);
                self.finder = Some(cell.place);
                return false;
            }
            Deed::Take => self.taker = Some(cell.place),
            Deed::Put => count(cell, Event::PutVictoryItemInContainer, 1),
            Deed::Find | Deed::Other => {}
        }
        self.brought(cell, side, at());
        if deed != Deed::Put {
            return false;
        }
        let team = teams.team(cell.place);
        if self.is_alone(cell.place, teams) {
            count(cell, Event::SoloDelivery, 1);
        }
        if self.owner.is_some_and(|owner| owner != team) && self.taker == Some(cell.place) {
            count(cell, Event::StolenAndDelivered, 1);
        }
        let event = match self.owner {
            None => Event::BringVictoryItem,
            Some(owner) if owner == team => Event::RecoverVictoryItem,
            Some(_) => Event::StealVictoryItem,
        };
        self.share(event, team, teams, count);
        self.carried = Self::NOT_CARRIED;
        self.nearest = [end(side); 2];
        self.owner = Some(team);
        true
    }

    /// It is there now, by the player's hands.
    fn brought(&mut self, cell: Cell, side: Side, at: f32) {
        let own = side as usize;
        self.nearest[1 - own] = at;
        let was = self.nearest[own];
        let now = match side {
            Side::First => {
                let at = if at > end(side) { at } else { end(side) };
                if was > at { at } else { was }
            }
            Side::Second => {
                let at = if end(side) > at { at } else { end(side) };
                if at > was { at } else { was }
            }
        };
        self.nearest[own] = now;
        let carried = &mut self.carried[cell.place.index()][cell.kit.index()];
        *carried += (was - now).abs();
    }

    /// Whether nobody else of the team brought it any of the way: of one that was in no container yet by who saw it first,
    /// else of the other team's.
    fn is_alone(&self, place: Place, teams: &Teams) -> bool {
        let is_theirs = match self.owner {
            None => self.finder == Some(place),
            Some(owner) => owner != teams.team(place),
        };
        let mates = || teams.there().filter(|&other| other != place && teams.team(other) == teams.team(place));
        is_theirs && !mates().any(|mate| self.carried[mate.index()].iter().any(|&carried| carried > 0.0))
    }

    /// Shares a delivery out, in hundredths, between those of the team who brought it. One that is brought back home is
    /// worth no more than the way the others had carried it off.
    #[expect(clippy::assign_op_pattern, reason = "of two NaNs the original keeps the one that is added")]
    fn share(&self, event: Event, team: Team, teams: &Teams, count: &mut impl FnMut(Cell, Event, u16)) {
        let (mut ours, mut theirs) = (0.0, 0.0);
        for place in teams.there() {
            let sum = if teams.team(place) == team { &mut ours } else { &mut theirs };
            for carried in self.carried[place.index()] {
                *sum = carried + *sum;
            }
        }
        let whole = if self.owner == Some(team) && 1.0 > theirs { theirs } else { 1.0 };
        for place in teams.there().filter(|&place| teams.team(place) == team) {
            for kit in Kit::all() {
                let share = self.carried[place.index()][kit.index()] / ours * whole;
                if share > 0.0 {
                    count(Cell { place, kit }, event, floor(share * 100.0 + 0.5) as u16);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use super::*;

    const FIRST: Team = Team(0);
    const SECOND: Team = Team(1);

    fn teams() -> Teams {
        let mut of = [SECOND; Place::COUNT];
        of[..3].fill(FIRST);
        Teams { of, places: 6 }
    }

    fn new(at: f32) -> Battery {
        Battery { carried: Battery::NOT_CARRIED, nearest: [at; 2], owner: None, finder: None, taker: None }
    }

    /// What is counted when the place does this there.
    fn told(battery: &mut Battery, deed: Deed, place: u8, at: f32) -> Vec<(u8, Event, u16)> {
        let mut counted = Vec::new();
        let side = if place < 3 { Side::First } else { Side::Second };
        battery.told(deed, Cell::new(place, 0).unwrap(), side, || at, &teams(), &mut |cell, event, amount| {
            counted.push((cell.place.get(), event, amount));
        });
        counted
    }

    #[test]
    fn a_way_goes_from_the_first_container_to_the_second() {
        let way = Way::between([10.0, 0.0, 0.0], [30.0, 0.0, 0.0]);
        assert_eq!([10.0, 20.0, 30.0, 50.0].map(|x| way.is_at([x, 5.0, 7.0])), [0.0, 0.5, 1.0, 2.0]);
        assert_eq!(way.starts([25.0, 1.0, 0.0]), 0.75);
    }

    #[test]
    fn a_delivery_is_shared_by_the_way_each_brought_it() {
        let mut battery = new(0.8);
        assert_eq!(told(&mut battery, Deed::Find, 1, 0.8), [(1, Event::VictoryItemFound, 1)]);
        assert_eq!(told(&mut battery, Deed::Other, 1, 0.2), []);
        let all = told(&mut battery, Deed::Put, 0, 0.0);
        assert_eq!(all[0], (0, Event::PutVictoryItemInContainer, 1));
        assert_eq!(all[1..], [(0, Event::BringVictoryItem, 25), (1, Event::BringVictoryItem, 75)]);
        assert_eq!((battery.owner, battery.nearest, battery.carried), (Some(FIRST), [0.0; 2], Battery::NOT_CARRIED));
    }

    #[test]
    fn the_same_way_twice_is_worth_nothing() {
        let mut battery = new(0.5);
        for at in [0.25, 0.875, 0.25] {
            told(&mut battery, Deed::Other, 0, at);
        }
        assert_eq!(battery.carried[0][0], 0.25);
        told(&mut battery, Deed::Other, 4, 0.75);
        assert_eq!(battery.carried[4][0], 0.5);
    }

    #[test]
    fn one_who_steals_it_alone_is_told_so() {
        let mut battery = new(0.0);
        battery.owner = Some(FIRST);
        told(&mut battery, Deed::Take, 4, 0.0);
        let events: Vec<_> = told(&mut battery, Deed::Put, 4, 1.0).into_iter().map(|(_, event, _)| event).collect();
        assert_eq!(events, [Event::PutVictoryItemInContainer, Event::SoloDelivery, Event::StolenAndDelivered, Event::StealVictoryItem]);
    }

    #[test]
    fn one_brought_back_is_worth_as_much_as_it_was_carried_off() {
        let mut battery = new(0.0);
        battery.owner = Some(FIRST);
        told(&mut battery, Deed::Take, 4, 0.0);
        told(&mut battery, Deed::Other, 4, 0.25);
        let all = told(&mut battery, Deed::Put, 0, 0.0);
        assert_eq!(all.last(), Some(&(0, Event::RecoverVictoryItem, 25)));
    }
}
