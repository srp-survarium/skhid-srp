//! Who of the bots goes calmly, for the match to tell the games, and what the games were told, for the bots' own reckoning
//! (docs/notes/calm_walk.md).

use std::time::Duration;

use mission_rule::CalmPace;

use super::super::alert::{Around, ArmSignal, Posing, Time};
use super::super::doors::{DoorWork, to_an_exact_place};
use super::super::drive::STANDS_MPS;
use super::super::kin::forward;
use super::super::plays::round::Stop;
use super::super::plays::sentry::Post;
use super::super::plays::duty::Duty;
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
            // He who stays in a pose goes with nobody meanwhile: it matters only that he himself is not on his way.
            let calm_paced = if posed_post(bot).is_some() || bot.features.alert.rises_until.is_some() { me.speed() <= STANDS_MPS } else { has_calm_gait(me) && beside.into_iter().all(has_calm_gait) };
            let around = Around {
                danger: fight || of_enemies().any(|track| is_near(track.at)) || bot.features.alert.hunters().iter().any(|&at| is_near(at)),
                sensed_ms: of_enemies().map(|track| track.time).max(),
                calm_paced,
                gestures: bot.features.alert.gestures.plays(now) || bot.features.alert.gestures.wanted(now).is_some(),
            };
            let settles = Duration::from_secs_f32(tuning.calm_settles_s.get());
            bot.features.alert.takes_stock(now, around, settles);
        }
    }

    /// Each man whose post has a pose sees whether he takes it or holds it, and whether he gets up from a seat. A step of
    /// every poll, after the friends' ease.
    pub(in super::super) fn men_take_their_poses(&mut self, view: &MatchView) {
        let now = Time::of_clock(view.clock);
        let poses: Vec<_> = self
            .bots
            .iter()
            .flatten()
            .map(|bot| {
                let posing = self.posing(bot, view).unwrap_or(Posing::No);
                let sits = posed_post(bot).and_then(|post| post.seat).filter(|_| posing == Posing::Holds);
                (bot.place, posing, sits, self.is_at_peace(bot))
            })
            .collect();
        for (place, posing, sits, at_peace) in poses {
            let Some(bot) = &mut self.bots[place] else { continue };
            let alert = &mut bot.features.alert;
            // Who is sent elsewhere or spoken to gets up from his seat in his own time; who is troubled leaps up.
            let got_up = alert.sits.filter(|_| sits.is_none());
            alert.rises_until = match got_up {
                _ if !at_peace => None,
                Some(seat) => Some(now.after(seat.rises)),
                None => alert.rises_until.filter(|&until| now < until),
            };
            (alert.posing, alert.sits) = (posing, sits);
        }
    }

    /// Puts into the `view` where the men sit: they are seen, aimed at and see from there.
    pub(in super::super) fn shows_who_sits(&self, view: &mut MatchView) {
        for bot in self.bots.iter().flatten() {
            if let Some(body) = view.places.get_mut(bot.place) {
                body.seat_height_m = bot.features.alert.sits.map(|seat| seat.height_m);
            }
        }
    }

    /// None: his post has no pose.
    fn posing(&self, bot: &Bot, view: &MatchView) -> Option<Posing> {
        let post = posed_post(bot)?;
        let me = view.place(bot.place)?;
        let is_spoken_to = post.seat.is_some() && bot.features.alert.talks_with.is_some();
        if is_spoken_to || !self.is_at_peace(bot) {
            return Some(Posing::No);
        }
        let is_there = post.is_there(me.feet, self.sides.tuning_of(bot.scope()));
        let gestures = &bot.features.alert.gestures;
        let now = Time::of_clock(view.clock);
        // a motion made sitting leaves him in his pose: he has not got up for it
        let is_still = me.speed() <= STANDS_MPS && (!gestures.plays(now) || gestures.plays_sitting(now));
        Some(if is_there && is_still && post.has_turned(me.feet, me.yaw) { Posing::Holds } else { Posing::Takes })
    }

    /// Whether the man at `place` holds the pose of his post, and the games have him calm: they play a motion for no other.
    pub(crate) fn holds_pose(&self, place: Place) -> bool {
        let posing = self.bots.get(place).and_then(Option::as_ref).map(|bot| bot.features.alert.posing);
        posing == Some(Posing::Holds) && self.is_told_calm(place)
    }

    /// The man at `place` neither walks nor turns until `until` of the match's clock; 0: he is his own again.
    pub(crate) fn stands_fast(&mut self, place: Place, until: u32) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.stands_fast_until = until;
        }
    }

    /// Sends a zero-net two-tick wake turn for the bot at `place` starting at or after `at` so clients apply a teleported yaw while standing fast.
    pub(crate) fn wake_yaw_at(&mut self, place: Place, at: u32) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.wake_yaw = Some((at, 2));
        }
    }

    /// A short scene holds the man at `place`, or no more.
    pub(crate) fn is_in_a_scene(&mut self, place: Place, held: bool) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.in_scene = held;
        }
    }

    /// The man at `place` has his gun at the ready while nothing is wrong, or no more.
    pub(crate) fn keeps_gun_ready(&mut self, place: Place, ready: bool) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.keeps_gun_ready = ready;
        }
    }

    /// No gun is seen on the man at `place` from now on, or one is again. Without one he holds his fire and takes no part
    /// in his group's alarm; with it again he is his group's as before.
    pub(crate) fn sees_gun(&mut self, place: Place, seen: bool) {
        let Some(bot) = &mut self.bots[place] else {
            return;
        };
        if bot.features.alert.is_unarmed() != seen {
            return;
        }
        bot.features.alert.sees_gun(seen);
        self.joins_his_group(place);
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

    /// The elevation of the view of the man at `place` as the server reckons his body at `time`, and of the line from
    /// his eyes to those of the man at `other`, radians, up positive.
    #[cfg(test)]
    pub(crate) fn pitch_of(&self, place: Place, other: Place, time: u32) -> Option<(f32, f32)> {
        let world = self.tactics.as_ref().map(|tactics| tactics.world.clone());
        let kin = &self.sides.match_wide().kin;
        let view = self.tracker.view(&super::super::view::Clock::of_bodies(time), kin, world.as_deref());
        let (me, seen) = (view.place(place)?, view.place(other)?);
        let line = seen.eye() - me.eye();
        // A view of the match holds the elevation of each man, not the game's pitch unit (`pitch.rs`).
        Some((me.pitch, line.y.atan2(line.x.hypot(line.z))))
    }

    /// Where the server has the man at `place` at `time`, and the way it has him turned, radians.
    #[cfg(test)]
    pub(crate) fn stands_of(&self, place: Place, time: u32) -> Option<(mapdata::Vec3, f32)> {
        let world = self.tactics.as_ref().map(|tactics| tactics.world.clone());
        let kin = &self.sides.match_wide().kin;
        let view = self.tracker.view(&super::super::view::Clock::of_bodies(time), kin, world.as_deref());
        view.place(place).map(|man| (man.feet, man.yaw))
    }

    /// The man at `place` sits on a seat, in its pose.
    pub(crate) fn sits(&self, place: Place) -> bool {
        self.bots.get(place).and_then(Option::as_ref).is_some_and(|bot| bot.features.alert.sits.is_some())
    }

    pub(crate) fn is_in_scene(&self, place: Place) -> bool {
        self.bots.get(place).and_then(Option::as_ref).is_some_and(|bot| bot.features.alert.in_scene)
    }

    /// As [`Self::plays_a_gesture`], for a motion that a man makes on his seat.
    pub(crate) fn plays_on_his_seat(&mut self, place: Place, now: u32, until: u32) {
        self.plays_a_gesture(place, now, until);
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.gestures.plays_sitting_until(Time::of_clock(until));
        }
    }

    /// Whether a motion that the man at `place` was told to make is under way.
    pub(crate) fn is_playing(&self, place: Place, now: u32) -> bool {
        let bot = self.bots.get(place).and_then(Option::as_ref);
        bot.is_some_and(|bot| bot.features.alert.gestures.plays(Time::of_clock(now)))
    }

    pub(crate) fn gives_a_signal_up(&mut self, place: Place) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.gestures.gives_up();
        }
    }

    pub(crate) fn breaks_gesture(&mut self, place: Place) {
        if let Some(bot) = &mut self.bots[place] {
            bot.features.alert.gestures.breaks_off();
        }
    }

    /// A man of a group goes calmly as long as nothing worries them, a friend of the players while he is at ease, with a weapon
    /// in his hands.
    fn calm_pace(&self, bot: &Bot) -> Option<CalmPace> {
        let holds = || bot.weapon(&self.features.weapons, self.sides.tuning_of(bot.scope()));
        // Who lies in wait is down behind his gun, and no calm man.
        let lies = bot.playing.duty.as_ref().is_some_and(Duty::lies_in_wait);
        // Who gives way steps to a side, which a calm man cannot.
        let steps = bot.features.give_way.is_on();
        let ready_at_a_stop = bot.playing.running.as_ref().is_some_and(|play| play.stands_with_gun_ready());
        let has_nothing_against_it = !ready_at_a_stop && self.is_at_peace(bot) && !lies && !steps;
        let at_ease = !bot.features.alert.keeps_gun_ready && (bot.features.alert.in_scene || has_nothing_against_it);
        (at_ease && holds().is_some()).then(|| self.pace_of(bot))
    }

    /// A calm man goes by the calm walk or jog, but for the last stretch to where his hands are to meet a door's leaf or
    /// another's: the calm walk comes in lengths of metres, and would carry him round that place for ever.
    fn pace_of(&self, bot: &Bot) -> CalmPace {
        let pace = self.gait_of(bot);
        let meets = || match bot.playing.duty {
            Some(Duty::Meet(ref post)) => Some(post.at),
            Some(Duty::Post(ref post)) if post.seat.is_some() => Some(post.at),
            _ => None,
        };
        let place = bot.walking.door_work.and_then(DoorWork::steps_to).or_else(meets);
        let body = self.tracker.body(bot.place);
        match place.zip(body.and_then(|body| body.estimate())) {
            Some((place, is)) => to_an_exact_place(pace, body.and_then(|body| body.told_calm()), is.feet.distance_xz(place)),
            None => pace,
        }
    }

    /// Nothing worries a man of a group or his mates, whether he has a gun to be seen or not; a friend of the players is at
    /// ease.
    fn is_at_peace(&self, bot: &Bot) -> bool {
        let alert = &bot.features.alert;
        if alert.in_scene {
            return true;
        }
        let of_a_group = self.sides.of(bot.scope()).features.alert.as_ref().is_some_and(|watch| watch.leaves_calm(alert) || watch.leaves_aside_in_peace(alert));
        of_a_group || bot.features.alert.is_at_ease()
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
        if calm.is_none()
            && let Some(bot) = &mut self.bots[place]
        {
            bot.features.alert.gestures.breaks_off();
        }
    }

    /// Whether what the man at `place` plays still has him stand.
    pub(crate) fn plays_something(&self, place: Place, now: u32) -> bool {
        self.bots.get(place).and_then(Option::as_ref).is_some_and(|bot| bot.features.alert.gestures.plays(Time::of_clock(now)))
    }

    /// The stop of his round at which the man at `place` stands, if the games have him calm.
    pub(crate) fn stands_at_stop(&self, place: Place) -> Option<&Stop> {
        let stop = self.bots.get(place)?.as_ref()?.playing.running.as_ref()?.stop_of_a_round()?;
        self.is_told_calm(place).then_some(stop)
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
    !man.crouched() && man.speed() <= CALM_JOG_MPS
}

/// The calm gait of a man with this way before him, who `jogs` already or does not.
fn gait(to_go_m: Option<f32>, jogs: bool, far_m: f32) -> CalmPace {
    match to_go_m {
        Some(left_m) if jogs || left_m > far_m => CalmPace::Jog,
        _ => CalmPace::Walk,
    }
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
