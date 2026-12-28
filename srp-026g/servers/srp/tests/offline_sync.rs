//! Offline mode's sync, in-process and for real (`docs/notes/offline-mode.md`):
//! a real login server on a free port, an offline server's journal in a
//! database of its own, and what `srp_offline sync` does between them. The
//! journal's matches are taken into the real account; the same matches sent
//! again are before its cutoff and give nothing; a match that overlaps the
//! last one taken is refused. A clock far ahead loses nothing, a drop the
//! tables cannot give costs the match only its drop, and a sync never claims
//! an account whose password was reset. And what the offline server puts into
//! its journal when a match ends, beside what the real one pays for the same.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lobby_server::v026g::Inbox;
use login_server::offline_sync::{self, Profile, Real, Refused, Sent, SyncError};
use login_server::sealed::test_key;
use login_server::v026g::{Endpoint, RevisionGate};
use match_server::v026g::{MatchEnd, MatchResult, PlayerResult, ResultsSink};
use session::v026g::match_kind::{BotsFrom, MatchKind};
use session::v026g::offline::{
    self as offline_rules, BotMatch, Digest, Journal, Refusal, UnixTime, Verdict,
};
use session::v026g::replays::ReplayId;
use session::v026g::rewards::{Results, Reward};
use session::v026g::{Account, GameAccounts, pvb};
use session::{LockExt, SessionStore, UserName};
use srp::v026g::Settler;
use srp::v026g::settling::Settling;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::drops::{Drops, Rng, match_drop};
use survarium::v026g::maps::{GameMode, MapId};
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, event};

/// Team Deathmatch on level_01, a map played against bots.
const MAP: MapId = MapId::new(117);

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("srp-offline-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The real server's login server, as srp starts it, on a free port.
fn real_server(store: Arc<SessionStore>, accounts: Arc<GameAccounts>) -> Real {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let endpoint = Endpoint {
        public_host: "127.0.0.1".into(),
        lobby_host: "127.0.0.1".into(),
        lobby_port: 1235,
        local_peers: true,
        key: test_key(),
        revision_gate: RevisionGate::default(),
        relays: Default::default(),
        profile: Arc::new(Profile::Online),
    };
    std::thread::spawn(move || login_server::v026g::serve(&listener, store, accounts, &endpoint));
    Real {
        address,
        key: test_key().public(),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A match against bots from `start` to `end` seconds before now.
fn played(start: u64, end: u64, drop: Option<survarium::v026g::drops::Drop>) -> BotMatch {
    BotMatch {
        start: UnixTime(now() - start),
        end: UnixTime(now() - end),
        map: MAP,
        silver: 20_000,
        experience: 300,
        reputation: None,
        drop,
    }
}

/// `records` sent for `user_name` and `digest` by an offline server whose clock says `offline_now`.
fn sync(
    real: &Real,
    user_name: &UserName,
    digest: &Digest,
    offline_now: u64,
    records: &[&BotMatch],
) -> Result<offline_sync::Synced, SyncError> {
    let records: Vec<Vec<u8>> = records.iter().map(|record| record.record()).collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    offline_sync::sync(
        &real.address,
        real.key,
        user_name,
        digest,
        UnixTime(offline_now),
        &records,
    )
}

fn account(store: &SessionStore, accounts: &GameAccounts, user_name: &UserName) -> Account {
    let account_id = store.account_id_of(user_name).unwrap();
    accounts.get(account_id).unwrap().locked().clone()
}

#[test]
fn the_journal_is_taken_once_and_an_overlapping_match_is_refused() {
    assert!(pvb::MAPS.contains(&MAP));
    let (store, accounts) = (Arc::new(SessionStore::new()), Arc::new(GameAccounts::new()));
    let real = real_server(store.clone(), accounts.clone());
    let user_name: UserName = "offline-player".parse().unwrap();
    let digest = Digest::parse(b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd65").unwrap();
    let sync = |records: &[&BotMatch]| sync(&real, &user_name, &digest, now(), records);

    // A name the real server does not know is registered (sign-ups are
    // open), and its account comes back as a copy.
    let first = sync(&[]).unwrap();
    assert!(first.verdicts.is_empty());
    let before = offline_rules::read_account_copy(&first.copy).unwrap();
    assert_eq!(before, account(&store, &accounts, &user_name));
    assert_eq!(before.offline_cutoff, None);

    // What `srp_offline sync` sends: the journal of a local account.
    let dir = temp_dir("journal");
    let journal = Journal::open(&dir.join("srp.db")).unwrap();
    let local_id = 7;
    journal.signed_in(local_id, &user_name, &digest).unwrap();
    let drop = (0..64)
        .find_map(|seed| {
            match_drop(
                &Drops::shared().drop_card,
                Dictionary::shared(),
                &[],
                survarium::v026g::equipment_level::EquipmentLevel::One,
                &mut Rng::new(seed),
            )
        })
        .expect("a drop against bots");
    let (first_match, second_match) = (played(3000, 2400, Some(drop)), played(2000, 1400, None));
    for record in [&first_match, &second_match] {
        journal.record(local_id, &record.record()).unwrap();
    }
    assert_eq!(
        real.send_journal(&journal).unwrap(),
        Sent {
            answered: 1,
            failed: 0
        }
    );
    assert!(journal.waiting(local_id).unwrap().is_empty());
    let taken = account(&store, &accounts, &user_name);
    assert_eq!(taken.exp_total, before.exp_total + 600);
    assert!(taken.generic_money >= before.generic_money + 40_000);
    let owned = |account: &Account| {
        account
            .inventory
            .iter()
            .filter(|item| item.dict_id == drop.dict_id)
            .count()
    };
    assert_eq!(owned(&taken), owned(&before) + 1);

    // The same matches again: before the cutoff, nothing given.
    let again = sync(&[&first_match, &second_match]).unwrap();
    assert_eq!(account(&store, &accounts, &user_name), taken);
    assert_eq!(
        offline_rules::read_account_copy(&again.copy).unwrap(),
        taken
    );

    // One that starts before the last taken ended is refused; the next is taken.
    let (overlapping, later) = (played(1500, 900, None), played(800, 200, None));
    let last = sync(&[&overlapping, &later]).unwrap();
    assert_eq!(
        last.verdicts,
        [Verdict::Refused(Refusal::Overlaps), Verdict::Taken]
    );
    let after = account(&store, &accounts, &user_name);
    assert_eq!(after.exp_total, taken.exp_total + 300);

    // Another digest is refused, and nothing is taken.
    let wrong = Digest::parse(b"0000000000000000000000000000000000000000").unwrap();
    let refused = self::sync(&real, &user_name, &wrong, now(), &[]);
    assert!(
        matches!(refused, Err(SyncError::Refused(Refused::Password))),
        "{refused:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A player's clock a day fast: its matches are read on the real server's clock, and taken.
#[test]
fn a_fast_clock_loses_no_match() {
    let (store, accounts) = (Arc::new(SessionStore::new()), Arc::new(GameAccounts::new()));
    let real = real_server(store.clone(), accounts.clone());
    let user_name: UserName = "fast-clock".parse().unwrap();
    let digest = Digest::parse(b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd65").unwrap();
    const DAY: u64 = 24 * 60 * 60;
    let offline_now = now() + DAY;
    let fast = played(3000, 2400, None).shifted(DAY as i64);
    let synced = sync(&real, &user_name, &digest, offline_now, &[&fast]).unwrap();
    assert_eq!(synced.verdicts, [Verdict::Taken]);
    let cutoff = account(&store, &accounts, &user_name)
        .offline_cutoff
        .unwrap();
    assert!(
        cutoff.0 <= now() - 2400 + 5 && now() - 2400 <= cutoff.0 + 5,
        "{cutoff:?}"
    );
}

/// A drop the real server's tables cannot give: the match's silver and experience are taken, not the drop.
#[test]
fn a_drop_that_cannot_be_given_costs_the_match_only_its_drop() {
    let (store, accounts) = (Arc::new(SessionStore::new()), Arc::new(GameAccounts::new()));
    let real = real_server(store.clone(), accounts.clone());
    let user_name: UserName = "lost-drop".parse().unwrap();
    let digest = Digest::parse(b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd65").unwrap();
    let before = offline_rules::read_account_copy(
        &sync(&real, &user_name, &digest, now(), &[]).unwrap().copy,
    )
    .unwrap();
    let no_such_item = survarium::v026g::drops::Drop {
        dict_id: 0,
        count: 1,
        rarity: 0,
    };
    let played = played(3000, 2400, Some(no_such_item));
    let synced = sync(&real, &user_name, &digest, now(), &[&played]).unwrap();
    assert_eq!(synced.verdicts, [Verdict::TakenWithoutItsDrop]);
    let after = account(&store, &accounts, &user_name);
    assert_eq!(after.exp_total, before.exp_total + 300);
    assert_eq!(after.inventory, before.inventory);
}

/// An account whose password was reset is claimed by the game's own sign-in alone: a sync with any digest is refused,
/// and the game's sign-in after it still claims it.
#[test]
fn a_sync_never_claims_a_reset_password() {
    let (store, accounts) = (Arc::new(SessionStore::new()), Arc::new(GameAccounts::new()));
    let real = real_server(store.clone(), accounts.clone());
    let user_name: UserName = "reset-password".parse().unwrap();
    let digest = Digest::parse(b"f5358b98af5ac658c4a219f518bd0fa5ed2ffd65").unwrap();
    sync(&real, &user_name, &digest, now(), &[]).unwrap();
    let account_id = store.account_id_of(&user_name).unwrap();
    store.reset_password(account_id);
    let other = Digest::parse(b"1111111111111111111111111111111111111111").unwrap();
    let refused = sync(&real, &user_name, &other, now(), &[]);
    assert!(
        matches!(refused, Err(SyncError::Refused(Refused::Password))),
        "{refused:?}"
    );
    let claimed = store.sign_in_with_digest_from(
        &user_name,
        digest.as_bytes(),
        "127.0.0.1".parse().unwrap(),
        std::time::Instant::now(),
    );
    assert_eq!(
        claimed.map(|signed_in| signed_in.account_id()),
        Ok(account_id)
    );
}

/// The account the settler's tests below play, and their match.
const ALICE: u32 = 7;
const MATCH: u32 = 0x1234;

/// Alice's first match of her day: won against the server's bots, ten minutes long, settled by the server's settler, an
/// offline one with a `journal`. She was in it for `stays` seconds, each in a place of its own, and left all but the
/// last. Her reward and her account after it.
fn settled(journal: Option<Arc<Journal>>, stays: &[u32]) -> (Reward, Account) {
    let accounts = Arc::new(GameAccounts::new());
    accounts.get_or_create(ALICE, "Alice").locked().quest_faction = 1;
    let results = Arc::new(Results::new());
    let players = stays
        .iter()
        .enumerate()
        .map(|(index, stay)| {
            let last = index + 1 == stays.len();
            let mut statistics = PlayerStatistics::default();
            statistics.events[event::KILL][0] = 9;
            PlayerResult {
                place: index as u8,
                session_id: 100,
                account_id: ALICE,
                name: "Alice".into(),
                team: 0,
                driven: false,
                entered: true,
                present_at_end: last,
                left: !last,
                time_in_match_ms: stay * 1000,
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
                mission_page: None,
            }
        })
        .collect();
    let settling = Settling::start().unwrap();
    Settler::new(Arc::new(SessionStore::new()), accounts.clone(), results.clone(), Inbox::new(), settling.clone())
        .journaling(journal)
        .match_ended(MatchResult {
            match_id: MATCH,
            replay_id: ReplayId::new(MATCH, UNIX_EPOCH),
            map_id: MAP,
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
            players,
            kind: MatchKind::WithBots(BotsFrom::Play),
            story_bonus: 0,
            stashes_found: 0,
        });
    // The journal is written with the rest, off the caller's thread.
    assert!(settling.finish(std::time::Duration::from_secs(60)));
    let report = results.find(MATCH).expect("a settled match");
    assert_eq!(report.players.len(), 1, "her latest place alone");
    let account = accounts.get(ALICE).unwrap().locked().clone();
    (report.player(ALICE).unwrap().reward.clone(), account)
}

/// The first victory of an account's day, against bots, on the real server and on an offline one: the real one doubles
/// it and counts the day; the offline one, whose record carries a match's pay alone, does neither.
#[test]
fn an_offline_victory_is_not_doubled_and_counts_no_day() {
    let (online, online_account) = settled(None, &[600]);
    assert!(online.won && online.daily_bonus && online.daily_experience > 0);
    assert_eq!(online_account.extras.bonus.day, 1);

    let dir = temp_dir("one-victory");
    let journal = Arc::new(Journal::open(&dir.join("srp.db")).unwrap());
    let (offline, offline_account) = settled(Some(journal.clone()), &[600]);
    assert!(offline.won && !offline.daily_bonus);
    assert_eq!(offline.experience, online.played_experience());
    assert_eq!((offline.money, offline.quest_money), (online.money, 0));
    assert_eq!(offline_account.extras.bonus, Default::default());
    // It is offered no quest at the match's end either: the settlement does not look at them.
    assert!(offline_account.quests.is_empty() && !online_account.quests.is_empty());
    let waiting = journal.waiting(ALICE).unwrap();
    let [record] = &waiting[..] else {
        panic!("one record: {waiting:?}");
    };
    let record = BotMatch::parse(&record.record).unwrap();
    assert_eq!((record.silver, record.experience), (offline.money, offline.experience));
    assert_eq!(
        record.reputation.map(|paid| (paid.faction.get(), paid.points)),
        Some((1, offline.reputation))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The settler gives the rewards every place an account had: the minutes before it left and came back are of its stay
/// (`rewards::COUNTED_STAY_MS`), though its latest place alone is paid.
#[test]
fn the_time_of_a_place_left_counts_for_a_victory_against_bots() {
    for (stays, counts) in [(&[30][..], false), (&[400, 30][..], true), (&[60, 30][..], false)] {
        assert_eq!(settled(None, stays).0.daily_bonus, counts, "{stays:?}");
    }
}
