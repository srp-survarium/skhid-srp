//! The bar that sprinting, jumping and hits empty and rest fills (0.26g `player_stamina`, 0x329290 to 0x329CBE). An empty
//! bar makes its player tired: they sprint again when it is over a mark. What they carry makes sprinting dearer and
//! walking slower.

use engine_math::GameTime;

use crate::modifiers::{Modifier, Modifiers};

/// The player's config, `stamina`: the names are its own.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Settings {
    pub max_value: f32,
    /// a second
    pub sprint_spending_speed: f32,
    /// a second
    pub regeneration_speed: f32,
    pub amount_to_jump: f32,
    /// At this or under it a player is tired,
    pub start_low_stamina_value: f32,
    /// and over this no more.
    pub stop_low_stamina_value: f32,
    /// What weighs nothing, kg,
    pub min_carried_weight: f32,
    /// and what weighs most.
    pub max_carried_weight: f32,
    pub max_carried_weight_movement_speed_modifier: f32,
    pub max_carried_weight_spending_speed_modifier: f32,
}

/// How long after the last spending the bar begins to fill, ms, unless it is empty.
const REST: u32 = 1_000;
/// Less than this is nothing.
const NOTHING: f32 = f32::from_bits(0x3586_37BD);

/// What of a player's stamina a world keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamina {
    pub value: f32,
    /// The time of its last tick.
    pub ticked: GameTime,
    /// The time of the last spending; [`GameTime::NEVER`] in a new life.
    pub spent: GameTime,
    /// When a skill's boost began, by a kill, and when the last one filled the bar.
    pub boosted: GameTime,
    pub boosted_before: GameTime,
    pub tired: bool,
}

/// What a tick has to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Nothing,
    /// The player is tired now,
    Tired,
    /// or is no more.
    Rested,
}

/// How much what a player carries costs them, as shares: of sprinting's price, and of their speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burden {
    pub spending_speed: f32,
    pub movement_speed: f32,
}

impl Stamina {
    /// A new life at a time.
    pub fn fresh(settings: &Settings, now: GameTime) -> Stamina {
        Stamina {
            value: settings.max_value,
            ticked: now,
            spent: GameTime::NEVER,
            boosted: GameTime::NEVER,
            boosted_before: GameTime(0),
            tired: false,
        }
    }

    /// `sprint_price`: what is spent a second of sprinting, for one who sprints.
    pub fn tick(&mut self, settings: &Settings, kit: &impl Modifiers, now: GameTime, sprint_price: Option<f32>) -> Told {
        let most = settings.max_value;
        match sprint_price {
            Some(price) => self.spend(settings, self.since_tick(now) * price),
            None if most > self.value && (self.value == 0.0 || self.spent.after(REST).0 < now.0) => {
                let speed = kit.applied(Modifier::StaminaRegenerationSpeed, settings.regeneration_speed);
                if speed > 0.0 {
                    self.value = held(self.since_tick(now) * speed + self.value, most);
                }
            }
            None => {}
        }
        self.boost(settings, kit, now);
        self.ticked = now;

        if !self.tired && settings.start_low_stamina_value >= self.value {
            self.tired = true;
            Told::Tired
        } else if self.tired && self.value > settings.stop_low_stamina_value {
            self.tired = false;
            Told::Rested
        } else {
            Told::Nothing
        }
    }

    /// How much a tired player lacks to be rested, 0 to 1: their aim suffers by it. 0 for one who is not tired.
    pub fn lack(&self, settings: &Settings) -> f32 {
        let rested = settings.stop_low_stamina_value;
        if self.tired { (rested - self.value) / rested } else { 0.0 }
    }

    /// A skill's boost fills the bar in its time, and not again before its interval is over.
    fn boost(&mut self, settings: &Settings, kit: &impl Modifiers, now: GameTime) {
        let most = settings.max_value;
        if self.value >= most {
            return;
        }
        let lasts = kit.applied(Modifier::StaminaBoostTime, 0.0);
        if lasts > 0.0
            && now.elapsed(self.boosted) < lasts as u32
            && now.elapsed(self.boosted_before) > kit.applied(Modifier::StaminaBoostInterval, 0.0) as u32
        {
            let speed = (kit.applied(Modifier::StaminaBoostAmount, most) - most) / lasts;
            self.value = held(now.elapsed(self.ticked) as f32 * speed + self.value, most);
            self.boosted_before = now;
        }
    }

    /// Seconds since the last tick.
    fn since_tick(&self, now: GameTime) -> f32 {
        now.elapsed(self.ticked) as f32 * 0.001
    }

    /// Takes an amount, at the time of the last tick.
    pub fn spend(&mut self, settings: &Settings, amount: f32) {
        if amount < NOTHING {
            return;
        }
        self.take(settings, amount);
        self.spent = self.ticked;
    }

    /// Takes an amount without a spending's rest after it.
    pub fn take(&mut self, settings: &Settings, amount: f32) {
        self.value = held(self.value - amount, settings.max_value);
    }

    pub fn can_jump(&self, settings: &Settings, kit: &impl Modifiers) -> bool {
        self.value >= jump_price(settings, kit)
    }

    pub fn jump(&mut self, settings: &Settings, kit: &impl Modifiers) {
        self.spend(settings, jump_price(settings, kit));
    }
}

/// What a second of sprinting takes.
pub fn sprint_price(settings: &Settings, kit: &impl Modifiers) -> f32 {
    spending(settings.sprint_spending_speed, kit)
}

fn jump_price(settings: &Settings, kit: &impl Modifiers) -> f32 {
    spending(settings.amount_to_jump, kit)
}

fn spending(amount: f32, kit: &impl Modifiers) -> f32 {
    kit.applied(Modifier::StaminaSpendingSpeedSkill, kit.applied(Modifier::StaminaSpendingSpeed, amount))
}

/// What carrying a weight costs.
pub fn burden(settings: &Settings, kit: &impl Modifiers, weight: f32) -> Burden {
    let least = settings.min_carried_weight;
    let part = (weight - least) / (kit.applied(Modifier::MaxCarriedWeight, settings.max_carried_weight) - least);
    let part = if 0.0 >= part {
        0.0
    } else if 1.0 >= part {
        part
    } else {
        1.0
    };
    let movement_speed = if kit.has(Modifier::MaxCarriedWeightUltimate) {
        0.0
    } else {
        let most = kit.applied(Modifier::OverweightPenalty, settings.max_carried_weight_movement_speed_modifier);
        // the whole penalty at no weight's cost less its share: the game's own order
        (1.0 - part) * -most + most
    };
    Burden { spending_speed: settings.max_carried_weight_spending_speed_modifier * part, movement_speed }
}

/// Whether a weight is too much to sprint with.
pub fn overburdened(settings: &Settings, kit: &impl Modifiers, weight: f32) -> bool {
    !kit.has(Modifier::CanSprint) && weight >= kit.applied(Modifier::MaxCarriedWeight, settings.max_carried_weight)
}

/// Between nothing and the most.
fn held(value: f32, most: f32) -> f32 {
    if 0.0 >= value {
        0.0
    } else if most >= value {
        value
    } else {
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plain;

    impl Modifiers for Plain {
        fn sum(&self, _: Modifier) -> f32 {
            0.0
        }
    }

    const SETTINGS: Settings = Settings {
        max_value: 100.0,
        sprint_spending_speed: 5.0,
        regeneration_speed: 10.0,
        amount_to_jump: 10.0,
        start_low_stamina_value: 0.0,
        stop_low_stamina_value: 20.0,
        min_carried_weight: 10.0,
        max_carried_weight: 40.0,
        max_carried_weight_movement_speed_modifier: -0.3,
        max_carried_weight_spending_speed_modifier: 1.5,
    };

    #[test]
    fn who_sprints_till_they_are_tired_rests_three_seconds() {
        let mut bar = Stamina::fresh(&SETTINGS, GameTime(1_000));
        let mut now = GameTime(1_000);
        let mut told = Told::Nothing;
        while told == Told::Nothing {
            now = now.after(50);
            told = bar.tick(&SETTINGS, &Plain, now, Some(sprint_price(&SETTINGS, &Plain)));
        }
        assert_eq!((told, bar.value), (Told::Tired, 0.0));
        let sprinted = now.0 - 1_000;
        assert!((20_000..20_100).contains(&sprinted), "{sprinted}");
        assert!(!bar.can_jump(&SETTINGS, &Plain));
        while bar.tick(&SETTINGS, &Plain, now, None) != Told::Rested {
            now = now.after(50);
        }
        let rested = now.0 - 1_000 - sprinted;
        assert!((2_900..3_200).contains(&rested), "{rested}");
    }

    #[test]
    fn a_burden_grows_from_the_least_weight_to_the_most() {
        let of = |weight| burden(&SETTINGS, &Plain, weight);
        assert_eq!(of(5.0), Burden { spending_speed: 0.0, movement_speed: 0.0 });
        assert_eq!(of(25.0).spending_speed, 0.75);
        assert_eq!(of(60.0), Burden { spending_speed: 1.5, movement_speed: -0.3 });
        assert!(overburdened(&SETTINGS, &Plain, 40.0) && !overburdened(&SETTINGS, &Plain, 39.9));
    }
}
