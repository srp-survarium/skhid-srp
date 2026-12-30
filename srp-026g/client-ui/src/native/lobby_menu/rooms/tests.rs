//! The window through whole sessions. The rows are the server's; what is
//! asked for then is what `RoomsWindow.as` and the panels' tests
//! (`lobby_rooms` and `room_pin_press` of tests/movies.rs) have.
use super::super::ids::{AccountId, Grade};
use super::super::message::{Message, tests::answer as routed};
use super::super::player_info::action::Action as Kits;
use super::action::{Action as Call, Seat};
use super::barred::{Loadouts, Reason, tests::loadouts};
use super::event::*;
use super::form::{Change, Digits, Missing};
use super::list::{FriendRoom, Step};
use super::own::tests::PUBLIC;
use super::refusal::{Refusal, Said};
use super::state::Rooms;
use super::state::shown::*;
use super::terms::{Clock, Fit, LevelId, Mode, TeamSize, Version};
use std::time::Duration;
use ui_model::rooms::{Key, Page, Pending};

const FIRST: u32 = 2_060_000_000;
const STATE: u32 = 1;
const FORM: u32 = 9;
const POOL: u32 = 10;
const CHAT: u32 = 30;
const OFFER: u32 = 400_000;
const PIN: u32 = 10_000;
const MEMBERS: u32 = 300_000;

struct Session {
    rooms: Rooms,
    now: Duration,
}

/// What the requests among the actions ask at, from the rooms' first start.
fn asks(actions: &[Action]) -> Vec<u32> {
    let ask = |action: &Action| match action {
        Action::Call(Call::Ask(ask)) => Some(ask.start() - FIRST),
        _ => None,
    };
    actions.iter().filter_map(ask).collect()
}

fn others(actions: Vec<Action>) -> Vec<Action> {
    let other = |action: &Action| !matches!(action, Action::Call(Call::Ask(_)) | Action::Second);
    actions.into_iter().filter(other).collect()
}

fn digits(text: &str) -> Digits {
    Digits::parse(text).unwrap()
}

fn key(number: u32) -> Key {
    Key::new(number).unwrap()
}

impl Session {
    fn apply(&mut self, event: Event) -> Vec<Action> {
        self.rooms.apply(event, self.now)
    }

    /// As the game brings it, by the lobby's router.
    fn answer(&mut self, offset: u32, rows: &[&str]) -> Vec<Action> {
        match routed(FIRST + offset, rows) {
            Ok(Message::Rooms(answer)) => self.apply(Event::Answer(answer)),
            other => panic!("{other:?}"),
        }
    }

    fn state(&mut self, rows: &[&str]) -> Vec<Action> {
        self.answer(STATE, rows)
    }

    fn told(&mut self, told: Lobby) -> Vec<Action> {
        self.apply(Event::Lobby(told))
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.apply(Event::Input(input))
    }

    fn list(&mut self, input: ListInput) -> Vec<Action> {
        self.input(Input::List(input))
    }

    fn change(&mut self, change: Change) -> Vec<Action> {
        self.input(Input::Create(CreateInput::Change(change)))
    }

    fn make(&mut self, make: Make) -> Vec<Action> {
        self.input(Input::Create(CreateInput::Make(make)))
    }

    /// The clock moves on, a second at a time.
    fn pass(&mut self, seconds: u64) -> Vec<Action> {
        let mut out = Vec::new();
        for _ in 0..seconds {
            self.now += Duration::from_secs(1);
            out.extend(self.apply(Event::Clock));
        }
        out
    }

    /// The game's first calls.
    fn signed_in() -> Self {
        let mut session = Self {
            rooms: Rooms::new(),
            now: Duration::from_secs(100),
        };
        assert_eq!(asks(&session.told(Lobby::Play(true))), [STATE]);
        assert_eq!(asks(&session.told(Lobby::Account("me".into()))), [POOL]);
        session.told(Lobby::Loadouts(Loadouts::Ready));
        session
    }

    /// The maps of `servers_rows`: 5 to choose from, and bots.
    fn up() -> Self {
        let mut session = Self::signed_in();
        assert_eq!(asks(&session.answer(POOL, &BOT_POOL)), [FORM]);
        assert_eq!(
            session.answer(FORM, &["S1;F;0;8;1;0;30;;;0;0", "E;0;31"]),
            []
        );
        assert_eq!(session.state(&["S1;N;0;0;0"]), []);
        session
    }

    /// The list of `room_pin_press`, open.
    fn listed() -> Self {
        let mut session = Self::up();
        session.input(Input::Open);
        session.answer(0, &LIST);
        session
    }

    /// In the list, on the room with the PIN, the PIN typed.
    fn at_the_pin() -> Self {
        let mut session = Self::listed();
        session.list(ListInput::Step(Step::Down));
        session.list(ListInput::Step(Step::Down));
        assert_eq!(session.rooms.chosen().unwrap().key, key(13));
        session.list(ListInput::Pin(digits("4321")));
        session
    }
}

const BOT_POOL: [&str; 7] = [
    "S1;M;6;0;6.8;8;6.8;10",
    "0;61;1;1;2;0;1;1",
    "1;63;1;3;2;0;1;1",
    "2;117;1;1;4;0;1;1",
    "3;114;1;1;12;0;0;1",
    "4;46;1;1;8;0;1;1",
    "5;600;1;1;19;0;0;0",
];

const LIST: [&str; 4] = [
    "S1;L;3;0",
    "9;1;0;8;1;0;0;0;0;Open;0;15;;15",
    "13;1;0;8;1;0;0;0;1;Example;0;15;;15",
    "11;1;0;8;1;0;0;0;0;Other;0;15;;15",
];

/// A private room of the player's own.
const MINE: [&str; 4] = [
    "S1;R;13;1;0;8;30;0;0;1;13;1;1;1;0;1;0",
    "P;0;1;1;1;0;0;0;me",
    "A;0",
    "L;0",
];

/// Another's private room.
const THEIRS: [&str; 5] = [
    "S1;R;13;1;0;8;30;0;0;0;13;2;2;1;0;1;0",
    "P;0;1;1;0;0;0;0;Example",
    "P;1;1;0;1;0;0;0;me",
    "A;01",
    "L;0",
];

const OUTSIDE: [&str; 1] = ["S1;N;0;0;0"];

#[test]
fn the_maps_are_asked_for_at_once_and_the_last_room_after_them() {
    let mut s = Session::signed_in();
    // Asked for and not answered: again after 3 s.
    assert_eq!(asks(&s.pass(2)), [STATE]);
    assert_eq!(asks(&s.pass(1)), [POOL]);
    let head = |page| format!("S1;M;508;{page};8;8;8;10");
    let entries = |from: usize| (from..from + 254).map(|i| format!("{i};{};1;1;4;0;1;1", i + 1));
    let page = |page: usize| {
        let mut rows = vec![head(page)];
        rows.extend(entries(page * 254));
        rows
    };
    let [first, second] = [page(0), page(1)];
    let first: Vec<&str> = first.iter().map(String::as_str).collect();
    let second: Vec<&str> = second.iter().map(String::as_str).collect();
    let asked = s.answer(POOL, &first);
    assert_eq!(asks(&asked), [POOL + 1]);
    assert!(!s.rooms.has_no_bots());
    // The last room names the maps by their place in the pool.
    s.answer(POOL + 1, &second);
    assert!(matches!(s.rooms.making(), Making::Form(form) if form.pool.modes().len() == 1));
    assert_eq!(asks(&s.pass(3)), [STATE, FORM]);
}

#[test]
fn a_hidden_window_asks_where_the_player_is_until_it_is_told_then_less_often() {
    let mut s = Session::up();
    assert!(asks(&s.pass(4)).is_empty());
    assert_eq!(asks(&s.pass(1)), [STATE]);
    // Closed for a while, the clock makes up for nothing.
    s.now += Duration::from_secs(60);
    assert_eq!(asks(&s.apply(Event::Clock)), [STATE]);
    assert!(asks(&s.apply(Event::Clock)).is_empty());
    assert!(asks(&s.pass(4)).is_empty());
}

#[test]
fn a_room_is_made_started_and_left() {
    // `lobby_rooms`.
    let mut s = Session::signed_in();
    let opened = s.input(Input::Open);
    assert_eq!(opened[0], Action::Opened);
    assert_eq!(s.rooms.page(), Page::List);
    s.list(ListInput::New);
    assert_eq!(s.rooms.page(), Page::Create);
    assert_eq!(s.rooms.making_line(), Some(MakingLine::Checking));
    let mut pool = vec!["S1;M;2;0;4.8;8;4.8;", "0;1;1;1;2;0;0;1"];
    pool.push("1;5;5;1;2;0;0;1");
    assert_eq!(asks(&s.answer(POOL, &pool)), [FORM]);
    assert_eq!(s.rooms.page(), Page::Create);
    assert!(s.rooms.has_no_bots());
    let line = |s: &Session| s.rooms.making_line();
    s.change(Change::Pin(digits("123")));
    assert_eq!(line(&s), Some(MakingLine::Missing(Missing::PinDigits)));
    assert_eq!(s.make(Make::Open), []);
    s.change(Change::Pin(digits("1234")));
    assert_eq!(line(&s), None);
    s.change(Change::NoMaps);
    assert_eq!(line(&s), Some(MakingLine::Missing(Missing::Map)));
    s.change(Change::AllMaps);
    let made = s.make(Make::Open);
    let [Action::Call(Call::Create(room))] = &made[..] else {
        panic!("{made:?}")
    };
    assert_eq!(room.text(), "S1C;P1234;3");
    assert!(s.rooms.pending(s.now) == Some(Pending::Create));
    assert_eq!(s.make(Make::Open), []);

    // Back does not take it back.
    s.input(Input::Create(CreateInput::Back));
    assert_eq!(s.rooms.page(), Page::List);
    let entered = s.state(&MINE);
    assert_eq!(others(entered), [Action::ChatOpened(key(13))]);
    assert_eq!(s.rooms.page(), Page::Room);
    assert!(s.rooms.pending(s.now).is_none());
    assert_eq!(asks(&s.input(Input::Room(RoomInput::Start))), [41]);
    assert!(asks(&s.input(Input::Room(RoomInput::Start))).is_empty());
    assert_eq!(asks(&s.input(Input::Room(RoomInput::Leave))), [2]);
    assert_eq!(others(s.state(&OUTSIDE)), [Action::ChatClosed]);
    assert_eq!(s.rooms.page(), Page::List);

    // Only the owner starts one.
    s.state(&THEIRS);
    assert_eq!(s.input(Input::Room(RoomInput::Start)), []);
    s.state(&OUTSIDE);
    assert_eq!(s.input(Input::Escape), [Action::Closed]);
    assert_eq!(s.rooms.page(), Page::Hidden);
}

#[test]
fn a_join_waits_for_its_own_offer_and_pin() {
    let mut s = Session::at_the_pin();
    assert_eq!(asks(&s.list(ListInput::Join)), [OFFER + 13]);
    assert_eq!(s.rooms.join(s.now), Some((JoinWord::Join, Light::Grey)));
    // Another room's offer, and a poll that was on its way.
    assert_eq!(s.answer(OFFER + 9, &["S1;O;9;0;0;1;1;0;0"]), []);
    assert_eq!(s.state(&OUTSIDE), []);
    assert_eq!(s.list(ListInput::Join), []);
    let own = ["S1;O;13;0;0;1;1;0;0"];
    assert_eq!(asks(&s.answer(OFFER + 13, &own)), [PIN + 4321]);
    // Nothing goes between a PIN and its join.
    assert!(asks(&s.pass(3)).is_empty());
    assert_eq!(asks(&s.answer(PIN, &["S1;K;1"])), [100_013]);
    assert_eq!(s.answer(PIN, &["S1;K;1"]), []);
    s.state(&THEIRS);
    assert_eq!(s.rooms.page(), Page::Room);
}

#[test]
fn an_offer_covers_the_page_until_it_is_answered() {
    // `room_pin_press`.
    let mut s = Session::at_the_pin();
    s.list(ListInput::Join);
    let offer = ["S1;O;13;2;3;7;9;8;0"];
    assert_eq!(s.answer(OFFER + 13, &offer), []);
    assert_eq!(s.rooms.offer().unwrap().gear, 9);
    for input in [ListInput::Join, ListInput::Row(key(9)), ListInput::New] {
        assert_eq!(s.list(input), []);
    }
    // Esc is its Exit. It sends nothing, and a doubled answer is late.
    assert_eq!(s.input(Input::Escape), []);
    assert!(s.rooms.offer().is_none() && s.rooms.is_shown());
    assert_eq!(s.answer(OFFER + 13, &offer), []);
    assert!(s.rooms.offer().is_none());

    s.list(ListInput::Join);
    s.answer(OFFER + 13, &offer);
    let switched = s.input(Input::Offer(OfferInput::Switch));
    assert_eq!(asks(&switched), [PIN + 4321]);
    s.input(Input::Hide);
    assert_eq!(s.answer(PIN, &["S1;K;1"]), []);

    // The PIN is still there, and a late offer opens no window.
    s.input(Input::Open);
    assert_eq!(asks(&s.list(ListInput::Join)), [OFFER + 13]);
    s.input(Input::Hide);
    assert_eq!(s.answer(OFFER + 13, &offer), []);
    assert!(!s.rooms.is_shown());

    // No loadout fits: to the lobby, to change one.
    s.input(Input::Play);
    s.answer(OFFER, &["S1;O;9;4;0;0;15;6;3;16"]);
    let lobby = s.input(Input::Offer(OfferInput::Switch));
    assert_eq!(lobby, [Action::Closed]);
}

#[test]
fn a_loadout_is_put_on_with_the_join_that_was_offered_it() {
    let mut s = Session::listed();
    s.list(ListInput::Join);
    s.answer(OFFER + 9, &["S1;O;9;1;3;9;0;10;0"]);
    let switched = s.input(Input::Offer(OfferInput::Switch));
    assert_eq!(asks(&switched), [500_000 + 2 * 100_000 + 9]);
    s.state(&["S1;N;14;0;0"]);
    assert_eq!(s.rooms.said(), Some(Said::Refused(Refusal::LoadoutRefused)));
    s.list(ListInput::Join);
    s.answer(OFFER + 9, &["S1;O;9;1;3;9;0;10;0"]);
    let as_is = s.input(Input::Offer(OfferInput::AsIs));
    assert_eq!(asks(&as_is), [100_009]);
}

#[test]
fn a_row_is_chosen_by_one_press_and_joined_by_two() {
    let mut s = Session::listed();
    s.list(ListInput::Pin(digits("42")));
    let pressed = s.list(ListInput::Row(key(11)));
    assert_eq!(others(pressed.clone()), [Action::Click]);
    assert_eq!(asks(&pressed), [MEMBERS + 11]);
    // What was typed was for the other room.
    assert!(s.rooms.typed_pin().is_empty());
    s.now += Duration::from_millis(449);
    assert_eq!(asks(&s.list(ListInput::Row(key(11)))), [OFFER + 11]);
    // Another row gives the join up.
    s.list(ListInput::Row(key(9)));
    assert_eq!(s.answer(OFFER + 11, &["S1;O;11;0;0;0;1;0;0"]), []);
    s.now += Duration::from_millis(450);
    assert!(asks(&s.list(ListInput::Row(key(9)))).is_empty());
}

#[test]
fn a_pin_of_other_than_four_digits_is_said_and_not_sent() {
    let mut s = Session::at_the_pin();
    s.list(ListInput::Pin(digits("432")));
    assert_eq!(s.list(ListInput::Join), []);
    assert_eq!(s.rooms.said(), Some(Said::PinNotFourDigits));
    s.state(&OUTSIDE);
    s.pass(20);
    assert_eq!(s.rooms.said(), Some(Said::PinNotFourDigits));
    s.list(ListInput::Pin(digits("4321")));
    s.list(ListInput::Join);
    assert_eq!(s.rooms.said(), None);
    s.answer(OFFER + 13, &["S1;O;13;0;0;0;1;0;0"]);
    s.answer(PIN, &["S1;K;1"]);
    s.state(&["S1;N;3;0;0"]);
    assert_eq!(s.rooms.said(), Some(Said::Refused(Refusal::WrongPin)));
    // It is said once by the server, and stays over the states after it.
    s.now += Duration::from_secs(7);
    s.state(&OUTSIDE);
    assert!(s.rooms.said().is_some());
    s.now += Duration::from_secs(1);
    s.state(&OUTSIDE);
    assert_eq!(s.rooms.said(), None);
}

#[test]
fn a_full_room_is_queued_for_and_its_queue_left() {
    let mut s = Session::up();
    s.input(Input::Open);
    s.answer(0, &["S1;L;1;0", "9;1;0;8;16;2;60;61;0;Open;0;0;;0"]);
    assert_eq!(s.rooms.join(s.now), Some((JoinWord::Queue, Light::Lit)));
    s.list(ListInput::Join);
    let go_on = s.answer(OFFER + 9, &["S1;O;9;0;0;0;1;0;0"]);
    assert_eq!(asks(&go_on), [200_009]);
    s.state(&["S1;N;0;9;2"]);
    assert_eq!(
        s.rooms.join(s.now),
        Some((JoinWord::LeaveQueue, Light::Lit))
    );
    assert_eq!(s.rooms.play(s.now), (PlayWord::LeaveQueue, Light::Lit));
    s.input(Input::Hide);
    assert_eq!(s.rooms.tab(s.now), TabWord::Queue { place: 2 });
    assert!(s.rooms.is_marked());
    // Play is the way out of it too.
    assert_eq!(asks(&s.input(Input::Play)), [7]);
    assert_eq!(s.rooms.play(s.now), (PlayWord::LeaveQueue, Light::Grey));
    s.state(&OUTSIDE);
    assert_eq!(s.rooms.play(s.now), (PlayWord::Play, Light::Lit));

    // Let in from the queue, its room shows itself.
    s.state(&["S1;N;0;9;1"]);
    let entered = others(s.state(&PUBLIC));
    assert_eq!(entered, [Action::Opened, Action::ChatOpened(key(1008))]);
    assert_eq!(s.rooms.page(), Page::Room);
    assert_eq!(s.rooms.play(s.now), (PlayWord::LeaveRoom, Light::Lit));
}

#[test]
fn play_opens_the_window_and_a_kit_refused_at_once_closes_it() {
    let mut s = Session::up();
    let pressed = s.input(Input::Play);
    assert_eq!(others(pressed.clone()), [Action::Opened]);
    assert_eq!(asks(&pressed).last(), Some(&OFFER));
    assert_eq!(s.rooms.play(s.now), (PlayWord::Play, Light::Grey));
    assert!(s.rooms.hides_search(s.now));
    let go_on = s.answer(OFFER, &["S1;O;0;0;0;0;9;0;0"]);
    assert_eq!(asks(&go_on), [6]);
    // A poll's plain answer before Play's own.
    assert_eq!(s.state(&OUTSIDE), []);
    assert_eq!(s.state(&["S1;N;15;0;0"]), [Action::Closed]);
    assert_eq!(s.rooms.said(), None);

    // One who was looking at the list goes on.
    s.input(Input::Open);
    s.input(Input::Play);
    s.answer(OFFER, &["S1;O;0;0;0;0;9;0;0"]);
    s.state(&["S1;N;15;0;0"]);
    assert_eq!((s.rooms.page(), s.rooms.said()), (Page::List, None));
}

#[test]
fn play_waits_for_its_answer_six_seconds() {
    let mut s = Session::listed();
    s.input(Input::Play);
    s.now += Duration::from_millis(5999);
    assert_eq!(s.rooms.play(s.now), (PlayWord::Play, Light::Grey));
    s.now += Duration::from_millis(1);
    assert_eq!(s.rooms.play(s.now), (PlayWord::Play, Light::Lit));
}

#[test]
fn a_seat_kept_in_the_match_is_taken_back_with_play() {
    // `leavesRoom`: the game was started anew.
    let mut s = Session::up();
    let seat = [
        "S1;R;13;1;0;8;30;2;65;0;13;1;1;0;0;2;0",
        "P;0;1;1;1;1;0;0;me",
        "J;5",
        "L;61;2",
    ];
    s.state(&seat);
    assert_eq!(s.rooms.play(s.now), (PlayWord::Play, Light::Lit));
    s.input(Input::Hide);
    assert_eq!(s.rooms.tab(s.now), TabWord::InMatch);
    let pressed = s.input(Input::Play);
    assert_eq!(others(pressed.clone()), [Action::Opened]);
    assert_eq!(asks(&pressed).last(), Some(&6));
    assert_eq!(s.rooms.hint(s.now), Some(Hint::GoesIn(5)));
    s.now += Duration::from_secs(9);
    assert_eq!(s.rooms.hint(s.now), Some(Hint::GoesIn(0)));
    assert_eq!(s.rooms.room_clock(s.now), Some(Clock(74)));
    assert_eq!(
        s.rooms.room().unwrap().played().unwrap().mode,
        Mode::ProtectiveDevice
    );
}

#[test]
fn a_room_to_play_at_once_starts_when_it_is_made() {
    let mut s = Session::up();
    s.input(Input::NewWithBots);
    assert_eq!(s.rooms.page(), Page::Create);
    s.change(Change::OnlyMode(Mode::FreeForAll));
    s.change(Change::Version(Version::ALL.last().copied()));
    let made = s.make(Make::PlayNow);
    let [Action::Call(Call::Create(room))] = &made[..] else {
        panic!("{made:?}")
    };
    assert_eq!(room.text(), "S1C;B;01;8;18");
    // Polls and queues answer with the same row until it is made.
    assert_eq!(s.state(&OUTSIDE), []);
    let mine: Vec<&str> = [&MINE[..3], &["B", "L;0"]].concat();
    let entered = s.state(&mine);
    assert_eq!(asks(&entered), [41, CHAT]);
    assert_eq!(s.rooms.play(s.now), (PlayWord::LeaveRoom, Light::Lit));

    // The next one begins as this one was made.
    s.state(&OUTSIDE);
    s.list(ListInput::New);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert!(form.has_mode(Mode::FreeForAll) && !form.has_mode(Mode::TeamDeathmatch));
    assert_eq!(form.settings.version, Version::ALL.last().copied());
}

#[test]
fn a_room_refused_leaves_the_last_one_as_the_start() {
    let mut s = Session::up();
    s.input(Input::Open);
    s.list(ListInput::New);
    s.change(Change::Bots(None));
    s.change(Change::Pin(digits("0042")));
    s.make(Make::PlayNow);
    s.state(&["S1;N;8;0;0"]);
    assert_eq!(s.rooms.page(), Page::Create);
    let said = MakingLine::Said(Said::Refused(Refusal::NoMap));
    assert_eq!(s.rooms.making_line(), Some(said));
    // It is not started when a room comes later.
    assert_eq!(asks(&s.state(&MINE)), [CHAT]);
    s.input(Input::Tab(Tab::AllRooms));
    s.list(ListInput::New);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert_eq!(form.settings.bots, Some(TeamSize::new(8)));
    assert!(form.settings.pin.is_empty());

    // With a version, the maps are not to blame.
    s.change(Change::Version(Version::ALL.last().copied()));
    s.make(Make::Open);
    let mut refused = MINE;
    refused[0] = "S1;R;13;1;0;8;30;0;0;1;13;1;1;1;0;1;8";
    s.state(&refused);
    assert_eq!(s.rooms.page(), Page::Create);
    assert_eq!(s.rooms.making_line(), Some(MakingLine::NoMapOfVersion));
}

#[test]
fn a_window_opened_before_the_maps_takes_the_defaults_with_them() {
    let mut s = Session::signed_in();
    s.input(Input::NewWithBots);
    s.change(Change::Pin(digits("77")));
    // Nothing else is there to press.
    assert_eq!(s.change(Change::AllMaps), []);
    assert_eq!(s.make(Make::Open), []);
    s.answer(POOL, &BOT_POOL);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert_eq!(form.settings.pin, digits("77"));
    assert_eq!(form.settings.bots, Some(TeamSize::new(8)));
    assert_eq!(form.maps()[0].level, LevelId::new(1));
    // The answer to what was asked for then is for the next room.
    s.answer(FORM, &["S1;F;1;8;1;0;30;;0042;0;0", "E;0;31"]);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert_eq!(form.settings.pin, digits("77"));
    s.input(Input::Create(CreateInput::Back));
    s.list(ListInput::New);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert_eq!(
        (form.settings.pin, form.settings.bots),
        (digits("0042"), None)
    );
    // "Player vs Bots" takes a last room only with bots.
    s.input(Input::NewWithBots);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert_eq!(form.settings.bots, Some(TeamSize::new(8)));
}

#[test]
fn a_member_looks_at_the_other_rooms_and_stays_in_its_own() {
    let mut s = Session::listed();
    s.state(&THEIRS);
    let browsed = s.input(Input::Tab(Tab::AllRooms));
    assert_eq!(browsed[..2], [Action::Click, Action::Scroll(Scroll::Top)]);
    assert_eq!(asks(&browsed), [0, MEMBERS + 9]);
    assert_eq!(s.input(Input::Tab(Tab::AllRooms)), []);
    s.state(&THEIRS);
    assert_eq!(s.rooms.page(), Page::List);
    // Not into its own, nor a full one: a member queues for none.
    s.list(ListInput::Row(key(13)));
    assert_eq!(s.rooms.join(s.now), Some((JoinWord::Join, Light::Grey)));
    assert_eq!(s.list(ListInput::Join), []);
    s.answer(0, &["S1;L;1;13", "9;1;0;8;16;0;0;0;0;Open;0;0;;0"]);
    s.list(ListInput::Row(key(9)));
    assert_eq!(s.rooms.join(s.now), Some((JoinWord::Join, Light::Grey)));

    // Why another room did not take it is said over the list.
    let mut refused = THEIRS;
    refused[0] = "S1;R;13;1;0;8;30;0;0;0;13;2;2;1;0;1;12";
    s.state(&refused);
    assert_eq!(s.rooms.said(), Some(Said::Refused(Refusal::GearOverCap)));
    s.input(Input::Tab(Tab::MyRoom));
    assert_eq!((s.rooms.page(), s.rooms.said()), (Page::Room, None));

    // Hidden, it opens on its room again; gone, on the list.
    s.input(Input::Tab(Tab::AllRooms));
    s.input(Input::Hide);
    s.input(Input::Open);
    assert_eq!(s.rooms.page(), Page::Room);
    s.state(&["S1;N;10;0;0"]);
    assert_eq!(s.rooms.page(), Page::List);
    assert_eq!(s.rooms.said(), Some(Said::Refused(Refusal::Kicked)));
}

#[test]
fn the_window_opens_as_it_was_left() {
    let mut s = Session::up();
    s.input(Input::Open);
    s.list(ListInput::New);
    s.change(Change::Pin(digits("12")));
    s.input(Input::Hide);
    assert_eq!(s.input(Input::Hide), []);
    s.input(Input::Open);
    assert_eq!(s.rooms.page(), Page::Create);
    assert!(matches!(s.rooms.making(), Making::Form(f) if f.settings.pin == digits("12")));
    assert_eq!(s.input(Input::Open), []);
}

#[test]
fn a_votes_end_is_alerted_of_once() {
    let vote = |left: u32| {
        let head = format!("S1;R;13;1;0;8;30;3;{left};0;13;1;1;0;0;2;0");
        move |s: &mut Session| s.state(&[&head, "P;0;1;1;1;0;0;0;me", "L;0"])
    };
    let mut s = Session::up();
    vote(42)(&mut s);
    s.input(Input::Hide);
    let alerts = |actions: Vec<Action>| {
        let is_one = |action: &&Action| **action == Action::Alert;
        actions.iter().filter(is_one).count()
    };
    assert_eq!(alerts(s.pass(31)), 0);
    assert_eq!(s.rooms.tab(s.now), TabWord::Vote(Clock(11)));
    assert_eq!(alerts(s.pass(1)), 1);
    vote(9)(&mut s);
    assert_eq!(alerts(s.pass(5)), 0);
    // After its match there is another vote.
    let head = "S1;R;13;1;0;8;30;2;0;0;13;1;1;0;0;2;0";
    s.state(&[head, "P;0;1;1;1;1;0;0;me", "L;61;2"]);
    vote(8)(&mut s);
    assert_eq!(alerts(s.pass(1)), 1);
}

#[test]
fn each_room_has_its_chat() {
    let mut s = Session::up();
    let entered = s.state(&MINE);
    assert_eq!(asks(&entered).last(), Some(&CHAT));
    assert_eq!(s.state(&MINE), []);
    // To another room: a new tab, with that room's lines.
    let mut other = MINE;
    other[0] = "S1;R;14;1;0;8;30;0;0;1;13;1;1;1;0;1;0";
    let moved = others(s.state(&other));
    assert_eq!(moved, [Action::ChatClosed, Action::ChatOpened(key(14))]);
    // What was said during a match did not reach the lobby. Its room shows
    // itself under the results.
    s.input(Input::Hide);
    let over = s.told(Lobby::MatchOver);
    let shown = [
        Action::ChatClosed,
        Action::Opened,
        Action::ChatOpened(key(14)),
    ];
    assert_eq!(others(over), shown);
    s.state(&OUTSIDE);
    s.input(Input::Hide);
    assert_eq!(s.told(Lobby::MatchOver), []);
}

#[test]
fn another_account_begins_with_nothing_of_the_one_before() {
    let mut s = Session::up();
    s.answer(FORM, &["S1;F;1;8;1;0;30;;0042;0;0", "E;0;31"]);
    s.input(Input::Open);
    s.answer(0, &LIST);
    s.list(ListInput::Pin(digits("4321")));
    s.list(ListInput::Join);
    // The same one again, as its rank changed.
    assert_eq!(asks(&s.told(Lobby::Account("me".into()))), [FORM]);
    assert!(s.rooms.is_shown());
    let other = s.told(Lobby::Account("you".into()));
    assert_eq!(other[0], Action::Closed);
    assert_eq!(asks(&other), [FORM]);
    assert!(s.rooms.typed_pin().is_empty() && s.rooms.pending(s.now).is_none());
    s.input(Input::Open);
    s.list(ListInput::New);
    let Making::Form(form) = s.rooms.making() else {
        panic!()
    };
    assert!(form.settings.pin.is_empty() && form.settings.bots.is_some());
    // Other equipment: the server fits the last room anew.
    assert_eq!(asks(&s.told(Lobby::Grade(Grade::new(7)))), [FORM]);
    assert!(asks(&s.told(Lobby::Grade(Grade::new(7)))).is_empty());
}

#[test]
fn a_friends_room_is_joined_from_its_menu() {
    let friend = |number, players, has_pin| {
        Input::JoinFriend(FriendRoom {
            account: AccountId(5),
            key: key(number),
            players,
            a_side: TeamSize::new(8),
            has_pin,
        })
    };
    let mut s = Session::up();
    assert_eq!(asks(&s.input(Input::AskFriends)), [40]);
    let told = s.answer(40, &["S1;Y;1", "5;11;3;8;0"]);
    assert!(matches!(&told[..], [Action::Friends(rooms)] if rooms.len() == 1));
    let pressed = s.input(friend(11, 3, false));
    assert_eq!(asks(&pressed).last(), Some(&(OFFER + 11)));
    let go_on = s.answer(OFFER + 11, &["S1;O;11;0;0;0;1;0;0"]);
    assert_eq!(asks(&go_on), [100_011]);
    s.state(&["S1;N;4;0;0"]);
    s.input(friend(11, 16, false));
    let go_on = s.answer(OFFER + 11, &["S1;O;11;0;0;0;1;0;0"]);
    assert_eq!(asks(&go_on), [200_011]);
    s.state(&OUTSIDE);
    s.state(&["S1;N;4;0;0"]);

    // Its PIN is typed first, once its row has come.
    let pressed = s.input(friend(13, 3, true));
    assert_eq!(others(pressed.clone()), [Action::Scroll(Scroll::Top)]);
    assert_eq!(asks(&pressed).last(), Some(&0));
    let listed = s.answer(0, &LIST);
    assert_eq!(listed, [Action::TypePin]);
    assert_eq!(s.answer(0, &LIST), []);
    // The keys are not taken seconds later.
    s.input(friend(13, 3, true));
    s.input(friend(14, 3, true));
    s.now += Duration::from_secs(4);
    assert_eq!(
        s.answer(0, &["S1;L;1;0", "14;1;0;8;1;0;0;0;1;X;0;15;;15"]),
        []
    );
}

#[test]
fn the_buttons_follow_the_loadouts_the_hour_and_the_squad() {
    let mut s = Session::listed();
    // Ten is the most this room lets in.
    s.answer(0, &["S1;L;1;0", "9;1;10;8;1;0;0;0;0;Open;0;15;;15"]);
    let lit = |s: &Session| {
        let (_, play) = s.rooms.play(s.now);
        let (_, join) = s.rooms.join(s.now).unwrap();
        (play, join, s.rooms.new_room(), s.rooms.empty_list(s.now))
    };
    use EmptyList::*;
    use Light::{Blocked as B, Grey, Lit as L};
    let unfit = |others: &[u8]| loadouts(8, -1, others);
    for (loadouts, expected) in [
        (Loadouts::Ready, (L, L, L, PressPlay)),
        (Loadouts::Unknown, (B, B, B, Quiet)),
        (loadouts(32, 12, &[1]), (B, B, B, Quiet)),
        // `mayEnter`: another loadout would do, if the room lets it in.
        (unfit(&[]), (B, B, L, MakeOne)),
        (unfit(&[11]), (B, B, L, MakeOne)),
        (unfit(&[11, 10]), (B, L, L, MakeOne)),
    ] {
        s.told(Lobby::Loadouts(loadouts.clone()));
        assert_eq!(lit(&s), expected, "{loadouts:?}");
    }
    s.told(Lobby::Loadouts(Loadouts::Ready));
    s.told(Lobby::Play(false));
    assert_eq!(lit(&s), (Grey, L, L, MakeOne));
    s.told(Lobby::Play(true));
    s.told(Lobby::Squad(Squad::Soldier));
    assert_eq!(lit(&s), (B, B, B, Quiet));
    assert_eq!(s.rooms.play(s.now).0, PlayWord::InSquad);
    assert_eq!(s.rooms.reasons(), [Reason::NotSquadLeader]);
    assert_eq!(s.list(ListInput::Join), []);
    s.list(ListInput::New);
    assert_eq!(s.rooms.page(), Page::List);
    // Out of a room it may always go.
    s.state(&MINE);
    assert_eq!(s.rooms.play(s.now), (PlayWord::LeaveRoom, Light::Lit));
}

#[test]
fn a_vote_a_kick_and_a_move_name_a_place_of_the_list_shown() {
    let mut s = Session::up();
    let head = "S1;R;13;1;0;8;30;0;0;1;13;2;1000;1;0;1;0";
    s.state(&[
        head,
        "C;0;61;0;0;2",
        "C;1;63;0;0;2",
        "P;0;1;1;1;0;0;0;me",
        "P;1;1;0;0;0;0;0;Bob…",
        "A;01",
        "L;0",
    ]);
    let (card, _) = s.rooms.room().unwrap().cards().last().unwrap();
    let (bob, _) = s.rooms.room().unwrap().members().last().unwrap();
    // `kick_start` and `move_start` of the server.
    let check = 1 + 20 * (1000 % 495);
    for (input, at) in [
        (RoomInput::Vote(card), 51),
        (RoomInput::Kick(bob), 100 + check),
        (RoomInput::Move(bob), 20_000 + check),
    ] {
        let pressed = s.input(Input::Room(input));
        assert_eq!(pressed[0], Action::Click);
        assert_eq!(asks(&pressed), [at]);
    }
    let menu = |name: &str| {
        Action::Menu(Who {
            name: name.to_owned(),
            kits: Kits::RoomMate(Seat(check)),
        })
    };
    let clicked = Input::Room(RoomInput::Member(bob));
    assert_eq!(s.input(clicked.clone()), [menu("Bob…")]);
    // Its whole name comes with the members, and theirs alone.
    let facts = ["P;0;1;1;1;0;0;0;0;7;0", "P;1;1;0;0;0;0;0;0;8;0"];
    let rows = |head| [head, facts[0], "me", facts[1], "Bobby"];
    s.answer(MEMBERS, &rows("S1;G;14;2"));
    assert_eq!(s.input(clicked.clone()), [menu("Bob…")]);
    s.answer(MEMBERS, &rows("S1;G;13;2"));
    assert_eq!(s.input(clicked), [menu("Bobby")]);
}

#[test]
fn a_member_of_a_listed_room_is_asked_about_by_its_account() {
    let mut s = Session::listed();
    s.list(ListInput::Row(key(11)));
    s.answer(MEMBERS, &["S1;G;11;1", "P;0;1;1;0;0;0;0;0;8;0", "a;b"]);
    let (place, _) = s.rooms.members().unwrap().all().next().unwrap();
    let menu = Action::Menu(Who {
        name: "a;b".to_owned(),
        kits: Kits::Member(AccountId(8)),
    });
    // The answer about the room chosen before comes late.
    s.answer(MEMBERS, &["S1;G;9;0"]);
    assert_eq!(s.list(ListInput::Member(place)), [menu]);
    // They are not those of the next room chosen.
    s.list(ListInput::Row(key(9)));
    assert!(s.rooms.members().is_none());
}

#[test]
fn the_banner_says_the_kit_first_then_the_refusal() {
    let mut s = Session::up();
    let state = |head: &str, me: &str, more: &[&str]| {
        let head = format!("S1;R;13;1;0;8;30;{head}");
        [&[&*head, me], more].concat().join("\n")
    };
    let fine = "P;0;1;1;1;0;0;0;me";
    let unfit = "P;0;1;1;1;0;1;0;me";
    let private = &["A;0", "L;0"][..];
    let refused = Hint::Said(Said::Refused(Refusal::MatchNotMade));
    for (state, hint) in [
        // `RoomsRoom.banner`: waiting for its owner, one's own to start.
        (
            state("0;0;1;13;1;1;1;0;1;0", fine, private),
            Some(Hint::YouStart),
        ),
        (state("0;0;1;13;1;1;1;0;1;21", fine, private), Some(refused)),
        (
            state("0;0;1;13;1;1;1;0;1;0", unfit, private),
            Some(Hint::Unfit(Fit::Kit)),
        ),
        // A vote says nothing but what is wrong, and so does a match.
        (
            state("3;40;1;13;1;1;1;0;1;0", unfit, private),
            Some(Hint::Unfit(Fit::Kit)),
        ),
        (
            state("2;40;1;13;1;1;1;0;1;0", unfit, private),
            Some(Hint::Unfit(Fit::Kit)),
        ),
        (
            state("2;40;1;13;1;1;1;0;1;0", fine, private),
            Some(Hint::LateToMatch),
        ),
    ] {
        s.state(&OUTSIDE);
        s.state(&state.split('\n').collect::<Vec<_>>());
        assert_eq!(s.rooms.hint(s.now), hint, "{state}");
    }
    // A public room leaves the kit to the member's own mark.
    for (head, hint) in [
        ("0;0;1;13;1;1;0;0;2;0", Hint::MorePlayers),
        ("0;0;1;13;1;1;0;0;2;0;13;1", Hint::VoteOrBots),
    ] {
        s.state(&OUTSIDE);
        s.state(&state(head, unfit, &["L;0"]).split('\n').collect::<Vec<_>>());
        assert_eq!(s.rooms.hint(s.now), Some(hint));
    }
}

#[test]
fn a_match_of_players_behind_a_pin_gives_no_drop_card() {
    let mut s = Session::up();
    assert!(s.rooms.takes_drop_card());
    s.state(&MINE);
    assert!(!s.rooms.takes_drop_card());
    s.state(&[&MINE[..3], &["B", "L;0"]].concat());
    assert!(s.rooms.takes_drop_card());
    s.state(&PUBLIC);
    assert!(s.rooms.takes_drop_card());
}
