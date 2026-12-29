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
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ease {
    guard: Guard,
    /// When he was last suspicious for nothing: a second faint sign soon after counts for more.
    stirred: Option<Time>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LookPhase {
    /// He faces the place. Who of a group goes there is the group's choice.
    Facing,
    /// He gives up the way at `until`.
    Going { until: Time },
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

/// What a man does with his gun by what he thinks is going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gun {
    /// He aims at nobody and fires at nobody, whatever he sees: he goes by his post, or looks at a thing.
    Down,
    /// He turns with it to his enemy. A player sees it, and can still stop him.
    ComesUp,
    /// He fights as every bot does.
    Free,
}

/// All that can happen to a man.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    /// Nothing new: only time has passed.
    Quiet,
    Sign(Sign),
    /// He is sure of an enemy in front of him, who is there.
    Enemy(Where),
    /// He felt an enemy within touch range from behind: keeps the full forgiveness startle window (STEALTH.md).
    EnemyBehind(Where),
    /// He was hit by an enemy from that way: caps startle hard (<= 0.35 s) and breaks it on a second hit.
    EnemyHit(Where),
    /// A mate's call that reached him.
    Heard { by: Place, call: Call },
    /// The missed mate whom he is after is there again: what that changes is the man's to say ([`super::Man`]).
    Back(Place),
    /// The bell of the site, and the place it is rung for.
    Bell(Where),
    /// His group is now at least so watchful.
    Group(Guard),
    /// His group knows now that this mate is dead.
    Dead(Place),
    /// The mate who walks or sits with him is dead and gives no answer; he would look for him there. So it is at every think until he
    /// knows it.
    Silent { mate: Place, at: Where },
    /// His group sends him to look into this.
    Sent(Sign),
    /// The man at the radio sends him after a silent group, and he has until then.
    SentByRadio { sign: Sign, until: Time },
    /// His group sends this mate, who stands there, to look into what he has turned to.
    MateSent { mate: Place, stands: Where },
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
        Self { guard, stirred: None }
    }

    fn at_least(self, least: Guard) -> Self {
        Self { guard: self.guard.max(least), ..self }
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

    pub(crate) fn level(&self) -> Alert {
        match self {
            Self::AtPost { ease: Ease { guard: Guard::Calm, .. } } => Alert::Calm,
            Self::AtPost { ease: Ease { guard: Guard::Wary { .. }, .. } } => Alert::Wary,
            Self::Suspicious { .. } => Alert::Suspicious,
            Self::Looking { .. } => Alert::Looking,
            Self::Searching { .. } => Alert::Searching,
            Self::Fighting { .. } => Alert::Fighting,
        }
    }

    pub(crate) fn gun(&self) -> Gun {
        match self {
            Self::AtPost { .. } | Self::Suspicious { .. } | Self::Looking { .. } => Gun::Down,
            Self::Searching { tell: Tell::Startled { .. }, .. } | Self::Fighting { tell: Tell::Startled { .. }, .. } => Gun::ComesUp,
            Self::Searching { tell: Tell::Told, .. } | Self::Fighting { tell: Tell::Told, .. } => Gun::Free,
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
    pub(super) fn step(self, now: Time, event: Event, numbers: &Numbers) -> (Self, Vec<Call>) {
        let mut step = Step { now, numbers, calls: Vec::new() };
        let man = step.time_passes(self);
        let man = match event {
            Event::Quiet | Event::Dead(_) | Event::Silent { .. } | Event::MateSent { .. } | Event::Back(_) => man,
            Event::Sign(sign) => step.senses(man, sign),
            Event::Enemy(at) => step.makes_out(man, at),
            Event::EnemyBehind(at) => step.makes_out_behind(man, at),
            Event::EnemyHit(at) => step.is_hit_from(man, at),
            Event::Heard { call, .. } => step.hears(man, call),
            Event::Bell(at) => step.alarmed(man, at),
            Event::Group(guard) => man.at_least(guard),
            Event::Sent(sign) => step.sent(man, sign),
            Event::SentByRadio { sign, until } => step.sets_out_for(man, sign, until, Call::Goes { to: sign.at, until }),
            Event::Arrived => step.arrives(man),
            Event::Order(order) => step.ordered(man, order),
        };
        (man, step.calls)
    }

    /// The same man, back at his post no less watchful than `least`. Whoever searches or fights is wary for good afterwards.
    fn at_least(self, least: Guard) -> Self {
        match self {
            Self::AtPost { ease } => Self::AtPost { ease: ease.at_least(least) },
            Self::Suspicious { of, since, ease } => Self::Suspicious { of, since, ease: ease.at_least(least) },
            Self::Looking { into, phase, since, ease } => Self::Looking { into, phase, since, ease: ease.at_least(least) },
            Self::Searching { .. } | Self::Fighting { .. } => self,
        }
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
        while let Some(next) = self.goes_down(&man).filter(|next| next.due <= self.now) {
            man = next.man;
            self.calls.extend(next.calls);
        }
        man
    }

    /// What becomes of `man` if nothing else happens to him; none for a man at a post that he can keep for good.
    fn goes_down(&self, man: &Awareness) -> Option<Next> {
        let n = self.numbers;
        Some(match man {
            Awareness::AtPost { ease } => match ease.guard {
                Guard::Calm | Guard::WARY_FOR_GOOD => return None,
                Guard::Wary { until: Until::At(due) } => {
                    Next::silently(due, Awareness::AtPost { ease: Ease { guard: Guard::Calm, ..*ease } })
                }
            },
            Awareness::Suspicious { since, ease, .. } => {
                let ease = Ease { stirred: Some(*since), ..*ease };
                Next::silently(since.after(n.faces), Awareness::AtPost { ease })
            }
            Awareness::Looking { into, phase, since, ease } => {
                let (due, calls) = match phase {
                    LookPhase::Facing => (since.after(n.faces), vec![]),
                    LookPhase::Going { until } => (*until, vec![Call::Nothing(*into)]),
                    LookPhase::There { .. } => (since.after(n.look), vec![Call::Nothing(*into)]),
                };
                let ease = Ease { stirred: None, ..*ease }.at_least(n.wary_from(due));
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
            Strength::Far => man.at_least(self.numbers.wary_from(self.now)),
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
            Awareness::Looking { phase: LookPhase::Going { .. } | LookPhase::There { .. }, .. } => self.sent(man, sign),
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
            // Whoever has an enemy to find does not go to look for a mate.
            Awareness::Searching { round, since, tell } if matches!(trouble.news, News::Missed(_)) => {
                Awareness::Searching { round, since, tell: self.has_more_to_tell(tell, trouble) }
            }
            Awareness::Searching { tell, .. } => {
                Awareness::Searching { round: trouble.at, since, tell: self.has_more_to_tell(tell, trouble) }
            }
            // Of the enemy they know from him already, and not of a mate who is gone.
            Awareness::Fighting { enemy, contact, tell } => {
                let tell = if trouble.news.mate().is_some() { self.has_more_to_tell(tell, trouble) } else { tell.with(trouble) };
                Awareness::Fighting { enemy, contact, tell }
            }
        }
    }

    fn makes_out(&mut self, man: Awareness, at: Where) -> Awareness {
        let contact = self.now;
        let known = Trouble { news: News::Enemy, at };
        match man {
            Awareness::AtPost { ease } if matches!(ease.guard, Guard::Wary { .. }) => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled_for(contact, known, self.numbers.startle.mul_f32(0.65)) }
            }
            Awareness::Looking { .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled_for(contact, known, self.numbers.startle.mul_f32(0.65)) }
            }
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled(contact, known) }
            }
            Awareness::Searching { tell, .. } => Awareness::Fighting { enemy: at, contact, tell: self.has_more_to_tell(tell, known) },
            Awareness::Fighting { enemy, tell, .. } => {
                let enemy = enemy.then(at);
                Awareness::Fighting { enemy, contact, tell: tell.with(Trouble { at: enemy, ..known }) }
            }
        }
    }

    /// Felt from behind within `touch_m`: keeps the long forgiveness window so closing to melee remains playable.
    fn makes_out_behind(&mut self, man: Awareness, at: Where) -> Awareness {
        let contact = self.now;
        let known = Trouble { news: News::Enemy, at };
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                let forgive = self.numbers.startle.mul_f32(1.4).max(std::time::Duration::from_millis(1_400));
                Awareness::Fighting { enemy: at, contact, tell: self.startled_for(contact, known, forgive) }
            }
            Awareness::Searching { tell, .. } => Awareness::Fighting { enemy: at, contact, tell: self.has_more_to_tell(tell, known) },
            Awareness::Fighting { enemy, tell, .. } => {
                let enemy = enemy.then(at);
                Awareness::Fighting { enemy, contact, tell: tell.with(Trouble { at: enemy, ..known }) }
            }
        }
    }

    /// Shot/damaged while calm or startled: caps startle to a brief flinch (0.35 s) and breaks it immediately on a second hit.
    fn is_hit_from(&mut self, man: Awareness, at: Where) -> Awareness {
        let contact = self.now;
        let known = Trouble { news: News::Enemy, at };
        let flinch = std::time::Duration::from_millis(350);
        match man {
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => {
                Awareness::Fighting { enemy: at, contact, tell: self.startled_for(contact, known, flinch) }
            }
            Awareness::Searching { tell: Tell::Startled { troubles, .. }, .. }
            | Awareness::Fighting { tell: Tell::Startled { troubles, .. }, .. } => {
                self.calls.extend(called(&troubles));
                self.calls.push(Call::Trouble(known));
                Awareness::Fighting { enemy: at, contact, tell: Tell::Told }
            }
            Awareness::Searching { tell, .. } => Awareness::Fighting { enemy: at, contact, tell: self.has_more_to_tell(tell, known) },
            Awareness::Fighting { enemy, tell, .. } => {
                let enemy = enemy.then(at);
                Awareness::Fighting { enemy, contact, tell: tell.with(Trouble { at: enemy, ..known }) }
            }
        }
    }

    fn startled(&self, since: Time, trouble: Trouble) -> Tell {
        self.startled_for(since, trouble, self.numbers.startle)
    }

    fn startled_for(&self, since: Time, trouble: Trouble, span: std::time::Duration) -> Tell {
        Tell::Startled { until: since.after(span), troubles: vec![trouble] }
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
            Awareness::Looking { phase: LookPhase::Going { .. } | LookPhase::There { .. }, .. } => self.calls.push(Call::BreaksOff),
            Awareness::Searching { tell, .. } | Awareness::Fighting { tell, .. } => match tell {
                Tell::Startled { troubles, .. } => self.calls.extend(called(troubles)),
                Tell::Told => {}
            },
        }
    }

    fn hears(&mut self, man: Awareness, call: Call) -> Awareness {
        match call {
            Call::Look(sign) => self.lets_a_mate_go(man, sign),
            Call::Goes { .. } | Call::Nothing(_) | Call::BreaksOff => man,
            Call::Trouble(trouble) => match (trouble.news, man) {
                (News::Missed(_), man @ (Awareness::Searching { .. } | Awareness::Fighting { .. })) => man,
                (_, man) => self.alarmed(man, trouble.at),
            },
        }
    }

    /// Whoever is not on his own way to something stays wary facing the sign (overwatch) instead of turning his back.
    fn lets_a_mate_go(&self, man: Awareness, sign: Sign) -> Awareness {
        match man {
            Awareness::Suspicious { since, ease, .. } => {
                let ease = Ease { stirred: Some(since), ..ease }.at_least(self.numbers.wary_from(self.now));
                Awareness::Looking { into: sign, phase: LookPhase::Facing, since: self.now, ease }
            }
            Awareness::Looking { phase: LookPhase::Facing, ease, .. } => {
                let ease = ease.at_least(self.numbers.wary_from(self.now));
                Awareness::Looking { into: sign, phase: LookPhase::Facing, since: self.now, ease }
            }
            Awareness::AtPost { .. }
            | Awareness::Looking { phase: LookPhase::Going { .. } | LookPhase::There { .. }, .. }
            | Awareness::Searching { .. }
            | Awareness::Fighting { .. } => man,
        }
    }

    fn sent(&mut self, man: Awareness, sign: Sign) -> Awareness {
        self.sets_out_for(man, sign, self.now.after(self.numbers.walk), Call::Look(sign))
    }

    /// He sets out, with `says`, for a way that he gives up at `until`. Who is on his way already only turns to the new place: his way has
    /// one end, however often it moves.
    fn sets_out_for(&mut self, man: Awareness, sign: Sign, until: Time, says: Call) -> Awareness {
        match man {
            Awareness::Looking { phase: phase @ LookPhase::Going { .. }, since, ease, .. } => {
                Awareness::Looking { into: sign, phase, since, ease }
            }
            Awareness::Looking { into, phase: LookPhase::There { .. }, since, ease } if sign.at.near(into.at, self.numbers.one_look) => {
                Awareness::Looking { into, phase: LookPhase::There { faces: sign.at }, since, ease }
            }
            // The first place held nothing. Without that word one noise after another would lead him on uncounted.
            Awareness::Looking { into, phase: LookPhase::There { .. }, ease, .. } => {
                self.calls.push(Call::Nothing(into));
                self.sets_out(sign, until, says, ease)
            }
            Awareness::AtPost { ease }
            | Awareness::Suspicious { ease, .. }
            | Awareness::Looking { phase: LookPhase::Facing, ease, .. } => self.sets_out(sign, until, says, ease),
            // Whoever sent him hears that he is there, unless he has something to tell anyway.
            Awareness::Searching { ref tell, .. } | Awareness::Fighting { ref tell, .. } => {
                if *tell == Tell::Told {
                    self.calls.push(Call::BreaksOff);
                }
                man
            }
        }
    }

    fn sets_out(&mut self, sign: Sign, until: Time, says: Call, ease: Ease) -> Awareness {
        self.calls.push(says);
        Awareness::Looking { into: sign, phase: LookPhase::Going { until }, since: self.now, ease }
    }

    fn arrives(&self, man: Awareness) -> Awareness {
        match man {
            Awareness::Looking { into, phase: LookPhase::Going { .. }, ease, .. } => {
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
            Order::Hold => Awareness::at_post(Guard::WARY_FOR_GOOD),
            Order::LieInWait => Awareness::at_post(Guard::Calm),
        }
    }
}

fn called(troubles: &[Trouble]) -> Vec<Call> {
    troubles.iter().copied().map(Call::Trouble).collect()
}
