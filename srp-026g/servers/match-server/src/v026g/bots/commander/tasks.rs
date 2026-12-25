//! A stage of the commander pass (`commander.rs`): who of a mission's group does which task of its plan (`alert::share_out`). A man is here
//! what his mates have him for, as for the outing (`commander/outing.rs`).

use super::super::Place;
use super::super::alert::{Does, Time, share_out};
use super::super::breach::walk_m;
use super::super::think::alert::Mate;
use super::CommanderPass;

impl CommanderPass<'_> {
    /// A side without an alarm has no plan.
    pub(super) fn stage_tasks(&mut self) {
        let Self { slot, now, tactics, .. } = *self;
        let Some(watch) = self.sides.state_mut(slot).features.alert.as_ref() else {
            return;
        };
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, Time::of_clock(now))).collect();
        let stands = |man: Place| mates.iter().find(|mate| mate.man == man).map(|mate| mate.stands);
        let way_m = |does: &Does, man| match does {
            Does::Keeps => Some(0.0),
            Does::Holds(ground) => walk_m(tactics, stands(man)?, ground.middle()),
        };
        let free = mates.iter().filter(|mate| !mate.has_an_order);
        let men: Vec<(Place, Option<Does>)> = free.map(|mate| (mate.man, mate.does.clone())).collect();
        let mut shared = share_out(watch.tasks(), &men, way_m);
        for bot in self.bots.iter_mut() {
            bot.features.alert.has_task(shared.remove(&bot.place));
        }
    }
}
