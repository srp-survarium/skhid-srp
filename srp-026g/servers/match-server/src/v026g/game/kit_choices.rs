//! The kit each place chose last, for a game that loads while the place is out of the match.
//!
//! A game works a place's next kit out of the kit choices (0xF3) it was sent for it. A world holds
//! the next kit of the places that are in the match and none of the others ([`outside_a_world`]
//! note), so a game that starts from a world has the lowest kit for a place that is out, where the
//! games that were there have its choice; when the player came back, each game spawned its
//! own. So a loading game gets the last choice of every place that is out in its world, ahead of
//! the world and as any kit choice is relayed, stamped a tick after the world. The game reads it at
//! the place's entry (client patch 424).
//!
//! A game without that patch keeps the choice in the same list and reads it a tick later than the
//! spawn: the player is in the wrong kit there for that life, as before, and in the right one from
//! the next.
//!
//! [`outside_a_world`]: ../../../../../docs/notes/outside_a_world.md

use super::*;
use survarium::v026g::match_msgs::static_info::KIT_USABLE;
use technical_skills::dead_mans_switch::ProfileInput;

/// A kit choice as the games have it: its tick and the kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    at: u32,
    kit: u8,
}

/// By place, the newest choice of a kit it has.
#[derive(Debug, Default)]
pub(super) struct KitChoices {
    newest: Vec<Option<Choice>>,
}

impl KitChoices {
    fn note(&mut self, place: usize, choice: Choice) {
        if self.newest.len() <= place {
            self.newest.resize(place + 1, None);
        }
        // Of two for one tick a game keeps the first (0x1FB808..0x1FB82D).
        if self.newest[place].is_none_or(|known| known.at < choice.at) {
            self.newest[place] = Some(choice);
        }
    }

    fn of(&self, place: usize) -> Option<Choice> {
        self.newest.get(place).copied().flatten()
    }
}

impl Game {
    /// Something of the place `index` is relayed for the tick `at`: kept if it chooses a kit the
    /// place has (the games keep the kit they had for any other, 0x3217C8..0x3217D3).
    pub(super) fn note_choice(&mut self, index: usize, what: &Relayed, at: u32) {
        if let Relayed::Profile { value, .. } = *what
            && let ProfileInput::Kit(kit) = ProfileInput::parse(value)
            && self.formed.profiles.get(index).is_some_and(|profile| {
                profile.kits.get(usize::from(kit)).is_some_and(|kit| kit.state == KIT_USABLE)
            })
        {
            self.kit_choices.note(index, Choice { at, kit });
        }
    }

    /// What the game at `index`, which starts from the world of `time`, is sent for the other
    /// places that are out of it: their last kit choices, for the tick after the world. A choice
    /// after the world is among the inputs since.
    pub(super) fn choices_of_places_out(&self, index: usize, time: u32) -> Vec<ServerMessage> {
        let out = |place: usize| {
            self.events
                .iter()
                .rev()
                .find(|(at, who, _)| *who == place && *at <= time)
                .is_some_and(|(_, _, entered)| !entered)
        };
        (0..self.formed.places.len())
            .filter(|&place| place != index && out(place))
            .filter_map(|place| {
                let choice = self.kit_choices.of(place).filter(|choice| choice.at <= time)?;
                let what = Relayed::Profile { tick: tick_byte(time + TICK_MS), value: choice.kit };
                Some(relay(place, &what))
            })
            .collect()
    }
}
