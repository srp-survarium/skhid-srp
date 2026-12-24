//! A stage of the commander pass (`commander.rs`): who of a mission's group goes to look into a sign or to a trouble. The others stay at
//! their posts and face it. How many go is the group's to say (`alert::Group`); here is who can, and how far each has to go. A man is here
//! what his mates have him for (`Watch::mate`): one who died unseen is counted on, and may be the one who is sent.

use super::super::alert::{Awareness, Gun, Hand, LookPhase, Time, Where};
use super::super::breach::walk_m;
use super::super::know::Word;
use super::super::tactics::Tactics;
use super::super::think::alert::{Faced, Mate};
use super::super::{Place, Vec3};
use super::CommanderPass;

impl Mate {
    /// He goes to look, looks round there, or has just been told to.
    fn looks(&self) -> bool {
        self.is_sent || matches!(self.awareness, Awareness::Looking { phase: LookPhase::Going | LookPhase::There { .. }, .. })
    }

    /// He has nothing better to do than to go and look.
    fn can_look(&self) -> bool {
        !self.looks() && !matches!(self.awareness, Awareness::Searching { .. } | Awareness::Fighting { .. })
    }

    pub(super) fn hand(&self, way_m: Option<f32>) -> Hand {
        Hand { man: self.man, is_out: self.is_out, way_m, runs_to_alarm: self.kind.runs_to_alarm }
    }
}

/// Of a thing of which they know only the way it came from, nobody is nearer than another.
fn way_m(tactics: &Tactics, from: Vec3, to: Where) -> Option<f32> {
    match to {
        Where::At(place) => walk_m(tactics, from, place),
        Where::Towards(_) => Some(0.0),
    }
}

impl CommanderPass<'_> {
    /// Who goes. A side without an alarm has nobody to send.
    pub(super) fn stage_outing(&mut self) {
        let Self { slot, now, tactics, .. } = *self;
        let state = self.sides.state_mut(slot);
        let Some(watch) = state.features.alert.as_mut() else {
            return;
        };
        let now = Time::of_clock(now);
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, now)).collect();

        // Those who believe in an enemy, and whose mates know it. Whoever may go only a part of the way goes that far.
        let to = watch.group().outing_to();
        let believers = mates.iter().filter(|mate| mate.awareness.gun() == Gun::Free);
        let way = |mate: &Mate| to.map_or(Some(0.0), |to| way_m(tactics, mate.stands, to)).filter(|_| mate.kind.may_leave());
        let hands: Vec<Hand> = believers.map(|mate| mate.hand(way(mate))).collect();
        let out = watch.group().sends(&hands);
        for bot in self.bots.iter_mut() {
            let goes = out.contains(&bot.place);
            bot.features.alert.goes_out(goes);
        }

        // Whoever has turned to a sign, and his mates in hearing of him.
        let Some(faced) = watch.faced() else {
            return;
        };
        let Faced { by, stands, sign, .. } = faced;
        let in_hearing = state.knowledge.reach(Word::Call, stands);
        let can_go = mates.iter().filter(|mate| mate.can_look() && in_hearing.reaches(mate.stands));
        let can_go = can_go.filter(|mate| mate.kind.goes_as_far_as(sign.at, mate.post));
        let hands: Vec<Hand> = can_go.map(|mate| mate.hand(way_m(tactics, mate.stands, sign.at))).collect();
        let looking = mates.iter().filter(|mate| mate.looks()).count();
        let sent: Vec<Place> = watch.group().sends_to_look(looking, &hands);
        for bot in self.bots.iter_mut().filter(|bot| sent.contains(&bot.place)) {
            bot.features.alert.send(&faced, now);
        }
        // He waits for the others to set out: one who does not is missed.
        if let Some(bot) = self.bots.get_mut(by) {
            for mate in mates.iter().filter(|mate| mate.man != by && sent.contains(&mate.man)) {
                bot.features.alert.mate_is_sent(mate.man, mate.stands);
            }
        }
    }
}
