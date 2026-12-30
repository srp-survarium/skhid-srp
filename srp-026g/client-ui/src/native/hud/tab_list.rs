//! The Tab list: the two teams' players, each a row with their name,
//! squad's letter and score. The map between them is `maps.rs`'s. What
//! the pointer does on a row is HC8, and what the modes make of the list HM6.
#![forbid(unsafe_code)]

mod column;
mod name;
mod roster;

use super::frame::{Frame, Options, Slot};
use super::ids::{Place, Side};
use super::modes::Modes;
use super::read::{Row as Fields, byte, exactly, flag, int, list, text, uint};
use crate::Value;
use crate::ui::{Clip, Item, Label, Scene};
use column::Column;
use roster::{Event, Roster, Shows};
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

/// The first in a team has the highest, by these fields in turn.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(super) struct Score {
    /// The game calls them a rank. They can fall below 0.
    pub points: i32,
    pub kills: i32,
    pub deaths: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Scores {
    pub place: Place,
    pub score: Score,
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
        Ok(Self {
            teams: part("players")?,
            map: part("minimap")?,
        })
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
                    score: Score {
                        points: int(row.get("rank")?)?,
                        kills: int(row.get("kills")?)?,
                        deaths: uint(row.get("deaths")?)?,
                    },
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

pub(super) struct TabList {
    roster: Roster,
    /// What the player's setting asks for. A mode can take the scores away.
    setting: Shows,
    /// The teams' names, as the game wrote them last. HM6 puts something
    /// else over the columns, or nothing.
    titles: [Label; 2],
    /// What each number is, over both columns.
    icons: Vec<Item>,
    columns: [Column; 2],
}

impl TabList {
    /// `teams` is in the art of what Tab shows.
    pub fn new(scene: &Scene<'_>, teams: Clip) -> Reply<Self> {
        let title = |name| scene.label(teams, name).ok_or(Fault::Artwork);
        let list = |name| scene.clip(teams, name).ok_or(Fault::Artwork);
        let titles = [title("team1")?, title("team2")?];
        let lists = [list("team1list")?, list("team2list")?];
        let named: [Item; 4] = [
            titles[0].into(),
            titles[1].into(),
            lists[0].into(),
            lists[1].into(),
        ];
        let mut icons = scene.pieces(teams);
        icons.retain(|piece| !named.contains(piece));
        Ok(Self {
            roster: Roster::new(),
            setting: Shows::Scores,
            titles,
            icons,
            columns: [Column::new(scene, lists[0])?, Column::new(scene, lists[1])?],
        })
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::TeamName(side, name) => scene.set_text(self.titles[side as usize], &name),
            Message::EnemyColour(rgb) => {
                scene.set_text_color(self.titles[Side::Enemy as usize], rgb)
            }
            Message::Players(players) => self.step(scene, Event::Players(players)),
            Message::Scores(scores) => self.step(scene, Event::Scores(scores)),
            Message::Online { name, online } => self.step(scene, Event::Online { name, online }),
            Message::Show(_) => Ok(()),
        }
    }

    pub fn own_name(&mut self, scene: &Scene<'_>, name: String) -> Reply<()> {
        self.step(scene, Event::Own(name))
    }

    pub fn options(&mut self, scene: &Scene<'_>, options: Options, modes: &Modes) -> Reply<()> {
        self.setting = if options.scores_hidden {
            Shows::Names
        } else {
            Shows::Scores
        };
        self.mode(scene, modes)
    }

    /// The mode changed what the list shows of it.
    pub fn mode(&mut self, scene: &Scene<'_>, modes: &Modes) -> Reply<()> {
        let shows = if modes.forced().names_only() {
            Shows::Names
        } else {
            self.setting
        };
        self.step(scene, Event::Shows(shows))
    }

    fn step(&mut self, scene: &Scene<'_>, event: Event) -> Reply<()> {
        if !self.roster.step(event) {
            return Ok(());
        }
        let shows = self.roster.shows;
        for &icon in &self.icons {
            scene.show(icon, shows == Shows::Scores)?;
        }
        for side in [Side::Ally, Side::Enemy] {
            let rows = self.roster.column(side);
            self.columns[side as usize].draw(scene, rows, shows)?;
        }
        Ok(())
    }
}
