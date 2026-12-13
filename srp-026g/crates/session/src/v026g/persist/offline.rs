//! Offline mode (`docs/notes/offline-mode.md`) in the database:
//!
//! - `g26_offline_cutoffs`, the real server's: the end of the last offline
//!   match an account took ([`crate::v026g::Account::offline_cutoff`]),
//!   written with the account, so the rewards and the cutoff are kept
//!   together or not at all;
//! - `g26_offline_journal` and `g26_offline_logins`, `srp_offline`'s: the
//!   bot matches' rewards still to send ([`Journal`]), and each local
//!   account's user name and password digest to send them with;
//! - the account as it travels ([`account_copy`], [`read_account_copy`]):
//!   these same tables, of one account, in a database of its own,
//!   deflated.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, MAIN_DB, OptionalExtension, params};

use super::super::account::Account;
use super::super::offline::{Digest, UnixTime};
use super::{GameRepository, SqliteGameRepository, migrate, write_account};
use crate::persist::{PersistError, Scratch, connect};
use crate::{LockExt, UserName};

/// The schema step that adds the tables.
pub(super) const MIGRATION: &str = "
    CREATE TABLE g26_offline_cutoffs (
        account_id INTEGER PRIMARY KEY REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        ended_at   INTEGER NOT NULL
    );
    CREATE TABLE g26_offline_journal (
        id         INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL,
        record     BLOB NOT NULL
    );
    CREATE TABLE g26_offline_logins (
        account_id INTEGER PRIMARY KEY,
        user_name  TEXT NOT NULL,
        digest     TEXT NOT NULL
    );
    ";

/// The account's cutoff; none before its first offline match taken.
pub(super) fn load(
    connection: &Connection,
    account_id: u32,
) -> Result<Option<UnixTime>, PersistError> {
    let ended_at: Option<i64> = connection
        .query_row(
            "SELECT ended_at FROM g26_offline_cutoffs WHERE account_id = ?1",
            [account_id],
            |row| row.get(0),
        )
        .optional()?;
    ended_at
        .map(|ended_at| {
            u64::try_from(ended_at)
                .map(UnixTime)
                .map_err(|_| PersistError::BadRow(account_id, format!("offline cutoff {ended_at}")))
        })
        .transpose()
}

/// Replaces the account's cutoff.
pub(super) fn save(
    connection: &Connection,
    account_id: u32,
    cutoff: Option<UnixTime>,
) -> Result<(), PersistError> {
    match cutoff {
        None => {
            connection.execute(
                "DELETE FROM g26_offline_cutoffs WHERE account_id = ?1",
                [account_id],
            )?;
        }
        Some(UnixTime(ended_at)) => {
            connection.execute(
                "INSERT INTO g26_offline_cutoffs (account_id, ended_at) VALUES (?1, ?2)
                 ON CONFLICT(account_id) DO UPDATE SET ended_at = excluded.ended_at",
                params![account_id, ended_at.min(i64::MAX as u64) as i64],
            )?;
        }
    }
    Ok(())
}

/// The account's id in its copy.
const COPY_ID: u32 = 1;

/// The most a copy may inflate to: an account's tables are some hundred
/// KiB; a copy past this is no account's.
const MOST_COPY: u64 = 64 << 20;

/// `account` as it travels: its `g26_*` rows, written as the repository
/// writes them, in a database of their own, its bytes deflated.
pub fn account_copy(account: &Account) -> Result<Vec<u8>, PersistError> {
    let connection = in_memory()?;
    migrate(&connection)?;
    write_account(&connection, COPY_ID, account)?;
    let data = connection.serialize(MAIN_DB)?;
    let mut deflated = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    deflated
        .write_all(&data)
        .and_then(|()| deflated.finish())
        .map_err(|error| PersistError::Io("an account's copy".into(), error))
}

/// The account of a copy ([`account_copy`]) as the repository reads it,
/// its tables brought to this code's schema first. A copy of a newer
/// schema is refused ([`PersistError::NewerSchema`]), as is one that
/// holds no single account. The game data must be this process's: a face
/// is read by it.
pub fn read_account_copy(deflated: &[u8]) -> Result<Account, PersistError> {
    let bad = |why: &str| PersistError::BadRow(COPY_ID, format!("an account's copy: {why}"));
    let mut data = Vec::new();
    flate2::read::DeflateDecoder::new(deflated)
        .take(MOST_COPY + 1)
        .read_to_end(&mut data)
        .map_err(|_| bad("not deflated"))?;
    if data.len() as u64 > MOST_COPY {
        return Err(bad("too large"));
    }
    let mut connection = in_memory()?;
    connection.deserialize_read_exact(MAIN_DB, data.as_slice(), data.len(), false)?;
    migrate(&connection)?;
    let mut repository = SqliteGameRepository {
        connection,
        path: "an account's copy".into(),
        history: super::History::NotKept,
    };
    match <[_; 1]>::try_from(repository.load_all()?) {
        Ok([(COPY_ID, account)]) => Ok(account),
        _ => Err(bad("not one account")),
    }
}

/// A database in memory, with nothing of it in a file ([`Scratch::Memory`]).
fn in_memory() -> Result<Connection, PersistError> {
    let connection = Connection::open_in_memory()?;
    connection.pragma_update(None, "temp_store", Scratch::Memory.temp_store())?;
    crate::nickname_key::sqlite_collation(&connection)?;
    connection.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(connection)
}

/// One bot match's record in the journal, waiting to be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub id: JournalId,
    /// The record as it goes to the real server (`offline::BotMatch::record`).
    pub record: Vec<u8>,
}

/// A row of the journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalId(i64);

/// A local account that signed in offline: what its waiting records are sent
/// with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Login {
    pub account_id: u32,
    pub user_name: UserName,
    pub digest: Digest,
}

/// `srp_offline`'s journal: each bot match's record, by local account, from
/// its settlement until the real server answered for it, and the user
/// name and digest each account last signed in with. Its own connection to
/// the accounts' database.
pub struct Journal {
    connection: Mutex<Connection>,
}

impl Journal {
    /// The journal of the database at `path`, its tables brought to the
    /// newest schema.
    pub fn open(path: &Path) -> Result<Self, PersistError> {
        let connection = connect(path, Scratch::Memory)?;
        migrate(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Keeps a settled bot match's `record` for `account_id`.
    pub fn record(&self, account_id: u32, record: &[u8]) -> Result<(), PersistError> {
        self.connection.locked().execute(
            "INSERT INTO g26_offline_journal (account_id, record) VALUES (?1, ?2)",
            params![account_id, record],
        )?;
        Ok(())
    }

    /// The account's records not answered for yet, oldest first.
    pub fn waiting(&self, account_id: u32) -> Result<Vec<Waiting>, PersistError> {
        let connection = self.connection.locked();
        let mut statement = connection.prepare_cached(
            "SELECT id, record FROM g26_offline_journal WHERE account_id = ?1 ORDER BY id",
        )?;
        let rows = statement.query_map([account_id], |row| {
            Ok(Waiting {
                id: JournalId(row.get(0)?),
                record: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The real server answered for these records: they are gone.
    pub fn answered(&self, ids: &[JournalId]) -> Result<(), PersistError> {
        let mut connection = self.connection.locked();
        let transaction = connection.transaction()?;
        for id in ids {
            transaction.execute("DELETE FROM g26_offline_journal WHERE id = ?1", [id.0])?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// The account signed in as `user_name` with `digest`.
    pub fn signed_in(
        &self,
        account_id: u32,
        user_name: &UserName,
        digest: &Digest,
    ) -> Result<(), PersistError> {
        self.connection.locked().execute(
            "INSERT INTO g26_offline_logins (account_id, user_name, digest) VALUES (?1, ?2, ?3)
             ON CONFLICT(account_id) DO UPDATE SET
                user_name = excluded.user_name, digest = excluded.digest",
            params![account_id, user_name.as_str(), digest.as_str()],
        )?;
        Ok(())
    }

    /// Every account that signed in offline, by id. A row that is no user
    /// name or digest is an error.
    pub fn logins(&self) -> Result<Vec<Login>, PersistError> {
        let connection = self.connection.locked();
        let mut statement = connection.prepare_cached(
            "SELECT account_id, user_name, digest FROM g26_offline_logins ORDER BY account_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut logins = Vec::new();
        for row in rows {
            let (account_id, user_name, digest) = row?;
            let bad =
                |what: &str| PersistError::BadRow(account_id, format!("offline login: {what}"));
            logins.push(Login {
                account_id,
                user_name: user_name.parse().map_err(|_| bad("user name"))?,
                digest: Digest::parse(digest.as_bytes()).ok_or_else(|| bad("digest"))?,
            });
        }
        Ok(logins)
    }
}
