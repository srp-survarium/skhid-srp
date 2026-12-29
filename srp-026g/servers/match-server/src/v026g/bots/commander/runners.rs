//! Two stages of the commander pass (`commander.rs`): who of a mission's group runs to the bell of the site where it lives, while the
//! group is raised for the first time in the run, and who runs to the radio for help, while its plan asks for that. A man is here what his
//! mates have him for, as for the outing (`commander/outing.rs`).

use std::time::Duration;

use mission::words::Bark;

use super::super::alert::{Awareness, GroupAlarm, Gun, Hand, Signal, Time, Where};
use super::super::breach::walk_m;
use super::super::side_states::SideState;
use super::super::tactics::Tactics;
use super::super::think::alert::Mate;
use super::super::tuning::BellTuning;
use super::super::view::Place;
use super::CommanderPass;

/// So long nobody runs for help after a man who did was lost.
const HELP_AGAIN_AFTER: Duration = Duration::from_secs(5);

impl Mate {
    /// He knows of the alarm and has nobody before him.
    fn is_free_to_run(&self) -> bool {
        matches!(self.awareness, Awareness::Searching { .. }) && self.awareness.gun() == Gun::Free
    }

    /// None: something keeps him, or it is too far.
    fn can_ring(&self, bell: &Signal, tactics: &Tactics, rules: &BellTuning) -> Option<Hand> {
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
                let is_alive = |mate: &&Mate| view.place(mate.man).is_some_and(|him| him.alive);
                let hands = mates.iter().filter(is_well).filter(is_alive).filter_map(|mate| mate.can_ring(&bell, tactics, &tuning.alert.bell));
                if bell.needs_a_runner()
                    && let Some(man) = watch.group().sends_to_run(&hands.collect::<Vec<Hand>>())
                {
                    bell.is_run_for_by(man);
                    for bot in self.bots.iter_mut().filter(|bot| bot.place == man) {
                        bot.features.alert.says(man, Bark::CallsHelp, None);
                    }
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

impl CommanderPass<'_> {
    /// One man at a time runs to the radio. He is lost to it when he fights, searches no more or is badly hurt, and another runs a while
    /// later. A side whose plan asks for no help has nobody running.
    pub(super) fn stage_help(&mut self) {
        let Self { slot, now, view, tactics, tuning, .. } = *self;
        let time = Time::of_clock(now);
        let SideState { features, .. } = self.sides.state_mut(slot);
        let Some(watch) = features.alert.as_mut() else {
            return;
        };
        let help = watch.help().map(|mut help| {
            let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, time)).collect();
            // Of one who died unseen his mates do not know how he is.
            let health = |man: Place| view.place(man).filter(|him| him.alive).map_or(1.0, |him| him.health);
            let is_well = |man: Place| health(man) >= tuning.alert.bell.badly_hurt.get();
            let runs_on = |runner| is_well(runner) && mates.iter().any(|mate| mate.man == runner && mate.is_free_to_run());
            if help.signal.runner().is_some_and(|runner| !runs_on(runner)) {
                help.signal.is_not_reached();
                help.again_at = Some(time.after(HELP_AGAIN_AFTER));
            }
            let ringer = watch.bell().and_then(Signal::runner);
            // Nobody leaves his post for it who keeps it, a dead man never volunteers, and the last man of a group goes nowhere.
            let is_alive = |mate: &Mate| view.place(mate.man).is_some_and(|him| him.alive);
            let can_go = |mate: &&Mate| {
                let may = mate.is_free_to_run() && mate.kind.may_leave() && !mate.has_an_order && Some(mate.man) != ringer;
                may && is_well(mate.man) && is_alive(mate) && mates.len() > 1
            };
            let hand = |mate: &Mate| Some(mate.hand(Some(walk_m(tactics, mate.stands, help.signal.hangs_at())?)));
            let hands: Vec<Hand> = mates.iter().filter(can_go).filter_map(hand).collect();
            if help.signal.needs_a_runner()
                && help.again_at.is_none_or(|again| again <= time)
                && let Some(man) = watch.group().sends_to_run(&hands)
            {
                help.signal.is_run_for_by(man);
                for bot in self.bots.iter_mut().filter(|bot| bot.place == man) {
                    bot.features.alert.says(man, Bark::CallsHelp, None);
                }
            }
            watch.has_help(help);
            help
        });
        for bot in self.bots.iter_mut() {
            let runs = help.filter(|help| help.signal.runner() == Some(bot.place));
            bot.features.alert.runs_for_help(runs.map(|help| help.signal.hangs_at()));
        }
    }
}
