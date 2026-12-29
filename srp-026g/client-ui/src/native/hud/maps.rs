//! The corner map and the map of the Tab list: one map, twice. Not
//! written: HC6.
#![forbid(unsafe_code)]
use super::ids::{Place, Team};
use super::read::{Row, exactly, flag, list, number, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// Where the corner map is, a setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Corner {
    Top,
    Bottom,
    Hidden,
}

/// Somewhere on the map's ground, in metres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Spot {
    pub x: f64,
    pub y: f64,
}

/// The player whose view it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Own {
    pub at: Spot,
    /// Radians. The marks of hits turn with it too.
    pub turn: f64,
    pub team: Option<Team>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Player {
    pub place: Place,
    pub team: Option<Team>,
    pub at: Spot,
    pub turn: f64,
    pub own: bool,
    pub carrying: bool,
    pub squad: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mark {
    Base,
    /// The own base while the player carries what belongs there.
    BaseHighlighted,
    EnemyBase,
    Artefact,
    BatterySpawn,
    Resupply,
}

impl Mark {
    fn parse(value: &Value) -> Reply<Self> {
        match text(value)?.as_str() {
            "base" => Ok(Self::Base),
            "base_highlighted" => Ok(Self::BaseHighlighted),
            "base_enemy" => Ok(Self::EnemyBase),
            "artifact" => Ok(Self::Artefact),
            "battery_spawn" => Ok(Self::BatterySpawn),
            "resupply" => Ok(Self::Resupply),
            _ => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Object {
    pub id: u32,
    pub mark: Mark,
    pub at: Spot,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    Corner(Corner),
    /// A match's map by its project's name.
    Map(String),
    /// Whether the corner map turns with the player.
    Turns(bool),
    Own(Own),
    /// All the players to show. Who is not listed goes.
    Players(Vec<Player>),
    Objects(Vec<Object>),
    /// Alt held or let go: names on the Tab map.
    Alt(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_minimap_position" => {
                let [corner] = exactly(args)?;
                Ok(Self::Corner(match uint(corner)? {
                    0 => Corner::Top,
                    2 => Corner::Hidden,
                    // The setting is a number in the player's file.
                    _ => Corner::Bottom,
                }))
            }
            "set_minimap_props" => {
                let [row] = exactly(args)?;
                text(Row::of(row)?.get("map")?).map(Self::Map)
            }
            "set_rotable" => {
                let [turns] = exactly(args)?;
                flag(turns).map(Self::Turns)
            }
            "update_local_player" => {
                let [x, y, turn, team] = exactly(args)?;
                Ok(Self::Own(Own {
                    at: Spot {
                        x: number(x)?,
                        y: number(y)?,
                    },
                    turn: number(turn)?,
                    team: Team::parse(team)?,
                }))
            }
            "update_players" => {
                let [players] = exactly(args)?;
                list(players, |row| {
                    let row = Row::of(row)?;
                    Ok(Player {
                        place: Place::parse(row.get("player_id")?)?,
                        team: Team::parse(row.get("team")?)?,
                        at: Spot {
                            x: number(row.get("player_pos_x")?)?,
                            y: number(row.get("player_pos_y")?)?,
                        },
                        turn: number(row.get("player_rotation_in_rad")?)?,
                        own: flag(row.get("is_local_player")?)?,
                        carrying: flag(row.get("is_carrying_item")?)?,
                        squad: flag(row.get("is_squad_player")?)?,
                    })
                })
                .map(Self::Players)
            }
            "update_objects" => {
                let [objects] = exactly(args)?;
                list(objects, |row| {
                    let row = Row::of(row)?;
                    Ok(Object {
                        id: uint(row.get("id")?)?,
                        mark: Mark::parse(row.get("type")?)?,
                        at: Spot {
                            x: number(row.get("pos_x")?)?,
                            y: number(row.get("pos_y")?)?,
                        },
                    })
                })
                .map(Self::Objects)
            }
            "show_map_names" => {
                let [held] = exactly(args)?;
                flag(held).map(Self::Alt)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
