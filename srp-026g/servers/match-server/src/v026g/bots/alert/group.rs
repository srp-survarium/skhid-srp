//! What a group of a mission has been told ([`GroupAlarm`]) and what it knows of its men ([`Known`]).
//!
//! A man can be above his group: he alone looks into a noise. The group learns of it when he calls out.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Duration;

use mission::words::{Alarm, Alert};

use super::super::view::Place;
use super::outing::{Outing, Report, who_goes};
use super::{Call, Goes, Guard, Hand, Man, News, Numbers, Sign, Time, Until, Where};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupAlarm {
    OnGuard(Guard),
    /// It is in a fight, or was a moment ago. `contact`: when it last knew of an enemy.
    Raised { contact: Time },
}

/// What a group knows of one of its men. Whoever hands out posts and meetings asks this, not who is alive: a man killed unseen
/// keeps his post until his group knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Known {
    Present,
    /// He is not where he should be.
    Missed,
    Dead,
}

/// All that can happen to a group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GroupEvent {
    /// Nothing new: only time has passed.
    Quiet,
    /// One of its men calls out.
    Called { by: Place, call: Call },
    /// The same from afar: `by` is out alone, and `reach_m` metres from his post at the most, or has gone to help one who is.
    CalledFromAfar { by: Place, reach_m: f32, call: Call },
    /// All of it knows of an enemy at once: the story's alarm; or a man who has told senses him still.
    EnemyAbout,
    /// The bell of its site rings for an enemy there.
    Bell(Where),
    /// A loud gun or a blast near it, there. Every man of it heard that.
    Bang(Where),
    /// One of its men died, whoever saw it.
    Fell { man: Place, to: Shot },
    /// Trouble elsewhere, over the radio: another group is raised, or gives no answer.
    Radio,
    /// A noise from outside the ground that the group keeps to.
    NoiseAfar,
    /// A man of it did not come where a mate waited for him.
    Missed(Place),
    /// One whom it missed is there again.
    Back(Place),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shot {
    /// Every man heard it, and one of them does not answer.
    Loud,
    Quiet,
}

/// What a checkpoint keeps of a group: how watchful it is, no higher than wary, and the most that it ever was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeptGroup {
    guard: KeptGuard,
    highest: Alarm,
}

/// A [`Guard`] that does not name a moment of the match.
#[derive(Clone, Copy, Debug, PartialEq)]
enum KeptGuard {
    Calm,
    /// So much of a small scare was left.
    Wary { left: Duration },
    WaryForGood,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    alarm: GroupAlarm,
    /// The most it ever was.
    highest: Alarm,
    vain: Option<VainLooks>,
    men: BTreeMap<Place, Known>,
    /// The trouble that men of it go to, until nobody believes in an enemy any more.
    outing: Option<Outing>,
}

/// The looks that found nothing, forgotten some time after the last: else one noise after another would draw a man away for ever.
#[derive(Clone, Copy, Debug, PartialEq)]
struct VainLooks {
    count: u8,
    last: Sign,
    forgotten: Time,
}

impl GroupAlarm {
    fn level(self) -> Alarm {
        match self {
            Self::OnGuard(Guard::Calm) => Alarm::Calm,
            Self::OnGuard(Guard::Wary { .. }) => Alarm::Wary,
            Self::Raised { .. } => Alarm::Fighting,
        }
    }
}

impl Group {
    pub(crate) fn new(men: impl IntoIterator<Item = Place>, guard: Guard) -> Self {
        let alarm = GroupAlarm::OnGuard(guard);
        Self { alarm, highest: alarm.level(), vain: None, men: men.into_iter().map(|man| (man, Known::Present)).collect(), outing: None }
    }

    /// As of `now`. Its men, the looks that found nothing and whoever was out are of the moment: nobody of it is in the
    /// match as a restart begins it anew. Every field is named: a new one has to be decided here.
    pub(crate) fn as_kept(&self, now: Time) -> KeptGroup {
        let Group { alarm, highest, vain: _, men: _, outing: _ } = self;
        let guard = match *alarm {
            GroupAlarm::OnGuard(Guard::Wary { until: Until::At(end) }) if end > now => KeptGuard::Wary { left: end.since(now) },
            GroupAlarm::OnGuard(Guard::Calm | Guard::Wary { until: Until::At(_) }) => KeptGuard::Calm,
            GroupAlarm::OnGuard(Guard::Wary { until: Until::EndOfRun }) | GroupAlarm::Raised { .. } => KeptGuard::WaryForGood,
        };
        KeptGroup { guard, highest: *highest }
    }

    /// Goes on from what was kept of it, at `now`.
    pub(crate) fn goes_on_from(&mut self, kept: KeptGroup, now: Time) {
        let guard = match kept.guard {
            KeptGuard::Calm => Guard::Calm,
            KeptGuard::Wary { left } => Guard::Wary { until: Until::At(now.after(left)) },
            KeptGuard::WaryForGood => Guard::WARY_FOR_GOOD,
        };
        self.alarm = GroupAlarm::OnGuard(guard);
        self.highest = kept.highest;
    }

    /// A man of it comes in at this place. Who was there before him is forgotten.
    pub(crate) fn is_joined_by(&mut self, man: Place) {
        self.men.insert(man, Known::Present);
    }

    /// Nobody of it is at this place any more.
    pub(crate) fn has_no_more(&mut self, man: Place) {
        self.men.remove(&man);
    }

    pub(crate) fn step(&mut self, now: Time, event: GroupEvent, numbers: &Numbers) {
        self.time_passes(now, numbers);
        match event {
            GroupEvent::Quiet => {}
            GroupEvent::Called { by, call } => {
                self.learns(by, Known::Present);
                self.called(call, None, now, numbers);
            }
            GroupEvent::CalledFromAfar { by, reach_m, call } => {
                self.learns(by, Known::Present);
                // Whoever has gone to help speaks for the one who called first.
                let first = self.outing.and_then(Outing::report);
                self.called(call, first.or(Some(Report { by, reach_m })), now, numbers);
            }
            GroupEvent::EnemyAbout => self.raise(now),
            GroupEvent::Bang(at) => {
                self.raise(now);
                self.goes_to(Outing::to_a_bang(at));
            }
            GroupEvent::Bell(at) => {
                self.raise(now);
                self.goes_to(Outing::to_the_enemy_of_a_bell(at));
            }
            GroupEvent::Fell { man, to: Shot::Loud } => {
                self.learns(man, Known::Dead);
                self.raise(now);
            }
            // His group goes on reckoning with him until a mate says that he is gone.
            GroupEvent::Fell { man: _, to: Shot::Quiet } => {}
            GroupEvent::Radio => self.at_least(Guard::WARY_FOR_GOOD),
            GroupEvent::NoiseAfar => self.at_least(numbers.wary_from(now)),
            GroupEvent::Back(man) => self.learns(man, Known::Present),
            GroupEvent::Missed(man) => {
                self.learns(man, Known::Missed);
                self.at_least(Guard::WARY_FOR_GOOD);
            }
        }
        self.highest = self.highest.max(self.alarm.level());
    }

    pub(crate) fn alarm(&self) -> GroupAlarm {
        self.alarm
    }

    /// How watchful a man of it is at the least, wherever he stands.
    pub(crate) fn guard(&self) -> Guard {
        match self.alarm {
            GroupAlarm::OnGuard(guard) => guard,
            GroupAlarm::Raised { .. } => Guard::WARY_FOR_GOOD,
        }
    }

    /// What it knows of `man`; none if he is not one of its men.
    pub(crate) fn known(&self, man: Place) -> Option<Known> {
        self.men.get(&man).copied()
    }

    /// Whom of `hands` it sends to look into a sign, while `looking` of its men are on a look already: one man, or two soon after a look
    /// that found nothing.
    pub(crate) fn sends_to_look(&self, looking: usize, hands: &[Hand]) -> Vec<Place> {
        let men = if self.vain.is_some() { 2_usize } else { 1 };
        who_goes(men.saturating_sub(looking), hands)
    }

    /// Who of `hands` goes after those of whom nothing is heard: `count` of them.
    pub(crate) fn sends_after(&self, count: usize, hands: &[Hand]) -> Vec<Place> {
        who_goes(count, hands)
    }

    /// Its men whom it knows to be dead.
    pub(crate) fn known_dead(&self) -> impl Iterator<Item = Place> + '_ {
        self.men.iter().filter(|&(_, &known)| known == Known::Dead).map(|(&man, _)| man)
    }

    /// Whether it counts on `man`: on one who died and whom nobody has found or missed as on any other.
    pub(crate) fn counts_on(&self, man: Place) -> bool {
        self.known(man) == Some(Known::Present)
    }

    /// The place of the trouble that men of it go to.
    pub(crate) fn outing_to(&self) -> Option<Where> {
        self.outing.map(|outing| outing.to)
    }

    /// For what those leave their posts whom it [`sends`](Self::sends).
    pub(crate) fn goes(&self) -> Goes {
        self.outing.map_or(Goes::ToTheTrouble, Outing::goes)
    }

    /// Who leaves his post of `hands`, all of its men who believe in an enemy. Without an outing each goes where an order sends him.
    /// With nobody left who believes in one the outing is over.
    pub(crate) fn sends(&mut self, hands: &[Hand]) -> Vec<Place> {
        self.outing = self.outing.filter(|_| !hands.is_empty());
        self.outing.map_or_else(|| hands.iter().map(|hand| hand.man).collect(), |outing| outing.takes(hands))
    }

    /// Who of `hands`, whose ways are those to the bell or the radio, runs to it: the nearest who does not go to a trouble with one other man.
    pub(crate) fn sends_to_run(&self, hands: &[Hand]) -> Option<Place> {
        let may_leave_the_others = self.outing.is_none_or(Outing::takes_everybody);
        let free = hands.iter().filter(|hand| may_leave_the_others || !hand.is_out);
        let free: Vec<Hand> = free.map(|&hand| Hand { is_out: false, ..hand }).collect();
        who_goes(1, &free).first().copied()
    }

    /// `was-alarmed()` of the mission language. A man who was stopped before he told anybody has not moved it.
    pub(crate) fn was_alarmed(&self) -> Alarm {
        self.highest
    }

    /// `alert()` of the mission language: the group's alarm or its most aware man, whichever is higher.
    pub(crate) fn alert<'a>(&self, men: impl IntoIterator<Item = &'a Man>) -> Alert {
        let alarm = match self.alarm.level() {
            Alarm::Calm => Alert::Calm,
            Alarm::Wary => Alert::Wary,
            Alarm::Fighting => Alert::Fighting,
        };
        men.into_iter().map(Man::level_told).fold(alarm, Alert::max)
    }

    fn time_passes(&mut self, now: Time, numbers: &Numbers) {
        if let GroupAlarm::Raised { contact } = self.alarm
            // Its last man may search this long: nobody takes up a post on guard while one of them still looks.
            && contact.after(numbers.contact + numbers.search_latest) <= now
        {
            self.alarm = GroupAlarm::OnGuard(Guard::WARY_FOR_GOOD);
        }
        if let GroupAlarm::OnGuard(Guard::Wary { until: Until::At(end) }) = self.alarm
            && end <= now
        {
            self.alarm = GroupAlarm::OnGuard(Guard::Calm);
        }
        self.vain = self.vain.filter(|vain| now < vain.forgotten);
    }

    fn called(&mut self, call: Call, report: Option<Report>, now: Time, numbers: &Numbers) {
        match call {
            Call::Look(_) | Call::Goes { .. } | Call::BreaksOff => {}
            Call::Nothing(sign) => self.looked_in_vain(sign, now, numbers),
            Call::Trouble(trouble) => {
                self.goes_to(report.map_or(Outing::of(trouble), |report| Outing::to_him_who_reports(trouble, report)));
                match trouble.news {
                    News::Missed(mate) => {
                        self.learns(mate, Known::Missed);
                        self.at_least(Guard::WARY_FOR_GOOD);
                    }
                    News::Body(mate) => {
                        self.learns(mate, Known::Dead);
                        self.at_least(Guard::WARY_FOR_GOOD);
                    }
                    News::ShotAt => self.at_least(Guard::WARY_FOR_GOOD),
                    News::ManDown(mate) => {
                        self.learns(mate, Known::Dead);
                        self.raise(now);
                    }
                    News::Enemy => self.raise(now),
                }
            }
        }
    }

    fn goes_to(&mut self, outing: Outing) {
        self.outing = Some(self.outing.map_or(outing, |before| before.then(outing)));
    }

    /// Two men may have gone for the one sign: it counts once.
    fn looked_in_vain(&mut self, sign: Sign, now: Time, numbers: &Numbers) {
        let before = match self.vain {
            Some(vain) if vain.last == sign => return,
            Some(vain) => vain.count,
            None => 0,
        };
        let count = before.saturating_add(1);
        self.vain = Some(VainLooks { count, last: sign, forgotten: now.after(numbers.vain_look) });
        self.at_least(if count < numbers.vain_looks { numbers.wary_from(now) } else { Guard::WARY_FOR_GOOD });
    }

    fn raise(&mut self, contact: Time) {
        self.alarm = GroupAlarm::Raised { contact };
    }

    /// It stays on guard to the end of the run: a man of it was posted so.
    pub(crate) fn stands_guard(&mut self) {
        self.at_least(Guard::WARY_FOR_GOOD);
    }

    fn at_least(&mut self, least: Guard) {
        match self.alarm {
            GroupAlarm::OnGuard(guard) => self.alarm = GroupAlarm::OnGuard(guard.max(least)),
            GroupAlarm::Raised { .. } => {}
        }
    }

    /// The dead stay dead, and only its own men are its concern.
    fn learns(&mut self, man: Place, news: Known) {
        if let Some(known) = self.men.get_mut(&man).filter(|known| **known != Known::Dead) {
            *known = news;
        }
    }
}
