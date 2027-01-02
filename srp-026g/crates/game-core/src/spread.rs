//! How far from its sight a gun shoots, in degrees (0.26g `dispersion_calculator`, 0x331050 to 0x331832): the gun's own
//! spread with its ammunition, what its shooter's stance, steps and wounds add, and what its last shots do. A gun that is
//! wholly at the eye has only its own.

use engine_math::GameTime;

use crate::modifiers::{Modifier, Modifiers};

/// A value on its way to another in a time of its own (0.26g `transition_helper`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    pub value: f32,
    pub from: f32,
    pub to: f32,
    /// s
    pub lasts: f32,
    /// [`GameTime::NEVER`] once it is there.
    pub began: GameTime,
}

impl Eased {
    /// One that stays where it is.
    pub const fn at(value: f32) -> Eased {
        Eased { value, from: value, to: value, lasts: 0.0, began: GameTime::NEVER }
    }

    fn turn_to(&mut self, to: f32, lasts: f32, now: GameTime) {
        *self = Eased { value: self.value, from: self.value, to, lasts, began: now };
    }

    /// To another value from where it is, unless it is on its way there.
    pub fn go_to(&mut self, to: f32, lasts: f32, now: GameTime) {
        if self.to != to {
            self.turn_to(to, lasts, now);
        }
    }

    /// Whether it came there now.
    pub fn tick(&mut self, now: GameTime) -> bool {
        if self.value == self.to {
            return false;
        }
        let passed = now.elapsed(self.began) as f32 * 0.001;
        if passed >= self.lasts {
            *self = Eased::at(self.to);
        } else {
            self.value = (self.to - self.from) * (passed / self.lasts) + self.from;
        }
        self.value == self.to
    }
}

/// A number for each way to stand and move, as the configs name them; for a gun at the hip and at the eye where that counts.
///
/// The numbers of a player's and a gun's config are read at every tick of every gun, and a shot's: these five types are laid
/// out as the game has them in memory (twelve, fifteen, thirteen and eight floats on end), so that who has the game's memory
/// hands out a reference and copies nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Postures {
    pub idle: Held,
    pub walk: Held,
    pub run: f32,
    pub jump: f32,
    pub crouch: Held,
    pub crouch_walk: Held,
    /// Lying down, which the configs have and nobody does.
    pub prone: Held,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Held {
    pub hip: f32,
    pub aimed: f32,
}

/// The player's config, `dispersion`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Character {
    pub spread: Postures,
    /// The least there is with no breath left at all.
    pub low_stamina: f32,
    pub injury_penalty_for_double_handed: f32,
    pub injury_penalty_for_one_handed: f32,
}

/// The same, `skill_influence`: how much of the shooter's skill with a gun counts.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Influence {
    pub skill: Postures,
    pub low_stamina: f32,
}

/// The gun's config, `dispersion`: the names are its own.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Gun {
    pub base_dispersion: f32,
    pub one_shoot_dispersion_amount: f32,
    pub reload_dispersion_amount: f32,
    /// Degrees a second, down
    pub speed_of_aiming: f32,
    /// and up.
    pub growth_speed: f32,
    pub max_dispersion: f32,
    pub from_the_hip_multiplier: f32,
    pub aim_multiplier: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouching,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    Idle,
    CrouchWalk,
    Walk,
    Sprint,
    Jump,
}

impl Stance {
    /// Whether one who stands and moves so can have a gun at the eye.
    pub fn aims(self, movement: Movement) -> bool {
        match self {
            Stance::Standing => !matches!(movement, Movement::Sprint | Movement::Jump),
            Stance::Crouching => true,
            Stance::Dead => false,
        }
    }
}

/// Who holds the gun, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shooter {
    pub stance: Stance,
    pub movement: Movement,
    pub aims: bool,
    pub broken_arms: u8,
    /// Whether the gun takes both hands.
    pub double_handed: bool,
    /// [`Stamina::lack`](crate::stamina::Stamina::lack) of theirs.
    pub low_stamina: f32,
}

/// A gun's spread now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    /// What its shooter adds,
    pub character: Eased,
    /// and its last shots.
    pub shots: Eased,
    /// How much of the shooter's skill counts now.
    pub influence: f32,
}

/// What the numbers of a tick come from.
pub struct Rules<'a, M> {
    pub gun: &'a Gun,
    pub character: &'a Character,
    pub influence: &'a Influence,
    pub kit: &'a M,
}

impl Postures {
    fn of(&self, shooter: &Shooter) -> f32 {
        let held = |held: Held| if shooter.aims { held.aimed } else { held.hip };
        match (shooter.stance, shooter.movement) {
            (Stance::Crouching, Movement::Idle) => held(self.crouch),
            (Stance::Crouching, _) => held(self.crouch_walk),
            (_, Movement::Idle) => held(self.idle),
            (_, Movement::Walk | Movement::CrouchWalk) => held(self.walk),
            (_, Movement::Sprint) => self.run,
            (_, Movement::Jump) => self.jump,
        }
    }
}

impl<M: Modifiers> Rules<'_, M> {
    fn influence(&self, shooter: &Shooter) -> f32 {
        if shooter.low_stamina > 0.0 {
            self.influence.low_stamina
        } else if shooter.stance == Stance::Dead {
            1.0
        } else {
            self.influence.skill.of(shooter)
        }
    }

    /// What a stance and steps come to, less what skills take from it.
    fn posture(&self, shooter: &Shooter) -> f32 {
        let base = self.character.spread.of(shooter);
        let spread = match (shooter.stance, shooter.movement, shooter.aims) {
            (Stance::Crouching, _, true) | (_, Movement::Idle, true) => base,
            (Stance::Crouching, _, false) | (_, Movement::Idle | Movement::Sprint | Movement::Jump, _) => {
                self.kit.applied(Modifier::DispersionFromHip, base)
            }
            (_, Movement::Walk | Movement::CrouchWalk, true) => self.kit.applied(Modifier::DispersionMovementInfluence, base),
            (_, Movement::Walk | Movement::CrouchWalk, false) => self
                .kit
                .applied_together(&[(Modifier::DispersionMovementInfluence, 1.0), (Modifier::DispersionFromHip, 1.0)], base),
        };
        let least = self.character.low_stamina * shooter.low_stamina;
        if least > spread { least } else { spread }
    }

    fn injury(&self, shooter: &Shooter) -> f32 {
        let penalty = match (shooter.broken_arms, shooter.double_handed) {
            (0, _) | (1, false) => 0.0,
            (_, true) => self.character.injury_penalty_for_double_handed,
            (_, false) => self.character.injury_penalty_for_one_handed,
        };
        self.kit.applied(Modifier::InjuryPenalty, penalty)
    }

    /// How much of the shooter's skill counts, and what they add in the end.
    fn target(&self, shooter: &Shooter) -> (f32, f32) {
        let influence = self.influence(shooter);
        let (posture, injury) = (self.posture(shooter), self.injury(shooter));
        let held = if shooter.aims { self.gun.aim_multiplier } else { self.gun.from_the_hip_multiplier };
        (influence, self.kit.weighed(Modifier::Dispersion, held * posture + injury, influence))
    }

    /// What some shots, or a reload, are worth now, on its way to nothing.
    fn settling(&self, value: f32, now: GameTime) -> Eased {
        let mut shots = Eased::at(value);
        if value != 0.0 {
            shots.turn_to(0.0, value.abs() / self.gun.speed_of_aiming, now);
        }
        shots
    }
}

impl Spread {
    /// A gun that comes into its shooter's hands.
    pub fn start(rules: &Rules<'_, impl Modifiers>, shooter: &Shooter, now: GameTime) -> Spread {
        let (influence, target) = rules.target(shooter);
        // the game asks this one too: its list is sorted then
        rules.kit.applied(Modifier::AimingSpeed, rules.gun.speed_of_aiming);
        let taken = rules.kit.weighed(Modifier::Dispersion, rules.gun.reload_dispersion_amount, influence);
        let most = rules.gun.max_dispersion;
        // the greater of the two: the game's own rule
        let shots = rules.settling(if taken > most { taken } else { most }, now);
        Spread { character: Eased::at(target), shots, influence }
    }

    /// A tick of its shooter.
    pub fn tick(&mut self, rules: &Rules<'_, impl Modifiers>, shooter: &Shooter, now: GameTime) {
        let (influence, target) = rules.target(shooter);
        self.influence = influence;
        let down = rules.kit.applied(Modifier::AimingSpeed, rules.gun.speed_of_aiming);
        let speed = if self.character.value > target { down } else { rules.gun.growth_speed };
        self.character.go_to(target, (target - self.character.value).abs() / speed, now);
        self.character.tick(now);
        self.shots.tick(now);
    }

    /// A shot adds its part.
    pub fn fire(&mut self, rules: &Rules<'_, impl Modifiers>, now: GameTime) {
        let one = rules.kit.weighed(Modifier::Dispersion, rules.gun.one_shoot_dispersion_amount, self.influence);
        let (most, sum) = (rules.gun.max_dispersion, self.shots.value + one);
        self.shots = rules.settling(if most > sum { sum } else { most }, now);
    }

    /// What a shot has now, `own` the gun's with its ammunition. `settled`: the gun is wholly at the eye.
    pub fn of_shot(&self, own: f32, settled: bool) -> f32 {
        own + if settled { 0.0 } else { self.shots.value + self.character.value }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kit that changes nothing.
    struct Plain;

    impl Modifiers for Plain {
        fn sum(&self, _: Modifier) -> f32 {
            0.0
        }
    }

    const GUN: Gun = Gun {
        base_dispersion: 0.1,
        one_shoot_dispersion_amount: 0.5,
        reload_dispersion_amount: 1.0,
        speed_of_aiming: 4.0,
        growth_speed: 8.0,
        max_dispersion: 2.0,
        from_the_hip_multiplier: 1.0,
        aim_multiplier: 0.5,
    };

    fn held(hip: f32) -> Held {
        Held { hip, aimed: hip / 2.0 }
    }

    const fn numbers(from: f32) -> [f32; 6] {
        [from, from * 2.0, from * 3.0, from * 4.0, from / 2.0, from * 0.75]
    }

    fn postures([idle, walk, run, jump, crouch, crouch_walk]: [f32; 6]) -> Postures {
        Postures { idle: held(idle), walk: held(walk), run, jump, crouch: held(crouch), crouch_walk: held(crouch_walk), prone: held(0.0) }
    }

    #[test]
    fn a_config_is_laid_out_as_the_game_has_it() {
        use core::mem::{align_of, offset_of, size_of};
        assert_eq!((size_of::<Postures>(), size_of::<Character>(), size_of::<Influence>(), size_of::<Gun>()), (48, 60, 52, 32));
        assert_eq!((align_of::<Character>(), align_of::<Influence>(), align_of::<Gun>()), (4, 4, 4));
        assert_eq!((offset_of!(Postures, run), offset_of!(Postures, crouch), offset_of!(Postures, prone)), (16, 24, 40));
        assert_eq!((offset_of!(Character, low_stamina), offset_of!(Influence, low_stamina)), (48, 48));
        assert_eq!((offset_of!(Gun, speed_of_aiming), offset_of!(Gun, aim_multiplier)), (12, 28));
    }

    #[test]
    fn a_walk_widens_it_and_a_rest_takes_it_back() {
        let character = Character {
            spread: postures(numbers(1.0)),
            low_stamina: 1.0,
            injury_penalty_for_double_handed: 1.0,
            injury_penalty_for_one_handed: 0.5,
        };
        let influence = Influence { skill: postures(numbers(1.0)), low_stamina: 0.0 };
        let rules = Rules { gun: &GUN, character: &character, influence: &influence, kit: &Plain };
        let stands = Shooter {
            stance: Stance::Standing,
            movement: Movement::Idle,
            aims: false,
            broken_arms: 0,
            double_handed: true,
            low_stamina: 0.0,
        };
        let mut spread = Spread::start(&rules, &stands, GameTime(0));
        assert_eq!((spread.character, spread.shots.value), (Eased::at(1.0), 2.0));

        let walks = Shooter { movement: Movement::Walk, ..stands };
        spread.tick(&rules, &walks, GameTime(0));
        // a degree more at 8 a second
        assert_eq!((spread.character.to, spread.character.lasts), (2.0, 0.125));
        spread.tick(&rules, &walks, GameTime(50));
        assert_eq!(spread.character.value, 1.4);
        spread.tick(&rules, &walks, GameTime(150));
        assert_eq!(spread.character, Eased::at(2.0));
        spread.tick(&rules, &stands, GameTime(150));
        // and back at 4
        assert_eq!((spread.character.to, spread.character.lasts), (1.0, 0.25));
        // its shots never add more than the most
        spread.tick(&rules, &stands, GameTime(500));
        assert_eq!(spread.shots, Eased::at(0.0));
        for _ in 0..5 {
            spread.fire(&rules, GameTime(500));
        }
        assert_eq!((spread.shots.value, spread.of_shot(0.1, true)), (2.0, 0.1));
        // an arm broken counts only for a gun that takes both
        let hurt = Shooter { broken_arms: 1, ..stands };
        assert_eq!(rules.target(&hurt).1, 2.0);
        assert_eq!(rules.target(&Shooter { double_handed: false, ..hurt }).1, 1.0);
    }
}
