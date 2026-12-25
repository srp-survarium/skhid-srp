//! Who of the bots goes calmly, for the match to tell the games, and what the games were told, for the bots' own reckoning
//! (docs/notes/calm_walk.md).

use std::time::Duration;

use super::super::alert::{Around, ArmSignal, Posing, Time};
use super::super::drive::STANDS_MPS;
use super::super::kin::forward;
use super::super::plays::sentry::Post;
use super::super::plays::duty::Duty;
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
            let beside_m = tuning.calm_beside_m.get();
            let mut beside = view.places.iter().filter(|one| is_player_of(me, one) && me.feet.distance_xz(one.feet) <= beside_m);
            // He who stays in a pose goes with nobody meanwhile: it matters only that he himself is not on his way.
            let all_stand = if posed_post(bot).is_some() { me.speed() <= STANDS_MPS } else { has_calm_gait(me) && beside.all(has_calm_gait) };
            let around = Around {
                danger: fight || of_enemies().any(|track| is_near(track.at)) || bot.features.alert.hunters().iter().any(|&at| is_near(at)),
                sensed_ms: of_enemies().map(|track| track.time).max(),
                all_stand,
                gestures: bot.features.alert.gestures.plays(now) || bot.features.alert.gestures.wanted(now).is_some(),
            };
            let settles = Duration::from_secs_f32(tuning.calm_settles_s.get());
            bot.features.alert.takes_stock(now, around, settles);
        }
    }

    /// Each man whose post has a pose sees whether he takes it or holds it. A step of every poll, after the friends' ease.
    pub(in super::super) fn men_take_their_poses(&mut self, view: &MatchView) {
        let posing: Vec<(Place, Posing)> = self.bots.iter().flatten().filter_map(|bot| Some((bot.place, self.posing(bot, view)?))).collect();
        for (place, posing) in posing {
            if let Some(bot) = &mut self.bots[place] {
                bot.features.alert.posing = posing;
            }
        }
    }

    /// None: his post has no pose.
    fn posing(&self, bot: &Bot, view: &MatchView) -> Option<Posing> {
        let post = posed_post(bot)?;
        let me = view.place(bot.place)?;
        if !self.is_at_peace(bot) {
            return Some(Posing::No);
        }
        let is_there = post.is_there(me.feet, self.sides.tuning_of(bot.scope()));
        let is_still = me.speed() <= STANDS_MPS && !bot.features.alert.gestures.plays(Time::of_clock(view.clock));
        Some(if is_there && is_still { Posing::Holds } else { Posing::Takes })
    }

    /// Whether the man at `place` holds the pose of his post, and the games have him calm: they play a motion for no other.
    pub(crate) fn holds_pose(&self, place: Place) -> bool {
        let posing = self.bots.get(place).and_then(Option::as_ref).map(|bot| bot.features.alert.posing);
        posing == Some(Posing::Holds) && self.is_told_calm(place)
    }

    /// The man at `place` has his gun at the ready while nothing is wrong, or no more.
    pub(crate) fn keeps_gun_ready(&mut self, place: Place, ready: bool) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.keeps_gun_ready = ready;
        }
    }

    /// `held`: the bot with whom a player talks, and that player, by their places. Every other bot talks with nobody.
    pub(crate) fn talks_with(&mut self, held: Option<(Place, Place)>) {
        for bot in self.bots.iter_mut().flatten() {
            let talker = held.filter(|&(man, _)| man == bot.place).map(|(_, player)| player);
            // Whoever comes to talk with him has him turn to them, whatever he was told to face before.
            if bot.features.alert.talks_with.is_none() && talker.is_some() {
                bot.features.alert.turns.unface();
            }
            bot.features.alert.talks_with = talker;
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
        self.tracker.body(place).is_some_and(|body| body.is_told_calm())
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

    /// A man goes calmly while nothing worries him, if he can with his weapon.
    fn goes_calmly(&self, bot: &Bot) -> bool {
        let holds = || bot.weapon(&self.features.weapons, self.sides.tuning_of(bot.scope()));
        !bot.features.alert.keeps_gun_ready && self.is_at_peace(bot) && holds().is_some_and(suits_a_calm_man)
    }

    /// Nothing worries a man of a group or his mates; a friend of the players is at ease.
    fn is_at_peace(&self, bot: &Bot) -> bool {
        let of_a_group = self.sides.of(bot.scope()).features.alert.as_ref().is_some_and(|watch| watch.leaves_calm(&bot.features.alert));
        of_a_group || bot.features.alert.is_at_ease()
    }

    /// The games have been told so of the bot at `place`, for the tick `from` and those after it.
    pub(crate) fn tell_calm(&mut self, place: Place, from: u32, calm: bool) {
        self.tracker.tell_calm(place, from, calm);
    }
}

/// The post at which the man stays in a pose, if he has one.
fn posed_post(bot: &Bot) -> Option<&Post> {
    bot.playing.duty.as_ref().and_then(Duty::post).filter(|post| post.pose.is_some())
}

/// A player is before a man who looks his way within 60 degrees of him: the cosine.
const BEFORE_HIM: f32 = 0.5;

/// Whether this is a living player of the man's side.
fn is_player_of(man: &PlaceView, one: &PlaceView) -> bool {
    one.side == man.side && one.part == Part::Whole && one.alive
}

/// The only calm gait that a man who goes with the players can use is the one for standing: the calm walk is too slow for them.
fn has_calm_gait(man: &PlaceView) -> bool {
    !man.crouched() && man.speed() <= STANDS_MPS
}

/// The arms of the calm clips are a rifle's: with a pistol his left arm would fold back at the elbow.
fn suits_a_calm_man(weapon: WeaponKind) -> bool {
    weapon != WeaponKind::Pistol
}
