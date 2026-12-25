//! An anomaly: the energy that what players do near it gives it, which state that brings it into, how the zones of a state
//! take turns, and when it grows an artefact.

use engine_math::{GameTime, floor};

use crate::order::Random;

/// What players near an anomaly do that it feels, for so many seconds or at once. Its config has a number for a kill too, of
/// which nobody tells one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Run(f32),
    Walk(f32),
    Sprint(f32),
    Jump,
    Shot,
    Hit,
}

impl Deed {
    /// The energy it gives of the config's number for it.
    pub fn gives(self, number: u32) -> f32 {
        match self {
            Deed::Run(seconds) | Deed::Walk(seconds) | Deed::Sprint(seconds) => number as f32 * seconds,
            Deed::Jump | Deed::Shot | Deed::Hit => number as f32,
        }
    }
}

/// An anomaly's energy with `more` of it. It has no more than `most`, unless that is 0.
pub fn fed(energy: f32, more: f32, most: f32) -> f32 {
    let energy = more + energy;
    if most > 0.0 && energy > most { most } else { energy }
}

/// What a step of `elapsed` ms leaves of it when it loses so much a second.
pub fn faded(energy: f32, elapsed: u32, loses: u32) -> f32 {
    let lost = elapsed as f32 * 0.001 * loses as f32;
    energy - if lost > energy { energy } else { lost }
}

/// What happened in an anomaly since a state last took notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stirred {
    /// One of its zones hurt somebody.
    pub by_zone: bool,
    /// Somebody shot.
    pub by_shot: bool,
}

/// What a state of an anomaly has to have to begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wants {
    pub enabled: bool,
    pub stirred: Stirred,
    pub energy: u32,
}

/// The first state that has what it wants. One that is asked and gets no further for want of energy has still used up what
/// happened.
pub fn begins(states: impl IntoIterator<Item = Wants>, stirred: &mut Stirred, energy: f32) -> Option<usize> {
    states.into_iter().position(|wants| {
        if !wants.enabled || wants.stirred.by_zone && !stirred.by_zone {
            return false;
        }
        stirred.by_zone = false;
        if wants.stirred.by_shot && !stirred.by_shot {
            return false;
        }
        stirred.by_shot = false;
        energy >= wants.energy as f32
    })
}

/// So many seconds of a config in ms.
pub fn ms(seconds: u32) -> u32 {
    seconds.wrapping_mul(1000)
}

/// How the zones of a group take turns while its state lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    /// They are all on.
    Together,
    /// One after the other, each for a time between these two, s.
    InTurn { least: u32, most: u32 },
    /// So many at a time. One that hurt somebody goes off, and so many seconds later another one on.
    Some { at_once: u32, after: u32 },
}

/// What a group does with its zones, by their places in it, and when it does so again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    pub off: Option<usize>,
    pub on: Option<usize>,
    pub next: Option<GameTime>,
}

/// A group's turn, of its zones that are on or not.
pub fn turn(
    turns: Turns,
    zones: impl ExactSizeIterator<Item = bool> + Clone,
    random: &mut Random,
    now: GameTime,
) -> Turn {
    let idle = || zones.clone().enumerate().filter(|&(_, is_on)| !is_on).map(|(at, _)| at);
    let on = (zones.len() - idle().count()) as u32;
    let mut one_of_them = || {
        let which = random.below(idle().count() as u32);
        idle().nth(which as usize)
    };
    match turns {
        Turns::Together => Turn::default(),
        Turns::Some { at_once, .. } if on == at_once => Turn::default(),
        Turns::Some { at_once, after } => {
            let next = (on + 1 != at_once).then(|| now.after(ms(after)));
            Turn { off: None, on: one_of_them(), next }
        }
        Turns::InTurn { least, most } => {
            let on = one_of_them();
            let off = zones.enumerate().filter(|&(_, is_on)| is_on).last().map(|(at, _)| at);
            let lasts = random.below(ms(most.wrapping_sub(least))).wrapping_add(ms(least));
            Turn { off, on, next: Some(now.after(lasts)) }
        }
    }
}

/// When a group switches a zone on after one of them hurt somebody and went off, which only those of [`Turns::Some`] do.
pub fn after_a_hit(next: Option<GameTime>, after: u32, now: GameTime) -> GameTime {
    next.unwrap_or_else(|| now.after(ms(after)))
}

/// How an anomaly grows its artefacts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    /// So many at a time.
    pub most: u32,
    /// How long it takes for one, s, and how much longer or shorter it can be.
    pub takes: f32,
    pub spread: f32,
    /// How likely one comes when its time is there, 0 to 1.
    pub chance: f32,
}

/// A container of an anomaly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Holds,
    /// Nothing, and gets nothing before that.
    EmptyUntil(GameTime),
}

/// What an anomaly does when the time for an artefact is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grown {
    /// The container that gets an artefact, and which one of those the anomaly has.
    pub put: Option<(usize, usize)>,
    /// Whether it has as many as it can now, and grows no more until one is taken.
    pub is_full: bool,
    pub next: GameTime,
}

/// Of so many a number is taken for what is likely or not.
const CHANCES: u32 = 1 << 20;

fn part(random: &mut Random) -> f32 {
    random.below(CHANCES) as f32 / CHANCES as f32
}

impl Growth {
    pub fn grow(
        &self,
        containers: impl Iterator<Item = Container> + Clone,
        dormant: impl Iterator<Item = bool> + Clone,
        random: &mut Random,
        now: GameTime,
    ) -> Grown {
        if self.chance < part(random) {
            return Grown { put: None, is_full: false, next: self.next(random, now) };
        }
        let holding = containers.clone().filter(|&one| one == Container::Holds).count() as u32;
        let is_free = |one: Container| matches!(one, Container::EmptyUntil(then) if then.0 <= now.0);
        let free = containers.clone().enumerate().filter(|&(_, one)| is_free(one)).map(|(at, _)| at);
        let count = free.clone().count() as u32;
        if count == 0 {
            let first = containers.filter_map(|one| match one {
                Container::EmptyUntil(then) => Some(then.0),
                Container::Holds => None,
            });
            let next = first.min().map_or(GameTime::NEVER, GameTime);
            return Grown { put: None, is_full: false, next };
        }
        let container = free.clone().nth(random.below(count) as usize);
        let resting = dormant.enumerate().filter(|&(_, rests)| rests).map(|(at, _)| at);
        let artefact = match resting.clone().count() as u32 {
            0 => None,
            count => resting.clone().nth(random.below(count) as usize),
        };
        let is_full = holding == self.most.wrapping_sub(1);
        Grown { put: container.zip(artefact), is_full, next: self.next(random, now) }
    }

    /// When the time for the next one is there.
    pub fn next(&self, random: &mut Random, now: GameTime) -> GameTime {
        let takes = 2.0 * self.spread * part(random) + self.takes + -self.spread;
        now.after(floor(takes * 1000.0 + 0.5) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: GameTime = GameTime(5000);

    #[test]
    fn energy_comes_and_goes() {
        assert_eq!([fed(2.0, 3.0, 4.0), fed(2.0, 3.0, 0.0), fed(2.0, 1.0, 4.0)], [4.0, 5.0, 3.0]);
        assert_eq!([faded(2.0, 1000, 1), faded(2.0, 1000, 5)], [1.0, 0.0]);
    }

    #[test]
    fn the_first_state_with_what_it_wants_begins() {
        let (nothing, zone) =
            (Stirred { by_zone: false, by_shot: false }, Stirred { by_zone: true, by_shot: false });
        let wants = |stirred, energy| Wants { enabled: true, stirred, energy };
        let states = [Wants { enabled: false, ..wants(nothing, 0) }, wants(zone, 9), wants(zone, 0), wants(nothing, 0)];
        let mut stirred = nothing;
        assert_eq!(begins(states, &mut stirred, 10.0), Some(3));
        stirred = zone;
        assert_eq!((begins(states, &mut stirred, 10.0), stirred), (Some(1), nothing));
        // the first that wanted it took it from the second
        stirred = zone;
        assert_eq!((begins(states, &mut stirred, 1.0), stirred), (Some(3), nothing));
        assert_eq!(begins([wants(nothing, 2)], &mut stirred, 1.0), None);
    }

    #[test]
    fn zones_take_turns() {
        let mut random = Random(3);
        let mut turn = |turns, zones: &[bool]| turn(turns, zones.iter().copied(), &mut random, NOW);
        assert_eq!(turn(Turns::Together, &[false]), Turn::default());
        let some = Turns::Some { at_once: 2, after: 3 };
        assert_eq!(turn(some, &[true, false, true]), Turn::default());
        assert_eq!(turn(some, &[true, false]), Turn { off: None, on: Some(1), next: None });
        let first = turn(some, &[false, false]);
        assert_eq!((first.off, first.next), (None, Some(NOW.after(3000))));
        let moved = turn(Turns::InTurn { least: 2, most: 2 }, &[false, true]);
        assert_eq!(moved, Turn { off: Some(1), on: Some(0), next: Some(NOW.after(2000)) });
        assert_eq!([after_a_hit(None, 2, NOW), after_a_hit(Some(NOW), 2, NOW)], [NOW.after(2000), NOW]);
    }

    #[test]
    fn an_artefact_grows_where_there_is_room() {
        let growth = Growth { most: 2, takes: 10.0, spread: 0.0, chance: 1.0 };
        let grow = |growth: Growth, containers: &[Container], dormant: &[bool]| {
            growth.grow(containers.iter().copied(), dormant.iter().copied(), &mut Random(1), NOW)
        };
        let (full, free, later) =
            (Container::Holds, Container::EmptyUntil(NOW), Container::EmptyUntil(NOW.after(7)));
        let next = NOW.after(10_000);
        assert_eq!(grow(growth, &[full, later, free], &[false, true]), Grown {
            put: Some((2, 1)),
            is_full: true,
            next
        });
        assert_eq!(grow(growth, &[full, later], &[true]), Grown { put: None, is_full: false, next: NOW.after(7) });
        assert_eq!(grow(growth, &[free], &[false]), Grown { put: None, is_full: false, next });
        let never = Growth { chance: -1.0, ..growth };
        assert_eq!(grow(never, &[free], &[true]), Grown { put: None, is_full: false, next });
    }
}
