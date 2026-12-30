//! Whole sessions. Before the kits of a player come the names of the things
//! in them, then the skills (`gear.rs`, `send_gear`).
use super::super::action::{Action, Sound};
use super::super::ids::{AccountId, BranchId, SkillId};
use super::super::message::{Message as Told, tests::answer};
use super::super::players::message::Place;
use super::super::rooms::event::Who;
use super::super::skills::board::Counter;
use super::super::skills::event::Event as ToSkills;
use super::super::skills::state::Skills;
use super::super::wire::tests::{object, with};
use super::action::Action as Call;
use super::event::{Event, Input};
use super::message::tests::kit;
use super::state::{Beside, Information, PlayerInfo, Window};
use crate::Value;
use std::time::Duration;
use ui_model::slots::Slot;

const SKILLS: &[&str] = &["G1;3", "101.5,102.3", "201.1"];

struct Session {
    info: PlayerInfo,
    now: Duration,
}

fn who(name: &str, place: u32) -> Who {
    Who {
        name: name.to_owned(),
        kits: Call::Ranked(Place::at(place - 1)),
    }
}

fn asked(place: u32) -> Vec<Action> {
    vec![Action::PlayerInfo(Call::Ranked(Place::at(place - 1)))]
}

fn opened() -> Vec<Action> {
    vec![Action::Sound(Sound::Message)]
}

impl Session {
    fn new() -> Self {
        Self {
            info: PlayerInfo::new(),
            now: Duration::from_secs(100),
        }
    }

    fn event(&mut self, event: Event) -> Vec<Action> {
        self.info.apply(event, self.now)
    }

    fn ask(&mut self, name: &str, place: u32) -> Vec<Action> {
        self.event(Event::Ask(who(name, place)))
    }

    fn does(&mut self, input: Input) {
        assert_eq!(self.event(Event::Input(input)), []);
    }

    fn after(&mut self, milliseconds: u64) -> Vec<Action> {
        self.now += Duration::from_millis(milliseconds);
        self.event(Event::Clock)
    }

    /// By the lobby's router, as every call comes.
    fn told(&mut self, message: Told) -> Vec<Action> {
        match message {
            Told::PlayerInfo(message) => self.event(Event::Told(message)),
            other => panic!("{other:?}"),
        }
    }

    /// What our server says of an account: a name for each kit's first gun.
    fn before(&mut self, names: &[&str]) {
        let head = (2_094_000_001, "N2;0;1");
        let slot = |kit: u32| (kit << 8) | Slot::Weapon1 as u32;
        let names = (0..).zip(names).map(|(kit, name)| (slot(kit), *name));
        let row = |(place, line): (u32, &str)| {
            object([("place", place.into()), ("nickname", line.into())])
        };
        let rows = std::iter::once(head).chain(names).map(row).collect();
        let message = Told::parse("ranking_set_data", &[Value::List(rows)]);
        assert_eq!(self.told(message.unwrap()), []);
        assert_eq!(self.told(answer(2_097_600_000, SKILLS).unwrap()), []);
    }

    fn kits(&mut self, names: &[&str]) -> Vec<Action> {
        let named = |name: &&str| with(&kit(), "name", Some((*name).into()));
        let kits = Value::List(names.iter().map(named).collect());
        self.told(Told::parse("fill_victory_screen_player", &[kits]).unwrap())
    }

    fn shown(&self) -> &Information {
        match self.info.window() {
            Window::Shown(information) => information,
            other => panic!("{other:?}"),
        }
    }

    fn is_closed(&self) -> bool {
        self.info.window() == Window::Closed
    }
}

/// A skill of each of two trees.
fn trees() -> Skills {
    let skill = |id: u32| {
        object([
            ("id", id.into()),
            ("branch", (id / 100 - 1).into()),
            ("branch_points", 0u32.into()),
            ("max_value", 5u32.into()),
            ("name", format!("Skill {id}").into()),
            ("description_2", Value::List(vec!["".into()])),
            ("icon", 1u32.into()),
            ("column", (id % 100).into()),
            ("row", 1u32.into()),
            ("antiskills", Value::List(vec![])),
        ])
    };
    let mut skills = Skills::new();
    let rows = Value::List([101, 102, 201].map(skill).into());
    let Ok(Told::Skills(tree)) = Told::parse("fill_skills_properties", &[rows]) else {
        panic!()
    };
    skills.apply(ToSkills::Game(tree), Duration::ZERO);
    skills
}

#[test]
fn an_answer_opens_the_window_of_who_was_asked_for() {
    let mut session = Session::new();
    assert_eq!(session.ask("Wolf", 4), asked(4));
    assert_eq!(session.info.window(), Window::Waiting(&who("Wolf", 4)));
    session.before(&["Old Faithful", "Second"]);
    assert_eq!(session.kits(&["Kit 1", "Kit 2"]), opened());
    let shown = session.shown();
    assert_eq!((&*shown.name, shown.kits().len()), ("Wolf", 2));
    let shows = |session: &Session| {
        let shown = session.shown();
        let name = shown.name_in(Slot::Weapon1).map(str::to_owned);
        (shown.chosen(), shown.kit().name.clone(), name)
    };
    let first = (0, "Kit 1".to_owned(), Some("Old Faithful".to_owned()));
    assert_eq!(shows(&session), first);
    assert_eq!(session.shown().name_in(Slot::Weapon2), None);
    session.does(Input::Kit(1));
    let second = (1, "Kit 2".to_owned(), Some("Second".to_owned()));
    assert_eq!(shows(&session), second);
    session.does(Input::Kit(2));
    assert_eq!(shows(&session), second);
    session.does(Input::Close);
    assert!(session.is_closed());

    // What was told of one player is not the next one's.
    session.ask("Bot", 5);
    session.kits(&["Kit 1"]);
    assert_eq!(session.shown().name_in(Slot::Weapon1), None);
    assert_eq!(session.shown().skills, None);
}

#[test]
fn the_skills_stand_beside_the_window() {
    let mut session = Session::new();
    session.ask("Wolf", 4);
    session.before(&[]);
    session.kits(&["Kit 1"]);
    let skills = |session: &Session| session.shown().skills.clone().unwrap();
    assert_eq!(skills(&session).beside, Beside::Hidden);
    session.does(Input::Branch(BranchId(1)));
    session.does(Input::Skills);
    let shown = skills(&session);
    assert_eq!((shown.beside, shown.branch), (Beside::Shown, BranchId(1)));
    let trees = trees();
    let board = shown.board(&trees).unwrap();
    assert_eq!(board.counter(), Counter::Spent(9));
    assert_eq!(board.spent(BranchId(1)), 1);
    assert!(board.standing(SkillId(103)).is_none());
    session.does(Input::Skills);
    assert_eq!(skills(&session).beside, Beside::Hidden);
    // Not of the trees the game told: no button.
    assert!(shown.board(&Skills::new()).is_none());
}

#[test]
fn one_ask_is_on_its_way_at_a_time() {
    let mut session = Session::new();
    assert_eq!(session.ask("Wolf", 4), asked(4));
    assert_eq!(session.ask("Fox", 5), []);
    assert_eq!(session.ask("Bear", 6), []);
    assert_eq!(session.info.window(), Window::Waiting(&who("Bear", 6)));
    // The wolf's answer: nobody waits for it any more.
    session.before(&["Fang"]);
    assert_eq!(session.kits(&["Kit 1"]), asked(6));
    assert_eq!(session.kits(&["Kit 1"]), opened());
    let shown = session.shown();
    assert_eq!((&*shown.name, shown.name_in(Slot::Weapon1)), ("Bear", None));
    // One that nobody asked for.
    assert_eq!(session.kits(&["Kit 9"]), []);
    assert_eq!(session.shown().kit().name, "Kit 1");
}

#[test]
fn an_ask_without_an_answer_is_given_up_after_three_seconds() {
    let mut session = Session::new();
    session.ask("Gone", 4);
    assert_eq!(session.after(2_999), []);
    assert!(!session.is_closed());
    assert_eq!(session.after(1), []);
    assert!(session.is_closed());
    assert_eq!(session.kits(&["Kit 1"]), []);
    assert!(session.is_closed());

    // The next goes once that one is given up, and has three of its own.
    session.ask("Gone", 4);
    session.after(1_000);
    assert_eq!(session.ask("Fox", 5), []);
    assert_eq!(session.after(2_000), asked(5));
    assert_eq!(session.after(2_999), []);
    assert_eq!(session.kits(&["Kit 1"]), opened());

    // A player without a kit has no window.
    session.does(Input::Close);
    session.ask("Bare", 6);
    assert_eq!(session.kits(&[]), []);
    assert!(session.is_closed());
}

#[test]
fn the_results_take_the_place_an_ask_was_made_from() {
    let mut session = Session::new();
    let member = Who {
        name: "Mate".to_owned(),
        kits: Call::Member(AccountId(77)),
    };
    let ask = session.event(Event::Ask(member));
    assert_eq!(ask, [Action::PlayerInfo(Call::Member(AccountId(77)))]);
    assert_eq!(session.event(Event::Results), []);
    assert!(session.is_closed());
    // The results ask before that answer has come.
    assert_eq!(session.ask("Rival", 4), []);
    assert_eq!(session.kits(&["Kit 1"]), asked(4));
    assert_eq!(session.kits(&["Kit 1"]), opened());
    assert_eq!(session.shown().name, "Rival");
    // A window that is open waits under them, as every dialog.
    assert_eq!(session.event(Event::Results), []);
    assert_eq!(session.shown().name, "Rival");
}
