//! How alarmed a mission's groups are, for the story, which asks it (`missions::run::World`), and for the men who go with the players; and
//! what their men do that the players are told of (`missions::tell`).

use std::time::Duration;

use mission::words::{Alarm, Alert};

use super::super::alert::Time;
use super::super::side::Part;
use super::super::think::alert::Did;
use super::super::view::{MatchView, Place, SoundKind};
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

    /// Whoever fires with the players uses his gun while they fight, and only at an enemy who searches or fights himself: he gives nobody
    /// away who has not been noticed. A step of every poll.
    pub(in super::super) fn friends_join_the_fight(&mut self, view: &MatchView) {
        let is_friend = |bot: &&Bot| bot.features.alert.fires_with_the_players();
        let Some((side, scope)) = self.bots.iter().flatten().find(is_friend).map(|bot| (bot.side, bot.scope())) else {
            return;
        };
        let level_of = |place: Place| self.bots.get(place)?.as_ref()?.features.alert.level();
        let foes: Vec<(Place, Alert)> = view.enemies_of(side).filter_map(|foe| Some((foe.place, level_of(foe.place)?))).collect();
        let hunted = foes.iter().any(|&(_, level)| level >= Alert::Searching);
        let unaware: Vec<Place> = foes.into_iter().filter(|&(_, level)| level < Alert::Searching).map(|(foe, _)| foe).collect();

        let is_player = |place: Place| view.place(place).is_some_and(|one| one.side == side && one.part == Part::Whole);
        let fired = view.sounds.iter().filter(|sound| sound.kind == SoundKind::Shot && is_player(sound.from)).map(|sound| sound.time);
        let thrown = view.grenades.iter().filter(|grenade| is_player(grenade.by)).map(|grenade| grenade.press);
        let squad = view.places.iter().filter(|one| one.side == side);
        let hit = squad.filter_map(|one| self.life_hits.get(one.place)?.1.last().copied());
        let lasts = Duration::from_secs_f32(self.sides.tuning_of(scope).alert.squad_fights_s.get());
        let shots = fired.chain(thrown).chain(hit).map(Time::of_clock);
        self.features.squad_fight.step(Time::of_clock(view.clock), shots, hunted, lasts);

        let fight = self.features.squad_fight.goes_on();
        for bot in self.bots.iter_mut().flatten().filter(|bot| bot.features.alert.fires_with_the_players()) {
            bot.features.alert.players_fight(fight);
            bot.reflex.leaves_alone(unaware.clone());
        }
    }
}
