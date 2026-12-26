//! The light of a mission's match: what a step asks for, and what a checkpoint keeps of it.

use std::time::Instant;

use ::mission::{Name, Seconds};
use mission_rule::{Command, Relight};

use super::Game;
use super::story::Story;
use crate::v026g::missions::{Mission, light_of_step};
use ::mission::story::Deed;

/// So long a fade takes where its step does not say (a choice).
const USUAL: Seconds = Seconds(10.0);

impl Story {
    /// Follows what these deeds do to the light, for the next checkpoint.
    pub(super) fn sees_the_light(&mut self, deeds: &[Deed]) {
        let turned = deeds.iter().rev().find_map(|deed| match deed {
            Deed::Light { to, fade: _ } => Some(to),
            _ => None,
        });
        if let Some(to) = turned {
            self.light = Some(to.clone());
        }
    }
}

impl Game {
    /// The sky of every game is turned to the light `to`, over `fade`.
    pub(super) fn turn_light(&mut self, mission: &Mission, to: &Name, fade: Option<Seconds>, now: Instant) {
        let Some(row) = light_of_step(mission, to) else {
            log::error!("Match {:#x}: its tables have no light '{to}'", self.id);
            return;
        };
        let over_s = fade.unwrap_or(USUAL).0.round().clamp(0.0, f64::from(u8::MAX)) as u8;
        self.with_people(|game, people| {
            log::info!("Match {:#x}: the sky is turned to the light '{to}' over {over_s} s", game.id);
            game.command(people, Command::Light(Relight { to: row, over_s }), now);
        });
    }
}
