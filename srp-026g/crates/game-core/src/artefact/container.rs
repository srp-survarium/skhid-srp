//! A container of an anomaly, in which an artefact grows until a player searches it out (0.26g `artefact_container_core`,
//! 0x31C530 to 0x31C9A0).

use engine_math::ceil;

use super::State;
use crate::modifiers::{Modifier, Modifiers};

/// Who searches a container, to a player who asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Searched {
    ByNobody,
    ByThemselves,
    ByOthers,
}

/// Where a player who asks would put an artefact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// In a container of their own, which gives up the one it has if every other has one,
    Container,
    /// if they have any,
    None,
    /// and carry no battery.
    Battery,
}

/// What a container has for a player who asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Nothing,
    /// An artefact that they can search out,
    Artefact,
    /// or one that they have no container for.
    NoRoom,
}

/// `room` is asked only of who could take what is there: the container is not another's to search and holds a grown one.
pub fn offer(searched: Searched, holds: Option<State>, room: impl FnOnce() -> Room) -> Offer {
    match (searched, holds) {
        (Searched::ByNobody | Searched::ByThemselves, Some(State::Grown)) => match (searched, room()) {
            (_, Room::Container) => Offer::Artefact,
            (Searched::ByNobody, Room::None) => Offer::NoRoom,
            _ => Offer::Nothing,
        },
        _ => Offer::Nothing,
    }
}

/// How far a search is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Search {
    /// It goes on: which share of it is done.
    GoesOn(f32),
    Over,
}

/// A search that has gone on for some time, ms, of the time that its config says.
pub fn search(kit: &impl Modifiers, config: u32, passed: u32) -> Search {
    let takes = ceil(kit.applied(Modifier::ArtefactSearchTime, config as f32)) as u32;
    if passed < takes { Search::GoesOn(passed as f32 / takes as f32) } else { Search::Over }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_player_at_a_time_searches_for_a_grown_one() {
        let grown = Some(State::Grown);
        assert_eq!(offer(Searched::ByNobody, grown, || Room::Container), Offer::Artefact);
        assert_eq!(offer(Searched::ByThemselves, grown, || Room::Container), Offer::Artefact);
        assert_eq!(offer(Searched::ByOthers, grown, || Room::Container), Offer::Nothing);
        assert_eq!(offer(Searched::ByNobody, Some(State::Growing), || Room::Container), Offer::Nothing);
        assert_eq!(offer(Searched::ByNobody, None, || Room::Container), Offer::Nothing);
    }

    #[test]
    fn who_has_no_container_is_told_so_before_a_search() {
        let grown = Some(State::Grown);
        assert_eq!(offer(Searched::ByNobody, grown, || Room::None), Offer::NoRoom);
        assert_eq!(offer(Searched::ByThemselves, grown, || Room::None), Offer::Nothing);
        assert_eq!(offer(Searched::ByNobody, grown, || Room::Battery), Offer::Nothing);
    }
}
