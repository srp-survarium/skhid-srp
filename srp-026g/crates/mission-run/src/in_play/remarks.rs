//! What becomes of the remarks that are due: who says nothing because another is speaking, who waits until a player near him
//! has done speaking, and how the one who speaks does it, the head and the hand first and the words after.

use std::time::Duration;

use mission::condition::Reading;
use mission::story::Deed;
use mission::{Speaker, Who};

use super::{InPlay, Scene};
use crate::run::{Round, Said};
use crate::tell::LOW_WITHIN;

/// A player who is so near to him, in metres, is heard by him when he speaks in the voice chat: as far as a voice carries.
const TALK_WITHIN: f64 = 10.0;
/// So long after a player's voice was last heard, that player is still speaking: who draws breath has not done.
const PAUSE: Duration = Duration::from_millis(800);
/// A remark that has waited so long for the players' voices is out of date, and is not made.
const HELD_FOR: Duration = Duration::from_secs(6);

/// A remark that waits: for a player near him to have done speaking, or, his head turned and his sign made, for its line.
pub(super) struct Coming {
    due: Duration,
    said: Said,
    /// He has turned and signed.
    begun: bool,
    /// A player's voice has kept it back.
    held: bool,
}

impl InPlay {
    /// Takes the round's remarks, and those that wait whose time has come. `is_taken`: somebody speaks, or a talk or a scene
    /// has the screen. A remark waits for no room: it is dropped. It does wait, for a while, for a player near him who speaks
    /// in the voice chat. One that warns of an ambush, or comes in a fight, waits for neither.
    pub(super) fn makes_remarks(&mut self, round: &mut Round, scene: &Scene, mut is_taken: bool) {
        let now = scene.sight.at;
        self.spoke.extend(scene.sight.speaking.iter().map(|&player| (player, now)));
        self.spoke.retain(|_, &mut at| now.saturating_sub(at) < PAUSE);
        let is_fight = self.run.is_fight(scene.world);
        for mut coming in std::mem::take(&mut self.coming) {
            let is_alive = || scene.world.number(&Reading::Killed(Who::Character(coming.said.speaker.clone()))) == 0.0;
            let urgent = coming.said.is_tell || coming.said.rank >= 3;
            if coming.due > now {
                self.coming.push(coming);
            } else if is_alive() && (urgent || !is_taken) && !(coming.held && is_fight) {
                // What was held back is not said into a fight that has broken out meanwhile.
                if !is_fight && self.waits_for_a_voice(&coming.said, scene) {
                    coming.held = true;
                    if now < coming.due + HELD_FOR {
                        self.coming.push(coming);
                    }
                } else if coming.begun {
                    self.says(coming.said, round);
                    is_taken = true;
                } else {
                    is_taken |= self.begins(coming.said, round, scene);
                }
            }
        }
        is_taken |= !self.coming.is_empty();
        for (place, said) in std::mem::take(&mut round.remarks).into_iter().enumerate() {
            let urgent = said.is_tell || said.rank >= 3;
            if !(urgent || place == 0 && !is_taken) {
                continue;
            }
            if !is_fight && self.waits_for_a_voice(&said, scene) {
                self.coming.push(Coming { due: now, said, begun: false, held: true });
            } else {
                self.begins(said, round, scene);
            }
        }
    }

    fn waits_for_a_voice(&self, said: &Said, scene: &Scene) -> bool {
        let is_near = |player: &usize| scene.around.distance(*player, &said.speaker).is_some_and(|m| m <= TALK_WITHIN);
        !(said.is_tell || said.rank >= 3) && self.spoke.keys().any(is_near)
    }

    /// He turns and signs, and says the line or has it wait for its time. Whether he does any of this.
    fn begins(&mut self, said: Said, round: &mut Round, scene: &Scene) -> bool {
        // Nobody hears a low voice from further off, so he does not speak.
        let is_near = |player: &usize| scene.around.distance(*player, &said.speaker).is_some_and(|m| m <= LOW_WITHIN);
        if said.low && !(said.is_tell || said.rank >= 3) && !scene.sight.players.keys().chain(scene.sight.down.keys()).any(is_near) {
            return false;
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
            self.coming.push(Coming { due: scene.sight.at + said.after, said, begun: true, held: false });
        }
        true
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
