//! The crosshair, the marker of a hit, and the charge of a held key round
//! it. Not written: HC4.
#![forbid(unsafe_code)]
use super::ids::Cell;
use super::read::{always_false, exactly, flag, number, uint};
use crate::Value;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// How the crosshair stands now. It comes with the weapon's state.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Aim {
    pub shown: bool,
    pub spread: f64,
}

/// Where a held key's charge is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Spot {
    /// On the quick cell of what the key will use, while the cell shows.
    Cell(Cell),
    Crosshair,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Charge {
    None,
    /// Thousandths of the hold time gone, 1 to 999.
    Filling {
        at: Spot,
        permille: u16,
    },
    /// It flashes once and goes by itself.
    Fired {
        at: Spot,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// A hit of the player's: how hard, 0 to 1, and how long its marker
    /// holds before it fades.
    Hit {
        strength: f64,
        hold: Duration,
        killed: bool,
    },
    /// The quick slots draw it too.
    Charge(Charge),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "crosshair_enemy_hit" => {
                let [strength, hold, killed, debug] = exactly(args)?;
                always_false(debug)?;
                Ok(Self::Hit {
                    strength: number(strength)?,
                    hold: Duration::from_millis(uint(hold)?.into()),
                    killed: flag(killed)?,
                })
            }
            "srp_hold_charge" => {
                let [spot, permille] = exactly(args)?;
                let at = match uint(spot)? {
                    6 => Spot::Crosshair,
                    _ => Spot::Cell(Cell::parse(spot)?),
                };
                Ok(Self::Charge(match uint(permille)? {
                    0 => Charge::None,
                    permille @ 1..=999 => Charge::Filling {
                        at,
                        permille: permille as u16,
                    },
                    1000 => Charge::Fired { at },
                    _ => return Err(Fault::Argument),
                }))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
