//! Who of the bots goes calmly, for the match to tell the games, and what the games were told, for the bots' own reckoning
//! (docs/notes/calm_walk.md).

use std::time::Duration;

use super::super::alert::{Around, Time};
use super::super::drive::STANDS_MPS;
use super::super::reflex::WeaponKind;
use super::super::side::Part;
use super::super::view::{MatchView, Place, PlaceView};
use super::super::{Bot, Bots};

impl Bots {
    /// The bots whom the games show otherwise than they go from now on, each with whether he goes calmly now.
    pub(crate) fn calm_to_tell(&self) -> Vec<(Place, bool)> {
        let bots = self.bots.iter().flatten().map(|bot| (bot.place, self.goes_calmly(bot)));
        let is_news = |&(place, calm): &(Place, bool)| self.tracker.body(place).is_some_and(|body| body.is_told_calm() != calm);
        bots.filter(is_news).collect()
    }

    /// Each man who goes with the players sees whether he can be at ease. A step of every poll, after their fight.
    pub(in super::super) fn friends_take_their_ease(&mut self, view: &MatchView) {
        let fight = self.features.squad_fight.goes_on();
        let now = Time::of_clock(view.clock);
        for bot in self.bots.iter_mut().flatten().filter(|bot| bot.features.alert.is_with_the_players()) {
            let Some(me) = view.place(bot.place) else {
                continue;
            };
            let tuning = &self.sides.tuning_of(bot.scope()).alert;
            let is_near = |at| me.feet.distance_xz(at) <= tuning.calm_enemy_m.get();
            let is_enemy = |who: Place| view.enemies_of(bot.side).any(|enemy| enemy.place == who);
            let of_enemies = || bot.memory.tracks().iter().filter(|track| is_enemy(track.who));
            let beside = view.places.iter().filter(|one| {
                one.side == me.side && one.part == Part::Whole && one.alive && me.feet.distance_xz(one.feet) <= tuning.calm_beside_m.get()
            });
            let around = Around {
                danger: fight || of_enemies().any(|track| is_near(track.at)) || bot.features.alert.hunters().iter().any(|&at| is_near(at)),
                sensed_ms: of_enemies().map(|track| track.time).max(),
                all_stand: has_calm_gait(me) && beside.into_iter().all(has_calm_gait),
            };
            let settles = Duration::from_secs_f32(tuning.calm_settles_s.get());
            bot.features.alert.takes_stock(now, around, settles);
        }
    }

    /// `held`: the bot with whom a player talks, and that player, by their places. Every other bot talks with nobody.
    pub(crate) fn talks_with(&mut self, held: Option<(Place, Place)>) {
        for bot in self.bots.iter_mut().flatten() {
            bot.features.alert.talks_with = held.filter(|&(man, _)| man == bot.place).map(|(_, player)| player);
        }
    }

    /// A man of a group does as long as nothing worries them, a friend of the players while he is at ease, if he can with his
    /// weapon.
    fn goes_calmly(&self, bot: &Bot) -> bool {
        let of_a_group = self.sides.of(bot.scope()).features.alert.as_ref().is_some_and(|watch| watch.leaves_calm(&bot.features.alert));
        let is_calm = of_a_group || bot.features.alert.is_at_ease();
        let holds = || bot.weapon(&self.features.weapons, self.sides.tuning_of(bot.scope()));
        is_calm && holds().is_some_and(suits_a_calm_man)
    }

    /// The games have been told so of the bot at `place`, for the tick `from` and those after it.
    pub(crate) fn tell_calm(&mut self, place: Place, from: u32, calm: bool) {
        self.tracker.tell_calm(place, from, calm);
    }
}

/// The only calm gait that a man who goes with the players can use is the one for standing: the calm walk is too slow for them.
fn has_calm_gait(man: &PlaceView) -> bool {
    !man.crouched() && man.speed() <= STANDS_MPS
}

/// The arms of the calm clips are a rifle's: with a pistol his left arm would fold back at the elbow.
fn suits_a_calm_man(weapon: WeaponKind) -> bool {
    weapon != WeaponKind::Pistol
}
