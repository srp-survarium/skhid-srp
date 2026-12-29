//! The Tab list. Not written: HC7.
#![forbid(unsafe_code)]
use super::frame::{Frame, Slot};
use super::ids::{Place, Side};
use super::read::{Row as Fields, byte, exactly, flag, int, list, text, uint};
use crate::Value;
use crate::ui::{Clip, Scene};
use std::num::NonZeroU8;
use ui_model::{Fault, Reply};

/// A player as the match starts, or after one joined late: all scores are 0.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Player {
    pub place: Place,
    pub side: Side,
    /// With the clan's tag before it. The game names a player by this text
    /// when one comes or goes.
    pub name: String,
    pub squad: Option<NonZeroU8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Scores {
    pub place: Place,
    pub kills: i32,
    pub deaths: u32,
    /// The points, which the game calls a rank. They can fall below 0.
    pub points: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    TeamName(Side, String),
    EnemyColour(u32),
    Players(Vec<Player>),
    Scores(Scores),
    Online {
        name: String,
        online: bool,
    },
    /// Tab went down or up. The frame shows and hides the list.
    Show(bool),
}

/// The art of what Tab shows: the teams' rows and the map between them,
/// which is `maps.rs`'s.
pub(super) struct Art {
    pub teams: Clip,
    pub map: Clip,
}

impl Art {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let symbol = scene.symbol("SrvPlayerList")?;
        let art = scene.spawn(frame.slot(Slot::TabList), symbol, "art")?;
        let part = |name| scene.clip(art, name).ok_or(Fault::Artwork);
        let art = Self {
            teams: part("players")?,
            map: part("minimap")?,
        };
        // Hidden, it still counts in the box the slot hangs by.
        scene.show(art.teams, false)?;
        Ok(art)
    }
}

fn player(value: &Value) -> Reply<Player> {
    let row = Fields::of(value)?;
    Ok(Player {
        place: Place::parse(row.get("id")?)?,
        side: match uint(row.get("team")?)? {
            1 => Side::Ally,
            2 => Side::Enemy,
            _ => return Err(Fault::Argument),
        },
        name: text(row.get("name")?)?,
        // Its state beside it says only whether there is one.
        squad: NonZeroU8::new(byte(row.get("squad_id")?)?),
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "list_set_players" => {
                let [players] = exactly(args)?;
                list(players, player).map(Self::Players)
            }
            "list_update_player" => {
                let [row] = exactly(args)?;
                let row = Fields::of(row)?;
                Ok(Self::Scores(Scores {
                    place: Place::parse(row.get("id")?)?,
                    kills: int(row.get("kills")?)?,
                    deaths: uint(row.get("deaths")?)?,
                    points: int(row.get("rank")?)?,
                }))
            }
            "set_online_player" => {
                let [name, online] = exactly(args)?;
                Ok(Self::Online {
                    name: text(name)?,
                    online: flag(online)?,
                })
            }
            "show_player_list" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }

    /// The three fields the game writes into the old movie's text fields.
    pub fn parse_field(path: &str, value: &Value) -> Reply<Self> {
        match path {
            "player_list.players.team1.text" => {
                text(value).map(|name| Self::TeamName(Side::Ally, name))
            }
            "player_list.players.team2.text" => {
                text(value).map(|name| Self::TeamName(Side::Enemy, name))
            }
            "player_list.players.team2.textColor" => uint(value).map(Self::EnemyColour),
            _ => Err(Fault::Target),
        }
    }
}
