//! The friends who guide the players past calm enemies, or carry a thing by them, ask when a stretch is free (`plays/lead.rs`,
//! `plays/carry.rs`, `foresight`).

use mapdata::Vec3;

use super::super::alert::Gap;
use super::super::foresight::Ground;
use super::super::foresight::men::{STEP_MS, Stand, Ways};
use super::super::foresight::passage::{Goer, Passage, Watcher, Will, steps_for};
use super::super::plays::duty::Duty;
use super::super::plays::follow::players_who_stand;
use super::super::plays::lead;
use super::super::sense::Senses;
use super::super::side::Scope;
use super::super::tactics::Access;
use super::super::think::alert::eyes;
use super::super::view::{MatchView, Place, PlaceView};
use super::super::{Bot, Bots};
use super::men_ahead::finds_way;

/// So many lines an ask may look at that no ask before has: as many as all bots together cast in a poll (`ThinkTuning::rays_per_poll`).
const NEW_LINES: u32 = 400;
/// Nobody who is further from the guide sees anything of the stretch before him, metres.
const FAR_M: f32 = 150.0;

impl Bots {
    /// Every guide who waits learns to which of his next stops the players could go now. What he knows is always of those who would go
    /// now: without players beside him he knows nothing, and when another comes up he asks anew before he thinks. A step of every poll.
    pub(in super::super) fn guides_look_ahead(&mut self, view: &MatchView) {
        let wants = |bot: &Bot| {
            let stops = bot.playing.running.as_ref()?.wants_a_gap_to(bot.playing.duty.as_ref());
            // Who carries a thing goes by himself: he waits for nobody else's gap.
            let alone = matches!(bot.playing.duty, Some(Duty::Carry(_)));
            Some((bot.place, stops, alone))
        };
        let guides: Vec<(Place, Vec<Vec3>, bool)> = self.bots.iter().flatten().filter_map(wants).collect();
        for (guide, stops, alone) in guides {
            let goers = match (stops.is_empty(), alone) {
                (true, _) => Vec::new(),
                (false, true) => view.place(guide).into_iter().collect(),
                (false, false) => self.goers(view, guide),
            };
            let gaps = if goers.is_empty() {
                Vec::new()
            } else {
                let places: Vec<Place> = goers.iter().map(|him| him.place).collect();
                if !self.features.guides.asks(guide, &places, view.clock) {
                    continue;
                }
                let mut ground = std::mem::take(&mut self.features.guides.ground);
                let gaps = self.gaps_to(view, guide, &goers, &stops, &mut ground);
                self.features.guides.ground = ground;
                stops.into_iter().zip(gaps).collect()
            };
            if let Some(bot) = self.bots[guide].as_mut() {
                bot.features.alert.knows_the_gaps(gaps);
            }
        }
    }

    /// Who goes when this guide says "now": the players who are near enough to be told, and he himself, unless calm men overlook him.
    /// One whom they notice goes by his own gap also when no player is near enough: the players may have gone first.
    fn goers<'a>(&self, view: &'a MatchView, guide: Place) -> Vec<&'a PlaceView> {
        let Some(guide) = view.place(guide) else {
            return Vec::new();
        };
        let told_m = self.sides.match_wide().number(lead::n::TOLD_M);
        let told = players_who_stand(view, guide.side).filter(|player| (player.feet - guide.feet).length() <= told_m);
        let mut goers: Vec<&PlaceView> = told.collect();
        if !view.relations.treated(guide.place).unnoticed {
            goers.push(guide);
        }
        goers
    }

    /// For each of these stops whether these could go there with the guide now.
    pub(in super::super) fn gaps_to(&self, view: &MatchView, guide: Place, goers: &[&PlaceView], stops: &[Vec3], ground: &mut Ground) -> Vec<Gap> {
        let (Some(tactics), Some(guide)) = (self.tactics.as_ref(), view.place(guide)) else {
            return vec![Gap::NotKnownYet; stops.len()];
        };
        let tuning = self.sides.match_wide();
        let access = Access { time: view.clock, side: None, objective: false };
        let mut goes = |him: &'_ PlaceView, stop| finds_way(tactics, access, &self.features.press, (him.feet, stop), &mut ground.ways);
        // None: one of them finds no way there.
        let stretches: Vec<Option<Vec<Goer>>> =
            stops.iter().map(|&stop| goers.iter().map(|&him| Some(Goer::new(him, goes(him, stop)?, &tuning.kin))).collect()).collect();
        let steps = steps_for(stretches.iter().flatten().flatten());
        let near: Vec<&PlaceView> = view.enemies_of(guide.side).filter(|foe| foe.feet.distance_xz(guide.feet) <= FAR_M).collect();
        let watchers = self.watchers(view, &near, steps, &mut ground.ways);
        let is_calm = |foe: &&PlaceView| watchers.iter().any(|watcher| watcher.man.place == foe.place);
        let hunters: Vec<&PlaceView> = near.iter().copied().filter(|foe| !is_calm(foe)).collect();
        let mut rays = NEW_LINES;
        let gaps = stretches.into_iter().map(|goers| {
            let Some(goers) = goers else {
                return Gap::Shut;
            };
            let (sight, leaves) = (&tactics.world.sight, &tactics.leaves);
            Passage { goers, watchers: &watchers, hunters: &hunters, sight, leaves, tuning }.gap(&mut ground.lines, &mut rays)
        });
        gaps.collect()
    }

    /// Those of these enemies who neither search nor fight, and what each will do in the next steps.
    pub(in super::super) fn watchers<'a>(&'a self, view: &'a MatchView, foes: &[&'a PlaceView], steps: usize, ways: &mut Ways) -> Vec<Watcher<'a>> {
        let foes: Vec<(&'a PlaceView, &'a Bot)> = foes.iter().filter_map(|&foe| Some((foe, self.bots.get(foe.place)?.as_ref()?))).collect();
        let mut groups: Vec<Scope> = Vec::new();
        for (_, foe) in &foes {
            if !groups.contains(&foe.scope()) {
                groups.push(foe.scope());
            }
        }
        let mut ahead: Vec<(Place, Vec<Stand>)> = groups.into_iter().flat_map(|group| self.on_duty_ahead(view, group, steps, ways)).collect();
        let watchers = foes.into_iter().filter_map(|(man, foe)| {
            let tuning = self.sides.tuning_of(foe.scope());
            let eyes = eyes(foe, self.sides.of(foe.scope()), &tuning.alert)?;
            let stands = ahead.iter().position(|(place, _)| *place == foe.place).map(|k| ahead.swap_remove(k).1);
            let will = if self.is_relieved_soon(foe.place, steps as u32 * STEP_MS, view.clock) {
                Will::Relief
            } else {
                stands.map_or(Will::LookAnywhere, Will::Stand)
            };
            Some(Watcher { man, senses: Senses::by(Some(&eyes), true, tuning), eyes, will })
        });
        watchers.collect()
    }
}
