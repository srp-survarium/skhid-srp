//! Whole sessions, in the order the game, the server and the player bring
//! them. The game's boxes are its own calls, by the ids it sends.
use super::super::action::Sound;
use super::super::clan::message::Standing;
use super::super::ids::tests::{dict, item};
use super::super::ids::{Faction, Level, MatchId, MessageId, Silver};
use super::super::invitations::message::{Group, Invite};
use super::super::kits::loadouts::Loadout;
use super::super::message::Message as Lobby;
use super::super::notifications;
use super::super::notifications::message::{Message as Notified, NoReplay, Replay};
use super::super::notifications::notice::{NewLevel, NewRank};
use super::super::notifications::replay::{Ending, Prompt};
use super::super::notifications::state::Notifications;
use super::super::squad::message::Lead;
use super::super::squad::state::Squad;
use super::super::squad::state::tests::squad;
use super::super::wire::tests::object;
use super::action::Action as Call;
use super::body::Body;
use super::event::{
    Action, Around, Event, Goods, Guest, Hold, Input, Press, Question, Range, Request,
};
use super::field::{Check, Renamed};
use super::state::{BoxId, Dialogs, Shown};
use super::words::{Button, Buttons, Label, Words};
use crate::Value;
use Press::{Accept, Cancel, PutAway};
use std::num::NonZeroU64;
use std::time::Duration;
use ui_model::kit::Index;
use ui_model::range::{self, Launch};

/// What other parts do at an answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Then {
    Exit,
    LeaveTeam,
    SwapDonor,
    DropDonor,
}

type Done = Action<Then>;

const HEARD: Done = Action::Sound(Sound::Message);
const RANK_UP: u32 = 216;
const MAINTENANCE: u32 = 666;

/// The rest of the lobby.
struct Near {
    squad: Squad,
    clan: Standing,
    silver: Silver,
    now: Duration,
}

impl Near {
    fn around(&self) -> Around<'_> {
        Around {
            silver: Some(self.silver),
            squad: &self.squad,
            team: None,
            clan: self.clan,
            now: self.now,
        }
    }
}

struct Session {
    boxes: Dialogs<Then>,
    near: Near,
}

fn session() -> Session {
    Session {
        boxes: Dialogs::new(),
        near: Near {
            squad: squad(None),
            clan: Standing::None,
            silver: Silver(30_000),
            now: Duration::from_secs(100),
        },
    }
}

impl Session {
    fn apply(&mut self, event: Event<Then>) -> Vec<Done> {
        self.boxes.apply(event, self.near.around())
    }

    fn shown(&self) -> Option<Shown<'_, Then>> {
        self.boxes.shown(self.near.around())
    }

    fn call(&mut self, path: &str, args: &[Value]) -> Vec<Done> {
        match Lobby::parse(path, args) {
            Ok(Lobby::Dialogs(message)) => self.apply(Event::Told(message)),
            other => panic!("{path}: {other:?}"),
        }
    }

    fn system(&mut self, id: u32, kind: &str, text: &str) -> Vec<Done> {
        self.call(
            "show_system_message",
            &[id.into(), kind.into(), text.into()],
        )
    }

    fn tell(&mut self, text: &str) -> Vec<Done> {
        self.system(0, "debug", text)
    }

    fn ask(&mut self, request: Request<Then>) -> Vec<Done> {
        self.apply(Event::Ask(request))
    }

    fn input(&mut self, input: Input) -> Vec<Done> {
        self.apply(Event::Input(input))
    }

    fn press(&mut self, press: Press) -> Vec<Done> {
        self.input(Input::Press(press))
    }

    fn typed(&mut self, text: &str) {
        assert_eq!(self.input(Input::Text(text.into())), []);
    }

    /// The clock moves on.
    fn wait(&mut self, millis: u64) -> Vec<Done> {
        self.near.now += Duration::from_millis(millis);
        self.apply(Event::Clock)
    }

    /// The first line of the box that is up.
    fn words(&self) -> Option<Words> {
        self.shown()?.words
    }

    fn said(&self) -> Option<String> {
        self.words().map(|words| match words {
            Words::Said(text) => text,
            Words::Key(key) | Words::Filled(key, _) => key.to_owned(),
        })
    }

    #[track_caller]
    fn says(&self, text: &str) {
        assert_eq!(self.said().as_deref(), Some(text));
    }

    fn id(&self) -> Option<BoxId> {
        self.shown().map(|shown| shown.id)
    }

    fn buttons(&self) -> Buttons {
        self.shown().unwrap().buttons
    }

    fn is_lit(&self) -> bool {
        self.buttons().accept.unwrap().lit
    }
}

fn question(text: &'static str, on_yes: Then) -> Request<Then> {
    Request::Question(Question {
        text: Words::Key(text),
        silver: None,
        yes: Label::Key("yes"),
        no: Label::Key("no"),
        on_yes,
        on_no: None,
    })
}

fn exit() -> Request<Then> {
    question("game_exit_message", Then::Exit)
}

fn invite(group: Group) -> Request<Then> {
    Request::Invite(Invite {
        id: MessageId(41),
        group,
        sender: "[VG] Fox".into(),
        text: "asks you".into(),
    })
}

fn rename(what: Renamed, name: &str) -> Request<Then> {
    Request::Rename {
        what,
        name: name.into(),
    }
}

#[test]
fn one_box_is_up_and_the_oldest_comes_next() {
    let mut s = session();
    assert!(!s.boxes.is_any());
    assert_eq!(s.id(), None);
    assert_eq!(s.input(Input::Escape), []);
    // A plain text makes no sound, a question is heard while it waits.
    assert_eq!(s.tell("Not signed in"), [Action::Opened]);
    assert_eq!(s.system(RANK_UP, "ask_system_message", "Promote?"), [HEARD]);
    assert_eq!(
        s.ask(Request::Notice(Words::Key("st_srp_loadout_refused"))),
        []
    );
    s.says("Not signed in");
    // The corner's Exit is over every box, and then the oldest is back.
    assert_eq!(s.ask(exit()), [HEARD, Action::Opened]);
    s.says("game_exit_message");
    assert_eq!(s.press(Cancel), [Action::Opened]);
    s.says("Not signed in");
    assert_eq!(s.press(Accept), [Action::Opened]);
    s.says("Promote?");
    let yes = Action::Call(Call::Answer {
        id: MessageId(RANK_UP),
        yes: true,
    });
    assert_eq!(s.press(Accept), [yes, Action::Opened]);
    s.says("st_srp_loadout_refused");
    assert_eq!(s.press(Accept), []);
    assert!(!s.boxes.is_any());
}

#[test]
fn the_games_question_has_both_answers() {
    let answer = |yes| {
        Action::Call(Call::Answer {
            id: MessageId(RANK_UP),
            yes,
        })
    };
    for (input, yes) in [
        (Input::Press(Accept), true),
        (Input::Enter, true),
        (Input::Press(Cancel), false),
        (Input::Escape, false),
    ] {
        let mut s = session();
        s.system(RANK_UP, "ask_system_message", "Promote?");
        assert_eq!(s.press(PutAway), []);
        assert_eq!(s.input(input.clone()), [answer(yes)], "{input:?}");
        // The press is of one box: nothing hears of it again.
        assert_eq!(s.input(input), []);
    }
}

#[test]
fn a_box_of_the_game_takes_the_place_of_its_last() {
    let mut s = session();
    s.system(MAINTENANCE, "debug", "In 10 minutes");
    s.tell("Another");
    // It goes behind the one that waited.
    assert_eq!(
        s.system(MAINTENANCE, "debug", "In 5 minutes"),
        [Action::Opened]
    );
    s.says("Another");
    assert_eq!(s.input(Input::Enter), [Action::Opened]);
    s.says("In 5 minutes");
    let seen = Action::Call(Call::Seen(MessageId(MAINTENANCE)));
    assert_eq!(s.input(Input::Escape), [seen]);
    // Texts without an id are each a box.
    s.tell("One");
    s.tell("One");
    s.press(Accept);
    s.says("One");
    s.press(Accept);
    assert_eq!(s.id(), None);
}

#[test]
fn a_question_of_the_lobby_is_answered_to_who_asked() {
    let mut s = session();
    s.ask(exit());
    let first = s.id();
    // The corner's button stands over the box and can be pressed again.
    assert_eq!(s.ask(exit()), [HEARD, Action::Opened]);
    assert_ne!(s.id(), first);
    assert_eq!(s.input(Input::Enter), [Action::Answer(Then::Exit)]);
    assert_eq!(s.id(), None);

    s.ask(question("clan_window_close_message", Then::LeaveTeam));
    assert_eq!(s.input(Input::Escape), []);
    assert_eq!(s.id(), None);

    let donor = Request::Question(Question {
        text: Words::Key("craft_message_modifiers_difference"),
        silver: None,
        yes: Label::Key("ok"),
        no: Label::Key("cancel"),
        on_yes: Then::SwapDonor,
        on_no: Some(Then::DropDonor),
    });
    s.ask(donor.clone());
    assert_eq!(s.input(Input::Escape), [Action::Answer(Then::DropDonor)]);
    s.ask(donor);
    assert_eq!(s.press(Accept), [Action::Answer(Then::SwapDonor)]);
}

#[test]
fn boxes_wait_for_the_results_to_close() {
    let mut s = session();
    s.tell("Before");
    assert_eq!(s.apply(Event::ResultsOpened), []);
    assert_eq!(s.id(), None);
    assert!(s.boxes.is_any());
    assert_eq!(s.input(Input::Escape), []);
    // A new level waits. What a press on the results asks for comes at once.
    let level = NewLevel {
        level: Level(14),
        silver: Some(Silver(3000)),
    };
    assert_eq!(s.ask(Request::Level(level)), [HEARD]);
    assert_eq!(s.id(), None);
    assert_eq!(s.ask(Request::Guest(Guest::Buy)), [HEARD, Action::Opened]);
    // So does a refusal, which leaves what was there.
    assert_eq!(s.tell("The card is refused"), [Action::Opened]);
    s.says("The card is refused");
    assert_eq!(s.press(Accept), [Action::Opened]);
    assert!(matches!(
        s.shown().unwrap().body,
        Body::Guest {
            guest: Guest::Buy,
            ..
        }
    ));
    assert_eq!(s.apply(Event::Done(Guest::Buy)), []);
    assert_eq!(s.id(), None);
    // One still up as they close stays up.
    s.tell("Late");
    assert_eq!(s.apply(Event::ResultsClosed), []);
    s.says("Late");
    s.press(Accept);
    s.says("Before");
    s.press(Accept);
    s.says("new_level_reached");
    assert_eq!(s.press(Accept), [Action::Character]);
    assert!(!s.boxes.is_any());
    assert_eq!(s.apply(Event::ResultsClosed), []);
}

#[test]
fn a_match_closes_the_box_without_an_answer() {
    let mut s = session();
    s.system(RANK_UP, "ask_system_message", "Promote?");
    s.tell("Another");
    // Found, then loading: one box each.
    assert_eq!(s.apply(Event::Match), [Action::Opened]);
    s.says("Another");
    assert_eq!(s.apply(Event::Match), []);
    assert_eq!(s.id(), None);
    assert_eq!(s.apply(Event::Match), []);
    // The invitation waits on, and the question was never asked.
    for request in [exit(), invite(Group::Squad)] {
        s.ask(request);
        assert_eq!(s.apply(Event::Match), []);
        assert_eq!(s.id(), None);
    }
    // Who holds something open hears of it.
    s.apply(Event::Range(Some(Range::Preparing)));
    assert_eq!(s.apply(Event::Match), [Action::CancelRange]);
    s.ask(Request::Guest(Guest::Player));
    assert_eq!(s.apply(Event::Match), [Action::Closed(Guest::Player)]);
    // Under the results it is the lobby's own box.
    s.tell("Hidden");
    s.apply(Event::ResultsOpened);
    assert_eq!(s.apply(Event::Match), []);
    assert!(!s.boxes.is_any());
}

#[test]
fn a_guest_answers_for_itself_and_can_be_held() {
    let mut s = session();
    s.ask(Request::Guest(Guest::Modification));
    let id = s.id();
    assert_eq!(s.words(), None);
    let own = Buttons {
        accept: None,
        cancel: None,
    };
    assert_eq!(s.buttons(), own);
    assert_eq!(s.input(Input::Enter), [Action::Enter(Guest::Modification)]);
    // It is paid for, and one of the offers has to be chosen.
    s.apply(Event::Hold(Guest::Modification, Hold::Held));
    for event in [
        Event::Input(Input::Escape),
        Event::Input(Input::Press(Cancel)),
        Event::Match,
    ] {
        assert_eq!(s.apply(event), []);
        assert_eq!(s.id(), id);
    }
    s.apply(Event::Hold(Guest::Modification, Hold::Free));
    assert_eq!(
        s.input(Input::Escape),
        [Action::Closed(Guest::Modification)]
    );
    // It is done while another box is over it.
    s.ask(Request::Guest(Guest::Sell));
    s.ask(exit());
    assert_eq!(s.apply(Event::Done(Guest::Sell)), []);
    s.says("game_exit_message");
    s.press(Cancel);
    assert_eq!(s.id(), None);
}

#[test]
fn a_new_name_is_another_one_of_three_to_sixteen_letters() {
    let mut s = session();
    let kit = Renamed::Kit(Index::Second);
    assert_eq!(s.ask(rename(kit.clone(), "Scout")), [HEARD, Action::Opened]);
    s.says("profile_rename_label");
    for (text, is_good) in [
        ("Scout", false),
        ("", false),
        ("ab", false),
        ("Лис", true),
        ("0123456789abcdef", true),
        ("0123456789abcdefg", false),
        ("Scout", false),
    ] {
        s.typed(text);
        assert_eq!(s.is_lit(), is_good, "{text}");
    }
    assert_eq!(s.press(Accept), []);
    assert_eq!(s.input(Input::Enter), []);
    s.typed("Sniper");
    let named = |what, name: &str| Action::Rename {
        what,
        name: name.into(),
    };
    assert_eq!(s.input(Input::Enter), [named(kit, "Sniper")]);
    assert_eq!(s.id(), None);

    // An item without a name of its own has none to take away.
    let gun = Renamed::Item {
        item: item(13),
        stock: "AK-74".into(),
    };
    s.ask(rename(gun, ""));
    s.says("change");
    assert!(!s.is_lit());
    assert_eq!(s.input(Input::Escape), []);
    let loadout = Renamed::Loadout(Loadout::ALL[2]);
    s.ask(rename(loadout.clone(), "Night"));
    s.typed("");
    assert_eq!(s.press(Accept), [named(loadout, "")]);
}

/// The answer of the game, from the server's `83 49 03`.
fn checked(s: &mut Session, name: &str, refused: Option<&str>) -> Vec<Done> {
    s.call(
        "handle_nickname_validation",
        &[
            refused.is_none().into(),
            name.into(),
            refused.unwrap_or("").into(),
        ],
    )
}

fn check(s: &Session) -> Check {
    match s.shown().unwrap().body {
        Body::ChangeName(change) => change.check().clone(),
        other => panic!("{other:?}"),
    }
}

fn asks(name: &str) -> Done {
    Action::Call(Call::CheckName(name.into()))
}

#[test]
fn a_players_name_is_checked_a_second_after_the_last_letter() {
    let mut s = session();
    assert_eq!(s.call("set_change_name_cost", &[25_000u32.into()]), []);
    let change = Request::ChangeName {
        name: "Alice".into(),
        price: Silver(25_000),
    };
    assert_eq!(s.ask(change), [HEARD, Action::Opened]);
    s.says("change_name_label");
    assert_eq!(check(&s), Check::Own);
    assert_eq!(s.wait(5_000), []);
    s.typed("Al");
    assert_eq!(s.wait(900), []);
    s.typed("Ali");
    assert_eq!(s.wait(900), []);
    assert_eq!(s.wait(100), [asks("Ali")]);
    assert_eq!(s.wait(500), []);
    // Refused, and the button stays grey.
    assert_eq!(checked(&mut s, "Ali", Some("Already taken")), []);
    assert_eq!(check(&s), Check::Bad("Already taken".into()));
    assert_eq!(s.input(Input::Enter), []);
    // An answer on the name before says nothing of this one.
    s.typed("Alisa");
    checked(&mut s, "Ali", None);
    assert!(!s.is_lit());
    assert_eq!(s.wait(1_000), [asks("Alisa")]);
    checked(&mut s, "Alisa", None);
    assert_eq!(check(&s), Check::Good);
    assert_eq!(s.wait(10_000), []);
    // The silver may go while it is open.
    s.near.silver = Silver(24_999);
    assert_eq!(s.press(Accept), []);
    assert!(!s.is_lit());
    s.near.silver = Silver(25_000);
    assert!(s.is_lit());
    let changed = Action::Call(Call::ChangeName("Alisa".into()));
    assert_eq!(s.press(Accept), [changed]);
    assert_eq!(s.id(), None);
    // The server's word on that is a box like any other.
    assert_eq!(checked(&mut s, "Alisa", None), []);
    assert_eq!(s.tell("The name was not changed"), [Action::Opened]);
}

#[test]
fn a_check_without_an_answer_ends_its_wait() {
    let mut s = session();
    s.ask(Request::ChangeName {
        name: "Alice".into(),
        price: Silver(25_000),
    });
    s.typed("Alisa");
    assert_eq!(s.wait(1_000), [asks("Alisa")]);
    s.wait(5_999);
    assert!(matches!(check(&s), Check::Asked { .. }));
    s.wait(1);
    assert_eq!(check(&s), Check::Silent);
    checked(&mut s, "Alisa", None);
    assert!(s.is_lit());
    // Typed back to the own name there is nothing to ask or to change.
    s.typed("Alice");
    assert_eq!(s.wait(1_000), []);
    checked(&mut s, "Alice", None);
    assert_eq!(check(&s), Check::Own);
    // The check goes on under another box, and ends with its own.
    s.typed("Fox");
    s.ask(exit());
    assert_eq!(s.wait(1_000), [asks("Fox")]);
    s.press(Cancel);
    s.typed("Foxy");
    assert_eq!(s.input(Input::Escape), []);
    assert_eq!(s.wait(1_000), []);
}

#[test]
fn the_daily_bonus_is_shown_as_it_was_told_last() {
    let mut s = session();
    let show = |s: &mut Session| s.call("show_daily_reward_window", &[]);
    assert_eq!(show(&mut s), []);
    let told = |s: &mut Session, day: u32| {
        let rows = [3u32, 1].map(|progress| object([("progress", progress.into())]));
        let row = object([
            ("current_day", day.into()),
            ("completed", false.into()),
            ("data", Value::List(rows.to_vec())),
        ]);
        s.call("set_daily_bonus_data", &[row])
    };
    let day = |s: &Session| match s.shown().unwrap().body {
        Body::DailyBonus(bonus) => bonus.day.get(),
        other => panic!("{other:?}"),
    };
    assert_eq!(told(&mut s, 1), []);
    assert_eq!(show(&mut s), [HEARD, Action::Opened]);
    // The next one takes its place.
    told(&mut s, 2);
    assert_eq!(day(&s), 1);
    show(&mut s);
    assert_eq!(day(&s), 2);
    assert_eq!(s.input(Input::Enter), []);
    assert_eq!(s.id(), None);
    show(&mut s);
    assert_eq!(s.press(Cancel), []);
    assert_eq!(s.id(), None);
}

#[test]
fn an_invitation_is_answered_or_put_away() {
    let mut s = session();
    let answer = |accept| Action::AnswerInvite {
        id: MessageId(41),
        accept,
    };
    for (input, done) in [
        (Input::Press(Accept), vec![answer(true)]),
        (Input::Enter, vec![answer(true)]),
        (Input::Press(Cancel), vec![answer(false)]),
        (Input::Press(PutAway), vec![]),
        (Input::Escape, vec![]),
    ] {
        assert_eq!(s.ask(invite(Group::Squad)), [HEARD, Action::Opened]);
        assert_eq!(s.input(input), done);
        assert_eq!(s.id(), None);
    }
    // In a squad there is no going into another, by Enter neither.
    s.ask(invite(Group::Squad));
    assert!(s.is_lit());
    s.near.squad = squad(Some(Lead::Mine));
    assert!(!s.is_lit());
    assert_eq!(s.input(Input::Enter), []);
    assert_eq!(s.press(Cancel), [answer(false)]);
    s.ask(invite(Group::Clan));
    assert!(s.is_lit());
    s.near.clan = Standing::Member;
    assert!(!s.is_lit());
}

#[test]
fn a_new_rank_leads_to_the_good_that_is_chosen() {
    let rank = |faction| NewRank {
        faction,
        rank: 2,
        text: "New goods are open to you".into(),
    };
    let request = |faction, goods: &[u16]| Request::Rank {
        rank: rank(faction),
        goods: goods.iter().map(|&good| dict(good)).collect(),
    };
    let shop = |faction, good: Option<u16>| Action::Shop {
        faction,
        item: good.map(dict),
    };
    let mut s = session();
    s.ask(request(Faction::Scavengers, &[69, 363, 801]));
    // Two at once are two boxes. The same one, by its line, stays one.
    assert_eq!(s.ask(request(Faction::Border, &[])), [HEARD]);
    assert_eq!(s.ask(request(Faction::Border, &[])), [HEARD]);
    let steps = [
        Goods::Previous,
        Goods::Next,
        Goods::Next,
        Goods::Next,
        Goods::Previous,
        Goods::At(3),
    ];
    for goods in steps {
        assert_eq!(s.input(Input::Goods(goods)), []);
    }
    assert_eq!(
        s.press(Accept),
        [shop(Faction::Scavengers, Some(363)), Action::Opened]
    );
    assert_eq!(s.input(Input::Enter), [shop(Faction::Border, None)]);
    assert_eq!(s.id(), None);
    s.ask(request(Faction::Border, &[69]));
    assert_eq!(s.input(Input::Escape), []);
}

/// The prompt's state and its box, as the shell joins them.
struct Watching {
    s: Session,
    notices: Notifications,
}

impl Watching {
    /// What happened to the notifications, and the box then.
    fn told(&mut self, event: notifications::event::Event) -> Vec<Done> {
        self.notices.apply(event, self.s.near.now);
        self.s.apply(Event::Replay(self.notices.prompt()))
    }

    fn replay(&mut self, replay: Replay) -> Vec<Done> {
        let id = MatchId(42);
        self.told(notifications::event::Event::Told(Notified::Replay {
            id,
            replay,
        }))
    }

    fn input(&mut self, input: notifications::event::Input) -> Vec<Done> {
        self.told(notifications::event::Event::Input(input))
    }
}

#[test]
fn the_replay_prompt_is_the_notifications_state() {
    use notifications::event::Input as Notice;
    let new = [HEARD, Action::Opened];
    let mut w = Watching {
        s: session(),
        notices: Notifications::new(),
    };
    assert_eq!(w.input(Notice::Watch(MatchId(42))), new);
    w.s.says("st_srp_replay_asking");
    let close = Button {
        label: Label::Key("st_srp_replay_close"),
        lit: true,
    };
    let alone = Buttons {
        accept: None,
        cancel: Some(close),
    };
    assert_eq!(w.s.buttons(), alone);

    // Its numbers move in the same box. Another text is a new one.
    w.s.near.now += Duration::from_millis(2_900);
    assert_eq!(w.replay(Replay::Preparing(NonZeroU64::new(3))), new);
    let id = w.s.id();
    let number = |number: &str| Words::Said(number.into());
    let made = |line, numbers| {
        Some(Words::Filled(
            "st_srp_replay_being_made",
            vec![Words::Filled(line, numbers)],
        ))
    };
    let place = "st_srp_replay_place_in_line";
    assert_eq!(w.s.words(), made(place, vec![number("3"), number("2")]));
    w.s.near.now += Duration::from_secs(1);
    assert_eq!(w.replay(Replay::Preparing(NonZeroU64::new(1))), []);
    assert_eq!(
        w.s.words(),
        made("st_srp_replay_made_now", vec![number("3")])
    );
    assert_eq!(w.replay(Replay::Preparing(None)), []);
    assert_eq!(
        w.s.words(),
        made("st_srp_replay_waiting", vec![number("3")])
    );
    assert_eq!(w.s.id(), id);

    assert_eq!(w.replay(Replay::Ready(4_404_019)), new);
    let size = Words::Filled("st_srp_replay_size", vec![number("4"), number("2")]);
    assert_eq!(
        w.s.words(),
        Some(Words::Filled("st_srp_replay_ready_size", vec![size]))
    );
    assert_eq!(
        w.s.buttons().accept.map(|button| button.label),
        Some(Label::Key("st_srp_replay_download"))
    );
    assert_eq!(w.s.press(Accept), [Action::AcceptReplay]);
    assert_eq!(w.input(Notice::Accept), new);
    w.s.says("st_srp_replay_starting");
    assert_eq!(w.s.input(Input::Escape), [Action::CloseReplay]);
    assert_eq!(w.input(Notice::ClosePrompt), []);
    assert_eq!(w.s.id(), None);

    // Enter closes a prompt that has nothing to accept.
    w.input(Notice::Watch(MatchId(42)));
    assert_eq!(w.replay(Replay::Not(NoReplay::Busy)), new);
    w.s.says("st_srp_replay_busy");
    assert_eq!(w.s.input(Input::Enter), [Action::AcceptReplay]);
    assert_eq!(w.input(Notice::Accept), []);
    assert_eq!(w.s.id(), None);

    // A match takes the prompt with its box.
    w.input(Notice::Watch(MatchId(42)));
    assert_eq!(w.s.apply(Event::Match), [Action::CloseReplay]);
}

#[test]
fn each_end_of_a_replay_has_its_text() {
    let mut s = session();
    let refused = |why| Prompt::Ended(Ending::Refused(why));
    for (prompt, text) in [
        (Prompt::Ready { bytes: 0 }, "st_srp_replay_ready"),
        (Prompt::Ready { bytes: 1 }, "st_srp_replay_ready_size"),
        (Prompt::Ended(Ending::NoAnswer), "st_srp_replay_no_answer"),
        (
            Prompt::Ended(Ending::StillBeingMade),
            "st_srp_replay_still_preparing",
        ),
        (refused(NoReplay::NotRecorded), "st_srp_replay_not_recorded"),
        (refused(NoReplay::Gone), "st_srp_replay_gone"),
        (refused(NoReplay::NotYours), "st_srp_replay_not_yours"),
        (refused(NoReplay::OldGame), "st_srp_replay_old_game"),
        (
            refused(NoReplay::Incompatible),
            "st_srp_replay_incompatible",
        ),
        (refused(NoReplay::Failed), "st_srp_replay_failed"),
        (refused(NoReplay::Off), "st_srp_replay_off"),
    ] {
        s.apply(Event::Replay(Some(prompt)));
        s.says(text);
    }
}

#[test]
fn the_ranges_launch_has_one_button() {
    fn told(s: &mut Session, action: range::Action<'_>) -> Vec<Done> {
        s.apply(Event::Range(match action {
            range::Action::Ask(_) => Some(Range::Preparing),
            range::Action::Explain(why) => Some(Range::Ended(why)),
            range::Action::Close => None,
            other => panic!("{other:?}"),
        }))
    }
    let launch = Launch::default();
    let start = range::Event::Start(range::Request::parse("SR1;363;13").unwrap());
    let mut s = session();
    let now = s.near.now;
    let new = [HEARD, Action::Opened];
    assert_eq!(told(&mut s, launch.dispatch(start, now)), new);
    s.says("st_srp_range_preparing");
    let button = |s: &Session| (s.buttons().accept, s.buttons().cancel.unwrap().label);
    assert_eq!(button(&s), (None, Label::Capitals("cancel")));
    assert_eq!(s.input(Input::Escape), [Action::CancelRange]);
    assert_eq!(s.id(), None);
    let cancelled = launch.dispatch(range::Event::Cancel, now);
    assert_eq!(told(&mut s, cancelled), []);

    told(&mut s, launch.dispatch(start, now));
    let refused = range::Answer::parse("R1;no;5").unwrap();
    let ended = launch.dispatch(range::Event::Reply(refused), now);
    assert_eq!(told(&mut s, ended), new);
    s.says("st_srp_range_refused_host");
    assert_eq!(button(&s), (None, Label::Key("close")));
    assert_eq!(s.input(Input::Enter), [Action::CancelRange]);
    let nothing = launch.dispatch(range::Event::Cancel, now);
    assert_eq!(nothing, range::Action::Ignore);
    assert_eq!(s.id(), None);
}

/// Where a box has a second button, its Cancel, and which close on what.
#[test]
fn each_box_has_its_own_buttons() {
    use Label::{Capitals, Key, Ok, Open};
    let labels = |s: &Session| {
        let Buttons { accept, cancel } = s.buttons();
        [accept, cancel].map(|button| button.map(|button| button.label))
    };
    let mut s = session();
    let shown = |s: &mut Session, request| {
        s.ask(request);
        let labels = labels(s);
        s.press(Cancel);
        assert_eq!(s.id(), None);
        labels
    };
    let sale = Request::Question(Question {
        text: Words::Filled(
            "st_srp_inventory_sell_duplicates_ask",
            vec![Words::Said("4".into())],
        ),
        silver: Some(Silver(1_200)),
        yes: Key("sell"),
        no: Capitals("cancel"),
        on_yes: Then::Exit,
        on_no: None,
    });
    let change = Request::ChangeName {
        name: "Alice".into(),
        price: Silver(25_000),
    };
    let level = Request::Level(NewLevel {
        level: Level(14),
        silver: None,
    });
    let rank = Request::Rank {
        rank: NewRank {
            faction: Faction::Border,
            rank: 1,
            text: "A new rank".into(),
        },
        goods: vec![],
    };
    for (request, yes, no) in [
        (sale, Key("sell"), Capitals("cancel")),
        (
            rename(Renamed::Kit(Index::First), "Kit"),
            Key("ok"),
            Key("cancel"),
        ),
        (change, Key("change"), Key("cancel")),
        (invite(Group::ClanTeam), Key("confirm"), Key("cancel")),
        (rank, Key("goto_shop"), Key("close")),
        (level, Open("character"), Key("close")),
    ] {
        assert_eq!(shown(&mut s, request), [Some(yes), Some(no)]);
    }
    s.system(RANK_UP, "ask_system_message", "Promote?");
    assert_eq!(labels(&s), [Some(Capitals("ok")), Some(Capitals("cancel"))]);
    s.press(Cancel);
    // A plain text has no Cancel to press.
    s.tell("Not signed in");
    assert_eq!(labels(&s), [Some(Ok), None]);
    assert_eq!(s.press(Cancel), []);
    s.typed("no field");
    s.input(Input::Goods(Goods::Next));
    s.says("Not signed in");
}
