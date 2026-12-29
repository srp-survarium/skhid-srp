//! The player's body, stamina and the marks of hits. Not written: HC3.
#![forbid(unsafe_code)]
use super::read::{exactly, flag, number, uint};
use crate::Value;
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// A share of the part's full health, and the share under which the
    /// part counts as broken. The game works both out as `f32`.
    Health {
        part: BodyPart,
        health: f64,
        breaks_at: f64,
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
                    health: number(health)?,
                    breaks_at: number(breaks_at)?,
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
