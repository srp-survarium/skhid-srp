//! Whole sessions. The calls come in the order the game makes them of each
//! message of the server (`read_clan_info` 0x271FD0), with the names and
//! numbers of the server's own tests (`clan_tests.rs`) and the live prices.
use super::super::ids::{AccountId, Silver};
use super::super::message::Message;
use super::super::player_menu::ClanInvites;
use super::super::wire::tests::object;
use super::super::{account, dialogs};
use super::action::{Action as Call, Line, Right, Team as Act};
use super::event::{Action, Deed, Event, Input, Page, Refusal};
use super::founding::{Check, Field, Missing, Part};
use super::member::Clan;
use super::message::{RankId, RankName, Rights};
use super::ranks::Office;
use super::settings::Settings;
use super::state::{Membership, Place};
use crate::Value;

const PRICE: u32 = 50_000;
const PLAYERS: u32 = 5;
const MOST_MEMBERS: u32 = 30;

const EVERY_RIGHT: u8 = 0x1F;
const INVITE: u8 = 0x10;
const KICK: u8 = 0x08;
const CHANGE_RANKS: u8 = 0x04;
const DAILY: u8 = 0x02;

const ACCEPTED: u32 = 0;
const REFUSED: u32 = 1;
const WAITING: u32 = 2;

fn id(name: &str) -> AccountId {
    let place = ["Alice", "Bob", "Eve", "Dave"]
        .iter()
        .position(|n| *n == name);
    AccountId(1001 + place.unwrap() as u32)
}

fn call(call: Call) -> Vec<Action> {
    vec![Action::Call(call)]
}

fn no(refusal: Refusal) -> Vec<Action> {
    vec![Action::Refused(refusal)]
}

fn text(text: &str) -> String {
    text.to_owned()
}

/// The five rights as a rank's byte has them.
fn rights(bits: u8) -> [(&'static str, Value); 5] {
    [
        ("invite_permission", (bits & INVITE != 0).into()),
        ("kick_permission", (bits & KICK != 0).into()),
        ("change_rank_permission", (bits & CHANGE_RANKS != 0).into()),
        ("daily_message_permission", (bits & DAILY != 0).into()),
        ("battle_commander_permission", (bits & 1 != 0).into()),
    ]
}

/// The player's window, and the clan as the server has it.
struct Session {
    own: Membership,
    me: &'static str,
    /// With the places of their ranks.
    members: Vec<(&'static str, usize)>,
    /// Names, rights, and whether it is a default one.
    ranks: Vec<(String, u8, bool)>,
}

impl Session {
    /// Signed in, in no clan: the server says nothing of one.
    fn new(me: &'static str) -> Self {
        let default = [
            ("commander", EVERY_RIGHT),
            ("assistant", EVERY_RIGHT),
            ("warlord", INVITE | 1),
            ("soldier", 0),
        ];
        let mut session = Self {
            own: Membership::default(),
            me,
            members: vec![("Alice", 0), ("Bob", 1), ("Eve", 3), ("Dave", 3)],
            ranks: default.map(|(name, bits)| (text(name), bits, true)).into(),
        };
        session.told("set_clan_creation_cost", vec![PRICE.into()]);
        session.told("set_account_name", vec![me.into()]);
        session
    }

    /// A member of the clan of four, from the sign-in.
    fn of_clan(me: &'static str) -> Self {
        let mut session = Self::new(me);
        session.registered();
        session
    }

    /// By the lobby's router, as every call comes.
    fn told(&mut self, name: &str, args: Vec<Value>) -> Vec<Action> {
        let event = match Message::parse(name, &args).unwrap() {
            Message::Clan(message) => Event::Game(message),
            Message::Account(account::message::Message::Name(name)) => Event::Account(name),
            Message::Dialogs(dialogs::message::Message::Tell { id: None, .. }) => Event::Notice,
            other => panic!("{other:?}"),
        };
        self.own.apply(event)
    }

    fn does(&mut self, input: Input) -> Vec<Action> {
        // What a button says before is what a press does.
        let may = self.own.may(&input);
        let done = self.own.apply(Event::Input(input));
        match may {
            Ok(()) => assert!(!done.iter().any(|did| matches!(did, Action::Refused(_)))),
            Err(refusal) => assert_eq!(done, no(refusal)),
        }
        done
    }

    /// The box of a refusal.
    fn denied(&mut self, text: &str) {
        let args = vec![0u32.into(), "debug".into(), text.into()];
        assert_eq!(self.told("show_system_message", args), vec![]);
    }

    fn standing(&mut self, state: u32) {
        self.told("set_clan_window_state", vec![state.into()]);
    }

    /// In no clan, also the answer to the window's opening.
    fn none(&mut self) {
        self.standing(0);
        self.told("set_clan_name", vec!["".into(), "".into()]);
        self.told("set_clan_ready_players", vec![0u32.into(), PLAYERS.into()]);
        self.told("set_clan_players_list", vec![Value::List(vec![])]);
        self.told("set_clan_registration_paid", vec![false.into()]);
        self.told("set_clan_creation_money_collected", vec![0u32.into()]);
        self.told("set_clan_daily_message", vec!["".into()]);
        self.told("set_clan_creation_enabled", vec![false.into()]);
    }

    /// The registration as it is now.
    fn registering(&mut self, state: u32, people: &[(&str, u32)], money: u32) {
        self.standing(state);
        let row = |&(name, status): &(&str, u32)| {
            object([("name", name.into()), ("status", status.into())])
        };
        let rows = people.iter().map(row).collect();
        self.told("set_clan_players_list", vec![Value::List(rows)]);
        let ready = people.iter().filter(|(_, status)| *status == ACCEPTED);
        let ready = ready.count() as u32;
        let counts = vec![ready.into(), PLAYERS.into()];
        self.told("set_clan_ready_players", counts);
        let paid = money >= PRICE;
        self.told("set_clan_registration_paid", vec![paid.into()]);
        self.told("set_clan_creation_money_collected", vec![money.into()]);
        let enabled = paid && ready >= PLAYERS;
        self.told("set_clan_creation_enabled", vec![enabled.into()]);
        self.told("set_clan_name", vec!["Stalkers".into(), "STK".into()]);
        // The game's own word on Register is what is `missing`.
        assert_eq!(enabled, self.own.missing().is_empty());
    }

    fn state(&self) -> u32 {
        match self.members.iter().find(|(name, _)| *name == self.me) {
            Some((_, 0)) => 4,
            _ => 3,
        }
    }

    fn own_rank(&self) -> usize {
        let own = self.members.iter().find(|(name, _)| *name == self.me);
        own.unwrap().1
    }

    fn tell_people(&mut self) {
        self.members.sort_by_key(|(_, rank)| *rank);
        let row = |&(name, rank): &(&'static str, usize)| {
            let (rank, _, default) = &self.ranks[rank];
            object([
                ("name", name.into()),
                ("id", id(name).0.into()),
                ("rank", rank.as_str().into()),
                ("default_rank", (*default).into()),
                ("level", 20u32.into()),
                ("status", "online".into()),
                ("online", (name != "Dave").into()),
            ])
        };
        let rows = self.members.iter().map(row).collect();
        self.told("set_clan_players_list", vec![Value::List(rows)]);
    }

    fn tell_ranks(&mut self) {
        let row = |(place, (name, bits, default)): (usize, &(String, u8, bool))| {
            let mut row = std::collections::BTreeMap::from([
                (text("id"), (place as u32).into()),
                (text("name"), name.as_str().into()),
                (text("default"), (*default).into()),
            ]);
            row.extend(rights(*bits).map(|(name, on)| (text(name), on)));
            Value::Object(row)
        };
        let rows = self.ranks.iter().enumerate().map(row).collect();
        let room = self.ranks.len() < 10;
        self.told("set_clan_ranks", vec![Value::List(rows), room.into()]);
    }

    fn tell_rights(&mut self) {
        let bits = self.ranks[self.own_rank()].1;
        let rights = object(rights(bits));
        self.told("set_clan_manage_permissions", vec![rights]);
    }

    /// The whole clan: to who comes to it, and when its leader changes.
    fn registered(&mut self) {
        self.standing(self.state());
        self.tell_people();
        self.tell_ranks();
        self.tell_rights();
        let progress = [0, 10_000, 0, MOST_MEMBERS, 1u32];
        self.told("set_clan_progress", progress.map(Value::from).into());
        self.told("set_clan_name", vec!["Stalkers".into(), "STK".into()]);
    }

    /// The members alone.
    fn members(&mut self) {
        self.standing(self.state());
        self.tell_people();
        self.tell_rights();
    }

    /// The ranks alone.
    fn ranks(&mut self) {
        self.tell_ranks();
        self.tell_rights();
    }

    fn rank_of(&mut self, name: &str, rank: usize) {
        let row = self.members.iter_mut().find(|(of, _)| *of == name);
        row.unwrap().1 = rank;
    }

    fn clan(&self) -> &Clan {
        match self.own.place() {
            Place::In(clan) => clan,
            other => panic!("{other:?}"),
        }
    }

    fn settings(&self) -> &Settings {
        self.clan().settings().unwrap()
    }

    /// The name of the member whose row is lit.
    fn chosen(&self) -> &str {
        &self.clan().roster.chosen().unwrap().name
    }

    fn choose(&mut self, name: &str) {
        assert_eq!(self.does(Input::Choose(id(name))), vec![]);
    }

    /// The number of the rank whose row is lit.
    fn chosen_rank(&self) -> Option<u32> {
        let rank = self.settings().chosen(&self.clan().ranks);
        rank.map(|rank| rank.id.0)
    }

    /// Whether the lit rank's check box is ticked.
    fn ticked(&self, right: Right) -> bool {
        let rank = self.settings().chosen(&self.clan().ranks).unwrap();
        self.settings().allows(rank, right)
    }

    fn typed(&mut self, name: &str, tag: &str) {
        let name = Input::Name(text(name));
        let tag = Input::Tag(text(tag));
        assert_eq!(self.does(name).len() + self.does(tag).len(), 2);
    }

    fn name_checked(&mut self, name: &str, why: Option<&str>) {
        let args = vec![
            why.is_none().into(),
            name.into(),
            why.unwrap_or_default().into(),
        ];
        self.told("handle_clan_name_validation", args);
    }

    fn tag_checked(&mut self, tag: &str) {
        let args = vec![true.into(), tag.into(), "".into()];
        self.told("handle_clan_abbreviation_validation", args);
    }
}

// Founding.

#[test]
fn a_lobby_that_was_told_nothing_asks_as_its_window_opens() {
    let mut alice = Session::new("Alice");
    assert_eq!(alice.own.place(), &Place::Unknown);
    // An invite may come before the window was ever opened.
    assert!(alice.own.may_join());
    assert_eq!(
        alice.does(Input::Name(text("Stalkers"))),
        no(Refusal::OutOfPlace)
    );
    assert_eq!(alice.does(Input::Open), call(Call::Opened));
    alice.none();
    assert!(matches!(alice.own.place(), Place::None(_)));
    assert_eq!(alice.own.terms().price, Silver(PRICE));
    assert_eq!(alice.own.terms().players, PLAYERS);
    assert_eq!(alice.own.missing(), [Missing::Name, Missing::Tag]);
    assert_eq!(alice.own.tag(), None);
    assert_eq!(alice.does(Input::Leave), no(Refusal::OutOfPlace));
}

#[test]
fn a_name_is_asked_about_at_every_change_and_only_its_last_answer_counts() {
    let mut alice = Session::new("Alice");
    alice.none();
    let name = |session: &Session| match session.own.place() {
        Place::None(form) => form.name.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(name(&alice), Field::Untouched);
    for typed in ["St", "Stalkers"] {
        let asked = alice.does(Input::Name(text(typed)));
        assert_eq!(asked, call(Call::CheckName(text(typed))));
    }
    // The answer about the text before.
    alice.name_checked("St", Some("The name is too short"));
    let is = |check| Field::Typed {
        text: text("Stalkers"),
        check,
    };
    assert_eq!(name(&alice), is(Check::Asked));
    let taken = "This name is already reserved.";
    alice.name_checked("Stalkers", Some(taken));
    assert_eq!(name(&alice), is(Check::Bad(text(taken))));

    alice.does(Input::Tag(text("STK")));
    alice.tag_checked("STK");
    assert_eq!(alice.own.missing(), [Missing::Name]);
    assert_eq!(alice.does(Input::Reserve), no(Refusal::Incomplete));

    // Emptied: the game answers itself, before the server hears of it.
    assert_eq!(
        alice.does(Input::Name(text(""))),
        call(Call::CheckName(text("")))
    );
    alice.told("set_clan_reservation_enabled", vec![false.into()]);
    alice.name_checked("", Some("Enter clan name"));
    assert_eq!(alice.own.missing(), [Missing::Name]);
}

#[test]
fn both_names_good_are_reserved_and_a_refusal_leaves_them_typed() {
    let mut alice = Session::new("Alice");
    alice.none();
    alice.typed("Stalkers", "STK");
    alice.name_checked("Stalkers", None);
    alice.told("set_clan_reservation_enabled", vec![true.into()]);
    alice.tag_checked("STK");
    let reserve = || {
        call(Call::Reserve {
            name: text("Stalkers"),
            tag: text("STK"),
        })
    };
    assert_eq!(alice.does(Input::Reserve), reserve());
    assert!(matches!(alice.own.place(), Place::Reserving(_)));
    // Another was faster.
    alice.denied("Error reserving a name.");
    assert!(matches!(alice.own.place(), Place::None(_)));
    assert_eq!(alice.does(Input::Reserve), reserve());
    // The game may have dropped it: it can be pressed again.
    assert_eq!(alice.does(Input::Reserve), reserve());
    assert!(matches!(alice.own.place(), Place::Reserving(_)));
    // Another name ends the wait.
    alice.does(Input::Tag(text("STL")));
    assert!(matches!(alice.own.place(), Place::None(_)));
    assert_eq!(alice.own.missing(), [Missing::Tag]);
    alice.tag_checked("STL");
    alice.does(Input::Reserve);
    alice.registering(1, &[("Alice", ACCEPTED)], 0);
    let Place::Founding(founding) = alice.own.place() else {
        panic!()
    };
    assert_eq!(founding.part, Part::Founder);
    assert_eq!((&*founding.name, &*founding.tag), ("Stalkers", "STK"));
    // It is no clan yet.
    assert_eq!(alice.own.tag(), None);
    assert!(!alice.own.may_join());
}

#[test]
fn the_window_opened_again_starts_the_form_over() {
    let mut alice = Session::new("Alice");
    alice.none();
    alice.typed("Stalkers", "STK");
    alice.name_checked("Stalkers", None);
    assert_eq!(alice.does(Input::Open), call(Call::Opened));
    alice.none();
    assert_eq!(alice.own.missing(), [Missing::Name, Missing::Tag]);
}

#[test]
fn a_clan_is_registered_once_it_is_paid_and_enough_agreed() {
    let mut alice = Session::new("Alice");
    alice.registering(1, &[("Alice", ACCEPTED)], 0);
    assert_eq!(
        alice.own.missing(),
        [Missing::Silver(Silver(PRICE)), Missing::Players(4)]
    );
    assert_eq!(alice.does(Input::Register), no(Refusal::Incomplete));

    // The stepper goes to what is due, or to what is owned.
    assert_eq!(alice.own.payable(Silver(200_000)), Silver(PRICE));
    assert_eq!(alice.own.payable(Silver(1_200)), Silver(1_200));
    let pay = |silver| Input::Pay(Silver(silver));
    assert_eq!(alice.does(pay(0)), no(Refusal::Nothing));
    assert_eq!(alice.does(pay(40_000)), call(Call::Pay(Silver(40_000))));
    alice.registering(1, &[("Alice", ACCEPTED)], 40_000);
    assert_eq!(alice.own.payable(Silver(200_000)), Silver(10_000));
    assert_eq!(alice.does(pay(15_000)), call(Call::Pay(Silver(10_000))));
    let mut people = vec![("Alice", ACCEPTED), ("Bob", WAITING), ("Eve", REFUSED)];
    alice.registering(1, &people, PRICE);
    assert_eq!(alice.own.missing(), [Missing::Players(4)]);
    assert_eq!(alice.does(pay(1_000)), no(Refusal::Nothing));

    for (_, answer) in &mut people {
        *answer = ACCEPTED;
    }
    people.extend([("Dave", ACCEPTED), ("Fox", ACCEPTED), ("Late", WAITING)]);
    alice.registering(1, &people, PRICE);
    assert_eq!(alice.does(Input::Register), call(Call::Register));
    alice.registered();
    assert_eq!(alice.own.tag(), Some("STK"));
    assert_eq!(alice.own.missing(), []);
}

#[test]
fn a_founder_asks_whom_he_wants_and_may_ask_again() {
    let mut alice = Session::new("Alice");
    let people = [("Alice", ACCEPTED), ("Bob", ACCEPTED), ("Eve", REFUSED)];
    alice.registering(1, &people, 0);
    let invite = |name: &str| Input::Invite(text(name));
    for name in ["Dave", "Eve"] {
        let asked = alice.does(invite(name));
        assert_eq!(asked, call(Call::Invite(text(name))), "{name}");
    }
    // The server looks a name up in any case.
    assert_eq!(alice.does(invite("alice")), no(Refusal::Oneself));
    assert_eq!(alice.does(invite("bob")), no(Refusal::AlreadyIn));
    assert_eq!(alice.own.invites(), ClanInvites::Allowed);
    assert_eq!(alice.does(Input::Leave), call(Call::CancelRegistration));
    alice.none();
    assert_eq!(alice.own.invites(), ClanInvites::NotAllowed);
}

#[test]
fn who_agreed_to_found_a_clan_pays_for_it_and_leaves_it() {
    let mut bob = Session::new("Bob");
    assert!(bob.own.may_join());
    bob.registering(2, &[("Alice", ACCEPTED), ("Bob", ACCEPTED)], 1_000);
    assert!(!bob.own.may_join());
    assert_eq!(bob.own.payable(Silver(5_000)), Silver(5_000));
    assert_eq!(
        bob.does(Input::Pay(Silver(5_000))),
        call(Call::Pay(Silver(5_000)))
    );
    for input in [Input::Register, Input::Invite(text("Eve"))] {
        assert_eq!(bob.does(input), no(Refusal::NotLeader));
    }
    assert_eq!(bob.own.invites(), ClanInvites::NotAllowed);
    assert_eq!(bob.does(Input::Leave), call(Call::Leave));
    bob.none();
    assert!(bob.own.may_join());
}

// Members.

#[test]
fn the_members_stand_as_the_server_has_them_and_the_chosen_one_stays() {
    let mut bob = Session::of_clan("Bob");
    let names = |session: &Session| -> Vec<String> {
        let members = session.clan().roster.members();
        members.iter().map(|member| member.name.clone()).collect()
    };
    assert_eq!(names(&bob), ["Alice", "Bob", "Eve", "Dave"]);
    let roster = &bob.clan().roster;
    assert_eq!(roster.own().unwrap().account, id("Bob"));
    let others: Vec<_> = roster.others().map(|member| &*member.name).collect();
    assert_eq!(others, ["Alice", "Eve", "Dave"]);
    assert_eq!(bob.chosen(), "Alice");

    bob.choose("Eve");
    bob.rank_of("Dave", 2);
    bob.members();
    assert_eq!(names(&bob), ["Alice", "Bob", "Dave", "Eve"]);
    assert_eq!(bob.chosen(), "Eve");
    // Gone: the row now in its place, or the last.
    bob.members.retain(|(name, _)| *name != "Eve");
    bob.members();
    assert_eq!(bob.chosen(), "Dave");
    bob.choose("Alice");
    bob.rank_of("Dave", 0);
    bob.members.retain(|(name, _)| *name != "Alice");
    bob.members();
    assert_eq!(bob.chosen(), "Dave");
    assert_eq!(bob.does(Input::Choose(id("Eve"))), no(Refusal::Nothing));
}

#[test]
fn a_new_name_of_the_player_keeps_the_row() {
    let mut bob = Session::of_clan("Bob");
    // The site gave it. The clan's rows follow later.
    bob.told("set_account_name", vec!["Robert".into()]);
    let own = |session: &Session| session.clan().roster.own().unwrap().account;
    assert_eq!(own(&bob), id("Bob"));
    bob.members();
    assert_eq!(own(&bob), id("Bob"));
}

/// Each deed on a member of each of the four ranks, by who has every right.
/// `.` it is done, `b` the other is not below, `e` it would make an equal,
/// `l` there is no lower rank.
#[test]
fn a_member_acts_on_lower_ranks_alone_and_raises_none_to_his_own() {
    let every = Rights {
        invite: true,
        kick: true,
        change_ranks: true,
        daily_message: true,
        lead_team: true,
    };
    let table = [
        (0, ["b...", "b..l", "b..."]),
        (1, ["bbe.", "bb.l", "bb.."]),
        (2, ["bbbe", "bbbl", "bbb."]),
        (3, ["bbbb", "bbbb", "bbbb"]),
    ];
    for (own, answers) in table {
        let office = Office {
            rank: RankId(own),
            rights: every,
            lowest: RankId(3),
        };
        for (deed, answers) in [Deed::Promote, Deed::Demote, Deed::Kick]
            .into_iter()
            .zip(answers)
        {
            for (theirs, answer) in answers.chars().enumerate() {
                let expected = match answer {
                    '.' => Ok(()),
                    'b' => Err(Refusal::NotBelow),
                    'e' => Err(Refusal::Equal),
                    _ => Err(Refusal::Lowest),
                };
                let theirs = RankId(theirs as u32);
                assert_eq!(
                    office.may(deed, theirs),
                    expected,
                    "{own} {deed:?} {theirs:?}"
                );
            }
        }
    }
}

#[test]
fn a_member_is_ranked_up_and_down_and_kicked() {
    let mut alice = Session::of_clan("Alice");
    alice.choose("Eve");
    assert_eq!(
        alice.does(Input::Do(Deed::Promote)),
        call(Call::Promote(id("Eve")))
    );
    alice.rank_of("Eve", 2);
    alice.members();
    let rank = &alice.clan().roster.chosen().unwrap().rank;
    assert_eq!(*rank, RankName::Default(text("warlord")));
    assert_eq!(
        alice.does(Input::Do(Deed::Demote)),
        call(Call::Demote(id("Eve")))
    );
    assert_eq!(
        alice.does(Input::Do(Deed::Kick)),
        call(Call::Kick {
            member: id("Eve"),
            name: text("Eve"),
        })
    );
    alice.choose("Alice");
    assert_eq!(alice.does(Input::Do(Deed::Kick)), no(Refusal::Oneself));

    // A deputy, without and with the right.
    let mut bob = Session::of_clan("Bob");
    bob.choose("Dave");
    bob.ranks[1].1 = KICK;
    bob.ranks();
    let refusal = Refusal::NoRight(Right::ChangeRanks);
    assert_eq!(bob.does(Input::Do(Deed::Promote)), no(refusal));
    assert!(bob.own.may(&Input::Do(Deed::Kick)).is_ok());
    bob.choose("Alice");
    assert_eq!(bob.does(Input::Do(Deed::Kick)), no(Refusal::NotBelow));
}

#[test]
fn the_leader_hands_the_clan_over_by_raising_his_deputy() {
    let mut alice = Session::of_clan("Alice");
    let mut bob = Session::of_clan("Bob");
    alice.does(Input::Page(Page::Settings));
    alice.choose("Bob");
    assert_eq!(
        alice.does(Input::Do(Deed::Promote)),
        call(Call::Promote(id("Bob")))
    );
    for session in [&mut alice, &mut bob] {
        session.rank_of("Alice", 1);
        session.rank_of("Bob", 0);
        session.registered();
    }
    // With it go the settings, and their page.
    assert!(alice.clan().settings().is_none());
    assert_eq!(
        alice.does(Input::Page(Page::Settings)),
        no(Refusal::NotLeader)
    );
    assert_eq!(alice.does(Input::Leave), call(Call::Leave));
    assert_eq!(bob.settings().page(), Page::Members);
    assert_eq!(bob.does(Input::Leave), call(Call::Disband));
}

#[test]
fn an_invite_needs_the_right_and_room_for_another_player() {
    let invite = |name: &str| Input::Invite(text(name));
    let mut eve = Session::of_clan("Eve");
    let refusal = Refusal::NoRight(Right::Invite);
    assert_eq!(eve.does(invite("Fox")), no(refusal));
    assert_eq!(eve.own.invites(), ClanInvites::NotAllowed);
    eve.rank_of("Eve", 2);
    eve.members();
    assert_eq!(eve.own.invites(), ClanInvites::Allowed);
    assert_eq!(eve.does(invite("Fox")), call(Call::Invite(text("Fox"))));
    assert_eq!(eve.does(invite("eve")), no(Refusal::Oneself));
    assert_eq!(eve.does(invite("dave")), no(Refusal::AlreadyIn));
    let full = [0, 10_000, 0, 4, 1u32].map(Value::from);
    eve.told("set_clan_progress", full.into());
    assert_eq!(eve.does(invite("Fox")), no(Refusal::Full));
}

#[test]
fn a_clan_that_ends_leaves_nothing_of_it() {
    let mut eve = Session::of_clan("Eve");
    assert_eq!(eve.own.tag(), Some("STK"));
    assert_eq!(eve.does(Input::Reserve), no(Refusal::OutOfPlace));
    eve.denied("Your clan was disbanded by the clan commander.");
    eve.none();
    assert!(matches!(eve.own.place(), Place::None(_)));
    assert_eq!(eve.own.tag(), None);
    assert_eq!(eve.own.invites(), ClanInvites::NotAllowed);
    assert_eq!(eve.does(Input::Team(Act::Create)), no(Refusal::OutOfPlace));
}

// The daily message.

#[test]
fn the_daily_message_is_a_draft_until_it_is_sent() {
    let mut bob = Session::of_clan("Bob");
    let shown = |session: &Session| session.clan().daily.shown().to_owned();
    let daily = |text: &str| vec![Value::from(text)];
    bob.told("set_clan_daily_message", daily("At nine"));
    assert_eq!(bob.does(Input::Confirm), no(Refusal::Nothing));

    bob.does(Input::Daily(text("At ten")));
    assert_eq!(shown(&bob), "At ten");
    bob.does(Input::Cancel);
    assert_eq!(shown(&bob), "At nine");
    // Typed back, it is no change.
    bob.does(Input::Daily(text("At n")));
    bob.does(Input::Daily(text("At nine")));
    assert_eq!(bob.does(Input::Confirm), no(Refusal::Nothing));

    // Another's message does not take what is typed.
    bob.does(Input::Daily(text("At ten")));
    bob.told("set_clan_daily_message", daily("Not today"));
    assert_eq!(shown(&bob), "At ten");
    assert_eq!(
        bob.does(Input::Confirm),
        call(Call::SetDailyMessage(text("At ten")))
    );
    // Shown until the server has it, cut as it keeps it.
    assert_eq!(shown(&bob), "At ten");
    bob.told("set_clan_daily_message", daily("At te"));
    assert_eq!(shown(&bob), "At te");

    bob.does(Input::Daily(text("At six")));
    bob.does(Input::Confirm);
    bob.denied("Error setting the daily message.");
    assert_eq!(shown(&bob), "At te");
    // The game would not send an empty one.
    bob.does(Input::Daily(text("")));
    assert_eq!(shown(&bob), "");
    assert_eq!(bob.does(Input::Confirm), vec![]);
    assert_eq!(shown(&bob), "At te");
}

#[test]
fn a_daily_message_ends_with_the_right_to_it() {
    let mut bob = Session::of_clan("Bob");
    bob.does(Input::Daily(text("At ten")));
    bob.ranks[1].1 = INVITE;
    bob.ranks();
    assert!(!bob.clan().daily.is_open());
    let refusal = Refusal::NoRight(Right::DailyMessage);
    assert_eq!(bob.does(Input::Daily(text("At ten"))), no(refusal));
}

// The leader's settings.

fn grant(rank: u32, right: Right, on: bool) -> Call {
    Call::Grant {
        rank: RankId(rank),
        right,
        on,
    }
}

#[test]
fn rights_are_changed_beside_the_clans_own_and_sent_together() {
    let mut alice = Session::of_clan("Alice");
    alice.does(Input::Page(Page::Settings));
    // The leader's own rank is lit first, and is never changed.
    assert_eq!(alice.chosen_rank(), Some(0));
    assert_eq!(alice.does(Input::Toggle(Right::Kick)), no(Refusal::Fixed));
    assert_eq!(alice.does(Input::Rank(RankId(7))), no(Refusal::Nothing));

    alice.does(Input::Rank(RankId(2)));
    alice.does(Input::Toggle(Right::Kick));
    alice.does(Input::Toggle(Right::Invite));
    alice.does(Input::Toggle(Right::LeadTeam));
    alice.does(Input::Toggle(Right::LeadTeam));
    assert!(alice.ticked(Right::Kick) && !alice.ticked(Right::Invite));
    alice.does(Input::Rank(RankId(3)));
    assert!(!alice.ticked(Right::Kick));
    alice.does(Input::Toggle(Right::Invite));
    let sent = [
        grant(2, Right::Kick, true),
        grant(2, Right::Invite, false),
        grant(3, Right::Invite, true),
    ];
    assert_eq!(alice.does(Input::Confirm), sent.map(Action::Call));
    assert_eq!(alice.does(Input::Confirm), no(Refusal::Nothing));

    // Each has its own answer, and the others stay as they are shown.
    alice.ranks[2].1 = KICK | INVITE | 1;
    alice.ranks();
    assert!(alice.ticked(Right::Invite));
    alice.ranks[2].1 = KICK | 1;
    alice.ranks();
    alice.ranks[3].1 = INVITE;
    alice.ranks();
    alice.does(Input::Rank(RankId(2)));
    assert!(alice.ticked(Right::Kick) && !alice.ticked(Right::Invite));

    // Cancel and a refusal bring back the clan's own.
    alice.does(Input::Toggle(Right::Kick));
    alice.does(Input::Cancel);
    assert!(alice.ticked(Right::Kick));
    alice.does(Input::Toggle(Right::Kick));
    alice.does(Input::Confirm);
    alice.denied("Error changing the permission.");
    assert!(alice.ticked(Right::Kick));
}

#[test]
fn a_right_taken_back_before_the_answer_is_sent_too() {
    let mut alice = Session::of_clan("Alice");
    alice.does(Input::Rank(RankId(3)));
    alice.does(Input::Toggle(Right::Kick));
    let given = alice.does(Input::Confirm);
    assert_eq!(given, call(grant(3, Right::Kick, true)));
    alice.does(Input::Toggle(Right::Kick));
    let taken = alice.does(Input::Confirm);
    assert_eq!(taken, call(grant(3, Right::Kick, false)));
    for bits in [KICK, 0] {
        alice.ranks[3].1 = bits;
        alice.ranks();
        assert!(!alice.ticked(Right::Kick));
    }
}

#[test]
fn a_new_rank_is_typed_as_a_last_row_and_is_chosen_when_made() {
    let mut alice = Session::of_clan("Alice");
    alice.does(Input::Rank(RankId(3)));
    alice.does(Input::Toggle(Right::Kick));
    let name = |name: &str| Input::RankName(text(name));
    assert_eq!(alice.does(name("Scouts")), no(Refusal::Nothing));
    assert_eq!(alice.does(Input::NewRank), vec![]);
    assert_eq!(alice.settings().adding(), Some(""));
    // Its rights are given once it is there.
    assert_eq!(alice.chosen_rank(), None);
    assert_eq!(alice.does(Input::Toggle(Right::Kick)), no(Refusal::Nothing));
    alice.does(name("Scouts"));
    assert_eq!(
        alice.does(Input::Confirm),
        [grant(3, Right::Kick, true), Call::AddRank(text("Scouts"))].map(Action::Call)
    );
    // The first answer comes before the rank is there.
    alice.ranks[3].1 = KICK;
    alice.ranks();
    assert_eq!(alice.settings().adding(), Some("Scouts"));
    alice.ranks.insert(3, (text("Scouts"), 0, false));
    for (_, rank) in &mut alice.members {
        *rank += usize::from(*rank == 3);
    }
    alice.ranks();
    alice.members();
    assert_eq!(alice.settings().adding(), None);
    assert_eq!(alice.chosen_rank(), Some(3));
    assert!(!alice.ticked(Right::Kick));

    // One without a name is none.
    alice.does(Input::NewRank);
    alice.does(name(" "));
    assert_eq!(alice.does(Input::Confirm), vec![]);
    assert_eq!(alice.settings().adding(), None);
    assert_eq!(alice.chosen_rank(), Some(3));
    // A second of that name is refused by the server.
    alice.does(Input::NewRank);
    alice.does(name("scouts"));
    alice.does(Input::Confirm);
    alice.denied("Error creating clan rank.");
    assert_eq!(alice.settings().adding(), None);
    // Another row leaves the new one.
    alice.does(Input::NewRank);
    alice.does(Input::Rank(RankId(1)));
    assert_eq!(alice.chosen_rank(), Some(1));

    let more = (0..5).map(|n| (format!("Rank {n}"), 0, false));
    alice.ranks.splice(3..3, more);
    alice.ranks();
    assert_eq!(alice.does(Input::NewRank), no(Refusal::Full));
}

#[test]
fn a_removed_rank_leaves_the_changes_of_the_others_with_them() {
    let mut alice = Session::of_clan("Alice");
    alice.ranks.insert(3, (text("Scouts"), 0, false));
    alice.ranks();
    alice.does(Input::Rank(RankId(4)));
    alice.does(Input::Toggle(Right::Invite));
    alice.does(Input::Rank(RankId(1)));
    assert_eq!(alice.does(Input::RemoveRank), no(Refusal::Fixed));
    alice.does(Input::Rank(RankId(3)));
    alice.does(Input::Toggle(Right::Kick));
    assert_eq!(alice.does(Input::RemoveRank), call(Call::RemoveRank(3)));
    alice.ranks.remove(3);
    alice.ranks();
    alice.members();
    // The row now in its place, whose number was another.
    assert_eq!(alice.chosen_rank(), Some(3));
    assert!(alice.ticked(Right::Invite) && !alice.ticked(Right::Kick));
    let sent = alice.does(Input::Confirm);
    assert_eq!(sent, call(grant(3, Right::Invite, true)));
}

#[test]
fn members_whose_rank_is_gone_wait_for_the_next_list() {
    let mut alice = Session::of_clan("Alice");
    alice.ranks.insert(3, (text("Scouts"), 0, false));
    alice.ranks();
    alice.rank_of("Eve", 3);
    alice.members();
    alice.choose("Eve");
    alice.ranks.remove(3);
    alice.ranks();
    assert_eq!(alice.does(Input::Do(Deed::Kick)), no(Refusal::Nothing));
    alice.members();
    assert!(alice.own.may(&Input::Do(Deed::Kick)).is_ok());
}

#[test]
fn the_settings_are_a_page_of_the_leader_alone() {
    let mut alice = Session::of_clan("Alice");
    assert_eq!(alice.does(Input::Page(Page::Members)), vec![]);
    assert_eq!(alice.does(Input::Page(Page::Settings)), vec![]);
    alice.does(Input::Rank(RankId(2)));
    alice.does(Input::Toggle(Right::Kick));
    // The members are asked for again, and nothing stays half done.
    assert_eq!(
        alice.does(Input::Page(Page::Members)),
        call(Call::MembersOpened)
    );
    assert_eq!(alice.does(Input::Confirm), no(Refusal::Nothing));
    // The window opened again is told all of it, and changes nothing.
    alice.registered();
    assert_eq!(alice.chosen_rank(), Some(2));

    let mut bob = Session::of_clan("Bob");
    for input in [
        Input::Page(Page::Settings),
        Input::Rank(RankId(2)),
        Input::Toggle(Right::Kick),
        Input::NewRank,
        Input::RankName(text("Scouts")),
        Input::RemoveRank,
    ] {
        assert_eq!(bob.does(input), no(Refusal::NotLeader));
    }
}

// The clan's team.

impl Session {
    fn team(&mut self, mates: &[(&str, u32)]) {
        let row = |&(name, role): &(&str, u32)| {
            object([
                ("name", name.into()),
                ("status", role.into()),
                ("ready", false.into()),
            ])
        };
        let rows = mates.iter().map(row).collect();
        self.told("fill_clan_team", vec![Value::List(rows)]);
    }

    /// Each is sent as it is, or refused.
    fn acts<const N: usize>(&mut self, acts: [(Act, Result<(), Refusal>); N]) {
        for (act, answer) in acts {
            let expected = match answer {
                Ok(()) => call(Call::Team(act.clone())),
                Err(refusal) => no(refusal),
            };
            assert_eq!(self.does(Input::Team(act.clone())), expected, "{act:?}");
        }
    }
}

#[test]
fn a_team_is_made_by_who_may_lead_it_and_joined_when_it_is_there() {
    let mut eve = Session::of_clan("Eve");
    eve.team(&[]);
    eve.acts([
        (Act::Opened, Ok(())),
        (Act::Closed, Ok(())),
        (Act::Create, Err(Refusal::NoRight(Right::LeadTeam))),
        (Act::AskToJoin, Err(Refusal::Nothing)),
        (Act::Leave, Err(Refusal::Nothing)),
        (Act::Disband, Err(Refusal::Nothing)),
        (Act::StepDown, Err(Refusal::Nothing)),
    ]);
    let mut alice = Session::of_clan("Alice");
    alice.team(&[]);
    alice.acts([(Act::Create, Ok(()))]);
    for session in [&mut alice, &mut eve] {
        session.team(&[("Alice", 0)]);
    }
    alice.acts([(Act::Create, Err(Refusal::Led))]);
    eve.acts([(Act::AskToJoin, Ok(()))]);
    eve.team(&[("Alice", 0), ("Eve", 3)]);
    eve.acts([
        (Act::AskToJoin, Err(Refusal::AlreadyIn)),
        (Act::Disband, Err(Refusal::NotLeader)),
        (Act::StepDown, Err(Refusal::NotLeader)),
        // Takes the application back.
        (Act::Leave, Ok(())),
    ]);
}

#[test]
fn a_teams_commander_takes_applications_and_turns_them_down() {
    let mut bob = Session::of_clan("Bob");
    bob.team(&[("Bob", 0), ("Alice", 1), ("Eve", 3)]);
    let eve = || text("Eve");
    bob.acts([
        (Act::Place(eve(), Line::Reserve), Ok(())),
        (Act::Remove(eve()), Ok(())),
        // Who asked is not in it, and may be asked too.
        (Act::Invite(eve()), Ok(())),
        (Act::Invite(text("Alice")), Err(Refusal::AlreadyIn)),
        // Not in the lobby, and not in the clan.
        (Act::Invite(text("Dave")), Err(Refusal::Nothing)),
        (Act::Invite(text("Fox")), Err(Refusal::Nothing)),
        (Act::Invite(text("Bob")), Err(Refusal::Oneself)),
        (Act::Remove(text("Bob")), Err(Refusal::Oneself)),
        (Act::Remove(text("Dave")), Err(Refusal::Nothing)),
        // The clan's leader names another.
        (Act::Lead(eve()), Err(Refusal::NotLeader)),
        (Act::StepDown, Ok(())),
        (Act::Disband, Ok(())),
    ]);
    let mut alice = Session::of_clan("Alice");
    alice.team(&[("Bob", 0), ("Alice", 1), ("Eve", 3)]);
    alice.acts([
        (Act::Lead(eve()), Ok(())),
        (Act::Lead(text("Dave")), Err(Refusal::Nothing)),
        (Act::StepDown, Ok(())),
        (Act::Disband, Ok(())),
        (Act::Remove(eve()), Err(Refusal::NotLeader)),
        (Act::Place(eve(), Line::First), Err(Refusal::NotLeader)),
        (Act::Invite(eve()), Err(Refusal::NotLeader)),
    ]);
}

#[test]
fn an_accepted_invite_to_the_team_shows_it() {
    let mut eve = Session::of_clan("Eve");
    let shown = eve.told("show_clan_match_window", vec![true.into()]);
    assert_eq!(shown, [Action::ShowTeam]);
}
