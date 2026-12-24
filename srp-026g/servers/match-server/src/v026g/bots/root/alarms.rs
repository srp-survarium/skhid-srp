//! How alarmed a mission's groups are, for the story, which asks it (`missions::run::World`), and what their men do that the players are
//! told of (`missions::tell`).

use mission::words::{Alarm, Alert};

use super::super::think::alert::Did;
use super::super::view::Place;
use super::super::{Bot, Bots};

impl Bots {
    /// What the men of the groups have done since the last call.
    pub(crate) fn take_done(&mut self) -> Vec<Did> {
        self.bots.iter_mut().flatten().flat_map(|bot| bot.features.alert.take_done()).collect()
    }

    /// How sure of somebody the group of the bot at `place` is at `now` of the match's clock: its alarm or its most aware man who lives,
    /// whichever is higher. A man whose gun still comes up only looks. None: he is no man of a group on watch.
    #[cfg_attr(not(test), expect(dead_code, reason = "a mission that asks it is not played yet"))]
    pub(crate) fn alert_of(&self, place: Place, now: u32) -> Option<Alert> {
        let bot = self.bots.get(place)?.as_ref()?;
        let watch = self.sides.of(bot.scope()).features.alert.as_ref()?;
        let lives = |mate: &&Bot| mate.scope() == bot.scope() && self.tracker.is_alive(mate.place);
        let mates = self.bots.iter().flatten().filter(lives);
        Some(watch.alert(mates.map(|mate| &mate.features.alert), now))
    }

    /// The highest that the group of the bot at `place` has been told in the match. A man who was stopped before he told anybody has not
    /// moved it. None: as for [`Self::alert_of`].
    #[cfg_attr(not(test), expect(dead_code, reason = "a mission that asks it is not played yet"))]
    pub(crate) fn was_alarmed(&self, place: Place) -> Option<Alarm> {
        let bot = self.bots.get(place)?.as_ref()?;
        Some(self.sides.of(bot.scope()).features.alert.as_ref()?.was_alarmed())
    }
}
