//! Who of the bots goes calmly, for the match to tell the games, and what the games were told, for the bots' own reckoning
//! (docs/notes/calm_walk.md).

use std::time::Duration;

use mission_rule::CalmPace;

use super::super::alert::{Around, ArmSignal, Time};
use super::super::kin::forward;
use super::super::plays::duty::Duty;
use super::super::reflex::WeaponKind;
use super::super::side::Part;
use super::super::view::{MatchView, Place, PlaceView};
use super::super::{Bot, Bots};

/// The fastest at which anybody still goes calmly, m/s: a player's plain walk, 3.71, and the calm jog's own pace, with
/// room for what a world's two feet measure; a sprint is well above it.
const CALM_JOG_MPS: f32 = 4.0;

impl Bots {
    /// The bots whom the games show otherwise than they go from now on, each with how he goes calmly now, if he does.
    pub(crate) fn calm_to_tell(&self) -> Vec<(Place, Option<CalmPace>)> {
        let bots = self.bots.iter().flatten().map(|bot| (bot.place, self.calm_pace(bot)));
        let is_news = |&(place, calm): &(Place, Option<CalmPace>)| self.tracker.body(place).is_some_and(|body| body.told_calm() != calm);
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
            let beside_m = tuning.calm_beside_m.get();
            let beside = view.places.iter().filter(|one| is_player_of(me, one) && me.feet.distance_xz(one.feet) <= beside_m);
            let around = Around {
                danger: fight || of_enemies().any(|track| is_near(track.at)) || bot.features.alert.hunters().iter().any(|&at| is_near(at)),
                sensed_ms: of_enemies().map(|track| track.time).max(),
                calm_paced: has_calm_gait(me) && beside.into_iter().all(has_calm_gait),
                gestures: bot.features.alert.gestures.plays(now) || bot.features.alert.gestures.wanted(now).is_some(),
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

    /// The friends of the players who give a signal now: the games have them calm, and a player is near and before them.
    pub(crate) fn signals_to_make(&self, view: &MatchView) -> Vec<(Place, ArmSignal)> {
        let now = Time::of_clock(view.clock);
        let signals = self.bots.iter().flatten().filter_map(|bot| {
            let signal = bot.features.alert.gestures.wanted(now)?;
            let me = view.place(bot.place)?;
            let [ahead_x, ahead_z] = forward(me.yaw);
            let near_m = self.sides.tuning_of(bot.scope()).alert.signal_m.get();
            let is_before_him = |player: &PlaceView| {
                let (x, z) = (player.feet.x - me.feet.x, player.feet.z - me.feet.z);
                let away_m = x.hypot(z);
                away_m <= near_m && x * ahead_x + z * ahead_z >= away_m * BEFORE_HIM
            };
            let has_a_player = view.places.iter().filter(|one| is_player_of(me, one)).any(is_before_him);
            (has_a_player && self.is_told_calm(bot.place)).then_some((bot.place, signal))
        });
        signals.collect()
    }

    pub(crate) fn is_told_calm(&self, place: Place) -> bool {
        self.tracker.body(place).is_some_and(|body| body.told_calm().is_some())
    }

    /// The games have been told to play a gesture of the bot at `place`, which lasts until `until` of the match's clock.
    pub(crate) fn plays_a_gesture(&mut self, place: Place, now: u32, until: u32) {
        if let Some(bot) = &mut self.bots[place] {
            let gestures = &mut bot.features.alert.gestures;
            if gestures.wanted(Time::of_clock(now)).is_some() {
                gestures.has_signalled(Time::of_clock(now));
            }
            gestures.plays_until(Time::of_clock(until));
        }
    }

    pub(crate) fn gives_a_signal_up(&mut self, place: Place) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.gestures.gives_up();
        }
    }

    /// A man of a group goes calmly as long as nothing worries them, a friend of the players while he is at ease, if he can
    /// with his weapon.
    fn calm_pace(&self, bot: &Bot) -> Option<CalmPace> {
        let of_a_group = self.sides.of(bot.scope()).features.alert.as_ref().is_some_and(|watch| watch.leaves_calm(&bot.features.alert));
        let is_calm = of_a_group || bot.features.alert.is_at_ease();
        let holds = || bot.weapon(&self.features.weapons, self.sides.tuning_of(bot.scope()));
        // Who lies in wait is down behind his gun, and no calm man.
        let lies = bot.playing.duty.as_ref().is_some_and(Duty::lies_in_wait);
        (is_calm && !lies && holds().is_some_and(suits_a_calm_man)).then(|| self.gait_of(bot))
    }

    /// A friend with far to go jogs, and jogs on until he is there; whoever else is calm walks.
    fn gait_of(&self, bot: &Bot) -> CalmPace {
        let far_m = self.sides.tuning_of(bot.scope()).alert.calm_jog_from_m.get();
        let jogs = self.tracker.body(bot.place).is_some_and(|body| body.told_calm() == Some(CalmPace::Jog));
        gait(bot.features.alert.to_go_m(), jogs, far_m)
    }

    /// The games have been told so of the bot at `place`, for the tick `from` and those after it.
    pub(crate) fn tell_calm(&mut self, place: Place, from: u32, calm: Option<CalmPace>) {
        self.tracker.tell_calm(place, from, calm);
    }
}

/// A player is before a man who looks his way within 60 degrees of him: the cosine.
const BEFORE_HIM: f32 = 0.5;

/// Whether this is a living player of the man's side.
fn is_player_of(man: &PlaceView, one: &PlaceView) -> bool {
    one.side == man.side && one.part == Part::Whole && one.alive
}

/// The only calm gait that a man who goes with the players can use is the one for standing: the calm walk is too slow for them.
fn has_calm_gait(man: &PlaceView) -> bool {
    !man.crouched() && man.speed() <= CALM_JOG_MPS
}

/// The calm gait of a man with this way before him, who `jogs` already or does not.
fn gait(to_go_m: Option<f32>, jogs: bool, far_m: f32) -> CalmPace {
    match to_go_m {
        Some(left_m) if jogs || left_m > far_m => CalmPace::Jog,
        _ => CalmPace::Walk,
    }
}

/// The arms of the calm clips are a rifle's: with a pistol his left arm would fold back at the elbow.
fn suits_a_calm_man(weapon: WeaponKind) -> bool {
    weapon != WeaponKind::Pistol
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_man_with_far_to_go_jogs_until_he_is_there_and_one_who_is_near_walks() {
        for (to_go_m, jogs, pace) in [
            (None, false, CalmPace::Walk),
            (Some(3.0), false, CalmPace::Walk),
            (Some(12.0), false, CalmPace::Jog),
            (Some(3.0), true, CalmPace::Jog),
            (None, true, CalmPace::Walk),
        ] {
            assert_eq!(gait(to_go_m, jogs, 8.0), pace, "{to_go_m:?} to go, jogs: {jogs}");
        }
    }
}
