//! What a man of a mission's group makes of a mate who dies: he hears his cry, sees him fall, or finds him where he lies. A man whom
//! nobody saw or heard die is at his post for his group until then ([`Group::known`]), or until he who walks or sits with him misses him.

use mapdata::Vec3;
use mission::cast::Patrol;

use super::super::super::alert::{Event, Eyes, GroupEvent, Known, Noise, Shot, Sign, SignKind, Time, Where};
use super::super::super::sense::Senses;
use super::super::super::view::{Place, PlaceView};
use super::super::Due;
use super::Watch;

/// A man of a group who died, and where he lies: for as long as the match lasts, whatever becomes of his body in the games.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fallen {
    man: Place,
    at: Vec3,
}

/// In metres over the place where a man died: the middle of him as he falls, and as he lies.
const FALLS_AT: f32 = 1.0;
const LIES_AT: f32 = 0.3;

impl Watch {
    /// One of its men died there.
    pub(crate) fn falls(&mut self, man: Place, at: Vec3, died: u32, to: Shot) {
        self.group.step(Time::of_clock(died), GroupEvent::Fell { man, to }, &self.numbers);
        self.fallen.push(Fallen { man, at });
    }
}

/// What a man of the group who sees by `eyes` learns of his mates' deaths in this think. `beside`: the mates he walks or sits with.
/// `has_heard`: of how many of the dead he had news.
pub(super) fn events(due: &Due, eyes: Option<&Eyes>, watch: &Watch, beside: &[Place], has_heard: &mut usize) -> Vec<Event> {
    let news_from = std::mem::replace(has_heard, watch.fallen.len());
    let sees = Sees { due, senses: Senses::by(eyes, due.tuning) };
    let of_one = |(nth, fallen): (usize, &Fallen)| {
        let is_news = nth >= news_from;
        if fallen.man == due.me.place {
            return None;
        }
        if watch.group.known(fallen.man) == Some(Known::Dead) {
            return is_news.then_some(Event::Dead(fallen.man));
        }
        let (away, at) = (due.me.feet.distance_xz(fallen.at), Where::At(fallen.at));
        let kind = if is_news && away <= due.tuning.alert.hears.cry_m.get() {
            SignKind::Heard(Noise::Cry(fallen.man))
        } else if is_news && sees.him_fall(fallen) {
            SignKind::MateFell(fallen.man)
        } else if sees.him_lie(fallen) {
            SignKind::Body(fallen.man)
        } else {
            let is_beside = beside.contains(&fallen.man) && f64::from(away) <= Patrol::PAIR_APART.0;
            return (is_news && is_beside).then_some(Event::Silent { mate: fallen.man, at });
        };
        Some(Event::Sign(Sign { kind, at, time: Time::of_clock(due.now) }))
    };
    watch.fallen.iter().enumerate().filter_map(of_one).collect()
}

/// What a man can see of a mate at his death and after it.
struct Sees<'a> {
    due: &'a Due<'a>,
    senses: Senses,
}

impl Sees<'_> {
    /// As far as he sees any man.
    fn him_fall(&self, fallen: &Fallen) -> bool {
        let Some(him) = self.due.view.place(fallen.man) else {
            return false;
        };
        self.senses.reach(self.due.me, &PlaceView { feet: fallen.at, ..him.clone() }) && self.in_clear_line(fallen.at, FALLS_AT)
    }

    /// A man who lies there does not move: he is seen only near by, and in grass nearer still.
    fn him_lie(&self, fallen: &Fallen) -> bool {
        let Due { me, tactics, tuning, .. } = *self.due;
        let bodies = &tuning.alert.bodies;
        let away = me.feet.distance_xz(fallen.at);
        away <= bodies.seen_m.get()
            && self.him_fall(fallen)
            && self.in_clear_line(fallen.at, LIES_AT)
            && (away <= bodies.seen_in_grass_m.get() || tactics.leaves.hidden(me.eye(), fallen.at, true) < bodies.grass_hides.get())
    }

    fn in_clear_line(&self, at: Vec3, up: f32) -> bool {
        let Due { view, me, tactics, tuning, .. } = *self.due;
        let (eye, him) = (me.eye(), at + Vec3::new(0.0, up, 0.0));
        !view.smoke.veil(view.clock, &tuning.smoke).hides(eye, him) && tactics.world.sight.visible(eye, him)
    }
}

#[cfg(test)]
mod tests {
    use mission::words::Alert;

    use super::super::super::super::alert::Kind;
    use super::super::super::super::leaves::Leaves;
    use super::super::super::super::objective::{Mode, TeamMode};
    use super::super::super::super::plays::tests::Scenario;
    use super::super::super::super::tuning::Tuning;
    use super::*;

    const MATE: Place = 1;

    /// He looks straight at the place, and it is no news to him that his mate is gone.
    #[test]
    fn a_man_who_lies_there_is_found_from_near_by_and_in_grass_from_nearer_still() {
        for (away_m, hidden, is_found) in [(14.9, 0.0, true), (15.1, 0.0, false), (14.9, 0.6, true), (14.9, 0.8, false), (2.9, 0.8, true)] {
            let stands = Vec3::new(20.0, 0.0, 15.0);
            let lies = stands + Vec3::new(0.0, 0.0, away_m);
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = 0.0;
            s.bot(MATE, 0, lies);
            s.tactics.leaves = Leaves::hiding(hidden);
            let mut watch = Watch::for_test([0, MATE]);
            watch.falls(MATE, lies, 0, Shot::Quiet);
            let due = Due { now: 60_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
            let found = Sign { kind: SignKind::Body(MATE), at: Where::At(lies), time: Time::of_clock(due.now) };
            let want = if is_found { vec![Event::Sign(found)] } else { vec![] };
            assert_eq!(events(&due, None, &watch, &[MATE], &mut 1), want, "{away_m} m away, {hidden} of him hidden");
        }
    }

    /// He falls behind the man's back, to a gun that nobody hears.
    #[test]
    fn whoever_walks_or_sits_with_a_man_is_struck_by_his_silence() {
        let stands = Vec3::new(20.0, 0.0, 15.0);
        for (away_m, beside, is_struck) in [(9.9, vec![MATE], true), (10.1, vec![MATE], false), (9.9, vec![], false)] {
            let falls = stands - Vec3::new(0.0, 0.0, away_m);
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = 0.0;
            s.bot(MATE, 0, falls);
            let mut watch = Watch::for_test([0, MATE]);
            watch.falls(MATE, falls, 0, Shot::Quiet);
            let tuning = Tuning::default();
            let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &tuning };
            let eyes = Eyes::of(Alert::Calm, &Kind::ANY_MAN, watch.numbers.notice, &tuning.alert.eyes);
            let mut has_heard = 0;
            let mut learns = || events(&due, eyes.as_ref(), &watch, &beside, &mut has_heard);
            let silent = Event::Silent { mate: MATE, at: Where::At(falls) };
            assert_eq!(learns(), if is_struck { vec![silent] } else { vec![] }, "{away_m} m away, beside {beside:?}");
            assert_eq!(learns(), [], "once");
        }
    }
}
