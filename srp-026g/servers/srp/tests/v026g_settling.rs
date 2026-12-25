//! A match's end is settled by the thread that plays the matches and written by another (`srp::v026g::settling`): a
//! database that stands still holds neither the matches nor what anybody has, the lobby hears at once that they are
//! over, and nobody is shown a result before it is kept.

use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use lobby_server::v026g::Inbox;
use match_server::v026g::{MatchEnd, MatchResult, PlayerResult, ResultsSink};
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::replays::ReplayId;
use session::v026g::rewards::Results;
use session::v026g::{Account, GameAccounts, MemoryGameRepository};
use session::{LockExt, SessionStore};
use srp::v026g::Settler;
use srp::v026g::settling::Settling;
use survarium::v026g::maps::{GameMode, MapId};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, event};

const ALICE: u32 = 7;
const MINUTE: Duration = Duration::from_secs(60);

/// The accounts kept on `disk`, and their results: as a server that opens it finds them.
fn opened(disk: &MemoryGameRepository) -> (Arc<GameAccounts>, Arc<Results>) {
    let accounts = Arc::new(GameAccounts::with_repository(Box::new(disk.clone())).unwrap());
    let results = Results::attached(&accounts);
    (accounts, results)
}

/// A server's end of matches, on a disk the test can hold still ([`MemoryGameRepository::hold_saves`]): the writing
/// waits at its first account.
struct Server {
    accounts: Arc<GameAccounts>,
    results: Arc<Results>,
    inbox: Arc<Inbox>,
    settling: Arc<Settling>,
    settler: Settler,
}

impl Server {
    fn new(disk: &MemoryGameRepository) -> Self {
        let (accounts, results) = opened(disk);
        accounts.get_or_create(ALICE, "Alice").locked().quest_faction = 1;
        let (inbox, settling) = (Inbox::new(), Settling::start().unwrap());
        let settler = Settler::new(
            Arc::new(SessionStore::new()),
            accounts.clone(),
            results.clone(),
            inbox.clone(),
            settling.clone(),
        );
        Self { accounts, results, inbox, settling, settler }
    }

    /// The match `id` against players ends, as the match server tells it; how long its thread was held.
    fn ends(&mut self, id: u32) -> Duration {
        let mut statistics = PlayerStatistics::default();
        statistics.events[event::KILL][0] = 9;
        let alice = PlayerResult {
            place: 0,
            session_id: 100,
            account_id: ALICE,
            name: "Alice".into(),
            team: 0,
            driven: false,
            entered: true,
            present_at_end: true,
            left: false,
            time_in_match_ms: 600_000,
            statistics: Some(statistics),
            pay_statistics: None,
            score: 90,
            kills: 9,
            deaths: 0,
            longest_killstreak: 9,
            kit_changes: 0,
            round_starts: 0,
            supplies: None,
            weapons: Vec::new(),
            held: None,
            climb: None,
            against_humans: None,
        };
        let result = MatchResult {
            match_id: id,
            replay_id: ReplayId::new(id, UNIX_EPOCH),
            map_id: MapId::new(117),
            mode: GameMode::TeamDeathmatch,
            twist: None,
            match_level: 0,
            end: MatchEnd::ModeRule,
            winner: Some(0),
            team_points: [10, 0],
            duration_ms: 600_000,
            played_ms: Some(600_000),
            trusted_snapshot_ms: Some(590_000),
            trusted_by: 1,
            players: vec![alice],
            kind: MatchKind::WithBots(BotsFrom::Play),
        };
        let began = Instant::now();
        self.settler.match_ended(result);
        began.elapsed()
    }

    fn account(&self) -> Account {
        self.accounts.get(ALICE).unwrap().locked().clone()
    }
}

/// Two matches end while the disk stands still: the thread that plays goes on at once and the lobby hears that both are
/// over, nobody is shown a result, and what Alice buys meanwhile is bought from the money both paid her. Then all of it is
/// written, once.
#[test]
fn a_disk_that_stands_still_holds_neither_the_matches_nor_what_a_player_has() {
    let disk = MemoryGameRepository::default();
    let mut server = Server::new(&disk);
    let stands = disk.hold_saves();
    let held = [server.ends(1), server.ends(2)];
    assert!(held.iter().all(|&held| held < Duration::from_secs(1)), "{held:?}");
    assert_eq!(server.inbox.matches_told_over(), [1, 2], "the players are back: the lobby knows at once");
    let paid = server.account();
    assert!(server.results.take_unseen(ALICE).is_none(), "shown before it was written");
    assert!(!server.results.has_unseen(ALICE));
    assert!(!server.settling.finish(Duration::from_millis(200)), "written past a disk that stands still");
    assert!(disk.get(ALICE).is_none_or(|kept| kept.generic_money == 0), "the disk took the pay");

    let price = paid.generic_money / 2;
    assert!(price > 0, "the matches paid nothing: {paid:?}");
    server.accounts.get(ALICE).unwrap().locked().generic_money -= price;
    server.accounts.mark_dirty(ALICE);
    let after = server.account();

    drop(stands);
    assert!(server.settling.finish(MINUTE));
    let unseen = server.results.take_unseen(ALICE).expect("shown once written");
    assert_eq!(unseen.report.match_id, 2, "the last to end is the one shown");
    server.accounts.flush();

    let (kept, results) = opened(&disk);
    assert_eq!(*kept.get(ALICE).unwrap().locked(), after);
    assert!([1, 2].iter().all(|&id| results.find(id).is_some()), "both reports are kept");
}

/// A server is stopped while a match's end waits for its disk: it waits for it, and the player is paid once.
#[test]
fn a_server_that_stops_writes_the_ends_that_wait_first() {
    let disk = MemoryGameRepository::default();
    let mut server = Server::new(&disk);
    let stands = disk.hold_saves();
    server.ends(1);
    let paid = server.account();
    let settling = server.settling.clone();
    let stopping = std::thread::spawn(move || settling.finish(MINUTE));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!stopping.is_finished(), "stopped with the end not written");
    drop(stands);
    assert!(stopping.join().unwrap());
    server.accounts.flush();

    let (kept, results) = opened(&disk);
    assert_eq!(*kept.get(ALICE).unwrap().locked(), paid);
    assert_eq!(results.take_unseen(ALICE).expect("not shown before the stop").report.match_id, 1);
}
