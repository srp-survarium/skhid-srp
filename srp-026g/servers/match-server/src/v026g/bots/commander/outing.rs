//! A stage of the commander pass (`commander.rs`): who of a mission's group goes to look into a sign or to a trouble. The others stay at
//! their posts and face it. How many go is the group's to say (`alert::Group`); here is who can, and how far each has to go. A man is here
//! what his mates have him for (`Watch::mate`): one who died unseen is counted on, and may be the one who is sent.

use std::time::Duration;

use super::super::alert::{Awareness, Gun, Hand, LookPhase, Sign, SignKind, Time, Where};
use super::super::breach::walk_m;
use super::super::know::Word;
use super::super::plays::crossfire::WALK_M_S;
use super::super::tactics::Tactics;
use super::super::side_states::ScopeBots;
use super::super::think::alert::{Awaited, Faced, Mate, Unanswered};
use super::super::{Place, Vec3};
use super::CommanderPass;

impl Mate {
    /// He goes to look, looks round there, or has just been told to.
    fn looks(&self) -> bool {
        self.is_sent || matches!(self.awareness, Awareness::Looking { phase: LookPhase::Going { .. } | LookPhase::There { .. }, .. })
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

/// How long a man may take who goes to these places one after the other, looks for `look_s` at each, and goes back to his post.
fn time_there_and_back(tactics: &Tactics, mate: &Mate, places: &[Vec3], look_s: f32) -> Duration {
    /// For doors, turns and what he stops for on his way.
    const MARGIN: f32 = 1.5;
    let stops: Vec<Vec3> = [mate.stands].into_iter().chain(places.iter().copied()).chain([mate.post]).collect();
    let way = |leg: &[Vec3]| walk_m(tactics, leg[0], leg[1]).unwrap_or_else(|| leg[0].distance_xz(leg[1]));
    let way_m: f32 = stops.windows(2).map(way).sum();
    Duration::from_secs_f32(way_m / WALK_M_S * MARGIN + look_s * places.len() as f32)
}

impl CommanderPass<'_> {
    /// Who goes. A side without an alarm has nobody to send.
    pub(super) fn stage_outing(&mut self) {
        let Self { side, slot, now, tactics, tuning, .. } = *self;
        let state = self.sides.state_mut(slot);
        let Some(watch) = state.features.alert.as_mut() else {
            return;
        };
        let now = Time::of_clock(now);
        let mates: Vec<Mate> = self.bots.iter().filter_map(|bot| watch.mate(bot, now)).collect();

        // Those who believe in an enemy, and whose mates know it. Whoever may go only a part of the way goes that far.
        let to = watch.group().outing_to();
        let believers = mates.iter().filter(|mate| mate.awareness.gun() == Gun::Free);
        let way = |mate: &Mate| to.map_or(Some(0.0), |to| way_m(tactics, mate.stands, to)).filter(|_| mate.comes(to));
        let hands: Vec<Hand> = believers.map(|mate| mate.hand(way(mate))).collect();
        let out = watch.group().sends(&hands);
        let goes = watch.group().goes();
        for bot in self.bots.iter_mut() {
            let is_out = out.contains(&bot.place);
            bot.features.alert.goes_out(is_out.then_some(goes));
        }

        // One who is sent after a silent group; the man at the radio stays there.
        if let Some(Unanswered { by, places }) = watch.unanswered() {
            // How far he leaves his post for an alarm of his own does not count where he is told to go, but one who never leaves it stays.
            let can_go = mates.iter().filter(|mate| mate.man != by && mate.can_look() && mate.kind.may_leave());
            let hands: Vec<Hand> = can_go.map(|mate| mate.hand(walk_m(tactics, mate.stands, places[0]))).collect();
            let goes = watch.group().sends_after(1, &hands).first().copied();
            match goes.and_then(|man| mates.iter().find(|mate| mate.man == man)) {
                Some(mate) => {
                    let until = now.after(time_there_and_back(tactics, mate, &places, tuning.alert.look_s.get()));
                    if let Some(bot) = self.bots.get_mut(mate.man) {
                        bot.features.alert.send_by_radio(places, until, now);
                    }
                    // One who does not set out is missed.
                    if let Some(bot) = self.bots.get_mut(by) {
                        bot.features.alert.mate_is_sent(mate.man, mate.stands);
                    }
                }
                None => log::info!("{side}: nobody can go to look for the group that gives no answer"),
            }
        }

        // Those who go after a mate who did not come where he was waited for.
        if let Some(Awaited { mate: missed, by, at, send }) = watch.awaited() {
            // The one who waited stays where he is.
            let can_go = mates.iter().filter(|mate| mate.man != by && mate.can_look() && mate.kind.may_leave());
            let hands: Vec<Hand> = can_go.map(|mate| mate.hand(walk_m(tactics, mate.stands, at))).collect();
            let sent = watch.group().sends_after(send, &hands);
            if sent.is_empty() {
                log::info!("{side}: nobody can go to look for the man who did not come");
            }
            let sign = Sign { kind: SignKind::NoAnswer, at: Where::At(at), time: now };
            send_to_look(&mut self.bots, by, &sent, &mates, sign, None, now);
            for bot in self.bots.iter_mut().filter(|bot| sent.contains(&bot.place)) {
                bot.features.alert.goes_to_seek(missed);
            }
        }

        // Whoever has turned to a sign, and his mates in hearing of him.
        let Some(faced) = watch.faced() else {
            return;
        };
        let Faced { by, stands, sign, caused_by } = faced;
        let in_hearing = state.knowledge.reach(Word::Call, stands);
        let can_go = mates.iter().filter(|mate| mate.can_look() && in_hearing.reaches(mate.stands));
        let can_go = can_go.filter(|mate| mate.goes_as_far_as(sign.at));
        let hands: Vec<Hand> = can_go.map(|mate| mate.hand(way_m(tactics, mate.stands, sign.at))).collect();
        let looking = mates.iter().filter(|mate| mate.looks()).count();
        let sent: Vec<Place> = watch.group().sends_to_look(looking, &hands);
        send_to_look(&mut self.bots, by, &sent, &mates, sign, caused_by, now);
    }
}

/// Sends these of the `mates` to look into `sign`. The man `by`, at whose word they go, waits for the others among them to set out:
/// one who does not is missed.
fn send_to_look(bots: &mut ScopeBots, by: Place, sent: &[Place], mates: &[Mate], sign: Sign, caused_by: Option<Place>, now: Time) {
    for bot in bots.iter_mut().filter(|bot| sent.contains(&bot.place)) {
        bot.features.alert.send(sign, caused_by, now);
    }
    if let Some(bot) = bots.get_mut(by) {
        for mate in mates.iter().filter(|mate| mate.man != by && sent.contains(&mate.man)) {
            bot.features.alert.mate_is_sent(mate.man, mate.stands);
        }
    }
}
