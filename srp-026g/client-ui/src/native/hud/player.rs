//! The player's body, stamina and the marks of hits.
//!
//! The art has the body, the stamina and the ammunition in one symbol. It
//! is made here, and the ammunition (`weapon.rs`) takes its part of it.
#![forbid(unsafe_code)]

mod body;
mod hits;
mod stamina;

use super::frame::{Frame, Slot};
use super::read::{exactly, flag, number, uint};
use crate::Value;
use crate::ui::{Clip, Scene};
use body::Body;
use hits::Hits;
use stamina::Stamina;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum BodyPart {
    LeftHand,
    RightHand,
    LeftLeg,
    RightLeg,
    Head,
    Body,
}

impl BodyPart {
    fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            1 => Ok(Self::LeftHand),
            2 => Ok(Self::RightHand),
            3 => Ok(Self::LeftLeg),
            4 => Ok(Self::RightLeg),
            5 => Ok(Self::Head),
            6 => Ok(Self::Body),
            _ => Err(Fault::Argument),
        }
    }
}

/// How a part of the body does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Condition {
    Whole,
    /// Above its break point: the share of the way down to it.
    Hurt(f64),
    /// Below it: the share of the break point's health it still has.
    Broken(f64),
}

impl Condition {
    /// By the part's share of its full health and the share it breaks at.
    fn of(health: f64, breaks_at: f64) -> Self {
        if health < breaks_at {
            Self::Broken(health / breaks_at)
        } else if health < 1. {
            Self::Hurt((1. - health) / (1. - breaks_at))
        } else {
            Self::Whole
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// Told of all six at the start, then of each that changed by more
    /// than a hundredth (0x2370E0).
    Health {
        part: BodyPart,
        condition: Condition,
    },
    /// The marks of hits go. The body keeps its colours.
    ClearHits,
    /// Where the shot came from, in radians on the ground, as the player's
    /// own turn is told. The game sends an amount too, always the same.
    Hit {
        direction: f64,
    },
    ShowStamina(bool),
    /// 0 to 1.
    Stamina(f64),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_body_part_hp" => {
                let [part, health, breaks_at] = exactly(args)?;
                Ok(Self::Health {
                    part: BodyPart::parse(part)?,
                    condition: Condition::of(number(health)?, number(breaks_at)?),
                })
            }
            "reset_damage_indicator" => exactly(args).map(|[]| Self::ClearHits),
            "hit_player" => {
                let [direction, amount] = exactly(args)?;
                number(amount)?;
                number(direction).map(|direction| Self::Hit { direction })
            }
            "show_stamina" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::ShowStamina)
            }
            "set_stamina" => {
                let [share] = exactly(args)?;
                number(share).map(Self::Stamina)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

pub(super) struct Player {
    block: Clip,
    body: Body,
    stamina: Stamina,
    hits: Hits,
}

impl Player {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let block = scene.spawn(
            frame.slot(Slot::Player),
            scene.symbol("HUDPlayerInfo")?,
            "block",
        )?;
        Ok(Self {
            block,
            body: Body::new(scene, block)?,
            stamina: Stamina::new(scene, block)?,
            hits: Hits::new(scene, frame.slot(Slot::HitMarks))?,
        })
    }

    /// The symbol the ammunition is drawn in too.
    pub fn block(&self) -> Clip {
        self.block
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Health { part, condition } => self.body.set(scene, part, condition),
            Message::ClearHits => self.hits.clear(scene),
            Message::Hit { direction } => self.hits.hit(scene, direction),
            Message::ShowStamina(shown) => self.stamina.show(scene, shown),
            Message::Stamina(share) => self.stamina.set(scene, share),
        }
    }

    /// The player turned, in radians on the ground.
    pub fn turn(&mut self, scene: &Scene<'_>, turn: f64) -> Reply<()> {
        self.hits.turn(scene, turn)
    }

    /// The body keeps its colours: the game tells the changes only.
    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.hits.clear(scene)?;
        self.stamina.show(scene, false)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.stamina.frame(scene)?;
        self.hits.frame(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_hurt_down_to_its_break_point_and_broken_below() {
        assert_eq!(Condition::of(1., 0.5), Condition::Whole);
        assert_eq!(Condition::of(0.75, 0.5), Condition::Hurt(0.5));
        assert_eq!(Condition::of(0.5, 0.5), Condition::Hurt(1.));
        assert_eq!(Condition::of(0.25, 0.5), Condition::Broken(0.5));
        assert_eq!(Condition::of(0., 0.5), Condition::Broken(0.));
        // Breaking at once or never leaves one of the two out.
        assert_eq!(Condition::of(1., 1.), Condition::Whole);
        assert_eq!(Condition::of(0.5, 1.), Condition::Broken(0.5));
        assert_eq!(Condition::of(0., 0.), Condition::Hurt(1.));
    }
}
