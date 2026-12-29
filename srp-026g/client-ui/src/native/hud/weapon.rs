//! The weapon in hand: its ammunition. Not written: HC3. The same call
//! brings the crosshair's spread, which is the crosshair's.
#![forbid(unsafe_code)]
use super::crosshair::Aim;
use super::read::{Row, exactly, flag, list, number, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A kind of ammunition the weapon takes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Kind {
    pub icon: u32,
    /// Left out by an item without one in its description.
    pub name: Option<String>,
    pub count: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Ammunition {
    /// The kind and the choices below can disagree for a tick: the game
    /// changes the weapon first.
    pub kinds: Vec<Kind>,
    /// The kind loaded, by its place in `kinds`.
    pub active: u32,
    /// The kind the player is changing to, the same way.
    pub selected: u32,
    /// The art's frame for the way it fires, from 1.
    pub fire_mode: u32,
    pub shown: bool,
    pub rounds: u32,
}

/// Sent each tick when any of it changed, so nearly every tick while the
/// player moves.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Message {
    pub ammunition: Ammunition,
    pub aim: Aim,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "update_current_player_weapon_stats" {
            return Err(Fault::UnknownMethod);
        }
        let [
            kinds,
            active,
            fire_mode,
            shown,
            rounds,
            crosshair,
            size,
            selected,
        ] = exactly(args)?;
        Ok(Self {
            ammunition: Ammunition {
                kinds: list(kinds, |row| {
                    let row = Row::of(row)?;
                    Ok(Kind {
                        icon: uint(row.get("icon")?)?,
                        name: row.find("name").map(text).transpose()?,
                        count: uint(row.get("count")?)?,
                    })
                })?,
                active: uint(active)?,
                selected: uint(selected)?,
                fire_mode: uint(fire_mode)?,
                shown: flag(shown)?,
                rounds: uint(rounds)?,
            },
            aim: Aim {
                shown: flag(crosshair)?,
                spread: number(size)?,
            },
        })
    }
}
