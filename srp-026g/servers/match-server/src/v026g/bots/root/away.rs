//! A man of a mission who leaves the match alive, and comes back later: who may go, and what he still knows when he does.

use super::super::plays::Running;
use super::super::remembered::Remembered;
use super::super::view::Place;
use super::super::{Bot, Bots};

impl Bots {
    /// The man at `place` has been set down elsewhere ([`Bot::set_down`](super::bot::Bot::set_down)).
    pub(crate) fn set_down(&mut self, place: Place) {
        if let Some(bot) = self.bots[place].as_mut() {
            bot.set_down();
        }
    }

    /// Whether the man at `place` can leave the match without anybody noticing a change in him or in others: he is a man of a group
    /// who lives, has all that he came with and nothing on, knows of no enemy, and nobody looks for him. `now`: the match's clock.
    pub(crate) fn can_give_up(&self, place: Place, now: u32) -> bool {
        let Some(bot) = self.bots.get(place).and_then(Option::as_ref).filter(|_| self.tracker.is_alive(place)) else {
            return false;
        };
        let is_looked_for = |other: &Bot| {
            let waits = other.features.alert.man().is_some_and(|man| man.waits_for_mate(place));
            waits || other.memory.tracks().iter().any(|track| track.who == place)
        };
        bot.features.alert.has_nothing_on()
            && bot.is_as_it_came()
            && bot.memory.tracks().is_empty()
            && !self.is_raised(place, now)
            && !self.bots.iter().flatten().any(is_looked_for)
    }

    /// What the man at `place` knows, to be given back to him by [`Bots::recalls`] when he comes back.
    pub(crate) fn remembers(&self, place: Place) -> Option<Remembered> {
        let bot = self.bots.get(place)?.as_ref()?;
        let round = match bot.playing.running.as_ref() {
            Some(Running::Round(state)) => Some(state.resume()),
            _ => bot.playing.resumes.clone(),
        };
        Some(Remembered { man: bot.features.alert.man()?.clone(), round })
    }

    /// The man at `place`, who has just been seated there, is the one who knew this.
    pub(crate) fn recalls(&mut self, place: Place, remembered: Remembered) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.is_again(remembered.man);
            bot.playing.resumes = remembered.round;
        }
    }
}
