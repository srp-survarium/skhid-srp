//! Who of the bots goes calmly, for the match to tell the games, and what the games were told, for the bots' own reckoning
//! (docs/notes/calm_walk.md).

use super::super::reflex::WeaponKind;
use super::super::view::Place;
use super::super::{Bot, Bots};

impl Bots {
    /// The bots whom the games show otherwise than they go from now on, each with whether he goes calmly now.
    pub(crate) fn calm_to_tell(&self) -> Vec<(Place, bool)> {
        let bots = self.bots.iter().flatten().map(|bot| (bot.place, self.goes_calmly(bot)));
        let is_news = |&(place, calm): &(Place, bool)| self.tracker.body(place).is_some_and(|body| body.is_told_calm() != calm);
        bots.filter(is_news).collect()
    }

    /// A man of a group does as long as nothing worries them, if he can with his weapon.
    fn goes_calmly(&self, bot: &Bot) -> bool {
        let is_calm = self.sides.of(bot.scope()).features.alert.as_ref().is_some_and(|watch| watch.leaves_calm(&bot.features.alert));
        let holds = || bot.weapon(&self.features.weapons, self.sides.tuning_of(bot.scope()));
        is_calm && holds().is_some_and(suits_a_calm_man)
    }

    /// The games have been told so of the bot at `place`, for the tick `from` and those after it.
    pub(crate) fn tell_calm(&mut self, place: Place, from: u32, calm: bool) {
        self.tracker.tell_calm(place, from, calm);
    }
}

/// The arms of the calm clips are a rifle's: with a pistol his left arm would fold back at the elbow.
fn suits_a_calm_man(weapon: WeaponKind) -> bool {
    weapon != WeaponKind::Pistol
}
