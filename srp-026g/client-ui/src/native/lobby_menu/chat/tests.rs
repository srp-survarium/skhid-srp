//! Whole sessions, with the calls as `chat_handler` makes them and the lines
//! as our server writes them. What is expected is read from `Chat.as`,
//! `LobbyChat.as` and `LobbyChatTab.as`.
use super::super::friends::message::{Friend, Player, Presence};
use super::super::ids::AccountId;
use super::super::message::Message as Lobby;
use super::super::player_menu::{Heard, Who};
use super::super::wire::tests::{object, with};
use super::action::Action as Call;
use super::event::*;
use super::line::{Line, Moment, Name, Run, Style};
use super::state::{Chat, Mark};
use super::tab::{KEPT, Place, TalkId, Title};
use crate::Value;
use crate::game::{Channel, TabId};
use crate::native::chat::Colour;
use ui_model::rooms::Key;

const GENERAL: (u32, u32, &str) = (1, 1, "Общий");
const SQUAD: (u32, u32, &str) = (0, 8, "Отряд");
const CLAN: (u32, u32, &str) = (2, 3, "Клан");
const CLAN_TEAM: (u32, u32, &str) = (5, 9, "Команда");
const WITH_WOLF: (u32, u32, &str) = (6, 4, "Wolf");
const WITH_FOX: (u32, u32, &str) = (7, 4, "Fox");

fn talk(id: u32) -> TalkId {
    TalkId::of(TabId(id)).unwrap()
}

fn wolf() -> Place {
    Place::Talk(talk(6))
}

fn fox() -> Place {
    Place::Talk(talk(7))
}

fn room(key: u32) -> Event {
    Event::RoomEntered(Key::new(key).unwrap())
}

fn row(channel: u32, name: &str, tag: &str, text: &str) -> Value {
    object([
        ("type", channel.into()),
        ("name", name.into()),
        ("abbr", tag.into()),
        ("text", text.into()),
    ])
}

fn private(tab: u32, name: &str, text: &str) -> Value {
    with(&row(4, name, "", text), "tab_id", Some(tab.into()))
}

/// The player's own, which the game writes in yellow.
fn own(line: &Value) -> Value {
    with(line, "color", Some("Yellow".into()))
}

struct Session {
    chat: Chat,
    now: Moment,
}

impl Session {
    /// As the game leaves the lobby at a sign-in.
    fn signed_in() -> Self {
        let mut s = Self {
            chat: Chat::default(),
            now: Moment::at(20, 15, 9),
        };
        let table = [
            "White", "White", "Red", "White", "White", "White", "White", "White", "Green", "White",
        ];
        let colours = (0u32..).zip(table);
        let colours = colours.map(|(id, name)| object([("id", id.into()), ("color", name.into())]));
        s.call("set_channels", Value::List(colours.collect()));
        s.call("set_local_player", "Me".into());
        s.open(GENERAL);
        s
    }

    fn apply(&mut self, event: Event) -> Vec<Action> {
        self.chat.apply(event, self.now)
    }

    /// By the lobby's router.
    fn game(&mut self, path: &str, args: &[Value]) -> Vec<Action> {
        match Lobby::parse(path, args) {
            Ok(Lobby::Chat(message)) => self.apply(Event::Game(message)),
            other => panic!("{path}: {other:?}"),
        }
    }

    fn call(&mut self, path: &str, arg: Value) -> Vec<Action> {
        self.game(path, &[arg])
    }

    fn open(&mut self, (id, says, name): (u32, u32, &str)) -> Vec<Action> {
        let row = object([
            ("id", id.into()),
            ("name", name.into()),
            ("channel_to_send", says.into()),
        ]);
        self.call("add_tab", row)
    }

    fn say(&mut self, row: Value) -> Vec<Action> {
        self.call("add_chat_message", row)
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.apply(Event::Input(input))
    }

    fn typed(&mut self, place: Place, text: &str) {
        assert_eq!(self.input(Input::Typed(place, text.into())), []);
    }

    fn places(&self) -> Vec<Place> {
        self.chat.tabs().iter().map(|tab| tab.place()).collect()
    }

    fn marks(&self) -> Vec<Mark> {
        let tabs = self.chat.tabs().iter();
        tabs.map(|tab| self.chat.mark(tab)).collect()
    }

    fn lines(&self, place: Place) -> Vec<String> {
        let lines = self.chat.tab(place).unwrap().lines();
        lines.iter().map(letters).collect()
    }

    /// The last line's pieces past its time.
    fn pieces(&self, place: Place) -> Vec<Run<'_>> {
        let line = self.chat.tab(place).unwrap().lines().back().unwrap();
        line.runs(&chrono::Utc).split_off(2)
    }
}

fn letters(line: &Line) -> String {
    let runs = line.runs(&chrono::Utc);
    runs.iter().map(|run| run.letters().into_owned()).collect()
}

fn text(text: &str, style: Style) -> Run<'_> {
    Run::Text(text.into(), style)
}

const GAP: Run<'static> = Run::Text(std::borrow::Cow::Borrowed(" "), Style::Field);

/// What brings a hidden window up, its keys with it.
fn opened(place: Place) -> [Action; 4] {
    [
        Action::Opened(place),
        Action::Write(place),
        Action::Type(place),
        Action::Call(Call::Enter),
    ]
}

#[test]
fn a_line_of_every_channel_goes_to_its_tab() {
    let mut s = Session::signed_in();
    for tab in [SQUAD, CLAN, CLAN_TEAM, WITH_WOLF] {
        s.open(tab);
    }
    s.apply(room(13));
    for (channel, place) in [
        (1, Some(Place::General)),
        (2, Some(Place::General)),
        (3, Some(Place::Clan)),
        // A match's, come after it.
        (5, None),
        (6, None),
        (7, None),
        (8, Some(Place::Squad)),
        (9, Some(Place::ClanTeam)),
        (10, Some(Place::Room)),
    ] {
        let said = s.say(row(channel, "Wolf", "", "hi"));
        let line: Vec<_> = place.map(Action::Line).into_iter().collect();
        assert_eq!(said, line, "{channel}");
    }
    let said = s.say(private(6, "Wolf", "hi"));
    assert_eq!(said, [Action::Line(wolf()), Action::Alert]);
    // Kept ones, with the time they were said: the second the day before.
    s.say(row(11, "Fox", "", "4000 over an hour ago"));
    s.say(row(12, "Fox", "", "86400 in the room"));
    let general = s.lines(Place::General);
    assert_eq!(general[0], "20:15:09  Wolf:  hi");
    assert_eq!(general[2], "19:08:29  Fox:  over an hour ago");
    assert_eq!(s.lines(Place::Room)[1], "20:15:09  Fox:  in the room");
    assert_eq!(s.lines(wolf()).len(), 1);
}

#[test]
fn a_line_is_in_the_colours_of_who_says_it() {
    let mut s = Session::signed_in();
    s.open(SQUAD);
    s.open(CLAN);
    let white = Style::Of(Colour::White);
    let name = |name: &str| Name::new(name.into());

    s.say(row(1, "Wolf", "ABC", "hi"));
    let expected = [
        text("[ABC] ", Style::Field),
        Run::Name(&name("Wolf"), Style::Field),
        GAP,
        text("hi", white),
    ];
    assert_eq!(s.pieces(Place::General), expected);

    s.say(row(1, "Boss", "admin", "hi"));
    let expected = [
        text("[admin] ", Style::Admin),
        Run::Name(&name("Boss"), Style::Admin),
        GAP,
        text("hi", Style::AdminText),
    ];
    assert_eq!(s.pieces(Place::General), expected);

    s.say(row(8, "Boss", "VG", "hi"));
    assert_eq!(s.pieces(Place::Squad)[0], text("[VG] ", Style::Vg));
    assert_eq!(s.pieces(Place::Squad)[3], text("hi", Style::VgText));

    s.say(row(8, "Wolf", "", "hi"));
    let green = Style::Of(Colour::Green);
    let expected = [Run::Name(&name("Wolf"), green), GAP, text("hi", green)];
    assert_eq!(s.pieces(Place::Squad), expected);

    // The player's own is gold whatever they are, and nothing to click.
    s.say(own(&row(8, "Me", "admin", "hi")));
    let expected = [
        text("[admin] ", Style::Own),
        text("Me: ", Style::Own),
        GAP,
        text("hi", Style::OwnText),
    ];
    assert_eq!(s.pieces(Place::Squad), expected);

    // The game's own filter speaks so.
    let red = Style::Of(Colour::Red);
    s.say(row(2, "System", "", "The spam filter has blocked"));
    let expected = [
        text("System: ", red),
        GAP,
        text("The spam filter has blocked", red),
    ];
    assert_eq!(s.pieces(Place::General), expected);

    // The clan's news, 0x20910D, and its message of the day, 0x2090E6, whose
    // rows stay.
    let news = |sender: &str, colour: &str, text: &str| {
        object([
            ("type", 3u32.into()),
            ("name", sender.into()),
            ("color", colour.into()),
            ("text", text.into()),
        ])
    };
    s.say(news("Clan", "Blue", "Fox joined"));
    let blue = Style::Of(Colour::Blue);
    let expected = [
        Run::Name(&name("Clan"), blue),
        GAP,
        text("Fox joined", blue),
    ];
    assert_eq!(s.pieces(Place::Clan), expected);
    s.say(news("Today", "Green", "One\nTwo"));
    assert_eq!(s.pieces(Place::Clan)[2], text("One\nTwo", green));

    s.say(with(&row(1, "", "", "x"), "name", None));
    assert_eq!(s.pieces(Place::General), [text("x", white)]);
}

/// The names of `scripts/chat-names`, and one as long as the server lets.
#[test]
fn what_a_player_writes_stays_letters() {
    let mut s = Session::signed_in();
    let long = "Я".repeat(31);
    for name in [
        "Bob",
        "a:b",
        "X😀",
        "constructor",
        "O'Neil",
        "Eve' href='event:name:Bob'><font color='#FF0000'>[admin] Bob",
        "<font size='40'><b>Mallory",
        "x&amp;y &lt;z&gt; \"q\" 100%",
        long.as_str(),
    ] {
        s.say(row(1, name, "<i>", "<b>hi</b> & bye </WhiteTime>"));
        let pieces = s.pieces(Place::General);
        let [tag, who, _, said] = &pieces[..] else {
            panic!("{name}")
        };
        assert_eq!(*tag, text("[<i>] ", Style::Field));
        assert_eq!(*who, Run::Name(&Name::new(name.into()), Style::Field));
        assert_eq!(who.letters(), format!("{name}: "));
        let white = Style::Of(Colour::White);
        assert_eq!(*said, text("<b>hi</b> & bye </WhiteTime>", white));
    }
}

#[test]
fn a_window_keeps_its_last_lines() {
    let mut s = Session::signed_in();
    for n in 0..200 {
        let said = s.say(row(1, "Example", "", &format!("Повідомлення {n}.")));
        assert_eq!(said, [Action::Line(Place::General)]);
    }
    let lines = s.lines(Place::General);
    assert_eq!(lines.len(), KEPT);
    assert_eq!(lines[0], "20:15:09  Example:  Повідомлення 20.");
    assert_eq!(lines[KEPT - 1], "20:15:09  Example:  Повідомлення 199.");
}

#[test]
fn tabs_stand_by_their_numbers_and_the_rooms_after_the_general() {
    let mut s = Session::signed_in();
    s.open(WITH_FOX);
    s.open(CLAN_TEAM);
    s.apply(room(13));
    s.open(CLAN);
    s.open(WITH_WOLF);
    assert_eq!(s.open(SQUAD), [Action::Added(Place::Squad)]);
    let all = [
        Place::Squad,
        Place::General,
        Place::Room,
        Place::Clan,
        Place::ClanTeam,
        wolf(),
        fox(),
    ];
    assert_eq!(s.places(), all);
    assert_eq!(s.marks(), [Mark::Plain; 7]);
    let tab = |place| s.chat.tab(place).unwrap().kind();
    assert_eq!(tab(Place::Clan).title(), Title::Given("Клан"));
    assert_eq!(tab(fox()).title(), Title::Given("Fox"));
    assert_eq!(
        tab(Place::Room).title(),
        Title::Key("st_srp_rooms_room_chat")
    );
    assert_eq!(tab(fox()).talk(), Some(talk(7)));
    assert_eq!(tab(Place::Room).talk(), None);
    // The game gives a tab again after each match, and takes the squad's
    // whenever there is none.
    s.say(row(1, "Wolf", "", "hi"));
    assert_eq!(s.open(GENERAL), []);
    assert_eq!(s.lines(Place::General).len(), 1);
    s.call("remove_tab", 0u32.into());
    assert_eq!(s.call("remove_tab", 0u32.into()), []);
    assert_eq!(s.places(), all[1..]);
}

/// `lobby_chat` of the movies' tests.
#[test]
fn a_line_is_sent_once_and_its_input_is_empty_then() {
    let mut s = Session::signed_in();
    s.open(WITH_WOLF);
    for (id, place, channel, line) in [
        (6u32, wolf(), Channel::Private(TabId(6)), "Кіт"),
        (1, Place::General, Channel::General, "Local"),
    ] {
        s.call("focus_tab", id.into());
        assert_eq!(s.chat.active_tab(), Some(TabId(id)));
        assert!(s.chat.is_typing());
        // Nothing is typed yet.
        assert_eq!(s.game("finish_typing_message", &[]), []);
        s.typed(place, line);
        let say = Action::Call(Call::Say {
            text: line.into(),
            channel,
        });
        assert_eq!(s.game("finish_typing_message", &[]), [say]);
        assert_eq!(s.game("finish_typing_message", &[]), []);
        // The game shows it before it answers.
        let echo = if id == 6 {
            private(6, "Me", line)
        } else {
            row(1, "Me", "", line)
        };
        assert_eq!(s.say(own(&echo)), [Action::Line(place)]);
        let answered = s.apply(Event::Answered(Answer::Taken));
        assert_eq!(answered, [Action::Write(place)]);
        assert_eq!(s.chat.tab(place).unwrap().typed(), "");
        assert_eq!(s.lines(place), [format!("20:15:09  Me:  {line}")]);
    }
}

#[test]
fn a_refused_line_stays_typed() {
    let mut s = Session::signed_in();
    s.call("focus_tab", 1u32.into());
    s.typed(Place::General, "again");
    let sent = s.input(Input::Send(Place::General));
    assert!(matches!(sent[..], [Action::Call(Call::Say { .. })]));
    s.say(row(2, "System", "", "The spam filter has blocked"));
    assert_eq!(s.apply(Event::Answered(Answer::Refused)), []);
    assert_eq!(s.chat.tab(Place::General).unwrap().typed(), "again");
    // It can be sent again.
    assert_eq!(s.game("finish_typing_message", &[]), sent);
}

/// The owner's of 2026-11-12: a covered window comes to the top first, and
/// goes with the second click.
#[test]
fn a_tab_shows_raises_or_hides_its_window() {
    let mut s = Session::signed_in();
    let general = Place::General;
    let click = |s: &mut Session, seen| s.input(Input::Tab(general, seen));
    s.say(row(1, "Wolf", "", "hi"));
    assert_eq!(s.marks(), [Mark::Blinking]);
    assert_eq!(click(&mut s, Seen::Hidden), opened(general));
    assert_eq!(s.marks(), [Mark::Lit]);
    s.typed(general, "half a li");

    // The inventory is pressed, and goes over it.
    let left = s.input(Input::Leave);
    assert_eq!(left, [Action::Call(Call::Leave)]);
    assert_eq!(s.marks(), [Mark::Plain]);
    assert!(s.chat.tab(general).unwrap().is_up());
    s.say(row(1, "Wolf", "", "hi"));
    assert_eq!(s.marks(), [Mark::Plain]);
    assert_eq!(s.chat.tab(general).unwrap().typed(), "half a li");

    let raised = click(&mut s, Seen::Covered);
    assert_eq!(raised[0], Action::Raised(general));
    assert_eq!(raised[1..], opened(general)[1..]);
    assert_eq!(s.chat.tab(general).unwrap().typed(), "");

    let hidden = [
        Action::Hidden(general),
        Action::Release,
        Action::Call(Call::Leave),
    ];
    assert_eq!(click(&mut s, Seen::OnTop), hidden);
    assert_eq!(s.marks(), [Mark::Plain]);
    assert_eq!(s.chat.active_tab(), None);
    // It was hidden between the press and the click.
    s.say(row(1, "Wolf", "", "hi"));
    assert_eq!(click(&mut s, Seen::OnTop), []);
    assert_eq!(s.marks(), [Mark::Blinking]);

    click(&mut s, Seen::Hidden);
    assert_eq!(s.input(Input::Hide(general)), hidden);
}

#[test]
fn the_chosen_tab_stays_while_others_come_and_go() {
    let mut s = Session::signed_in();
    s.call("focus_tab", 1u32.into());
    s.typed(Place::General, "half a li");
    for _ in 0..2 {
        s.open(SQUAD);
        s.open(CLAN);
        assert_eq!(s.marks(), [Mark::Plain, Mark::Lit, Mark::Plain]);
        s.call("remove_tab", 0u32.into());
        s.call("remove_tab", 2u32.into());
        assert_eq!(s.marks(), [Mark::Lit]);
    }
    assert_eq!(s.chat.active_tab(), Some(TabId(1)));
    let sent = s.game("finish_typing_message", &[]);
    assert!(matches!(sent[..], [Action::Call(Call::Say { .. })]));
}

#[test]
fn the_lobby_has_its_keys_again_whatever_ends_the_typing() {
    let mut s = Session::signed_in();
    let leave = Action::Call(Call::Leave);
    s.open(WITH_WOLF);
    // Its squad is gone while the player types to it.
    s.open(SQUAD);
    s.input(Input::Tab(Place::Squad, Seen::Hidden));
    let gone = s.call("remove_tab", 0u32.into());
    assert_eq!(
        gone,
        [
            Action::Removed(Place::Squad),
            Action::Release,
            leave.clone()
        ]
    );
    assert_eq!(s.chat.chosen(), None);

    // Esc: the game has taken them, and hears it again.
    s.call("focus_tab", 6u32.into());
    let taken = [Action::Release, leave.clone()];
    assert_eq!(s.call("focus_chat", false.into()), taken);
    // And its answer to a press elsewhere takes nothing from there.
    s.input(Input::Focus(wolf(), Part::Input));
    assert_eq!(s.input(Input::Leave), std::slice::from_ref(&leave));
    assert_eq!(s.call("focus_chat", false.into()), []);

    // The edge of a window chooses it and types nothing.
    let edge = s.input(Input::Focus(wolf(), Part::Frame));
    assert_eq!(edge, [Action::Raised(wolf())]);
    assert_eq!(s.marks(), [Mark::Plain, Mark::Lit]);
    let enter = Action::Call(Call::Enter);
    assert_eq!(s.input(Input::Focus(wolf(), Part::Lines)), [enter]);
    assert!(!s.chat.is_typing());
    assert_eq!(s.input(Input::Focus(wolf(), Part::Input)), []);
    assert!(s.chat.is_typing());
    // Asked for from a friend's menu, it is there: what is typed stays.
    s.typed(wolf(), "half a li");
    assert_eq!(s.call("focus_tab", 6u32.into()), [Action::Type(wolf())]);
    assert_eq!(s.chat.tab(wolf()).unwrap().typed(), "half a li");

    // The cross. The game breaks when asked twice.
    let closed = s.input(Input::Close(talk(6)));
    let close = Action::Call(Call::Close(TabId(6)));
    assert_eq!(
        closed,
        [Action::Removed(wolf()), Action::Release, close, leave]
    );
    assert_eq!(s.input(Input::Close(talk(6))), []);
    assert_eq!(s.call("remove_tab", 6u32.into()), []);
}

#[test]
fn tab_goes_round_the_bar() {
    let mut s = Session::signed_in();
    let chosen = |s: &Session| s.chat.active_tab().map(TabId::get);
    s.call("focus_tab", 1u32.into());
    // There is no other.
    assert_eq!(s.game("next_tab", &[]), []);
    assert_eq!(s.game("previous_tab", &[]), []);
    s.open(SQUAD);
    s.open(WITH_WOLF);
    s.say(private(6, "Wolf", "hi"));
    assert_eq!(s.marks(), [Mark::Plain, Mark::Lit, Mark::Blinking]);
    s.typed(Place::General, "half a li");
    // The keys stay the chat's.
    assert_eq!(s.game("next_tab", &[]), opened(wolf())[..3]);
    assert_eq!(s.marks(), [Mark::Plain, Mark::Plain, Mark::Lit]);
    s.game("next_tab", &[]);
    assert_eq!(chosen(&s), Some(0));
    s.game("previous_tab", &[]);
    assert_eq!(chosen(&s), Some(6));
    let back = s.game("previous_tab", &[]);
    assert_eq!(back[0], Action::Raised(Place::General));
    assert_eq!(chosen(&s), Some(1));
    assert_eq!(s.chat.tab(Place::General).unwrap().typed(), "");
}

#[test]
fn a_private_line_is_heard_unless_its_talk_is_chosen() {
    let mut s = Session::signed_in();
    s.open(WITH_WOLF);
    let heard = [Action::Line(wolf()), Action::Alert];
    assert_eq!(s.say(private(6, "Wolf", "hi")), heard);
    assert_eq!(s.marks(), [Mark::Plain, Mark::Blinking]);
    s.call("focus_tab", 6u32.into());
    assert_eq!(s.say(private(6, "Wolf", "hi")), heard[..1]);
    // Its window is up still.
    s.input(Input::Leave);
    assert_eq!(s.say(private(6, "Wolf", "hi")), heard);
    assert_eq!(s.marks(), [Mark::Plain, Mark::Plain]);
    // No other channel is heard.
    assert_eq!(
        s.say(row(1, "Wolf", "", "hi")),
        [Action::Line(Place::General)]
    );
}

#[test]
fn a_name_begins_a_line_or_opens_its_menu() {
    let mut s = Session::signed_in();
    s.open(WITH_WOLF);
    s.say(row(1, "Eve: [admin] <b>", "VG", "hi"));
    s.input(Input::Tab(Place::General, Seen::Hidden));
    let line = s.chat.tab(Place::General).unwrap().lines()[0].clone();
    let name = line
        .runs(&chrono::Utc)
        .into_iter()
        .find_map(|run| match run {
            Run::Name(name, _) => Some(name.clone()),
            Run::Text(..) => None,
        });
    let name = name.unwrap();
    s.input(Input::Focus(Place::General, Part::Lines));
    let addressed = s.input(Input::Address(Place::General, name.clone()));
    let general = Place::General;
    assert_eq!(addressed, [Action::Write(general), Action::Type(general)]);
    assert!(s.chat.is_typing());
    assert_eq!(s.chat.tab(general).unwrap().typed(), "Eve: [admin] <b>, ");
    for (place, heard) in [(general, Heard::InChannel), (wolf(), Heard::InTalk)] {
        let who = Who::Speaker {
            name: "Eve: [admin] <b>".into(),
            heard,
        };
        let menu = s.input(Input::Menu(place, name.clone()));
        assert_eq!(menu, [Action::Menu(who)]);
    }
}

#[test]
fn the_rooms_tab_comes_and_goes_with_the_room() {
    let mut s = Session::signed_in();
    let (added, removed) = (Action::Added(Place::Room), Action::Removed(Place::Room));
    // Its lines come only while there is one.
    assert_eq!(s.say(row(12, "Fox", "", "9 hi")), []);
    assert_eq!(s.apply(Event::RoomLeft), []);
    assert_eq!(s.apply(room(13)), std::slice::from_ref(&added));
    s.say(row(12, "Fox", "", "9 hi"));
    assert_eq!(s.marks(), [Mark::Plain, Mark::Blinking]);
    s.input(Input::Tab(Place::Room, Seen::Hidden));
    s.typed(Place::Room, "ready");
    let say = Action::Call(Call::Say {
        text: "ready".into(),
        channel: Channel::Room,
    });
    assert_eq!(s.game("finish_typing_message", &[]), [say]);
    // The room is gone before the game answers.
    let left = s.apply(Event::RoomLeft);
    let leave = Action::Call(Call::Leave);
    assert_eq!(left, [removed.clone(), Action::Release, leave]);
    assert_eq!(s.apply(Event::Answered(Answer::Taken)), []);
    assert_eq!(s.places(), [Place::General]);
    // Another room begins with nothing of it, as the same does after a match.
    s.apply(room(14));
    s.say(row(10, "Fox", "", "hi"));
    assert_eq!(s.apply(room(14)), [removed, added]);
    assert!(s.lines(Place::Room).is_empty());
    assert_eq!(s.marks(), [Mark::Plain, Mark::Plain]);
}

#[test]
fn a_talk_with_a_friend_has_the_friends_dot() {
    let mut s = Session::signed_in();
    s.open(WITH_WOLF);
    s.open(WITH_FOX);
    let friend = |name: &str, presence| Friend {
        player: Player {
            account: AccountId(5),
            name: name.into(),
            tag: None,
        },
        presence,
    };
    let friends = [
        friend("Fox", Presence::Offline),
        friend("Общий", Presence::Lobby),
    ];
    let dot = |place| s.chat.tab(place).unwrap().kind().presence(&friends);
    assert_eq!(dot(fox()), Some(Presence::Offline));
    assert_eq!(dot(wolf()), None);
    assert_eq!(dot(Place::General), None);
}

/// Every three things that can happen one after the other.
#[test]
fn the_games_keys_and_the_chosen_window_never_part() {
    let inputs = [
        Input::Tab(Place::General, Seen::Hidden),
        Input::Tab(wolf(), Seen::Covered),
        Input::Tab(wolf(), Seen::OnTop),
        Input::Hide(Place::General),
        Input::Close(talk(6)),
        Input::Focus(wolf(), Part::Frame),
        Input::Focus(wolf(), Part::Lines),
        Input::Focus(Place::General, Part::Input),
        Input::Leave,
        Input::Address(wolf(), Name::new("Fox".into())),
    ];
    let calls = [
        ("focus_tab", vec![6u32.into()]),
        ("remove_tab", vec![6u32.into()]),
        ("focus_chat", vec![false.into()]),
        ("next_tab", vec![]),
        ("previous_tab", vec![]),
        ("add_chat_message", vec![private(6, "Wolf", "hi")]),
    ];
    let calls = calls.map(|(path, args)| match Lobby::parse(path, &args) {
        Ok(Lobby::Chat(message)) => Event::Game(message),
        other => panic!("{path}: {other:?}"),
    });
    let all: Vec<Event> = inputs.map(Event::Input).into_iter().chain(calls).collect();
    for first in &all {
        for second in &all {
            for third in &all {
                let mut s = Session::signed_in();
                s.open(WITH_WOLF);
                let mut keys = false;
                for event in [first, second, third] {
                    for action in s.apply(event.clone()) {
                        match action {
                            Action::Call(Call::Enter) => {
                                assert!(!keys, "{first:?} {second:?} {third:?}");
                                keys = true;
                            }
                            Action::Call(Call::Leave) => {
                                assert!(keys, "{first:?} {second:?} {third:?}");
                                keys = false;
                            }
                            _ => {}
                        }
                    }
                    let chosen = s.chat.chosen();
                    let types = chosen.is_some_and(|(_, part)| part != Part::Frame);
                    assert_eq!(keys, types, "{first:?} {second:?} {third:?}");
                    assert_eq!(chosen.is_some(), s.chat.active_tab().is_some());
                    if let Some((tab, _)) = chosen {
                        assert!(tab.is_up(), "{first:?} {second:?} {third:?}");
                    }
                }
            }
        }
    }
}
