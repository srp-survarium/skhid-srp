//! The friends who guide the players past calm enemies ask when a stretch is free (`plays/lead.rs`, `foresight`).

use mapdata::Vec3;

use super::super::foresight::men::Stand;
use super::super::foresight::passage::{Goer, Passage, Watcher, Will, steps_for};
use super::super::kin::Kinematics;
use super::super::plays::follow::players_who_stand;
use super::super::plays::lead;
use super::super::sense::Senses;
use super::super::side::Scope;
use super::super::tactics::{Access, Tactics};
use super::super::think::alert::eyes;
use super::super::view::{MatchView, Place, PlaceView};
use super::super::{Bot, Bots};
use super::men_ahead::finds_way;

/// So many lines an ask may look at that no ask before has.
const NEW_LINES: u32 = 60;

impl Bots {
    /// Every guide who waits learns to which of his next stops the players could go now. A step of every poll.
    pub(in super::super) fn guides_look_ahead(&mut self, view: &MatchView) {
        let wants = |bot: &Bot| Some((bot.place, bot.playing.running.as_ref()?.wants_a_gap_to(bot.playing.duty.as_ref())));
        let guides: Vec<(Place, Vec<Vec3>)> = self.bots.iter().flatten().filter_map(wants).filter(|(_, stops)| !stops.is_empty()).collect();
        for (guide, stops) in guides {
            if !self.features.guides.asks(guide, view.clock) {
                continue;
            }
            let mut lines = std::mem::take(&mut self.features.guides.lines);
            let free = stops.into_iter().filter(|&stop| {
                let passage = self.passage_to(view, guide, stop);
                passage.is_some_and(|passage| passage.is_free(&mut lines, NEW_LINES) == Some(true))
            });
            let free: Vec<Vec3> = free.collect();
            self.features.guides.lines = lines;
            if let Some(bot) = self.bots[guide].as_mut() {
                bot.features.alert.is_free_to(free);
            }
        }
    }

    /// The guide and the players whom he tells to go, each from where he is to this stop, and the enemies who may see them. None: one of
    /// them finds no way there.
    fn passage_to<'a>(&'a self, view: &'a MatchView, guide: Place, stop: Vec3) -> Option<Passage<'a>> {
        let tactics = self.tactics.as_ref()?;
        let guide = view.place(guide)?;
        let tuning = self.sides.match_wide();
        let told_m = tuning.number(lead::n::TOLD_M);
        let told = players_who_stand(view, guide.side).filter(|player| (player.feet - guide.feet).length() <= told_m);
        let goers = [guide].into_iter().chain(told).map(|him| goer(tactics, view, him, stop, &tuning.kin));
        let goers: Vec<Goer> = goers.collect::<Option<_>>()?;
        let watchers = self.watchers(view, guide, steps_for(&goers));
        Some(Passage { goers, watchers, sight: &tactics.world.sight, leaves: &tactics.leaves, tuning })
    }

    /// The enemies of this man who neither search nor fight, and what each will do in the next steps.
    fn watchers<'a>(&'a self, view: &'a MatchView, guide: &PlaceView, steps: usize) -> Vec<Watcher<'a>> {
        let foes: Vec<&Bot> = view.enemies_of(guide.side).filter_map(|foe| self.bots.get(foe.place)?.as_ref()).collect();
        let mut groups: Vec<Scope> = Vec::new();
        for foe in &foes {
            if !groups.contains(&foe.scope()) {
                groups.push(foe.scope());
            }
        }
        let mut ahead: Vec<(Place, Vec<Stand>)> = groups.into_iter().flat_map(|group| self.on_duty_ahead(view, group, steps)).collect();
        let watchers = foes.into_iter().filter_map(|foe| {
            let tuning = self.sides.tuning_of(foe.scope());
            let eyes = eyes(foe, self.sides.of(foe.scope()), &tuning.alert)?;
            let stands = ahead.iter().position(|(place, _)| *place == foe.place).map(|k| ahead.swap_remove(k).1);
            let will = stands.map_or(Will::LookAnywhere, Will::Stand);
            Some(Watcher { man: view.place(foe.place)?, senses: Senses::by(Some(&eyes), tuning), eyes, will })
        });
        watchers.collect()
    }
}

/// None: he finds no way there.
fn goer<'a>(tactics: &Tactics, view: &MatchView, him: &'a PlaceView, stop: Vec3, kin: &Kinematics) -> Option<Goer<'a>> {
    let access = Access { time: view.clock, side: None, objective: false };
    Some(Goer::new(him, finds_way(tactics, access, him.feet, stop)?, kin))
}
