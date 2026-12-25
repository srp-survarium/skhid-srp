//! A stage of the commander pass (`commander.rs`): who runs to the bell of the site where a mission's group lives, while the group is
//! raised for the first time in the run. A man is here what his mates have him for, as for the outing (`commander/outing.rs`).

use super::super::alert::{Awareness, Bell, GroupAlarm, Gun, Hand, Time, Where};
use super::super::breach::walk_m;
use super::super::side_states::SideState;
use super::super::tactics::Tactics;
use super::super::think::alert::Mate;
use super::super::tuning::BellTuning;
use super::super::view::Place;
use super::CommanderPass;

impl Mate {
    /// He knows of the alarm and has nobody before him.
    fn is_free_to_run(&self) -> bool {
        matches!(self.awareness, Awareness::Searching { .. }) && self.awareness.gun() == Gun::Free
    }

    /// None: something keeps him, or it is too far.
    fn can_ring(&self, bell: &Bell, tactics: &Tactics, rules: &BellTuning) -> Option<Hand> {
        let at = bell.hangs_at();
        let may = self.is_free_to_run() && self.kind.goes_as_far_as(Where::At(at), self.post);
        let way = walk_m(tactics, self.stands, at).filter(|&way| may && way <= rules.within_m.get())?;
        Some(self.hand(Some(way)))
    }
}

impl CommanderPass<'_> {
    /// A side without an alarm has no bell.
    pub(super) fn stage_bell(&mut self) {
        let Self { slot, now, view, tactics, tuning, .. } = *self;
        let now = Time::of_clock(now);
        let SideState { features, .. } = self.sides.state_mut(slot);
        let Some((watch, mut bell)) = features.alert.as_mut().and_then(|watch| watch.bell().map(|bell| (watch, bell))) else {
            return;
        };
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, now)).collect();
        match watch.group().alarm() {
            GroupAlarm::Raised { .. } => {
                let runs_on = |runner| mates.iter().any(|mate| mate.man == runner && mate.is_free_to_run());
                if bell.runner().is_some_and(|runner| !runs_on(runner)) {
                    bell.is_not_reached();
                }
                // Of one who died unseen his mates do not know how he is.
                let health = |man: Place| view.place(man).filter(|him| him.alive).map_or(1.0, |him| him.health);
                let is_well = |mate: &&Mate| health(mate.man) >= tuning.alert.bell.badly_hurt.get();
                let hands = mates.iter().filter(is_well).filter_map(|mate| mate.can_ring(&bell, tactics, &tuning.alert.bell));
                if bell.needs_a_runner()
                    && let Some(man) = watch.group().sends_to_ring(&hands.collect::<Vec<Hand>>())
                {
                    bell.is_run_for_by(man);
                }
            }
            GroupAlarm::OnGuard(_) if watch.has_been_raised() => bell.is_needed_no_more(),
            GroupAlarm::OnGuard(_) => {}
        }
        watch.has_bell(bell);
        for bot in self.bots.iter_mut() {
            let runs = bell.runner() == Some(bot.place);
            bot.features.alert.runs_to_the_bell(runs.then(|| bell.hangs_at()));
        }
    }
}
