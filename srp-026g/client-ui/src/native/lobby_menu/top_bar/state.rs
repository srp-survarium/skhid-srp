//! The bar on top without its picture: Play, the tabs and the window they
//! keep, the counts, and the notices.
//!
//! What it shows of the player is the lobby's shared data (`Account`,
//! `Factions`), but for the silver, which is the server's with what is bought
//! and not answered yet, as the kits' part has it. The Rooms tab's word and
//! colour are `Rooms::tab` and `Rooms::is_marked`.
use super::super::action::Action as LobbyAction;
use super::super::ids::Silver;
use super::super::matchmaking::state::Matchmaking;
use super::super::rooms::barred::Reason;
use super::super::rooms::event::Input as ToRooms;
use super::super::rooms::state::Rooms;
use super::super::rooms::state::shown::{Light, PlayWord};
use super::super::shell::action::Action as ShellCall;
use super::super::shell::message::Subsystem;
use super::action::Action as Call;
use super::event::{Action, Event, Input, Question, Tab, Window};
use super::message::{Maintenance, Message, Notice as Line, PlayLabel};
use std::num::NonZeroU32;
use std::time::Duration;

/// What it reads of the lobby around it.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub rooms: &'a Rooms,
    pub search: &'a Matchmaking,
    /// The movie's clock.
    pub now: Duration,
}

/// What Play says, whether it can be pressed, and why not.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Play {
    /// Red, as the next: the way out. Grey while a press waits for its
    /// answer.
    LeaveRoom {
        asked: bool,
    },
    LeaveQueue {
        asked: bool,
    },
    /// Grey: the squad's leader plays for both.
    InSquad(Vec<Reason>),
    /// The game's own word, lit.
    Go(PlayLabel),
    Grey(PlayLabel, Why),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    /// A press waits for its answer.
    Asked,
    /// The loadouts are not told yet.
    Unknown,
    /// Of these the tip has a line each.
    Reasons(Vec<Reason>),
    /// The game keeps it off: a match is found, or the lobby is not entered.
    Game,
}

impl Play {
    pub fn is_lit(&self) -> bool {
        match self {
            Self::LeaveRoom { asked } | Self::LeaveQueue { asked } => !asked,
            Self::Go(_) => true,
            Self::InSquad(_) | Self::Grey(..) => false,
        }
    }
}

/// Under the bar, each below the one before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Notice<'a> {
    /// `st_srp_offline_badge` over `st_srp_offline_note`.
    Offline,
    /// `youtube_video_tutorial_button`, with a cross.
    ReplayLink,
    Maintenance(&'a Maintenance),
    Administrators(&'a Line),
}

#[derive(Debug)]
pub(crate) struct TopBar {
    word: PlayLabel,
    /// What the game has unlocked. Nothing is before it says so.
    allowed: Vec<Subsystem>,
    window: Option<Window>,
    new_goods: Option<NonZeroU32>,
    players: u32,
    games: u32,
    disk: Option<NonZeroU32>,
    faction: String,
    name_cost: Option<Silver>,
    unanswered: bool,
    offline: bool,
    replay_link: bool,
    maintenance: Option<Maintenance>,
    line: Option<Line>,
}

impl TopBar {
    pub fn new() -> Self {
        Self {
            word: PlayLabel::Play,
            allowed: Vec::new(),
            window: None,
            new_goods: None,
            players: 0,
            games: 0,
            disk: None,
            faction: String::new(),
            name_cost: None,
            unanswered: false,
            offline: false,
            replay_link: false,
            maintenance: None,
            line: None,
        }
    }

    /// The new state, and what is to be done then, in order.
    pub fn apply(&mut self, event: Event, around: Around<'_>) -> Vec<Action> {
        match event {
            Event::Told(message) => self.told(message),
            Event::Allow { subsystem, allowed } => {
                self.allowed.retain(|&known| known != subsystem);
                self.allowed.extend(allowed.then_some(subsystem));
            }
            // The game closes them all in one go, and does not know of the
            // rooms.
            Event::Close(Subsystem::Play | Subsystem::Friends) => {}
            Event::Close(_) => return self.close(around.rooms),
            Event::NameCost(cost) => self.name_cost = Some(cost),
            Event::Unanswered(unanswered) => self.unanswered = unanswered,
            Event::NewGoods(count) => self.new_goods = count,
            Event::RoomsOpened => return self.close_window(),
            Event::MatchFound => {
                if self.window.is_some_and(is_of_gear) {
                    return self.close_window();
                }
            }
            Event::Lead(to) => {
                let to = Tab::Window(to);
                if self.chosen(around.rooms) != Some(to) {
                    return self.pressed(to, around);
                }
            }
            Event::Input(input) => return self.used(input, around),
        }
        Vec::new()
    }

    fn told(&mut self, message: Message) {
        match message {
            Message::PlayersOnline(count) => self.players = count,
            Message::GamesOnline(count) => self.games = count,
            Message::Maintenance(maintenance) => self.maintenance = maintenance,
            Message::Notice(line) => self.line = line,
            Message::ReplayLink(shown) => self.replay_link = shown,
            Message::DiskQueue(count) => self.disk = count,
            // Which one it is `Factions` keeps.
            Message::Faction { name, .. } => self.faction = name,
            Message::Play(word) => self.word = word,
            // The rooms keep it, `Lobby::Play`.
            Message::PlayEnabled(_) => {}
            Message::Offline => self.offline = true,
        }
    }

    fn used(&mut self, input: Input, around: Around<'_>) -> Vec<Action> {
        let call = |call| Action::Call(LobbyAction::TopBar(call));
        let play = || Action::Rooms(ToRooms::Play);
        match input {
            Input::Play => Vec::from_iter(self.play(around).is_lit().then(play)),
            Input::PlayKey => {
                let is_free = self.chosen(around.rooms).is_none() && !around.rooms.is_marked();
                let plays = is_free && self.play(around) == Play::Go(PlayLabel::Play);
                Vec::from_iter(plays.then(play))
            }
            Input::Tab(tab) => self.pressed(tab, around),
            Input::CloseWindow => self.close_window(),
            // There is no name to change before the sign-in.
            Input::ChangeName => Vec::from_iter(self.name_cost.map(Action::ChangeName)),
            Input::Settings => vec![call(Call::Settings)],
            Input::Ask(question) => vec![Action::Ask(question)],
            Input::Confirmed(question) => vec![call(match question {
                Question::Exit => Call::Quit,
                Question::KnowledgeBase => Call::KnowledgeBase,
                Question::ReplayLink => Call::OpenReplayLink,
            })],
            Input::HideReplayLink => {
                self.replay_link = false;
                vec![call(Call::HideReplayLink)]
            }
        }
    }

    // The tabs.

    fn pressed(&mut self, tab: Tab, around: Around<'_>) -> Vec<Action> {
        if !self.allows(tab, around.search) {
            return Vec::new();
        }
        let is_chosen = self.chosen(around.rooms) == Some(tab);
        let mut out = self.close(around.rooms);
        match tab {
            _ if is_chosen => {}
            Tab::Rooms => out.push(Action::Rooms(ToRooms::Open)),
            Tab::Window(window) => {
                self.window = Some(window);
                let opened = LobbyAction::Shell(ShellCall::Opened(window.subsystem()));
                out.extend([Action::Open(window), Action::Call(opened)]);
            }
        }
        out
    }

    /// The rooms' window too.
    fn close(&mut self, rooms: &Rooms) -> Vec<Action> {
        let mut out = self.close_window();
        out.extend(rooms.is_shown().then_some(Action::Rooms(ToRooms::Hide)));
        out
    }

    fn close_window(&mut self) -> Vec<Action> {
        Vec::from_iter(self.window.take().map(Action::Close))
    }

    pub fn chosen(&self, rooms: &Rooms) -> Option<Tab> {
        if rooms.is_shown() {
            Some(Tab::Rooms)
        } else {
            self.window.map(Tab::Window)
        }
    }

    pub fn allows(&self, tab: Tab, search: &Matchmaking) -> bool {
        let (subsystem, is_held) = match tab {
            Tab::Window(window) => (window.subsystem(), search.is_found() && is_of_gear(window)),
            // The game has no word for the rooms: they go with the clan.
            Tab::Rooms => (Subsystem::Clan, false),
        };
        self.allowed.contains(&subsystem) && !is_held
    }

    /// On the shop's tab.
    pub fn new_goods(&self) -> Option<NonZeroU32> {
        self.new_goods
    }

    // Play.

    pub fn play(&self, around: Around<'_>) -> Play {
        let rooms = around.rooms;
        let (word, light) = rooms.play(around.now);
        let asked = rooms.asks_play(around.now);
        match (word, light) {
            (PlayWord::LeaveRoom, _) => Play::LeaveRoom { asked },
            (PlayWord::LeaveQueue, _) => Play::LeaveQueue { asked },
            (PlayWord::InSquad, _) => Play::InSquad(rooms.reasons()),
            (PlayWord::Play, Light::Lit) if self.allowed.contains(&Subsystem::Play) => {
                Play::Go(self.word)
            }
            (PlayWord::Play, Light::Lit | Light::Grey) => {
                Play::Grey(self.word, if asked { Why::Asked } else { Why::Game })
            }
            (PlayWord::Play, Light::Blocked) => {
                let reasons = rooms.reasons();
                let why = if reasons.is_empty() {
                    Why::Unknown
                } else {
                    Why::Reasons(reasons)
                };
                Play::Grey(self.word, why)
            }
        }
    }

    // The rest of what is shown.

    /// From the top. All that hold are shown.
    pub fn notices(&self) -> impl Iterator<Item = Notice<'_>> {
        let own = [
            self.offline.then_some(Notice::Offline),
            self.replay_link.then_some(Notice::ReplayLink),
        ];
        let told = [
            self.maintenance.as_ref().map(Notice::Maintenance),
            self.line.as_ref().map(Notice::Administrators),
        ];
        own.into_iter().chain(told).flatten()
    }

    pub fn players_online(&self) -> u32 {
        self.players
    }

    pub fn games_online(&self) -> u32 {
        self.games
    }

    /// The number beside the disk, without which it is hidden.
    pub fn disk_queue(&self) -> Option<NonZeroU32> {
        self.disk
    }

    /// The name of the player's faction, also the game's word for none.
    pub fn faction(&self) -> &str {
        &self.faction
    }

    /// The clock beside the silver, `st_srp_lobby_sync_pending`.
    pub fn waits_for_answer(&self) -> bool {
        self.unanswered
    }
}

/// Its window changes the gear, which a found match has taken.
fn is_of_gear(window: Window) -> bool {
    matches!(window, Window::Character | Window::Inventory | Window::Shop)
}
