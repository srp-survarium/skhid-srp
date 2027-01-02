//! How a gun at the eye sways with its shooter's breath (0.26g `breath_vibration_calculator`, 0x31D040 to 0x31DBF6): a lying
//! eight, wider and slower the more the gun spreads. Holding the breath stops it for some seconds; who holds it to the end
//! is out of breath, loses all their stamina and has the gun drop for a while.

use core::f32::consts::{FRAC_PI_2, TAU};

use engine_math::trig::{cosine, sine};

use crate::modifiers::{Modifier, Modifiers};

/// The player's config, `character_breath_vibration_params`: the names are its own, the times in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lungs {
    pub max_breath_holding_time: f32,
    /// How long the sway takes to stop,
    pub base_time_to_hold_breath: f32,
    /// and to come back.
    pub time_to_speed_up_after_breath_holding: f32,
    /// How far the gun drops for one out of breath.
    pub penalty_for_shortbreathing: f32,
    pub time_to_get_penalty_for_shortbreathing: f32,
    pub time_to_recover_after_shortbreathing: f32,
    pub dispersion_to_amplitude_ratio: f32,
    pub dispersion_to_speed_ratio: f32,
    pub dispersion_to_time_to_hold_breath_ratio: f32,
}

/// The gun's config, `breath_vibration`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub base_horizontal_amplitude: f32,
    pub base_vertical_amplitude: f32,
    /// s
    pub base_period: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breathing {
    Normal,
    Holding,
    /// Out of breath.
    Short,
}

/// A gun's sway, from the time it comes to the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breath {
    pub breathing: Breathing,
    /// How many eights it has swayed.
    pub phase: f32,
    /// To the right and up.
    pub sway: [f32; 2],
    pub amplitude: f32,
    /// How long the breath can be held yet, s.
    pub reserve: f32,
    /// 1 as it is, 0 for a gun that is still.
    pub speed: f32,
    /// How much of being out of breath there is, 0 to 1.
    pub penalty: f32,
    /// How long the breath is held yet after its key is up, s.
    pub delay: f32,
}

/// Who holds the gun.
#[derive(Clone, Copy)]
pub struct Shooter<'a, M> {
    pub lungs: &'a Lungs,
    pub kit: &'a M,
    /// Whether they hold the breath's key, with the aim's.
    pub holds: bool,
    /// How long they hold a breath yet after its key is up, s: the game's setting `not_holding_breath_delay`.
    pub keeps: f32,
    pub tired: bool,
}

/// What a tick has to tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The breath is held now, or no more.
    pub held: Option<bool>,
    /// There is none left: it takes all the stamina.
    pub winded: bool,
}

impl Breath {
    /// The gun comes to the eye.
    pub fn start(lungs: &Lungs, kit: &impl Modifiers) -> Breath {
        Breath {
            breathing: Breathing::Normal,
            phase: 0.25,
            sway: [0.0; 2],
            amplitude: 0.0,
            reserve: reserve(lungs, kit),
            speed: 1.0,
            penalty: 0.0,
            delay: 0.0,
        }
    }

    /// A tick of `passed` seconds, the gun's spread now in degrees.
    pub fn tick(&mut self, gun: &Gun, shooter: &Shooter<'_, impl Modifiers>, spread: f32, passed: f32) -> Told {
        let held = self.breathe(shooter);
        let spread = shooter.kit.applied(Modifier::BreathVibration, spread);
        self.pass(shooter, spread, passed);
        self.move_on(gun, shooter.lungs, spread, passed);
        Told { held, winded: 0.0 >= self.reserve }
    }

    /// The gun leaves the eye: a breath is held no more.
    pub fn end(&mut self, lungs: &Lungs, kit: &impl Modifiers) -> Told {
        let held = match self.breathing {
            Breathing::Holding => Some(self.let_go(Breathing::Normal, lungs, kit)),
            Breathing::Short if self.penalty == 1.0 => {
                self.breathing = Breathing::Normal;
                None
            }
            Breathing::Normal | Breathing::Short => None,
        };
        Told { held, winded: false }
    }

    /// From one way to breathe to the next: whether the breath is held now, if that changed.
    fn breathe(&mut self, shooter: &Shooter<'_, impl Modifiers>) -> Option<bool> {
        let next = match self.breathing {
            Breathing::Normal if shooter.holds && !shooter.tired && self.penalty == 0.0 => Breathing::Holding,
            Breathing::Holding if self.delay == 0.0 => Breathing::Normal,
            Breathing::Holding if 0.0 >= self.reserve => Breathing::Short,
            Breathing::Short if self.penalty == 1.0 => Breathing::Normal,
            same => same,
        };
        match (self.breathing, next) {
            (Breathing::Holding, Breathing::Holding) => None,
            (Breathing::Holding, _) => Some(self.let_go(next, shooter.lungs, shooter.kit)),
            (_, Breathing::Holding) => {
                self.breathing = next;
                self.delay = shooter.keeps;
                Some(true)
            }
            _ => {
                self.breathing = next;
                None
            }
        }
    }

    /// A held breath is let go, for `next`: it is held no more.
    fn let_go(&mut self, next: Breathing, lungs: &Lungs, kit: &impl Modifiers) -> bool {
        self.breathing = next;
        self.reserve = reserve(lungs, kit);
        self.delay = 0.0;
        false
    }

    /// What the time does to it.
    fn pass(&mut self, shooter: &Shooter<'_, impl Modifiers>, spread: f32, passed: f32) {
        let lungs = shooter.lungs;
        match self.breathing {
            Breathing::Normal => {
                self.penalty = left(self.penalty - passed / lungs.time_to_recover_after_shortbreathing);
                self.speed = whole(passed / lungs.time_to_speed_up_after_breath_holding + self.speed);
            }
            Breathing::Holding => {
                self.reserve = left(self.reserve - passed);
                let stops = lungs.dispersion_to_time_to_hold_breath_ratio * spread + lungs.base_time_to_hold_breath;
                self.speed = left(self.speed - passed / stops);
                self.delay = if shooter.holds { shooter.keeps } else { left(self.delay - passed) };
            }
            Breathing::Short => {
                self.penalty = whole(passed / lungs.time_to_get_penalty_for_shortbreathing + self.penalty);
            }
        }
    }

    /// The gun's way along the eight.
    fn move_on(&mut self, gun: &Gun, lungs: &Lungs, spread: f32, passed: f32) {
        let dropped = sine(self.penalty * FRAC_PI_2);
        let (drop, calm) = (dropped as f32, (1.0 - dropped) as f32);

        let period = gun.base_period / (1.0 - lungs.dispersion_to_speed_ratio * spread);
        self.phase += self.speed / period * passed * calm;
        let angle = self.phase * TAU;
        let (across, up) = (cosine(angle) as f32, sine(angle * 2.0) as f32);

        let amplitude = lungs.dispersion_to_amplitude_ratio * spread + 1.0;
        self.amplitude += (amplitude - self.amplitude) * self.speed;
        self.sway = [
            drop * 0.0 + calm * (self.amplitude * (across * gun.base_horizontal_amplitude)),
            lungs.penalty_for_shortbreathing * drop + calm * (self.amplitude * (up * gun.base_vertical_amplitude)),
        ];
    }
}

fn reserve(lungs: &Lungs, kit: &impl Modifiers) -> f32 {
    kit.applied(Modifier::BreathHoldingTime, lungs.max_breath_holding_time)
}

/// Not less than nothing.
fn left(value: f32) -> f32 {
    if value > 0.0 { value } else { 0.0 }
}

/// Not more than the whole.
fn whole(value: f32) -> f32 {
    if 1.0 > value { value } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kit that changes nothing.
    #[derive(Clone, Copy)]
    struct Plain;

    impl Modifiers for Plain {
        fn sum(&self, _: Modifier) -> f32 {
            0.0
        }
    }

    const LUNGS: Lungs = Lungs {
        max_breath_holding_time: 5.0,
        base_time_to_hold_breath: 1.0,
        time_to_speed_up_after_breath_holding: 2.0,
        penalty_for_shortbreathing: 0.2,
        time_to_get_penalty_for_shortbreathing: 1.0,
        time_to_recover_after_shortbreathing: 2.0,
        dispersion_to_amplitude_ratio: 0.1,
        dispersion_to_speed_ratio: 0.05,
        dispersion_to_time_to_hold_breath_ratio: 0.0,
    };
    const GUN: Gun = Gun { base_horizontal_amplitude: 0.01, base_vertical_amplitude: 0.005, base_period: 4.0 };

    #[test]
    fn a_breath_held_to_the_end_takes_the_stamina() {
        let shooter = Shooter { lungs: &LUNGS, kit: &Plain, holds: true, keeps: 1.0, tired: false };
        let mut breath = Breath::start(&LUNGS, &Plain);
        let mut tick = |shooter| breath.tick(&GUN, &shooter, 1.0, 0.05);
        assert_eq!(tick(shooter), Told { held: Some(true), winded: false });
        let ticks = (1..200).find(|_| tick(shooter).winded).unwrap();
        assert!((98..=100).contains(&ticks), "{ticks}");
        assert_eq!(tick(shooter), Told { held: Some(false), winded: false });
        assert_eq!((breath.breathing, breath.speed), (Breathing::Short, 0.0));
        // no other breath is held until this one is back: a second down and two up
        let ticks = (1..200).find(|_| breath.tick(&GUN, &shooter, 1.0, 0.05).held == Some(true)).unwrap();
        assert!((58..=62).contains(&ticks), "{ticks}");
    }

    #[test]
    fn a_breath_is_held_a_second_after_its_key() {
        let shooter = Shooter { lungs: &LUNGS, kit: &Plain, holds: true, keeps: 1.0, tired: false };
        let mut breath = Breath::start(&LUNGS, &Plain);
        breath.tick(&GUN, &shooter, 0.0, 0.05);
        let lets_go = Shooter { holds: false, ..shooter };
        let ticks = (1..200).find(|_| breath.tick(&GUN, &lets_go, 0.0, 0.05).held == Some(false)).unwrap();
        assert!((20..=22).contains(&ticks), "{ticks}");
        // or till the gun leaves the eye
        breath.tick(&GUN, &shooter, 0.0, 0.05);
        assert_eq!(breath.end(&LUNGS, &Plain).held, Some(false));
    }
}
