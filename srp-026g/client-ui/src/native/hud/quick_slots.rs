//! The quick slots. Not written: HC5.
#![forbid(unsafe_code)]
use super::ids::{Cell, Icon};
use super::read::{Row, bit, exactly, flag, text, uint};
use crate::Value;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// What the game's inventory has in a cell.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Item {
    pub icon: Icon,
    pub count: u32,
    /// Per cent of the cooldown left.
    pub cooldown: u32,
    pub timer: Duration,
    pub artefact: bool,
    /// The key's name in the player's language, when it has one.
    pub key: Option<String>,
}

/// What a cell's item does now, from our patches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Activity {
    Idle,
    /// A drug taken, not working yet.
    Waiting {
        left: Duration,
        whole: Duration,
    },
    Active {
        left: Duration,
        whole: Duration,
    },
    /// A bullet stopped it.
    Interrupted,
    /// Oxygen Rush runs on the tank.
    Boosted,
    /// A combat artefact's copy, which each use wears.
    Worn {
        copy: u32,
        uses: u32,
        /// Its power in millionths of a fresh copy's. It can be above one.
        power: u32,
        /// The Artifact-master's keep more of it a use.
        master: bool,
    },
    /// An artefact another one switches off.
    Disabled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Show(bool),
    /// `None` empties the cell.
    Fill(Cell, Option<Item>),
    Activity(Cell, Activity),
}

fn item(row: Row<'_>) -> Reply<Item> {
    let field = |name| uint(row.get(name)?);
    Ok(Item {
        icon: Icon {
            row: field("icon_row")?,
            column: field("icon_column")?,
        },
        count: field("count")?,
        cooldown: field("cooldown")?,
        timer: Duration::from_secs(field("timer")?.into()),
        artefact: bit(row.get("is_artefact")?)?,
        key: row.find("hotkey").map(text).transpose()?,
    })
}

fn activity(phase: &Value, left: &Value, whole: &Value, power: &[Value]) -> Reply<Activity> {
    let ms = |value| Ok(Duration::from_millis(uint(value)?.into()));
    Ok(match (uint(phase)?, power) {
        (0, []) => Activity::Idle,
        (1, []) => Activity::Waiting {
            left: ms(left)?,
            whole: ms(whole)?,
        },
        (2, []) => Activity::Active {
            left: ms(left)?,
            whole: ms(whole)?,
        },
        (3, []) => Activity::Interrupted,
        (4, []) => Activity::Boosted,
        (phase @ (5 | 6), [power]) => Activity::Worn {
            copy: uint(whole)?,
            uses: uint(left)?,
            power: uint(power)?,
            master: phase == 6,
        },
        (7, []) => Activity::Disabled,
        _ => return Err(Fault::Argument),
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "show_slots" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            "fill_slot" => {
                let [row] = exactly(args)?;
                let row = Row::of(row)?;
                let cell = Cell::parse(row.get("slot_id")?)?;
                let item = item(row)?;
                Ok(Self::Fill(cell, flag(row.get("enabled")?)?.then_some(item)))
            }
            "set_quick_slot_activity" => {
                let [cell, phase, left, whole, power @ ..] = args else {
                    return Err(Fault::Argument);
                };
                Ok(Self::Activity(
                    Cell::parse(cell)?,
                    activity(phase, left, whole, power)?,
                ))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
