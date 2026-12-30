//! A small website for the people running srp.
//!
//! - `/` is a home page: what the project is and where it came from.
//! - `/exchange` (`GET`) says that there is no gold: everything is bought
//!   with silver. The SHOP button of the launchers already in players' hands
//!   opens it ([`v026g::no_gold`]). Nothing is exchanged on the page.
//! - `/launcher/…` and `/api/client-files` are for the patched game launcher
//!   and its updater ([`launcher`]): the page it shows in its window, and
//!   which archive `/download` hands out now.
//! - `/torrent` and `/Skhid-get.bat`: the download file's torrent and the
//!   bootstrap script, when there are ([`torrent`]).
//! - `/patches` is the list of `resources.db`'s patches the updater keeps in
//!   the game folder: those the server's game data was made of ([`patches`]);
//!   `/patch-sizes` their sizes, for the updater's bar over all it downloads.
//! - `/replays/<token>` is the replay file of the match a token of the
//!   lobby's "Watch replay" is for
//!   (`session::v026g::replays`): `SRP_REPLAY_DIR/<id:08x>.sur`, named from
//!   the token's match id alone ([`replay_file`]); anything else under
//!   `/replays` is one and the same "not found", and an address that fails
//!   too often is answered `429` for a while ([`Web::replay`]).
//! - `/api/game-night` (`POST`) is where the Discord bot tells the players'
//!   next game night, with `SRP_GAME_NIGHT_TOKEN` ([`v026g::GAME_NIGHT`]);
//!   the lobby says it to each game that starts.
//! - The admin page changes the silver and gold of any account, for testing.
//!   It exists only when `SRP_ADMIN_TOKEN` and `SRP_ADMIN_PATH` (a hard to
//!   guess name, served at `/<name>`) are set, and only for the addresses in
//!   `SRP_ADMIN_IPS` (default: this machine). Anyone else gets the same
//!   "not found" as for a page that does not exist. It also resets a
//!   forgotten password, on its Password tab or by a script's one POST
//!   ([`password_reset`]).
//! - `/admin` (no link to it anywhere) is the same forms for the accounts
//!   whose role is admin ([`admin_auth`]: a sign-in with their game account,
//!   then a session), with views of their own ([`admin_views`]: who is
//!   online, srp's logs, one player's page).
//!
//! It listens on `SRP_WEB_BIND:SRP_WEB_PORT`, by default 127.0.0.1:8088: the
//! page is plain HTTP, so a public host puts HTTPS in front of it (the
//! compose file's Caddy) instead of opening the port. The server page's
//! requests carry their own credentials (no cookie); `/admin`'s session
//! cookie is `SameSite=Strict`, and its forms carry the session's token.
//!
//! It is the 0.26g game's page ([`run_026g`], [`v026g`]: the 0.26g
//! accounts, the lobby told of every change), as `srp` starts it. The 0.21d
//! page is in `srp-021d/servers/web-server`.

mod admin_auth;
mod admin_views;
mod bot_data;
mod bots;
mod artefacts;
mod built;
mod cosmetics;
mod damage;
mod encoding;
mod equipment;
mod faction_wars;
mod formulas;
mod game_log;
mod history;
mod kits;
mod icons;
pub mod item_tables;
mod launcher;
mod maps;
mod moderation;
mod modes;
mod modifiers;
mod networks;
mod new_account;
mod password_reset;
mod patches;
mod quests;
mod range;
mod rename;
mod skills;
mod stats;
mod supplies;
mod torrent;
mod v026g;
mod wiki;
mod words;

pub use bot_data::BotData;
pub use modes::Pools;
pub use patches::{Downloads, OfferedPatch};
pub use v026g::{Game, LiveKind, LiveMatch, LivePhase, LiveStanding, LobbyLink, MatchCounter};

use sha2::Digest as _;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use session::utc::{clock as clock_utc, date as date_utc};
use session::v026g::replays::{Refused, Replays};
use ban_reason::BanReason;
use session::{Ban, LockExt, Net, SessionStore};
use survarium::v026g::localization::Language;

/// What the home page tells a new player, fixed at start-up.
struct Connect {
    /// `SRP_DOWNLOAD_URL`: where the patched game can be had.
    download_url: Option<String>,
    /// `SRP_DOWNLOAD_SHA256`: its checksum.
    sha256: Option<String>,
    /// `SRP_DOWNLOAD_FILE`: a file this server hands out itself at
    /// `/download` (the only file it ever serves; no path comes from a request).
    download_file: Option<PathBuf>,
    /// `SRP_OTHER_SERVER_URL`: the page of the server for the other game
    /// version (0.21d and 0.26g link to each other); `https://` only.
    other_url: Option<String>,
    /// `SRP_GAME_URL` (the 0.26g page): where the original, unchanged game
    /// can be had; `https://` only. The page's own download is then only
    /// the few files that go over it.
    game_url: Option<String>,
    /// `SRP_TEST_SERVER=on`: every page says this is the test server. The
    /// link of `SRP_OTHER_SERVER_URL` is then the players' server.
    test_server: bool,
}

/// Downloads of that file at one time; more get "busy, try again". The
/// replays of `/replays/` have as many slots again, of their own: they never
/// take the archive's.
const MAX_DOWNLOADS: u32 = 5;
/// Downloads at one time of the bots' files that every map needs (their leaves and grass), in places of their own beside the
/// [`MAX_DOWNLOADS`] of the other bots' files: hundreds of megabytes of maps never keep these 14 out.
const MAX_EVERY_MAP_DOWNLOADS: u32 = 4;
/// A download slower than this for a minute is cut, so slow readers cannot
/// hold the slots.
const MIN_DOWNLOAD_RATE: u64 = 32 * 1024;
const DOWNLOAD_GRACE: Duration = Duration::from_secs(60);

static CONNECT: OnceLock<Connect> = OnceLock::new();

fn env_text(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

const MAX_REQUEST: usize = 4096;
const MAX_CONNECTIONS: u32 = 64;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// The longest timed ban, in hours (ten years); longer is for good.
const MAX_BAN_HOURS: u64 = 24 * 365 * 10;
/// The furthest a maintenance can be planned: a week.
const MAX_MAINTENANCE_MINUTES: u64 = 7 * 24 * 60;
/// Wrong admin tokens in a row before the admin page waits.
const MAX_TOKEN_FAILURES: u32 = 5;
const TOKEN_LOCKOUT: Duration = Duration::from_secs(60);
/// The `Content-Security-Policy` of every page but the launcher's
/// ([`launcher::policy`]).
const POLICY: &str =
    "default-src 'none'; style-src 'unsafe-inline'; font-src 'self'; form-action 'self'";

/// The page's languages: the game's twelve, in its order. A page is asked
/// for in one of them, names the game's things in it ([`Lang::game`]) and
/// says its own words in it where its file has them ([`Lang::t`],
/// `words`), in English where not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    En,
    Uk,
    Ru,
    De,
    Pl,
    Sr,
    Cs,
    Hu,
    Fi,
    Be,
    Hr,
    Pt,
}

impl Lang {
    const ALL: [Self; 12] = [
        Self::En,
        Self::Uk,
        Self::Ru,
        Self::De,
        Self::Pl,
        Self::Sr,
        Self::Cs,
        Self::Hu,
        Self::Fi,
        Self::Be,
        Self::Hr,
        Self::Pt,
    ];

    /// `?lang=` or the form's `lang`, else the first of the browser's
    /// `Accept-Language` the site has (as the browser orders them), else
    /// English.
    fn pick(chosen: &str, accept: &str) -> Self {
        Self::of_code(chosen)
            .or_else(|| {
                accept
                    .split(',')
                    .filter_map(|tag| tag.split(';').next())
                    .find_map(|tag| Self::of_code(tag.trim().split('-').next().unwrap_or("")))
            })
            .unwrap_or(Self::En)
    }

    /// The language of a code, in any case. (`ua` is what the game's
    /// launcher calls Ukrainian in the addresses it opens.)
    fn of_code(code: &str) -> Option<Self> {
        let code = code.to_ascii_lowercase();
        if code == "ua" {
            return Some(Self::Uk);
        }
        Self::ALL.into_iter().find(|lang| lang.code() == code)
    }

    /// Its code: the page's `lang`, and `?lang=`.
    fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Uk => "uk",
            Self::Ru => "ru",
            Self::De => "de",
            Self::Pl => "pl",
            Self::Sr => "sr",
            Self::Cs => "cs",
            Self::Hu => "hu",
            Self::Fi => "fi",
            Self::Be => "be",
            Self::Hr => "hr",
            Self::Pt => "pt",
        }
    }

    /// Its name in itself, as the game's settings and launcher name it.
    fn native(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Uk => "Українська",
            Self::Ru => "Русский",
            Self::De => "Deutsch",
            Self::Pl => "Polski",
            Self::Sr => "Srpski",
            Self::Cs => "Čeština",
            Self::Hu => "Magyar",
            Self::Fi => "Suomi",
            Self::Be => "Беларуская",
            Self::Hr => "Hrvatski",
            Self::Pt => "Português",
        }
    }

    /// The game's language of it: whose names of maps, modes and items the
    /// page shows.
    fn game(self) -> Language {
        match self {
            Self::En => Language::English,
            Self::Uk => Language::Ukrainian,
            Self::Ru => Language::Russian,
            Self::De => Language::German,
            Self::Pl => Language::Polish,
            Self::Sr => Language::Serbian,
            Self::Cs => Language::Czech,
            Self::Hu => Language::Hungarian,
            Self::Fi => Language::Finnish,
            Self::Be => Language::Belarusian,
            Self::Hr => Language::Croatian,
            Self::Pt => Language::Portuguese,
        }
    }

    /// `english`, a text of the site's own, in this language: as its file
    /// has it (`words`), else as it is.
    fn t(self, english: &str) -> String {
        self.tc("", english)
    }

    /// The admin page's Bots section (`bots`), whose texts are not in the
    /// site's word files: Ukrainian in Ukrainian, else English.
    fn tr(self, en: &str, uk: &str) -> String {
        match self {
            Self::Uk => uk.to_owned(),
            _ => en.to_owned(),
        }
    }

    /// [`Self::t`] of a text with two meanings, by its context ("button":
    /// the button "Ban", not the noun).
    fn tc(self, context: &str, english: &str) -> String {
        words::text(self, context, english)
            .unwrap_or(english)
            .to_owned()
    }

    /// [`Self::t`] of a text with `{places}`, each filled with its value:
    /// a translation may order them as it reads best.
    fn tf(self, english: &str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
        words::filled(&self.t(english), values)
    }
}

/// What the home page counts.
#[derive(Clone, Copy)]
struct Stats {
    registered: usize,
    online: usize,
    /// The minutes to a planned maintenance.
    maintenance: Option<u32>,
    registrations_open: bool,
    /// The download holds the launcher: the page tells players to
    /// start that, and keeps the start script for those who want it.
    launcher: bool,
    /// The download's launcher brings the original game itself:
    /// the page tells players to unpack into an empty folder, and names
    /// the game's own archive only as the way out when that fails.
    installs_game: bool,
}

enum Form {
    Home(Stats),
    Admin(Box<AdminView>),
    /// `/admin`'s sign-in.
    AdminSignIn,
    /// A view of `/admin` (`admin_views`), made.
    AdminPage(String),
    /// "Not found".
    None26,
    /// `/exchange`: no gold, in the launcher's language
    /// ([`v026g::launcher_code`]).
    InTheGame26(&'static str),
}

/// Whose the forms are.
enum PageAuth {
    /// The server page (`/<SRP_ADMIN_PATH>`): the token, once it was right
    /// (the form keeps it, so each action needs it only once); empty before.
    Token(String),
    /// `/admin`: a signed-in admin's links (`admin_views::nav`) and the
    /// session's form token, which every form sends back.
    Session { nav: String, form_token: String },
}

impl Default for PageAuth {
    fn default() -> Self {
        Self::Token(String::new())
    }
}

/// The admin page as shown: before the token (all empty), or after it.
#[derive(Default)]
struct AdminView {
    auth: PageAuth,
    /// The tab to show.
    tab: String,
    /// The bans, as tables (after the token only).
    bans: String,
    /// The chat mutes in force, as a table (after the token only).
    mutes: String,
    /// What is planned, as a sentence (after the token only).
    maintenance: String,
    /// Whether new accounts are taken, for the form's buttons.
    registrations_open: bool,
    /// The operator's text that stands (after the token only).
    admin_text: Option<(String, String)>,
    /// The password tab: the account to confirm, or the user name typed.
    reset: password_reset::ResetView,
    /// The Money tab: the change previewed or made.
    money: moderation::MoneyView,
    /// The Take items tab: the listing, the take previewed or made.
    items: moderation::ItemsView,
    /// The 0.26g Bots tab: the bots' tuning, a reset waiting for its confirm.
    bots: bots::BotsView,
    /// The accounts the admin made that nobody signed in to yet (after the
    /// token only): id, user name, shown name, deadline.
    unclaimed: Vec<(u32, String, String, u64)>,
    /// The admins: id, user name.
    admins: Vec<(u32, String)>,
}

impl AdminView {
    /// Whether the forms are an admin's: the right token, or a session.
    fn signed(&self) -> bool {
        match &self.auth {
            PageAuth::Token(token) => !token.is_empty(),
            PageAuth::Session { .. } => true,
        }
    }
}

/// `/admin`'s answer: the response, and the header lines it adds (a
/// session's cookie and the way back to the page).
struct AdminAnswer {
    response: Response,
    head: String,
}

impl AdminAnswer {
    fn plain(response: Response) -> Self {
        Self {
            response,
            head: String::new(),
        }
    }

    /// Back to the page (`303`), the session cookie set or cleared.
    fn back(cookie: &str) -> Self {
        Self {
            response: Response {
                status: "303 See Other",
                content_type: ContentType::Html,
                body: String::new(),
            },
            head: format!("Location: {}\r\nSet-Cookie: {cookie}\r\n", admin_auth::PATH),
        }
    }
}

/// A tab of the forms: what a form asks to be done. `Kick` is `/admin`'s
/// Online button, not a tab of its own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Money,
    Ban,
    Unban,
    Bans,
    Maint,
    Signups,
    Password,
    Account,
    Item,
    Items,
    Text,
    Bots,
    Mute,
    Rename,
    New,
    Admins,
    Kick,
}

impl Tab {
    const ALL: [Self; 17] = [
        Self::Money, Self::Ban, Self::Unban, Self::Bans, Self::Maint, Self::Signups,
        Self::Password, Self::Account, Self::Item, Self::Items, Self::Text, Self::Bots,
        Self::Mute, Self::Rename, Self::New, Self::Admins, Self::Kick,
    ];

    /// Its name in the form (`tab`).
    fn name(self) -> &'static str {
        match self {
            Self::Money => "money",
            Self::Ban => "ban",
            Self::Unban => "unban",
            Self::Bans => "bans",
            Self::Maint => "maint",
            Self::Signups => "signups",
            Self::Password => "password",
            Self::Account => "account",
            Self::Item => "item",
            Self::Items => "items",
            Self::Text => "text",
            Self::Bots => "bots",
            Self::Mute => "mute",
            Self::Rename => "rename",
            Self::New => "new",
            Self::Admins => "admins",
            Self::Kick => "kick",
        }
    }
}

impl PageAuth {
    /// Whether this page has the tab: `/admin` neither gives nor takes
    /// money or items, nor changes an account's level, experience or
    /// reputation, nor sets the bots, nor makes accounts, nor plans a
    /// maintenance, nor makes or removes admins (the owner, 2026-12-07):
    /// those are the server page's alone.
    fn has(&self, tab: Tab) -> bool {
        match self {
            Self::Token(_) => true,
            Self::Session { .. } => !matches!(
                tab,
                Tab::Money
                    | Tab::Account
                    | Tab::Item
                    | Tab::Items
                    | Tab::Bots
                    | Tab::New
                    | Tab::Maint
                    | Tab::Admins
            ),
        }
    }

    /// The tab a request names, of those this page has: its first one when
    /// it names none, `None` for one the page does not have.
    fn tab(&self, request: &Request) -> Option<Tab> {
        let name = request.field("tab");
        let tab = match Tab::ALL.into_iter().find(|tab| tab.name() == name) {
            Some(tab) => tab,
            None => match self {
                Self::Token(_) => Tab::Money,
                Self::Session { .. } => Tab::Bans,
            },
        };
        self.has(tab).then_some(tab)
    }
}

/// Why the admin token was not taken.
enum TokenRefused {
    /// Too many wrong ones lately ([`MAX_TOKEN_FAILURES`]).
    Locked,
    Wrong,
}

/// Frees a download slot when the transfer ends, however it ends.
struct Slot<'a>(&'a AtomicU32);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Where the replays are handed out: `/replays/<token>` (the 0.26g page;
/// `docs/notes/replay_watch.md`).
const REPLAYS: &str = "/replays/";
/// Failed `/replays/` lookups an address may make in [`REPLAY_FAILURE_WINDOW`]
/// before it is answered `429` for [`REPLAY_BLOCK`]: a token cannot be
/// guessed (128 random bits), and cannot be scanned for either.
const REPLAY_FAILURES: u32 = 30;
const REPLAY_FAILURE_WINDOW: Duration = Duration::from_secs(60);
const REPLAY_BLOCK: Duration = Duration::from_secs(60);
/// Addresses whose failed lookups are counted, at most.
const REPLAY_FAILURE_ADDRESSES: usize = 4096;
/// Every `/replays/` request that does not get a file gets exactly this:
/// one answer, the same bytes, whatever was wrong with it.
const REPLAY_NOT_FOUND: &[u8] =
    b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
/// A live token whose one download at a time is under way: a token holds
/// one of the page's download slots at most, so an account
/// `TOKENS_PER_ACCOUNT` (3) of [`MAX_DOWNLOADS`] (5).
const REPLAY_BUSY: &[u8] = b"HTTP/1.0 503 Service Unavailable\r\nRetry-After: 10\r\n\
    Content-Length: 0\r\nConnection: close\r\n\r\n";

/// Whether a request is the replays' to answer: its path is `/replays` or
/// under `/replays/`. Every such request is answered by [`Web::replay`]
/// (a file or [`REPLAY_NOT_FOUND`]), never by a page.
fn replay_route(request: &Request) -> bool {
    request.path == "/replays" || request.path.starts_with(REPLAYS)
}

/// The token of a `GET` or `HEAD` whose target, exactly as sent (no query,
/// no fragment, no escape, nothing after it), is `/replays/<32 lower-case
/// hex digits>`. Nothing of it is ever a path: the token is looked up, and
/// the file named from its match id ([`replay_file`]).
fn replay_token<'a>(method: &str, target: &'a str) -> Option<&'a str> {
    if !matches!(method, "GET" | "HEAD") {
        return None;
    }
    let token = target.strip_prefix(REPLAYS)?;
    (token.len() == 32
        && token
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))
    .then_some(token)
}

/// The replay file of a match: `SRP_REPLAY_DIR/<id:08x>.sur`, its name made
/// from the match id alone (`Replays::sur_path`), and only when it is a
/// regular file (not a link, not a folder) whose real path is in the
/// replay folder.
fn replay_file(replays: &Replays, match_id: u32) -> Option<PathBuf> {
    let dir = std::fs::canonicalize(&replays.settings()?.replay_dir).ok()?;
    let path = replays.sur_path(match_id)?;
    if !std::fs::symlink_metadata(&path).ok()?.file_type().is_file() {
        return None;
    }
    let real = std::fs::canonicalize(&path).ok()?;
    (real.parent() == Some(dir.as_path())).then_some(real)
}

/// The log line of a replay handed out. The `Range` is the one value of
/// the request in it that is not checked first, and is shown escaped
/// (`{:?}`): a header line is split at `\r\n` alone, so a bare `\n` or any
/// other control character it carries cannot start a forged line. (The
/// method is `GET` or `HEAD`, the token 32 hex digits, the address parsed.)
fn replay_log_line(request: &Request, match_id: u32, token: &str) -> String {
    format!(
        "Replays: {} of match {match_id:#x} for {} (token {}…, range {:?})",
        request.method,
        request
            .client
            .map_or_else(|| "?".to_owned(), |ip| ip.to_string()),
        session::v026g::replays::token_tag(token),
        request.range
    )
}

/// Asks for a replay (`/api/history/replay`) an address may make in
/// [`REPLAY_ASK_WINDOW`]: the stats page asks again every two seconds while
/// one is being made.
const REPLAY_ASKS: u32 = 40;
const REPLAY_ASK_WINDOW: Duration = Duration::from_secs(60);
/// Addresses whose asks are remembered, at most.
const REPLAY_ASK_ADDRESSES: usize = 4096;

/// The asks for a replay of one address, since the first of the minute.
struct ReplayAsks {
    count: u32,
    since: Instant,
}

/// The failed `/replays/` lookups of one address.
struct ReplayFailures {
    count: u32,
    since: Instant,
    blocked_until: Option<Instant>,
}

/// The file to hand out at `/download`, if one is set and there.
fn available_download() -> Option<&'static PathBuf> {
    CONNECT
        .get()?
        .download_file
        .as_ref()
        .filter(|file| file.is_file())
}

/// A `Range` header against a file of `size` bytes: `Some(None)` when there is
/// none (the whole file), `Some(Some((first, last)))` for one range (inclusive),
/// `None` when it cannot be met. Only a single `bytes=` range is understood;
/// anything else gets the whole file.
fn parse_range(header: &str, size: u64) -> Option<Option<(u64, u64)>> {
    let Some(spec) = header.trim().strip_prefix("bytes=") else {
        return Some(None);
    };
    if spec.contains(',') {
        return Some(None);
    }
    let (first, last) = spec.split_once('-')?;
    if size == 0 {
        return None;
    }
    let (first, last) = if first.is_empty() {
        // The last N bytes.
        let count: u64 = last.trim().parse().ok().filter(|count| *count > 0)?;
        (size.saturating_sub(count), size - 1)
    } else {
        let first: u64 = first.trim().parse().ok()?;
        let last = if last.trim().is_empty() {
            size - 1
        } else {
            last.trim().parse::<u64>().ok()?.min(size - 1)
        };
        (first, last)
    };
    (first <= last && first < size).then_some(Some((first, last)))
}

struct Web {
    store: Arc<SessionStore>,
    token: Option<String>,
    /// `/<SRP_ADMIN_PATH>`; the admin page is off without it.
    admin_path: Option<String>,
    /// Who may see the admin page.
    admin_ips: Vec<Net>,
    /// Take the client's address from `X-Forwarded-For` (the last entry:
    /// the one a reverse proxy added), for a proxy in front.
    trust_proxy: bool,
    token_failures: Mutex<(u32, Option<Instant>)>,
    /// `/admin`'s sessions and failed sign-ins.
    admin: admin_auth::Gate,
    connections: AtomicU32,
    downloads: AtomicU32,
    /// Downloads of `/replays/` files now: slots of their own.
    replay_downloads: AtomicU32,
    /// Failed `/replays/` lookups by address ([`REPLAY_FAILURES`]).
    replay_failures: Mutex<HashMap<Option<IpAddr>, ReplayFailures>>,
    /// Asks for a replay by address ([`REPLAY_ASKS`]).
    replay_asks: Mutex<HashMap<Option<IpAddr>, ReplayAsks>>,
    /// The admin's moderation previews waiting for their confirm.
    plans: moderation::Plans,
    /// The 0.26g stack the page is of.
    game: Game,
}

/// Who may use the admin page, and how.
#[derive(Clone, Debug, Default)]
pub struct Admin {
    /// `SRP_ADMIN_TOKEN`; the admin page is off without it.
    pub token: Option<String>,
    /// `/<SRP_ADMIN_PATH>`; the admin page is off without it.
    pub path: Option<String>,
    /// `SRP_ADMIN_IPS`.
    pub ips: Vec<Net>,
    /// `SRP_WEB_TRUST_PROXY=on`.
    pub trust_proxy: bool,
}

/// The page, as the environment asks for it.
pub fn run_026g(store: Arc<SessionStore>, game: Game) -> io::Result<()> {
    game.bot_data.hash_ahead();
    let bind = std::env::var("SRP_WEB_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let port = std::env::var("SRP_WEB_PORT").unwrap_or_else(|_| "8088".into());
    let _ = CONNECT.set(Connect {
        download_url: env_text("SRP_DOWNLOAD_URL").filter(|url| url.starts_with("https://")),
        download_file: env_text("SRP_DOWNLOAD_FILE").map(PathBuf::from),
        sha256: env_text("SRP_DOWNLOAD_SHA256")
            .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())),
        other_url: env_text("SRP_OTHER_SERVER_URL").and_then(|url| other_url(&url)),
        game_url: env_text("SRP_GAME_URL").filter(|url| url.starts_with("https://")),
        test_server: env_text("SRP_TEST_SERVER")
            .is_some_and(|value| value.eq_ignore_ascii_case("on")),
    });
    let token = std::env::var("SRP_ADMIN_TOKEN")
        .ok()
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty());
    let admin_path = std::env::var("SRP_ADMIN_PATH")
        .ok()
        .map(|path| path.trim().trim_matches('/').to_owned())
        .filter(|path| !path.is_empty())
        .map(|path| format!("/{path}"));
    let admin_ips: Vec<Net> = match std::env::var("SRP_ADMIN_IPS") {
        Ok(list) => list.split(',').filter_map(Net::parse).collect(),
        Err(_) => ["127.0.0.1", "::1"]
            .into_iter()
            .filter_map(Net::parse)
            .collect(),
    };
    if let Some(file) = CONNECT
        .get()
        .and_then(|connect| connect.download_file.as_ref())
    {
        match std::fs::metadata(file) {
            Ok(meta) if meta.is_file() => {
                log::info!(
                    "Downloads: {} ({} bytes) at /download",
                    file.display(),
                    meta.len()
                );
            }
            _ => log::warn!(
                "SRP_DOWNLOAD_FILE {} is not a file; /download is off",
                file.display()
            ),
        }
    }
    let trust_proxy = std::env::var("SRP_WEB_TRUST_PROXY")
        .is_ok_and(|value| value.trim().eq_ignore_ascii_case("on"));
    let game = Game {
        game_night_token: env_text("SRP_GAME_NIGHT_TOKEN"),
        ..game
    };
    let listener = TcpListener::bind(format!("{bind}:{port}"))?;
    serve_on(
        &listener,
        store,
        Admin {
            token,
            path: admin_path,
            ips: admin_ips,
            trust_proxy,
        },
        game,
    )
}

/// Serve the page on `listener` until it fails. (What the home page tells
/// of the address and the download comes from the environment, through
/// [`run_026g`] only.)
pub fn serve_on(
    listener: &TcpListener,
    store: Arc<SessionStore>,
    admin: Admin,
    game: Game,
) -> io::Result<()> {
    let admin_state = match (&admin.token, &admin.path) {
        (Some(_), Some(_)) => format!("admin on for {} address(es)", admin.ips.len()),
        _ => "admin off: SRP_ADMIN_TOKEN and SRP_ADMIN_PATH are needed".to_owned(),
    };
    log::info!("Web server on {} ({admin_state})", listener.local_addr()?);
    let web = Arc::new(Web {
        store,
        token: admin.token,
        admin_path: admin.path,
        admin_ips: admin.ips,
        trust_proxy: admin.trust_proxy,
        token_failures: Mutex::new((0, None)),
        admin: admin_auth::Gate::default(),
        connections: AtomicU32::new(0),
        downloads: AtomicU32::new(0),
        replay_downloads: AtomicU32::new(0),
        replay_failures: Mutex::new(HashMap::new()),
        replay_asks: Mutex::new(HashMap::new()),
        plans: Default::default(),
        game,
    });
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if web.connections.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
            web.connections.fetch_sub(1, Ordering::AcqRel);
            continue;
        }
        let spawned = thread::Builder::new().name("web-connection".into()).spawn({
            let web = web.clone();
            move || {
                web.serve(stream);
                web.connections.fetch_sub(1, Ordering::AcqRel);
            }
        });
        if spawned.is_err() {
            web.connections.fetch_sub(1, Ordering::AcqRel);
        }
    }
    Ok(())
}

struct Request {
    method: String,
    /// The target before any `?`.
    path: String,
    /// The target exactly as sent (`/replays/` takes nothing else).
    target: String,
    lang: Lang,
    /// `X-Forwarded-For`, as sent.
    forwarded: String,
    /// `Range`, as sent.
    range: String,
    /// `Cookie`, as sent (`/admin`'s session).
    cookie: String,
    /// How the browser takes an answer (`Accept-Encoding`).
    encoding: encoding::Encoding,
    /// Who is asking: the connection's address (see `Web::trust_proxy`).
    client: Option<IpAddr>,
    form: Vec<(String, String)>,
}

impl Request {
    fn field(&self, name: &str) -> &str {
        self.form
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, value)| value.trim())
    }

    /// Every value of a field the form sends more than once (ticked
    /// boxes of one name), in order.
    fn fields<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.form
            .iter()
            .filter(move |(key, _)| key == name)
            .map(|(_, value)| value.trim())
    }
}

#[derive(Clone, Copy)]
enum ContentType {
    Html,
    Json,
    Text,
}

impl ContentType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Html => "text/html; charset=utf-8",
            Self::Json => "application/json",
            Self::Text => "text/plain; charset=utf-8",
        }
    }
}

struct Response {
    status: &'static str,
    content_type: ContentType,
    body: String,
}

/// The file at `path` (the target before any `?`) that the pages load, sent to be kept: the
/// calculator's, the Maps tab's, the wiki's, the stats' and the skills' files, the icons, and the
/// calculator's fonts, which every page uses.
fn static_file(path: &str) -> Option<(&'static str, &'static [u8])> {
    damage::file(path)
        .or_else(|| maps::file(path))
        .or_else(|| wiki::file(path))
        .or_else(|| history::file(path))
        .or_else(|| skills::file(path))
        .or_else(|| icons::file(path))
}

/// The address of the file at `path` ([`static_file`]) with its version (`?v=`, as the
/// pages name their files), if there is one.
fn versioned(path: &str) -> Option<String> {
    let (_, bytes) = static_file(path)?;
    let version: String = sha2::Sha256::digest(bytes)[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Some(format!("{path}?v={version}"))
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Web {
    fn serve(&self, mut stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        let peer = stream
            .peer_addr()
            .map(|address| address.to_string())
            .unwrap_or_default();
        let Some(mut request) = read_request(&mut stream) else {
            return;
        };
        let connection = stream.peer_addr().ok().map(|address| address.ip());
        request.client = if self.trust_proxy {
            request
                .forwarded
                .rsplit(',')
                .next()
                .and_then(|last| last.trim().parse().ok())
        } else {
            connection
        };
        if replay_route(&request) {
            self.replay(&mut stream, &request, Instant::now());
            return;
        }
        if range::route(&request) {
            self.range(&mut stream, &request, Instant::now());
            return;
        }
        if request.path == "/download"
            && matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some(file) = available_download()
        {
            self.download(&mut stream, &request, file);
            return;
        }
        if matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some((file, places)) = self.game.bot_data.file(&request.path)
        {
            self.send_file(&mut stream, &request, file, places, "application/octet-stream");
            return;
        }
        if request.path == torrent::PATH
            && matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some(found) = available_download().and_then(|file| torrent::in_zip(file))
        {
            torrent::send(
                &mut stream,
                request.method == "HEAD",
                &found,
                self.game.min_patch_revision,
            );
            return;
        }
        if request.path == torrent::BOOTSTRAP_PATH
            && matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some(script) = torrent::BOOTSTRAP
        {
            torrent::send_bootstrap(&mut stream, request.method == "HEAD", script);
            return;
        }
        if matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some((content_type, bytes)) = static_file(&request.path)
        {
            damage::send(
                &mut stream,
                request.method == "HEAD",
                content_type,
                encoding::file(bytes, content_type, request.encoding),
            );
            return;
        }
        // A page's address from before it was the wiki's: the page where it
        // is now, in the same language (the browser keeps a `#` itself).
        if matches!(request.method.as_str(), "GET" | "HEAD")
            && let Some(path) = wiki::moved(&request.path)
        {
            let head = format!(
                "HTTP/1.0 301 Moved Permanently\r\nLocation: {path}?lang={}\r\n\
                 Content-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                request.lang.code()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.flush();
            let _ = stream.shutdown(Shutdown::Write);
            return;
        }
        // `/admin` adds its own header lines (its session's cookie).
        let (response, admin_head) = if request.path == admin_auth::PATH {
            let answer = self.admin_page(&request);
            (answer.response, answer.head)
        } else {
            (self.route(&request, &peer), String::new())
        };
        let policy = if launcher::serves(&request.path) {
            launcher::policy()
        } else if request.path == damage::PATH {
            damage::POLICY
        } else if request.path == maps::PATH {
            maps::POLICY
        } else if request.path == history::PATH || request.path == history::SPEEDRUNS_PATH {
            history::POLICY
        } else if matches!(
            request.path.as_str(),
            wiki::PATH
                | wiki::WEAPONS
                | wiki::SIMULATORS
                | wiki::MODIFIERS
                | wiki::EQUIPMENT
                | faction_wars::PATH
                | supplies::PATH
                | cosmetics::CAMOUFLAGES
                | cosmetics::DECALS
                | artefacts::PATH
                | skills::PATH
                | quests::PATH
                | formulas::PATH
                | modes::PATH
        ) {
            damage::POLICY
        } else {
            POLICY
        };
        // Never the admin's pages compressed: what they hold (its tokens) and
        // what they repeat of a request must not share a compressed answer.
        let admin = request.path == admin_auth::PATH || self.is_admin_page(&request.path, &request);
        let sent = encoding::page(
            response.body.as_bytes(),
            response.content_type.as_str(),
            if request.method == "GET" && !admin {
                request.encoding
            } else {
                encoding::Encoding::Identity
            },
        );
        let head = format!(
            "HTTP/1.0 {}\r\nContent-Type: {}\r\n\
             Content-Length: {}\r\n{}Cache-Control: no-store\r\n\
             X-Frame-Options: DENY\r\nX-Content-Type-Options: nosniff\r\n\
             Referrer-Policy: no-referrer\r\n\
             Content-Security-Policy: {policy}\r\n{admin_head}Connection: close\r\n\r\n",
            response.status,
            response.content_type.as_str(),
            sent.body.len(),
            sent.head,
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&sent.body);
        let _ = stream.flush();
        let _ = stream.shutdown(Shutdown::Write);
    }

    /// Hands out the download file: whole, or from a `Range` (so a broken
    /// download resumes). At most [`MAX_DOWNLOADS`] at once.
    fn download(&self, stream: &mut TcpStream, request: &Request, file: &Path) {
        self.send_file(stream, request, file, (&self.downloads, MAX_DOWNLOADS), "application/zip");
    }

    /// `/replays/<token>`: the replay file of the token's match, as the
    /// download file is handed out (a `Range` resumes), in slots of its own;
    /// each `GET` takes one of the token's downloads, and a token has one
    /// download under way at a time ([`REPLAY_BUSY`] for another). Anything
    /// else, an unknown, expired or used-up token among it, is
    /// [`REPLAY_NOT_FOUND`] and counts against the address
    /// ([`REPLAY_FAILURES`]). A log line shows six hex digits of a token at
    /// the most ([`replay_log_line`]).
    fn replay(&self, stream: &mut TcpStream, request: &Request, now: Instant) {
        if self.replay_blocked(request.client, now) {
            let _ = stream.write_all(
                b"HTTP/1.0 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: 0\r\n\
                  Connection: close\r\n\r\n",
            );
            return;
        }
        let replays = self.game.replays.as_deref();
        let token = replay_token(&request.method, &request.target);
        let taken = match replays.zip(token) {
            Some((replays, token)) => replays
                .take_download(token, request.method == "GET", now)
                .map(|download| (replays, token, download)),
            None => Err(Refused::Unknown),
        };
        let (replays, token, download) = match taken {
            Ok(taken) => taken,
            // A live token whose download is under way: one at a time, so
            // that no account fills the slots. Not a failed lookup.
            Err(Refused::Busy) => {
                let _ = stream.write_all(REPLAY_BUSY);
                return;
            }
            Err(Refused::Unknown) => {
                self.replay_failed(request.client, now);
                let _ = stream.write_all(REPLAY_NOT_FOUND);
                return;
            }
        };
        let match_id = download.match_id;
        let Some(file) = replay_file(replays, match_id) else {
            log::warn!(
                "Replays: token {}… names match {match_id:#x}, whose replay is not there",
                session::v026g::replays::token_tag(token)
            );
            let _ = stream.write_all(REPLAY_NOT_FOUND);
            return;
        };
        log::info!("{}", replay_log_line(request, match_id, token));
        self.send_file(
            stream,
            request,
            &file,
            (&self.replay_downloads, MAX_DOWNLOADS),
            "application/octet-stream",
        );
        // The token's one download is over.
        drop(download);
    }

    /// One ask for a replay of an address: whether it is within
    /// [`REPLAY_ASKS`] of this minute.
    fn replay_ask_allowed(&self, client: Option<IpAddr>, now: Instant) -> bool {
        let mut all = locked(&self.replay_asks);
        if all.len() >= REPLAY_ASK_ADDRESSES && !all.contains_key(&client) {
            all.retain(|_, asks| now.saturating_duration_since(asks.since) < REPLAY_ASK_WINDOW);
            if all.len() >= REPLAY_ASK_ADDRESSES {
                return false;
            }
        }
        let asks = all.entry(client).or_insert(ReplayAsks { count: 0, since: now });
        if now.saturating_duration_since(asks.since) >= REPLAY_ASK_WINDOW {
            *asks = ReplayAsks { count: 0, since: now };
        }
        asks.count += 1;
        asks.count <= REPLAY_ASKS
    }

    /// Whether an address is waiting out its failed `/replays/` lookups.
    fn replay_blocked(&self, client: Option<IpAddr>, now: Instant) -> bool {
        locked(&self.replay_failures)
            .get(&client)
            .and_then(|failures| failures.blocked_until)
            .is_some_and(|until| now < until)
    }

    /// One failed `/replays/` lookup of an address: past [`REPLAY_FAILURES`]
    /// in a minute it is blocked for a minute.
    fn replay_failed(&self, client: Option<IpAddr>, now: Instant) {
        let mut all = locked(&self.replay_failures);
        if all.len() >= REPLAY_FAILURE_ADDRESSES && !all.contains_key(&client) {
            all.retain(|_, failures| {
                failures.blocked_until.is_some_and(|until| now < until)
                    || now.saturating_duration_since(failures.since) < REPLAY_FAILURE_WINDOW
            });
            if all.len() >= REPLAY_FAILURE_ADDRESSES {
                all.retain(|_, failures| failures.blocked_until.is_some_and(|until| now < until));
            }
        }
        let failures = all.entry(client).or_insert(ReplayFailures {
            count: 0,
            since: now,
            blocked_until: None,
        });
        if failures.blocked_until.is_some_and(|until| now >= until)
            || now.saturating_duration_since(failures.since) >= REPLAY_FAILURE_WINDOW
        {
            *failures = ReplayFailures {
                count: 0,
                since: now,
                blocked_until: None,
            };
        }
        failures.count += 1;
        if failures.count >= REPLAY_FAILURES && failures.blocked_until.is_none() {
            failures.blocked_until = Some(now + REPLAY_BLOCK);
            log::warn!(
                "Replays: {} failed {REPLAY_FAILURES} lookups in a minute; answered 429 for a \
                 minute",
                client.map_or_else(|| "?".to_owned(), |ip| ip.to_string())
            );
        }
    }

    /// A file, whole or from a `Range`, while fewer than `most` of `slots`
    /// are taken.
    fn send_file(
        &self,
        stream: &mut TcpStream,
        request: &Request,
        file: &Path,
        (slots, most): (&AtomicU32, u32),
        content_type: &str,
    ) {
        let reply = |stream: &mut TcpStream, status: &str, extra: &str| {
            let _ = stream.write_all(
                format!(
                    "HTTP/1.0 {status}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .as_bytes(),
            );
        };
        if slots.fetch_add(1, Ordering::AcqRel) >= most {
            slots.fetch_sub(1, Ordering::AcqRel);
            reply(stream, "503 Service Unavailable", "Retry-After: 60\r\n");
            return;
        }
        let _slot = Slot(slots);
        let Ok(mut open) = File::open(file) else {
            reply(stream, "404 Not Found", "");
            return;
        };
        // (A folder opens too, on some systems.)
        let Some(size) = open
            .metadata()
            .ok()
            .filter(|meta| meta.is_file())
            .map(|meta| meta.len())
        else {
            reply(stream, "404 Not Found", "");
            return;
        };
        let (first, last, partial) = match parse_range(&request.range, size) {
            Some(Some((first, last))) => (first, last, true),
            Some(None) => (0, size.saturating_sub(1), false),
            None => {
                reply(
                    stream,
                    "416 Range Not Satisfiable",
                    &format!("Content-Range: bytes */{size}\r\n"),
                );
                return;
            }
        };
        let length = if size == 0 { 0 } else { last - first + 1 };
        let name: String = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "._-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let range = if partial {
            format!("Content-Range: bytes {first}-{last}/{size}\r\n")
        } else {
            String::new()
        };
        let head = format!(
            "HTTP/1.0 {}\r\nContent-Type: {content_type}\r\n\
             Content-Disposition: attachment; filename=\"{name}\"\r\n\
             Accept-Ranges: bytes\r\n{range}Content-Length: {length}\r\n\
             X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            if partial {
                "206 Partial Content"
            } else {
                "200 OK"
            },
        );
        if stream.write_all(head.as_bytes()).is_err() || request.method == "HEAD" || length == 0 {
            return;
        }
        if open.seek(SeekFrom::Start(first)).is_err() {
            return;
        }
        let started = Instant::now();
        let mut sent = 0_u64;
        let mut buffer = vec![0_u8; 64 * 1024];
        while sent < length {
            let want = buffer.len().min((length - sent) as usize);
            let Ok(read) = open.read(&mut buffer[..want]) else {
                return;
            };
            if read == 0 || stream.write_all(&buffer[..read]).is_err() {
                return;
            }
            sent += read as u64;
            let elapsed = started.elapsed();
            if elapsed > DOWNLOAD_GRACE && sent < MIN_DOWNLOAD_RATE * elapsed.as_secs() {
                return;
            }
        }
        let _ = stream.flush();
    }

    fn route(&self, request: &Request, peer: &str) -> Response {
        let game = &self.game;
        if request.method == "GET" {
            match request.path.as_str() {
                "/api/stats" => return stats::response(&self.store, game),
                bot_data::LIST => return game.bot_data.list_response(),
                history::PATH => return stats_page(request.lang, &request.target),
                history::SPEEDRUNS_PATH => return speedruns_page(request.lang),
                history::REPLAY
                    if !self.replay_ask_allowed(request.client, Instant::now()) =>
                {
                    return history::too_many();
                }
                path if path.starts_with(history::PREFIX) => {
                    let query = request
                        .target
                        .split_once('?')
                        .map_or("", |(_, query)| query);
                    return history::response(
                        path,
                        query,
                        request.lang,
                        &self.store,
                        game,
                        unix_now(),
                    );
                }
                "/patches" => {
                    let query = request
                        .target
                        .split_once('?')
                        .map_or("", |(_, query)| query);
                    if let Some(response) = patches::response(&game.downloads, query) {
                        return response;
                    }
                }
                "/patch-sizes" => return patches::sizes_response(&game.downloads),
                "/game" => {
                    if let Some(response) = patches::game_response(&game.downloads) {
                        return response;
                    }
                }
                "/api/client-files" => {
                    return launcher::client_files(game.min_patch_revision);
                }
                damage::PATH => return damage_page(request.lang),
                maps::PATH => return maps_page(request.lang),
                path @ (wiki::PATH
                | wiki::WEAPONS
                | wiki::SIMULATORS
                | wiki::MODIFIERS
                | wiki::EQUIPMENT
                | faction_wars::PATH
                | supplies::PATH
                | cosmetics::CAMOUFLAGES
                | cosmetics::DECALS
                | artefacts::PATH
                | skills::PATH
                | quests::PATH
                | formulas::PATH
                | modes::PATH) => {
                    return wiki_page(path, &request.target, request.lang, game, &self.store);
                }
                path if path.starts_with(launcher::FRESH) => {
                    return launcher::fresh(
                        launcher::language(path, request.lang),
                        &self.store,
                        game,
                    );
                }
                path if launcher::serves(path) => {
                    return launcher::page(
                        launcher::language(path, request.lang),
                        &self.store,
                        game,
                    );
                }
                _ => {}
            }
        }
        self.route_026g(request, peer)
    }

    /// Whether `path` is the admin page and `request` may see it.
    fn is_admin_page(&self, path: &str, request: &Request) -> bool {
        self.token.is_some()
            && self.admin_path.as_deref() == Some(path)
            && request
                .client
                .is_some_and(|ip| self.admin_ips.iter().any(|net| net.contains(ip)))
    }

    /// The server page (`/<SRP_ADMIN_PATH>`): the token, then a form's
    /// action. Its admin log lines say it was the server page.
    fn admin(&self, request: &Request, peer: &str) -> Response {
        // A script's reset (curl from the owner's server): a line of text
        // back, not the page.
        if request.field("tab") == password_reset::DIRECT_TAB {
            return self.admin_reset_direct(request, peer);
        }
        let lang = request.lang;
        let refused = |message: String| {
            let view = AdminView {
                tab: Tab::Money.name().to_owned(),
                ..AdminView::default()
            };
            page(lang, Form::Admin(Box::new(view)), &message)
        };
        match self.check_token(request, peer) {
            Ok(()) => {}
            Err(TokenRefused::Locked) => {
                return refused(lang.t("Too many wrong tokens; wait a minute."));
            }
            Err(TokenRefused::Wrong) => {
                return refused(lang.t("Wrong token."));
            }
        }
        let auth = PageAuth::Token(request.field("token").to_owned());
        self.admin_act(request, &format!("on the server page from {peer}"), auth)
    }

    /// `/admin`: the sign-in and sign-out, then for a signed-in admin (a
    /// session and, for a form, its token; or a script's name and password)
    /// a view or a form's action. Nothing is looked up or changed for
    /// anyone else. Its admin log lines name the admin's account.
    fn admin_page(&self, request: &Request) -> AdminAnswer {
        let gate = &self.admin;
        let lang = request.lang;
        let now = Instant::now();
        let client = request
            .client
            .map_or_else(|| "?".to_owned(), |ip| ip.to_string());
        let post = request.method == "POST";
        let name = request.field("admin_name");
        let password = request.field("admin_password");
        let refused = |refused: admin_auth::Refused| {
            let (status, text) = match refused {
                admin_auth::Refused::NotSignedIn if !post => ("200 OK", ""),
                admin_auth::Refused::NotSignedIn => ("403 Forbidden", "Sign in first."),
                admin_auth::Refused::Wrong => ("403 Forbidden", "Wrong name or password."),
                admin_auth::Refused::Locked => (
                    "429 Too Many Requests",
                    "Too many failed sign-ins; wait a quarter of an hour.",
                ),
            };
            let mut response = page(lang, Form::AdminSignIn, text);
            response.status = status;
            AdminAnswer::plain(response)
        };
        if post && request.field("do") == "sign_in" {
            return match gate.sign_in(&self.store, name, password, request.client, now) {
                Ok((admin, cookie)) => {
                    log::warn!(target: "admin", "Admin {} (#{}) signed in from {client}", admin.login, admin.account_id);
                    AdminAnswer::back(&cookie)
                }
                Err(why) => {
                    log::warn!("Admin sign-in from {client} refused");
                    refused(why)
                }
            };
        }
        let admin = if post && !name.is_empty() {
            gate.script(&self.store, name, password, request.client, now)
        } else {
            match gate.session(&self.store, &request.cookie, now) {
                Some(admin)
                    if !post || same(request.field("form_token").as_bytes(), admin.form_token.as_bytes()) =>
                {
                    Ok(admin)
                }
                _ => Err(admin_auth::Refused::NotSignedIn),
            }
        };
        let admin = match admin {
            Ok(admin) => admin,
            Err(why) => return refused(why),
        };
        if post && request.field("do") == "sign_out" {
            log::warn!(target: "admin", "Admin {} (#{}) signed out from {client}", admin.login, admin.account_id);
            return AdminAnswer::back(&gate.sign_out(&request.cookie));
        }
        let auth = PageAuth::Session {
            nav: admin_views::nav(&admin, admin_views::View::Moderation),
            form_token: admin.form_token.clone(),
        };
        if !post {
            if let Some(body) = self.admin_view_page(request, &admin) {
                return AdminAnswer::plain(page(lang, Form::AdminPage(body), ""));
            }
            let view = self.admin_view(auth.tab(request).unwrap_or(Tab::Bans), lang, auth);
            return AdminAnswer::plain(page(lang, Form::Admin(Box::new(view)), ""));
        }
        let who = format!("{} (#{}) from {client}", admin.login, admin.account_id);
        AdminAnswer::plain(self.admin_act(request, &who, auth))
    }

    /// A form of either admin page, done: the page back on the form's tab
    /// with what was done. `who` names the admin in the admin log.
    fn admin_act(&self, request: &Request, who: &str, auth: PageAuth) -> Response {
        // The tab the form was on says what to do: Enter in any field
        // submits the form, whichever button that presses.
        let Some(tab) = auth.tab(request) else {
            let view = self.admin_view(Tab::Bans, request.lang, auth);
            return page(request.lang, Form::Admin(Box::new(view)), "This page has no such form.");
        };
        let mut reset = password_reset::ResetView::default();
        let mut money = moderation::MoneyView::default();
        let mut items = moderation::ItemsView::default();
        let mut bots = bots::BotsView::default();
        // Sign-ups open or close from the Bans tab too.
        let mut message = self.admin_signups(request, who);
        message += &match tab {
            Tab::Password => {
                let (message, view) = self.admin_reset_password(request, who);
                reset = view;
                message
            }
            Tab::Items => {
                let (message, view) = self.admin_take_items(request, who);
                items = view;
                message
            }
            Tab::Ban => self.admin_ban(request, who),
            Tab::Unban => self.admin_unban(request, who),
            Tab::Bans | Tab::Signups => String::new(),
            Tab::Maint => self.admin_maintenance(request, who),
            Tab::Account => self.admin_account_026g(request, who),
            Tab::Item => self.admin_item_026g(request, who),
            Tab::Text => self.admin_text_026g(request, who),
            Tab::Bots => {
                let (message, view) = self.admin_bots(request, who);
                bots = view;
                message
            }
            Tab::Mute => self.admin_chat_mute(request, who),
            Tab::Rename => self.admin_rename(request, who),
            Tab::New => self.admin_new_account(request, who),
            Tab::Admins => self.admin_roles(request, who),
            Tab::Kick => self.admin_kick(request, who),
            Tab::Money => {
                let (message, view) = self.admin_moderate_money(request, who);
                money = view;
                message
            }
        };
        let view = AdminView {
            reset,
            money,
            items,
            bots,
            ..self.admin_view(tab, request.lang, auth)
        };
        page(request.lang, Form::Admin(Box::new(view)), &message)
    }

    /// The forms as they stand, on `tab` (the Online button's on Bans).
    fn admin_view(&self, tab: Tab, lang: Lang, auth: PageAuth) -> AdminView {
        let links = matches!(auth, PageAuth::Session { .. });
        AdminView {
            auth,
            tab: match tab {
                Tab::Kick => Tab::Bans,
                tab => tab,
            }
            .name()
            .to_owned(),
            bans: bans_table(lang, &self.store, links),
            mutes: self.mutes_table(lang, links),
            maintenance: maintenance_line(lang, &self.store),
            registrations_open: self.store.registrations_open(),
            admin_text: self.game.lobby.admin_text(),
            unclaimed: self.store.unclaimed_accounts(),
            admins: self.store.admins(),
            ..AdminView::default()
        }
    }

    /// The admin token of `request`, checked: a wrong one counts towards
    /// the lockout, a right one clears it.
    fn check_token(&self, request: &Request, peer: &str) -> Result<(), TokenRefused> {
        if self.token_locked() {
            return Err(TokenRefused::Locked);
        }
        let given = request.field("token");
        let right = self.token.as_deref().unwrap_or_default();
        if right.is_empty() || !same(given.as_bytes(), right.as_bytes()) {
            self.token_failed();
            log::warn!("Admin with a wrong token from {peer}");
            return Err(TokenRefused::Wrong);
        }
        *locked(&self.token_failures) = (0, None);
        Ok(())
    }

    /// Open or close registration of new accounts.
    fn admin_signups(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let open = match request.field("signups") {
            "open" => true,
            "closed" => false,
            _ => return String::new(),
        };
        self.store.set_registrations_open(open);
        log::warn!(target: "admin",
            "Admin {peer}: registration of new accounts {}",
            if open { "opened" } else { "closed" }
        );
        if open {
            lang.t("New accounts are taken again.")
        } else {
            lang.t("New accounts are refused; existing players sign in as before.")
        }
    }

    /// Plan the maintenance `minutes` from now, or cancel it. The clients
    /// are told within a few seconds: from an hour before they show the
    /// minutes left, 30 minutes before they lock Play, and at the time they
    /// quit.
    fn admin_maintenance(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        if !request.field("cancel").is_empty() {
            let was = self.store.maintenance_at().is_some();
            self.store.set_maintenance(None);
            if was {
                log::warn!(target: "admin","Admin {peer}: cancelled the maintenance");
            }
            return if was {
                lang.t("Maintenance cancelled.")
            } else {
                lang.t("No maintenance was planned.")
            };
        }
        let minutes = request.field("minutes").trim();
        let Some(minutes) = minutes
            .parse::<u64>()
            .ok()
            .filter(|minutes| (1..=MAX_MAINTENANCE_MINUTES).contains(minutes))
        else {
            return lang.tf("Minutes: a whole number from 1 to {MAX_MAINTENANCE_MINUTES}.", &[("MAX_MAINTENANCE_MINUTES", &MAX_MAINTENANCE_MINUTES)]);
        };
        let at = unix_now() + minutes * 60;
        self.store.set_maintenance(Some(at));
        log::warn!(target: "admin","Admin {peer}: maintenance planned in {minutes} min");
        lang.tf("Maintenance starts in {minutes} min, at {0} UTC.", &[("minutes", &minutes), ("0", &clock_utc(at))])
    }

    /// Ban an account (and, if asked, the address it last signed in from),
    /// or an address or range.
    fn admin_ban(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let target = request.field("ban_user").trim();
        let hours = request.field("hours").trim();
        let Ok(until) = ban_until(hours, unix_now()) else {
            return BadHours::text(lang);
        };
        let reason: String = request.field("reason").trim().chars().take(200).collect();
        // What the player's game shows: one of the reasons it has.
        // By its id (the form's) or its key's name (`release/moderate`).
        let chosen = match request.field("told") {
            "" => Some(BanReason::Administration),
            text => BanReason::ALL.into_iter().find(|reason| {
                reason.id().to_string() == text
                    || reason.key().to_str().ok().and_then(|key| key.strip_prefix("st_srp_ban_reason_")) == Some(text)
            }),
        };
        let Some(chosen) = chosen else {
            return "No such reason for the player.".to_owned();
        };
        let told = format!(" The player sees: \"You are banned. {}\"", ban_text(chosen));
        let ban = Ban { until, reason, told: Some(chosen) };
        let how_long = match until {
            Some(_) => lang.tf("for {hours} h", &[("hours", &hours)]),
            None => lang.t("for good"),
        };
        if let Some(net) = Net::parse(target) {
            let kicked = self.store.ban_net(net, ban.clone());
            log::warn!(target: "admin",
                "Admin {peer}: banned address {net} {how_long} ({:?}); \
                 {kicked} session(s) ended",
                ban.reason
            );
            return lang.tf("Address {net} banned {how_long}; {kicked} session(s) ended.", &[("net", &net), ("how_long", &how_long), ("kicked", &kicked)]) + &told;
        }
        let account = match self.resolve_account(target) {
            Ok(account) => account,
            Err(unresolved) => return unresolved.to_string(),
        };
        let account_id = account.id;
        let kicked = self.store.ban_account(account_id, ban.clone());
        log::warn!(target: "admin",
            "Admin {peer}: banned account {:?} ({account_id}) {how_long} ({:?}); \
             {kicked} session(s) ended",
            account.login,
            ban.reason
        );
        let mut message = lang.tf("{target} banned {how_long}; {kicked} session(s) ended.", &[("target", &account), ("how_long", &how_long), ("kicked", &kicked)]);
        if request.field("with_ip") == "on" {
            let last_ip = self
                .store
                .account(account_id)
                .and_then(|account| account.locked().last_ip);
            match last_ip {
                Some(ip) => {
                    let net = Net::single(ip);
                    let more = self.store.ban_net(net, ban);
                    log::warn!(target: "admin",
                        "Admin {peer}: banned address {net} too; {more} more session(s) ended"
                    );
                    message += &lang.tf(" Its address {net} too ({more} more session(s) ended).", &[("net", &net), ("more", &more)]);
                }
                None => {
                    message += &lang.t(" Its address is not known, so no address was banned.");
                }
            }
        }
        message + &told
    }

    fn admin_unban(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let target = request.field("unban_user").trim();
        if let Some(net) = Net::parse(target) {
            return if self.store.unban_net(net) {
                log::warn!(target: "admin","Admin {peer}: lifted the ban of address {net}");
                lang.tf("Address {net} unbanned.", &[("net", &net)])
            } else {
                lang.tf("{net} was not banned (a range is lifted as it was banned).", &[("net", &net)])
            };
        }
        let account = match self.resolve_account(target) {
            Ok(account) => account,
            Err(unresolved) => return unresolved.to_string(),
        };
        let account_id = account.id;
        let mut message = if self.store.unban_account(account_id) {
            log::warn!(target: "admin","Admin {peer}: lifted the ban of account {:?} ({account_id})", account.login);
            lang.tf("{target} unbanned.", &[("target", &account)])
        } else {
            lang.tf("{target} was not banned.", &[("target", &account)])
        };
        if request.field("unban_ip") == "on"
            && let Some(ip) = self
                .store
                .account(account_id)
                .and_then(|account| account.locked().last_ip)
            && self.store.unban_net(Net::single(ip))
        {
            log::warn!(target: "admin","Admin {peer}: lifted the ban of address {ip}");
            message += &lang.tf(" Its address {ip} too.", &[("ip", &ip)]);
        }
        message
    }

    fn token_locked(&self) -> bool {
        let mut failures = locked(&self.token_failures);
        match failures.1 {
            Some(last) if last.elapsed() >= TOKEN_LOCKOUT => {
                *failures = (0, None);
                false
            }
            _ => failures.0 >= MAX_TOKEN_FAILURES,
        }
    }

    fn token_failed(&self) {
        let mut failures = locked(&self.token_failures);
        failures.0 += 1;
        failures.1 = Some(Instant::now());
    }

    /// The account a form names, every form of both admin pages alike:
    /// `#178` is the account of that id; `178`, a user name or a name
    /// players see (the site's or the 0.26g character's, in any case) is
    /// every account it can mean. One of them is the account; several are
    /// refused, each listed, never one guessed.
    pub(crate) fn resolve_account(&self, text: &str) -> Result<Named, Unresolved> {
        let text = text.trim();
        // An id no account has is dropped with the rest below.
        let by_id = |id: &str| id.parse::<u32>().ok();
        let mut ids: Vec<u32> = match text.strip_prefix('#') {
            Some(id) => by_id(id).into_iter().collect(),
            None if text.is_empty() => Vec::new(),
            None => {
                let mut ids: Vec<u32> = by_id(text).into_iter().collect();
                let key = text.to_lowercase();
                let characters = self.game.accounts.ranking(session::v026g::quests::now()).into_iter();
                let named = self
                    .store
                    .accounts_named(text)
                    .into_iter()
                    .chain(characters.filter(|row| row.name.to_lowercase() == key).map(|row| row.account_id));
                for id in named {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids
            }
        };
        ids.sort_unstable();
        let mut found: Vec<Named> = ids.into_iter().filter_map(|id| self.named(id)).collect();
        match found.len() {
            0 => Err(Unresolved::NoMatch),
            1 => Ok(found.remove(0)),
            _ => Err(Unresolved::Several(found)),
        }
    }

    /// The account of `id` as the page shows it, if there is one.
    pub(crate) fn named(&self, id: u32) -> Option<Named> {
        let site = self.store.account(id).map(|account| {
            let account = account.locked();
            (account.login.clone(), account.name().to_owned())
        });
        let character = self.game.accounts.get(id).map(|account| account.locked().name.clone());
        if site.is_none() && character.is_none() {
            return None;
        }
        let (login, site_name) = site.unwrap_or_default();
        let name = [character.unwrap_or_default(), site_name, login.clone()]
            .into_iter()
            .find(|name| !name.is_empty())
            .unwrap_or_default();
        Some(Named { id, login, name })
    }
}

/// The label of each admin form's account field ([`Web::resolve_account`]).
const ACCOUNT_FIELD: &str = "Account: #id, user name or name";

/// An account a form named ([`Web::resolve_account`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) id: u32,
    /// The user name it signs in with.
    pub(crate) login: String,
    /// The name players see: the 0.26g character's, else the site's.
    pub(crate) name: String,
}

/// `#178 Fasojib`.
impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{} {}", self.id, self.name)
    }
}

/// Why a form's account was not taken.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unresolved {
    /// No account has that id or name.
    NoMatch,
    /// Several have: each of them.
    Several(Vec<Named>),
}

impl std::fmt::Display for Unresolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoMatch => f.write_str("No account has that id, user name or name."),
            Self::Several(found) => {
                f.write_str("Several accounts match, nothing was done:")?;
                for (at, named) in found.iter().enumerate() {
                    let sep = if at == 0 { " " } else { ", " };
                    write!(f, "{sep}{named}")?;
                    if !named.login.is_empty() && named.login != named.name {
                        write!(f, " ({})", named.login)?;
                    }
                }
                f.write_str(". Type the #id of the one meant.")
            }
        }
    }
}

/// A signed whole number, or nothing for 0.
fn delta(text: &str) -> Option<i64> {
    if text.is_empty() {
        return Some(0);
    }
    text.parse::<i64>()
        .ok()
        .filter(|number| number.abs() <= 1_000_000_000)
}

/// `balance` changed by `change`, not below 0.
fn apply(balance: u32, change: i64) -> u32 {
    u32::try_from((i64::from(balance) + change).max(0)).unwrap_or(u32::MAX)
}

/// Equal, in time that does not tell where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    let mut difference = a.len() ^ b.len();
    for (x, y) in a.iter().zip(b) {
        difference |= usize::from(x ^ y);
    }
    difference == 0
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 1024];
    let head_end = loop {
        if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break at + 4;
        }
        if data.len() > MAX_REQUEST {
            return None;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => data.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_owned();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let path = path.to_owned();
    let accept = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("accept-language"))
        .map_or("", |(_, value)| value.trim())
        .to_owned();
    let forwarded = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("x-forwarded-for"))
        .map_or("", |(_, value)| value.trim())
        .to_owned();
    let range = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("range"))
        .map_or("", |(_, value)| value.trim())
        .to_owned();
    let cookie = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("cookie"))
        .map_or("", |(_, value)| value.trim())
        .to_owned();
    let encoding = encoding::Encoding::accepted(
        head.split("\r\n")
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("accept-encoding"))
            .map_or("", |(_, value)| value.trim()),
    );
    let length: usize = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0);
    if length > MAX_REQUEST {
        return None;
    }
    while data.len() < head_end + length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => data.extend_from_slice(&chunk[..n]),
        }
    }
    let body = String::from_utf8_lossy(&data[head_end..head_end + length]).into_owned();
    let pairs = |text: &str| -> Vec<(String, String)> {
        text.split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (decode(key), decode(value)))
            .collect()
    };
    let form = pairs(&body);
    let chosen = form
        .iter()
        .chain(pairs(query).iter())
        .find(|(key, _)| key == "lang")
        .map_or("", |(_, value)| value.as_str())
        .to_owned();
    Some(Request {
        method,
        path,
        target: target.to_owned(),
        lang: Lang::pick(&chosen, &accept),
        forwarded,
        range,
        cookie,
        encoding,
        client: None,
        form,
    })
}

/// `application/x-www-form-urlencoded` text.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' => {
                let byte = text
                    .get(at + 1..at + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok());
                match byte {
                    Some(byte) => {
                        out.push(byte);
                        at += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `SRP_OTHER_SERVER_URL` as the pages use it: a plain `https://` address
/// without a query, or nothing.
fn other_url(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let host = url.strip_prefix("https://")?;
    let plain = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~/:".contains(&b));
    plain.then(|| url.to_owned())
}

/// The header's link to the server for the other game version (`version`),
/// in the page's language; empty without `SRP_OTHER_SERVER_URL`.
fn other_server_link(lang: Lang, version: &str, url: Option<&str>) -> String {
    url.map_or_else(String::new, |url| {
        format!(
            " <a href=\"{}/?lang={}\">Survarium {version}</a>",
            escape(url),
            lang.code()
        )
    })
}

/// The page's title: a test server says so (`SRP_TEST_SERVER`).
fn page_title(lang: Lang, version: &str, test: bool) -> String {
    if test {
        lang.tf("Skhid · Survarium {version} TEST server", &[("version", &version)])
    } else {
        lang.tf("Skhid · Survarium {version} community server", &[("version", &version)])
    }
}

/// What a test server puts at the top of every page: what it is, and where
/// the players' server is (`SRP_OTHER_SERVER_URL`, when set).
fn test_server_notice(lang: Lang, players_url: Option<&str>) -> String {
    let players = players_url.map_or_else(String::new, |url| {
        format!(
            " {} <a href=\"{}/?lang={}\">{}</a>.",
            lang.t("The players' server:"),
            escape(url),
            lang.code(),
            escape(url.trim_start_matches("https://")),
        )
    });
    format!(
        "<p class=\"note test\"><b>{}</b> {}{players}</p>",
        lang.t("Test server."),
        lang.t("Changes are tried here before they reach the players: it can restart at any moment, and accounts and progress here can be reset."),
    )
}

fn page(lang: Lang, form: Form, message: &str) -> Response {
    let connect = CONNECT.get();
    let test = connect.is_some_and(|connect| connect.test_server);
    let other_url = connect.and_then(|connect| connect.other_url.as_deref());
    page_as(lang, form, message, test, other_url)
}

/// The calculator: its page under the site's header.
fn damage_page(lang: Lang) -> Response {
    damage::page(
        lang,
        &tool_header(lang, &lang.t("Damage calculator")),
    )
}

/// The maps: their page under the site's header.
fn maps_page(lang: Lang) -> Response {
    maps::page(lang, &tool_header(lang, &lang.t("Maps")))
}

/// The stats: their page under the site's header, a tab of its own, for the request's `target`.
fn stats_page(lang: Lang, target: &str) -> Response {
    let connect = CONNECT.get();
    let test = connect.is_some_and(|connect| connect.test_server);
    let other_url = connect.and_then(|connect| connect.other_url.as_deref());
    let (header, notice) = site_header(lang, test, other_url, history::PATH);
    let query = target.split_once('?').map_or("", |(_, query)| query);
    history::page(lang, &format!("{header}{notice}"), query)
}

/// The Speedruns page under the site's header, a tab of its own.
fn speedruns_page(lang: Lang) -> Response {
    let connect = CONNECT.get();
    let test = connect.is_some_and(|connect| connect.test_server);
    let other_url = connect.and_then(|connect| connect.other_url.as_deref());
    let (header, notice) = site_header(lang, test, other_url, history::SPEEDRUNS_PATH);
    history::speedruns_page(lang, &format!("{header}{notice}"))
}

fn wiki_page(path: &str, target: &str, lang: Lang, game: &Game, store: &SessionStore) -> Response {
    let connect = CONNECT.get();
    let test = connect.is_some_and(|connect| connect.test_server);
    let other_url = connect.and_then(|connect| connect.other_url.as_deref());
    let (header, notice) = site_header(lang, test, other_url, wiki::PATH);
    if path == formulas::PATH {
        // The team card's players: those the stats pages show (no banned account).
        let players: Vec<formulas::Shown> = game
            .accounts
            .level_stats()
            .into_iter()
            .filter(|(id, _, _)| store.account_ban(*id).is_none())
            .map(|(id, name, stats)| formulas::Shown { id, name, stats })
            .collect();
        return wiki::framed(
            lang,
            &lang.t("Formulas"),
            &lang.t("Skhid wiki"),
            &format!("{header}{notice}"),
            &formulas::body(lang, &players),
        );
    }
    if path == modes::PATH {
        return wiki::framed(
            lang,
            &lang.t("Modes"),
            &lang.t("Skhid wiki"),
            &format!("{header}{notice}"),
            &modes::body(lang, &game.pools),
        );
    }
    if path == wiki::WEAPONS {
        return wiki::framed(
            lang,
            &lang.t("Weapons"),
            &lang.t("Skhid wiki"),
            &format!("{header}{notice}"),
            &wiki::weapons(lang, &game.accounts.wearers()),
        );
    }
    if path == wiki::EQUIPMENT {
        return wiki::framed(
            lang,
            &lang.t("Equipment"),
            &lang.t("Skhid wiki"),
            &format!("{header}{notice}"),
            &equipment::body(lang, &game.accounts.wearers()),
        );
    }
    if path == supplies::PATH {
        return wiki::framed(
            lang,
            &lang.t("Supplies"),
            &lang.t("Skhid wiki"),
            &format!("{header}{notice}"),
            &supplies::body(lang, &game.accounts.wearers()),
        );
    }
    let query = target.split_once('?').map_or("", |(_, query)| query);
    let now = if path == skills::PATH {
        skills::Now {
            per_match: game.results.per_match(),
            takers: game.accounts.skill_takers(),
        }
    } else {
        skills::Now::default()
    };
    wiki::page(path, query, lang, &format!("{header}{notice}"), &now)
}

/// The site's header over a wiki page of its own look (the calculator's, the
/// maps'), and the way back to the wiki; `name` the page shown.
fn tool_header(lang: Lang, name: &str) -> String {
    let connect = CONNECT.get();
    let test = connect.is_some_and(|connect| connect.test_server);
    let other_url = connect.and_then(|connect| connect.other_url.as_deref());
    let (header, test_notice) = site_header(lang, test, other_url, wiki::PATH);
    format!(
        "<div class=site><style>{}</style>{header}{test_notice}\
         <p class=breadcrumb><a href=\"{}?lang={}\">{}</a> / {}</p></div>",
        damage::HEADER_STYLE,
        wiki::PATH,
        lang.code(),
        lang.t("Wiki"),
        escape(name),
    )
}

/// Every page's header, and what a test server says under it. `current`:
/// the path of the tab shown, if one is.
fn site_header(
    lang: Lang,
    test: bool,
    other_url: Option<&str>,
    current: &str,
) -> (String, String) {
    let code = lang.code();
    // The languages: the one shown, and under it the others, each the same
    // address in it. No script: a page's own may keep the rest of the address
    // (`.lang a`).
    let others: String = Lang::ALL
        .into_iter()
        .filter(|other| *other != lang)
        .map(|other| {
            format!(
                "<a href=\"?lang={0}\" lang={0} hreflang={0}>{1}</a>",
                other.code(),
                other.native()
            )
        })
        .collect();
    let languages = format!(
        "<details class=lang><summary>{}</summary><div>{others}</div></details>",
        lang.native()
    );
    // A test server names the other server in its notice, as the players'.
    let (other_link, badge, test_notice) = if test {
        (
            String::new(),
            format!(" <span class=badge>{}</span>", lang.t("TEST")),
            test_server_notice(lang, other_url),
        )
    } else {
        (
            other_server_link(lang, "0.21d", other_url),
            String::new(),
            String::new(),
        )
    };
    // The wiki (the calculator and the maps are in it), the stats and the speedruns.
    let tab = |path: &str, name: &str| {
        format!(
            "<a href=\"{path}?lang={code}\"{}>{name}</a>",
            if current == path {
                " aria-current=page"
            } else {
                ""
            },
        )
    };
    let home_link = tab("/", &lang.t("Home"));
    let wiki_link = tab(wiki::PATH, &lang.t("Wiki"))
        + &tab(history::PATH, &lang.t("Stats"))
        + &tab(history::SPEEDRUNS_PATH, &lang.t("Speedruns"));
    // The name and the tabs, no line about the site: the page and its footer say it.
    let header = format!(
        "<header><a class=brand href=\"/?lang={code}\">СХІД</a>{badge}\
         <nav>{home_link}{wiki_link}{other_link}</nav> {languages}</header>"
    );
    (header, test_notice)
}

/// `page` with what the settings say given to it.
fn page_as(lang: Lang, form: Form, message: &str, test: bool, other_url: Option<&str>) -> Response {
    let notice = if message.is_empty() {
        String::new()
    } else {
        format!("<p class=note>{}</p>", escape(message))
    };
    let code = lang.code();
    let current = if matches!(form, Form::Home(_)) {
        "/"
    } else {
        ""
    };
    let (header, test_notice) = site_header(lang, test, other_url, current);
    let body = match form {
        Form::InTheGame26(code) => v026g::no_gold(code),
        Form::Admin(view) => admin_form(lang, &view),
        Form::AdminSignIn => admin_views::sign_in(),
        Form::AdminPage(body) => body,
        Form::Home(stats) => home(lang, stats),
        Form::None26 => String::new(),
    };
    let disclaimer = lang.t("Community server, unofficial. Not affiliated with or endorsed by Vostok Games. Survarium is a trademark of its owners.");
    Response {
        status: "200 OK",
        content_type: ContentType::Html,
        body: format!(
            "<!doctype html><html lang={code}><meta charset=utf-8>\
             <meta name=viewport content=\"width=device-width,initial-scale=1\">\
             <title>{}</title><style>{}{STYLE}</style>\
             {header}\
             <main>{test_notice}{notice}{body}</main>\
             <footer>{}</footer></html>",
            escape(&page_title(lang, "0.26g", test)),
            damage::font_faces(),
            escape(&disclaimer),
        ),
    }
}

/// The site's look: the damage calculator's (paper and ink, PT Sans, PT Sans
/// Narrow headings, PT Mono numbers), light or dark as the system is, the
/// header too: on every page, the calculator's and the maps' included
/// ([`damage::HEADER_STYLE`]).
const STYLE: &str = ":root{--bg:#e9e6dc;--panel:#f5f3ec;--ink:#1f2420;--ink-2:#4d544c;--ink-3:#7b8277;--rule:#c9c5b6;--accent:#b4501f;--accent-ink:#fff8f0;--bad:#a3322a;--code:#ece8dc;\
--display:'PT Sans Narrow','Arial Narrow',sans-serif;--body:'PT Sans','Segoe UI',Roboto,sans-serif;--data:'PT Mono',ui-monospace,Consolas,monospace}\
@media (prefers-color-scheme:dark){:root{--bg:#171a17;--panel:#1f231f;--ink:#e6e4da;--ink-2:#b4b6a8;--ink-3:#868a7e;--rule:#353a33;--accent:#e07a43;--accent-ink:#1a0f08;--bad:#e0675c;--code:#151815;color-scheme:dark}}\
*{box-sizing:border-box}body{font:15px/1.55 var(--body);background:var(--bg);color:var(--ink);margin:0;min-height:100vh}\
header{display:flex;flex-wrap:wrap;align-items:center;gap:.5rem 1.4rem;padding:.75rem 16px;background:var(--bg);border-bottom:2px solid var(--ink)}\
.brand{font:700 1.5rem var(--display);letter-spacing:.24em;color:var(--accent);text-decoration:none}\
header nav{display:flex;flex-wrap:wrap;align-items:center;row-gap:.3rem}@media(min-width:700px){header nav{flex:1;justify-content:flex-end}}header nav a{font:700 .85rem var(--display);text-transform:uppercase;letter-spacing:.1em;color:var(--ink-2);text-decoration:none;padding:0 .8rem;line-height:1.1}\
header nav a+a{border-left:2px solid var(--ink-3)}header nav a:first-child{padding-left:0}header nav a:hover{color:var(--ink)}header nav a[aria-current]{color:var(--accent)}\
.stats-opener{all:unset;cursor:pointer;color:var(--accent);text-decoration:underline}.stats-opener:focus-visible{outline:2px solid var(--accent);outline-offset:2px}.stats-opener[aria-expanded=true]::after,[open]>summary.stats-opener::after{content:' \\25B4'}.stats-opener[aria-expanded=false]::after,details:not([open])>summary.stats-opener::after{content:' \\25BE'}\
.lang{position:relative;font:.8rem var(--body)}.lang summary{list-style:none;cursor:pointer;color:var(--ink-2);border:1px solid var(--rule);background:var(--bg);padding:.15rem .7rem;border-radius:999px}.lang summary::-webkit-details-marker{display:none}.lang summary::after{content:'';display:inline-block;width:.36em;height:.36em;margin:0 0 .2em .55em;border:solid currentColor;border-width:0 1.5px 1.5px 0;transform:rotate(45deg)}.lang[open] summary::after{margin-bottom:0;transform:rotate(-135deg)}.lang summary:hover,.lang[open] summary{border-color:var(--ink-3);color:var(--ink)}.lang div{position:absolute;right:0;top:calc(100% + 4px);z-index:20;display:grid;min-width:9.5rem;background:var(--bg);border:1px solid var(--ink-3);padding:.25rem 0}.lang div a{color:var(--ink-2);text-decoration:none;padding:.3rem .8rem}.lang div a:hover{color:var(--ink);background:var(--rule)}\
main{max-width:46rem;margin:22px auto;padding:0 16px;display:grid;gap:22px}a{color:var(--accent)}\
h1,h2,h3{font-family:var(--display);font-weight:700;margin:0;text-transform:uppercase;letter-spacing:.06em;color:var(--ink)}h1{font-size:1.35rem}h2{font-size:1.15rem}\
.card{background:var(--panel);border:1px solid var(--rule);padding:16px;display:grid;gap:12px;align-content:start;min-width:0}\
.card>h1:first-child,.card>h2:first-child{border-bottom:1px solid var(--rule);padding-bottom:8px}.card p{margin:0}\
.qa{display:grid;grid-template-columns:max-content 1fr;gap:.2rem .7rem;margin:0}.qa dt{font:700 1em/1.55 var(--data);color:var(--accent)}.qa dd{margin:0;min-width:0}.qa dt.q:not(:first-child),.qa dt.q:not(:first-child)+dd{margin-top:.9rem}\
ol{padding-left:1.3rem;margin:0}.rules{padding-left:1.1rem;margin:0}.opts{font-size:.85rem;color:var(--ink-2);padding-left:1.1rem}li{margin:.6rem 0}li>p{margin:.4rem 0}\
pre,code{background:var(--code);border:1px solid var(--rule);border-radius:2px;color:var(--ink);font:.85rem var(--data)}pre{padding:.6rem .8rem;margin:.4rem 0;white-space:pre-wrap;word-break:break-all}code{padding:.05rem .3rem;word-break:break-all}\
.dl{display:flex;flex-direction:column;align-items:flex-start;gap:.5rem;margin:.6rem 0}.dl .button{margin:0}.hash{display:block;max-width:100%;font-size:.78rem;padding:.35rem .5rem}\
.card .note{margin:.2rem 0 0}.stats{display:flex;gap:2rem;padding-top:10px;border-top:1px solid var(--rule)}.stats div{display:flex;flex-direction:column}\
.stats b{font:400 1.9rem/1.1 var(--data);color:var(--accent)}.stats span{font:700 .85rem var(--body);color:var(--ink-3)}\
label{display:block;margin:.9rem 0 .25rem;font:700 .9rem var(--body);color:var(--ink-3)}\
input{width:100%;padding:.5rem .6rem;background:var(--bg);color:inherit;border:1px solid var(--rule);border-radius:2px;font:inherit}\
input:focus{outline:0;border-color:var(--accent);box-shadow:0 0 0 2px color-mix(in srgb,var(--accent) 30%,transparent)}\
button,.button{display:inline-block;margin-top:1rem;padding:.6rem 1.4rem;background:var(--accent);color:var(--accent-ink);border:0;border-radius:2px;font:700 .9rem var(--display);text-transform:uppercase;letter-spacing:.1em;text-decoration:none;cursor:pointer}\
button:hover,.button:hover{filter:brightness(1.08)}.note{background:var(--bg);border-left:3px solid var(--accent);padding:.7rem .9rem;border-radius:2px;color:var(--ink-2)}\
.note.test{border-left-color:var(--bad)}.badge{background:#d64531;color:#fff;font:700 .75rem system-ui,sans-serif;letter-spacing:.14em;padding:.2rem .55rem;border-radius:2px}small{color:var(--ink-3)}\
label.check{display:flex;gap:.5rem;align-items:center;font:inherit;font-size:.85rem;letter-spacing:0;text-transform:none;color:var(--ink-2)}label.check input{width:auto}\
.tabs{margin-top:1.2rem;background:var(--panel);border:1px solid var(--rule);padding:.5rem 16px 16px}.tabs>input{position:absolute;opacity:0;pointer-events:none}\
.tabs>label{display:inline-block;margin:0 1.3rem 0 0;padding:.4rem 0;border-bottom:2px solid transparent;cursor:pointer;color:var(--ink-2);font:700 .9rem var(--body)}\
.tabs>input:checked+label{color:var(--ink);border-bottom-color:var(--accent)}.tabs>input:focus-visible+label{outline:2px solid var(--accent)}\
.panel{display:none;border-top:1px solid var(--rule);margin-top:-1px;padding-top:.2rem}.panel>input,.panel>select,.panel>label,.panel>small{max-width:34rem}.panel>small{display:inline-block}\
#tab-money:checked~.p-money,#tab-ban:checked~.p-ban,#tab-unban:checked~.p-unban,#tab-bans:checked~.p-bans,#tab-maint:checked~.p-maint,#tab-signups:checked~.p-signups,#tab-account:checked~.p-account,#tab-item:checked~.p-item,#tab-text:checked~.p-text,#tab-password:checked~.p-password,#tab-items:checked~.p-items,#tab-bots:checked~.p-bots,#tab-mute:checked~.p-mute,#tab-rename:checked~.p-rename,#tab-new:checked~.p-new,#tab-admins:checked~.p-admins{display:block}.scroll{overflow-x:auto}.p-items td input{width:auto}.p-items td input.units{width:6.5rem;padding:.2rem .3rem}\
button.quiet{background:0;color:var(--accent);border:1px solid var(--accent)}button.quiet:hover{background:color-mix(in srgb,var(--accent) 12%,transparent)}\
main:has(.admin-nav){max-width:72rem}.admin-nav{display:flex;flex-wrap:wrap;gap:.7rem 1rem;align-items:center;justify-content:space-between;padding-bottom:.8rem;border-bottom:1px solid var(--rule)}.admin-nav nav{display:flex;flex-wrap:wrap;gap:.3rem 1.3rem}.admin-nav nav a{font:700 .95rem var(--body);color:var(--ink-2);text-decoration:none;padding-bottom:.1rem;border-bottom:2px solid transparent}.admin-nav nav a:hover{color:var(--ink)}.admin-nav nav a[aria-current]{color:var(--ink);border-bottom-color:var(--accent)}.admin-nav form.find{flex:1 0 100%}.admin-nav form.find input{flex:0 1 24rem}.admin-nav form,form.inline,form.find{display:inline-flex;gap:.4rem;align-items:center;margin:0}\
.report{min-width:0;padding:.7rem 0;border-top:1px solid var(--rule)}.admin-nav+form .tabs{margin-top:0}.card>table th.nowrap{width:11rem}.report .told{margin:0 0 .3rem;color:var(--ink-2)}.report .told a{font-weight:700}.report .line{font:.78rem var(--data);overflow-wrap:anywhere}.entries{table-layout:fixed;min-width:44rem}.entries tr>:nth-child(1){width:24%}.entries tr>:nth-child(2){width:17%}.entries tr>:nth-child(3){width:27%}.entries tr>:nth-child(5){width:5.5rem;text-align:right;white-space:nowrap}.entries td{font-size:.82rem;word-break:normal;overflow-wrap:anywhere}.entries td.name{font-weight:700}.entries code{border:0;padding:0;background:0;font-size:.78rem}.report details{margin-top:.2rem}.report summary{cursor:pointer;color:var(--ink-3);font-size:.85rem}.admin-nav button.plain{padding:0;background:0;border:0;color:var(--ink-2);font:.9rem var(--body);text-transform:none;letter-spacing:0;text-decoration:underline}.admin-nav button.plain:hover{color:var(--ink);filter:none}.admin-nav button,form.inline button,form.find button{margin:0;padding:.3rem .8rem}form.find input{width:auto;min-width:14rem}.log td{font:.78rem var(--data)}.log td.at{white-space:nowrap;color:var(--ink-3)}.signins td.at{width:11rem;white-space:nowrap;color:var(--ink-3);font:.78rem var(--data)}.nowrap{white-space:nowrap}td.text{word-break:normal;overflow-wrap:break-word}td.wide{min-width:12rem}td>button{margin:0;padding:.3rem .8rem}main>form{min-width:0}.pages a{margin-right:1rem}.empty{margin:.1rem 0 .6rem;color:var(--ink-3)}.panel h2{margin:1rem 0 .3rem;font-size:1rem}select{width:100%;padding:.5rem .6rem;background:var(--bg);color:inherit;border:1px solid var(--rule);border-radius:2px;font:inherit}table{width:100%;border-collapse:collapse;font-size:.85rem}th,td{text-align:left;padding:.35rem .4rem;border-bottom:1px solid var(--rule);vertical-align:top;word-break:break-word}\
th{font:700 .85rem var(--body);color:var(--ink-3)}\
footer{max-width:46rem;margin:2rem auto;padding:1rem 16px;border-top:1px solid var(--rule);font-size:.75rem;color:var(--ink-3)}";

/// The home page's "if something goes wrong", after the steps, for a
/// download with the launcher (whose ZIP has these files: `make_client_026g.py`):
/// a question and its answer a case, their labels in a column of their own.
/// The question is the title of the updater's box, its opening words before
/// what failed (`client/updater/logic/src/problem.rs`, in the launcher's
/// language); the answer what to run, the last one where to send what it
/// makes.
fn faq(lang: Lang) -> String {
    let cases = [
        (
            lang.t("“Game files removed by antivirus: …”"),
            lang.t("Run <code>Skhid-defender-setup.cmd</code>."),
        ),
        (
            lang.t("“Download failed: …”"),
            lang.t("Start <code>Skhid.bat</code> again. Still failing? Run <code>Skhid-without-updater.bat</code>: it downloads the game and its updates without the launcher, then starts it."),
        ),
        (
            lang.t("“No connection: …”"),
            lang.t("Run <code>Skhid-network-setup.cmd</code>."),
        ),
        (
            lang.t("“Blocked on this network: …”"),
            lang.t("Your provider blocks our server. The launcher has already switched to our relay, a way around the block (<b>Relay: auto</b>, bottom left). Just press <b>Retry</b>."),
        ),
        (
            lang.t("Nothing works."),
            lang.t("Run <code>Skhid-collect-logs.cmd</code> and send the zip it makes to us on Discord: <a href=\"https://discord.gg/QUmJg3gBhg\">discord.gg/QUmJg3gBhg</a>."),
        ),
    ];
    let (q, a) = (lang.t("Q:"), lang.t("A:"));
    format!(
        "<section class=card><h2>{}</h2><dl class=qa>{}</dl></section>",
        lang.t("If something goes wrong"),
        cases
            .iter()
            .map(|(question, answer)| {
                format!("<dt class=q>{q}</dt><dd class=q><b>{question}</b></dd><dt>{a}</dt><dd>{answer}</dd>")
            })
            .collect::<String>(),
    )
}

/// The home page: what the server is, then the steps a player follows
/// (download, start, sign in) and nothing more, then, with the launcher,
/// what to do when something goes wrong ([`faq`]).
fn home(lang: Lang, stats: Stats) -> String {
    let with_launcher = stats.launcher;
    let installs_game = with_launcher && stats.installs_game;
    let connect = CONNECT.get();
    let download_label = lang.t("Download the files");
    let download = match connect.and_then(|connect| connect.download_url.as_deref()) {
        _ if available_download().is_some() => {
            format!("<a class=button href=\"/download\">{download_label}</a>")
        }
        Some(url) => format!(
            "<a class=button href=\"{}\" rel=noopener>{download_label}</a>",
            escape(url),
        ),
        None => format!(
            "<em>{}</em>",
            lang.t("The download link is coming soon.")
        ),
    };
    let hash = match connect.and_then(|connect| connect.sha256.as_deref()) {
        Some(hash) => format!(
            "<small>SHA-256</small><code class=hash>{}<br>{}</code>",
            escape(&hash.to_ascii_lowercase()[..32]),
            escape(&hash.to_ascii_lowercase()[32..])
        ),
        None => String::new(),
    };
    // For a browser or an antivirus that refuses the ZIP, the script that
    // gets it all by itself, when there is one.
    let bootstrap = if torrent::BOOTSTRAP.is_some() {
        let script = format!("<a href=\"{}\">Skhid-get.bat</a>", torrent::BOOTSTRAP_PATH);
        format!(
            "<small>{}</small>",
            lang.tf(
                "Chrome or your antivirus refuses the download? Try this script: {script}. It downloads the whole game into a Survarium folder beside it.",
                &[("script", &script)]
            )
        )
    } else {
        String::new()
    };
    // The game itself comes from elsewhere (step one); this server hands
    // out only the files that go over it. A download whose launcher brings
    // the game has no such step.
    let original = if !installs_game {
        let link = match connect.and_then(|connect| connect.game_url.as_deref()) {
            Some(url) => format!(
                "<div class=dl><a class=button href=\"{}\" rel=noopener>{}</a></div>",
                escape(url),
                lang.t("Get the game")
            ),
            None => format!(
                "<p><em>{}</em></p>",
                lang.t("The link is coming soon.")
            ),
        };
        format!(
            "<li>{}{link}</li>",
            lang.t("Get the original Survarium 0.26g (build 2777) and unpack it.")
        )
    } else {
        String::new()
    };
    let mut notices = String::new();
    if let Some(minutes) = stats.maintenance {
        notices += &format!(
            "<p class=note><b>{}</b> {}</p>",
            lang.t("Maintenance."),
            if minutes == 0 {
                lang.t("The server is down for maintenance.")
            } else {
                lang.tf("The game closes in {minutes} min; Play is locked in the last 30.", &[("minutes", &minutes)])
            }
        );
    }
    if !stats.registrations_open {
        notices += &format!(
            "<p class=note>{}</p>",
            lang.t("New registrations are closed for now. Existing players can sign in and play.")
        );
    }
    let stats = format!(
        "{notices}<div class=stats><div><b>{}</b><span>{}</span></div><div><b>{}</b><span>{}</span></div></div>",
        stats.online,
        lang.t("players online"),
        stats.registered,
        lang.t("registered"),
    );
    // With the launcher a player starts that and types nothing (the exe has
    // the server and the memory sizes built in, so the page names no command
    // line).
    let start = if with_launcher {
        format!(
            "{}<p><small>{}</small></p>",
            if installs_game {
                lang.t("Run <code>Skhid.bat</code> and press <b>PLAY</b>. The first start downloads the game.")
            } else {
                lang.t("Run <code>Skhid.bat</code> and press <b>PLAY</b>.")
            },
            if installs_game {
                lang.t("Windows warns about an unknown publisher? Let it run.<br>Linux: <code>bash Skhid.sh launcher</code>, see <code>LINUX.txt</code>.")
            } else {
                lang.t("Windows warns about an unknown publisher? Let it run.<br>Linux: <code>bash Skhid.sh</code>, see <code>LINUX.txt</code>.")
            },
        )
    } else {
        format!(
            "<p>{}</p>",
            lang.t("Run <code>play_skhid.bat</code> in <code>game\\binaries\\x86</code>.")
        )
    };
    let faq = if with_launcher {
        faq(lang)
    } else {
        String::new()
    };
    format!(
        "<section class=card><h1>{}</h1><p>{}</p><p>{}<br>{}</p><p class=note><b>{}</b> {}</p>{stats}</section> <section class=card><h2>{}</h2><ol> {original}<li>{}<div class=dl>{download}{hash}{bootstrap}</div></li> <li>{start}</li> <li>{}</li></ol></section>{faq}",
        lang.t("Skhid"),
        lang.tf("Skhid (Ukrainian for “east”) brings Survarium {version} back: sign in, form squads and play matches.", &[("version", &"0.26")]),
        lang.t("Project Discord: <a href=\"https://discord.gg/pxywZfaxRQ\">discord.gg/pxywZfaxRQ</a>"),
        lang.t("Source code: <a href=\"https://github.com/srp-survarium/skhid-srp\">github.com/srp-survarium/skhid-srp</a>"),
        lang.t("Early test server."),
        lang.t("It has bugs and may not work fully. Your progress, items and accounts can be lost or reset at any time, and the server may be stopped at any time. By playing you accept this."),
        lang.t("How to play"),
        if installs_game {
            lang.t("Download our files and unpack them into an empty folder (e.g. D:\\Survarium). <b>You do this only once.</b>")
        } else if with_launcher {
            lang.t("Download our files and unpack them into the game's folder, the one with the <code>game</code> folder, replacing files. <b>You do this only once.</b>")
        } else {
            lang.t("Download our files and unpack them over the game's <code>game</code> folder.")
        },
        lang.t("Sign in with any name and password: a new name registers itself. Remember the password."),
    )
}

/// The admin page: the token once, then a tab for each action. The tabs are
/// radio buttons in the form (no script), so the token goes with whichever
/// tab is open, and the page comes back on that tab.
fn admin_form(lang: Lang, view: &AdminView) -> String {
    let code = lang.code();
    // The tabs the page has (`PageAuth::has`).
    let has = |name: &str| {
        Tab::ALL
            .into_iter()
            .any(|tab| tab.name() == name && view.auth.has(tab))
    };
    let tab = |name: &str, title: String| {
        if !has(name) {
            return String::new();
        }
        let open = view.tab == name || (view.tab.is_empty() && name == "money");
        format!(
            "<input type=radio name=tab value={name} id=tab-{name}{}><label for=tab-{name}>{title}</label>",
            if open { " checked" } else { "" }
        )
    };
    let (signups_state, signups_to, signups_button) = if view.registrations_open {
        (
            lang.t("New accounts are taken."),
            "closed",
            lang.t("Stop new registrations"),
        )
    } else {
        (
            lang.t("New accounts are refused for now."),
            "open",
            lang.t("Take new registrations"),
        )
    };
    let maintenance = if !view.signed() {
        String::new()
    } else {
        view.maintenance.clone()
    };
    let bans = if !view.signed() {
        format!(
            "<p><small>{}</small></p>",
            lang.t("Shown once the token is right.")
        )
    } else {
        view.bans.clone()
    };
    let (extra_tabs, extra_panels) = admin_extras_026g(lang, view, &tab);
    let password_tab = tab("password", lang.t("Password"));
    let password_panel = password_reset::panel(lang, view);
    // The money is moderation's: a reason, a preview, a confirm.
    let money_panel = if has("money") {
        moderation::money_panel(lang, view)
    } else {
        String::new()
    };
    // The server page asks for its token; `/admin` has its links, and its
    // forms carry the session's token.
    let head = match &view.auth {
        PageAuth::Token(token) => format!(
            "<h1>{}</h1><form method=post action=\"\" autocomplete=off>\
             <input type=hidden name=lang value={code}>\
             <label for=t>{}</label><input id=t name=token type=password required value=\"{}\">",
            lang.t("Admin"),
            lang.t("Token"),
            escape(token),
        ),
        PageAuth::Session { nav, form_token } => format!(
            "{nav}<form method=post action=\"{}\" autocomplete=off>\
             <input type=hidden name=lang value={code}>\
             <input type=hidden name=form_token value=\"{}\">",
            admin_auth::PATH,
            escape(form_token),
        ),
    };
    // Sign-ups open or close from the Bans tab too.
    let signups = format!(
        "<p>{signups_state}</p><button name=signups value={signups_to} class=quiet>{signups_button}</button>"
    );
    // The reasons the game can show a banned player, its own texts.
    let reasons: String = BanReason::ALL
        .into_iter()
        .map(|reason| {
            format!(
                "<option value={}{}>{}</option>",
                reason.id(),
                if reason == BanReason::Administration { " selected" } else { "" },
                escape(ban_text(reason)),
            )
        })
        .collect();
    let maint_panel = if has("maint") {
        format!(
            "<div class=\"panel p-maint\">{maintenance}\
             <label for=m>{}</label><input id=m name=minutes inputmode=numeric placeholder=30>\
             <small>{}</small><br>\
             <button>{}</button> <button name=cancel value=1 class=quiet>{}</button></div>",
            lang.t("Starts in (minutes)"),
            lang.t("Players see the minutes left from 60 on, cannot press Play from 30, and the game closes at 0. Restarting srp cancels it."),
            lang.t("Plan"),
            lang.t("Cancel"),
        )
    } else {
        String::new()
    };
    format!(
        "{head}\
         <div class=tabs>{}{}{}{}{}{}{extra_tabs}{password_tab}{money_panel}\
         <div class=\"panel p-ban\">\
         <label for=b>{ACCOUNT_FIELD}, or an address or range (1.2.3.4, 1.2.3.0/24)</label><input id=b name=ban_user maxlength=99>\
         <label for=h>{}</label><input id=h name=hours inputmode=numeric placeholder=24>\
         <label for=r>Note (only admins see it)</label><input id=r name=reason maxlength=200>\
         <label for=bt>What the player sees in the game</label><select id=bt name=told>{reasons}</select>\
         <label class=check><input type=checkbox name=with_ip checked> {}</label>\
         <button>{}</button></div>\
         <div class=\"panel p-unban\">\
         <label for=n>{ACCOUNT_FIELD}, or an address or range</label><input id=n name=unban_user maxlength=99>\
         <label class=check><input type=checkbox name=unban_ip> {}</label>\
         <button>{}</button></div>\
         <div class=\"panel p-bans\">{signups}{bans}<button>{}</button></div>\
         <div class=\"panel p-signups\"><p>{signups_state}</p>\
         <small>{}</small><br>\
         <button name=signups value={signups_to}>{signups_button}</button></div>\
         {maint_panel}{extra_panels}{password_panel}</div></form>",
        tab("money", lang.t("Money")),
        tab("ban", lang.t("Ban")),
        tab("unban", lang.t("Unban")),
        tab("bans", lang.t("Bans")),
        tab("maint", lang.t("Maintenance")),
        tab("signups", lang.t("Signups")),
        lang.t("Hours (empty: for good)"),
        lang.t("Also ban the address it last signed in from"),
        lang.tc("button", "Ban"),
        lang.t("Also lift the ban of its last address"),
        lang.tc("button", "Unban"),
        lang.t("Refresh"),
        lang.t("Existing players keep signing in and playing either way. Registration is open by default; a restart goes back to that (or to SRP_REGISTRATION=closed)."),
    )
}

/// The 0.26g admin's own tabs and panels: the account, an item, the text,
/// the bots' tuning and the chat mute.
fn admin_extras_026g(
    lang: Lang,
    view: &AdminView,
    tab: &dyn Fn(&str, String) -> String,
) -> (String, String) {
    let tabs = format!(
        "{}{}{}{}{}{}{}{}{}",
        tab("account", lang.t("Account")),
        tab("item", lang.t("Give item")),
        tab("items", lang.t("Take items")),
        tab("text", lang.t("Text")),
        tab("bots", lang.tr("Bots", "Боти")),
        tab("mute", lang.t("Mute chat")),
        tab("rename", lang.t("Rename")),
        tab("new", lang.t("New account")),
        tab("admins", "Admins".to_owned()),
    );
    let standing = match &view.admin_text {
        Some((first, second)) => format!(
            "<p class=note>{}<br>{}<br>{}</p>",
            lang.t("Shown now:"),
            escape(first),
            escape(second)
        ),
        None if !view.signed() => String::new(),
        None => format!(
            "<p><small>{}</small></p>",
            lang.t("No text is shown.")
        ),
    };
    let max = v026g::MAX_TEXT_LEN;
    // `/admin` neither gives nor takes items (`PageAuth::has`).
    let item_panel = if view.auth.has(Tab::Item) {
        format!(
            "<div class=\"panel p-item\">\
             <label for=iu>{}</label><input id=iu name=item_user maxlength=99>\
             <label for=it>{}</label><input id=it name=item maxlength=99>\
             <label for=ic>{}</label><input id=ic name=count inputmode=numeric placeholder=1>\
             <button>{}</button></div>",
            ACCOUNT_FIELD,
            lang.t("Item: its id in the 0.26g dictionary, or its exact name"),
            lang.t("Count (units of a stack; up to 8 of anything else)"),
            lang.t("Give"),
        )
    } else {
        String::new()
    };
    let items_panel = if view.auth.has(Tab::Items) {
        moderation::items_panel(lang, view)
    } else {
        String::new()
    };
    // Nor changes an account's level, experience or reputation, nor sets
    // the bots, nor makes accounts.
    let account_panel = if view.auth.has(Tab::Account) {
        format!(
            "<div class=\"panel p-account\">\
             <label for=au>{}</label><input id=au name=acc_user maxlength=99>\
             <label for=lv>{}</label><input id=lv name=level inputmode=numeric>\
             <label for=xp>{}</label><input id=xp name=experience placeholder=+500>\
             <label for=fa>{}</label><input id=fa name=faction inputmode=numeric>\
             <label for=rp>{}</label><input id=rp name=reputation placeholder=+100>\
             <small>{}</small><br><button>{}</button></div>",
            ACCOUNT_FIELD,
            lang.tf("Set the level (0 to {0})", &[("0", &session::v026g::account::MAX_LEVEL)]),
            lang.t("Experience, + or -"),
            lang.t("Faction (1 to 4)"),
            lang.t("Reputation with it, + or -"),
            lang.t("Empty fields change nothing. An open game is sent the account again."),
            lang.t("Change"),
        )
    } else {
        String::new()
    };
    let bots_panel = if view.auth.has(Tab::Bots) {
        bots::bots_panel(lang, view)
    } else {
        String::new()
    };
    let panels = format!(
        "{account_panel}{item_panel}\
         <div class=\"panel p-text\">{standing}\
         <label for=l1>{}</label><input id=l1 name=line1 maxlength={max}>\
         <label for=l2>{}</label><input id=l2 name=line2 maxlength={max}>\
         <small>{}</small><br>\
         <button>{}</button> <button name=clear_text value=1 class=quiet>{}</button></div>{}{}",
        lang.t("First line"),
        lang.t("Second line"),
        lang.t("Everyone in the lobby sees it, and whoever signs in, until it is cleared or srp restarts."),
        lang.t("Show"),
        lang.t("Clear"),
        items_panel,
        moderation::mute_panel(lang, view),
    ) + &bots_panel;
    let new_panel = if view.auth.has(Tab::New) {
        new_account::panel(lang, view)
    } else {
        String::new()
    };
    let panels = panels + &rename::panel(lang) + &new_panel;
    let admins = if view.auth.has(Tab::Admins) {
        admin_views::admins_panel(&view.admins)
    } else {
        String::new()
    };
    (tabs, panels + &admins)
}

/// What is planned, as a line for the admin and the home page.
fn maintenance_line(lang: Lang, store: &SessionStore) -> String {
    let Some(minutes) = store.minutes_to_maintenance() else {
        return format!(
            "<p><small>{}</small></p>",
            lang.t("No maintenance is planned.")
        );
    };
    let at = store.maintenance_at().unwrap_or_default();
    let text = if minutes == 0 {
        lang.t("Maintenance has started: the game closes for everyone who signs in.")
    } else {
        lang.tf("Maintenance starts in {minutes} min, at {0} UTC.", &[("minutes", &minutes), ("0", &clock_utc(at))])
    };
    format!("<p class=note>{}</p>", escape(&text))
}

/// Hours the Ban and Mute chat tabs refuse ([`ban_until`]).
struct BadHours;

impl BadHours {
    fn text(lang: Lang) -> String {
        lang.tf("Hours: a whole number up to {MAX_BAN_HOURS}, or empty for good.", &[("MAX_BAN_HOURS", &MAX_BAN_HOURS)])
    }
}

/// When a ban or a chat mute of `hours` from `now` (Unix seconds) ends:
/// empty or 0 is for good (`None`), else a whole number up to
/// [`MAX_BAN_HOURS`].
fn ban_until(hours: &str, now: u64) -> Result<Option<u64>, BadHours> {
    let hours = hours.trim();
    match hours.parse::<u64>() {
        _ if hours.is_empty() => Ok(None),
        Ok(0) => Ok(None),
        Ok(hours) if hours <= MAX_BAN_HOURS => Ok(Some(now + hours * 3600)),
        _ => Err(BadHours),
    }
}

/// The game's English text of a ban's reason (`st_srp_ban_reason_*`).
fn ban_text(reason: BanReason) -> &'static str {
    const ENGLISH: &str = include_str!("../../../client-patches/localization/english.tsv");
    let key = reason.key().to_str().unwrap_or_default();
    ENGLISH
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('\t'))
        .unwrap_or(key)
}

/// When a ban or a chat mute ends: `until <date> <time> UTC`, or `for good`.
fn ban_end(lang: Lang, ban: &Ban) -> String {
    match ban.until {
        Some(at) => {
            let at = format!("{} {}", date_utc(at), clock_utc(at));
            lang.tf("until {at} UTC", &[("at", &at)])
        }
        None => lang.t("for good"),
    }
}

/// When a ban or a chat mute ends, as a cell under "Until (UTC)": `<date>
/// <time>`, or `for good`.
fn ban_end_cell(lang: Lang, ban: &Ban) -> String {
    match ban.until {
        Some(at) => format!("{} {}", date_utc(at), clock_utc(at)),
        None => lang.t("for good"),
    }
}

/// The bans in force, as tables: accounts, addresses. `links`: each
/// account a link to its page (`/admin`'s). Short values keep to one line
/// (`.nowrap`), texts break between words only (`.text`): the notes take
/// the width that is left.
fn bans_table(lang: Lang, store: &SessionStore, links: bool) -> String {
    let (accounts, nets) = store.bans();
    let none = format!("<p class=empty>{}</p>", lang.t("None."));
    // The user name once, and the shown name only when it differs.
    let account = |id: u32, login: &str, name: &str| {
        let shown = if links {
            format!("<a href=\"{}?view=player&amp;who={id}\" class=nowrap>{}</a>", admin_auth::PATH, escape(login))
        } else {
            format!("<span class=nowrap>{}</span>", escape(login))
        };
        if name.is_empty() || name.eq_ignore_ascii_case(login) {
            shown
        } else {
            format!("{shown} <small class=nowrap>{}</small>", escape(name))
        }
    };
    // What the player's game shows: the chosen reason, or for a ban from
    // before the choice, what its note's words name.
    let told = |ban: &Ban| ban.told.map_or("from the note", ban_text);
    let mut html = format!("<h2>{}</h2>", lang.t("Accounts"));
    if accounts.is_empty() {
        html += &none;
    } else {
        html += &format!(
            "<div class=scroll><table><tr><th>{}</th><th class=nowrap>{} (UTC)</th><th>Note</th><th>Player sees</th><th>{}</th></tr>",
            lang.t("Account"),
            lang.t("Until"),
            lang.t("Last address"),
        );
        for (id, login, name, ban, ip) in &accounts {
            html += &format!(
                "<tr><td>{}</td><td class=nowrap>{}</td><td class=\"text wide\">{}</td><td class=text>{}</td><td class=nowrap>{}</td></tr>",
                account(*id, login, name),
                ban_end_cell(lang, ban),
                escape(&ban.reason),
                escape(told(ban)),
                ip.map_or_else(|| "never seen".to_owned(), networks::address_html),
            );
        }
        html += "</table></div>";
    }
    html += &format!("<h2>{}</h2>", lang.t("Addresses"));
    if nets.is_empty() {
        html += &none;
    } else {
        html += &format!(
            "<div class=scroll><table><tr><th>{}</th><th class=nowrap>{} (UTC)</th><th>Note</th><th>Player sees</th></tr>",
            lang.t("Address"),
            lang.t("Until"),
        );
        for ban in &nets {
            html += &format!(
                "<tr><td class=nowrap>{}{}</td><td class=nowrap>{}</td><td class=\"text wide\">{}</td><td class=text>{}</td></tr>",
                ban.net,
                networks::mark_html(ban.net.address),
                ban_end_cell(lang, &ban.ban),
                escape(&ban.ban.reason),
                escape(told(&ban.ban)),
            );
        }
        html += "</table></div>";
    }
    html
}

impl Web {
    /// The chat mutes in force, the soonest to end first (for good last),
    /// each with who muted it and when (its line in the audit trail) and a
    /// button that lifts it (`unmute_id`). `links`: each account a link to
    /// its page (`/admin`'s).
    fn mutes_table(&self, lang: Lang, links: bool) -> String {
        let mut muted = self.store.chat_bans();
        if muted.is_empty() {
            return format!("<p class=empty>{}</p>", lang.t("None."));
        }
        muted.sort_by_key(|(id, _, _, ban)| (ban.until.is_none(), ban.until, *id));
        let rows: String = muted
            .iter()
            .map(|(id, login, name, ban)| {
                let named = self.named(*id).unwrap_or_else(|| Named { id: *id, login: login.clone(), name: name.clone() });
                let account = if links {
                    format!("<a href=\"{}?view=player&amp;who={id}\">{}</a>", admin_auth::PATH, escape(&named.to_string()))
                } else {
                    escape(&named.to_string())
                };
                // The mute's own line: the newest of the account's mutes.
                let made = self
                    .game
                    .accounts
                    .admin_actions(*id, moderation::HISTORY, true)
                    .ok()
                    .and_then(|actions| actions.into_iter().find(|action| action.kind == "chat_mute" && action.change == "chat muted"));
                let (by, at) = made.map_or_else(
                    || ("-".to_owned(), "-".to_owned()),
                    |action| {
                        // The admin, without the address it acted from.
                        let by = action.admin.split(" from ").next().unwrap_or_default().to_owned();
                        (by, format!("{} {}", date_utc(action.at), clock_utc(action.at)))
                    },
                );
                format!(
                    "<tr><td class=nowrap>{account}</td><td class=nowrap>{}</td><td class=\"text wide\">{}</td><td class=nowrap>{}</td>\
                     <td class=nowrap>{at}</td><td class=nowrap><button class=quiet name=unmute_id value=\"#{id}\">{}</button></td></tr>",
                    ban_end_cell(lang, ban),
                    escape(&ban.reason),
                    escape(&by),
                    lang.t("Unmute"),
                )
            })
            .collect();
        format!(
            "<div class=scroll><table><tr><th>{}</th><th class=nowrap>{} (UTC)</th><th>{}</th><th class=nowrap>Muted by</th><th class=nowrap>When (UTC)</th><th></th></tr>{rows}</table></div>",
            lang.t("Account"),
            lang.t("Until"),
            lang.t("Reason"),
        )
    }
}

/// The wall clock, Unix seconds.
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// `/replays/` against every hostile request of `CONTRACT-R1`, and the
/// other routes against the same list.
#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn web(token: Option<&str>) -> Web {
        Web {
            store: Arc::new(SessionStore::new()),
            token: token.map(str::to_owned),
            admin_path: Some("/hidden".into()),
            admin_ips: vec![
                Net::parse("127.0.0.1").unwrap(),
                Net::parse("10.1.0.0/16").unwrap(),
            ],
            trust_proxy: false,
            token_failures: Mutex::new((0, None)),
            admin: crate::admin_auth::Gate::default(),
            connections: AtomicU32::new(0),
            downloads: AtomicU32::new(0),
                replay_downloads: AtomicU32::new(0),
            replay_failures: Mutex::new(HashMap::new()),
            replay_asks: Mutex::new(HashMap::new()),
            plans: Default::default(),
            game: crate::replay_tests::quiet_game(),
        }
    }

    fn post(path: &str, form: &[(&str, &str)]) -> Request {
        Request {
            method: "POST".into(),
            path: path.into(),
            target: path.into(),
            lang: Lang::En,
            forwarded: String::new(),
            range: String::new(),
            cookie: String::new(),
            encoding: encoding::Encoding::Identity,
            client: Some("127.0.0.1".parse().unwrap()),
            form: form
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        }
    }

    fn get(path: &str) -> Request {
        Request {
            method: "GET".into(),
            form: Vec::new(),
            ..post(path, &[])
        }
    }

    #[test]
    fn the_admin_bans_from_its_tabs_with_the_token_given_once() {
        let web = web(Some("tok"));
        let id = web.store.sign_in("cheater@x.test", b"secret").unwrap();
        web.store.signed_in_from(id, "203.0.113.9".parse().unwrap());
        let banned = web.admin(
            &post(
                "/hidden",
                &[
                    ("token", "tok"),
                    ("tab", "ban"),
                    ("ban_user", "cheater"),
                    ("hours", ""),
                    ("reason", "<aimbot>"),
                    ("with_ip", "on"),
                ],
            ),
            "t",
        );
        assert!(
            banned.body.contains("cheater banned for good"),
            "{}",
            banned.body
        );
        assert!(banned.body.contains("203.0.113.9 too"));
        // The page comes back on its tab, with the token kept.
        assert!(banned.body.contains("value=ban id=tab-ban checked"));
        assert!(banned.body.contains("value=\"tok\""));
        // The list escapes what it shows.
        assert!(banned.body.contains("&lt;aimbot&gt;"));
        assert_eq!(
            web.store.sign_in("cheater@x.test", b"secret"),
            Err(session::SignInError::Banned)
        );
        assert!(web.store.ip_ban("203.0.113.9".parse().unwrap()).is_some());

        let lifted = web.admin(
            &post(
                "/hidden",
                &[
                    ("token", "tok"),
                    ("tab", "unban"),
                    ("unban_user", "cheater@x.test"),
                    ("unban_ip", "on"),
                ],
            ),
            "t",
        );
        assert!(
            lifted.body.contains(&format!("#{id} cheater unbanned")),
            "{}",
            lifted.body
        );
        assert_eq!(web.store.sign_in("cheater@x.test", b"secret"), Ok(id));
        assert!(web.store.ip_ban("203.0.113.9".parse().unwrap()).is_none());

        // A wrong token keeps nothing.
        let refused = web.admin(&post("/hidden", &[("token", "bad"), ("tab", "bans")]), "t");
        assert!(!refused.body.contains("value=\"bad\""));
    }

    #[test]
    fn ban_and_mute_hours_are_for_good_or_a_whole_number_up_to_the_limit() {
        let now = 1_000;
        assert!(matches!(ban_until("", now), Ok(None)));
        assert!(matches!(ban_until(" 0 ", now), Ok(None)));
        assert!(matches!(ban_until(" 2 ", now), Ok(Some(8_200))));
        let most = MAX_BAN_HOURS.to_string();
        assert!(matches!(ban_until(&most, now), Ok(Some(at)) if at == now + MAX_BAN_HOURS * 3600));
        let over = (MAX_BAN_HOURS + 1).to_string();
        for hours in ["-1", "1.5", "soon", over.as_str()] {
            assert!(ban_until(hours, now).is_err(), "{hours}");
        }
        // 2026-10-18 12:34 UTC.
        let timed = Ban {
            until: Some(1_792_326_840),
            reason: String::new(),
            told: None,
        };
        assert_eq!(ban_end(Lang::En, &timed), "until 2026-10-18 12:34 UTC");
        let for_good = Ban {
            until: None,
            reason: String::new(),
            told: None,
        };
        assert_eq!(ban_end(Lang::En, &for_good), "for good");
    }

    #[test]
    fn the_admin_plans_maintenance_and_closes_registration() {
        let web = web(Some("tok"));
        let act = |fields: &[(&str, &str)]| {
            let mut all = vec![("token", "tok")];
            all.extend_from_slice(fields);
            web.admin(&post("/hidden", &all), "t")
        };
        let planned = act(&[("tab", "maint"), ("minutes", "45")]);
        assert!(
            planned.body.contains("starts in 45 min"),
            "{}",
            planned.body
        );
        assert_eq!(web.store.minutes_to_maintenance(), Some(45));
        let bad = act(&[("tab", "maint"), ("minutes", "0")]);
        assert!(bad.body.contains("a whole number from 1"));
        assert_eq!(web.store.minutes_to_maintenance(), Some(45));
        // The home page says so.
        let home = web.route(&get("/"), "t");
        assert!(home.body.contains("closes in 4"), "{}", home.body);
        let cancelled = act(&[("tab", "maint"), ("cancel", "1")]);
        assert!(cancelled.body.contains("Maintenance cancelled"));
        assert_eq!(web.store.maintenance_at(), None);

        assert!(web.store.registrations_open());
        let closed = act(&[("tab", "signups"), ("signups", "closed")]);
        assert!(closed.body.contains("refused"), "{}", closed.body);
        assert!(!web.store.registrations_open());
        assert!(
            web.route(&get("/"), "t")
                .body
                .contains("registrations are closed")
        );
        act(&[("tab", "signups"), ("signups", "open")]);
        assert!(web.store.registrations_open());
    }

    #[test]
    fn wrong_tokens_lock_the_admin_for_a_while() {
        let web = web(Some("tok"));
        web.store.sign_in("tester", b"secret").unwrap();
        for _ in 0..MAX_TOKEN_FAILURES {
            web.admin(&post("/hidden", &[("token", "bad")]), "t");
        }
        let locked = web.admin(
            &post(
                "/hidden",
                &[("token", "tok"), ("user", "tester"), ("gold", "1")],
            ),
            "t",
        );
        assert!(locked.body.contains("wait a minute"));
    }

    fn password_hash(web: &Web, id: u32) -> Option<String> {
        web.store
            .account(id)
            .unwrap()
            .locked()
            .password
            .hash()
            .map(str::to_owned)
    }

    #[test]
    fn the_admin_resets_a_password_once_the_account_is_confirmed() {
        let web = web(Some("tok"));
        let id = web.store.sign_in("Forgetful@x.test", b"old").unwrap();
        web.store.signed_in_from(id, "203.0.113.9".parse().unwrap());
        let session = web.store.create_session(id);
        let act = |fields: &[(&str, &str)]| {
            let mut all = vec![("token", "tok"), ("tab", "password")];
            all.extend_from_slice(fields);
            web.admin(&post("/hidden", &all), "t").body
        };

        // A session with no lobby or chat connection open is not "signed in now".
        let idle = act(&[("reset_user", "forgetful@x.test")]);
        assert!(idle.contains("Signed in now</th><td>no</td>"), "{idle}");
        let held = web.store.hold(session).unwrap();

        // The user name in any case: the account to confirm, nothing changed.
        let shown = act(&[("reset_user", "FORGETFUL@x.test")]);
        assert!(shown.contains("Check the account below"), "{shown}");
        assert!(shown.contains("<td>forgetful@x.test</td>"), "{shown}");
        assert!(shown.contains("<td>Forgetful</td>"), "{shown}");
        assert!(shown.contains("203.0.113.9"), "{shown}");
        assert!(shown.contains(" UTC</td>"), "{shown}");
        assert!(shown.contains("yes: its game is signed out"), "{shown}");
        assert!(
            shown.contains(&format!(
                "name=reset_id value={id}>Reset the password of forgetful@x.test"
            )),
            "{shown}"
        );
        assert!(shown.contains("value=password id=tab-password checked"));
        assert!(password_hash(&web, id).is_some());
        assert!(!web.store.has_ended(session));

        // The shown name finds it too ([`Web::resolve_account`]).
        let by_name = act(&[("reset_user", "Forgetful")]);
        assert!(by_name.contains(&format!("name=reset_id value={id}>")), "{by_name}");
        assert!(act(&[("reset_user", "nobody")]).contains("No account has that id"));
        // A confirm for another account changes nothing.
        let other = web.store.sign_in("other", b"pw").unwrap();
        let mismatch = act(&[
            ("reset_user", "forgetful@x.test"),
            ("reset_id", &other.to_string()),
        ]);
        assert!(mismatch.contains("now means another account"), "{mismatch}");
        assert!(password_hash(&web, id).is_some());
        assert!(password_hash(&web, other).is_some());

        let done = act(&[
            ("reset_user", "forgetful@x.test"),
            ("reset_id", &id.to_string()),
        ]);
        assert!(
            done.contains(&format!("The password of #{id} Forgetful is cleared; 1 session(s) ended")),
            "{done}"
        );
        assert!(!done.contains("name=reset_id"));
        assert_eq!(password_hash(&web, id), None);
        assert!(web.store.has_ended(session));
        drop(held);
        // The next sign-in sets the new password; the old one is refused.
        assert_eq!(web.store.sign_in("forgetful@x.test", b"new"), Ok(id));
        assert_eq!(
            web.store.sign_in("forgetful@x.test", b"old"),
            Err(session::SignInError::WrongPassword)
        );
        assert!(password_hash(&web, other).is_some());

        // Without the right token, nothing is looked up or changed.
        let refused = web.admin(
            &post(
                "/hidden",
                &[
                    ("token", "bad"),
                    ("tab", "password"),
                    ("reset_user", "other"),
                    ("reset_id", &other.to_string()),
                ],
            ),
            "t",
        );
        assert!(refused.body.contains("Wrong token"));
        assert!(!refused.body.contains("name=reset_id"));
        assert!(password_hash(&web, other).is_some());
    }

    #[test]
    fn a_reset_the_database_refused_is_an_error_not_a_success() {
        let mut web = web(Some("tok"));
        let repository = session::persist::MemoryRepository::default();
        web.store = Arc::new(
            SessionStore::with_repository(Duration::from_secs(30), Box::new(repository.clone()))
                .unwrap(),
        );
        let id = web.store.sign_in("forgetful", b"old").unwrap();
        web.store.flush();
        // The database refuses every account write from now on.
        repository.fail_account_saves(true);
        let direct = web.admin(
            &post(
                "/hidden",
                &[
                    ("token", "tok"),
                    ("tab", "reset_password"),
                    ("login", "forgetful"),
                ],
            ),
            "t",
        );
        assert_eq!(direct.status, "500 Internal Server Error");
        assert!(
            direct.body.starts_with(&format!(
                "error: forgetful {id} cleared in memory, not written: account {id}: disk full"
            )),
            "{}",
            direct.body
        );
        let page = web.admin(
            &post(
                "/hidden",
                &[
                    ("token", "tok"),
                    ("tab", "password"),
                    ("reset_user", "forgetful"),
                    ("reset_id", &id.to_string()),
                ],
            ),
            "t",
        );
        assert!(
            page.body
                .contains(&format!("Error: the password of #{id} forgetful is cleared")),
            "{}",
            page.body
        );
        assert!(!page.body.contains("Their next sign-in"));
    }

    #[test]
    fn a_script_resets_a_password_with_one_post() {
        let web = web(Some("tok"));
        let id = web.store.sign_in("Forgetful", b"old").unwrap();
        let session = web.store.create_session(id);
        let send = |client: &str, fields: &[(&str, &str)]| {
            let mut request = post("/hidden", fields);
            request.client = client.parse().ok();
            web.route(&request, "t")
        };
        let reset = |fields: &[(&str, &str)]| send("127.0.0.1", fields);

        // An address not in SRP_ADMIN_IPS: the plain "not found".
        let elsewhere = send(
            "203.0.113.5",
            &[
                ("token", "tok"),
                ("tab", "reset_password"),
                ("login", "forgetful"),
            ],
        );
        assert_eq!(elsewhere.status, "404 Not Found");
        assert!(password_hash(&web, id).is_some());
        // No token, or a wrong one.
        let none = reset(&[("tab", "reset_password"), ("login", "forgetful")]);
        assert_eq!(
            (none.status, none.body.as_str()),
            ("403 Forbidden", "wrong token\n")
        );
        let wrong = reset(&[
            ("token", "bad"),
            ("tab", "reset_password"),
            ("login", "forgetful"),
        ]);
        assert_eq!(wrong.status, "403 Forbidden");
        assert!(password_hash(&web, id).is_some());
        assert!(!web.store.has_ended(session));
        // No login, an unknown one, a character name.
        let empty = reset(&[("token", "tok"), ("tab", "reset_password"), ("login", " ")]);
        assert_eq!(
            (empty.status, empty.body.as_str()),
            ("400 Bad Request", "no login\n")
        );
        let unknown = reset(&[
            ("token", "tok"),
            ("tab", "reset_password"),
            ("login", "nobody"),
        ]);
        assert_eq!(
            (unknown.status, unknown.body.as_str()),
            ("404 Not Found", "no such login\n")
        );
        assert!(matches!(unknown.content_type, ContentType::Text));

        // At once, no confirm step; in any case.
        let done = reset(&[
            ("token", "tok"),
            ("tab", "reset_password"),
            ("login", " FORGETFUL "),
        ]);
        assert_eq!(
            (done.status, done.body.clone()),
            ("200 OK", format!("ok forgetful {id}\n"))
        );
        assert!(matches!(done.content_type, ContentType::Text));
        assert_eq!(password_hash(&web, id), None);
        assert!(web.store.has_ended(session));
        assert_eq!(web.store.sign_in("forgetful", b"new"), Ok(id));
        assert_eq!(
            web.store.sign_in("forgetful", b"old"),
            Err(session::SignInError::WrongPassword)
        );

        // Wrong tokens lock it as they lock the page.
        for _ in 0..MAX_TOKEN_FAILURES {
            reset(&[
                ("token", "bad"),
                ("tab", "reset_password"),
                ("login", "forgetful"),
            ]);
        }
        let locked = reset(&[
            ("token", "tok"),
            ("tab", "reset_password"),
            ("login", "forgetful"),
        ]);
        assert_eq!(
            (locked.status, locked.body.as_str()),
            ("429 Too Many Requests", "locked: too many wrong tokens\n")
        );
        assert!(password_hash(&web, id).is_some());
    }

    #[test]
    fn the_admin_page_is_for_its_addresses_and_its_path_only() {
        let web = web(Some("tok"));
        let get = |path: &str, client: &str| {
            web.route(
                &Request {
                    method: "GET".into(),
                    path: path.into(),
                    target: path.into(),
                    lang: Lang::En,
                    forwarded: String::new(),
                    range: String::new(),
                    cookie: String::new(),
                    encoding: encoding::Encoding::Identity,
                    client: client.parse().ok(),
                    form: Vec::new(),
                },
                "t",
            )
        };
        assert_eq!(get("/hidden", "127.0.0.1").status, "200 OK");
        assert_eq!(get("/hidden", "10.1.200.3").status, "200 OK");
        assert_eq!(get("/hidden", "203.0.113.5").status, "404 Not Found");
        assert_eq!(get("/hidden", "10.2.0.1").status, "404 Not Found");
        assert_eq!(get("/hidden", "::1").status, "404 Not Found");
    }

    #[test]
    fn networks_parse_and_match() {
        let net = Net::parse("192.168.0.0/16").unwrap();
        assert!(net.contains("192.168.9.9".parse().unwrap()));
        assert!(!net.contains("192.169.0.1".parse().unwrap()));
        assert!(
            Net::parse("0.0.0.0/0")
                .unwrap()
                .contains("8.8.8.8".parse().unwrap())
        );
        assert!(Net::parse("::1").unwrap().contains("::1".parse().unwrap()));
        assert!(Net::parse("1.2.3.4/33").is_none() && Net::parse("nope").is_none());
    }

    #[test]
    fn admin_signs_in_with_its_game_account_and_its_forms_carry_the_session_token() {
        let web = web(Some("tok"));
        let id = admin_auth::make_admin(&web.store, "boss", "pw");
        // Signed out: the sign-in, and a form changes nothing.
        let page = web.route(&get("/admin"), "t").body;
        assert!(page.contains("name=admin_password") && !page.contains("id=tab-ban"));
        let refused = web.route(&post("/admin", &[("tab", "signups"), ("signups", "closed")]), "t");
        assert_eq!(refused.status, "403 Forbidden");
        assert!(web.store.registrations_open());
        // The sign-in: back to the page with the cookie.
        let wrong = web.admin_page(&post("/admin", &[("do", "sign_in"), ("admin_name", "boss"), ("admin_password", "bad")]));
        assert!(wrong.head.is_empty() && wrong.response.body.contains("Wrong name or password"));
        let signed = web.admin_page(&post("/admin", &[("do", "sign_in"), ("admin_name", "boss"), ("admin_password", "pw")]));
        assert_eq!(signed.response.status, "303 See Other");
        assert!(signed.head.contains("HttpOnly; Secure; SameSite=Strict"), "{}", signed.head);
        let cookie = signed
            .head
            .split("Set-Cookie: ")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .unwrap()
            .to_owned();
        let with = |request: Request| Request {
            cookie: cookie.clone(),
            ..request
        };
        let page = web.route(&with(get("/admin")), "t").body;
        let token = page
            .split("name=form_token value=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap()
            .to_owned();
        assert_eq!(token.len(), 64);
        // A form without the session's token (another site's) does nothing.
        let forged = web.route(&with(post("/admin", &[("tab", "signups"), ("signups", "closed")])), "t");
        assert_eq!(forged.status, "403 Forbidden");
        assert!(web.store.registrations_open());
        let done = web.route(
            &with(post("/admin", &[("form_token", &token), ("tab", "signups"), ("signups", "closed")])),
            "t",
        );
        assert!(done.body.contains("refused"), "{}", done.body);
        assert!(!web.store.registrations_open());
        // The server page's forms alone: neither shown nor taken here.
        for tab in ["account", "bots", "new"] {
            assert!(!done.body.contains(&format!("id=tab-{tab}")), "{tab}");
            let refused = web.route(&with(post("/admin", &[("form_token", &token), ("tab", tab)])), "t");
            assert!(refused.body.contains("This page has no such form."), "{tab}");
        }
        let online = web.route(
            &with(Request {
                target: "/admin?view=online".into(),
                ..get("/admin")
            }),
            "t",
        );
        assert!(online.body.contains("<h1>Online</h1>"), "{}", online.body);
        // Banned: its session is over.
        web.store.ban_account(id, Ban { until: None, reason: String::new(), told: None });
        assert!(web.route(&with(get("/admin")), "t").body.contains("name=admin_password"));
        web.store.unban_account(id);
        // Signed out: the cookie is no longer a session.
        let signed = web.admin_page(&post("/admin", &[("do", "sign_in"), ("admin_name", "boss"), ("admin_password", "pw")]));
        let cookie = signed.head.split("Set-Cookie: ").nth(1).and_then(|rest| rest.split(';').next()).unwrap().to_owned();
        let out = web.admin_page(&Request {
            cookie: cookie.clone(),
            ..post("/admin", &[("do", "sign_out"), ("admin_name", "boss"), ("admin_password", "pw")])
        });
        assert!(out.head.contains("Max-Age=0"));
        let after = Request {
            cookie,
            ..get("/admin")
        };
        assert!(web.route(&after, "t").body.contains("name=admin_password"));
    }

    #[test]
    fn the_server_page_makes_admins_and_keeps_the_last_one() {
        let web = web(Some("tok"));
        let id = web.store.sign_in("player", admin_auth::client_digest("pw").as_bytes()).unwrap();
        let script = [("admin_name", "player"), ("admin_password", "pw"), ("tab", "bans")];
        // Not an admin yet: refused on `/admin`.
        assert_eq!(web.route(&post("/admin", &script), "t").status, "403 Forbidden");
        let made = web.route(&post("/hidden", &[("token", "tok"), ("tab", "admins"), ("admin_user", "player")]), "t");
        assert!(made.body.contains("player is an admin now"), "{}", made.body);
        assert!(web.store.is_admin(id));
        assert_eq!(web.route(&post("/admin", &script), "t").status, "200 OK");
        // The last admin stays one.
        let last = web.route(&post("/hidden", &[("token", "tok"), ("tab", "admins"), ("admin_off", "player")]), "t");
        assert!(last.body.contains("is the last admin"), "{}", last.body);
        assert!(web.store.is_admin(id));
        // Banned: not let in.
        web.store.ban_account(id, Ban { until: None, reason: String::new(), told: None });
        assert_eq!(web.route(&post("/admin", &script), "t").status, "403 Forbidden");
    }

    #[test]
    fn the_admin_page_does_not_exist_without_a_token() {
        let web = web(None);
        let request = Request {
            method: "GET".into(),
            path: "/hidden".into(),
            target: "/hidden".into(),
            lang: Lang::En,
            forwarded: String::new(),
            range: String::new(),
            cookie: String::new(),
            encoding: encoding::Encoding::Identity,
            client: Some("127.0.0.1".parse().unwrap()),
            form: Vec::new(),
        };
        assert_eq!(web.route(&request, "t").status, "404 Not Found");
    }

    #[test]
    fn the_language_is_one_of_the_games_twelve() {
        assert_eq!(Lang::pick("uk", "en"), Lang::Uk);
        assert_eq!(Lang::pick("ua", "en"), Lang::Uk, "the launcher's code");
        assert_eq!(Lang::pick("en", "uk"), Lang::En);
        assert_eq!(Lang::pick("de", "uk-UA,uk;q=0.9"), Lang::De);
        assert_eq!(Lang::pick("", "ru-RU,ru"), Lang::Ru);
        assert_eq!(Lang::pick("", "pt-BR,pt;q=0.9,en;q=0.8"), Lang::Pt);
        // The first the site has, as the browser orders them; none: English.
        assert_eq!(Lang::pick("", "fr-FR,fr;q=0.9,pl;q=0.8,en;q=0.7"), Lang::Pl);
        assert_eq!(Lang::pick("xx", "ja,zh"), Lang::En);
        assert_eq!(Lang::pick("", ""), Lang::En);
        for lang in Lang::ALL {
            assert_eq!(Lang::of_code(lang.code()), Some(lang));
            assert_eq!(lang.game() as usize, Lang::ALL.iter().position(|l| *l == lang).unwrap());
        }
        // The header offers every other language, each by its own name.
        let (header, _) = site_header(Lang::Pl, false, None, "/");
        assert!(header.contains("<summary>Polski</summary>"));
        assert!(header.contains("<a href=\"?lang=ru\" lang=ru hreflang=ru>Русский</a>"));
        assert!(!header.contains("hreflang=pl"));
    }

    #[test]
    fn a_test_server_says_so_on_every_page() {
        let plain = page_as(Lang::En, Form::None26, "", false, None).body;
        assert!(plain.contains("<title>Skhid · Survarium 0.26g community server</title>"));
        assert!(!plain.contains("class=badge>"));
        assert!(!plain.contains("Test server."));

        let url = Some("https://skhid.link");
        for form in [Form::InTheGame26("en"), Form::None26] {
            let test = page_as(Lang::En, form, "", true, url).body;
            assert!(test.contains(" TEST server</title>"), "{test}");
            assert!(test.contains("<span class=badge>TEST</span>"));
            assert!(test.contains("<b>Test server.</b>"));
            assert!(test.contains("accounts and progress here can be reset"));
            // The other server is the players', named in the notice and
            // not as the other game version in the header.
            assert!(test.contains(
                "The players' server: <a href=\"https://skhid.link/?lang=en\">skhid.link</a>."
            ));
            assert!(!test.contains(">Survarium 0.21d</a>"));
            assert!(!test.contains(">Survarium 0.26g</a>"));
        }
        let uk = page_as(Lang::Uk, Form::None26, "", true, None).body;
        assert!(uk.contains("<span class=badge>ТЕСТ</span>"));
        assert!(uk.contains("<b>Тестовий сервер.</b>"));
        assert!(!uk.contains("Сервер для гравців:"));
        // A server that is not one links the other version as before.
        let live = page_as(Lang::En, Form::None26, "", false, url).body;
        assert!(live.contains(" <a href=\"https://skhid.link/?lang=en\">Survarium 0.21d</a>"));
    }

    #[test]
    fn every_page_has_the_calculators_fonts() {
        let home = web(None).route(&get("/"), "t").body;
        assert!(home.contains("src: url(\"/damage/fonts/pt-sans-regular.woff2?v="));
        assert!(crate::damage::file("/damage/fonts/pt-sans-regular.woff2").is_some());
    }

    #[test]
    fn the_other_server_is_linked_only_by_a_plain_https_address() {
        assert_eq!(
            other_url(" https://026g.skhid.link/ ").as_deref(),
            Some("https://026g.skhid.link")
        );
        assert_eq!(other_url("http://skhid.link"), None);
        assert_eq!(other_url("https://"), None);
        assert_eq!(other_url("https://a.b/\"><script>"), None);
        assert_eq!(other_url("https://a.b/?x=1"), None);
        assert_eq!(other_server_link(Lang::Uk, "0.26g", None), "");
        assert_eq!(
            other_server_link(Lang::Uk, "0.26g", Some("https://026g.skhid.link")),
            " <a href=\"https://026g.skhid.link/?lang=uk\">Survarium 0.26g</a>"
        );
        // Without the setting the pages are as they were.
        assert!(
            !page(Lang::En, Form::None26, "")
                .body
                .contains("Survarium 0.21d</a>")
        );
    }

    #[test]
    fn a_range_is_read_against_the_file_size() {
        assert_eq!(parse_range("", 100), Some(None));
        assert_eq!(parse_range("bytes=0-", 100), Some(Some((0, 99))));
        assert_eq!(parse_range("bytes=10-19", 100), Some(Some((10, 19))));
        assert_eq!(parse_range("bytes=90-500", 100), Some(Some((90, 99))));
        assert_eq!(parse_range("bytes=-10", 100), Some(Some((90, 99))));
        assert_eq!(parse_range("bytes=100-", 100), None);
        assert_eq!(parse_range("bytes=50-10", 100), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 100), Some(None));
        assert_eq!(parse_range("items=1-2", 100), Some(None));
        assert_eq!(parse_range("bytes=x-y", 100), None);
    }

    #[test]
    fn at_most_five_downloads_run_at_once_and_the_slot_comes_back() {
        let counter = AtomicU32::new(0);
        let mut slots = Vec::new();
        for _ in 0..MAX_DOWNLOADS {
            assert!(counter.fetch_add(1, Ordering::AcqRel) < MAX_DOWNLOADS);
            slots.push(Slot(&counter));
        }
        assert!(counter.fetch_add(1, Ordering::AcqRel) >= MAX_DOWNLOADS);
        counter.fetch_sub(1, Ordering::AcqRel);
        slots.pop();
        assert_eq!(counter.load(Ordering::Acquire), MAX_DOWNLOADS - 1);
        drop(slots);
        assert_eq!(counter.load(Ordering::Acquire), 0);
    }

    /// What `answer` writes to a connection, as a client reads it.
    fn answered(answer: impl FnOnce(&mut TcpStream)) -> Vec<u8> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            let mut got = Vec::new();
            stream.read_to_end(&mut got).unwrap();
            got
        });
        let (mut stream, _) = listener.accept().unwrap();
        answer(&mut stream);
        drop(stream);
        client.join().unwrap()
    }

    #[test]
    fn the_download_is_handed_out_whole_or_in_part_in_its_slots() {
        let dir = std::env::temp_dir().join(format!("srp-web-download-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let download = dir.join("files.zip");
        std::fs::write(&download, b"the archive").unwrap();
        let web = web(None);
        let request = get("/download");
        let whole = answered(|stream| web.download(stream, &request, &download));
        assert_eq!(
            String::from_utf8(whole).unwrap(),
            "HTTP/1.0 200 OK\r\nContent-Type: application/zip\r\n\
             Content-Disposition: attachment; filename=\"files.zip\"\r\n\
             Accept-Ranges: bytes\r\nContent-Length: 11\r\n\
             X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\nthe archive"
        );
        // HEAD: the head alone. A range: that part.
        let head = Request {
            method: "HEAD".into(),
            ..get("/download")
        };
        let answer = answered(|stream| web.download(stream, &head, &download));
        assert!(answer.ends_with(
            b"Content-Length: 11\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
        ));
        let part = Request {
            range: "bytes=4-".into(),
            ..get("/download")
        };
        let answer =
            String::from_utf8(answered(|stream| web.download(stream, &part, &download))).unwrap();
        assert!(
            answer.starts_with("HTTP/1.0 206 Partial Content\r\n"),
            "{answer}"
        );
        assert!(
            answer.contains("Content-Range: bytes 4-10/11\r\n")
                && answer.ends_with("\r\n\r\narchive")
        );
        // No such file, or a folder: not found.
        for path in [&dir.join("gone.zip"), &dir] {
            let answer = answered(|stream| web.download(stream, &request, path));
            assert_eq!(
                answer,
                b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
        assert_eq!(web.downloads.load(Ordering::Acquire), 0);
        // Its slots full: busy, and the slots are left as they were.
        web.downloads.store(MAX_DOWNLOADS, Ordering::Release);
        let answer = answered(|stream| web.download(stream, &request, &download));
        assert!(answer.starts_with(b"HTTP/1.0 503 Service Unavailable\r\nRetry-After: 60\r\n"));
        assert_eq!(web.downloads.load(Ordering::Acquire), MAX_DOWNLOADS);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_home_page_counts_registered_and_online_players() {
        let web = web(None);
        let count = |web: &Web| {
            let body = web
                .route(
                    &Request {
                        method: "GET".into(),
                        path: "/".into(),
                        target: "/".into(),
                        lang: Lang::En,
                        forwarded: String::new(),
                        range: String::new(),
                        cookie: String::new(),
                        encoding: encoding::Encoding::Identity,
                        client: None,
                        form: Vec::new(),
                    },
                    "t",
                )
                .body;
            body.split("<div class=stats>")
                .nth(1)
                .unwrap()
                .split("</div></div>")
                .next()
                .unwrap()
                .replace("</b><span>", " ")
                .replace("</span></div><div><b>", " | ")
                .replace("<div><b>", "")
        };
        assert!(count(&web).starts_with("0 players online | 0 registered"));
        let first = web.store.sign_in("a", b"secret").unwrap();
        web.store.sign_in("b", b"secret").unwrap();
        let session = web.store.create_session(first);
        assert!(web.store.hold(session).is_some());
        let shown = count(&web);
        assert!(shown.contains("| 2 registered"), "{shown}");
    }

    #[test]
    fn forms_decode_and_text_is_escaped() {
        assert_eq!(decode("a+b%20c%3D%26%zz%4"), "a b c=&%zz%4");
        assert_eq!(escape("<b>\"&"), "&lt;b&gt;&quot;&amp;");
        assert_eq!(apply(5, -10), 0);
        assert_eq!(delta("+12"), Some(12));
        assert_eq!(delta("x"), None);
    }
}
