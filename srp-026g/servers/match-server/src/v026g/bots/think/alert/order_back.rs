//! A camp that goes back for good, and the groups that it takes with it: the rule is the crate's
//! (`camp_tactics::order_back`); here the watch is told what the rule has its men do.

use std::time::Duration;

use camp_tactics::order_back::{Man as Standing, OrderBack, Situation, Step};
use mapdata::Vec3;
use mission::Name;
use mission::words::Bark;

use super::super::super::alert::Time;
use super::super::super::side::Scope;
use super::super::super::side_states::ScopeBots;
use super::giving_ground::{Haven, spot};
use super::Watch;

/// What the mission's author says of the order back of one camp.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Terms {
    /// So many dead that it knows of send it back.
    pub(crate) after_dead: u32,
    /// How long its man speaks on the radio.
    pub(crate) report: Duration,
    /// None: it has no radio at one end, and tells nobody.
    pub(crate) radio: Option<Radio>,
    /// The groups that it takes with it.
    pub(crate) calls: Vec<Scope>,
    /// The man of the mission who gives the order at the other end. None: the mission names nobody, and the radio does it.
    pub(crate) given_by: Option<usize>,
    pub(crate) haven: Haven,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Radio {
    /// Where the camp's man speaks.
    pub(crate) at: Vec3,
    /// The points of the camp's radio and of the other end: both have to work.
    pub(crate) ends: [Name; 2],
}

/// The order back of a watch's camp.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CampOrder {
    terms: Terms,
    rule: OrderBack,
    /// Both ends of its radio work, as the match last said.
    has_radio: bool,
    /// Its man at the radio has spoken.
    has_reported: bool,
    /// Whoever gives the order is there to hear him, as the match last said.
    is_answered: bool,
    /// The order has been given and the match has not taken word of it: whether over the radio.
    news: Option<bool>,
    /// Where the trouble was when it left.
    from: Option<Vec3>,
}

impl CampOrder {
    pub(super) fn as_kept(&self) -> Self {
        let CampOrder { terms, rule, has_radio: _, has_reported: _, is_answered: _, news: _, from } = self;
        Self { terms: terms.clone(), rule: rule.as_kept(), has_radio: false, has_reported: false, is_answered: false, news: None, from: *from }
    }
}

/// That a watch has been ordered back: it stays so for the rest of the run.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ordered {
    pub(super) haven: Haven,
    /// Where the trouble is taken to be that it leaves.
    pub(super) from: Vec3,
    /// Another camp has called it: it is not the one that knows of that trouble.
    pub(super) is_called: bool,
}

impl Watch {
    /// The group's camp has this order back from now on; none: it has none. One that was given is not taken back.
    pub(crate) fn has_order_back(&mut self, terms: Option<Terms>) {
        match (&mut self.order, terms) {
            (Some(order), Some(terms)) => order.terms = terms,
            (None, Some(terms)) => {
                self.order = Some(CampOrder { terms, rule: OrderBack::default(), has_radio: false, has_reported: false, is_answered: false, news: None, from: None });
            }
            (Some(order), None) if order.rule.is_told().is_none() => self.order = None,
            (_, None) => {}
        }
    }

    /// `works`: whether the radio at this point of the map does. `lives`: whether this man of the mission does.
    pub(crate) fn hears_of_radios(&mut self, works: impl Fn(&Name) -> bool, lives: impl Fn(usize) -> bool) {
        if let Some(order) = &mut self.order {
            order.has_radio = order.terms.radio.as_ref().is_some_and(|radio| radio.ends.iter().all(&works));
            order.is_answered = order.terms.given_by.is_none_or(&lives);
        }
    }

    /// Its man at the radio has been there long enough to have spoken.
    pub(super) fn has_reported(&mut self) {
        if let Some(order) = &mut self.order {
            order.has_reported = true;
        }
    }

    /// Steps the order back of its camp and tells the men what it has them do.
    pub(crate) fn orders_back(&mut self, now: u32, bots: &mut ScopeBots) {
        let Some(mut order) = self.order.take() else {
            return;
        };
        let time = Time::of_clock(now);
        let mut men = Vec::new();
        let mut stands = Vec::new();
        for bot in bots.iter() {
            let Some(mate) = self.mate(bot, time) else {
                continue;
            };
            stands.push(mate.stands);
            men.push(Standing {
                id: mate.man,
                at: spot(mate.stands),
                is_free: !mate.has_an_order && bot.features.alert.can_report(),
                is_there: order.terms.haven.ground.has(mate.stands),
            });
        }
        let dead: Vec<usize> = self.group.known_dead().collect();
        let radio = order.terms.radio.as_ref().filter(|_| order.has_radio);
        let situation = Situation { now_ms: now, dead: &dead, men: &men, radio: radio.map(|radio| spot(radio.at)), has_reported: order.has_reported, answers: order.is_answered };
        let report_ms = u32::try_from(order.terms.report.as_millis()).unwrap_or(u32::MAX);
        let step = order.rule.step(&situation, order.terms.after_dead, report_ms);

        let reporter = match step {
            Step::Reports(man) => order.terms.radio.as_ref().map(|radio| (man, radio.at)),
            Step::Stays | Step::Leaves { .. } => None,
        };
        for bot in bots.iter_mut() {
            let at = reporter.filter(|&(man, _)| man == bot.place).map(|(_, at)| at);
            // The players are told of it as of a call for help, and the line stands while he is at it ([`Bots::callers`]).
            if bot.features.alert.reports(at, order.terms.report) {
                bot.features.alert.says(bot.place, Bark::CallsHelp, None);
            }
        }
        if let Step::Leaves { shouts } = step {
            let middle = stands.iter().copied().reduce(|one, other| one + other).map(|sum| sum * (1.0 / stands.len() as f32));
            if order.from.is_none() {
                order.from = self.shot_from().or(middle);
                order.news = order.rule.is_told();
                log::info!("A camp goes back, told over the radio: {:?}", order.rule.is_told());
            }
            if let Some(from) = order.from {
                self.is_ordered_back(Ordered { haven: order.terms.haven.clone(), from, is_called: false });
            }
            for bot in bots.iter_mut().filter(|bot| Some(bot.place) == shouts) {
                bot.features.alert.says(bot.place, Bark::FallsBack, None);
                if let Some(man) = men.iter().position(|man| man.id == bot.place) {
                    self.shouted.push(stands[man]);
                }
            }
        }
        self.order = Some(order);
    }

    /// The groups that its camp's order names.
    pub(crate) fn calls(&self) -> &[Scope] {
        self.order.as_ref().map_or(&[], |order| &order.terms.calls)
    }

    /// Whether it has been ordered back.
    pub(crate) fn has_gone_back(&self) -> bool {
        self.ordered.is_some()
    }

    /// Whether its camp has been ordered back since this was last asked, and if so, whether it was told over the radio.
    pub(crate) fn take_order_given(&mut self) -> Option<bool> {
        self.order.as_mut().and_then(|order| order.news.take())
    }

    /// The groups that its camp takes back with it by now, and what each is told.
    pub(crate) fn calls_back(&self) -> Vec<(Scope, Haven, Vec3)> {
        let Some((order, from)) = self.order.as_ref().and_then(|order| Some((order, order.from?))) else {
            return Vec::new();
        };
        let calls = order.terms.calls.iter().enumerate().filter(|&(called, _)| order.rule.calls_back(called));
        calls.map(|(_, &scope)| (scope, order.terms.haven.clone(), from)).collect()
    }

    /// A man of the group `by` has heard one of this group shout.
    pub(crate) fn is_heard_by(&mut self, by: Scope) {
        if let Some(order) = &mut self.order {
            for (called, _) in order.terms.calls.iter().enumerate().filter(|&(_, &scope)| scope == by) {
                order.rule.is_heard_by(called);
            }
        }
    }

    /// Another camp takes it back with it, to `haven`, from the trouble at `from`.
    pub(crate) fn is_called_back(&mut self, haven: Haven, from: Vec3) {
        self.is_ordered_back(Ordered { haven, from, is_called: true });
    }

    /// Once in a run.
    pub(super) fn is_ordered_back(&mut self, ordered: Ordered) {
        if self.ordered.is_none() {
            self.has_haven(Some(ordered.haven.clone()));
            self.leaves_for_good(ordered.from);
            self.ordered = Some(ordered);
        }
    }

    /// Where its men have shouted since this was last asked.
    pub(crate) fn take_shouted(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.shouted)
    }
}
