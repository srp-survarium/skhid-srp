//! A body's parts between hits (0.26g `damage_model` 0x2E5040 to 0x2E5BB0 and `body_part` 0x329E00 to 0x32B9F0): their
//! health and how it comes back, and what is wrong with a wounded part for a time. A hit is [`crate::hit`]'s.

use engine_math::GameTime;

use crate::held;

/// What is wrong with a wounded part, `hit_affects_type_enum`: a world and the config `affects` keep its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Affect {
    Death,
    Bleeding,
    Concussion,
    HandDamage,
    LegDamage,
    CriticalPoisoning,
    Poisoning,
    RadiationSickness,
    Blindness,
}

impl Affect {
    pub const ALL: [Affect; 9] = [
        Affect::Death,
        Affect::Bleeding,
        Affect::Concussion,
        Affect::HandDamage,
        Affect::LegDamage,
        Affect::CriticalPoisoning,
        Affect::Poisoning,
        Affect::RadiationSickness,
        Affect::Blindness,
    ];

    pub fn at(number: u32) -> Option<Affect> {
        Self::ALL.get(number as usize).copied()
    }

    /// Whether whoever it is of dies of what becomes of it: of a death at once, of a critical poisoning when its time is over.
    pub fn is_fatal(self, change: Change) -> bool {
        matches!((self, change), (Affect::Death, Change::Begins) | (Affect::CriticalPoisoning, Change::Ends))
    }
}

/// What those who listen are told of an affect, `affect_event_type_enum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Change {
    Begins,
    /// Its time is over.
    Ends,
    /// A medicine or an artefact takes it away.
    Cured,
}

impl Change {
    pub const ALL: [Change; 3] = [Change::Begins, Change::Ends, Change::Cured];

    pub fn at(number: u32) -> Option<Change> {
        Self::ALL.get(number as usize).copied()
    }
}

/// The health of a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    pub now: f32,
    pub most: f32,
}

impl Health {
    /// What healing by an amount leaves; none for a part in full health, which nothing heals.
    pub fn healed(self, amount: f32) -> Option<Health> {
        (self.now != self.most).then(|| Health { now: held(self.now + amount, self.most), ..self })
    }

    /// What a hit leaves.
    pub fn hurt(self, damage: f32) -> Health {
        Health { now: held(self.now - damage, self.most), ..self }
    }

    pub fn is_full(self) -> bool {
        self.now == self.most
    }

    /// Whether it is under a threshold, a share of the most. Only a dead part is under the threshold 0.
    pub fn is_under(self, threshold: f32) -> bool {
        self.most * threshold > self.now || (threshold == 0.0 && self.now == 0.0)
    }

    /// What a wounded part changes of its owner's speed: the number of the last threshold it is under, of the config's
    /// {threshold, number}.
    pub fn slowdown(self, thresholds: impl Iterator<Item = (f32, f32)>) -> f32 {
        thresholds.filter(|&(threshold, _)| self.is_under(threshold)).fold(0.0, |_, (_, number)| number)
    }
}

/// How a part's health comes back: the config's numbers, which artefacts and drugs change for a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Regeneration {
    /// A second.
    pub speed: f32,
    /// How long after a hit it begins, ms.
    pub delay: u32,
    /// Where it stops, a share of the most.
    pub limit: f32,
}

impl Regeneration {
    /// How much of a tick's `elapsed` ms the part heals in; none while the delay after its last hit lasts.
    pub fn counted(&self, hit: GameTime, now: GameTime, elapsed: u32) -> Option<u32> {
        if self.delay == 0 {
            return Some(elapsed);
        }
        let begins = hit.after(self.delay);
        (now.0 > begins.0).then(|| now.elapsed(begins).min(elapsed))
    }

    /// What so many ms heal; none for a part that has all that comes back by itself.
    pub fn amount(&self, health: Health, ms: u32) -> Option<f32> {
        let limit = health.most * self.limit;
        if limit > health.now {
            let (amount, room) = (ms as f32 * self.speed * 0.001, limit - health.now);
            Some(if amount > room { room } else { amount })
        } else {
            None
        }
    }
}

/// How many limbs are broken: a player with a broken leg walks slower, one with a broken hand aims worse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Broken {
    pub legs: u8,
    pub hands: u8,
}

impl Broken {
    /// One limb's `LegDamage` or `HandDamage` changes.
    pub fn change(&mut self, affect: Affect, change: Change) {
        let count = if affect == Affect::LegDamage { &mut self.legs } else { &mut self.hands };
        *count = match change {
            Change::Begins => count.wrapping_add(1),
            Change::Ends | Change::Cured => count.wrapping_sub(1),
        };
    }

    /// Counts a loaded part, by the affects it has.
    pub fn count(&mut self, affects: impl Iterator<Item = Affect> + Clone) {
        let has = |one| affects.clone().any(|affect| affect == one);
        if has(Affect::LegDamage) {
            self.legs = self.legs.wrapping_add(1);
        } else if has(Affect::HandDamage) {
            self.hands = self.hands.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HURT: Health = Health { now: 30.0, most: 100.0 };

    #[test]
    fn a_death_and_a_critical_poisoning_that_nobody_cured_kill() {
        let fatal: Vec<_> =
            Affect::ALL.into_iter().flat_map(|affect| Change::ALL.map(|change| (affect, change))).filter(|&(a, c)| a.is_fatal(c)).collect();
        assert_eq!(fatal, [(Affect::Death, Change::Begins), (Affect::CriticalPoisoning, Change::Ends)]);
    }

    #[test]
    fn a_part_heals_to_its_limit_once_the_delay_is_over() {
        let slow = Regeneration { speed: 10.0, delay: 5_000, limit: 0.5 };
        let hit = GameTime(1_000);
        assert_eq!(slow.counted(hit, GameTime(6_000), 50), None);
        assert_eq!(slow.counted(hit, GameTime(6_020), 50), Some(20));
        assert_eq!(slow.counted(hit, GameTime(9_000), 50), Some(50));
        assert_eq!(slow.amount(HURT, 1_000), Some(10.0));
        assert_eq!(slow.amount(HURT, 10_000), Some(20.0));
        assert_eq!(slow.amount(Health { now: 50.0, ..HURT }, 1_000), None);
        assert_eq!(HURT.healed(90.0), Some(Health { now: 100.0, most: 100.0 }));
        assert_eq!(Health { now: 100.0, ..HURT }.healed(1.0), None);
    }

    #[test]
    fn the_last_threshold_passed_slows() {
        let config = [(0.5, -0.1), (0.25, -0.2), (0.0, -0.4)];
        let of = |now| Health { now, ..HURT }.slowdown(config.into_iter());
        assert_eq!((of(60.0), of(50.0), of(30.0), of(20.0), of(0.0)), (0.0, 0.0, -0.1, -0.2, -0.4));
    }

    #[test]
    fn a_part_with_a_broken_leg_counts_once() {
        let mut broken = Broken::default();
        broken.count([Affect::HandDamage, Affect::LegDamage, Affect::LegDamage].into_iter());
        broken.count([Affect::Bleeding, Affect::HandDamage].into_iter());
        assert_eq!(broken, Broken { legs: 1, hands: 1 });
        broken.change(Affect::LegDamage, Change::Cured);
        broken.change(Affect::HandDamage, Change::Begins);
        assert_eq!(broken, Broken { legs: 0, hands: 2 });
    }
}
