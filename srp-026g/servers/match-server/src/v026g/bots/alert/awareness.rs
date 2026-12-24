//! One man's awareness ([`Awareness`]) and what moves it ([`Event`]), in one function ([`Awareness::step`]).
//!
//! Up is fast. Down goes by the clock, each level at its own time, or by a mate's word or an order.

use mission::words::Alert;

use super::super::view::Place;
use super::{Call, Guard, News, Numbers, Sign, Strength, Time, Trouble, Until, Where};

/// What a man himself thinks is going on: one level, with what that level needs and nothing else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Awareness {
    /// At his post or on his round: calm or wary, as his guard is.
    AtPost {
        guard: Guard,
        /// When he was last suspicious for nothing: a second faint sign soon after counts for more.
        stirred: Option<Time>,
    },
    /// He has stopped and faces something. `guard`, here and below: what he goes back to.
    Suspicious { of: Cause, since: Time, guard: Guard },
    /// He looks into a sign.
    Looking { into: Sign, phase: LookPhase, since: Time, guard: Guard },
    /// He believes that an enemy is about.
    Searching { round: Where, since: Time, tell: Tell },
    /// `contact`: when he last sensed the enemy.
    Fighting { enemy: Where, contact: Time, tell: Tell },
}

/// What a suspicious man faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cause {
    Sign(Sign),
    /// This mate has said that he goes to look into the sign.
    Mate(Place, Sign),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LookPhase {
    /// He faces the place. Who of a group goes there is the group's choice.
    Facing,
    Going,
    There,
}

/// Whether the others know yet what a man knows. It goes with him from a search into a fight, so that one incident gives him one
/// such time and no second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tell {
    /// He turns and his gun comes up. He neither fires nor calls out until then.
    Startled { until: Time, trouble: Trouble },
    Told,
}

/// All that can happen to a man.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    /// Nothing new: only time has passed.
    Quiet,
    Sign(Sign),
    /// He is sure of an enemy, who is there; or he was hit, from that way.
    Enemy(Where),
    /// A mate's call that reached him.
    Heard { by: Place, call: Call },
    /// The bell of the site, and the place it is rung for.
    Bell(Where),
    /// His group is now at least so watchful.
    Group(Guard),
    /// His group sends him to look into this.
    Sent(Sign),
    /// He is at the place he went to look at.
    Arrived,
    Order(Order),
}

/// An order of the story that says how alert a man starts on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    /// Attack, hunt, spring the ambush, come in as a wave.
    Against(Where),
    /// Hold or guard a place after an alarm.
    Hold,
    LieInWait,
}

impl Awareness {
    pub(crate) fn at_post(guard: Guard) -> Self {
        Self::AtPost { guard, stirred: None }
    }

    pub(crate) fn level(&self) -> Alert {
        match self {
            Self::AtPost { guard: Guard::Calm, .. } => Alert::Calm,
            Self::AtPost { guard: Guard::Wary { .. }, .. } => Alert::Wary,
            Self::Suspicious { .. } => Alert::Suspicious,
            Self::Looking { .. } => Alert::Looking,
            Self::Searching { .. } => Alert::Searching,
            Self::Fighting { .. } => Alert::Fighting,
        }
    }

    /// His level as the story learns of it. A man inside his two seconds only looks: nobody knows more yet.
    pub(crate) fn level_told(&self) -> Alert {
        match self {
            Self::Searching { tell: Tell::Startled { .. }, .. } | Self::Fighting { tell: Tell::Startled { .. }, .. } => Alert::Looking,
            Self::AtPost { .. }
            | Self::Suspicious { .. }
            | Self::Looking { .. }
            | Self::Searching { tell: Tell::Told, .. }
            | Self::Fighting { tell: Tell::Told, .. } => self.level(),
        }
    }

    /// The man after `event` at `now`, and what he calls out. The time that has passed since his last step counts first.
    pub(crate) fn step(self, now: Time, event: Event, numbers: &Numbers) -> (Self, Vec<Call>) {
        let mut step = Step { now, numbers, calls: Vec::new() };
        let man = step.time_passes(self);
        let man = match event {
            Event::Quiet => man,
            Event::Sign(sign) => step.senses(man, sign),
            Event::Enemy(at) => step.makes_out(man, at),
            Event::Heard { by, call } => step.hears(man, by, call),
            Event::Bell(at) => step.alarmed(man, at),
            Event::Group(guard) => man.at_least(guard),
            Event::Sent(sign) => step.sent(man, sign),
            Event::Arrived => step.arrives(man),
            Event::Order(order) => step.ordered(man, order),
        };
        (man, step.calls)
    }

    /// The same man with a guard not under `least`. A man who searches or fights is above it, and wary for good afterwards.
    fn at_least(self, least: Guard) -> Self {
        match self {
            Self::AtPost { guard, stirred } => Self::AtPost { guard: guard.max(least), stirred },
            Self::Suspicious { of, since, guard } => Self::Suspicious { of, since, guard: guard.max(least) },
            Self::Looking { into, phase, since, guard } => Self::Looking { into, phase, since, guard: guard.max(least) },
            Self::Searching { .. } | Self::Fighting { .. } => self,
        }
    }
}

/// What becomes of a man by himself once a time has run out.
struct Next {
    due: Time,
    man: Awareness,
    call: Option<Call>,
}

/// One step of a man at `now`, and his calls in it.
struct Step<'a> {
    now: Time,
    numbers: &'a Numbers,
    calls: Vec<Call>,
}

impl Step<'_> {
    fn time_passes(&mut self, mut man: Awareness) -> Awareness {
        while let Some(next) = self.next(man).filter(|next| next.due <= self.now) {
            man = next.man;
            self.calls.extend(next.call);
        }
        man
    }

    /// What becomes of `man` if nothing else happens to him; none for a man at a post that he can keep for good.
    fn next(&self, man: Awareness) -> Option<Next> {
        let n = self.numbers;
        Some(match man {
            Awareness::AtPost { guard: Guard::Calm | Guard::WARY_FOR_GOOD, .. } => return None,
            Awareness::AtPost { guard: Guard::Wary { until: Until::At(due) }, stirred } => {
                Next { due, man: Awareness::AtPost { guard: Guard::Calm, stirred }, call: None }
            }
            Awareness::Suspicious { of: Cause::Sign(_), since, guard } => {
                Next { due: since.after(n.faces), man: Awareness::AtPost { guard, stirred: Some(since) }, call: None }
            }
            // His mate should have been back: that is a sign by itself.
            Awareness::Suspicious { of: Cause::Mate(mate, Sign { at, .. }), since, .. } => {
                let due = since.after(n.walk + n.report);
                let trouble = Trouble { news: News::Missed(mate), at };
                Next { due, man: Awareness::Searching { round: at, since: due, tell: self.startled(due, trouble) }, call: None }
            }
            Awareness::Looking { into, phase, since, guard } => {
                let (due, call) = match phase {
                    LookPhase::Facing => (since.after(n.faces), None),
                    LookPhase::Going => (since.after(n.walk), Some(Call::Nothing(into))),
                    LookPhase::There => (since.after(n.look), Some(Call::Nothing(into))),
                };
                Next { due, man: Awareness::at_post(guard.max(n.wary_from(due))), call }
            }
            Awareness::Searching { round, since, tell: Tell::Startled { until, trouble } } => {
                Next { due: until, man: Awareness::Searching { round, since, tell: Tell::Told }, call: Some(Call::Trouble(trouble)) }
            }
            Awareness::Searching { since, tell: Tell::Told, .. } => {
                Next { due: since.after(n.search), man: Awareness::at_post(Guard::WARY_FOR_GOOD), call: None }
            }
            Awareness::Fighting { enemy, contact, tell: Tell::Startled { until, trouble } } => {
                Next { due: until, man: Awareness::Fighting { enemy, contact, tell: Tell::Told }, call: Some(Call::Trouble(trouble)) }
            }
            Awareness::Fighting { enemy, contact, tell: Tell::Told } => {
                let due = contact.after(n.contact);
                Next { due, man: Awareness::Searching { round: enemy, since: due, tell: Tell::Told }, call: None }
            }
        })
    }

    fn senses(&mut self, man: Awareness, sign: Sign) -> Awareness {
        match sign.kind.strength() {
            Strength::Weak => self.stirs(man, sign),
            Strength::Strong => self.looks_into(man, sign),
            Strength::Grave(news) => self.troubled(man, Trouble { news, at: sign.at }),
            Strength::Alarm => self.alarmed(man, sign.at),
            Strength::Far => man.at_least(self.numbers.wary_from(self.now)),
        }
    }

    /// A weak sign.
    fn stirs(&mut self, man: Awareness, sign: Sign) -> Awareness {
        match man {
            Awareness::AtPost { stirred: Some(first), .. } if self.now < first.after(self.numbers.second_sign) => {
                self.looks_into(man, sign)
            }
            Awareness::AtPost { guard, .. } | Awareness::Suspicious { of: Cause::Mate(..), guard, .. } => {
                Awareness::Suspicious { of: Cause::Sign(sign), since: self.now, guard }
            }
            // Steps come one after another. Until he has turned to the first of them they are one sign.
            Awareness::Suspicious { of: Cause::Sign(_), since, guard } if self.now < since.after(self.numbers.turn) => {
                Awareness::Suspicious { of: Cause::Sign(sign), since, guard }
            }
            Awareness::Suspicious { of: Cause::Sign(_), .. }
            | Awareness::Looking { .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => self.looks_into(man, sign),
        }
    }

    /// A strong sign. Whoever is after something already goes on, to the new place.
    fn looks_into(&mut self, man: Awareness, sign: Sign) -> Awareness {
        let since = self.now;
        match man {
            Awareness::AtPost { guard, .. }
            | Awareness::Suspicious { guard, .. }
            | Awareness::Looking { phase: LookPhase::Facing, guard, .. } => {
                Awareness::Looking { into: sign, phase: LookPhase::Facing, since, guard }
            }
            // However often the place moves, his way there has one end.
            Awareness::Looking { phase: LookPhase::Going, since, guard, .. } => {
                Awareness::Looking { into: sign, phase: LookPhase::Going, since, guard }
            }
            Awareness::Looking { phase: LookPhase::There, .. } => self.sent(man, sign),
            Awareness::Searching { tell, .. } => Awareness::Searching { round: sign.at, since, tell },
            Awareness::Fighting { .. } => man,
        }
    }

    /// A grave sign: something that his mates may not know yet.
    fn troubled(&mut self, man: Awareness, trouble: Trouble) -> Awareness {
        let since = self.now;
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Searching { round: trouble.at, since, tell: self.startled(since, trouble) }
            }
            Awareness::Searching { tell, .. } => {
                Awareness::Searching { round: trouble.at, since, tell: self.has_more_to_tell(tell, trouble) }
            }
            Awareness::Fighting { .. } => man,
        }
    }

    fn makes_out(&mut self, man: Awareness, at: Where) -> Awareness {
        let contact = self.now;
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled(contact, Trouble { news: News::Enemy, at }) }
            }
            Awareness::Searching { tell, .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.has_more_to_tell(tell, Trouble { news: News::Enemy, at }) }
            }
            Awareness::Fighting { enemy, tell, .. } => {
                let enemy = enemy.then(at);
                let tell = match tell {
                    Tell::Startled { until, .. } => Tell::Startled { until, trouble: Trouble { news: News::Enemy, at: enemy } },
                    Tell::Told => Tell::Told,
                };
                Awareness::Fighting { enemy, contact, tell }
            }
        }
    }

    fn startled(&self, since: Time, trouble: Trouble) -> Tell {
        Tell::Startled { until: since.after(self.numbers.startle), trouble }
    }

    /// A man who still holds his tongue keeps the gravest thing he knows; one who has told says it at once.
    fn has_more_to_tell(&mut self, tell: Tell, trouble: Trouble) -> Tell {
        match tell {
            Tell::Startled { until, trouble: known } => Tell::Startled { until, trouble: known.or_graver(trouble) },
            Tell::Told => {
                self.calls.push(Call::Trouble(trouble));
                Tell::Told
            }
        }
    }

    /// An alarm that everybody near has: he holds his tongue no longer.
    fn alarmed(&mut self, man: Awareness, at: Where) -> Awareness {
        let since = self.now;
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Searching { round: at, since, tell: Tell::Told }
            }
            Awareness::Searching { tell, .. } => Awareness::Searching { round: at, since, tell: self.speaks(tell) },
            Awareness::Fighting { enemy, contact, tell } => Awareness::Fighting { enemy, contact, tell: self.speaks(tell) },
        }
    }

    fn speaks(&mut self, tell: Tell) -> Tell {
        match tell {
            Tell::Startled { trouble, .. } => self.calls.push(Call::Trouble(trouble)),
            Tell::Told => {}
        }
        Tell::Told
    }

    fn hears(&mut self, man: Awareness, by: Place, call: Call) -> Awareness {
        match call {
            Call::Look(sign) => self.watches(man, by, sign),
            Call::Nothing(_) => match man {
                Awareness::Suspicious { of: Cause::Mate(mate, _), guard, .. } if mate == by => Awareness::at_post(guard),
                Awareness::AtPost { .. }
                | Awareness::Suspicious { .. }
                | Awareness::Looking { .. }
                | Awareness::Searching { .. }
                | Awareness::Fighting { .. } => man,
            },
            Call::Trouble(trouble) => self.alarmed(man, trouble.at),
        }
    }

    /// A mate goes to look. Whoever is not on his own way to something watches him.
    fn watches(&self, man: Awareness, mate: Place, goes_to: Sign) -> Awareness {
        match man {
            Awareness::AtPost { guard, .. }
            | Awareness::Suspicious { guard, .. }
            | Awareness::Looking { phase: LookPhase::Facing, guard, .. } => {
                Awareness::Suspicious { of: Cause::Mate(mate, goes_to), since: self.now, guard }
            }
            Awareness::Looking { phase: LookPhase::Going | LookPhase::There, .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => man,
        }
    }

    /// He sets out, and says so.
    fn sent(&mut self, man: Awareness, sign: Sign) -> Awareness {
        match man {
            Awareness::AtPost { guard, .. } | Awareness::Suspicious { guard, .. } | Awareness::Looking { guard, .. } => {
                self.calls.push(Call::Look(sign));
                Awareness::Looking { into: sign, phase: LookPhase::Going, since: self.now, guard }
            }
            Awareness::Searching { .. } | Awareness::Fighting { .. } => man,
        }
    }

    fn arrives(&self, man: Awareness) -> Awareness {
        match man {
            Awareness::Looking { into, phase: LookPhase::Going, guard, .. } => {
                Awareness::Looking { into, phase: LookPhase::There, since: self.now, guard }
            }
            Awareness::AtPost { .. }
            | Awareness::Suspicious { .. }
            | Awareness::Looking { phase: LookPhase::Facing | LookPhase::There, .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => man,
        }
    }

    /// No order takes a man out of a fight.
    fn ordered(&mut self, man: Awareness, order: Order) -> Awareness {
        match man {
            Awareness::Fighting { .. } => return man,
            Awareness::Searching { tell, .. } => {
                self.speaks(tell);
            }
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {}
        }
        match order {
            Order::Against(at) => Awareness::Searching { round: at, since: self.now, tell: Tell::Told },
            Order::Hold => Awareness::at_post(Guard::WARY_FOR_GOOD),
            Order::LieInWait => Awareness::at_post(Guard::Calm),
        }
    }
}
