//! The search for a match and the settings under Play, without their
//! picture.
//!
//! Rooms bring players into matches, so all that a player sees of a search
//! is `Panel::Text`, that the shooting range's match is found. The wait and
//! an unready squad are of a clan's team that waits for another one, and
//! Play does not start that any more (`native-ui/lobby-frame.md`, 3).
use super::super::account::Account;
use super::super::action::{Action as LobbyAction, Sound};
use super::super::ids::EquipmentLevel;
use super::super::rooms;
use super::super::rooms::barred::Reason;
use super::super::rooms::state::Rooms;
use super::super::squad::state::Squad;
use super::action::{Action as Call, Mode};
use super::event::{Action, Event, Input, Row};
use super::message::{Message, Status, Waiting};
use std::time::Duration;

/// What it reads of the lobby around it.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub rooms: &'a Rooms,
    pub squad: &'a Squad,
    pub account: &'a Account,
    /// The movie's clock.
    pub now: Duration,
}

impl Around<'_> {
    /// A clan's member in no squad may be in its team.
    fn has_clan_match(self) -> bool {
        self.account.in_clan() && self.squad.lead().is_none()
    }
}

/// How long the search goes on, and who else waits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Wait {
    /// The seconds told last, and when.
    told: u32,
    at: Duration,
    /// By equipment level, from the first.
    players: [u32; 3],
    /// The levels searched among, both of them in.
    among: Option<(EquipmentLevel, EquipmentLevel)>,
}

/// A column of the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Column {
    pub level: EquipmentLevel,
    pub players: u32,
    /// The search is among this level.
    pub lit: bool,
}

impl Wait {
    fn new(now: Duration) -> Self {
        Self {
            told: 0,
            at: now,
            players: [0; 3],
            among: None,
        }
    }

    pub fn seconds(&self, now: Duration) -> u32 {
        let since = now.saturating_sub(self.at).as_secs();
        self.told.saturating_add(since as u32)
    }

    pub fn columns(&self) -> [Column; 3] {
        use EquipmentLevel::{First, Second, Third};
        [First, Second, Third].map(|level| Column {
            level,
            players: self.players[place(level)],
            lit: self
                .among
                .is_some_and(|(from, to)| (from..=to).contains(&level)),
        })
    }

    /// The players a whole column stands for.
    pub fn whole_column(&self) -> u32 {
        const LEAST: u32 = 30;
        self.players.into_iter().fold(LEAST, u32::max)
    }
}

fn place(level: EquipmentLevel) -> usize {
    level as usize - 1
}

fn by_level(waiting: &[Waiting]) -> [u32; 3] {
    let mut players = [0; 3];
    for of_grade in waiting {
        players[place(of_grade.grade.equipment_level())] += of_grade.players;
    }
    players
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Search {
    None,
    Waits(Wait),
    /// The squad's mate is not ready.
    Blocked(String),
    /// The match is found, and its server not reached yet.
    Found(String),
}

/// What is in the middle of the bar during a search.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Panel<'a> {
    Wait(&'a Wait),
    /// In the game's words.
    Text(&'a str),
}

/// Why a row of the settings is grey. Its tip is the row's hint but where
/// said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Held {
    /// There are no such matches.
    NoSuchMatch,
    /// The game holds the whole of the settings.
    Settings,
    /// Only a clan's member in no squad has a choice.
    NoClanMatch,
    /// No room can be made, for these reasons, which are the tip. None before
    /// the loadouts are told.
    NoRoom(Vec<Reason>),
    /// The server plays no matches with bots now: `st_srp_pvb_off`.
    NoBots,
}

pub(crate) struct Matchmaking {
    search: Search,
    /// The game lets the settings be changed.
    allowed: bool,
    /// The settings are open.
    open: bool,
    mode: Mode,
}

impl Matchmaking {
    pub fn new() -> Self {
        Self {
            search: Search::None,
            allowed: true,
            open: false,
            mode: Mode::Players,
        }
    }

    /// The new state, and what is to be done then, in order.
    pub fn apply(&mut self, event: Event, around: Around<'_>) -> Vec<Action> {
        match event {
            Event::Told(message) => self.told(message, around.now),
            Event::Company if around.has_clan_match() => Vec::new(),
            Event::Company | Event::TeamLeft => self.leave_team(),
            Event::TeamJoined => match self.mode {
                Mode::Players => {
                    self.mode = Mode::ClanMatch;
                    vec![Action::OpenTeam]
                }
                Mode::ClanMatch => Vec::new(),
            },
            Event::Input(input) => self.used(input, around),
        }
    }

    fn told(&mut self, message: Message, now: Duration) -> Vec<Action> {
        match message {
            Message::SettingsAllowed(allowed) => self.allowed = allowed,
            Message::Searching(false) => self.search = Search::None,
            // The game says it again with every word on a search that waits.
            Message::Searching(true) => {
                if !matches!(self.search, Search::Waits(_)) {
                    self.search = Search::Waits(Wait::new(now));
                }
            }
            Message::Clock(seconds) => {
                if let Some(wait) = self.wait() {
                    wait.told = seconds;
                    wait.at = now;
                }
            }
            Message::Waiting(waiting) => {
                if let Some(wait) = self.wait() {
                    wait.players = by_level(&waiting);
                }
            }
            Message::Range { from, to } => {
                if let Some(wait) = self.wait() {
                    wait.among = Some((from.equipment_level(), to.equipment_level()));
                }
            }
            Message::Status(Status::Blocked(text)) => self.search = Search::Blocked(text),
            Message::Status(Status::Found(text)) => {
                self.search = Search::Found(text);
                let sound = LobbyAction::Sound(Sound::MatchFound);
                return vec![Action::Call(sound), Action::Found];
            }
        }
        Vec::new()
    }

    /// The game tells of a wait only after it said that one is on.
    fn wait(&mut self) -> Option<&mut Wait> {
        match &mut self.search {
            Search::Waits(wait) => Some(wait),
            Search::None | Search::Blocked(_) | Search::Found(_) => None,
        }
    }

    fn leave_team(&mut self) -> Vec<Action> {
        match self.mode {
            Mode::Players => Vec::new(),
            Mode::ClanMatch => {
                self.mode = Mode::Players;
                vec![Action::CloseTeam]
            }
        }
    }

    fn used(&mut self, input: Input, around: Around<'_>) -> Vec<Action> {
        let choose = |mode| Action::Call(LobbyAction::Matchmaking(Call::Choose(mode)));
        match input {
            Input::Arrow => {
                self.open = !self.open;
                Vec::new()
            }
            Input::Dismiss => {
                self.open = false;
                Vec::new()
            }
            Input::Row(row) if self.held(row, around).is_some() => Vec::new(),
            Input::Row(row) => {
                self.open = false;
                match (row, self.mode) {
                    (Row::Bots, _) => vec![Action::Rooms(rooms::event::Input::NewWithBots)],
                    (_, Mode::ClanMatch) => vec![Action::AskToLeaveTeam],
                    // Either of the two boxes turns both.
                    (_, Mode::Players) => {
                        self.mode = Mode::ClanMatch;
                        vec![Action::OpenTeam, choose(Mode::ClanMatch)]
                    }
                }
            }
            Input::LeaveTeam => {
                let mut out = self.leave_team();
                if !out.is_empty() {
                    out.push(choose(Mode::Players));
                }
                out
            }
        }
    }

    // What is shown.

    /// `None` with no search, and to a room's member, whom the server sends
    /// to its room's match.
    pub fn panel(&self, around: Around<'_>) -> Option<Panel<'_>> {
        let panel = match &self.search {
            Search::None => return None,
            Search::Waits(wait) => Panel::Wait(wait),
            Search::Blocked(text) | Search::Found(text) => Panel::Text(text),
        };
        (!around.rooms.hides_search(around.now)).then_some(panel)
    }

    /// The match is found: nothing of the gear may change any more.
    pub fn is_found(&self) -> bool {
        matches!(self.search, Search::Found(_))
    }

    /// In any of its states, shown or not.
    pub fn is_on(&self) -> bool {
        self.search != Search::None
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Which of `Row::Players` and `Row::ClanMatch` is ticked. The arrow has
    /// its title.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// `None` for a row that can be pressed.
    pub fn held(&self, row: Row, around: Around<'_>) -> Option<Held> {
        match row {
            Row::Pve | Row::Training => Some(Held::NoSuchMatch),
            Row::Bots if !around.rooms.may_make() => Some(Held::NoRoom(around.rooms.reasons())),
            Row::Bots if around.rooms.has_no_bots() => Some(Held::NoBots),
            Row::Players | Row::ClanMatch if !around.has_clan_match() => Some(Held::NoClanMatch),
            Row::Bots | Row::Players | Row::ClanMatch => (!self.allowed).then_some(Held::Settings),
        }
    }
}
