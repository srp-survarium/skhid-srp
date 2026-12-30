use super::super::action::Action as Lobby;
use super::super::clan::event::Event as ToClan;
use super::super::clan::message::Message as ClanMessage;
use super::super::clan::state::Membership;
use super::super::friends::action::Action as Call;
use super::super::friends::message::{Message, Player};
use super::super::friends::state::{Event as ToFriends, Friends, Offline, Search};
use super::super::wire::tests::object;
use super::asked::{Action as Handed, Ask, Asker, Event as Asked, Searches};
use super::field::{Action, Event, Field, Input};
use crate::Value;

fn players(names: &[&str]) -> Vec<Player> {
    let row = |(name, id): (&&str, u32)| {
        let tag = if id % 2 == 0 { "VG" } else { "" };
        object([
            ("id", id.into()),
            ("name", (*name).into()),
            ("abbr", tag.into()),
        ])
    };
    let rows = names.iter().zip(21..).map(row).collect();
    match Message::parse("fill_players_search", &[Value::List(rows)]) {
        Ok(Message::Found(players)) => players,
        other => panic!("{other:?}"),
    }
}

fn friends() -> Friends {
    let row = |(id, name, status): (u32, &str, u32)| {
        object([
            ("id", id.into()),
            ("name", name.into()),
            ("abbr", "".into()),
            ("status", status.into()),
        ])
    };
    let rows = [(1, "Borderer", 2), (2, "Ally", 0), (3, "Allan", 1)].map(row);
    let mut friends = Friends::new();
    let list = Message::parse("set_friends_list", &[Value::List(rows.into())]);
    friends.apply(ToFriends::Told(list.unwrap()));
    friends
}

fn clan() -> Membership {
    let row = |(id, name): (u32, &str)| {
        object([
            ("id", id.into()),
            ("name", name.into()),
            ("rank", "soldier".into()),
            ("default_rank", true.into()),
            ("level", 32u32.into()),
            ("status", "In lobby".into()),
            ("online", true.into()),
        ])
    };
    let rows = [(7, "Me"), (8, "Alice"), (9, "Bob")].map(row);
    let mut clan = Membership::default();
    clan.apply(ToClan::Account("Me".to_owned()));
    for (name, value) in [
        ("set_clan_window_state", 3u32.into()),
        ("set_clan_players_list", Value::List(rows.into())),
    ] {
        clan.apply(ToClan::Game(ClanMessage::parse(name, &[value]).unwrap()));
    }
    clan
}

fn ask(by: Asker, text: &str) -> Ask {
    let text = text.to_owned();
    Ask { by, text }
}

fn input(field: &mut Field, input: Input) -> Option<Action> {
    field.apply(Event::Input(input))
}

fn text(field: &mut Field, text: &str) {
    assert_eq!(input(field, Input::Text(text.to_owned())), None);
}

fn offered(field: &Field) -> Vec<String> {
    let (friends, clan) = (friends(), clan());
    let rows = field.rows(&friends, &clan);
    rows.iter().map(|row| row.name().to_owned()).collect()
}

#[test]
fn an_answer_goes_to_who_asked_for_it() {
    let mut searches = Searches::default();
    let mut sent = |by, text: &str| {
        let call = Lobby::Friends(Call::Search(text.to_owned()));
        let action = searches.apply(Asked::Ask(ask(by, text)));
        assert_eq!(action, Some(Handed::Call(call)));
    };
    sent(Asker::Friends, "all");
    sent(Asker::Squad, "bor");
    sent(Asker::Friends, "ally");
    let mut found = |names| searches.apply(Asked::Found(players(names)));
    // The friends list has asked for something else since.
    assert_eq!(found(&["Tall"]), None);
    let handed = |by, names| {
        let players = players(names);
        Some(Handed::Found { by, players })
    };
    let borderer: &[&str] = &["Borderer"];
    assert_eq!(found(borderer), handed(Asker::Squad, borderer));
    assert_eq!(found(&["Ally"]), handed(Asker::Friends, &["Ally"]));
    // Nobody waits.
    assert_eq!(found(&["Ally"]), None);
}

#[test]
fn a_new_sign_in_answers_nobody() {
    let mut searches = Searches::default();
    searches.apply(Asked::Ask(ask(Asker::Clan, "all")));
    assert_eq!(searches.apply(Asked::SignedIn), None);
    searches.apply(Asked::Ask(ask(Asker::Team, "bob")));
    let answer = searches.apply(Asked::Found(vec![]));
    let by = Asker::Team;
    let players = vec![];
    assert_eq!(answer, Some(Handed::Found { by, players }));
}

#[test]
fn a_box_offers_friends_until_players_are_found() {
    let mut squad = Field::squad();
    assert_eq!((offered(&squad).len(), squad.search()), (0, None));
    input(&mut squad, Input::Open);
    // Who is offline is not offered until the switch is pressed.
    assert_eq!(offered(&squad), ["Ally", "Allan"]);
    input(&mut squad, Input::Offline(Offline::Listed));
    assert_eq!(offered(&squad), ["Ally", "Allan", "Borderer"]);
    text(&mut squad, "aL");
    assert_eq!(offered(&squad), ["Ally", "Allan"]);
    assert_eq!(input(&mut squad, Input::Search), None);

    text(&mut squad, "alla");
    let search = Some(Action::Search(ask(Asker::Squad, "alla")));
    assert_eq!(input(&mut squad, Input::Search), search);
    assert_eq!(squad.search(), Some(&Search::Asked));
    assert_eq!(offered(&squad), ["Allan"]);
    squad.apply(Event::Found(players(&["Allanon", "Tallas"])));
    assert_eq!(offered(&squad), ["Allanon", "Tallas"]);
    // Asked once more, they stay until the next ones come.
    assert_eq!(input(&mut squad, Input::Search), search);
    assert_eq!(offered(&squad).len(), 2);
    squad.apply(Event::Found(vec![]));
    assert_eq!(offered(&squad), [""; 0]);

    // Given up, by the cross or by typing on.
    input(&mut squad, Input::Cancel);
    assert_eq!((squad.text(), offered(&squad).len()), ("", 3));
    text(&mut squad, "bor");
    input(&mut squad, Input::Search);
    text(&mut squad, "bord");
    squad.apply(Event::Found(players(&["Other"])));
    assert_eq!(offered(&squad), ["Borderer"]);

    // The switch stays as it is, the text does not.
    input(&mut squad, Input::Search);
    input(&mut squad, Input::Close);
    squad.apply(Event::Found(players(&["Other"])));
    assert_eq!(squad.search(), None);
    input(&mut squad, Input::Open);
    assert_eq!((squad.text(), offered(&squad).len()), ("", 3));
    assert_eq!(squad.offline(), Some(Offline::Listed));
}

#[test]
fn a_row_pressed_is_invited_and_the_box_closes() {
    let pick = |name: &str| Input::Pick(name.to_owned());
    let invite = |name: &str| Some(Action::Invite(name.to_owned()));
    for (mut field, by, rows) in [
        (Field::squad(), Asker::Squad, vec!["Ally", "Allan"]),
        (
            Field::clan(),
            Asker::Clan,
            vec!["Ally", "Allan", "Borderer"],
        ),
        (Field::team(), Asker::Team, vec!["Alice", "Bob"]),
    ] {
        input(&mut field, Input::Open);
        assert_eq!(
            (field.asker(), offered(&field)),
            (by, rows.iter().map(|row| (*row).to_owned()).collect())
        );
        text(&mut field, "al");
        // The founder's button alone invites what is typed.
        assert_eq!(input(&mut field, Input::Invite), None);
        assert_eq!(input(&mut field, pick("Ally")), invite("Ally"));
        assert_eq!((field.text(), field.search()), ("", None));
    }
    assert_eq!(Field::clan().offline(), None);
}

#[test]
fn the_founders_field_takes_the_name_and_its_button_invites() {
    let mut field = Field::founding();
    assert_eq!(input(&mut field, Input::Invite), None);
    text(&mut field, "ally");
    assert_eq!(offered(&field), ["Ally"]);
    assert_eq!(input(&mut field, Input::Pick("Ally".to_owned())), None);
    assert_eq!((field.text(), field.search()), ("Ally", None));
    // What is typed stays when the keys go elsewhere.
    input(&mut field, Input::Open);
    input(&mut field, Input::Close);
    assert_eq!(field.text(), "Ally");
    let invite = Some(Action::Invite("Ally".to_owned()));
    assert_eq!(input(&mut field, Input::Invite), invite);
    assert_eq!(field.text(), "");
}
