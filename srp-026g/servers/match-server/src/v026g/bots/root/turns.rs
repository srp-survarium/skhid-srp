//! The turns that the story tells a man of the mission to make ([`super::super::alert::Turns`]), for all the bots.

use std::time::Duration;

use mission::Name;

use super::super::Bots;
use super::super::alert::{Faced, Time, Turns};
use super::super::drive::STANDS_MPS;
use super::super::view::{MatchView, Place};

impl Bots {
    /// Each man whom the story has turned sees where he is to look now. A step of every poll, after the poses. A trouble ends
    /// every such turn: an alarm of his group, or for a friend of the players their fight.
    pub(in super::super) fn men_turn_as_told(&mut self, view: &MatchView) {
        let now = Time::of_clock(view.clock);
        let fight = self.features.squad_fight.goes_on();
        // A place that no bot has is a player's.
        let has_a_bot: Vec<bool> = self.bots.iter().map(Option::is_some).collect();
        for (place, &is_bot) in has_a_bot.iter().enumerate() {
            let turned = self.bots[place].as_ref().filter(|bot| is_bot && !bot.features.alert.turns.is_told_nothing());
            let Some(is_with_the_players) = turned.map(|bot| bot.features.alert.is_with_the_players()) else {
                continue;
            };
            let is_troubled = self.is_at_ease(place, view.clock) == Some(false) || fight && is_with_the_players;
            let Some(bot) = self.bots[place].as_mut() else { continue };
            match view.place(place).filter(|me| me.alive && !is_troubled) {
                Some(me) => {
                    let stands = me.speed() <= STANDS_MPS;
                    bot.features.alert.turns.go_on(me, view, now, stands, &|other| has_a_bot.get(other) != Some(&true));
                }
                None => bot.features.alert.turns = Turns::default(),
            }
        }
    }

    /// The man at `place` is to face this for as long as he stands where he stands.
    pub(crate) fn faces(&mut self, place: Place, to: Faced) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.turns.face(to);
        }
    }

    /// The man at `place` is to turn to this and then make the gesture, which lasts `lasts`. `now`: the match's clock.
    pub(crate) fn points(&mut self, place: Place, to: Faced, gesture: Name, now: u32, lasts: Duration) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.turns.point(to, gesture, Time::of_clock(now), lasts);
        }
    }

    /// What the man at `place` was told to face is done with.
    pub(crate) fn unfaces(&mut self, place: Place) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.turns.unface();
        }
    }

    /// The gestures that those who were to point make now, each with the man's place.
    pub(crate) fn gestures_due(&mut self, view: &MatchView) -> Vec<(Place, Name)> {
        let now = Time::of_clock(view.clock);
        let due = self.bots.iter_mut().flatten().filter_map(|bot| {
            let me = view.place(bot.place)?;
            Some((bot.place, bot.features.alert.turns.gesture_due(me, view, now)?))
        });
        due.collect()
    }
}
