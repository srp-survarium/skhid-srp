//! Read from `LobbyGameSearch.as`, `MatchMakingSettings.as` and the game's
//! senders, 0x21D750 and 0x2252D0.
use super::super::action::{Action as LobbyAction, Sound};
use super::super::ids::EquipmentLevel::{First, Second, Third};
use super::super::rooms::barred::Reason;
use super::super::rooms::event::Input as ToRooms;
use super::super::squad::message::Lead;
use super::super::top_bar::tests::Lobby;
use super::super::wire::tests::object;
use super::action::{Action as Call, Mode};
use super::event::*;
use super::state::*;
use crate::Value;
use std::time::Duration;

fn choose(mode: Mode) -> Action {
    Action::Call(LobbyAction::Matchmaking(Call::Choose(mode)))
}

fn input(lobby: &mut Lobby, input: Input) -> Vec<Action> {
    lobby.tell_search(Event::Input(input));
    lobby.did().1
}

fn searches(lobby: &mut Lobby, on: bool) {
    lobby.call("show_match_making", &[on.into()]);
}

fn found(lobby: &mut Lobby) {
    searches(lobby, true);
    lobby.call("set_mm_sync_state", &["Match found".into()]);
    let sound = Action::Call(LobbyAction::Sound(Sound::MatchFound));
    assert_eq!(lobby.did().1, [sound, Action::Found]);
}

fn panel(lobby: &Lobby) -> Option<Panel<'_>> {
    lobby.search.panel(lobby.around_search())
}

fn held(lobby: &Lobby, row: Row) -> Option<Held> {
    lobby.search.held(row, lobby.around_search())
}

/// Seconds, then the players of a grade each, and the grades searched.
fn told(lobby: &mut Lobby, seconds: u32, players: &[u32], range: [u32; 2]) {
    lobby.call("set_mm_current_time", &[seconds.into()]);
    let row = |(grade, &players): (u32, &u32)| {
        object([("level", grade.into()), ("value", players.into())])
    };
    let rows = (0..).zip(players).map(row).collect();
    lobby.call("set_mm_search_properties", &[Value::List(rows)]);
    lobby.call("set_mm_search_range", &range.map(Value::from));
}

#[test]
fn a_found_match_is_told_to_whoever_is_in_no_room() {
    let mut lobby = Lobby::up();
    assert_eq!(panel(&lobby), None);
    // To the shooting range.
    found(&mut lobby);
    assert_eq!(panel(&lobby), Some(Panel::Text("Match found")));
    assert!(lobby.search.is_found() && lobby.search.is_on());
    searches(&mut lobby, false);
    assert_eq!(panel(&lobby), None);
    assert!(!lobby.search.is_found() && !lobby.search.is_on());

    // A room's match is its room's: the panel stays away, the rest is so.
    lobby.room();
    lobby.did();
    found(&mut lobby);
    assert_eq!(panel(&lobby), None);
    assert!(lobby.search.is_found());
}

#[test]
fn a_search_that_waits_has_a_clock_and_three_columns() {
    let mut lobby = Lobby::up();
    let wait = |lobby: &Lobby| match panel(lobby) {
        Some(Panel::Wait(wait)) => wait.clone(),
        other => panic!("{other:?}"),
    };
    searches(&mut lobby, true);
    assert_eq!(wait(&lobby).seconds(lobby.now), 0);
    // Each word of the server is these four calls.
    searches(&mut lobby, true);
    told(
        &mut lobby,
        64,
        &[1, 0, 2, 0, 0, 0, 4, 40, 0, 0, 5, 6],
        [7, 8],
    );
    lobby.now += Duration::from_millis(3900);
    let shown = wait(&lobby);
    assert_eq!(shown.seconds(lobby.now), 67);
    let column = |level, players, lit| Column {
        level,
        players,
        lit,
    };
    let columns = [
        column(First, 7, false),
        column(Second, 45, true),
        column(Third, 6, false),
    ];
    assert_eq!((shown.columns(), shown.whole_column()), (columns, 45));
    searches(&mut lobby, true);
    assert_eq!(wait(&lobby), shown);
    told(&mut lobby, 70, &[3], [5, 10]);
    let shown = wait(&lobby);
    assert_eq!(shown.seconds(lobby.now), 70);
    assert_eq!(
        shown.columns().map(|column| column.lit),
        [true, true, false]
    );
    assert_eq!(shown.whole_column(), 30);

    let unready = ["Not ready".into(), 1u32.into()];
    lobby.call("set_mm_sync_state", &unready);
    assert_eq!(panel(&lobby), Some(Panel::Text("Not ready")));
    assert!(!lobby.search.is_found());
    assert_eq!(lobby.did().1, []);
    searches(&mut lobby, true);
    assert_eq!(wait(&lobby).seconds(lobby.now), 0);
    // A word that comes after the end starts nothing.
    searches(&mut lobby, false);
    told(&mut lobby, 71, &[3], [5, 10]);
    assert!(!lobby.search.is_on());
}

#[test]
fn a_new_room_with_bots_is_made_from_the_settings() {
    let mut lobby = Lobby::up();
    let bots = Input::Row(Row::Bots);
    let opens = Action::Rooms(ToRooms::NewWithBots);
    assert!(!lobby.search.is_open());
    input(&mut lobby, Input::Arrow);
    assert!(lobby.search.is_open());
    assert_eq!(held(&lobby, Row::Bots), None);
    assert_eq!(input(&mut lobby, bots), std::slice::from_ref(&opens));
    assert!(!lobby.search.is_open() && lobby.rooms.is_shown());

    // As the tip says it, a kit that cannot play makes one all the same.
    lobby.loadouts(8);
    assert_eq!(held(&lobby, Row::Bots), None);
    lobby.loadouts(8 + 32);
    let reasons = vec![Reason::Ammunition, Reason::Maintenance { minutes: 12 }];
    assert_eq!(held(&lobby, Row::Bots), Some(Held::NoRoom(reasons)));
    input(&mut lobby, Input::Arrow);
    assert_eq!(input(&mut lobby, bots), []);
    assert!(lobby.search.is_open());
    input(&mut lobby, Input::Dismiss);
    assert!(!lobby.search.is_open());

    lobby.loadouts(0);
    lobby.call("allow_match_making_settings", &[false.into()]);
    assert_eq!(held(&lobby, Row::Bots), Some(Held::Settings));
    // `lobby_rooms`: the server's list of maps, none of them the bots'.
    let pool = ["S1;M;2;0;4.8;8;4.8;", "0;1;1;1;2;0;0;1", "1;5;5;1;2;0;0;1"];
    lobby.answer(10, &pool);
    assert_eq!(held(&lobby, Row::Bots), Some(Held::NoBots));
    for row in [Row::Pve, Row::Training] {
        assert_eq!(held(&lobby, row), Some(Held::NoSuchMatch));
        assert_eq!(input(&mut lobby, Input::Row(row)), []);
    }
}

#[test]
fn a_clans_member_chooses_between_players_and_the_clan_match() {
    let mut lobby = Lobby::up();
    let stands = |lobby: &mut Lobby, standing: u32| {
        lobby.call("set_clan_window_state", &[standing.into()]);
        lobby.did().1
    };
    let choice = [Row::Players, Row::ClanMatch];
    let both = |lobby: &Lobby| choice.map(|row| held(lobby, row));
    let none = [Some(Held::NoClanMatch), Some(Held::NoClanMatch)];
    assert_eq!(both(&lobby), none);
    assert_eq!(input(&mut lobby, Input::Row(Row::ClanMatch)), []);
    // One who founds a clan has none yet.
    stands(&mut lobby, 1);
    assert_eq!(both(&lobby), none);
    stands(&mut lobby, 3);
    assert_eq!(both(&lobby), [None, None]);

    // Either box turns both, and out of the team only after a yes.
    let joins = [Action::OpenTeam, choose(Mode::ClanMatch)];
    let leaves = [Action::CloseTeam, choose(Mode::Players)];
    for row in choice {
        assert_eq!(input(&mut lobby, Input::Row(row)), joins);
        assert_eq!(lobby.search.mode(), Mode::ClanMatch);
        let asked = input(&mut lobby, Input::Row(row));
        assert_eq!(asked, [Action::AskToLeaveTeam]);
        assert_eq!(lobby.search.mode(), Mode::ClanMatch);
        assert_eq!(input(&mut lobby, Input::LeaveTeam), leaves);
        assert_eq!(lobby.search.mode(), Mode::Players);
        assert_eq!(input(&mut lobby, Input::LeaveTeam), []);
    }

    // Let in by an invitation, and out by the team's window, a squad and the
    // end of the membership. The game knows of these itself.
    let invited = |lobby: &mut Lobby| {
        lobby.call("show_clan_match_window", &[true.into()]);
        lobby.did().1
    };
    assert_eq!(invited(&mut lobby), [Action::OpenTeam]);
    assert_eq!(invited(&mut lobby), []);
    lobby.tell_search(Event::TeamLeft);
    assert_eq!(lobby.did().1, [Action::CloseTeam]);
    invited(&mut lobby);
    lobby.squad(Some(Lead::Mine));
    assert_eq!(lobby.did().1, [Action::CloseTeam]);
    assert_eq!(both(&lobby), none);
    lobby.squad(None);
    invited(&mut lobby);
    assert_eq!(stands(&mut lobby, 4), []);
    assert_eq!(stands(&mut lobby, 0), [Action::CloseTeam]);
    assert_eq!(lobby.search.mode(), Mode::Players);

    stands(&mut lobby, 3);
    lobby.call("allow_match_making_settings", &[false.into()]);
    assert_eq!(both(&lobby), [Some(Held::Settings), Some(Held::Settings)]);
}
