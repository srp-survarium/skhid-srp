//! Whose bodies a fight threatens now, for the story's talks (`mission_run::scenes`): those that a foe sees, and those by
//! whom a shot has just fallen. It goes by what the bots see themselves, and by their own measure of near.
//! And whom one of them sees, for the story's conditions.

use std::collections::BTreeSet;

use mapdata::{RayTree, Vec3};

use super::super::think::alert::passes_close;
use super::super::tuning::{HearingTuning, Metres};
use super::super::view::{MatchView, Place, PlaceView, SoundKind};
use super::super::Bots;

impl Bots {
    /// Whether the bot at `eye`, who lives, sees the man at `him` at `now` of the information clock: in sight and
    /// noticed, as its last looks left it. Nothing is looked at for the asking. What steadies it is the bot's own:
    /// the time it takes to notice a man, and the grace of a sight that has just broken (`know::Memory`).
    pub(crate) fn sees(&self, eye: Place, him: Place, now: u32) -> bool {
        let bot = self.bots.get(eye).and_then(Option::as_ref);
        self.tracker.is_alive(eye) && bot.is_some_and(|bot| bot.memory.seen(him, now, now).is_some())
    }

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
