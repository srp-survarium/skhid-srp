//! What the player's state does to the whole view: pain, blood, a grenade
//! near by, and the view closing while dead. Not written: HC4.
#![forbid(unsafe_code)]
use super::read::{exactly, flag, number, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Drip {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Effect {
    Pain,
    Blood(Drip),
    Grenade,
}

impl Effect {
    fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            0 => Ok(Self::Pain),
            1 => Ok(Self::Blood(Drip::First)),
            2 => Ok(Self::Blood(Drip::Second)),
            3 => Ok(Self::Blood(Drip::Third)),
            4 => Ok(Self::Grenade),
            _ => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// The highest priority lies at the back.
    Add {
        effect: Effect,
        priority: u32,
    },
    /// Pain and a grenade by their strength, 0 to 1. Blood by its frame,
    /// from 1.
    Update {
        effect: Effect,
        value: f64,
    },
    Remove(Effect),
    /// The view black while the player is dead.
    Dead(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "add_effect" => {
                let [effect, priority] = exactly(args)?;
                Ok(Self::Add {
                    effect: Effect::parse(effect)?,
                    priority: uint(priority)?,
                })
            }
            "update_effect" => {
                let [effect, value] = exactly(args)?;
                Ok(Self::Update {
                    effect: Effect::parse(effect)?,
                    value: number(value)?,
                })
            }
            "remove_effect" => {
                let [effect] = exactly(args)?;
                Effect::parse(effect).map(Self::Remove)
            }
            "set_dead_black" => {
                let [dead] = exactly(args)?;
                flag(dead).map(Self::Dead)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
