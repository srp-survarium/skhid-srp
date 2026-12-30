//! The match's chat. Not written: HC9.
#![forbid(unsafe_code)]
use super::read::{Row, exactly, flag, list, text, uint};
use crate::Value;
use crate::game::TabId;
use crate::native::chat::{Channel, Colour};
use ui_model::{Fault, Reply};

fn channel(value: &Value) -> Reply<Channel> {
    Channel::of(uint(value)?).ok_or(Fault::Argument)
}

fn colour(value: &Value) -> Reply<Colour> {
    Colour::named(&text(value)?).ok_or(Fault::Argument)
}

/// A conversation the player can type into.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Tab {
    pub id: TabId,
    pub name: String,
    pub icon: u32,
    pub sends_to: Channel,
    pub shows: Vec<Channel>,
    pub closable: bool,
    pub keeps_history: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Line {
    pub channel: Channel,
    /// The game's own news have none.
    pub name: Option<String>,
    pub clan: Option<String>,
    /// Without one the channel's.
    pub colour: Option<Colour>,
    pub text: String,
    /// A private line's conversation.
    pub tab: Option<TabId>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Channels(Vec<(Channel, Colour)>),
    AddTab(Tab),
    RemoveTab(TabId),
    Line(Line),
    /// The chat's key opened or closed the input.
    Focus(bool),
    NextTab,
    PreviousTab,
    /// Enter: the line typed goes to the game.
    Send,
    /// Asked for: the tab typed into.
    AskTab,
}

fn tab_id(value: &Value) -> Reply<TabId> {
    match value {
        Value::Number(id) => TabId::parse(*id).ok_or(Fault::Argument),
        _ => Err(Fault::Argument),
    }
}

fn tab(row: Row<'_>) -> Reply<Tab> {
    Ok(Tab {
        id: tab_id(row.get("id")?)?,
        name: text(row.get("name")?)?,
        icon: uint(row.get("icon")?)?,
        sends_to: channel(row.get("channel_to_send")?)?,
        shows: list(row.get("channels")?, channel)?,
        closable: flag(row.get("closable")?)?,
        keeps_history: flag(row.get("save_history")?)?,
    })
}

fn line(row: Row<'_>) -> Reply<Line> {
    let optional = |name| row.find(name).map(text).transpose();
    Ok(Line {
        channel: channel(row.get("type")?)?,
        name: optional("name")?,
        clan: optional("abbr")?,
        colour: row.find("color").map(colour).transpose()?,
        text: text(row.get("text")?)?,
        tab: row.find("tab_id").map(tab_id).transpose()?,
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_channels" => {
                let [channels] = exactly(args)?;
                let colours = list(channels, |row| {
                    let row = Row::of(row)?;
                    let colour = colour(row.get("color")?)?;
                    // The game's table starts with 0, which is no channel.
                    match uint(row.get("id")?)? {
                        0 => Ok(None),
                        _ => Ok(Some((channel(row.get("id")?)?, colour))),
                    }
                })?;
                Ok(Self::Channels(colours.into_iter().flatten().collect()))
            }
            "add_tab" => {
                let [row] = exactly(args)?;
                tab(Row::of(row)?).map(Self::AddTab)
            }
            "remove_tab" => {
                let [id] = exactly(args)?;
                tab_id(id).map(Self::RemoveTab)
            }
            "add_chat_message" => {
                let [row] = exactly(args)?;
                line(Row::of(row)?).map(Self::Line)
            }
            "focus_chat" => {
                let [open] = exactly(args)?;
                flag(open).map(Self::Focus)
            }
            "next_tab" => exactly(args).map(|[]| Self::NextTab),
            "previous_tab" => exactly(args).map(|[]| Self::PreviousTab),
            "finish_typing_message" => exactly(args).map(|[]| Self::Send),
            "active_tab_id" => exactly(args).map(|[]| Self::AskTab),
            _ => Err(Fault::UnknownMethod),
        }
    }
}
