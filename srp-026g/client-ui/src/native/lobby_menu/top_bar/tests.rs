//! The bar among the parts it reads, all told the game's calls and the
//! server's rows. Read from `StatusPanel.as`, `TopMenu.as`, `LobbyMenu.as` and
//! what `RoomsWindow.as` does to them.
use super::super::account::Account;
use super::super::action::Action as LobbyAction;
use super::super::clan::message::Message as Clan;
use super::super::dialogs::message::Message as Dialogs;
use super::super::ids::Silver;
use super::super::kits::message::Message as Kits;
use super::super::matchmaking::event::{Action as Asked, Event as Search};
use super::super::matchmaking::state::{Around as AroundSearch, Matchmaking};
use super::super::message::{Message, tests::answer};
use super::super::rooms::barred::{Loadouts, Reason};
use super::super::rooms::event::{
    Action as OfRooms, Event as RoomsEvent, Input as ToRooms, Lobby as RoomsTold,
};
use super::super::rooms::state::Rooms;
use super::super::shell::action::Action as Shell;
use super::super::shell::message::{Message as Frame, Subsystem};
use super::super::squad::message::Lead;
use super::super::squad::state::{Squad, tests::squad};
use super::action::Action as Call;
use super::event::*;
use super::message::{Maintenance, Message as Own, Notice as Line, PlayLabel};
use super::state::*;
use crate::Value;
use std::num::NonZeroU32;
use std::time::Duration;

/// The screen in small: it hands each call and each action to its part.
pub struct Lobby {
    pub rooms: Rooms,
    squad: Squad,
    account: Account,
    pub search: Matchmaking,
    pub bar: TopBar,
    pub now: Duration,
    /// What the bar and the search wanted done, since asked last.
    bar_did: Vec<Action>,
    search_did: Vec<Asked>,
}

/// The rows of a room of the player's own, of a queue, and of neither.
const ROOM: [&str; 4] = [
    "S1;R;13;1;0;8;30;0;0;1;13;1;1;1;0;1;0",
    "P;0;1;1;1;0;0;0;me",
    "A;0",
    "L;0",
];
const QUEUE: [&str; 1] = ["S1;N;0;9;2"];
const OUTSIDE: [&str; 1] = ["S1;N;0;0;0"];

impl Lobby {
    fn new() -> Self {
        Self {
            rooms: Rooms::new(),
            squad: squad(None),
            account: Account::default(),
            search: Matchmaking::new(),
            bar: TopBar::new(),
            now: Duration::from_secs(100),
            bar_did: Vec::new(),
            search_did: Vec::new(),
        }
    }

    /// Signed in, with kits that can play.
    pub fn up() -> Self {
        let mut lobby = Self::new();
        lobby.enter();
        lobby.call("set_change_name_cost", &[5000u32.into()]);
        lobby.call("set_play_button_state", &[0u32.into()]);
        lobby.call("set_play_button_enabled", &[true.into()]);
        lobby.loadouts(0);
        lobby.did();
        lobby
    }

    /// 0x2A4240: the lobby's ordinary state.
    fn enter(&mut self) {
        for allowed in [false, true] {
            self.each_subsystem("set_sybsystem_enabled", allowed);
        }
    }

    fn each_subsystem(&mut self, call: &str, on: bool) {
        for subsystem in Subsystem::ALL {
            self.call(call, &[subsystem.name().into(), on.into()]);
        }
    }

    pub fn call(&mut self, name: &str, args: &[Value]) {
        self.told(Message::parse(name, args).unwrap());
    }

    pub fn answer(&mut self, offset: u32, rows: &[&str]) {
        self.told(answer(2_060_000_000 + offset, rows).unwrap());
    }

    pub fn loadouts(&mut self, blocks: u8) {
        let head = format!("P2;L;0;0;1;{blocks};12");
        self.told(answer(2_090_000_000, &[&head]).unwrap());
    }

    pub fn room(&mut self) {
        self.answer(1, &ROOM);
    }

    pub fn squad(&mut self, lead: Option<Lead>) {
        self.squad = squad(lead);
        self.tell_rooms(RoomsEvent::Lobby(RoomsTold::Squad(self.squad.in_rooms())));
        self.tell_search(Search::Company);
    }

    fn told(&mut self, message: Message) {
        self.account.told(&message);
        match message {
            Message::TopBar(message) => {
                if let Own::PlayEnabled(on) = message {
                    self.tell_rooms(RoomsEvent::Lobby(RoomsTold::Play(on)));
                }
                self.tell_bar(Event::Told(message));
            }
            Message::Shell(Frame::Allow { subsystem, allowed }) => {
                self.tell_bar(Event::Allow { subsystem, allowed });
            }
            Message::Shell(Frame::Close(subsystem)) => self.tell_bar(Event::Close(subsystem)),
            Message::Dialogs(Dialogs::NameCost(cost)) => self.tell_bar(Event::NameCost(cost)),
            Message::Matchmaking(message) => self.tell_search(Search::Told(message)),
            Message::Clan(Clan::TeamJoined) => self.tell_search(Search::TeamJoined),
            Message::Clan(_) => self.tell_search(Search::Company),
            Message::Kits(Kits::Loadouts(list)) => {
                self.tell_rooms(RoomsEvent::Lobby(RoomsTold::Loadouts(Loadouts::of(&list))));
            }
            Message::Rooms(answer) => self.tell_rooms(RoomsEvent::Answer(answer)),
            other => panic!("{other:?}"),
        }
    }

    fn around(&self) -> Around<'_> {
        Around {
            rooms: &self.rooms,
            search: &self.search,
            now: self.now,
        }
    }

    pub fn around_search(&self) -> AroundSearch<'_> {
        AroundSearch {
            rooms: &self.rooms,
            squad: &self.squad,
            account: &self.account,
            now: self.now,
        }
    }

    fn tell_rooms(&mut self, event: RoomsEvent) {
        let opened = self.rooms.apply(event, self.now);
        if opened.contains(&OfRooms::Opened) {
            self.tell_bar(Event::RoomsOpened);
        }
    }

    fn tell_bar(&mut self, event: Event) {
        let around = Around {
            rooms: &self.rooms,
            search: &self.search,
            now: self.now,
        };
        for action in self.bar.apply(event, around) {
            self.bar_did.push(action.clone());
            if let Action::Rooms(input) = action {
                self.tell_rooms(RoomsEvent::Input(input));
            }
        }
    }

    pub fn tell_search(&mut self, event: Search) {
        let around = AroundSearch {
            rooms: &self.rooms,
            squad: &self.squad,
            account: &self.account,
            now: self.now,
        };
        for action in self.search.apply(event, around) {
            self.search_did.push(action.clone());
            match action {
                Asked::Rooms(input) => self.tell_rooms(RoomsEvent::Input(input)),
                Asked::Found => self.tell_bar(Event::MatchFound),
                _ => {}
            }
        }
    }

    pub fn did(&mut self) -> (Vec<Action>, Vec<Asked>) {
        (
            std::mem::take(&mut self.bar_did),
            std::mem::take(&mut self.search_did),
        )
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.tell_bar(Event::Input(input));
        self.did().0
    }

    fn press(&mut self, tab: Tab) -> Vec<Action> {
        self.input(Input::Tab(tab))
    }

    fn play(&self) -> Play {
        self.bar.play(self.around())
    }

    fn chosen(&self) -> Option<Tab> {
        self.bar.chosen(&self.rooms)
    }

    fn unlocked(&self) -> [bool; 7] {
        Tab::ALL.map(|tab| self.bar.allows(tab, &self.search))
    }
}

const SHOP: Tab = Tab::Window(Window::Shop);
const CLAN: Tab = Tab::Window(Window::Clan);

fn opened(window: Window) -> [Action; 2] {
    let told = Shell::Opened(window.subsystem());
    [Action::Open(window), Action::Call(LobbyAction::Shell(told))]
}

fn play_pressed() -> [Action; 1] {
    [Action::Rooms(ToRooms::Play)]
}

#[test]
fn nothing_can_be_pressed_before_the_lobby_is_entered() {
    let mut lobby = Lobby::new();
    // 0x2A4350, where the lobby starts.
    lobby.each_subsystem("set_sybsystem_enabled", false);
    lobby.each_subsystem("set_sybsystem_active", false);
    lobby.call("set_play_button_enabled", &[true.into()]);
    assert_eq!(lobby.unlocked(), [false; 7]);
    assert_eq!(lobby.press(SHOP), []);
    assert_eq!(lobby.input(Input::ChangeName), []);
    assert_eq!(lobby.play(), Play::Grey(PlayLabel::Play, Why::Unknown));
    lobby.loadouts(0);
    assert_eq!(lobby.play(), Play::Grey(PlayLabel::Play, Why::Game));
    assert_eq!(lobby.input(Input::Play), []);
    lobby.enter();
    assert_eq!(lobby.unlocked(), [true; 7]);
    assert_eq!(lobby.play(), Play::Go(PlayLabel::Play));
    assert_eq!(lobby.input(Input::Play), play_pressed());
}

#[test]
fn play_is_the_way_in_or_the_way_out() {
    let mut lobby = Lobby::up();
    // Lit, pressed, and grey until the answer: the rooms.
    assert_eq!(lobby.press(SHOP), opened(Window::Shop));
    let pressed = lobby.input(Input::Play);
    assert_eq!(
        pressed,
        [&play_pressed()[..], &[Action::Close(Window::Shop)]].concat()
    );
    assert_eq!(lobby.play(), Play::Grey(PlayLabel::Play, Why::Asked));
    assert_eq!(lobby.input(Input::Play), []);

    lobby.room();
    assert_eq!(lobby.play(), Play::LeaveRoom { asked: false });
    // Neither a kit nor the game's word nor its lock keeps a member in.
    lobby.loadouts(8);
    lobby.call("set_play_button_enabled", &[false.into()]);
    lobby.each_subsystem("set_sybsystem_enabled", false);
    assert_eq!(lobby.input(Input::Play), play_pressed());
    assert_eq!(lobby.play(), Play::LeaveRoom { asked: true });
    lobby.answer(1, &QUEUE);
    assert_eq!(lobby.play(), Play::LeaveQueue { asked: false });
    assert_eq!(lobby.input(Input::Play), play_pressed());
    assert_eq!(lobby.play(), Play::LeaveQueue { asked: true });
    // Out of it, what keeps it grey counts again.
    lobby.answer(1, &OUTSIDE);
    let ammunition = Why::Reasons(vec![Reason::Ammunition]);
    assert_eq!(lobby.play(), Play::Grey(PlayLabel::Play, ammunition));
}

#[test]
fn a_grey_play_says_why() {
    let mut lobby = Lobby::up();
    let grey = |word, why| Play::Grey(word, why);
    lobby.call("set_play_button_enabled", &[false.into()]);
    assert_eq!(lobby.play(), grey(PlayLabel::Play, Why::Game));
    // The clan team's words. A search has `Leave`.
    for (code, word) in [
        (1u32, PlayLabel::Leave),
        (2, PlayLabel::Ready),
        (3, PlayLabel::NotReady),
    ] {
        lobby.call("set_play_button_state", &[code.into()]);
        assert_eq!(lobby.play(), grey(word, Why::Game));
    }
    // What the loadouts say is said first.
    lobby.loadouts(1 + 32);
    let mut reasons = vec![Reason::Locked, Reason::Maintenance { minutes: 12 }];
    assert_eq!(
        lobby.play(),
        grey(PlayLabel::NotReady, Why::Reasons(reasons.clone()))
    );
    // A soldier's Play has no word of the game's.
    lobby.squad(Some(Lead::Anothers));
    reasons.insert(0, Reason::NotSquadLeader);
    assert_eq!(lobby.play(), Play::InSquad(reasons));
    lobby.call("set_play_button_enabled", &[true.into()]);
    lobby.loadouts(0);
    assert_eq!(lobby.play(), Play::InSquad(vec![Reason::NotSquadLeader]));
    assert_eq!(lobby.input(Input::Play), []);
    lobby.squad(Some(Lead::Mine));
    assert_eq!(lobby.play(), Play::Go(PlayLabel::NotReady));
}

#[test]
fn enter_plays_only_from_the_lobby_itself() {
    let mut lobby = Lobby::up();
    lobby.press(CLAN);
    assert_eq!(lobby.input(Input::PlayKey), []);
    lobby.press(CLAN);
    lobby.press(Tab::Rooms);
    assert_eq!(lobby.input(Input::PlayKey), []);
    lobby.press(Tab::Rooms);
    lobby.call("set_play_button_state", &[2u32.into()]);
    assert_eq!(lobby.input(Input::PlayKey), []);
    lobby.call("set_play_button_state", &[0u32.into()]);
    assert_eq!(lobby.input(Input::PlayKey), play_pressed());
    // It would leave the room.
    lobby.room();
    lobby.press(Tab::Rooms);
    assert_eq!(lobby.chosen(), None);
    assert_eq!(lobby.input(Input::PlayKey), []);
}

#[test]
fn one_window_is_open_at_a_time() {
    let mut lobby = Lobby::up();
    assert_eq!(lobby.chosen(), None);
    assert_eq!(lobby.press(SHOP), opened(Window::Shop));
    assert_eq!(lobby.chosen(), Some(SHOP));
    let inventory = lobby.press(Tab::Window(Window::Inventory));
    let expected = [
        &[Action::Close(Window::Shop)][..],
        &opened(Window::Inventory),
    ];
    assert_eq!(inventory, expected.concat());

    // To the rooms and back.
    let rooms = lobby.press(Tab::Rooms);
    let close = Action::Close(Window::Inventory);
    assert_eq!(rooms, [close, Action::Rooms(ToRooms::Open)]);
    assert_eq!(lobby.chosen(), Some(Tab::Rooms));
    let shop = lobby.press(SHOP);
    let hide = Action::Rooms(ToRooms::Hide);
    assert_eq!(shop, [&[hide.clone()][..], &opened(Window::Shop)].concat());
    assert_eq!(lobby.chosen(), Some(SHOP));

    // Each way to close one.
    assert_eq!(lobby.press(SHOP), [Action::Close(Window::Shop)]);
    assert_eq!(lobby.chosen(), None);
    lobby.press(SHOP);
    let cross = lobby.input(Input::CloseWindow);
    assert_eq!(cross, [Action::Close(Window::Shop)]);
    assert_eq!(lobby.input(Input::CloseWindow), []);
    lobby.press(Tab::Rooms);
    assert_eq!(lobby.press(Tab::Rooms), std::slice::from_ref(&hide));
    assert_eq!(lobby.chosen(), None);

    // A room new to the player shows itself, over what is open.
    lobby.press(CLAN);
    lobby.room();
    assert_eq!(lobby.did().0, [Action::Close(Window::Clan)]);
    assert_eq!(lobby.chosen(), Some(Tab::Rooms));
    lobby.each_subsystem("set_sybsystem_active", false);
    assert_eq!(lobby.did().0, [hide]);
    assert_eq!(lobby.chosen(), None);

    // Led there, a window that is open already stays.
    for expected in [&opened(Window::Shop)[..], &[]] {
        lobby.tell_bar(Event::Lead(Window::Shop));
        assert_eq!(lobby.did().0, expected);
    }
}

#[test]
fn a_found_match_locks_the_gear() {
    let mut lobby = Lobby::up();
    let found = |lobby: &mut Lobby| {
        lobby.call("show_match_making", &[true.into()]);
        lobby.call("set_mm_sync_state", &["Match found".into()]);
        lobby.did().0
    };
    lobby.press(SHOP);
    assert_eq!(found(&mut lobby), [Action::Close(Window::Shop)]);
    let locked = [false, false, false, true, true, true, true];
    assert_eq!(lobby.unlocked(), locked);
    assert_eq!(lobby.press(SHOP), []);
    lobby.tell_bar(Event::Lead(Window::Character));
    assert_eq!(lobby.did().0, []);
    lobby.call("show_match_making", &[false.into()]);
    assert_eq!(lobby.unlocked(), [true; 7]);

    lobby.press(CLAN);
    assert_eq!(found(&mut lobby), []);
    assert_eq!(lobby.chosen(), Some(CLAN));
}

#[test]
fn the_notices_stand_below_each_other() {
    let mut lobby = Lobby::up();
    let notices = |lobby: &Lobby| lobby.bar.notices().count();
    assert_eq!(notices(&lobby), 0);
    let two = |first: &str, second: &str| -> [Value; 2] { [first.into(), second.into()] };
    lobby.call("set_admin_text", &two("Attention", "Read the forum"));
    lobby.call("set_warning_text", &two("Server maintenance", "12m"));
    lobby.call("show_video_tutorial_link", &[true.into()]);
    lobby.call("srp_offline", &[]);
    let maintenance = Maintenance {
        text: "Server maintenance".to_owned(),
        left: "12m".to_owned(),
    };
    let administrators = Line {
        label: "Attention".to_owned(),
        text: "Read the forum".to_owned(),
    };
    assert_eq!(
        lobby.bar.notices().collect::<Vec<_>>(),
        [
            Notice::Offline,
            Notice::ReplayLink,
            Notice::Maintenance(&maintenance),
            Notice::Administrators(&administrators),
        ]
    );
    let hidden = lobby.input(Input::HideReplayLink);
    let hide = LobbyAction::TopBar(Call::HideReplayLink);
    assert_eq!(hidden, [Action::Call(hide)]);
    assert_eq!(notices(&lobby), 3);
    lobby.call("set_warning_text", &two("", ""));
    lobby.call("set_admin_text", &two("", "Read the forum"));
    // For good.
    assert_eq!(lobby.bar.notices().collect::<Vec<_>>(), [Notice::Offline]);
}

#[test]
fn what_leaves_the_lobby_is_asked_first() {
    let mut lobby = Lobby::up();
    for (question, call) in [
        (Question::Exit, Call::Quit),
        (Question::KnowledgeBase, Call::KnowledgeBase),
        (Question::ReplayLink, Call::OpenReplayLink),
    ] {
        let asked = lobby.input(Input::Ask(question));
        assert_eq!(asked, [Action::Ask(question)]);
        let done = lobby.input(Input::Confirmed(question));
        assert_eq!(done, [Action::Call(LobbyAction::TopBar(call))]);
    }
    let settings = LobbyAction::TopBar(Call::Settings);
    assert_eq!(lobby.input(Input::Settings), [Action::Call(settings)]);
    let price = Action::ChangeName(Silver(5000));
    assert_eq!(lobby.input(Input::ChangeName), [price]);
}

#[test]
fn the_bar_keeps_what_only_it_shows() {
    let mut lobby = Lobby::up();
    lobby.call("set_players_online", &[312u32.into()]);
    lobby.call("set_games_online", &[9u32.into()]);
    lobby.call("set_disk_query", &[4u32.into()]);
    let none = "Unknown faction";
    lobby.call("set_active_faction", &[0u32.into(), none.into()]);
    let count = NonZeroU32::new;
    lobby.tell_bar(Event::NewGoods(count(3)));
    lobby.tell_bar(Event::Unanswered(true));
    let bar = &lobby.bar;
    assert_eq!((bar.players_online(), bar.games_online()), (312, 9));
    assert_eq!((bar.disk_queue(), bar.new_goods()), (count(4), count(3)));
    assert_eq!((bar.faction(), bar.waits_for_answer()), (none, true));
}
