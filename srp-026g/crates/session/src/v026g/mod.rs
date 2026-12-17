//! The 0.26g account model (`docs/notes/lobby.md`,
//! `lobby_requests.md`): what a 0.26g lobby keeps of an account, the rules
//! of the client's actions, the pushes it is sent, and where it is kept.
//!
//! It stands beside the 0.21d model ([`crate::Account::game`]) and changes
//! nothing of it: a 0.26g account is found by the same account id the
//! [`crate::SessionStore`] hands out at sign-in, in a store of its own,
//! [`GameAccounts`].
//!
//! - [`account`]: the state ([`Account`]): money, experience and level,
//!   skills, reputations, three kits, the inventory, quests.
//! - [`rules`]: the lobby's actions (move, buy, sell, repair, exchange,
//!   skills, kits), each refusing with an [`ActionError`] that names the
//!   game's own text for it.
//! - [`quests`]: choosing a quest faction, being given and paid quests.
//! - [`wire`]: the account as lobby messages, and the sign-in's pushes in
//!   the order the client needs.
//! - [`persist`]: the repositories (SQLite tables `g26_*` in `srp.db`,
//!   memory).
//! - [`matches_now`]: which of the matches being played the launcher's page
//!   lists, and which score it tells.
//! - [`replays`]: "Watch replay": the conversions waiting, each player's
//!   latest ask, and the download tokens the lobby gives and the web page
//!   takes.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

pub mod account;
pub mod autobuy;
pub mod balance;
pub mod bonus;
pub mod bot_desk;
pub mod bots;
pub mod clans;
pub mod comments;
pub mod extras;
pub mod favourite;
pub mod item_names;
pub mod items_rules;
pub mod known;
pub mod level_stats;
pub mod looks_once;
pub mod match_kind;
pub mod matches_now;
pub mod matchmaking;
pub mod mode_intro;
pub mod moderation;
pub mod names;
pub mod notices;
pub mod offline;
pub mod number_decals;
pub mod pay;
pub mod persist;
pub mod premium;
pub mod presets;
pub mod pvb;
pub mod quests;
pub mod replays;
pub mod reticles;
pub mod rewards;
pub mod room_settings;
pub mod rooms;
pub mod rounds;
pub mod rules;
pub mod skill_builds;
pub mod tutorial;
pub mod wire;

pub use account::{Account, Item, Kit, KitSlot, QuestInstance};
pub use persist::{GameRepository, MemoryGameRepository, SqliteGameRepository};
pub use rules::ActionError;

use crate::persist::PersistError;
use crate::{LockExt, RESET_WRITE_WAIT, ResetWrite};
use moderation::AdminAction;

struct Writer {
    repository: Box<dyn GameRepository>,
    /// What was last written of each account: one equal to it is skipped.
    saved: HashMap<u32, Account>,
}

/// Something else kept in the accounts' repository, written at every
/// [`GameAccounts::flush`] after the accounts
/// ([`GameAccounts::on_flush`]).
pub type FlushHook = Box<dyn Fn(&mut dyn GameRepository) + Send + Sync>;

/// One row of [`GameAccounts::ranking`], the Players page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    pub account_id: u32,
    pub name: String,
    /// `None`: no kill in a counted match of the window
    /// ([`favourite::WINDOW_SECONDS`]).
    pub favourite: Option<favourite::Favourite>,
}

/// One line of [`GameAccounts::board`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardRow {
    pub name: String,
    /// Empty for a player of no clan.
    pub clan_tag: String,
    pub level: u8,
    pub favourite: favourite::Favourite,
}

/// [`GameAccounts::board`]: the Players page's first players and the
/// battles fought.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub top: Vec<BoardRow>,
    /// How many times an account was put in a match, all accounts together
    /// (a match of eight players counts eight).
    pub battles: u64,
}

/// [`GameAccounts::skill_takers`]: how many accounts have points in each skill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillTakers(HashMap<u16, u32>);

impl SkillTakers {
    /// How many accounts have at least one point in `skill`.
    pub fn of(&self, skill: u16) -> u32 {
        self.0.get(&skill).copied().unwrap_or(0)
    }
}

/// [`GameAccounts::wearers`]: how often each item is worn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wearers(HashMap<u16, u32>);

impl Wearers {
    /// How many kits of the players' active presets hold an item of `dict_id`, those as they
    /// were given left out ([`GameAccounts::wearers`]).
    pub fn of(&self, dict_id: u16) -> u32 {
        self.0.get(&dict_id).copied().unwrap_or(0)
    }
}

/// Counts by `dict_id`, as [`GameAccounts::wearers`] makes them (a page's tests).
impl FromIterator<(u16, u32)> for Wearers {
    fn from_iter<I: IntoIterator<Item = (u16, u32)>>(counts: I) -> Self {
        Self(counts.into_iter().collect())
    }
}

/// The 0.26g accounts of a running srp, by account id. Shared as an
/// `Arc<GameAccounts>`; each account is handed out as `Arc<Mutex<Account>>`
/// so a change in the lobby is seen wherever the account is held. Whoever
/// changes one marks it with [`GameAccounts::mark_dirty`]; the saver
/// ([`GameAccounts::spawn_saver`]) or [`GameAccounts::flush`] writes it.
pub struct GameAccounts {
    accounts: Mutex<HashMap<u32, Arc<Mutex<Account>>>>,
    dirty: Mutex<HashSet<u32>>,
    wake: Condvar,
    /// `None`: kept in memory only.
    writer: Option<Mutex<Writer>>,
    /// The clans, kept by the same repository.
    clans: clans::Clans,
    /// The accounts that are test bots, by name in lower case
    /// ([`bots`], `SRP_BOT_ACCOUNTS`): none unless the operator set it.
    bots: Mutex<HashSet<String>>,
    /// What the repository had of the finished matches when it was opened
    /// ([`GameRepository::load_results`]), until
    /// [`rewards::Results::attached`] takes it.
    restored_results: Mutex<Vec<(String, String)>>,
    flush_hooks: Mutex<Vec<FlushHook>>,
    /// The admin's audit rows not written yet ([`Self::write_admin`]).
    pending_actions: Mutex<Vec<AdminAction>>,
    /// A new account wears the starter kits
    /// ([`tutorial::signup_grant_with`]); off only in tests ([`Self::set_starter_kit`]).
    starter_kit: AtomicBool,
    /// The match history as the site reads it; `None` kept in memory.
    history: Option<persist::history::MatchHistory>,
    /// Each account's favourite weapon of its recent matches (the Players
    /// page, [`Self::ranking`]).
    favourites: Mutex<favourite::FavouriteWeapons>,
}

impl Default for GameAccounts {
    fn default() -> Self {
        Self::new()
    }
}

impl GameAccounts {
    /// A store kept in memory only.
    pub fn new() -> Self {
        Self {
            accounts: Mutex::new(HashMap::new()),
            dirty: Mutex::new(HashSet::new()),
            wake: Condvar::new(),
            writer: None,
            clans: clans::Clans::new(),
            bots: Mutex::new(HashSet::new()),
            restored_results: Mutex::new(Vec::new()),
            flush_hooks: Mutex::new(Vec::new()),
            pending_actions: Mutex::new(Vec::new()),
            starter_kit: AtomicBool::new(true),
            history: None,
            favourites: Mutex::new(favourite::FavouriteWeapons::default()),
        }
    }

    /// A store that keeps its accounts in `repository`, with what the
    /// repository holds loaded and made consistent ([`Account::repair`]; an
    /// account that needed it is written again).
    ///
    /// First every account and kept results screen is checked against the
    /// game's data ([`known::Lacking`]): an item, a modification or a quest
    /// the data lacks is an error ([`PersistError::GameData`], naming each)
    /// and nothing is changed, so that data made without a patch never
    /// costs a player an item.
    pub fn with_repository(mut repository: Box<dyn GameRepository>) -> Result<Self, PersistError> {
        let loaded = repository.load_all()?;
        let clans = repository.load_clans()?;
        let results = repository.load_results()?;
        let history = repository.history()?;
        let favourites = match &history {
            Some(history) => favourite::FavouriteWeapons::of_history(&history.held_since(
                crate::unix_now().saturating_sub(favourite::WINDOW_SECONDS),
            )?),
            None => favourite::FavouriteWeapons::default(),
        };
        let mut lacking = known::Lacking::default();
        for (account_id, account) in &loaded {
            lacking.account(*account_id, account);
        }
        for report in rewards::kept_reports(&results) {
            lacking.report(&report);
        }
        if !lacking.is_empty() {
            return Err(PersistError::GameData(lacking.to_string()));
        }
        log::info!("Loaded {} clans", clans.len());
        log::info!(
            "Loaded {} 0.26g accounts from {}",
            loaded.len(),
            repository.describe()
        );
        let mut accounts = HashMap::new();
        let mut saved = HashMap::new();
        let mut dirty = HashSet::new();
        for (account_id, mut account) in loaded {
            let kept = account.clone();
            // A copy no longer in the game: its plain item, before the rules
            // below judge the item (`items_rules::retired_items_to_plain`).
            let retirement = items_rules::retired_items_to_plain(&mut account);
            if !retirement.is_empty() {
                let list: Vec<String> = retirement
                    .made
                    .iter()
                    .map(|made| format!("item {} {}->{}", made.item_id, made.old, made.new))
                    .collect();
                log::info!(
                    "0.26g account {account_id}: {} item(s) of a retired copy made their plain \
                     item: {}",
                    retirement.made.len(),
                    list.join(", ")
                );
            }
            for look in &retirement.looks {
                log::info!(
                    "0.26g account {account_id}: a retired copy's look, camouflage {} (item {}{}), \
                     on item(s) {:?}",
                    look.dict_id,
                    look.item_id,
                    if look.owned { ", owned" } else { ", given" },
                    look.worn_by
                );
            }
            for (part, item_id) in items_rules::own_forms_parts(&mut account) {
                log::info!("0.26g account {account_id}: given part {part} (item {item_id}) of a form of its own it holds");
            }
            // Saved up to release 68: a scope's record held a variant's dict
            // id. Each takes its scope's own, before the repairs judge it.
            let rewritten = items_rules::scope_records_to_own_ids(&mut account);
            if rewritten > 0 {
                log::info!(
                    "0.26g account {account_id}: {rewritten} scope record(s) now hold their \
                     scope's own dict id (the scope variants are retired)"
                );
            }
            // A removed grade: its kept row; a rolled modification of a type
            // its item no longer rolls: the same grade of its replacement; one
            // of a removed kind (reliability): another kind (`retired_rolls`).
            let replaced = items_rules::replace_retired_rolls(&mut account).map_err(|(item_id, why)| {
                PersistError::BadRow(account_id, format!("item {item_id}: {why}"))
            })?;
            if !replaced.is_empty() {
                let list: Vec<String> =
                    replaced.iter().map(|change| match change.new {
                        Some(new) => format!("item {} {}->{new}", change.item_id, change.old),
                        None => format!("item {} {} taken off (no kind left)", change.item_id, change.old),
                    }).collect();
                log::info!(
                    "0.26g account {account_id}: {} rolled modification(s) their item no longer \
                     rolls replaced: {}",
                    replaced.len(),
                    list.join(", ")
                );
            }
            // Saved before rounds: its ammunition stacks are its kits' rounds (`rounds`).
            let converted = rounds::stacks_to_rounds(&mut account);
            if converted.stacks > 0 {
                log::info!(
                    "0.26g account {account_id}: {} ammunition stack(s) of {} rounds left the \
                     inventory; {} kit and preset slot(s) name their rounds",
                    converted.stacks,
                    converted.units,
                    converted.slots
                );
            }
            // A waiting offer drawn again changes the account without an own
            // modification replaced: any change is written.
            let migrated = (account != kept).then(|| {
                dirty.insert(account_id);
                account.clone()
            });
            // Kits saved before the covered-slots rule: said once, apart.
            let uncovered = account.uncover_kits();
            if uncovered > 0 {
                log::warn!(
                    "0.26g account {account_id}: {uncovered} items were worn in slots another \
                     worn item covers; taken off to the inventory"
                );
            }
            // Kits saved before the rule of one pocket an item type.
            let merged = account.merge_pockets();
            if merged > 0 {
                log::warn!(
                    "0.26g account {account_id}: {merged} pockets held an item type another \
                     pocket of their kit held; merged into that pocket"
                );
            }
            if account.repair() || uncovered > 0 || merged > 0 {
                log::warn!("0.26g account {account_id} was not consistent; repaired");
                let before = migrated.as_ref().unwrap_or(&kept);
                for (host, record, why) in items_rules::upgrades_taken_off(before, &account) {
                    log::warn!(
                        "0.26g account {account_id}: upgrade {} (dict id {}, slot {}) taken off \
                         item {host}: {why}",
                        record.id,
                        record.a,
                        record.param
                    );
                }
                dirty.insert(account_id);
            }
            saved.insert(account_id, kept);
            accounts.insert(account_id, Arc::new(Mutex::new(account)));
        }
        Ok(Self {
            accounts: Mutex::new(accounts),
            dirty: Mutex::new(dirty),
            wake: Condvar::new(),
            writer: Some(Mutex::new(Writer { repository, saved })),
            clans: clans::Clans::loaded(clans),
            bots: Mutex::new(HashSet::new()),
            restored_results: Mutex::new(results),
            flush_hooks: Mutex::new(Vec::new()),
            pending_actions: Mutex::new(Vec::new()),
            starter_kit: AtomicBool::new(true),
            history,
            favourites: Mutex::new(favourites),
        })
    }

    /// The rows the repository had for [`rewards::Results`] when it was
    /// opened, once: empty for a store kept in memory, and at every call
    /// after the first.
    pub fn take_restored_results(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.restored_results.locked())
    }

    /// `hook` is called at every [`Self::flush`] with the repository, after
    /// the accounts are written and with no account locked: for what is
    /// kept beside them. Never called for a store kept in memory.
    pub fn on_flush(&self, hook: FlushHook) {
        self.flush_hooks.locked().push(hook);
    }

    /// The store srp's environment asks for: in `srp.db` under
    /// `SRP_DATA_DIR`, or in memory with `SRP_DB=off`.
    pub fn from_env() -> Result<Self, PersistError> {
        match SqliteGameRepository::from_env()? {
            Some(mut repository) => {
                if let Some(recount) = repository.recount_few_players_once()? {
                    log::info!(
                        "Match history: the public matches of 2 to 5 accounts written before \
                         2 were enough are counted again, once: {} counted, {} left out (under \
                         5 minutes, or no numbers)",
                        recount.counted,
                        recount.left
                    );
                }
                let retired = persist::history::CopyToPlain::of(survarium::v026g::dictionary::Dictionary::shared());
                if let Some(made) = repository.history_retired_to_plain_once(&retired)? {
                    for (pair, rows) in &made {
                        log::info!(
                            "Match history: item {} made {}, once: {} matches, {} weapon rows ({} \
                             added to the plain item's), {} kit items, {} weapon and {} item totals",
                            pair.copy,
                            pair.plain,
                            rows.matches,
                            rows.weapon_rows,
                            rows.weapon_rows_added,
                            rows.kit_items,
                            rows.weapon_totals,
                            rows.item_totals
                        );
                    }
                    log::info!("Match history: the rows of {} retired copies made plain, once", made.len());
                }
                let forms = persist::history::CopyToPlain::forms(survarium::v026g::dictionary::Dictionary::shared());
                if let Some(made) = repository.history_forms_to_base_once(&forms)? {
                    for (pair, rows) in &made {
                        log::info!(
                            "Match history: form {} made its base {}, once: {} matches, {} weapon rows, {} kit items",
                            pair.copy,
                            pair.plain,
                            rows.matches,
                            rows.weapon_rows,
                            rows.kit_items
                        );
                    }
                    log::info!("Match history: the rows of {} forms made their bases', once", made.len());
                }
                let store = Self::with_repository(Box::new(repository))?;
                store.give_look_once(&looks_once::MP7_LEGEND)?;
                Ok(store)
            }
            None => Ok(Self::new()),
        }
    }

    /// Gives `grant`'s look to its accounts, once in the database's life
    /// ([`looks_once`]): into the inventory of each that has 0.26g state and
    /// owns none. The accounts it changed are written first and the mark
    /// (`grant.mark` in `g26_meta`) after them. A crash between leaves it
    /// unmarked; so does an account not written, and then srp does not start
    /// ([`PersistError::NotWritten`]). Either way the next start gives it
    /// again to the accounts still without it. Game data without the look
    /// is refused ([`PersistError::GameData`]). Returns the accounts given
    /// it; `None` when it was done before, or for a store kept in memory.
    pub fn give_look_once(&self, grant: &looks_once::LookGrant) -> Result<Option<Vec<u32>>, PersistError> {
        let Some(writer) = &self.writer else {
            return Ok(None);
        };
        if writer.locked().repository.is_done(grant.mark)? {
            return Ok(None);
        }
        let look = grant
            .look_in(survarium::v026g::dictionary::Dictionary::shared())
            .ok_or_else(|| PersistError::GameData(format!("{}: the game data has no item {}", grant.mark, grant.look)))?;
        let mut given = Vec::new();
        for account_id in grant.accounts() {
            let Some(account) = self.get(account_id) else {
                continue;
            };
            if let Some(item_id) = looks_once::LookGrant::give(&mut account.locked(), look) {
                log::info!("0.26g account {account_id}: given {} (item {item_id}), once", grant.look);
                given.push(account_id);
                self.mark_dirty(account_id);
            }
        }
        self.flush();
        let unsaved: Vec<u32> = given.iter().copied().filter(|&account_id| self.is_dirty(account_id)).collect();
        if !unsaved.is_empty() {
            return Err(PersistError::NotWritten(format!(
                "{} given at start was not written for accounts {unsaved:?}; srp does not start, and \
                 the next start gives it again to the accounts still without it",
                grant.look
            )));
        }
        writer.locked().repository.mark_done(grant.mark)?;
        log::info!("{}: {} accounts given {}, once", grant.mark, given.len(), grant.look);
        Ok(Some(given))
    }

    /// The clans and clan teams.
    pub fn clans(&self) -> &clans::Clans {
        &self.clans
    }

    /// The match history for the site ([`persist::history`]); `None` for a
    /// store kept in memory.
    pub fn history(&self) -> Option<&persist::history::MatchHistory> {
        self.history.as_ref()
    }

    /// The account with this id, if it has 0.26g state.
    pub fn get(&self, account_id: u32) -> Option<Arc<Mutex<Account>>> {
        self.accounts.locked().get(&account_id).cloned()
    }

    /// The account with this id; made with the stock state
    /// ([`Account::new`]) under `name` if it has none (a sign-in makes it
    /// with [`Self::sign_up`]).
    pub fn get_or_create(&self, account_id: u32, name: &str) -> Arc<Mutex<Account>> {
        let mut accounts = self.accounts.locked();
        if let Some(account) = accounts.get(&account_id) {
            return account.clone();
        }
        let account = Arc::new(Mutex::new(Account::new(name)));
        accounts.insert(account_id, account.clone());
        drop(accounts);
        self.mark_dirty(account_id);
        account
    }

    /// The account with this id; at its first 0.26g sign-in it is made
    /// with nothing but what a new account is given
    /// ([`tutorial::signup_grant`], the game data's table). Whether it was
    /// made now.
    pub fn sign_up(&self, account_id: u32, name: &str) -> (Arc<Mutex<Account>>, bool) {
        let mut accounts = self.accounts.locked();
        if let Some(account) = accounts.get(&account_id) {
            return (account.clone(), false);
        }
        let mut account = if self.starter_kit.load(Ordering::Relaxed) {
            tutorial::granted(name)
        } else {
            let mut account = Account::new(name);
            tutorial::signup_grant_with(&mut account, false);
            account
        };
        if let Some(dict_id) = number_decals::give_new(
            &mut account,
            account_id,
            survarium::v026g::dictionary::Dictionary::shared(),
        ) {
            log::info!(
                "Account {account_id} got its number decal ({dict_id}) with its 0.26g account"
            );
        }
        let account = Arc::new(Mutex::new(account));
        accounts.insert(account_id, account.clone());
        drop(accounts);
        self.mark_dirty(account_id);
        (account, true)
    }

    /// `srp_offline`: the account becomes `account`, the real server's
    /// ([`offline::read_account_copy`]), whatever it was; marked for saving.
    /// Call it with no account locked.
    pub fn replace(&self, account_id: u32, account: Account) {
        let held = self.accounts.locked().get(&account_id).cloned();
        match held {
            Some(held) => *held.locked() = account,
            None => {
                self.accounts
                    .locked()
                    .insert(account_id, Arc::new(Mutex::new(account)));
            }
        }
        self.mark_dirty(account_id);
    }

    /// **Testing only**: whether a new account is made with what it is
    /// given, the starter kits too (on by default). Off, it is the stock
    /// account ([`Account::new`]: the TT-33 worn, the Mosin and the PPSh-41
    /// owned) with the grant's money, rounds and reputation: the lobby's
    /// tests, written against such an account.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_starter_kit(&self, on: bool) {
        self.starter_kit.store(on, Ordering::Relaxed);
    }

    /// How many accounts have 0.26g state.
    pub fn len(&self) -> usize {
        self.accounts.locked().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// **Testing only**: the accounts with these names are test bots
    /// ([`bots`]; `SRP_BOT_ACCOUNTS`). An empty list, the default, turns
    /// everything about bots off.
    pub fn set_bots(&self, names: &[String]) {
        *self.bots.locked() = names
            .iter()
            .map(|name| name.trim().to_ascii_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
    }

    /// The names set with [`Self::set_bots`], sorted.
    pub fn bot_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.bots.locked().iter().cloned().collect();
        names.sort();
        names
    }

    /// Whether an account of this name is a test bot. Locks no account.
    pub fn is_bot_name(&self, name: &str) -> bool {
        let bots = self.bots.locked();
        !bots.is_empty() && bots.contains(&name.to_ascii_lowercase())
    }

    /// Whether the account is a test bot. It locks the account: call it
    /// with that account not locked.
    pub fn is_bot(&self, account_id: u32) -> bool {
        if self.bots.locked().is_empty() {
            return false;
        }
        let Some(account) = self.get(account_id) else {
            return false;
        };
        let name = account.locked().name.clone();
        self.is_bot_name(&name)
    }

    /// Every account with its favourite weapon at `now` (Unix seconds,
    /// [`favourite`]), the Players page's order: the most kills with its
    /// favourite first, those with none last, ties by id. Test bots
    /// ([`bots`]) are not in it. Locks each account in turn: call it with
    /// none locked.
    pub fn ranking(&self, now: u64) -> Vec<PlayerRow> {
        let accounts: Vec<(u32, Arc<Mutex<Account>>)> = self
            .accounts
            .locked()
            .iter()
            .map(|(&id, account)| (id, account.clone()))
            .collect();
        let bots = self.bots.locked().clone();
        let mut rows: Vec<PlayerRow> = Vec::with_capacity(accounts.len());
        for (account_id, account) in accounts {
            let name = account.locked().name.clone();
            if bots.contains(&name.to_ascii_lowercase()) {
                continue;
            }
            rows.push(PlayerRow {
                account_id,
                name,
                favourite: None,
            });
        }
        {
            let mut favourites = self.favourites.locked();
            for row in &mut rows {
                row.favourite = favourites.of(row.account_id, now);
            }
        }
        rows.sort_by(|a, b| {
            let kills = |row: &PlayerRow| row.favourite.map_or(0, |favourite| favourite.kills);
            kills(b).cmp(&kills(a)).then(a.account_id.cmp(&b.account_id))
        });
        rows
    }

    /// The account's own row of the Players page ([`Self::ranking`]); `None`
    /// for a test bot or no account. As the ranking, with none locked.
    pub fn own_row(&self, account_id: u32, now: u64) -> Option<wire::OwnRow> {
        let ranking = self.ranking(now);
        let index = ranking.iter().position(|row| row.account_id == account_id)?;
        Some(wire::OwnRow {
            place: index as u32 + 1,
            favourite: ranking[index].favourite,
        })
    }

    /// How many rows the Players page has ([`Self::ranking`]): every account
    /// but the test bots.
    pub fn ranked(&self) -> usize {
        let bots = self.bots.locked().clone();
        let accounts: Vec<Arc<Mutex<Account>>> = self.accounts.locked().values().cloned().collect();
        accounts
            .iter()
            .filter(|account| !bots.contains(&account.locked().name.to_ascii_lowercase()))
            .count()
    }

    /// A settled match ([`rewards::Results::settle`]): its players'
    /// favourite weapons take it.
    pub fn record_favourites(&self, record: &persist::history::MatchRecord) {
        self.favourites.locked().record(record);
    }

    /// `account_id` killed `kills` with `weapon` in a counted public match
    /// that ended at `ended_at` (Unix seconds,
    /// [`favourite::FavouriteWeapons::killed`]).
    pub fn favourite_killed(&self, account_id: u32, ended_at: u64, weapon: u16, kills: u64) {
        self.favourites.locked().killed(account_id, ended_at, weapon, kills);
    }

    /// What the launcher's page shows of the accounts: the first `count` of
    /// the Players page ([`Self::ranking`]) that have a favourite weapon,
    /// and how many times an account was put in a match, all accounts
    /// together. Test bots ([`bots`]) are not counted.
    pub fn board(&self, count: usize, now: u64) -> Board {
        let accounts: Vec<Arc<Mutex<Account>>> = self.accounts.locked().values().cloned().collect();
        let bots = self.bots.locked().clone();
        let mut battles = 0_u64;
        for account in accounts {
            let account = account.locked();
            if bots.contains(&account.name.to_ascii_lowercase()) {
                continue;
            }
            battles += account
                .map_plays
                .iter()
                .map(|&(_, plays)| u64::from(plays))
                .sum::<u64>();
        }
        let top = self
            .ranking(now)
            .into_iter()
            .map_while(|row| {
                let favourite = row.favourite?;
                let account = self.get(row.account_id)?;
                let account = account.locked();
                Some(BoardRow {
                    name: row.name,
                    clan_tag: account.clan_tag.clone(),
                    level: account.level(),
                    favourite,
                })
            })
            .take(count)
            .collect();
        Board { top, battles }
    }

    /// How many accounts have at least one point in each skill, for the
    /// wiki's skills page. Test bots ([`bots`]) are not counted. Locks each
    /// account in turn: call it with none locked.
    pub fn skill_takers(&self) -> SkillTakers {
        let accounts: Vec<Arc<Mutex<Account>>> = self.accounts.locked().values().cloned().collect();
        let bots = self.bots.locked().clone();
        let mut takers = HashMap::new();
        for account in accounts {
            let account = account.locked();
            if bots.contains(&account.name.to_ascii_lowercase()) {
                continue;
            }
            // The build in effect, the active loadout's (`skill-loadouts.md`).
            for &(skill, points) in account.skills() {
                if points > 0 {
                    *takers.entry(skill).or_insert(0) += 1;
                }
            }
        }
        SkillTakers(takers)
    }

    /// Every player's kills and deaths by match level, test bots ([`bots`]) and accounts that
    /// never played left out: (account id, name, the stats the team split reads), for the wiki's
    /// team-balance example. Locks each account in turn: call it with none locked.
    pub fn level_stats(&self) -> Vec<(u32, String, level_stats::LevelStats)> {
        let accounts: Vec<(u32, Arc<Mutex<Account>>)> =
            self.accounts.locked().iter().map(|(id, account)| (*id, account.clone())).collect();
        let bots = self.bots.locked().clone();
        accounts
            .into_iter()
            .filter_map(|(id, account)| {
                let account = account.locked();
                (!bots.contains(&account.name.to_ascii_lowercase()) && !account.level_stats.rows().is_empty())
                    .then(|| (id, account.name.clone(), account.level_stats.clone()))
            })
            .collect()
    }

    /// How many times each item is in the kits of the players' active presets
    /// (the kits, [`presets`]), a kit holding it twice counting twice, for the
    /// wiki's equipment, weapons and supplies pages: accounts that played a
    /// match, test bots ([`bots`]) not counted, nor a kit that holds exactly
    /// what a new account is given ([`tutorial::is_given`]; the owner's of
    /// 2026-12-14: a kit counts once it is changed). Locks each account in
    /// turn: call it with none locked.
    pub fn wearers(&self) -> Wearers {
        let accounts: Vec<Arc<Mutex<Account>>> = self.accounts.locked().values().cloned().collect();
        let bots = self.bots.locked().clone();
        let mut wearers = HashMap::new();
        for account in accounts {
            let account = account.locked();
            if account.map_plays.iter().all(|&(_, plays)| plays == 0)
                || bots.contains(&account.name.to_ascii_lowercase())
            {
                continue;
            }
            let worn = account
                .kits
                .iter()
                .filter(|kit| !tutorial::is_given(&account, &kit.slots))
                .flat_map(|kit| kit.slots.iter().flatten())
                .filter_map(|slot| account.item(slot.item_id));
            for item in worn {
                *wearers.entry(item.dict_id).or_insert(0) += 1;
            }
        }
        Wearers(wearers)
    }
    /// The account changed: it is written on the next pass. Never waits on
    /// an account, so it may be called with one locked.
    pub fn mark_dirty(&self, account_id: u32) {
        if self.writer.is_some() {
            self.dirty.locked().insert(account_id);
            self.wake.notify_one();
        }
    }

    /// Whether the account is marked and not written yet.
    pub fn is_dirty(&self, account_id: u32) -> bool {
        self.dirty.locked().contains(&account_id)
    }

    /// Write every account marked since the last pass, now. Each is copied
    /// out under its own lock and written with none held; one equal to what
    /// was last written is skipped, and one that fails stays marked. Call
    /// it with no account locked. Returns how many were written.
    pub fn flush(&self) -> usize {
        let Some(writer) = &self.writer else {
            return 0;
        };
        let mut writer = writer.locked();
        // The clans that changed, disbanded ones first (an id is not used
        // twice, but a write that failed is tried again in any order).
        let (changed, deleted) = self.clans.take_changes();
        for clan_id in deleted {
            if let Err(error) = writer.repository.delete_clan(clan_id) {
                log::error!("Clan {clan_id} not deleted: {error}; retrying");
                self.clans.mark_unsaved(clan_id, true);
            }
        }
        for clan in changed {
            if let Err(error) = writer.repository.save_clan(&clan) {
                log::error!("Clan {} not saved: {error}; retrying", clan.id);
                self.clans.mark_unsaved(clan.id, false);
            }
        }
        let mut dirty: Vec<u32> = std::mem::take(&mut *self.dirty.locked())
            .into_iter()
            .collect();
        dirty.sort_unstable();
        // The accounts the admin changed first, each with its audit rows in
        // one write: a row is never kept without the change it tells of.
        let mut written = 0;
        let (_, admin_failed) = self.write_actions(&mut writer, &mut written);
        for account_id in dirty {
            // Retried with its rows on the next pass, never without them.
            if admin_failed.contains(&account_id) {
                continue;
            }
            let Some(account) = self.get(account_id) else {
                continue;
            };
            let copy = account.locked().clone();
            if writer.saved.get(&account_id) == Some(&copy) {
                continue;
            }
            match writer.repository.save(account_id, &copy) {
                Ok(()) => {
                    writer.saved.insert(account_id, copy);
                    written += 1;
                }
                Err(error) => {
                    log::error!("0.26g account {account_id} not saved: {error}; retrying");
                    self.dirty.locked().insert(account_id);
                }
            }
        }
        // After the accounts: a match's report is never kept ahead of what
        // the match gave them.
        for hook in self.flush_hooks.locked().iter() {
            hook(writer.repository.as_mut());
        }
        written
    }

    /// Start the saver: every [`crate::SAVE_INTERVAL`], or sooner when an
    /// account is marked, it writes the marked accounts. `None` for a store
    /// kept in memory.
    pub fn spawn_saver(self: &Arc<Self>) -> Option<std::thread::JoinHandle<()>> {
        self.writer.as_ref()?;
        let store = self.clone();
        let saver = std::thread::Builder::new()
            .name("saver-026g".to_owned())
            .spawn(move || {
                loop {
                    {
                        let dirty = store.dirty.locked();
                        let _ = store.wake.wait_timeout(dirty, crate::SAVE_INTERVAL);
                    }
                    let saved = store.flush();
                    if saved > 0 {
                        log::debug!("Saved {saved} 0.26g accounts");
                    }
                }
            })
            .expect("failed to spawn the 0.26g saver thread");
        Some(saver)
    }

    /// The writer, waited for [`RESET_WRITE_WAIT`] at most: the saver holds
    /// it for its whole pass, and an admin's request should not hang on a
    /// long one. `None`: still busy.
    fn writer_soon(writer: &Mutex<Writer>) -> Option<MutexGuard<'_, Writer>> {
        let deadline = Instant::now() + RESET_WRITE_WAIT;
        loop {
            match writer.try_lock() {
                Ok(writer) => return Some(writer),
                Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryLockError::WouldBlock) => return None,
            }
        }
    }

    /// The admin changed the account (`moderation`, the admin page): it is
    /// written now, on the caller's thread, with `action` added to the
    /// audit trail in the same write (both are kept or neither); this
    /// account and the audit rows waiting, nothing else (not the saver's
    /// whole pass). Call it with no account locked.
    ///
    /// Past [`RESET_WRITE_WAIT`] for the writer the write is left to the
    /// saver, woken ([`ResetWrite::Pending`]); what the database refuses
    /// stays for the saver to retry, the account and its rows together, and
    /// the first error is returned. In every case the change stands in
    /// memory. A store kept in memory keeps no audit rows: the log has them.
    pub fn write_admin(&self, account_id: u32, action: AdminAction) -> ResetWrite {
        let Some(writer) = &self.writer else {
            return ResetWrite::Written;
        };
        self.pending_actions.locked().push(action);
        self.mark_dirty(account_id);
        let Some(mut writer) = Self::writer_soon(writer) else {
            self.wake.notify_one();
            return ResetWrite::Pending;
        };
        match self.write_actions(&mut writer, &mut 0).0 {
            Ok(()) => ResetWrite::Written,
            Err(error) => ResetWrite::Failed(error),
        }
    }

    /// Write the audit rows waiting, each account's with the account as it
    /// is now, in one write ([`GameRepository::save_admin`]): the rows
    /// alone when what was written of it is the account now (it has the
    /// change: a row waits only for a change made already). The rows of an
    /// account that fails stay, the account marked, for the next write.
    /// Returns the first error and the accounts that failed; `written`
    /// counts the accounts written.
    fn write_actions(
        &self,
        writer: &mut Writer,
        written: &mut usize,
    ) -> (Result<(), PersistError>, HashSet<u32>) {
        let waiting = std::mem::take(&mut *self.pending_actions.locked());
        let mut accounts: Vec<u32> = Vec::new();
        for action in &waiting {
            if !accounts.contains(&action.account_id) {
                accounts.push(action.account_id);
            }
        }
        let mut result = Ok(());
        let mut failed = HashSet::new();
        for account_id in accounts {
            let rows: Vec<AdminAction> = waiting
                .iter()
                .filter(|action| action.account_id == account_id)
                .cloned()
                .collect();
            let copy = self.get(account_id).map(|account| account.locked().clone());
            let write = copy
                .as_ref()
                .is_some_and(|copy| writer.saved.get(&account_id) != Some(copy));
            let account = if write { copy.as_ref() } else { None };
            match writer.repository.save_admin(account_id, account, &rows) {
                Ok(()) => {
                    if write && let Some(copy) = copy {
                        writer.saved.insert(account_id, copy);
                        *written += 1;
                    }
                }
                Err(error) => {
                    log::error!(
                        "Admin change of 0.26g account {account_id} not saved: {error}; retrying"
                    );
                    // Marked again (the saver may have taken the mark
                    // meanwhile): it retries, with the rows.
                    self.dirty.locked().insert(account_id);
                    failed.insert(account_id);
                    if result.is_ok() {
                        result = Err(error);
                    }
                }
            }
        }
        if !failed.is_empty() {
            let mut kept: Vec<AdminAction> = waiting
                .into_iter()
                .filter(|action| failed.contains(&action.account_id))
                .collect();
            let mut pending = self.pending_actions.locked();
            kept.append(&mut pending);
            *pending = kept;
        }
        (result, failed)
    }

    /// The account's latest `limit` rows of the admin's audit trail, the
    /// newest first, those not written yet included. `wait`: wait for a
    /// busy saver for [`RESET_WRITE_WAIT`] at most; else not at all (a
    /// request that waited for [`Self::write_admin`] already). `Err` when
    /// the database was busy or refused; empty for a store kept in memory.
    pub fn admin_actions(
        &self,
        account_id: u32,
        limit: usize,
        wait: bool,
    ) -> Result<Vec<AdminAction>, String> {
        let Some(writer) = &self.writer else {
            return Ok(Vec::new());
        };
        let writer = if wait {
            Self::writer_soon(writer)
        } else {
            match writer.try_lock() {
                Ok(writer) => Some(writer),
                Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            }
        };
        let Some(mut writer) = writer else {
            return Err("the database is busy; shown next time".to_owned());
        };
        // Under the writer: a row is either waiting or written, never both.
        let mut actions: Vec<AdminAction> = self
            .pending_actions
            .locked()
            .iter()
            .rev()
            .filter(|action| action.account_id == account_id)
            .take(limit)
            .cloned()
            .collect();
        let written = writer
            .repository
            .admin_actions(account_id, limit)
            .map_err(|error| error.to_string())?;
        actions.extend(written);
        actions.truncate(limit);
        Ok(actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_sign_in_makes_the_account() {
        let store = GameAccounts::new();
        assert!(store.is_empty());
        assert!(store.get(5).is_none());
        let account = store.get_or_create(5, "Alice");
        assert_eq!(account.locked().name, "Alice");
        // The same account from then on, whatever name is given.
        let again = store.get_or_create(5, "Other");
        assert!(Arc::ptr_eq(&account, &again));
        assert_eq!(store.len(), 1);
        // In memory only: nothing is marked or written.
        store.mark_dirty(5);
        assert!(!store.is_dirty(5));
        assert_eq!(store.flush(), 0);
        assert!(Arc::new(store).spawn_saver().is_none());
    }

    #[test]
    fn changes_are_written_and_come_back() {
        let repository = MemoryGameRepository::default();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let account = store.get_or_create(5, "Alice");
        assert!(store.is_dirty(5));
        assert_eq!(store.flush(), 1);
        assert_eq!(repository.saves(), 1);
        // Nothing marked: nothing written.
        assert_eq!(store.flush(), 0);
        // Marked but equal to what was written: skipped.
        store.mark_dirty(5);
        assert_eq!(store.flush(), 0);
        assert_eq!(repository.saves(), 1);
        // A change.
        account.locked().generic_money = 77;
        store.mark_dirty(5);
        assert_eq!(store.flush(), 1);
        assert_eq!(repository.get(5).unwrap().generic_money, 77);

        // A new store over the same repository has it.
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert_eq!(store.get(5).unwrap().locked().generic_money, 77);
        assert!(!store.is_dirty(5));
    }

    #[test]
    fn a_damaged_account_is_repaired_at_load_and_written_again() {
        let mut repository = MemoryGameRepository::default();
        let mut account = Account::new("Alice");
        account.active_kit = 99;
        account.kits[0].slots[0] = Some(KitSlot {
            item_id: 1234,
            count: 1,
        });
        repository.save(5, &account).unwrap();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        {
            let account = store.get(5).unwrap();
            let account = account.locked();
            assert_eq!(account.active_kit, 1);
            assert_eq!(account.kits[0].slots[0], None);
        }
        assert!(store.is_dirty(5));
        assert_eq!(store.flush(), 1);
        assert_eq!(repository.get(5).unwrap().active_kit, 1);
    }

    /// The owner, 2026-12-04: a copy no longer in the game is its plain item
    /// after the load, with its id, its modifications (the copy's bonuses and
    /// a rolled one), its camouflage (on the jacket: the test data's guns
    /// take none), its kit's place and a preset's slot;
    /// one owned beside its plain item makes two of it. The account is
    /// written again, and a second load changes nothing.
    #[test]
    fn a_retired_copy_is_its_plain_item_after_the_load() {
        use survarium::v026g::dictionary::Dictionary;
        use survarium::v026g::golden;
        use survarium::v026g::lobby::FULL_CONDITION;
        use survarium::v026g::modifications::{self, Modifications};

        let dictionary = Dictionary::shared();
        let dict = |name: &str| dictionary.item_named(name).unwrap().dict_id;
        let slot_of = |dict_id: u16| {
            (0..account::KIT_SLOTS).find(|&slot| dictionary.fits(dict_id, slot as u8)).unwrap()
        };
        let (vss, jacket) = (dict("vss"), dict("bm_torso_4"));
        let takes = modifications::item_mods(vss).unwrap().modifications;
        let rolled = Modifications::shared()
            .modifications
            .iter()
            .find(|row| row.drop_weight > 0.0 && takes & (1 << row.kind) != 0 && row.id != golden::SILVER_BONUS)
            .unwrap()
            .id;
        let mut account = Account::new("Alice");
        let plain = account.add_item(vss, FULL_CONDITION);
        let copy = account.add_item(dict("vss_premium"), FULL_CONDITION);
        let camo = account.add_item(dict("camo_city"), FULL_CONDITION);
        let camouflage = account::Upgrade {
            id: camo,
            a: dict("camo_city").into(),
            value: 0,
            param: modifications::CAMO_SLOT,
        };
        {
            let item = account.item_mut(copy).unwrap();
            assert_eq!(item.modifications, [(golden::SILVER_BONUS, false)]);
            item.modifications.push((rolled, false));
        }
        let piece = account.add_item(dict("bm_torso_4_premium"), FULL_CONDITION);
        account.item_mut(piece).unwrap().upgrades = vec![camouflage];
        let bonuses = account.item(piece).unwrap().modifications.clone();
        assert_eq!(bonuses.len(), 2);
        let (gun_slot, piece_slot) = (slot_of(vss), slot_of(jacket));
        account.kits[0].slots[gun_slot] = Some(KitSlot { item_id: copy, count: 1 });
        account.kits[0].slots[piece_slot] = Some(KitSlot { item_id: piece, count: 1 });
        let mut preset = presets::Preset::EMPTY;
        preset.kits[0][gun_slot] = Some(presets::PresetSlot {
            item_id: copy,
            dict_id: dict("vss_premium"),
            count: 1,
        });
        account.presets[1] = Some(preset);
        let mut repository = MemoryGameRepository::default();
        repository.save(5, &account).unwrap();

        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let loaded = store.get(5).unwrap().locked().clone();
        let gun = loaded.item(copy).unwrap();
        assert_eq!(gun.dict_id, vss);
        assert_eq!(gun.modifications, [(golden::SILVER_BONUS, false), (rolled, false)]);
        assert_eq!(loaded.item(plain).unwrap().dict_id, vss);
        assert_eq!(loaded.inventory.iter().filter(|item| item.dict_id == vss).count(), 2);
        let jacket_now = loaded.item(piece).unwrap();
        assert_eq!((jacket_now.dict_id, &jacket_now.modifications), (jacket, &bonuses));
        assert_eq!(jacket_now.upgrades, [camouflage]);
        assert_eq!(loaded.kits[0].slots[gun_slot], Some(KitSlot { item_id: copy, count: 1 }));
        assert_eq!(loaded.kits[0].slots[piece_slot], Some(KitSlot { item_id: piece, count: 1 }));
        let kept = loaded.presets[1].as_ref().unwrap().kits[0][gun_slot].unwrap();
        assert_eq!((kept.item_id, kept.dict_id), (copy, vss));
        assert!(
            loaded
                .inventory
                .iter()
                .all(|item| dictionary.item(item.dict_id).unwrap().retired_for.is_none())
        );
        assert!(store.is_dirty(5));
        assert_eq!(store.flush(), 1);

        // Loaded again: nothing to change, nothing written.
        let again = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert_eq!(*again.get(5).unwrap().locked(), loaded);
        assert!(!again.is_dirty(5));
    }

    /// An item of `cfg_name`'s config, owned by `account`, worn in `slot`
    /// of its first kit as a kit saved before the covered-slots rule.
    fn worn(account: &mut Account, cfg_name: &str, slot: usize) -> u32 {
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let item = dictionary
            .items
            .iter()
            .find(|item| item.cfg_name == cfg_name)
            .unwrap_or_else(|| panic!("{cfg_name}"));
        assert!(
            dictionary.fits(item.dict_id, slot as u8),
            "{cfg_name} in {slot}"
        );
        let item_id = account.add_item(item.dict_id, 100);
        account.kits[0].slots[slot] = Some(KitSlot { item_id, count: 1 });
        item_id
    }

    #[test]
    fn kits_saved_against_the_covered_slots_rule_are_mended_at_load() {
        let mut repository = MemoryGameRepository::default();
        // The Pilgrim helmet, which has its mask built in, over a mask, and
        // a torso beside them.
        let mut pilgrim = Account::new("Alice");
        let helmet = worn(
            &mut pilgrim,
            "gameplay/items/armour/helmet/edge_helmet_6.options",
            0,
        );
        let mask = worn(
            &mut pilgrim,
            "gameplay/items/armour/mask/bandit_026.options",
            1,
        );
        let torso = worn(
            &mut pilgrim,
            "gameplay/items/armour/torso/scavenger_torso_1.options",
            2,
        );
        let pistol = pilgrim.kits[0].slots[7];
        repository.save(5, &pilgrim).unwrap();
        // The Zubr UM-4 helmet, which has its mask built in, over a mask.
        let mut zubr = Account::new("Bob");
        let zubr_helmet = worn(
            &mut zubr,
            "gameplay/items/armour/helmet/renesanse_helmet_6.options",
            0,
        );
        let zubr_mask = worn(
            &mut zubr,
            "gameplay/items/armour/mask/bandit_026.options",
            1,
        );
        repository.save(6, &zubr).unwrap();

        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        {
            let account = store.get(5).unwrap();
            let account = account.locked();
            let slots = account.kits[0].slots;
            assert_eq!(slots[0].map(|held| held.item_id), Some(helmet));
            assert!(slots[1].is_none());
            assert_eq!(slots[2].map(|held| held.item_id), Some(torso));
            assert_eq!(slots[7], pistol);
            assert!(account.item(mask).is_some(), "taken off, still owned");
            assert!(account.kits[0].revision > pilgrim.kits[0].revision);
        }
        {
            let account = store.get(6).unwrap();
            let account = account.locked();
            let slots = account.kits[0].slots;
            assert_eq!(slots[0].map(|held| held.item_id), Some(zubr_helmet));
            assert!(slots[1].is_none());
            assert!(account.item(zubr_mask).is_some());
        }
        assert!(store.is_dirty(5) && store.is_dirty(6));
        assert_eq!(store.flush(), 2);
        assert!(repository.get(5).unwrap().kits[0].slots[1].is_none());
        // Mended once: loaded again, there is nothing to do.
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert!(!store.is_dirty(5) && !store.is_dirty(6));
    }

    /// A kit saved before the rule of one pocket an item type: the speed
    /// booster in three pockets. Merged at load into the first, written
    /// once, with the inventory as it was.
    #[test]
    fn kits_saved_with_a_type_in_two_pockets_are_merged_at_load() {
        let mut repository = MemoryGameRepository::default();
        let mut account = Account::new("Alice");
        account.wear_roomy_gear(0);
        let speed = survarium::v026g::dictionary::Dictionary::shared()
            .item_named("speed_booster")
            .unwrap()
            .dict_id;
        let booster = account.add_item(speed, 3);
        for pocket in [14, 15, 17] {
            account.kits[0].slots[pocket] = Some(KitSlot {
                item_id: booster,
                count: 1,
            });
        }
        repository.save(5, &account).unwrap();

        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        {
            let loaded = store.get(5).unwrap();
            let loaded = loaded.locked();
            let pockets: Vec<Option<u32>> = loaded.kits[0].slots[13..=18]
                .iter()
                .map(|slot| slot.map(|held| held.item_id))
                .collect();
            assert_eq!(pockets, [None, Some(booster), None, None, None, None]);
            assert_eq!(loaded.inventory, account.inventory);
        }
        assert!(store.is_dirty(5));
        assert_eq!(store.flush(), 1);
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert!(!store.is_dirty(5));
    }

    /// Data made without a patch: the accounts' items, modifications and
    /// quests it lacks stop the load, each named with its accounts, and
    /// nothing of any account is changed or written (the old `repair`
    /// threw such items away and saved that).
    #[test]
    fn accounts_naming_what_the_game_data_lacks_stop_the_load_unchanged() {
        let mut repository = MemoryGameRepository::default();
        let mut alice = Account::new("Alice");
        let lost = alice.add_item(9999, 100);
        alice.inventory[0].modifications.push((987_654, false));
        let lost_too = alice.add_item(9998, 1);
        repository.save(5, &alice).unwrap();
        let mut bob = Account::new("Bob");
        bob.add_item(9999, 100);
        bob.quest_cooldowns.push((987_655, 1_900_000_000));
        repository.save(6, &bob).unwrap();
        // One whose items are all known is no part of the message.
        repository.save(7, &Account::new("Carol")).unwrap();
        let saves = repository.saves();

        let error = GameAccounts::with_repository(Box::new(repository.clone()))
            .err()
            .expect("refused");
        assert!(matches!(error, PersistError::GameData(_)), "{error}");
        let error = error.to_string();
        for named in [
            "item dict ids 9998 (account 5), 9999 (account 5, account 6)",
            "modification ids 987654 (account 5)",
            "quest ids 987655 (account 6)",
            "srp-game-data build",
        ] {
            assert!(error.contains(named), "{named}: {error}");
        }
        assert!(!error.contains("account 7"), "{error}");
        assert_eq!(repository.saves(), saves);
        assert_eq!(repository.get(5).unwrap(), alice);
        assert!(repository.get(5).unwrap().item(lost).is_some());

        // The data has them again (here: they are taken out): it loads.
        alice
            .inventory
            .retain(|item| item.item_id != lost && item.item_id != lost_too);
        alice.inventory[0].modifications.pop();
        repository.save(5, &alice).unwrap();
        bob.inventory.retain(|item| item.dict_id != 9999);
        bob.quest_cooldowns.clear();
        repository.save(6, &bob).unwrap();
        assert!(GameAccounts::with_repository(Box::new(repository)).is_ok());
    }

    /// An own modification the data lacks because the load replaces it
    /// (`survarium::v026g::retired_rolls`: reliability, a removed kind) is no
    /// data missing: the load replaces it and writes the account again.
    #[test]
    fn a_reliability_bonus_is_replaced_at_the_load_and_written() {
        use survarium::v026g::dictionary::Dictionary;
        use survarium::v026g::lobby::FULL_CONDITION;
        use survarium::v026g::retired_rolls;

        let mut repository = MemoryGameRepository::default();
        let mut alice = Account::new("Alice");
        let rifle = alice.add_item(
            Dictionary::shared().item_named("ak_74m").unwrap().dict_id,
            FULL_CONDITION,
        );
        alice.item_mut(rifle).unwrap().modifications = vec![(2000, false), (2093, false)];
        alice.item_mut(rifle).unwrap().reroll.modification = 2093;
        repository.save(5, &alice).unwrap();
        let saves = repository.saves();

        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let loaded = store.get(5).unwrap().locked().clone();
        let own = items_rules::own_modifications(loaded.item(rifle).unwrap());
        assert_eq!(own.len(), 2);
        assert_eq!(own[0], 2000);
        assert!(!retired_rolls::of_removed_kind(own[1]));
        assert_eq!(loaded.item(rifle).unwrap().reroll.modification, own[1]);
        assert!(store.is_dirty(5));
        assert_eq!(store.flush(), 1);
        assert_eq!(repository.saves(), saves + 1);
        assert_eq!(repository.get(5).unwrap(), loaded);
    }

    #[test]
    fn the_ranking_is_by_the_favourite_weapons_kills() {
        let store = GameAccounts::new();
        store.get_or_create(1, "Alice");
        store.get_or_create(2, "Bob");
        store.get_or_create(3, "Eve");
        {
            let mut favourites = store.favourites.locked();
            favourites.killed(3, 1_000, 7, 3);
            favourites.killed(2, 1_000, 5, 2);
            favourites.killed(2, 1_100, 5, 2);
        }
        let rows: Vec<(String, Option<u16>)> = store
            .ranking(2_000)
            .into_iter()
            .map(|row| (row.name, row.favourite.map(|favourite| favourite.kills)))
            .collect();
        assert_eq!(
            rows,
            [("Bob".into(), Some(4)), ("Eve".into(), Some(3)), ("Alice".into(), None)]
        );
        // Past the window nobody has one: by id.
        let names: Vec<String> = store
            .ranking(2_000 + favourite::WINDOW_SECONDS)
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(names, ["Alice", "Bob", "Eve"]);
    }

    #[test]
    fn the_board_is_of_those_with_a_favourite_and_counts_their_battles() {
        let store = GameAccounts::new();
        // No favourite: not on the board, whatever it played.
        store.get_or_create(1, "Alice");
        for (id, name, kills, plays) in [(2, "Bob", 2, 3), (3, "Eve", 3, 1), (4, "Dan", 1, 2)] {
            let account = store.get_or_create(id, name);
            let mut account = account.locked();
            account.clan_tag = if id == 3 { "TAG".into() } else { String::new() };
            for _ in 0..plays {
                matchmaking::count_map_play(&mut account, 1 + id as u8 % 2);
            }
            store.favourites.locked().killed(id, 100, 9, kills);
        }
        matchmaking::count_map_play(&mut store.get(1).unwrap().locked(), 1);
        let board = store.board(10, 1_000);
        let rows: Vec<(&str, &str, u16)> = board
            .top
            .iter()
            .map(|row| (row.name.as_str(), row.clan_tag.as_str(), row.favourite.kills))
            .collect();
        assert_eq!(rows, [("Eve", "TAG", 3), ("Bob", "", 2), ("Dan", "", 1)]);
        assert_eq!(board.battles, 7);
        assert_eq!(store.board(2, 1_000).top.len(), 2);
        // A test bot is neither listed nor counted.
        store.set_bots(&["bob".to_owned()]);
        let board = store.board(10, 1_000);
        assert_eq!(board.top.len(), 2);
        assert_eq!(board.battles, 4);
        assert_eq!(GameAccounts::new().board(10, 1_000), Board::default());
    }

    #[test]
    fn skill_takers_count_accounts_with_points_but_no_bots() {
        let store = GameAccounts::new();
        *store.get_or_create(1, "Alice").locked().skills_mut() = vec![(101, 5), (102, 1)];
        *store.get_or_create(2, "Bob").locked().skills_mut() = vec![(101, 1), (102, 0)];
        store.get_or_create(3, "Eve");
        let takers = store.skill_takers();
        assert_eq!((takers.of(101), takers.of(102), takers.of(103)), (2, 1, 0));
        store.set_bots(&["bob".to_owned()]);
        assert_eq!(store.skill_takers().of(101), 1);
    }

    #[test]
    fn wearers_sum_the_kits_of_the_active_presets() {
        let store = GameAccounts::new();
        let wear = |id: u32, name: &str, kits: &[&[u16]], played: bool| {
            let account = store.get_or_create(id, name);
            let mut account = account.locked();
            account.kits.clear();
            for (at, dict_ids) in kits.iter().enumerate() {
                let mut kit = Kit::empty(at as u32 + 1);
                for (slot, &dict_id) in dict_ids.iter().enumerate() {
                    let item_id = 100 + (at * 10 + slot) as u32;
                    account.inventory.push(Item {
                        item_id,
                        dict_id,
                        condition_or_stack: 0,
                        modifications: Vec::new(),
                        upgrades: Vec::new(),
                        reroll: Default::default(),
                        roll_seed: 17,
                    });
                    kit.slots[slot] = Some(KitSlot { item_id, count: 1 });
                }
                account.kits.push(kit);
            }
            account.map_plays = if played { vec![(1, 3)] } else { Vec::new() };
        };
        wear(1, "Alice", &[&[10], &[11]], true);
        wear(2, "Bob", &[&[10], &[10]], true);
        wear(3, "Eve", &[&[10]], false);
        let wearers = store.wearers();
        assert_eq!((wearers.of(10), wearers.of(11), wearers.of(12)), (3, 1, 0));
        store.set_bots(&["bob".to_owned()]);
        assert_eq!(store.wearers().of(10), 1);
    }

    #[test]
    fn wearers_leave_out_the_kits_as_they_were_given() {
        let store = GameAccounts::new();
        let (account, _) = store.sign_up(1, "Alice");
        account.locked().map_plays = vec![(1, 3)];
        let held = |kit: usize| -> Vec<u16> {
            let account = account.locked();
            let slots = account.kits[kit].slots;
            slots.iter().flatten().map(|slot| account.item(slot.item_id).unwrap().dict_id).collect()
        };
        let given: Vec<u16> = (0..account::KITS).flat_map(held).collect();
        assert!(!given.is_empty());
        let counted = |kits: &[usize]| {
            let wearers = store.wearers();
            given.iter().all(|&dict_id| {
                let held = kits.iter().flat_map(|&kit| held(kit));
                wearers.of(dict_id) == held.filter(|&held| held == dict_id).count() as u32
            })
        };
        assert!(counted(&[]));
        // A modification more on kit 1's weapon: kit 1 is the player's own, kits 2 and 3 are as
        // they were given.
        {
            let mut account = account.locked();
            let weapon = account.kits[0].slots[7].unwrap().item_id;
            account.item_mut(weapon).unwrap().modifications.push((1004, false));
        }
        assert!(counted(&[0]));
        // A unit less in a pocket of kit 2: kit 2 is changed too.
        {
            let mut account = account.locked();
            let mut slots = account.kits[1].slots.iter_mut().flatten();
            let slot = slots.find(|slot| slot.count > 1).unwrap();
            slot.count -= 1;
        }
        assert!(counted(&[0, 1]));
    }

    fn admin_action(account_id: u32, change: &str) -> AdminAction {
        AdminAction {
            at: 1,
            admin: "t".into(),
            account_id,
            account: "Alice".into(),
            kind: "money".into(),
            change: change.into(),
            reason: "farmed".into(),
            before: "a".into(),
            after: "b".into(),
        }
    }

    #[test]
    fn an_admin_change_is_written_at_once_with_its_audit_row() {
        let repository = MemoryGameRepository::default();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let account = store.get_or_create(5, "Alice");
        store.get_or_create(6, "Bob");
        store.flush();
        let saves = repository.saves();
        account.locked().generic_money = 7;
        // Bob changed too, but only the admin's account is written now.
        store.get(6).unwrap().locked().generic_money = 9;
        store.mark_dirty(6);
        assert!(matches!(
            store.write_admin(5, admin_action(5, "first")),
            ResetWrite::Written
        ));
        assert_eq!(repository.saves(), saves + 1);
        assert_eq!(repository.get(5).unwrap().generic_money, 7);
        assert_ne!(repository.get(6).unwrap().generic_money, 9);
        assert_eq!(repository.all_admin_actions(), [admin_action(5, "first")]);
        assert_eq!(
            store.admin_actions(5, 10, true).unwrap(),
            [admin_action(5, "first")]
        );
        assert!(store.admin_actions(6, 10, true).unwrap().is_empty());
        // A store kept in memory keeps the log only.
        let memory = GameAccounts::new();
        memory.get_or_create(5, "Alice");
        assert!(matches!(
            memory.write_admin(5, admin_action(5, "x")),
            ResetWrite::Written
        ));
        assert!(memory.admin_actions(5, 10, true).unwrap().is_empty());
    }

    #[test]
    fn an_admin_change_the_database_refused_is_an_error_and_retried() {
        let repository = MemoryGameRepository::default();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let account = store.get_or_create(5, "Alice");
        store.flush();
        repository.fail_saves(true);
        account.locked().generic_money = 3;
        assert!(matches!(
            store.write_admin(5, admin_action(5, "refused")),
            ResetWrite::Failed(_)
        ));
        assert!(store.is_dirty(5));
        assert!(repository.all_admin_actions().is_empty());
        // Waiting rows are shown all the same, the newest first.
        store.write_admin(5, admin_action(5, "second"));
        let shown: Vec<String> = store
            .admin_actions(5, 10, true)
            .unwrap()
            .into_iter()
            .map(|action| action.change)
            .collect();
        assert_eq!(shown, ["second", "refused"]);
        // The saver's next pass writes the account and the rows, in order.
        repository.fail_saves(false);
        store.flush();
        assert_eq!(repository.get(5).unwrap().generic_money, 3);
        let written: Vec<String> = repository
            .all_admin_actions()
            .into_iter()
            .map(|action| action.change)
            .collect();
        assert_eq!(written, ["refused", "second"]);
        assert_eq!(store.admin_actions(5, 1, true).unwrap().len(), 1);
    }

    #[test]
    fn an_audit_row_is_never_kept_without_its_account_change() {
        let repository = MemoryGameRepository::default();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        let account = store.get_or_create(5, "Alice");
        account.locked().generic_money = 500;
        store.flush();
        // The database refuses the account, not a row alone.
        repository.fail_account_saves(true);
        account.locked().generic_money = 0;
        assert!(matches!(
            store.write_admin(5, admin_action(5, "taken")),
            ResetWrite::Failed(_)
        ));
        assert_eq!(repository.get(5).unwrap().generic_money, 500);
        assert!(
            repository.all_admin_actions().is_empty(),
            "the row tells of a change the database does not have"
        );
        // The saver's retry, refused again: still neither.
        store.flush();
        assert_eq!(repository.get(5).unwrap().generic_money, 500);
        assert!(repository.all_admin_actions().is_empty());
        assert!(store.is_dirty(5));
        // Then both, in one write.
        repository.fail_account_saves(false);
        assert_eq!(store.flush(), 1);
        assert_eq!(repository.get(5).unwrap().generic_money, 0);
        assert_eq!(repository.all_admin_actions(), [admin_action(5, "taken")]);
        // Nothing is written twice.
        store.flush();
        assert_eq!(repository.all_admin_actions().len(), 1);
    }

    #[test]
    fn an_admin_change_waits_for_a_busy_saver_only_so_long() {
        let repository = MemoryGameRepository::default();
        let store = Arc::new(GameAccounts::with_repository(Box::new(repository.clone())).unwrap());
        store.get_or_create(5, "Alice").locked().generic_money = 4;
        let held = store.writer.as_ref().unwrap().locked();
        let pending = std::thread::scope(|scope| {
            scope
                .spawn(|| store.write_admin(5, admin_action(5, "busy")))
                .join()
                .unwrap()
        });
        assert!(matches!(pending, ResetWrite::Pending));
        // The history after a write that waited already: no second wait.
        let started = Instant::now();
        let history = std::thread::scope(|scope| {
            scope
                .spawn(|| store.admin_actions(5, 10, false))
                .join()
                .unwrap()
        });
        assert!(started.elapsed() < RESET_WRITE_WAIT, "it waited again");
        assert_eq!(
            history,
            Err("the database is busy; shown next time".to_owned())
        );
        drop(held);
        assert!(store.is_dirty(5));
        store.flush();
        assert_eq!(repository.get(5).unwrap().generic_money, 4);
        assert_eq!(repository.all_admin_actions().len(), 1);
    }

    /// The Legend's look goes once into the inventory of each listed account
    /// that owns none: written, then marked; a second start gives nothing,
    /// and an account not listed gets none.
    #[test]
    fn a_look_is_given_once_to_its_listed_accounts() {
        // The test data has no own camouflages: a generic one stands for the look.
        let grant = &looks_once::LookGrant::new("test_look_given", "camo_city", "# owners\n11\n19\n");
        let look = grant.look_in(survarium::v026g::dictionary::Dictionary::shared()).unwrap();
        let (given, owner, unlisted) = (11, 19, 5);
        let mut repository = MemoryGameRepository::default();
        let mut owns = Account::new("Owns");
        owns.add_item(look, survarium::v026g::lobby::FULL_CONDITION);
        repository.save(given, &Account::new("Given")).unwrap();
        repository.save(owner, &owns).unwrap();
        repository.save(unlisted, &Account::new("Unlisted")).unwrap();
        let store = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert_eq!(store.give_look_once(grant).unwrap(), Some(vec![given]));
        let count = |account_id: u32| {
            repository.get(account_id).unwrap().inventory.iter().filter(|item| item.dict_id == look).count()
        };
        assert_eq!((count(given), count(owner), count(unlisted)), (1, 1, 0));
        let again = GameAccounts::with_repository(Box::new(repository.clone())).unwrap();
        assert_eq!(again.give_look_once(grant).unwrap(), None);
        assert_eq!(count(given), 1);
    }
}
