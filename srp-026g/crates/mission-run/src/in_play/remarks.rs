//! What becomes of the remarks that are due: who says nothing because another is speaking, and how the one who speaks does
//! it, the head and the hand first and the words after.

use std::time::Duration;

use mission::condition::Reading;
use mission::story::Deed;
use mission::{Speaker, Who};

use super::{InPlay, Scene};
use crate::run::{Round, Said};
use crate::tell::LOW_WITHIN;

/// A line that comes when he has turned and signed.
pub(super) struct Coming {
    due: Duration,
    said: Said,
}

impl InPlay {
    /// Takes the round's remarks, and the lines whose time has come. `is_taken`: somebody speaks, or a talk or a scene has
    /// the screen. A remark waits for no room: it is dropped. One that warns of an ambush is not.
    pub(super) fn makes_remarks(&mut self, round: &mut Round, scene: &Scene, mut is_taken: bool) {
        let now = scene.sight.at;
        let due;
        (due, self.coming) = std::mem::take(&mut self.coming).into_iter().partition::<Vec<_>, _>(|coming| coming.due <= now);
        for Coming { said, .. } in due {
            let is_alive = scene.world.number(&Reading::Killed(Who::Character(said.speaker.clone()))) == 0.0;
            if is_alive && (said.is_tell || !is_taken) {
                self.says(said, round);
                is_taken = true;
            }
        }
        is_taken |= !self.coming.is_empty();
        for (place, said) in std::mem::take(&mut round.remarks).into_iter().enumerate() {
            if !(said.is_tell || place == 0 && !is_taken) {
                continue;
            }
            // Nobody hears a low voice from further off, so he does not speak.
            let is_near = |player: &usize| scene.around.distance(*player, &said.speaker).is_some_and(|m| m <= LOW_WITHIN);
            if said.low && !said.is_tell && !scene.sight.players.keys().chain(scene.sight.down.keys()).any(is_near) {
                continue;
            }
            if let Some(at) = &said.face {
                round.deeds.push(Deed::Face { who: said.speaker.clone(), at: at.clone() });
            }
            if let Some(gesture) = &said.gesture {
                round.deeds.push(Deed::Gesture { who: said.speaker.clone(), gesture: gesture.clone() });
            }
            if said.after.is_zero() {
                self.says(said, round);
            } else {
                self.coming.push(Coming { due: now + said.after, said });
            }
        }
    }

    fn says(&mut self, said: Said, round: &mut Round) {
        self.run.has_said(&said.name, said.index);
        round.deeds.push(Deed::Say {
            speaker: Speaker::Character(said.speaker),
            line: said.line,
            gesture: None,
            shares: Vec::new(),
            low: said.low,
        });
    }
}
