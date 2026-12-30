//! The box that looks for a player to invite: a field, and under it those
//! it offers. It offers the friends, or for the clan's team the members,
//! and after a search whom the server found.
use super::super::clan::message::Member;
use super::super::clan::state::{Membership, Place};
use super::super::friends::message::{Friend, Player, Presence};
use super::super::friends::state::{Friends, Offline, Search};
use super::asked::{Ask, Asker};

/// Whose box it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Of {
    /// It alone has a switch for the friends who are offline.
    Squad(Offline),
    /// A field of the window: only its list opens and closes.
    Founding,
    Clan,
    Team,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum List {
    Closed,
    Open(Search),
}

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// What opens the box was pressed, or the founder's field has the keys.
    Open,
    /// The box's cross, Esc, a press elsewhere, or what opened it went.
    Close,
    /// The field holds this now.
    Text(String),
    /// Enter in the field, or the glass.
    Search,
    /// The cross in the field.
    Cancel,
    Offline(Offline),
    /// The row of this name was pressed.
    Pick(String),
    /// The founder's button beside the field.
    Invite,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    /// `asked::Action::Found` for this box.
    Found(Vec<Player>),
    Input(Input),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// For `asked::Searches`.
    Search(Ask),
    /// To the squad, the clan or its team, as the box is whose: an input of
    /// that part, which knows whether it still may.
    Invite(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Row<'a> {
    Friend(&'a Friend),
    Member(&'a Member),
    /// The server does not say where they are.
    Found(&'a Player),
}

impl Row<'_> {
    pub fn name(&self) -> &str {
        match self {
            Self::Friend(friend) => &friend.player.name,
            Self::Member(member) => &member.name,
            Self::Found(player) => &player.name,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Field {
    of: Of,
    text: String,
    list: List,
}

impl Field {
    fn new(of: Of) -> Self {
        Self {
            of,
            text: String::new(),
            list: List::Closed,
        }
    }

    pub fn squad() -> Self {
        Self::new(Of::Squad(Offline::Hidden))
    }

    pub fn founding() -> Self {
        Self::new(Of::Founding)
    }

    pub fn clan() -> Self {
        Self::new(Of::Clan)
    }

    pub fn team() -> Self {
        Self::new(Of::Team)
    }

    pub fn apply(&mut self, event: Event) -> Option<Action> {
        match event {
            Event::Found(players) => {
                match &mut self.list {
                    List::Open(search @ (Search::Asked | Search::Found(_))) => {
                        *search = Search::Found(players);
                    }
                    // The search was given up before its answer.
                    List::Open(Search::Narrows) | List::Closed => {}
                }
                None
            }
            Event::Input(input) => self.used(input),
        }
    }

    fn used(&mut self, input: Input) -> Option<Action> {
        match input {
            Input::Open => {
                if self.list == List::Closed {
                    self.list = List::Open(Search::Narrows);
                }
                None
            }
            Input::Close => {
                self.close();
                None
            }
            Input::Text(text) => {
                self.text = text;
                self.list = List::Open(Search::Narrows);
                None
            }
            Input::Search => {
                if self.text.chars().count() < 3 {
                    return None;
                }
                if !matches!(self.list, List::Open(Search::Found(_))) {
                    self.list = List::Open(Search::Asked);
                }
                Some(Action::Search(Ask {
                    by: self.asker(),
                    text: self.text.clone(),
                }))
            }
            Input::Cancel => {
                self.text.clear();
                self.list = List::Open(Search::Narrows);
                None
            }
            Input::Offline(offline) => {
                if let Of::Squad(shown) = &mut self.of {
                    *shown = offline;
                    self.list = List::Open(Search::Narrows);
                }
                None
            }
            Input::Pick(name) => {
                self.close();
                match self.of {
                    // The button beside the field invites them.
                    Of::Founding => {
                        self.text = name;
                        None
                    }
                    Of::Squad(_) | Of::Clan | Of::Team => Some(Action::Invite(name)),
                }
            }
            Input::Invite => match self.of {
                Of::Founding if !self.text.is_empty() => {
                    self.list = List::Closed;
                    Some(Action::Invite(std::mem::take(&mut self.text)))
                }
                Of::Founding | Of::Squad(_) | Of::Clan | Of::Team => None,
            },
        }
    }

    fn close(&mut self) {
        self.list = List::Closed;
        if self.of != Of::Founding {
            self.text.clear();
        }
    }

    pub fn asker(&self) -> Asker {
        match self.of {
            Of::Squad(_) => Asker::Squad,
            Of::Founding => Asker::Founding,
            Of::Clan => Asker::Clan,
            Of::Team => Asker::Team,
        }
    }

    /// What the list offers, none while it is closed.
    pub fn rows<'a>(&'a self, friends: &'a Friends, clan: &'a Membership) -> Vec<Row<'a>> {
        let List::Open(search) = &self.list else {
            return Vec::new();
        };
        if let Search::Found(players) = search {
            return players.iter().map(Row::Found).collect();
        }
        let hides = |friend: &Friend| {
            self.of == Of::Squad(Offline::Hidden) && friend.presence == Presence::Offline
        };
        let mut rows: Vec<_> = match (self.of, clan.place()) {
            (Of::Team, Place::In(clan)) => clan.roster.others().map(Row::Member).collect(),
            (Of::Team, _) => Vec::new(),
            (Of::Squad(_) | Of::Founding | Of::Clan, _) => {
                let friends = friends.all().iter();
                let shown = friends.filter(|friend| !hides(friend));
                shown.map(Row::Friend).collect()
            }
        };
        let text = self.text.to_lowercase();
        rows.retain(|row| row.name().to_lowercase().contains(&text));
        rows
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// `None` while the list is closed, and but for the founder's the whole
    /// box with it.
    pub fn search(&self) -> Option<&Search> {
        match &self.list {
            List::Closed => None,
            List::Open(search) => Some(search),
        }
    }

    /// The switch, `None` for a box without one.
    pub fn offline(&self) -> Option<Offline> {
        match self.of {
            Of::Squad(offline) => Some(offline),
            Of::Founding | Of::Clan | Of::Team => None,
        }
    }
}
