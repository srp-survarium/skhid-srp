//! Offline mode's sync, in-process and for real (`docs/notes/offline-mode.md`):
//! a real login server on a free port, an offline server's journal in a
//! database of its own, and what `srp_offline sync` does between them. The
//! journal's matches are taken into the real account; the same matches sent
//! again are before its cutoff and give nothing; a match that overlaps the
//! last one taken is refused.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use login_server::offline_sync::{self, Profile, Real, Refused, Sent, SyncError};
use login_server::sealed::test_key;
use login_server::v026g::{Endpoint, RevisionGate};
use session::v026g::offline::{
    self as offline_rules, BotMatch, Digest, Journal, Refusal, UnixTime, Verdict,
};
use session::v026g::{Account, GameAccounts, pvb};
use session::{LockExt, SessionStore, UserName};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::drops::{Drops, ItemLevels, Rng, roll};
use survarium::v026g::maps::MapId;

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
    let sync = |records: &[&BotMatch]| {
        let records: Vec<Vec<u8>> = records.iter().map(|record| record.record()).collect();
        let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
        offline_sync::sync(&real.address, real.key, &user_name, &digest, &records)
    };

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
            roll(
                &Drops::shared().drop_card,
                Dictionary::shared(),
                &[],
                ItemLevels::AtMost(pvb::DropLevels::DEFAULT.weights()),
                0,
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
    assert_eq!(taken.offline_cutoff, Some(second_match.end));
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
    assert_eq!(again.verdicts, [Verdict::Before, Verdict::Before]);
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
    assert_eq!(after.offline_cutoff, Some(later.end));

    // Another digest is refused, and nothing is taken.
    let wrong = Digest::parse(b"0000000000000000000000000000000000000000").unwrap();
    let refused = offline_sync::sync(&real.address, real.key, &user_name, &wrong, &[]);
    assert!(
        matches!(refused, Err(SyncError::Refused(Refused::Password))),
        "{refused:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
