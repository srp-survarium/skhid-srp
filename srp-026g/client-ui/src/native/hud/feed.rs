//! The kill feed. Not written: HC10.
#![forbid(unsafe_code)]
use super::ids::Side;
use super::read::{Row, bit, exactly, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// Whose name it is, which gives its colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Whose {
    Own,
    Other(Side),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Name {
    /// With the clan's tag before it.
    pub name: String,
    pub whose: Whose,
}

/// How someone died. The mastery's icon the game sends is always none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Death {
    /// The weapon's own number of its icon, a battery's 200.
    pub weapon: u32,
    /// The cause's: none, a headshot, a fall and so on.
    pub cause: u32,
    pub through_wall: bool,
    pub ricochet: bool,
    pub pain: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Battery {
    Found,
    Lost,
    Brought,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Kill {
        killer: Name,
        victim: Name,
        death: Death,
    },
    Suicide {
        who: Name,
        death: Death,
    },
    Battery {
        who: Name,
        what: Battery,
    },
}

fn death(row: Row<'_>) -> Reply<Death> {
    Ok(Death {
        weapon: uint(row.get("object_icon")?)?,
        cause: uint(row.get("extra_icon")?)?,
        through_wall: bit(row.get("penetration_icon")?)?,
        ricochet: bit(row.get("ricochet_icon")?)?,
        pain: bit(row.get("pain_icon")?)?,
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "add_log_message" {
            return Err(Fault::UnknownMethod);
        }
        let [row] = exactly(args)?;
        let row = Row::of(row)?;
        let named = |name, team| {
            Ok(Name {
                name: text(row.get(name)?)?,
                whose: match uint(row.get(team)?)? {
                    0 => Whose::Other(Side::Ally),
                    1 => Whose::Other(Side::Enemy),
                    2 => Whose::Own,
                    _ => return Err(Fault::Argument),
                },
            })
        };
        let who = named("who_name", "who_team")?;
        let battery = |who, what| Ok(Self::Battery { who, what });
        match uint(row.get("action_id")?)? {
            1 => Ok(Self::Kill {
                killer: who,
                victim: named("victim_name", "victim_team")?,
                death: death(row)?,
            }),
            2 => Ok(Self::Suicide {
                who,
                death: death(row)?,
            }),
            3 => battery(who, Battery::Found),
            4 => battery(who, Battery::Lost),
            5 => battery(who, Battery::Brought),
            _ => Err(Fault::Argument),
        }
    }
}
