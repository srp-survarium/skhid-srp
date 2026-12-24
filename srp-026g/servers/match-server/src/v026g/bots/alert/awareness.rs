//! One man's awareness ([`Awareness`]) and what moves it ([`Event`]), in one function ([`Awareness::step`]).
//!
//! Up is fast. Down goes by the clock, each level at its own time, or by a mate's word or an order.

use mission::words::Alert;

use super::super::view::Place;
use super::{Call, Guard, News, Numbers, Sign, Strength, Time, Trouble, Until, Where};

/// What a man himself thinks is going on: one level, with what that level needs and nothing else.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Awareness {
    /// At his post or on his round.
    AtPost { ease: Ease },
    /// He has stopped and faces something.
    Suspicious { of: Sign, since: Time, ease: Ease },
    /// He looks into a sign.
    Looking { into: Sign, phase: LookPhase, since: Time, ease: Ease },
    /// He believes that an enemy is about.
    Searching { round: Where, since: Time, tell: Tell },
    /// `contact`: when he last sensed the enemy.
    Fighting { enemy: Where, contact: Time, tell: Tell },
}

/// What a man who is not alarmed keeps in mind besides the thing before him, and goes back to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ease {
    guard: Guard,
    /// When he was last suspicious for nothing: a second faint sign soon after counts for more.
    stirred: Option<Time>,
    /// The mates who said that they go to look, and have not reported. He watches for them whatever else he hears.
    watched: Vec<Watched>,
}

#[derive(Clone, Debug, PartialEq)]
struct Watched {
    mate: Place,
    goes_to: Where,
    since: Time,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LookPhase {
    /// He faces the place. Who of a group goes there is the group's choice.
    Facing,
    Going,
    /// He looks round, and turns to what he senses near by.
    There { faces: Where },
}

/// Whether the others know yet what a man knows. It goes with him from a search into a fight, so that one incident gives him one
/// such time and no second.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tell {
    /// He turns and his gun comes up. He neither fires nor calls out until then, and tells all of it at once: `troubles`, the
    /// gravest last, for his mates go to the place they hear last.
    Startled { until: Time, troubles: Vec<Trouble> },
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

impl Ease {
    fn new(guard: Guard) -> Self {
        Self { guard, stirred: None, watched: Vec::new() }
    }

    fn at_least(self, least: Guard) -> Self {
        Self { guard: self.guard.max(least), ..self }
    }

    fn watching(mut self, mate: Place, goes_to: Where, since: Time) -> Self {
        self.watched.retain(|watched| watched.mate != mate);
        self.watched.push(Watched { mate, goes_to, since });
        self
    }

    fn hears_from(mut self, mate: Place) -> Self {
        self.watched.retain(|watched| watched.mate != mate);
        self
    }
}

impl Tell {
    /// With one thing more to tell, while he still holds his tongue. Of one mate he tells the gravest alone.
    fn with(self, trouble: Trouble) -> Self {
        match self {
            Self::Startled { until, mut troubles } => {
                if !troubles.iter().any(|known| known.news > trouble.news && known.news.covers(trouble.news)) {
                    troubles.retain(|known| !trouble.news.covers(known.news));
                    let graver = troubles.partition_point(|known| known.news < trouble.news);
                    troubles.insert(graver, trouble);
                }
                Self::Startled { until, troubles }
            }
            Self::Told => Self::Told,
        }
    }
}

impl Awareness {
    pub(crate) fn at_post(guard: Guard) -> Self {
        Self::AtPost { ease: Ease::new(guard) }
    }

    /// A man who watches a mate go to look has stopped for it: he is suspicious.
    pub(crate) fn level(&self) -> Alert {
        match self {
            Self::AtPost { ease } if !ease.watched.is_empty() => Alert::Suspicious,
            Self::AtPost { ease: Ease { guard: Guard::Calm, .. } } => Alert::Calm,
            Self::AtPost { ease: Ease { guard: Guard::Wary { .. }, .. } } => Alert::Wary,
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
            Event::Group(guard) => man.with_ease(|ease| ease.at_least(guard)),
            Event::Sent(sign) => step.sent(man, sign),
            Event::Arrived => step.arrives(man),
            Event::Order(order) => step.ordered(man, order),
        };
        (man, step.calls)
    }

    /// The same man with something changed in what he keeps in mind. One who searches or fights keeps nothing of it, and is wary for
    /// good afterwards.
    fn with_ease(self, change: impl FnOnce(Ease) -> Ease) -> Self {
        match self {
            Self::AtPost { ease } => Self::AtPost { ease: change(ease) },
            Self::Suspicious { of, since, ease } => Self::Suspicious { of, since, ease: change(ease) },
            Self::Looking { into, phase, since, ease } => Self::Looking { into, phase, since, ease: change(ease) },
            Self::Searching { .. } | Self::Fighting { .. } => self,
        }
    }

    /// The same man sent to a post. He still watches for the mates who went to look.
    fn posted(self, guard: Guard) -> Self {
        let watched = match self {
            Self::AtPost { ease } | Self::Suspicious { ease, .. } | Self::Looking { ease, .. } => ease.watched,
            Self::Searching { .. } | Self::Fighting { .. } => Vec::new(),
        };
        Self::AtPost { ease: Ease { watched, ..Ease::new(guard) } }
    }
}

/// What becomes of a man by himself once a time has run out.
struct Next {
    due: Time,
    man: Awareness,
    calls: Vec<Call>,
}

impl Next {
    fn silently(due: Time, man: Awareness) -> Self {
        Self { due, man, calls: Vec::new() }
    }
}

/// One step of a man at `now`, and his calls in it.
struct Step<'a> {
    now: Time,
    numbers: &'a Numbers,
    calls: Vec<Call>,
}

impl Step<'_> {
    fn time_passes(&mut self, mut man: Awareness) -> Awareness {
        while let Some(next) = self.next(&man).filter(|next| next.due <= self.now) {
            man = next.man;
            self.calls.extend(next.calls);
        }
        man
    }

    /// What becomes of `man` if nothing else happens to him; none for a man at a post that he can keep for good.
    fn next(&self, man: &Awareness) -> Option<Next> {
        let missed = match man {
            Awareness::AtPost { ease } | Awareness::Suspicious { ease, .. } | Awareness::Looking { ease, .. } => self.misses_a_mate(ease),
            Awareness::Searching { .. } | Awareness::Fighting { .. } => None,
        };
        missed.into_iter().chain(self.goes_down(man)).min_by_key(|next| next.due)
    }

    /// A mate who went to look should have been back: that is a sign by itself. He tells of all who are overdue by the time he speaks.
    fn misses_a_mate(&self, ease: &Ease) -> Option<Next> {
        let overdue = |watched: &Watched| watched.since.after(self.numbers.walk + self.numbers.report);
        let missed = |watched: &Watched| Trouble { news: News::Missed(watched.mate), at: watched.goes_to };
        let first = ease.watched.iter().min_by_key(|watched| overdue(watched))?;
        let since = overdue(first);
        let by_then = ease.watched.iter().filter(|watched| overdue(watched) <= since.after(self.numbers.startle));
        let tell = by_then.fold(self.startled(since, missed(first)), |tell, watched| tell.with(missed(watched)));
        Some(Next::silently(since, Awareness::Searching { round: first.goes_to, since, tell }))
    }

    /// Each level's own time.
    fn goes_down(&self, man: &Awareness) -> Option<Next> {
        let n = self.numbers;
        Some(match man {
            Awareness::AtPost { ease } => match ease.guard {
                Guard::Calm | Guard::WARY_FOR_GOOD => return None,
                Guard::Wary { until: Until::At(due) } => {
                    Next::silently(due, Awareness::AtPost { ease: Ease { guard: Guard::Calm, ..ease.clone() } })
                }
            },
            Awareness::Suspicious { since, ease, .. } => {
                let ease = Ease { stirred: Some(*since), ..ease.clone() };
                Next::silently(since.after(n.faces), Awareness::AtPost { ease })
            }
            Awareness::Looking { into, phase, since, ease } => {
                let (due, calls) = match phase {
                    LookPhase::Facing => (since.after(n.faces), vec![]),
                    LookPhase::Going => (since.after(n.walk), vec![Call::Nothing(*into)]),
                    LookPhase::There { .. } => (since.after(n.look), vec![Call::Nothing(*into)]),
                };
                let ease = Ease { stirred: None, ..ease.clone() }.at_least(n.wary_from(due));
                Next { due, man: Awareness::AtPost { ease }, calls }
            }
            Awareness::Searching { round, since, tell: Tell::Startled { until, troubles } } => {
                let man = Awareness::Searching { round: *round, since: *since, tell: Tell::Told };
                Next { due: *until, man, calls: called(troubles) }
            }
            Awareness::Searching { since, tell: Tell::Told, .. } => {
                Next::silently(since.after(n.search), Awareness::at_post(Guard::WARY_FOR_GOOD))
            }
            Awareness::Fighting { enemy, contact, tell: Tell::Startled { until, troubles } } => {
                let man = Awareness::Fighting { enemy: *enemy, contact: *contact, tell: Tell::Told };
                Next { due: *until, man, calls: called(troubles) }
            }
            Awareness::Fighting { enemy, contact, tell: Tell::Told } => {
                let due = contact.after(n.contact);
                Next::silently(due, Awareness::Searching { round: *enemy, since: due, tell: Tell::Told })
            }
        })
    }

    fn senses(&mut self, man: Awareness, sign: Sign) -> Awareness {
        match sign.kind.strength() {
            Strength::Weak => self.stirs(man, sign),
            Strength::Strong => self.looks_into(man, sign),
            Strength::Grave(news) => self.troubled(man, Trouble { news, at: sign.at }),
            Strength::Alarm => self.alarmed(man, sign.at),
            Strength::Far => {
                let wary = self.numbers.wary_from(self.now);
                man.with_ease(|ease| ease.at_least(wary))
            }
        }
    }

    /// A weak sign.
    fn stirs(&mut self, man: Awareness, sign: Sign) -> Awareness {
        let soon_after = |first: Time| self.now < first.after(self.numbers.second_sign);
        match man {
            Awareness::AtPost { ease } if !ease.stirred.is_some_and(soon_after) => {
                Awareness::Suspicious { of: sign, since: self.now, ease }
            }
            // Steps come one after another. Until he has turned to the first of them they are one sign.
            Awareness::Suspicious { since, ease, .. } if self.now < since.after(self.numbers.turn) => {
                Awareness::Suspicious { of: sign, since, ease }
            }
            Awareness::AtPost { .. }
            | Awareness::Suspicious { .. }
            | Awareness::Looking { .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => self.looks_into(man, sign),
        }
    }

    /// A strong sign. Whoever is after something already goes on, to the new place.
    fn looks_into(&mut self, man: Awareness, sign: Sign) -> Awareness {
        let since = self.now;
        match man {
            Awareness::AtPost { ease }
            | Awareness::Suspicious { ease, .. }
            | Awareness::Looking { phase: LookPhase::Facing, ease, .. } => {
                Awareness::Looking { into: sign, phase: LookPhase::Facing, since, ease }
            }
            Awareness::Looking { phase: LookPhase::Going | LookPhase::There { .. }, .. } => self.sent(man, sign),
            Awareness::Searching { tell, .. } => Awareness::Searching { round: sign.at, since, tell },
            Awareness::Fighting { .. } => man,
        }
    }

    /// A grave sign: something that his mates may not know yet. It moves nobody who fights, but he has it to tell.
    fn troubled(&mut self, man: Awareness, trouble: Trouble) -> Awareness {
        let since = self.now;
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Searching { round: trouble.at, since, tell: self.startled(since, trouble) }
            }
            Awareness::Searching { tell, .. } => {
                Awareness::Searching { round: trouble.at, since, tell: self.has_more_to_tell(tell, trouble) }
            }
            Awareness::Fighting { enemy, contact, tell } => Awareness::Fighting { enemy, contact, tell: tell.with(trouble) },
        }
    }

    fn makes_out(&mut self, man: Awareness, at: Where) -> Awareness {
        let contact = self.now;
        let known = Trouble { news: News::Enemy, at };
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled(contact, known) }
            }
            Awareness::Searching { tell, .. } => Awareness::Fighting { enemy: at, contact, tell: self.has_more_to_tell(tell, known) },
            Awareness::Fighting { enemy, tell, .. } => {
                let enemy = enemy.then(at);
                Awareness::Fighting { enemy, contact, tell: tell.with(Trouble { at: enemy, ..known }) }
            }
        }
    }

    fn startled(&self, since: Time, trouble: Trouble) -> Tell {
        Tell::Startled { until: since.after(self.numbers.startle), troubles: vec![trouble] }
    }

    /// Who has told already says the next thing at once.
    fn has_more_to_tell(&mut self, tell: Tell, trouble: Trouble) -> Tell {
        if tell == Tell::Told {
            self.calls.push(Call::Trouble(trouble));
        }
        tell.with(trouble)
    }

    /// An alarm that everybody near has: he holds his tongue no longer.
    fn alarmed(&mut self, man: Awareness, at: Where) -> Awareness {
        self.breaks_off(&man);
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } | Awareness::Searching { .. } => {
                Awareness::Searching { round: at, since: self.now, tell: Tell::Told }
            }
            Awareness::Fighting { enemy, contact, .. } => Awareness::Fighting { enemy, contact, tell: Tell::Told },
        }
    }

    /// Something else calls him. What he had to tell he tells now, and whoever watches him go hears that he looks no farther.
    fn breaks_off(&mut self, man: &Awareness) {
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { phase: LookPhase::Facing, .. } => {}
            Awareness::Looking { phase: LookPhase::Going | LookPhase::There { .. }, .. } => self.calls.push(Call::BreaksOff),
            Awareness::Searching { tell, .. } | Awareness::Fighting { tell, .. } => match tell {
                Tell::Startled { troubles, .. } => self.calls.extend(called(troubles)),
                Tell::Told => {}
            },
        }
    }

    fn hears(&mut self, man: Awareness, by: Place, call: Call) -> Awareness {
        match call {
            Call::Look(sign) => self.watches(man, by, sign.at),
            Call::Nothing(_) | Call::BreaksOff => man.with_ease(|ease| ease.hears_from(by)),
            Call::Trouble(trouble) => self.alarmed(man, trouble.at),
        }
    }

    /// A mate goes to look. Whoever is not on his own way to something stays at his post for it.
    fn watches(&self, man: Awareness, mate: Place, goes_to: Where) -> Awareness {
        let man = man.with_ease(|ease| ease.watching(mate, goes_to, self.now));
        match man {
            Awareness::Suspicious { since, ease, .. } => Awareness::AtPost { ease: Ease { stirred: Some(since), ..ease } },
            Awareness::Looking { phase: LookPhase::Facing, ease, .. } => Awareness::AtPost { ease },
            Awareness::AtPost { .. }
            | Awareness::Looking { phase: LookPhase::Going | LookPhase::There { .. }, .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => man,
        }
    }

    /// He sets out and says so. Who is on his way already only turns to the new place: his way has one end, however often it moves.
    fn sent(&mut self, man: Awareness, sign: Sign) -> Awareness {
        match man {
            Awareness::Looking { phase: LookPhase::Going, since, ease, .. } => {
                Awareness::Looking { into: sign, phase: LookPhase::Going, since, ease }
            }
            Awareness::Looking { into, phase: LookPhase::There { .. }, since, ease } if sign.at.near(into.at, self.numbers.one_look) => {
                Awareness::Looking { into, phase: LookPhase::There { faces: sign.at }, since, ease }
            }
            // The first place held nothing. Without that word one noise after another would lead him on uncounted.
            Awareness::Looking { into, phase: LookPhase::There { .. }, ease, .. } => {
                self.calls.push(Call::Nothing(into));
                self.sets_out(sign, ease)
            }
            Awareness::AtPost { ease }
            | Awareness::Suspicious { ease, .. }
            | Awareness::Looking { phase: LookPhase::Facing, ease, .. } => self.sets_out(sign, ease),
            Awareness::Searching { .. } | Awareness::Fighting { .. } => man,
        }
    }

    fn sets_out(&mut self, sign: Sign, ease: Ease) -> Awareness {
        self.calls.push(Call::Look(sign));
        Awareness::Looking { into: sign, phase: LookPhase::Going, since: self.now, ease }
    }

    fn arrives(&self, man: Awareness) -> Awareness {
        match man {
            Awareness::Looking { into, phase: LookPhase::Going, ease, .. } => {
                Awareness::Looking { into, phase: LookPhase::There { faces: into.at }, since: self.now, ease }
            }
            Awareness::AtPost { .. }
            | Awareness::Suspicious { .. }
            | Awareness::Looking { phase: LookPhase::Facing | LookPhase::There { .. }, .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => man,
        }
    }

    /// No order takes a man out of a fight.
    fn ordered(&mut self, man: Awareness, order: Order) -> Awareness {
        if matches!(man, Awareness::Fighting { .. }) {
            return man;
        }
        self.breaks_off(&man);
        match order {
            Order::Against(at) => Awareness::Searching { round: at, since: self.now, tell: Tell::Told },
            Order::Hold => man.posted(Guard::WARY_FOR_GOOD),
            Order::LieInWait => man.posted(Guard::Calm),
        }
    }
}

fn called(troubles: &[Trouble]) -> Vec<Call> {
    troubles.iter().copied().map(Call::Trouble).collect()
}
