//! How fast a player goes (0.26g `base_player` 0x2DBB50, 0x2DBCD0, 0x2DC010 and `player_movement_speeds` 0x2F0980): the
//! speed their clips play at and the most a step of theirs goes, as their kit, what they carry and hits change them.

use engine_math::GameTime;

use crate::modifiers::{Modifier, Modifiers};
use crate::spread::Stance;

/// Which of a player's speeds counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Still,
    /// `low`: crouching.
    Goes { low: bool, heading: Heading },
    Sprints,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    Forward,
    Sideways,
    Back,
}

impl Gait {
    /// The mode of a sprint, whatever else is said.
    const SPRINT: u32 = 3;

    /// As the clips of moving ask for it (0x2F0A34): `None` for a direction the game has no speed for.
    pub fn of(direction: u32, posture: u32, mode: u32) -> Option<Gait> {
        if mode == Self::SPRINT {
            return Some(Gait::Sprints);
        }
        let heading = match direction {
            0 | 1 => return Some(Gait::Still),
            6 | 7 | 12 | 13 | 48 | 49 => Heading::Forward,
            18 | 19 | 42 | 43 => Heading::Sideways,
            24 | 25 | 30 | 31 | 36 | 37 => Heading::Back,
            _ => return None,
        };
        Some(Gait::Goes { low: posture != Stance::Standing as u32, heading })
    }
}

/// The config's speeds over what the clips are made for: standing, and crouching, each from the hip and aimed, each forward,
/// sideways and back; and a sprint's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shares(pub [f32; 13]);

/// A player's: what they go at, and what nothing slows them under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speeds {
    pub wanted: Shares,
    pub least: Shares,
}

impl Gait {
    /// Which of the thirteen shares is this way's: none for one who stands, whose share is 1.
    pub const fn share(self, aims: bool) -> Option<usize> {
        match self {
            Gait::Still => None,
            Gait::Goes { low, heading } => Some(6 * low as usize + 3 * aims as usize + heading as usize),
            Gait::Sprints => Some(12),
        }
    }
}

impl Shares {
    fn of(&self, gait: Gait, aims: bool) -> f32 {
        gait.share(aims).map_or(1.0, |share| self.0[share])
    }
}

/// What a kit adds beside the game's own modifiers: each a share, 0 for nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolls {
    pub crouch: f32,
    pub backpedal: f32,
}

impl Rolls {
    fn factor(self, gait: Gait) -> f32 {
        match gait {
            Gait::Goes { low, heading } => {
                let low = if low { 1.0 + self.crouch } else { 1.0 };
                if heading == Heading::Back { low * (1.0 + self.backpedal) } else { low }
            }
            Gait::Still | Gait::Sprints => 1.0,
        }
    }
}

/// What is going on that changes a player's speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boost {
    /// A drug's, which counts as the modifiers do: 0 for none,
    pub drug: f32,
    /// and factors: of the gun they hold,
    pub gun: f32,
    /// of little health,
    pub hurt: f32,
    /// and of an oxygen tank.
    pub oxygen: f32,
}

impl Boost {
    pub const NONE: Boost = Boost { drug: 0.0, gun: 1.0, hurt: 1.0, oxygen: 1.0 };
}

/// The larger as the game has it: the least if neither is.
fn at_least(value: f32, least: f32) -> f32 {
    if value > least { value } else { least }
}

impl Speeds {
    /// How fast the clips of going somewhere play, of the speed they are made for.
    pub fn of_clips(&self, gait: Gait, aims: bool, rolls: Rolls, kit: &impl Modifiers, boost: Boost) -> f32 {
        of_clips(self.wanted.of(gait, aims), self.least.of(gait, aims), gait, aims, rolls, kit, boost)
    }
}

/// The same, of the two shares of the way alone ([`Gait::share`]): what a player goes at, and what nothing slows them under.
pub fn of_clips(wanted: f32, least: f32, gait: Gait, aims: bool, rolls: Rolls, kit: &impl Modifiers, boost: Boost) -> f32 {
    let factor = rolls.factor(gait);
    let (wanted, least) = (wanted * factor, least * factor);
    let mut speed = if aims {
        kit.applied_together(&[(Modifier::MovementSpeed, 1.0), (Modifier::MovementSpeedWhenAiming, 1.0)], wanted)
    } else {
        kit.applied(Modifier::MovementSpeed, wanted)
    };
    // a kit that lets nobody move lets no drug
    if boost.drug > 0.0 && speed > 0.0 && wanted > 0.0 {
        speed += wanted * boost.drug;
    }
    at_least(speed * boost.gun, least) * boost.hurt * boost.oxygen
}

/// Speeds of going forward, metres a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forward {
    pub wanted: f32,
    pub least: f32,
}

/// How far a second's steps go at most.
pub fn of_steps(forward: Forward, kit: &impl Modifiers, drug: f32) -> f32 {
    let mut wanted = forward.wanted;
    if drug > 0.0 {
        let factor = kit.applied(Modifier::MovementSpeed, 1.0);
        if factor > 0.0 {
            wanted = wanted / factor * (factor + drug);
        }
    }
    at_least(kit.applied(Modifier::MovementSpeed, wanted), forward.least)
}

/// A hit that slows whom it hit for a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub at: GameTime,
    pub slows: f32,
}

/// The player's config of that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staggering {
    /// All of them slow no more than this.
    pub most: f32,
    /// For how long each does, s.
    pub lasts: f32,
}

impl Staggering {
    pub fn is_felt(&self, blow: Blow, now: GameTime) -> bool {
        self.lasts > now.elapsed(blow.at) as f32 * 0.001
    }

    /// What no blow comes to, which is most ticks of most players: [`stagger`](Self::stagger) of none, without asking the
    /// kit or the skill. Both take a share of the sum, and a share of nothing is nothing, for every kit whose numbers are
    /// numbers.
    pub fn rest(&self) -> f32 {
        0.0 - if self.most > 0.0 { 0.0 } else { self.most }
    }

    /// What the blows still felt come to, added up in their order: 0 or less. A Spring and a skill take from the sum of them.
    pub fn stagger(&self, blows: impl Iterator<Item = Blow>, kit: &impl Modifiers, skill: impl Fn(f32) -> f32) -> f32 {
        let sum = blows.fold(0.0, |sum, blow| blow.slows + sum);
        let sum = skill(kit.applied(Modifier::ArtefactSynergy, sum));
        // never the other zero
        0.0 - if self.most > sum { sum } else { self.most }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kinds of modifiers, each with its sum.
    struct Kit(&'static [(Modifier, f32)]);

    impl Modifiers for Kit {
        fn sum(&self, kind: Modifier) -> f32 {
            self.0.iter().filter(|(of, _)| *of == kind).map(|(_, value)| value).sum()
        }
    }

    const PLAIN: Kit = Kit(&[]);
    const BACK: Gait = Gait::Goes { low: false, heading: Heading::Back };

    fn clips(gait: Gait, aims: bool, rolls: Rolls, kit: &Kit, boost: Boost) -> f32 {
        let shares = |from: f32| Shares(core::array::from_fn(|i| from + i as f32));
        Speeds { wanted: shares(1.0), least: shares(0.0) }.of_clips(gait, aims, rolls, kit, boost)
    }

    #[test]
    fn a_direction_is_one_of_the_speeds() {
        let of = |direction, posture, mode, aims| {
            clips(Gait::of(direction, posture, mode).unwrap(), aims, Rolls::default(), &PLAIN, Boost::NONE)
        };
        assert_eq!([6, 18, 24].map(|direction| of(direction, 0, 0, false)), [1.0, 2.0, 3.0]);
        assert_eq!([12, 42, 36].map(|direction| of(direction, 0, 0, true)), [4.0, 5.0, 6.0]);
        assert_eq!([49, 43, 31].map(|direction| of(direction, 1, 0, false)), [7.0, 8.0, 9.0]);
        assert_eq!([7, 19, 25].map(|direction| of(direction, 1, 0, true)), [10.0, 11.0, 12.0]);
        assert_eq!(of(24, 1, 3, false), 13.0);
        assert_eq!((Gait::of(1, 1, 0), Gait::of(2, 0, 0)), (Some(Gait::Still), None));
    }

    #[test]
    fn rolls_speed_their_own_ways() {
        let rolls = Rolls { crouch: 0.5, backpedal: 0.25 };
        let of = |gait| clips(gait, false, rolls, &PLAIN, Boost::NONE);
        assert_eq!(of(BACK), 3.0 * 1.25);
        assert_eq!(of(Gait::Goes { low: true, heading: Heading::Forward }), 7.0 * 1.5);
        assert_eq!(of(Gait::Goes { low: true, heading: Heading::Back }), 9.0 * 1.5 * 1.25);
        assert_eq!(of(Gait::Sprints), 13.0);
    }

    #[test]
    fn a_kit_slows_to_the_least_and_no_drug_helps_who_cannot_move() {
        let of = |kit, aims, drug| clips(BACK, aims, Rolls::default(), &Kit(kit), Boost { drug, ..Boost::NONE });
        assert_eq!(of(&[(Modifier::MovementSpeed, -0.5)], false, 0.0), 2.0);
        assert_eq!(of(&[(Modifier::MovementSpeed, -2.0)], false, 0.5), 2.0);
        assert_eq!(of(&[(Modifier::MovementSpeed, 0.5)], false, 0.5), 6.0);
        assert_eq!(of(&[(Modifier::MovementSpeedWhenAiming, 0.5)], true, 0.0), 9.0);
        assert_eq!(of(&[(Modifier::MovementSpeedWhenAiming, 0.5)], false, 0.0), 3.0);
    }

    #[test]
    fn a_step_is_as_fast_as_the_clips() {
        let forward = Forward { wanted: 4.0, least: 1.0 };
        assert_eq!(of_steps(forward, &PLAIN, 0.0), 4.0);
        assert_eq!(of_steps(forward, &Kit(&[(Modifier::MovementSpeed, 0.25)]), 0.25), 6.0);
        assert_eq!(of_steps(forward, &Kit(&[(Modifier::MovementSpeed, -3.0)]), 0.25), 1.0);
    }

    #[test]
    fn blows_add_up_to_their_most() {
        let staggering = Staggering { most: 0.5, lasts: 1.0 };
        let blow = |slows| Blow { at: GameTime(1_000), slows };
        let all = |sum| sum;
        assert_eq!(staggering.stagger([blow(0.25), blow(0.125)].into_iter(), &PLAIN, all), -0.375);
        assert_eq!(staggering.stagger([blow(0.25), blow(0.5)].into_iter(), &PLAIN, all), -0.5);
        assert_eq!(staggering.stagger([].into_iter(), &PLAIN, all).to_bits(), 0.0f32.to_bits());
        // no blow: the short way has the long one's bits, whatever the kit, the skill and the most
        static SYNERGIES: [[(Modifier, f32); 1]; 6] = {
            const fn of(synergy: f32) -> [(Modifier, f32); 1] {
                [(Modifier::ArtefactSynergy, synergy)]
            }
            [of(-3.0), of(-1.0), of(-0.5), of(0.0), of(0.25), of(7.0)]
        };
        for most in [0.5, 0.0, -0.0, -0.25, f32::MIN_POSITIVE] {
            for synergy in &SYNERGIES {
                for share in [0.0, 0.6, 1.0] {
                    let one = Staggering { most, lasts: 1.0 };
                    let long = one.stagger([].into_iter(), &Kit(synergy), |sum| sum * share);
                    assert_eq!(long.to_bits(), one.rest().to_bits(), "{most} {synergy:?} {share}");
                }
            }
        }
        // the most is of what is left of them
        assert_eq!(staggering.stagger([blow(0.25), blow(0.5)].into_iter(), &PLAIN, |sum| sum * 0.5), -0.375);
        let spring = Kit(&[(Modifier::ArtefactSynergy, -1.0)]);
        assert_eq!(staggering.stagger([blow(0.25), blow(0.5)].into_iter(), &spring, all).to_bits(), 0.0f32.to_bits());
        assert!(staggering.is_felt(blow(0.25), GameTime(1_999)));
        assert!(!staggering.is_felt(blow(0.25), GameTime(2_000)));
    }
}
