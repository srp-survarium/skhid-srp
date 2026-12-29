//! What a checkpoint keeps of the groups that keep watch, and the groups as a restart makes them anew.

use super::super::Bots;
use super::super::alert::Time;
use super::super::side::Part;
use super::super::think::alert::KeptWatch;

/// By the sides of the server's bots in their order; None for a side that keeps no watch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupsKept(Vec<Option<KeptWatch>>);

impl Bots {
    /// The groups as they stand at `now` of the match's clock.
    pub(crate) fn groups_kept(&self, now: u32) -> GroupsKept {
        let now = Time::of_clock(now);
        let watches = self.sides.slots().map(|slot| self.sides.state(slot).features.alert.as_ref());
        GroupsKept(watches.map(|watch| watch.map(|watch| watch.as_kept(now))).collect())
    }

    /// From now on, or no more, the story holds the players: nobody of the bots senses, calls out or shoots meanwhile.
    pub(crate) fn holds_for_the_story(&mut self, holds: bool) {
        self.held_by_the_story = holds;
    }

    /// Every group begins anew at `now`, holding what was kept of it: no sign, no noise, nobody missed and nobody seen.
    /// So does each of its men: what he had heard of the run that ended is nothing to the group's new lists. The smoke and the grenades that the bots time by themselves are gone too.
    pub(crate) fn begin_anew(&mut self, kept: &GroupsKept, now: u32) {
        let now = Time::of_clock(now);
        for (slot, kept) in self.sides.slots().zip(&kept.0) {
            if let (Some(watch), Some(kept)) = (self.sides.state_mut(slot).features.alert.as_mut(), kept.clone()) {
                *watch = watch.begun_anew(kept, now);
            }
        }
        for bot in self.bots.iter_mut().flatten() {
            bot.features.alert.begins_anew();
        }
        for place in 0..self.bots.len() {
            if self.bots[place].as_ref().is_some_and(|bot| bot.scope().part() != Part::Whole) {
                self.joins_his_group(place);
            }
        }
        self.tracker.forget_grenades();
        self.tracker.clear_shot_lamps();
        self.heard_shouts.clear();
        self.orders_back_given.clear();
    }
}
