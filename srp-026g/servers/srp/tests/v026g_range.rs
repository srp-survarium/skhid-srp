//! A shooting range's end and a mission's settle nothing: no result of them reaches the rewards.

use std::sync::Arc;

use lobby_server::v026g::Inbox;
use match_server::v026g::{MatchEnd, MatchResult, ResultsSink};
use session::SessionStore;
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::replays::ReplayId;
use session::v026g::{GameAccounts, rewards::Results};
use srp::v026g::settling::Settling;
use srp::v026g::{Settler, match_result};
use survarium::v026g::dictionary::MapId;
use survarium::v026g::maps::GameMode;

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
    }
}

#[test]
fn a_shooting_ranges_and_a_missions_end_settle_nothing_and_other_kinds_are_paid() {
    for kind in [MatchKind::ShootingRange, MatchKind::Mission] {
        assert!(match_result(ended(kind)).is_none(), "{kind:?}");
    }
    for kind in [MatchKind::Normal, MatchKind::PrivateRoom, MatchKind::WithBots(BotsFrom::Play)] {
        let paid = match_result(ended(kind)).map(|result| result.paid_as);
        assert_eq!(paid, kind.paid_as(), "{kind:?}");
        assert!(paid.is_some());
    }
    // The settler takes such an end without settling it (the lobby is told it is finished; its notices are the
    // lobby crate's own, not readable here).
    let mut settler = Settler::new(
        Arc::new(SessionStore::new()),
        Arc::new(GameAccounts::new()),
        Arc::new(Results::new()),
        Inbox::new(),
        Settling::start().unwrap(),
    );
    settler.match_ended(ended(MatchKind::ShootingRange));
    settler.match_ended(ended(MatchKind::Mission));
}
