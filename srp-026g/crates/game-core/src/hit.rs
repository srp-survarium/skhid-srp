//! A hit and a body (0.26g `base_player::hit_impl` 0x2D9B90, `damage_model::hit_body_part` 0x2E5080 and what they call): how
//! much of its damage reaches a part, and what that does to it.

use engine_math::{GameTime, floor};

use crate::body::Health;
use crate::held;
use crate::modifiers::{Modifier, Modifiers};

/// What kind of hit it is, `hit_type_enum`: the names' order at 0x9257E0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HitKind {
    /// A bullet: ammo_data's damage_type, which no 0.26g ammo sets, is 0. (The suicide key's brain hit is one too, 0x2D8C44.)
    Ranged,
    /// A weapon's melee (every 0.26g weapon's melee/data), a fall.
    Blunt,
    /// The trap.
    Slash,
    /// A grenade's or a trap's blast (splash_damage_type).
    Explosive,
    Toxic,
    Radiation,
    Fire,
    Shock,
}

impl HitKind {
    pub const ALL: [HitKind; 8] = [
        HitKind::Ranged,
        HitKind::Blunt,
        HitKind::Slash,
        HitKind::Explosive,
        HitKind::Toxic,
        HitKind::Radiation,
        HitKind::Fire,
        HitKind::Shock,
    ];

    pub fn at(number: u32) -> Option<HitKind> {
        Self::ALL.get(number as usize).copied()
    }

    /// An anomaly's: the four of the table at 0x92075C.
    pub fn is_anomalous(self) -> bool {
        matches!(self, HitKind::Toxic | HitKind::Radiation | HitKind::Fire | HitKind::Shock)
    }
}

/// After a spawn nothing hurts for a time, and then less and less of a hit is taken off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invulnerability {
    /// `GameTime::NEVER` for a player who has none.
    pub until: GameTime,
    /// How long it takes to go after that, ms.
    pub fades: u32,
}

impl Invulnerability {
    /// The share of a hit's damage it takes off.
    pub fn share(self, now: GameTime) -> f32 {
        if self.until == GameTime::NEVER {
            0.0
        } else if self.until.0 >= now.0 {
            1.0
        } else if now.0 > self.until.after(self.fades).0 {
            0.0
        } else {
            1.0 - now.elapsed(self.until) as f32 / self.fades as f32
        }
    }
}

/// What a match knows of a player that helps the weaker of two when one hits the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// Their deaths less their kills, from -5 to 5.
    pub behind: f32,
    /// A number of their profile, 0 for a newcomer. From 10 on nobody is helped.
    pub played: u32,
}

impl Standing {
    /// What their hits are multiplied by, and those they take divided by.
    fn help(self) -> f32 {
        let newness = 1.0 - self.played as f32 * 0.1;
        let newness = if 0.0 > newness { 0.0 } else { newness };
        (self.behind * 0.1 + 0.5) * newness * 0.5 + 1.0
    }
}

/// The damage of one player's hit on another as their standings change it.
pub fn handicapped(damage: f32, victim: Standing, attacker: Standing) -> f32 {
    attacker.help() * (damage / victim.help())
}

/// What an armour leaves of a hit: all of it when its piercing is the armour's or more.
pub fn through_armour(damage: f32, armour: f32, piercing: f32) -> f32 {
    (1.0 - held(armour - piercing, 1.0)) * damage
}

/// The skill Second Chance, once a life: a hit much stronger than the part, which would empty it, leaves some health. What
/// the hit does then.
pub fn second_chance(damage: f32, health: Health, kit: &impl Modifiers) -> Option<f32> {
    (damage > kit.applied(Modifier::SecondChanceDamage, health.most) && damage > health.now)
        .then(|| health.now - kit.applied(Modifier::SecondChanceRemainingHealth, health.most))
}

/// The skill Friendly Anomaly: an anomaly's hits stop at some health of a part. What this one does then.
pub fn friendly_anomaly(damage: f32, health: Health, kit: &impl Modifiers) -> Option<f32> {
    if !kit.has(Modifier::FriendlyAnomaly) {
        return None;
    }
    let kept = kit.applied(Modifier::FriendlyAnomaly, health.most);
    (kept > health.now - damage).then_some(health.now - kept)
}

/// What the pain that follows from a hit does so soon after `last`, the hit before it.
pub fn pain_after_hit(damage: f32, hit: GameTime, last: GameTime, kit: &impl Modifiers) -> f32 {
    let until = floor(kit.applied(Modifier::PainDamageAfterHitTime, last.0 as f32));
    if hit.0 < until as u32 { kit.applied(Modifier::PainDamageAfterHitValue, damage) } else { damage }
}

/// A bullet counts once a part, by the most of its hits there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counted {
    /// What this hit of it still does.
    pub damage: f32,
    /// The most it did now.
    pub most: f32,
}

/// Another hit of a bullet that did `most` to a part: none when it does no more than that.
pub fn once_more(damage: f32, most: f32) -> Option<Counted> {
    if most >= damage {
        return None;
    }
    let damage = damage - most;
    Some(Counted { damage, most: damage + most })
}

/// How much of all the pain that somebody bears, `most`, the last hits of a shooter on them did, with one that did `pain` more.
/// `weight` is the game's setting of how much a hit's pain counts there (`hit_mark_damage_amount_koef`): the game reads it
/// at each hit, so it is handed in, whatever it is today.
pub fn gathered(before: f32, pain: f32, most: f32, weight: f32) -> f32 {
    let share = weight / most * pain + before;
    if 0.0 >= share {
        0.0
    } else if 1.0 >= share {
        share
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_gather_to_all_there_is() {
        let gathers = |before, pain| gathered(before, pain, 100.0, 1.0);
        assert_eq!([gathers(0.25, 25.0), gathers(0.9, 25.0), gathers(0.1, -25.0)], [0.5, 1.0, 0.0]);
        assert_eq!(gathered(0.25, 25.0, 100.0, 2.0), 0.75);
    }

    #[test]
    fn invulnerability_fades_after_its_time() {
        let spawned = Invulnerability { until: GameTime(5_000), fades: 1_000 };
        let shares = [4_000, 5_000, 5_250, 6_000, 6_001].map(|now| spawned.share(GameTime(now)));
        assert_eq!(shares, [1.0, 1.0, 0.75, 0.0, 0.0]);
        assert_eq!(Invulnerability { until: GameTime::NEVER, fades: 0 }.share(GameTime(3)), 0.0);
        assert_eq!(Invulnerability { until: GameTime(5), fades: 0 }.share(GameTime(6)), 0.0);
    }

    #[test]
    fn a_newcomer_who_keeps_dying_is_helped() {
        let (veteran, losing) = (Standing { behind: 5.0, played: 10 }, Standing { behind: 5.0, played: 0 });
        assert_eq!(handicapped(3.0, veteran, veteran), 3.0);
        assert_eq!(handicapped(3.0, losing, veteran), 2.0);
        assert_eq!(handicapped(3.0, veteran, losing), 4.5);
    }

    struct Kit(Modifier, f32);

    impl Modifiers for Kit {
        fn sum(&self, kind: Modifier) -> f32 {
            if kind == self.0 { self.1 } else { 0.0 }
        }
    }

    #[test]
    fn pain_is_less_soon_after_a_hit() {
        let pain = |kit: Kit, now| pain_after_hit(8.0, GameTime(now), GameTime(1_000), &kit);
        assert_eq!(pain(Kit(Modifier::PainDamageAfterHitValue, -0.5), 1_000), 8.0);
        assert_eq!(pain(Kit(Modifier::PainDamageAfterHitValue, -0.5), 999), 4.0);
        assert_eq!(pain(Kit(Modifier::PainDamageAfterHitTime, 500.0), 1_400), 8.0);
        assert_eq!([-1.5, -1.0, 0.0, 1.5].map(floor), [-2, -1, 0, 1]);
    }

    #[test]
    fn a_skill_leaves_some_health() {
        let health = Health { now: 30.0, most: 100.0 };
        assert_eq!(second_chance(150.0, health, &Kit(Modifier::SecondChanceRemainingHealth, -0.75)), Some(5.0));
        assert_eq!(second_chance(90.0, health, &Kit(Modifier::SecondChanceRemainingHealth, -0.75)), None);
        assert_eq!(friendly_anomaly(10.0, health, &Kit(Modifier::PainHealth, 1.0)), None);
        assert_eq!(friendly_anomaly(10.0, Health { most: 0.0, ..health }, &Kit(Modifier::FriendlyAnomaly, 25.0)), Some(5.0));
    }

    #[test]
    fn piercing_opens_an_armour() {
        assert_eq!([0.0, 0.25, 0.5, 2.0].map(|piercing| through_armour(8.0, 0.5, piercing)), [4.0, 6.0, 8.0, 8.0]);
        assert_eq!(through_armour(8.0, 3.0, 0.0), 0.0);
    }

    #[test]
    fn a_bullet_counts_by_its_most() {
        assert_eq!(once_more(2.0, 3.0), None);
        assert_eq!(once_more(3.0, 3.0), None);
        assert_eq!(once_more(5.0, 3.0), Some(Counted { damage: 2.0, most: 5.0 }));
    }
}
