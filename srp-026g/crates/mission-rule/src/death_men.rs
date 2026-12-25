//! Who a death's two men were when it happened. A body is lent to one man after another, and a game may tell of a death
//! after the body is another's: one that has run seconds of its match in a frame. So the world's event of the death
//! takes the two characters with it, and whatever is told of it later asks the event, not the state of that time.

use crate::command::CharacterRow;
use crate::state::State;
use match_place::Place;

/// The characters of the bodies of a death, as they were worn at its time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeathMen {
    /// None for a player, and for a place that no man has had.
    pub victim: Option<CharacterRow>,
    pub killer: Option<CharacterRow>,
}

impl DeathMen {
    /// The two bytes that an event keeps them in, the victim's first. 0 is nobody, as in a new event.
    pub fn marks(self) -> [u8; 2] {
        [self.victim, self.killer].map(|man| man.map_or(0, |row| row.get() + 1))
    }

    pub fn of_marks(marks: [u8; 2]) -> DeathMen {
        let [victim, killer] = marks.map(|mark| mark.checked_sub(1).and_then(CharacterRow::new));
        DeathMen { victim, killer }
    }
}

impl State {
    /// Who the men at the places `victim` and `killer` are now, asked at the time of the death. With no killer the
    /// victim stands for him, as in the game's line of such a death.
    pub fn death_men(&self, victim: Place, killer: Option<Place>) -> DeathMen {
        DeathMen { victim: self.wears(victim), killer: self.wears(killer.unwrap_or(victim)) }
    }
}
