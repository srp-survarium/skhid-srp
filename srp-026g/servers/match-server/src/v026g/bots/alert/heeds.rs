//! What a friend of the players notices while he stands, as his profile says ([`Heeds`]): he glances at a player who comes close
//! or tells him something, at a shot or a blast, and back at the last of those whom he waits for.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::time::Duration;

use mapdata::Vec3;
use mission::shared::Heeds;
use mission_run::glance::Backward;

use super::super::geom::yaw_to;
use super::super::view::{Heard, MatchView, Place, PlaceView, SoundKind};
use super::Time;

/// How long a glance lasts.
const GLANCE: Duration = Duration::from_millis(1500);
/// A shot or a blast further off than this turns no head, metres (a choice).
use super::super::plays::LOOK_OVER_M;

const NOISE_WITHIN_M: f32 = 40.0;
/// One who has been close is looked at anew only after he has been this much further off, metres (a choice).
const GONE_BY_M: f32 = 2.0;
/// He waits for a player who is further off than this, metres (a choice), and not further than [`WAITS_WITHIN_M`].
const BEHIND_M: f32 = 6.0;
/// A player further off than this is not one whom he sees coming, metres (a choice).
const WAITS_WITHIN_M: f32 = 40.0;
/// A look back turns him by this much at the most (a choice). The games have one yaw for a man's view and body, so his feet
/// turn with any look: there is no angle that his upper body turns alone.
const TURNS_AT_MOST_RAD: f32 = std::f32::consts::FRAC_PI_3;
/// He still stands where he stood while he has moved no further than this, metres.
const STILL_M: f32 = 0.3;

/// What a glance goes to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    Man(Place),
    Point(Vec3),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Heeding {
    /// The players who are close to him, and have had their glance.
    close: BTreeSet<Place>,
    sounds: Heard,
    blasts: Heard,
    /// Who has told him something since he last looked about.
    told_by: Option<Place>,
    glance: Option<(At, Time)>,
    /// Where the glance has him look now.
    look: Option<Vec3>,
    /// Where he stands, while he does.
    stands_at: Option<Vec3>,
    backward: Backward,
    /// The glance of now is one back at the last of the players.
    looks_back: bool,
}

impl Heeding {
    /// The player at `by` has told him something.
    pub(crate) fn is_told(&mut self, by: Place) {
        self.told_by = Some(by);
    }

    pub(crate) fn look(&self) -> Option<Vec3> {
        self.look
    }

    /// Whether he looks back at the last of the players now: nothing that wants his aim gives way to that.
    pub(crate) fn looks_back(&self) -> bool {
        self.looks_back
    }

    /// He has other things to look at: no glance, and what was told him meanwhile gets none later.
    pub(crate) fn drop_glance(&mut self) {
        (self.glance, self.look, self.told_by) = (None, None, None);
        (self.stands_at, self.looks_back, self.backward) = (None, false, Backward::default());
    }

    /// Takes what he notices on to this moment, for the man `me`. `is_player`: whether a player has the place.
    pub(crate) fn go_on(&mut self, heeds: Heeds, me: &PlaceView, view: &MatchView, now: Time, is_player: &dyn Fn(Place) -> bool) {
        let mut new = None;
        if heeds.noises {
            let near = |at: Vec3| me.feet.distance_xz(at) <= NOISE_WITHIN_M;
            let shots = self.sounds.take(&view.sounds).iter().filter(|sound| sound.kind == SoundKind::Shot && sound.from != me.place);
            let shot = shots.map(|sound| sound.at).filter(|&at| near(at)).next_back();
            let blast = self.blasts.take(&view.blasts).iter().map(|blast| blast.at).filter(|&at| near(at)).next_back();
            new = blast.or(shot).map(At::Point);
        }
        if let Some(near) = heeds.near {
            let near = near.0 as f32;
            for player in view.places.iter().filter(|one| is_player(one.place)) {
                let away = me.feet.distance_xz(player.feet);
                if player.alive && away <= near {
                    if self.close.insert(player.place) {
                        new = Some(At::Man(player.place));
                    }
                } else if !player.alive || away > near + GONE_BY_M {
                    self.close.remove(&player.place);
                }
            }
            new = self.told_by.take().map(At::Man).or(new);
        }
        self.told_by = None;
        if let Some(at) = new {
            self.glance = Some((at, now.after(GLANCE)));
        }
        self.glance = self.glance.filter(|&(_, until)| now < until);
        let back = if heeds.last { self.glances_back(me, view, now, is_player) } else { None };
        self.looks_back = self.glance.is_none() && back.is_some();
        let glance = self.glance.map(|(at, _)| at).or_else(|| back.map(At::Man));
        self.look = glance.and_then(|at| match at {
            // The view goes `LOOK_OVER_M` above what is given here: to his eyes.
            At::Man(place) => view.place(place).filter(|man| man.alive).map(|man| man.eye() - Vec3::new(0.0, LOOK_OVER_M, 0.0)),
            At::Point(at) => Some(at),
        });
    }

    /// The last of the players, while he stands and waits for that one and it is time to look.
    fn glances_back(&mut self, me: &PlaceView, view: &MatchView, now: Time, is_player: &dyn Fn(Place) -> bool) -> Option<Place> {
        let stood = self.stands_at.filter(|at| me.feet.distance_xz(*at) <= STILL_M);
        self.stands_at = Some(stood.unwrap_or(me.feet));
        let players = view.places.iter().filter(|one| is_player(one.place) && one.alive);
        let away = players.map(|one| (one.place, me.feet.distance_xz(one.feet)));
        let last = away.max_by(|one, other| one.1.total_cmp(&other.1));
        let last = last.filter(|&(_, away)| stood.is_some() && away > BEHIND_M && away <= WAITS_WITHIN_M);
        let looked_at = self.backward.go_on(now.since(Time::of_clock(0)), me.place as u64, last.map(|(place, _)| place));
        looked_at.filter(|&place| view.place(place).is_some_and(|man| turn_to(me, man.feet) <= TURNS_AT_MOST_RAD))
    }
}

/// How far he would turn to look there, radians, the short way round.
fn turn_to(me: &PlaceView, at: Vec3) -> f32 {
    let turn = (yaw_to(me.feet, at) - me.yaw).rem_euclid(std::f32::consts::TAU);
    turn.min(std::f32::consts::TAU - turn)
}

#[cfg(test)]
mod tests;
