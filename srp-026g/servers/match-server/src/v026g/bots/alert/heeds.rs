//! What a friend of the players notices while he stands, as his profile says ([`Heeds`]): he glances at a player who comes close
//! or tells him something, and at a shot or a blast.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::time::Duration;

use mapdata::Vec3;
use mission::shared::Heeds;

use super::super::view::{Heard, MatchView, Place, PlaceView, SoundKind};
use super::Time;

/// How long a glance lasts.
const GLANCE: Duration = Duration::from_millis(1500);
/// A shot or a blast further off than this turns no head, metres (a choice).
const NOISE_WITHIN_M: f32 = 40.0;
/// One who has been close is looked at anew only after he has been this much further off, metres (a choice).
const GONE_BY_M: f32 = 2.0;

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
}

impl Heeding {
    /// The player at `by` has told him something.
    pub(crate) fn is_told(&mut self, by: Place) {
        self.told_by = Some(by);
    }

    pub(crate) fn look(&self) -> Option<Vec3> {
        self.look
    }

    /// He has other things to look at: no glance, and what was told him meanwhile gets none later.
    pub(crate) fn drop_glance(&mut self) {
        (self.glance, self.look, self.told_by) = (None, None, None);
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
        self.look = self.glance.and_then(|(at, _)| match at {
            At::Man(place) => view.place(place).filter(|man| man.alive).map(|man| man.feet),
            At::Point(at) => Some(at),
        });
    }
}

#[cfg(test)]
mod tests;
