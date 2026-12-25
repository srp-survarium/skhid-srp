//! A match's end is settled by the thread that plays the matches and written by another (`srp::v026g::settling`): a
//! database that stands still holds neither the matches nor what anybody has, and nobody is shown a result before it is
//! kept.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use lobby_server::v026g::Inbox;
use match_server::v026g::{MatchEnd, MatchResult, PlayerResult, ResultsSink};
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::replays::ReplayId;
use session::v026g::rewards::Results;
use session::v026g::{Account, GameAccounts, SqliteGameRepository};
use session::{LockExt, SessionStore};
use srp::v026g::Settler;
use srp::v026g::settling::Settling;
use survarium::v026g::maps::{GameMode, MapId};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, event};

const ALICE: u32 = 7;
const MINUTE: Duration = Duration::from_secs(60);

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("srp-settling-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The accounts kept in `dir`'s database, and their results.
fn opened(dir: &Path) -> (Arc<GameAccounts>, Arc<Results>) {
    let repository = SqliteGameRepository::open(&dir.join("srp.db")).unwrap();
    let accounts = Arc::new(GameAccounts::with_repository(Box::new(repository)).unwrap());
    let results = Results::attached(&accounts);
    (accounts, results)
}

/// A server whose database stands still till `open` is dropped: every write of it waits there.
struct Server {
    dir: PathBuf,
    accounts: Arc<GameAccounts>,
    results: Arc<Results>,
    settling: Arc<Settling>,
    settler: Settler,
    open: Option<Sender<()>>,
}

impl Server {
    fn new(name: &str) -> Self {
        let dir = temp_dir(name);
        let repository = SqliteGameRepository::open(&dir.join("srp.db")).unwrap();
        let accounts = Arc::new(GameAccounts::with_repository(Box::new(repository)).unwrap());
        let (open, shut) = mpsc::channel::<()>();
        let shut = Mutex::new(shut);
        // Before the results' own hook: the history waits behind it too.
        accounts.on_flush(Box::new(move |_| {
            let _ = shut.lock().unwrap().recv();
        }));
        let results = Results::attached(&accounts);
        accounts.get_or_create(ALICE, "Alice").locked().quest_faction = 1;
        let settling = Settling::start().unwrap();
        let settler = Settler::new(
            Arc::new(SessionStore::new()),
            accounts.clone(),
            results.clone(),
            Inbox::new(),
            settling.clone(),
        );
        Self { dir, accounts, results, settling, settler, open: Some(open) }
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

    /// The database moves again.
    fn database_moves(&mut self) {
        self.open = None;
    }
}

/// Two matches end while the database stands still: the thread that plays goes on at once, nobody is shown a result, and
/// what Alice buys meanwhile is bought from the money both paid her. Then all of it is written, once, in order.
#[test]
fn a_database_that_stands_still_holds_neither_the_matches_nor_what_a_player_has() {
    let mut server = Server::new("stands");
    let held = [server.ends(1), server.ends(2)];
    assert!(held.iter().all(|&held| held < Duration::from_secs(1)), "{held:?}");
    let paid = server.account();
    assert!(server.results.take_unseen(ALICE).is_none(), "shown before it was written");
    assert!(!server.results.has_unseen(ALICE));
    assert!(!server.settling.finish(Duration::from_millis(200)), "written past a database that stands still");

    let price = paid.generic_money / 2;
    assert!(price > 0, "the matches paid nothing: {paid:?}");
    server.accounts.get(ALICE).unwrap().locked().generic_money -= price;
    server.accounts.mark_dirty(ALICE);
    let after = server.account();

    server.database_moves();
    assert!(server.settling.finish(MINUTE));
    let unseen = server.results.take_unseen(ALICE).expect("shown once written");
    assert_eq!(unseen.report.match_id, 2, "the last to end is the one shown");
    server.accounts.flush();

    let (kept, results) = opened(&server.dir);
    assert_eq!(*kept.get(ALICE).unwrap().locked(), after);
    assert!([1, 2].iter().all(|&id| results.find(id).is_some()), "both reports are kept");
    assert!(kept.history().unwrap().player(ALICE).unwrap().is_some(), "and her history");
}

/// A server is stopped while a match's end waits for its database: it waits for it, and the player is paid once.
#[test]
fn a_server_that_stops_writes_the_ends_that_wait_first() {
    let mut server = Server::new("stops");
    server.ends(1);
    let paid = server.account();
    let open = server.open.take();
    let moves = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(open);
    });
    assert!(server.settling.finish(MINUTE));
    moves.join().unwrap();
    server.accounts.flush();

    let (kept, results) = opened(&server.dir);
    assert_eq!(*kept.get(ALICE).unwrap().locked(), paid);
    assert_eq!(results.take_unseen(ALICE).expect("not shown before the stop").report.match_id, 1);
}
