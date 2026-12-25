//! What reaches the rewards of a match's end by its kind: nothing of a shooting range's; of a mission's its players
//! and its story's bonus, settled and shown on the results screen.

use std::sync::Arc;

use lobby_server::v026g::Inbox;
use match_server::v026g::{MatchEnd, MatchResult, PlayerResult, ResultsSink};
use session::SessionStore;
use session::v026g::match_kind::{BotsFrom, MatchKind, MissionLevel, PaidAs};
use session::v026g::replays::ReplayId;
use session::v026g::{GameAccounts, rewards::Results};
use srp::v026g::settling::Settling;
use srp::v026g::{Settler, match_result};
use survarium::v026g::dictionary::MapId;
use survarium::v026g::maps::{GameMode, RuleMode};

const MISSION: MatchKind = MatchKind::Mission { level: MissionLevel(0) };

fn ended(kind: MatchKind) -> MatchResult {
    MatchResult {
        match_id: 0x1234,
        replay_id: ReplayId::new(0x1234, std::time::UNIX_EPOCH),
        map_id: MapId::new(117),
        mode: GameMode::TeamDeathmatch,
        twist: None,
        match_level: 3,
        end: MatchEnd::Deserted,
        winner: None,
        team_points: [0, 0],
        duration_ms: 60_000,
        played_ms: Some(60_000),
        trusted_snapshot_ms: None,
        trusted_by: 0,
        players: Vec::new(),
        kind,
        story_bonus: 0,
        stashes_found: 0,
    }
}

/// The player at a place: the server's when `driven`, else the game of `account_id`.
fn place(place: u8, account_id: u32, driven: bool) -> PlayerResult {
    PlayerResult {
        place,
        session_id: if driven { 0 } else { account_id },
        account_id,
        name: format!("Place{place}"),
        team: 0,
        driven,
        entered: true,
        present_at_end: true,
        left: false,
        time_in_match_ms: 60_000,
        statistics: None,
        pay_statistics: None,
        score: 40,
        kills: 4,
        deaths: 0,
        longest_killstreak: 4,
        kit_changes: 0,
        round_starts: 0,
        supplies: None,
        weapons: Vec::new(),
        held: None,
        climb: None,
        against_humans: None,
        mission_page: None,
    }
}

#[test]
fn a_shooting_ranges_end_settles_nothing_and_other_kinds_are_settled() {
    assert!(match_result(ended(MatchKind::ShootingRange)).is_none());
    let kinds = [MatchKind::Normal, MatchKind::PrivateRoom, MatchKind::WithBots(BotsFrom::Play), MISSION];
    for kind in kinds {
        let paid = match_result(ended(kind)).map(|result| result.paid_as);
        assert_eq!(paid, kind.paid_as(), "{kind:?}");
        assert!(paid.is_some());
    }
    // The settler takes a range's end without settling it (the lobby is told it is finished; its notices are the
    // lobby crate's own, not readable here).
    let mut settler = Settler::new(
        Arc::new(SessionStore::new()),
        Arc::new(GameAccounts::new()),
        Arc::new(Results::new()),
        Inbox::new(),
        Settling::start().unwrap(),
    );
    settler.match_ended(ended(MatchKind::ShootingRange));
}

/// A mission's people are no rows of its screen; the bots of a match against bots are.
#[test]
fn a_missions_people_are_no_players_of_its_result() {
    let places = |kind| MatchResult { players: vec![place(0, 10, false), place(1, 0, true)], ..ended(kind) };
    let rows = |kind| match_result(places(kind)).expect("settled").players.len();
    assert_eq!(rows(MISSION), 1);
    assert_eq!(rows(MatchKind::WithBots(BotsFrom::Play)), 2);
}

#[test]
fn a_missions_end_pays_its_players_and_its_storys_bonus_when_it_is_won() {
    for (winner, won) in [(0, true), (1, false)] {
        let accounts = Arc::new(GameAccounts::new());
        accounts.get_or_create(10, "Alice");
        let results = Arc::new(Results::new());
        let settling = Settling::start().unwrap();
        let store = Arc::new(SessionStore::new());
        let mut settler = Settler::new(store, accounts, results.clone(), Inbox::new(), settling.clone());
        let ended = MatchResult {
            mode: GameMode::Mission,
            end: MatchEnd::ModeRule,
            winner: Some(winner),
            trusted_by: 1,
            players: vec![place(0, 10, false), place(1, 0, true)],
            story_bonus: 4_000,
            stashes_found: 0,
            ..ended(MISSION)
        };
        settler.match_ended(ended);
        assert!(settling.finish(std::time::Duration::from_secs(60)));

        let report = results.find(0x1234).expect("a report");
        let mode = RuleMode::Mission.number();
        assert_eq!((report.paid_as, report.stats.game_mode, report.stats.winner_team), (PaidAs::Mission, mode, winner));
        let [alice] = report.players.as_slice() else { panic!("one row: {}", report.players.len()) };
        assert_eq!((alice.account_id, alice.reward.won, alice.reward.forfeited), (10, won, false));
        assert_eq!(alice.reward.story_bonus, if won { 4_000 } else { 0 });
        assert!(report.screen_for(10, 0).expect("a screen").is_ok());
    }
}
