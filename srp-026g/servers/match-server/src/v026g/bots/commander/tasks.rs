//! A stage of the commander pass (`commander.rs`): who of a mission's group does which task of its plan (`alert::share_out`). A man is here
//! what his mates have him for, as for the outing (`commander/outing.rs`).

use super::super::Place;
use super::super::alert::{Awareness, Does, Ground, Time, share_out};
use super::super::breach::walk_m;
use super::super::think::alert::Mate;
use super::CommanderPass;

impl CommanderPass<'_> {
    /// A side without an alarm has no plan.
    pub(super) fn stage_tasks(&mut self) {
        let Self { slot, now, view, tactics, tuning, .. } = *self;
        let Some(watch) = self.sides.state_mut(slot).features.alert.as_mut() else {
            return;
        };
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, Time::of_clock(now))).collect();
        // Of one who died unseen his mates do not know how he is.
        let health = |man: Place| view.place(man).filter(|him| him.alive).map_or(1.0, |him| him.health);
        let way_m = |does: &Does, man| {
            let mate = mates.iter().find(|mate| mate.man == man)?;
            let to = |ground: &Ground| walk_m(tactics, mate.stands, ground.middle());
            match does {
                Does::Keeps | Does::Calls { .. } => Some(0.0),
                Does::Holds(ground) => to(ground),
                // Who goes to it already stays on it. Of the others nobody goes who keeps his post, is badly hurt or is the last one.
                Does::Attacks(ground) => {
                    let is_fit = mate.kind.may_leave() && health(man) >= tuning.alert.bell.badly_hurt.get() && mates.len() > 1;
                    to(ground).filter(|_| mate.does.as_ref() == Some(does) || is_fit)
                }
            }
        };
        let runner = watch.help().and_then(|help| help.signal.runner());
        let free = mates.iter().filter(|mate| !mate.has_an_order && Some(mate.man) != runner);
        let men: Vec<(Place, Option<Does>)> = free.map(|mate| (mate.man, mate.does.clone())).collect();
        let mut shared = share_out(watch.tasks(), &men, way_m);
        // One of those who know of the enemy says it for all.
        let aware = |mate: &&Mate| matches!(mate.awareness, Awareness::Searching { .. } | Awareness::Fighting { .. });
        if let Some(speaker) = mates.iter().find(aware).map(|mate| mate.man)
            && let Some(word) = watch.take_word()
        {
            for bot in self.bots.iter_mut().filter(|bot| bot.place == speaker) {
                bot.features.alert.says(speaker, word, None);
            }
        }
        for bot in self.bots.iter_mut() {
            bot.features.alert.has_task(shared.remove(&bot.place));
        }
    }
}
