//! Whose bodies a fight threatens now, for the story's talks (`mission_run::scenes`): those that a foe sees, and those by
//! whom a shot has just fallen. It goes by what the bots see themselves, and by their own measure of near.

use std::collections::BTreeSet;

use mapdata::{RayTree, Vec3};

use super::super::think::alert::passes_close;
use super::super::tuning::{HearingTuning, Metres};
use super::super::view::{MatchView, Place, PlaceView, SoundKind};
use super::super::Bots;

impl Bots {
    /// The places of the match whose bodies are threatened at the moment of `view`.
    pub(crate) fn threatened(&self, view: &MatchView) -> BTreeSet<Place> {
        let mut threatened = BTreeSet::new();
        let Some(tactics) = &self.tactics else {
            return threatened;
        };
        let sight = &tactics.world.sight;
        for bot in self.bots.iter().flatten().filter(|bot| self.tracker.is_alive(bot.place)) {
            let tuning = self.tuning_for(bot.place, bot.scope());
            let hears = &tuning.alert.hears;
            let is_at_risk = |him: &&PlaceView| {
                bot.memory.seen(him.place, view.clock, view.clock).is_some() || is_under_fire(view, him, hears, sight)
            };
            threatened.extend(view.enemies_of(bot.side).filter(is_at_risk).map(|him| him.place));
        }
        threatened
    }
}

/// Whether a gun that everybody hears has just fired near him, or a silenced bullet of another's has just passed him.
fn is_under_fire(view: &MatchView, him: &PlaceView, hears: &HearingTuning, sight: &RayTree) -> bool {
    let chest = him.chest();
    let is_near = |at: Vec3| Metres::of((at - chest).length()) <= hears.near_bang_m;
    let mut bangs = view.sounds.iter().filter(|sound| sound.kind == SoundKind::Shot && !sound.is_quiet_shot());
    let mut bullets = view.quiet_shots.iter().filter(|shot| shot.by != him.place);
    bangs.any(|sound| is_near(sound.at)) || bullets.any(|shot| passes_close(shot, chest, hears, sight))
}
