//! 0.26g accounts kept across restarts, the way 0.21d's are
//! (`crate::persist`): a [`GameRepository`] takes a whole account and
//! decides where it goes. [`SqliteGameRepository`] keeps them in srp's
//! SQLite file; [`MemoryGameRepository`] in memory, for tests.
//!
//! The 0.26g state lives beside the 0.21d tables in the same `srp.db`, in
//! tables of its own (`g26_*`), keyed by the same account id. Their schema
//! is versioned on its own (`g26_meta`), not by the file's `user_version`,
//! which counts 0.21d's migrations: neither side has to know the other's
//! steps. Lists keep their order in a `seq` column, as 0.21d's do.

use quick_order::Order as QuickOrder;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension, params};

use super::account::{Account, Item, KIT_SLOTS, Kit, KitPerks, KitSlot, QuestInstance, Upgrade};
use survarium::v026g::faces::Faces;
use super::clans::Clan;
use super::moderation::AdminAction;
use crate::LockExt;
use crate::persist::{DB_FILE, DB_VAR, PersistError, Scratch, connect};

mod admin_actions;
mod balance;
mod clans;
mod comments;
mod drop_cards;
mod extras;
pub mod history;
mod item_names;
mod items;
mod level_stats;
mod map_plays;
mod mode_intro;
pub mod offline;
mod presets;
mod faces;
mod results;
mod reticles;
mod room_settings;
mod skill_builds;

/// The schema, step by step. Never change a step that shipped: add one.
const MIGRATIONS: &[&str] = &[
    // 1: the 0.26g account and everything it owns.
    "
    CREATE TABLE g26_accounts (
        account_id          INTEGER PRIMARY KEY,
        name                TEXT NOT NULL,
        clan_tag            TEXT NOT NULL,
        generic_money       INTEGER NOT NULL,
        premium_money       INTEGER NOT NULL,
        premium_until       INTEGER NOT NULL,
        exp_total           INTEGER NOT NULL,
        quest_faction       INTEGER NOT NULL,
        rating              INTEGER NOT NULL,
        rating_before       INTEGER NOT NULL,
        active_kit          INTEGER NOT NULL,
        autobuy             INTEGER NOT NULL,
        next_item_id        INTEGER NOT NULL,
        next_quest_instance INTEGER NOT NULL,
        tutorial_step       INTEGER NOT NULL,
        tutorial_done       INTEGER NOT NULL
    );
    CREATE TABLE g26_skills (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        seq        INTEGER NOT NULL,
        skill_id   INTEGER NOT NULL,
        points     INTEGER NOT NULL,
        PRIMARY KEY (account_id, seq)
    );
    CREATE TABLE g26_reputations (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        seq        INTEGER NOT NULL,
        faction    INTEGER NOT NULL,
        points     INTEGER NOT NULL,
        PRIMARY KEY (account_id, seq)
    );
    CREATE TABLE g26_items (
        account_id         INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        item_id            INTEGER NOT NULL,
        seq                INTEGER NOT NULL,
        dict_id            INTEGER NOT NULL,
        condition_or_stack INTEGER NOT NULL,
        repair_time        INTEGER NOT NULL,
        reroll_time        INTEGER NOT NULL,
        -- `id:state`, comma-separated; empty for none.
        modifications      TEXT NOT NULL,
        -- `id:a:value:param`, comma-separated; empty for none.
        upgrades           TEXT NOT NULL,
        PRIMARY KEY (account_id, item_id)
    );
    CREATE TABLE g26_kits (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        id         INTEGER NOT NULL,
        seq        INTEGER NOT NULL,
        name       TEXT NOT NULL,
        revision   INTEGER NOT NULL,
        PRIMARY KEY (account_id, id)
    );
    -- A slot names an item of the account and how many of it the kit takes.
    CREATE TABLE g26_kit_slots (
        account_id INTEGER NOT NULL,
        kit_id     INTEGER NOT NULL,
        slot       INTEGER NOT NULL,
        item_id    INTEGER NOT NULL,
        count      INTEGER NOT NULL,
        PRIMARY KEY (account_id, kit_id, slot),
        FOREIGN KEY (account_id, kit_id)
            REFERENCES g26_kits(account_id, id) ON DELETE CASCADE
    );
    CREATE TABLE g26_quests (
        account_id  INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        instance_id INTEGER NOT NULL,
        seq         INTEGER NOT NULL,
        quest_id    INTEGER NOT NULL,
        games       INTEGER NOT NULL,
        expires_at  INTEGER NOT NULL,
        PRIMARY KEY (account_id, instance_id)
    );
    CREATE TABLE g26_quest_cooldowns (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        seq        INTEGER NOT NULL,
        quest_id   INTEGER NOT NULL,
        until      INTEGER NOT NULL,
        PRIMARY KEY (account_id, seq)
    );
    ",
    // 2: the auto-repair box, the tutorial's steps and the daily bonus
    // (`extras`).
    extras::MIGRATION,
    // 3: clans, their ranks and members (`clans`).
    clans::MIGRATION,
    // 4: what an item keeps of its modification changes (`items`).
    items::MIGRATION,
    // 5: the matches an account was put in, by map (`map_plays`).
    map_plays::MIGRATION,
    // 6: the finished matches' reports and play periods (`results`).
    results::MIGRATION,
    // 7: the balance rating the sides of a match are made with (`balance`).
    balance::MIGRATION,
    // 8: the settings of an account's last room made by hand (`room_settings`).
    room_settings::MIGRATION,
    // 9: the audit trail of the admin's account moderation (`admin_actions`).
    admin_actions::MIGRATION,
    // 10: the matches an account used a drop card on (`drop_cards`).
    drop_cards::MIGRATION,
    // 11: an account's kit presets and the active one (`presets`).
    presets::MIGRATION,
    // 12: an account's kills and deaths by the matches' equipment level
    // (`level_stats`).
    level_stats::MIGRATION,
    // 13: an account's matches of each mode with a notice (`mode_intro`).
    mode_intro::MIGRATION,
    // 14: none. It was the gold-to-silver conversion of #1523, which never
    // shipped; the one-off pay-back at that release's first start took its
    // place ([`PAID_BACK`]). The number stays.
    "",
    // 15: player reports and compliments.
    comments::MIGRATION,
    // 16: the shop's "Hide owned" box (`extras`).
    extras::SHOP_OWNED_MIGRATION,
    // 17: the PIN of an account's last room made by hand (`room_settings`).
    room_settings::PIN_MIGRATION,
    // 18: the match history and its totals (`history`).
    history::MIGRATION,
    // 19: the face an account chose (`faces`).
    faces::MIGRATION,
    // 20: what a player did with each weapon (`history`).
    history::WEAPONS_MIGRATION,
    // 21: the average score list from five matches (`history`).
    history::SCORE_AVG_BOUND_MIGRATION,
    // 22: the names an account leaves (`history`).
    history::NAMES_MIGRATION,
    // 23: what each kit and preset kit makes of Artifact Container's slot (`presets`).
    presets::CONTAINER_MIGRATION,
    // 24: what each kit and preset kit makes of every perk's slot (`presets`).
    presets::PERK_MIGRATION,
    // 25: the experience each match paid for its play, and its sums (`history`).
    history::EXPERIENCE_MIGRATION,
    // 26: each preset kit's name, the saved presets given the kits' names (`presets`).
    presets::NAMES_MIGRATION,
    // 27: matches of before the history, their source, a line's unknown
    // rating, and the order by the matches' end (`history`).
    history::BACKFILL_MIGRATION,
    // 28: each kit's and preset kit's quick keys (`presets`).
    presets::QUICK_KEYS_MIGRATION,
    // Existing instances receive their own starting cursor, including items with a paid offer.
    "ALTER TABLE g26_items ADD COLUMN roll_seed INTEGER NOT NULL DEFAULT 0;
     UPDATE g26_items SET roll_seed = random() & 4294967295;",
    // 30: several skill builds and each loadout's (`skill_builds`).
    skill_builds::MIGRATION,
    // 31: the icon a player picks for a skill build (`skill_builds`).
    skill_builds::ICONS_MIGRATION,
    // 32: the names an account gave its weapons and armour (`item_names`).
    item_names::MIGRATION,
    // 33: a match's play, end, team size, revision and equipment level, and
    // whether a line was in it all along: the site's bot runs (`history`).
    history::PLAY_MIGRATION,
    // 34: the names an account gave its loadouts (`item_names`).
    item_names::LOADOUTS_MIGRATION,
    // 35: offline mode: the real server's cutoffs, srp_offline's journal and
    // logins (`offline`).
    offline::MIGRATION,
    // 36: what the humans of a match against the server's bots did to each
    // other (`history`).
    history::AGAINST_HUMANS_MIGRATION,
    // 37: those matches counted in the totals' matches of the humans who
    // fought each other in them (`history`).
    history::MIXED_MATCHES_MIGRATION,
    // 38: the reticle each account chose for each of its scope items (`reticles`).
    reticles::MIGRATION,
    // 39: the ranks a skill build buys with armour sets' skill points (`skill_builds`).
    skill_builds::SET_RANKS_MIGRATION,
    // 40: an account's last room made by hand may be one with bots (`room_settings`).
    room_settings::BOTS_MIGRATION,
    // 41: a match of the history may be a mission (`history`).
    history::MISSION_MIGRATION,
];

/// The child tables of an account, children of children first.
const CHILD_TABLES: &[&str] = &[
    "g26_kit_slots",
    "g26_kits",
    "g26_items",
    "g26_skills",
    "g26_reputations",
    "g26_quests",
    "g26_quest_cooldowns",
];

/// Where 0.26g accounts are kept. Each call stands alone: a save is one
/// transaction, so a crash leaves an account either as it was or as it is.
pub trait GameRepository: Send {
    /// Store feedback before acknowledging it. An identical choice by the same
    /// sender about the same target on the same UTC day is already stored.
    fn save_player_comment(
        &mut self,
        _comment: &super::comments::StoredComment,
    ) -> Result<(), PersistError> {
        Err(PersistError::NotWritten(
            "player comments are not supported by this repository".into(),
        ))
    }
    /// The target's latest feedback, newest first.
    fn player_comments(
        &mut self,
        _target: u32,
        _limit: usize,
    ) -> Result<Vec<super::comments::StoredComment>, PersistError> {
        Err(PersistError::NotWritten(
            "player comments are not supported by this repository".into(),
        ))
    }
    /// Every account, by id.
    fn load_all(&mut self) -> Result<Vec<(u32, Account)>, PersistError>;
    /// Write one account whole, replacing what was kept of it.
    fn save(&mut self, account_id: u32, account: &Account) -> Result<(), PersistError>;
    /// Where it keeps them, for the log.
    fn describe(&self) -> String;
    /// Every clan, by id. (A repository that keeps none has none.)
    fn load_clans(&mut self) -> Result<Vec<Clan>, PersistError> {
        Ok(Vec::new())
    }
    /// Write one clan whole, replacing what was kept of it.
    fn save_clan(&mut self, _clan: &Clan) -> Result<(), PersistError> {
        Ok(())
    }
    /// Forget a clan that was disbanded.
    fn delete_clan(&mut self, _clan_id: u32) -> Result<(), PersistError> {
        Ok(())
    }
    /// What `rewards::Results` keeps across a restart: `(key, body)` rows,
    /// by key. (A repository that keeps none has none.)
    fn load_results(&mut self) -> Result<Vec<(String, String)>, PersistError> {
        Ok(Vec::new())
    }
    /// Write one of those rows, replacing what was kept under its key.
    fn save_result(&mut self, _key: &str, _body: &str) -> Result<(), PersistError> {
        Ok(())
    }
    /// Forget one of those rows.
    fn delete_result(&mut self, _key: &str) -> Result<(), PersistError> {
        Ok(())
    }
    /// The admin's change of an account and its rows of the audit trail
    /// ([`AdminAction`]), together: both are kept or neither. `account`:
    /// the account to write whole too, `None` when what is kept of it has
    /// the change already. (A repository that keeps no audit trail writes
    /// the account only.)
    fn save_admin(
        &mut self,
        account_id: u32,
        account: Option<&Account>,
        _actions: &[AdminAction],
    ) -> Result<(), PersistError> {
        match account {
            Some(account) => self.save(account_id, account),
            None => Ok(()),
        }
    }
    /// The account's latest `limit` rows of the audit trail, the newest
    /// first.
    fn admin_actions(
        &mut self,
        _account_id: u32,
        _limit: usize,
    ) -> Result<Vec<AdminAction>, PersistError> {
        Ok(Vec::new())
    }
    /// Keeps a finished match in the history ([`history`]). (A repository
    /// that keeps no history: nothing.)
    fn record_match(&mut self, _record: &history::MatchRecord) -> Result<(), PersistError> {
        Ok(())
    }
    /// A reader of the history for the site, on connections of its own.
    /// (A repository that keeps no history: `None`.)
    fn history(&self) -> Result<Option<history::MatchHistory>, PersistError> {
        Ok(None)
    }
}

/// Accounts kept in memory. Clones share one set, so a test can keep one
/// and give a store another.
#[derive(Clone, Default)]
pub struct MemoryGameRepository {
    inner: Arc<Mutex<(HashMap<u32, Account>, usize)>>,
    clans: Arc<Mutex<HashMap<u32, Clan>>>,
    results: Arc<Mutex<std::collections::BTreeMap<String, String>>>,
    admin_actions: Arc<Mutex<Vec<AdminAction>>>,
    player_comments: Arc<Mutex<Vec<super::comments::StoredComment>>>,
    /// Account writes and audit rows fail while it is on: a database
    /// refusing them.
    failing: Arc<Mutex<bool>>,
    /// Account writes fail while it is on, audit rows alone do not.
    failing_accounts: Arc<Mutex<bool>>,
    /// Account writes wait while it is held ([`Self::hold_saves`]).
    gate: Arc<Mutex<()>>,
    /// Account writes waiting at the gate now.
    held: Arc<std::sync::atomic::AtomicUsize>,
}

impl MemoryGameRepository {
    /// How many accounts were written so far.
    pub fn saves(&self) -> usize {
        self.inner.locked().1
    }

    pub fn get(&self, account_id: u32) -> Option<Account> {
        self.inner.locked().0.get(&account_id).cloned()
    }

    /// Make every account write and audit row fail (with `BadRow`), or
    /// work again: a database that refuses them, for tests.
    pub fn fail_saves(&self, failing: bool) {
        *self.failing.locked() = failing;
    }

    /// Make every account write fail, while audit rows written alone
    /// still work: a database that refuses the account only, for tests.
    pub fn fail_account_saves(&self, failing: bool) {
        *self.failing_accounts.locked() = failing;
    }

    /// Account writes wait until the guard is dropped: a saver busy with a
    /// long pass, for tests.
    pub fn hold_saves(&self) -> std::sync::MutexGuard<'_, ()> {
        self.gate.locked()
    }

    /// How many account writes wait at [`Self::hold_saves`] now.
    pub fn saves_held(&self) -> usize {
        self.held.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Every row of the audit trail written so far, the oldest first.
    pub fn all_admin_actions(&self) -> Vec<AdminAction> {
        self.admin_actions.locked().clone()
    }
}

impl GameRepository for MemoryGameRepository {
    fn save_player_comment(
        &mut self,
        comment: &super::comments::StoredComment,
    ) -> Result<(), PersistError> {
        if *self.failing.locked() {
            return Err(PersistError::NotWritten("disk full".into()));
        }
        let mut comments = self.player_comments.locked();
        if !comments.iter().any(|kept| kept.same_daily_choice(comment)) {
            comments.push(comment.clone());
        }
        Ok(())
    }

    fn player_comments(
        &mut self,
        target: u32,
        limit: usize,
    ) -> Result<Vec<super::comments::StoredComment>, PersistError> {
        Ok(self
            .player_comments
            .locked()
            .iter()
            .rev()
            .filter(|comment| comment.target_id == target)
            .take(limit)
            .cloned()
            .collect())
    }

    fn load_all(&mut self) -> Result<Vec<(u32, Account)>, PersistError> {
        let inner = self.inner.locked();
        let mut accounts: Vec<(u32, Account)> = inner
            .0
            .iter()
            .map(|(&id, account)| (id, account.clone()))
            .collect();
        accounts.sort_by_key(|&(id, _)| id);
        Ok(accounts)
    }

    fn save(&mut self, account_id: u32, account: &Account) -> Result<(), PersistError> {
        {
            use std::sync::atomic::Ordering::SeqCst;
            self.held.fetch_add(1, SeqCst);
            let _gate = self.gate.locked();
            self.held.fetch_sub(1, SeqCst);
        }
        if *self.failing.locked() || *self.failing_accounts.locked() {
            return Err(PersistError::BadRow(account_id, "disk full".into()));
        }
        let mut inner = self.inner.locked();
        inner.0.insert(account_id, account.clone());
        inner.1 += 1;
        Ok(())
    }

    fn describe(&self) -> String {
        "memory".to_owned()
    }

    fn load_clans(&mut self) -> Result<Vec<Clan>, PersistError> {
        let mut clans: Vec<Clan> = self.clans.locked().values().cloned().collect();
        clans.sort_by_key(|clan| clan.id);
        Ok(clans)
    }

    fn save_clan(&mut self, clan: &Clan) -> Result<(), PersistError> {
        self.clans.locked().insert(clan.id, clan.clone());
        Ok(())
    }

    fn delete_clan(&mut self, clan_id: u32) -> Result<(), PersistError> {
        self.clans.locked().remove(&clan_id);
        Ok(())
    }

    fn load_results(&mut self) -> Result<Vec<(String, String)>, PersistError> {
        Ok(self
            .results
            .locked()
            .iter()
            .map(|(key, body)| (key.clone(), body.clone()))
            .collect())
    }

    fn save_result(&mut self, key: &str, body: &str) -> Result<(), PersistError> {
        self.results
            .locked()
            .insert(key.to_owned(), body.to_owned());
        Ok(())
    }

    fn delete_result(&mut self, key: &str) -> Result<(), PersistError> {
        self.results.locked().remove(key);
        Ok(())
    }

    fn save_admin(
        &mut self,
        account_id: u32,
        account: Option<&Account>,
        actions: &[AdminAction],
    ) -> Result<(), PersistError> {
        // Both or neither, as one transaction.
        if *self.failing.locked() || (account.is_some() && *self.failing_accounts.locked()) {
            return Err(PersistError::BadRow(account_id, "disk full".into()));
        }
        if let Some(account) = account {
            self.save(account_id, account)?;
        }
        self.admin_actions.locked().extend_from_slice(actions);
        Ok(())
    }

    fn admin_actions(
        &mut self,
        account_id: u32,
        limit: usize,
    ) -> Result<Vec<AdminAction>, PersistError> {
        Ok(self
            .admin_actions
            .locked()
            .iter()
            .rev()
            .filter(|action| action.account_id == account_id)
            .take(limit)
            .cloned()
            .collect())
    }
}

/// 0.26g accounts in srp's SQLite file.
pub struct SqliteGameRepository {
    connection: Connection,
    path: PathBuf,
    history: History,
}

/// Whether a repository keeps the match history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum History {
    Kept,
    /// `srp_offline`'s: offline matches never enter a history (`docs/notes/offline-mode.md`).
    NotKept,
}

impl SqliteGameRepository {
    /// Open (or create) the database at `path` and bring the 0.26g tables
    /// to the newest schema. Refuses tables newer than this code.
    pub fn open(path: &Path) -> Result<Self, PersistError> {
        Self::open_keeping(path, Scratch::Files, History::Kept)
    }

    fn open_keeping(path: &Path, scratch: Scratch, history: History) -> Result<Self, PersistError> {
        let connection = connect(path, scratch)?;
        migrate(&connection)?;
        Ok(Self {
            connection,
            path: path.to_owned(),
            history,
        })
    }

    /// `<dir>/srp.db`, the directory made if missing.
    pub fn open_in(dir: &Path) -> Result<Self, PersistError> {
        std::fs::create_dir_all(dir).map_err(|error| PersistError::Io(dir.to_owned(), error))?;
        Self::open(&dir.join(DB_FILE))
    }

    /// [`Self::open_in`] for `srp_offline`: no match history is kept, and
    /// nothing of SQLite's is written outside `dir` ([`Scratch::Memory`]).
    pub fn open_offline_in(dir: &Path) -> Result<Self, PersistError> {
        std::fs::create_dir_all(dir).map_err(|error| PersistError::Io(dir.to_owned(), error))?;
        Self::open_keeping(&dir.join(DB_FILE), Scratch::Memory, History::NotKept)
    }

    /// The repository srp's environment asks for: `None` with `SRP_DB=off`
    /// (or empty), else `<SRP_DATA_DIR>/srp.db`. Open the 0.21d repository
    /// first (`crate::persist::open_from_env`): it backs the file up.
    pub fn from_env() -> Result<Option<Self>, PersistError> {
        if let Ok(value) = std::env::var(DB_VAR) {
            let value = value.trim();
            if value.is_empty() || value.eq_ignore_ascii_case("off") {
                return Ok(None);
            }
        }
        Self::open_in(&crate::persist::data_dir()).map(Some)
    }

    /// The schema version of the 0.26g tables.
    pub fn version(&self) -> Result<i64, PersistError> {
        schema_version(&self.connection)
    }

    /// Counts the public matches of two to five accounts written before
    /// two were enough, once in the database's life
    /// ([`history::recount_few_players`]); `None` when it was done before.
    pub fn recount_few_players_once(&mut self) -> Result<Option<history::Recount>, PersistError> {
        history::recount_few_players(&mut self.connection)
    }

    /// Makes the history's rows of `retired` copies their plain items',
    /// once in the database's life ([`history::retired_to_plain`]); `None`
    /// when it was done before.
    pub fn history_retired_to_plain_once(
        &mut self,
        retired: &[history::CopyToPlain],
    ) -> Result<Option<Vec<(history::CopyToPlain, history::PlainRows)>>, PersistError> {
        history::retired_to_plain(&mut self.connection, history::RETIRED_MADE_PLAIN, retired)
    }

    /// Merge weapon forms into their base, once per migration version
    /// (`history::FORMS_MADE_BASE`). v101 could write forms after the first pass.
    pub fn history_forms_to_base_once(
        &mut self,
        forms: &[history::CopyToPlain],
    ) -> Result<Option<Vec<(history::CopyToPlain, history::PlainRows)>>, PersistError> {
        history::retired_to_plain(&mut self.connection, history::FORMS_MADE_BASE, forms)
    }
}

/// The `g26_meta` key the one-off pay-back of the silver-only release
/// (2026-11-08: gold and the vouchers but the drop card paid back in silver,
/// `docs/notes/silver-only.md`) set in the live database. The pay-back has
/// done its work and is gone; the mark stays in the file, and its name here.
pub const PAID_BACK: &str = "silver_only_paid_back";

fn schema_version(connection: &Connection) -> Result<i64, PersistError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS g26_meta (
            key   TEXT PRIMARY KEY,
            value INTEGER NOT NULL
        );",
    )?;
    let version: Option<i64> = connection
        .query_row(
            "SELECT value FROM g26_meta WHERE key = 'schema'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(version.unwrap_or(0))
}

/// The steps that make anew a table others refer to, SQLite's way for that (`lang_altertable`, "Making Other Kinds Of
/// Table Schema Changes"): with foreign keys off, for dropping the old table would delete every row that refers to it,
/// and the references counted before the step is committed.
const REMAKES: &[&str] = &[history::MISSION_MIGRATION];

/// Apply the steps the file lacks, each in its own transaction with its
/// version.
fn migrate(connection: &Connection) -> Result<(), PersistError> {
    let found = schema_version(connection)?;
    let known = MIGRATIONS.len() as i64;
    if found > known {
        return Err(PersistError::NewerSchema { found, known });
    }
    for (index, step) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let started = std::time::Instant::now();
        if REMAKES.contains(step) {
            // The setting can not change inside a transaction.
            let enforced: bool = connection.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
            connection.pragma_update(None, "foreign_keys", false)?;
            let made = apply(connection, index, step, References::Counted);
            connection.pragma_update(None, "foreign_keys", enforced)?;
            made?;
        } else {
            apply(connection, index, step, References::Enforced)?;
        }
        log::info!("0.26g account tables upgraded to version {} in {:.2} s", index + 1, started.elapsed().as_secs_f32());
    }
    Ok(())
}

/// What holds the references between rows while a step runs.
#[derive(Clone, Copy)]
enum References {
    /// The database itself: foreign keys are as the connection has them.
    Enforced,
    /// Nothing: the rows that refer to nothing are counted before and after, and the step must add none.
    Counted,
}

/// Step `index` of [`MIGRATIONS`] with its version, in one transaction.
fn apply(connection: &Connection, index: usize, step: &str, references: References) -> Result<(), PersistError> {
    let transaction = connection.unchecked_transaction()?;
    let broken = || match references {
        References::Enforced => Ok(0),
        References::Counted => {
            transaction.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| row.get::<_, i64>(0))
        }
    };
    let before = broken()?;
    transaction.execute_batch(step)?;
    let rows = broken()? - before;
    if rows > 0 {
        return Err(PersistError::BrokenStep { step: index + 1, rows });
    }
    transaction.execute(
        "INSERT INTO g26_meta (key, value) VALUES ('schema', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [index as i64 + 1],
    )?;
    transaction.commit()?;
    Ok(())
}

fn modifications_text(item: &Item) -> String {
    item.modifications
        .iter()
        .map(|&(id, state)| format!("{id}:{}", u8::from(state)))
        .collect::<Vec<_>>()
        .join(",")
}

fn upgrades_text(item: &Item) -> String {
    item.upgrades
        .iter()
        .map(|upgrade| {
            format!(
                "{}:{}:{}:{}",
                upgrade.id, upgrade.a, upgrade.value, upgrade.param
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn bad_row(account_id: u32, what: &str, text: &str) -> PersistError {
    PersistError::BadRow(account_id, format!("{what} `{text}`"))
}

fn parse_modifications(account_id: u32, text: &str) -> Result<Vec<(u32, bool)>, PersistError> {
    text.split(',')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let bad = || bad_row(account_id, "modifications", text);
            let (id, state) = entry.split_once(':').ok_or_else(bad)?;
            Ok((id.parse().map_err(|_| bad())?, state != "0"))
        })
        .collect()
}

fn parse_upgrades(account_id: u32, text: &str) -> Result<Vec<Upgrade>, PersistError> {
    text.split(',')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let bad = || bad_row(account_id, "upgrades", text);
            let mut fields = entry.split(':');
            let mut next = || fields.next().ok_or_else(bad);
            Ok(Upgrade {
                id: next()?.parse().map_err(|_| bad())?,
                a: next()?.parse().map_err(|_| bad())?,
                value: next()?.parse().map_err(|_| bad())?,
                param: next()?.parse().map_err(|_| bad())?,
            })
        })
        .collect()
}

impl GameRepository for SqliteGameRepository {
    fn save_player_comment(
        &mut self,
        comment: &super::comments::StoredComment,
    ) -> Result<(), PersistError> {
        comments::save(&self.connection, comment)
    }

    fn player_comments(
        &mut self,
        target: u32,
        limit: usize,
    ) -> Result<Vec<super::comments::StoredComment>, PersistError> {
        comments::load(&self.connection, target, limit)
    }

    fn load_all(&mut self) -> Result<Vec<(u32, Account)>, PersistError> {
        let transaction = self.connection.transaction()?;
        let mut accounts: Vec<(u32, Account)> = Vec::new();
        {
            let mut statement = transaction.prepare(
                "SELECT account_id, name, clan_tag, generic_money,
                        exp_total, quest_faction, active_kit, next_item_id,
                        next_quest_instance
                 FROM g26_accounts ORDER BY account_id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, u32>(0)?,
                    Account {
                        name: row.get(1)?,
                        clan_tag: row.get(2)?,
                        generic_money: row.get(3)?,
                        exp_total: row.get(4)?,
                        skill_builds: Default::default(),
                        reputations: Vec::new(),
                        quest_faction: row.get(5)?,
                        balance: Default::default(),
                        level_stats: Default::default(),
                        kits: Vec::new(),
                        active_kit: row.get(6)?,
                        inventory: Vec::new(),
                        next_item_id: row.get(7)?,
                        quests: Vec::new(),
                        quest_cooldowns: Vec::new(),
                        next_quest_instance: row.get(8)?,
                        extras: Default::default(),
                        map_plays: Vec::new(),
                        room_settings: None,
                        mode_introductions: Default::default(),
                        drop_cards: Vec::new(),
                        presets: [const { None }; super::presets::PRESETS],
                        active_preset: super::presets::FIRST_PRESET,
                        face: Default::default(),
                        item_names: Default::default(),
                        loadout_names: Default::default(),
                        offline_cutoff: None,
                        reticles: Default::default(),
                    },
                ))
            })?;
            for row in rows {
                accounts.push(row?);
            }
        }
        for (account_id, account) in &mut accounts {
            let account_id = *account_id;
            account.extras = extras::load(&transaction, account_id)?;
            account.map_plays = map_plays::load(&transaction, account_id)?;
            account.balance = balance::load(&transaction, account_id)?;
            account.level_stats = level_stats::load(&transaction, account_id)?;
            account.room_settings = room_settings::load(&transaction, account_id)?;
            account.mode_introductions = mode_intro::load(&transaction, account_id)?;
            account.drop_cards = drop_cards::load(&transaction, account_id)?;
            account.presets = presets::load(&transaction, account_id)?;
            account.active_preset = presets::load_active(&transaction, account_id)?;
            account.face = faces::load(&transaction, account_id, Faces::shared())?;
            account.skill_builds = skill_builds::load(&transaction, account_id)?;
            account.item_names = item_names::load(&transaction, account_id)?;
            account.loadout_names = item_names::load_loadouts(&transaction, account_id)?;
            account.offline_cutoff = offline::load(&transaction, account_id)?;
            {
                let mut statement = transaction.prepare_cached(
                    "SELECT faction, points FROM g26_reputations
                     WHERE account_id = ?1 ORDER BY seq",
                )?;
                let rows =
                    statement.query_map([account_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
                account.reputations = rows.collect::<Result<_, _>>()?;
            }
            {
                let mut statement = transaction.prepare_cached(
                    // repair_time and reroll_time are not read: srp has no
                    // repair, and a modification change no wait.
                    "SELECT item_id, dict_id, condition_or_stack,
                            modifications, upgrades, reroll, roll_seed
                     FROM g26_items WHERE account_id = ?1 ORDER BY seq",
                )?;
                let rows = statement.query_map([account_id], |row| {
                    Ok((
                        Item {
                            item_id: row.get(0)?,
                            dict_id: row.get(1)?,
                            condition_or_stack: row.get(2)?,
                            modifications: Vec::new(),
                            upgrades: Vec::new(),
                            reroll: Default::default(),
                            roll_seed: row.get(6)?,
                        },
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })?;
                for row in rows {
                    let (mut item, modifications, upgrades, reroll) = row?;
                    item.modifications = parse_modifications(account_id, &modifications)?;
                    item.upgrades = parse_upgrades(account_id, &upgrades)?;
                    item.reroll = items::parse_reroll(account_id, &reroll)?;
                    account.inventory.push(item);
                }
            }
            {
                let mut statement = transaction.prepare_cached(
                    "SELECT id, name, revision, declined, quick_keys FROM g26_kits
                     WHERE account_id = ?1 ORDER BY seq",
                )?;
                let rows = statement.query_map([account_id], |row| {
                    Ok((
                        Kit {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            revision: row.get(2)?,
                            slots: [None; KIT_SLOTS],
                            perks: KitPerks::ALL_TAKEN,
                            quick_order: QuickOrder::DEFAULT,
                        },
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                    ))
                })?;
                for row in rows {
                    let (mut kit, code, keys) = row?;
                    kit.perks = KitPerks::from_declined_bits(code).ok_or_else(|| {
                        bad_row(account_id, "kit perks", &code.to_string())
                    })?;
                    kit.quick_order = presets::quick_order(account_id, keys)?;
                    account.kits.push(kit);
                }
            }
            {
                let mut statement = transaction.prepare_cached(
                    "SELECT kit_id, slot, item_id, count FROM g26_kit_slots WHERE account_id = ?1",
                )?;
                let rows = statement.query_map([account_id], |row| {
                    Ok((
                        row.get::<_, u32>(0)?,
                        row.get::<_, usize>(1)?,
                        KitSlot {
                            item_id: row.get(2)?,
                            count: row.get(3)?,
                        },
                    ))
                })?;
                for row in rows {
                    let (kit_id, slot, held) = row?;
                    if slot >= KIT_SLOTS {
                        return Err(PersistError::BadRow(account_id, format!("kit slot {slot}")));
                    }
                    if let Some(kit) = account.kits.iter_mut().find(|kit| kit.id == kit_id) {
                        kit.slots[slot] = Some(held);
                    }
                }
            }
            {
                let mut statement = transaction.prepare_cached(
                    "SELECT instance_id, quest_id, games, expires_at
                     FROM g26_quests WHERE account_id = ?1 ORDER BY seq",
                )?;
                let rows = statement.query_map([account_id], |row| {
                    Ok(QuestInstance {
                        instance_id: row.get(0)?,
                        quest_id: row.get(1)?,
                        games: row.get(2)?,
                        expires_at: row.get::<_, i64>(3)?.max(0) as u64,
                    })
                })?;
                account.quests = rows.collect::<Result<_, _>>()?;
            }
            {
                let mut statement = transaction.prepare_cached(
                    "SELECT quest_id, until FROM g26_quest_cooldowns
                     WHERE account_id = ?1 ORDER BY seq",
                )?;
                let rows = statement.query_map([account_id], |row| {
                    Ok((row.get(0)?, row.get::<_, i64>(1)?.max(0) as u64))
                })?;
                account.quest_cooldowns = rows.collect::<Result<_, _>>()?;
            }
            // After the inventory: a choice is held against its item's scope lists.
            account.reticles = reticles::load(
                &transaction,
                account_id,
                &account.inventory,
                survarium::v026g::reticles::Reticles::shared(),
            )?;
        }
        transaction.commit()?;
        Ok(accounts)
    }

    fn save(&mut self, account_id: u32, account: &Account) -> Result<(), PersistError> {
        let transaction = self.connection.transaction()?;
        write_account(&transaction, account_id, account)?;
        transaction.commit()?;
        Ok(())
    }

    fn describe(&self) -> String {
        self.path.display().to_string()
    }

    fn load_clans(&mut self) -> Result<Vec<Clan>, PersistError> {
        clans::load(&mut self.connection)
    }

    fn save_clan(&mut self, clan: &Clan) -> Result<(), PersistError> {
        clans::save(&mut self.connection, clan)
    }

    fn delete_clan(&mut self, clan_id: u32) -> Result<(), PersistError> {
        clans::delete(&mut self.connection, clan_id)
    }

    fn load_results(&mut self) -> Result<Vec<(String, String)>, PersistError> {
        results::load(&self.connection)
    }

    fn save_result(&mut self, key: &str, body: &str) -> Result<(), PersistError> {
        results::save(&self.connection, key, body)
    }

    fn delete_result(&mut self, key: &str) -> Result<(), PersistError> {
        results::delete(&self.connection, key)
    }

    fn save_admin(
        &mut self,
        account_id: u32,
        account: Option<&Account>,
        actions: &[AdminAction],
    ) -> Result<(), PersistError> {
        let transaction = self.connection.transaction()?;
        if let Some(account) = account {
            write_account(&transaction, account_id, account)?;
        }
        for action in actions {
            admin_actions::save(&transaction, action)?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn admin_actions(
        &mut self,
        account_id: u32,
        limit: usize,
    ) -> Result<Vec<AdminAction>, PersistError> {
        admin_actions::load(&self.connection, account_id, limit)
    }

    fn record_match(&mut self, record: &history::MatchRecord) -> Result<(), PersistError> {
        match self.history {
            History::Kept => history::record(&mut self.connection, record),
            History::NotKept => Ok(()),
        }
    }

    fn history(&self) -> Result<Option<history::MatchHistory>, PersistError> {
        match self.history {
            History::Kept => history::MatchHistory::open(&self.path).map(Some),
            History::NotKept => Ok(None),
        }
    }
}

/// Write one account whole, replacing what was kept of it, in the
/// caller's transaction.
fn write_account(
    transaction: &Connection,
    account_id: u32,
    account: &Account,
) -> Result<(), PersistError> {
    for table in CHILD_TABLES {
        transaction.execute(
            &format!("DELETE FROM {table} WHERE account_id = ?1"),
            [account_id],
        )?;
    }
    transaction.execute(
        "INSERT INTO g26_accounts (
            account_id, name, clan_tag, generic_money, premium_money, premium_until,
            exp_total, quest_faction, rating, rating_before, active_kit, autobuy,
            next_item_id, next_quest_instance, tutorial_step, tutorial_done
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT(account_id) DO UPDATE SET
            name = excluded.name, clan_tag = excluded.clan_tag,
            generic_money = excluded.generic_money, premium_until = excluded.premium_until,
            exp_total = excluded.exp_total,
            quest_faction = excluded.quest_faction, active_kit = excluded.active_kit,
            next_item_id = excluded.next_item_id,
            next_quest_instance = excluded.next_quest_instance,
            tutorial_step = excluded.tutorial_step, tutorial_done = excluded.tutorial_done",
        params![
            account_id,
            account.name,
            account.clan_tag,
            account.generic_money,
            // The gold column and the premium account's end: kept in the
            // schema and unused (gold removed 2026-11-08, premium
            // 2026-11-09); a new row needs a value, and a saved account's
            // old premium end is cleared.
            0,
            0,
            account.exp_total,
            account.quest_faction,
            // The rating's columns: kept in the schema and unused (the rating
            // was removed 2026-12-08); a new row needs a value, and a saved
            // account keeps the last it had.
            0,
            0,
            account.active_kit,
            // The autobuy column: kept in the schema and unused (autobuy is
            // always on since 2026-11-10); a new row needs a value, and a saved
            // account keeps what it had.
            0,
            account.next_item_id,
            account.next_quest_instance,
            // The tutorial's columns: kept in the schema, unused; no
            // tutorial (the owner, 2026-10-19), so every account is done.
            0,
            true,
        ],
    )?;
    extras::save(transaction, account_id, &account.extras)?;
    map_plays::save(transaction, account_id, &account.map_plays)?;
    balance::save(transaction, account_id, account.balance)?;
    level_stats::save(transaction, account_id, &account.level_stats)?;
    room_settings::save(transaction, account_id, account.room_settings.as_ref())?;
    mode_intro::save(transaction, account_id, &account.mode_introductions)?;
    drop_cards::save(transaction, account_id, &account.drop_cards)?;
    presets::save(transaction, account_id, &account.presets)?;
    presets::save_active(transaction, account_id, account.active_preset)?;
    faces::save(transaction, account_id, account.face)?;
    skill_builds::save(transaction, account_id, &account.skill_builds)?;
    item_names::save(transaction, account_id, &account.item_names, &account.inventory)?;
    item_names::save_loadouts(transaction, account_id, &account.loadout_names)?;
    offline::save(transaction, account_id, account.offline_cutoff)?;
    reticles::save(transaction, account_id, &account.reticles)?;
    for (seq, &(faction, points)) in account.reputations.iter().enumerate() {
        transaction.execute(
            "INSERT INTO g26_reputations (account_id, seq, faction, points)
             VALUES (?1, ?2, ?3, ?4)",
            params![account_id, seq as i64, faction, points],
        )?;
    }
    for (seq, item) in account.inventory.iter().enumerate() {
        transaction.execute(
            "INSERT INTO g26_items (
                account_id, item_id, seq, dict_id, condition_or_stack, repair_time,
                reroll_time, modifications, upgrades, reroll, roll_seed
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                account_id,
                item.item_id,
                seq as i64,
                item.dict_id,
                item.condition_or_stack,
                // repair_time and reroll_time: no repair, no wait.
                0,
                0,
                modifications_text(item),
                upgrades_text(item),
                items::reroll_text(item),
                item.roll_seed,
            ],
        )?;
    }
    for (seq, kit) in account.kits.iter().enumerate() {
        transaction.execute(
            "INSERT INTO g26_kits (account_id, id, seq, name, revision, declined, quick_keys)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                account_id,
                kit.id,
                seq as i64,
                kit.name,
                kit.revision,
                kit.perks.declined_bits(),
                i64::from(kit.quick_order.code())
            ],
        )?;
        for (slot, held) in kit.slots.iter().enumerate() {
            if let Some(held) = held {
                transaction.execute(
                    "INSERT INTO g26_kit_slots (account_id, kit_id, slot, item_id, count)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![account_id, kit.id, slot as i64, held.item_id, held.count],
                )?;
            }
        }
    }
    for (seq, quest) in account.quests.iter().enumerate() {
        transaction.execute(
            "INSERT INTO g26_quests (account_id, instance_id, seq, quest_id, games, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                account_id,
                quest.instance_id,
                seq as i64,
                quest.quest_id,
                quest.games,
                quest.expires_at.min(i64::MAX as u64) as i64,
            ],
        )?;
    }
    for (seq, &(quest_id, until)) in account.quest_cooldowns.iter().enumerate() {
        transaction.execute(
            "INSERT INTO g26_quest_cooldowns (account_id, seq, quest_id, until)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                account_id,
                seq as i64,
                quest_id,
                until.min(i64::MAX as u64) as i64
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persist::SqliteRepository;
    use crate::v026g::quests;
    use crate::v026g::rules;
    use survarium::v026g::drops::Rng;

    /// A file of its own in the system's temporary directory, removed when
    /// dropped.
    struct TempDb(std::path::PathBuf);

    impl TempDb {
        fn new(name: &str) -> Self {
            let unique = format!(
                "srp-g26-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            );
            let dir = std::env::temp_dir().join(unique.replace(['(', ')'], ""));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> std::path::PathBuf {
            self.0.join(DB_FILE)
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// An account with something in every list.
    fn busy_account() -> Account {
        let mut account = Account::new("Alice");
        account.clan_tag = "SRP".into();
        account.generic_money = 123_456;
        account.add_experience(40_000);
        account.add_reputation(2, 500);
        rules::set_skills(&mut account, &[(101, 2), (201, 1)], &[]).unwrap();
        rules::rename_kit(&mut account, 2, "Sniper").unwrap();
        rules::set_active_kit(&mut account, 2, 1_000).unwrap();
        quests::choose_faction(&mut account, 2).unwrap();
        quests::refresh(&mut account, 1_000, &mut Rng::new(4));
        account.quest_cooldowns.push((10101, 5_000));
        account.inventory[0].condition_or_stack = 654_321;
        account.inventory[0].modifications = vec![(1050, true), (7, false)];
        account.inventory[0].upgrades = vec![Upgrade {
            id: 5,
            a: 6,
            value: u64::MAX,
            param: 9,
        }];
        // What the later steps added: all of it must come back too.
        account.map_plays = vec![(1, 4), (6, 2)];
        account.balance = crate::v026g::balance::Balance {
            rating: -1250,
            matches: 9,
        };
        account.extras.bonus.day = 3;
        account.extras.bonus.last_day = 20_373;
        account.extras.bonus.wins = [3, 3, 1, 0, 0, 0, 0];
        account.extras.bonus.completed = true;
        account.extras.bonus.shown_day = 20_373;
        account.room_settings = Some(crate::v026g::room_settings::RoomSettings {
            size: 9,
            min_side: 2,
            max_level: 7,
            wait: 45,
            tiles_off: vec![(2, 1), (4, 3)],
            tiles_on: vec![(10, 1)],
            modes_off: vec![4],
            pin: Some(7),
            kind: survarium::v026g::lobby::rooms::PrivateKind::WithBots { size: 6, version: None },
        });
        account
    }

    #[test]
    fn an_account_comes_back_as_it_was_saved() {
        let temp = TempDb::new("round-trip");
        let account = busy_account();
        let other = Account::new("Bob");
        {
            let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
            assert_eq!(repository.version().unwrap(), MIGRATIONS.len() as i64);
            assert!(repository.load_all().unwrap().is_empty());
            repository.save(7, &account).unwrap();
            repository.save(3, &other).unwrap();
        }
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        let loaded = repository.load_all().unwrap();
        assert_eq!(loaded, [(3, other), (7, account.clone())]);

        // A second save replaces the first whole.
        let mut changed = account;
        changed.inventory.remove(1);
        changed.sync_kits();
        changed.skills_mut().clear();
        changed.quests.clear();
        repository.save(7, &changed).unwrap();
        let loaded = repository.load_all().unwrap();
        assert_eq!(loaded[1], (7, changed));
        assert_eq!(repository.describe(), temp.path().display().to_string());
    }

    /// One cosmetic worn by two items (patch 30): each item's record of it
    /// comes back, with its own slot and value.
    #[test]
    fn a_cosmetic_worn_by_two_items_comes_back_on_both() {
        let temp = TempDb::new("shared-upgrade");
        let mut account = Account::new("Alice");
        let cosmetic = account.inventory[2].item_id;
        let record = |param, value| Upgrade {
            id: cosmetic,
            a: account.inventory[2].dict_id.into(),
            value,
            param,
        };
        let (first, second) = (record(3, 0), record(0, 7));
        account.inventory[0].upgrades = vec![first];
        account.inventory[1].upgrades = vec![second];
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        repository.save(7, &account).unwrap();
        let loaded = repository.load_all().unwrap();
        assert_eq!(loaded, [(7, account.clone())]);
        assert_eq!(loaded[0].1.inventory[0].upgrades, [first]);
        assert_eq!(loaded[0].1.inventory[1].upgrades, [second]);
    }

    #[test]
    fn the_tables_live_beside_021ds_in_one_file() {
        let temp = TempDb::new("shared");
        // 0.21d's repository makes and versions the file.
        let old = SqliteRepository::open(&temp.path()).unwrap();
        let old_version = old.version().unwrap();
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        repository.save(1, &Account::new("Alice")).unwrap();
        // Its version is its own.
        assert_eq!(old.version().unwrap(), old_version);
        drop(old);
        // And 0.21d's opens the file again with the 0.26g tables in it.
        let old = SqliteRepository::open(&temp.path()).unwrap();
        assert_eq!(old.version().unwrap(), old_version);
        assert_eq!(repository.load_all().unwrap().len(), 1);
    }

    #[test]
    fn newer_tables_are_refused() {
        let temp = TempDb::new("newer");
        drop(SqliteGameRepository::open(&temp.path()).unwrap());
        let connection = Connection::open(temp.path()).unwrap();
        connection
            .execute("UPDATE g26_meta SET value = 99 WHERE key = 'schema'", [])
            .unwrap();
        drop(connection);
        assert!(matches!(
            SqliteGameRepository::open(&temp.path()),
            Err(PersistError::NewerSchema { found: 99, .. })
        ));
    }

    /// Step 40 can be taken back (`release/db-back-to-39.py`), for a server of before it, which refuses
    /// newer tables: they are then as step 39 made them, with every account in them, and a server with the step makes it
    /// again.
    #[test]
    fn the_step_of_a_last_room_with_bots_can_be_taken_back() {
        use survarium::v026g::lobby::rooms::PrivateKind;
        let columns = |connection: &Connection| -> Vec<String> {
            let mut statement = connection.prepare("SELECT name FROM pragma_table_info('g26_room_settings')").unwrap();
            statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
        };
        let before = Connection::open_in_memory().unwrap();
        for step in &MIGRATIONS[..39] {
            before.execute_batch(step).unwrap();
        }
        let temp = TempDb::new("step-40-back");
        // The whole srp.db, 0.21d's tables with it: their nickname index has an order of srp's own.
        drop(SqliteRepository::open(&temp.path()).unwrap());
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        repository.save(1, &busy_account()).unwrap();
        drop(repository);
        // What the release's script runs, its lines and no copy of them, by a program that knows that order by name alone.
        let connection = Connection::open(temp.path()).unwrap();
        connection.create_collation("skhid_nickname", |_, _| panic!("a nickname is compared")).unwrap();
        assert_ne!(columns(&connection), columns(&before));
        let script = include_str!("../../../../../release/db-back-to-39.py");
        let (_, lines) = script.split_once("STEP_BACK = \"\"\"").expect("its lines");
        let (lines, _) = lines.split_once("\"\"\"").expect("their end");
        connection.execute_batch(&format!("BEGIN; {lines} COMMIT;")).unwrap();
        assert_eq!((columns(&connection), schema_version(&connection).unwrap()), (columns(&before), 39));
        drop(connection);
        let mut kept = busy_account();
        kept.room_settings.as_mut().expect("a last room").kind = PrivateKind::Players;
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        assert_eq!(repository.load_all().unwrap()[0].1.room_settings, kept.room_settings);
    }

    /// Step 24 keeps the Artifact Container choices step 23 saved: a kit's pocket is its first
    /// perk declined, a preset kit's row a declined row of that perk.
    #[test]
    fn the_container_choices_become_perk_choices() {
        let connection = Connection::open_in_memory().unwrap();
        for step in &MIGRATIONS[..23] {
            connection.execute_batch(step).unwrap();
        }
        connection
            .execute_batch(
                "PRAGMA foreign_keys = OFF;
                 INSERT INTO g26_kits (account_id, id, seq, name, revision, container)
                     VALUES (1, 1, 0, '', 1, 1), (1, 2, 1, '', 1, 2);
                 INSERT INTO g26_preset_pockets (account_id, preset, kit) VALUES (1, 3, 2);",
            )
            .unwrap();
        connection.execute_batch(MIGRATIONS[23]).unwrap();
        let declined: Vec<i64> = connection
            .prepare("SELECT declined FROM g26_kits ORDER BY seq")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(declined, [0, 1]);
        let row: (i64, i64, i64) = connection
            .query_row("SELECT preset, kit, perk FROM g26_preset_declined", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!(row, (3, 2, 0));
    }

    #[test]
    fn a_damaged_item_row_is_an_error_not_a_guess() {
        let temp = TempDb::new("damaged");
        let mut repository = SqliteGameRepository::open(&temp.path()).unwrap();
        repository.save(1, &busy_account()).unwrap();
        repository
            .connection
            .execute(
                "UPDATE g26_items SET upgrades = '5:6' WHERE item_id = 1",
                [],
            )
            .unwrap();
        assert!(matches!(
            repository.load_all(),
            Err(PersistError::BadRow(1, _))
        ));
    }

    #[test]
    fn the_memory_repository_keeps_accounts() {
        let mut repository = MemoryGameRepository::default();
        let shared = repository.clone();
        repository.save(2, &Account::new("Bob")).unwrap();
        repository.save(1, &Account::new("Alice")).unwrap();
        assert_eq!(shared.saves(), 2);
        assert_eq!(shared.get(1).unwrap().name, "Alice");
        let ids: Vec<u32> = repository
            .load_all()
            .unwrap()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, [1, 2]);
    }

    /// `srp_offline`'s repository keeps in memory what SQLite would put in a
    /// temporary file; the server's keeps SQLite's files.
    #[test]
    fn the_offline_repository_writes_no_temporary_file() {
        let temp = TempDb::new("offline-scratch");
        let temp_store = |repository: SqliteGameRepository| -> i64 {
            repository
                .connection
                .pragma_query_value(None, "temp_store", |row| row.get(0))
                .unwrap()
        };
        const DEFAULT: i64 = 0;
        const MEMORY: i64 = 2;
        assert_eq!(
            temp_store(SqliteGameRepository::open_offline_in(&temp.0).unwrap()),
            MEMORY
        );
        assert_eq!(
            temp_store(SqliteGameRepository::open(&temp.path()).unwrap()),
            DEFAULT
        );
    }

    /// The starter grant is a new account's only: one signed up, played
    /// and written comes back from the file as it was, and its next sign-in
    /// gives it nothing again.
    #[test]
    fn an_account_loaded_from_the_file_is_not_given_the_starter_kit_again() {
        use crate::v026g::GameAccounts;
        let grant = crate::v026g::tutorial::new_account();

        let temp = TempDb::new("starter-once");
        let open = || {
            let repository = SqliteGameRepository::open(&temp.path()).unwrap();
            GameAccounts::with_repository(Box::new(repository)).unwrap()
        };
        let store = open();
        let (account, made) = store.sign_up(5, "Alice");
        assert!(made);
        // It spends silver and medkits, and an item its first kit wears is gone.
        let played = {
            let mut account = account.locked();
            assert_eq!(account.generic_money, grant.silver);
            account.generic_money = 1_234;
            let medkit = survarium::v026g::dictionary::Dictionary::shared()
                .item_named("medkit")
                .unwrap()
                .dict_id;
            let stack = account
                .inventory
                .iter_mut()
                .find(|item| item.dict_id == medkit)
                .unwrap();
            stack.condition_or_stack = 7;
            let worn = account.kits[0].slots.iter().flatten().next().unwrap().item_id;
            account.inventory.retain(|item| item.item_id != worn);
            account.sync_kits();
            account.clone()
        };
        store.mark_dirty(5);
        assert_eq!(store.flush(), 1);
        drop(store);

        let store = open();
        let loaded = store.get(5).unwrap().locked().clone();
        assert_eq!(loaded, played);
        let (again, made) = store.sign_up(5, "Alice");
        assert!(!made);
        assert_eq!(*again.locked(), played);
        assert!(!store.is_dirty(5));
    }
}
