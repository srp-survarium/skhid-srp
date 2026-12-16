//! The site's stats: their page (`/stats`, a tab of its own beside the wiki:
//! a frame its script fills when it is viewed) and the API the script asks,
//! `/api/history/...` (`docs/notes/match_history.md` has every endpoint and
//! its shape): public matches, players, top lists and clans from the match
//! history srp keeps ([`session::v026g::persist::history`]). A request is parsed once into an
//! [`Endpoint`]; every answer is one indexed query of at most
//! [`MatchHistory::MAX_ROWS`] rows (a clan card's members: up to
//! `clans::MAX_MEMBERS`; `player/days`: up to `MAX_DAYS` days; a player's matches by another
//! number than their end: its lines sorted), but the Maps
//! and Modes boards (`plays`): the period's matches added up by map and mode,
//! kept by the history until a match is written ([`MatchHistory::plays`]).

use sha2::Digest as _;
use serde_json::{Value, json};
use std::time::Instant;

use session::{LockExt, SessionStore};
use session::v026g::persist::history::{
    Average, ClanKey, ClanLine, ClanRanking, Counters, Gear, ItemTotals, KitCounts, KitLine, MatchHistory, MatchInfo,
    MatchRanking, MatchSummary, MatchesPage, Named, Order, Outcome, PlayerLine, PlayerRanking,
    Presence, Totals, TotalsKey, WeaponRanking, WeaponTotals, Winner,
};
use session::v026g::replays::{Replays, Status};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::maps;

use crate::icons::{self, IconSet};
use crate::{ContentType, Game, Lang, Response, decode, kits, launcher, modifiers, skills, wiki, words};

/// Where the API is.
pub(crate) const PREFIX: &str = "/api/history/";
/// The ask for a match's replay: the one endpoint that starts work (a
/// conversion), so the web server says how often an address may ask
/// (`Web::replay_ask_allowed`).
pub(crate) const REPLAY: &str = "/api/history/replay";
/// The stats page.
pub(crate) const PATH: &str = "/stats";
/// The Speedruns page: the bot runs, a tab of its own beside the stats.
pub(crate) const SPEEDRUNS_PATH: &str = "/speedruns";
/// The page's policy: the wiki's (`damage::POLICY`), and its script may ask
/// the site for the history's JSON.
pub(crate) const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    script-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; form-action 'self'";
const SCRIPT: &[u8] = include_bytes!("../stats/history.js");
const SCRIPT_PATH: &str = "/stats/history.js";
const STYLE: &str = include_str!("../stats/style.css");
/// The armour set's mark on the doll (the lobby's own, `KitSetBonus`): 0.69d0's helmet over its vest.
const SET_MARK: &[u8] = include_bytes!("../../../flash/lobby_menu/bitmaps/SetBonusMark.png");
pub(crate) const SET_MARK_PATH: &str = "/stats/set-bonus.png";

/// The page's script's address with its version, so it can be kept for good.
fn script_url() -> &'static str {
    static URL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    URL.get_or_init(|| {
        let digest: String = sha2::Sha256::digest(SCRIPT)[..6]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{SCRIPT_PATH}?v={digest}")
    })
}

/// The page's own words in `lang`, by the names its script knows them by
/// (`TEXT` there): the script has no text of its own.
fn page_text(lang: Lang) -> Value {
    // A list, not one `json!`: that many fields are past the macro's depth.
    let words = [
        ("stats", lang.t("Stats")),
        ("player", lang.t("Player")),
        ("clan", lang.t("Clan")),
        ("match", lang.t("Match")),
        ("matches", lang.tc("stats", "Matches")),
        ("find", lang.t("Find")),
        ("playerName", lang.t("Player name")),
        ("clanTag", lang.t("Clan tag")),
        ("matchNumber", lang.t("Match number")),
        ("players", lang.t("Players")),
        ("clans", lang.t("Clans")),
        ("best", lang.t("Best matches")),
        ("latest", lang.t("Latest matches")),
        ("hour", lang.t("Hour")),
        ("day", lang.t("Day")),
        // A sign, no word.
        ("rank", "#".to_owned()),
        ("formerNames", lang.t("Earlier names")),
        ("until", lang.t("until {}")),
        ("level", lang.t("Level")),
        ("experience", lang.t("Experience")),
        ("wins", lang.t("Wins")),
        ("losses", lang.t("Losses")),
        ("winRate", lang.t("Win rate")),
        ("kills", lang.t("Kills")),
        ("deaths", lang.t("Deaths")),
        ("kd", lang.t("K/D")),
        ("killsPerMinute", lang.t("Kills/min")),
        ("experiencePerMinute", lang.t("Experience/min")),
        ("assists", lang.t("Assists")),
        ("score", lang.tc("stats", "Score")),
        ("scoreAvg", lang.t("Avg score")),
        ("headshots", lang.t("Headshots")),
        ("grenadeKills", lang.t("Grenade kills")),
        ("meleeKills", lang.t("Melee kills")),
        ("batteries", lang.t("Batteries")),
        ("captures", lang.t("Captures")),
        ("artefacts", lang.t("Artefacts")),
        ("members", lang.t("Members")),
        ("commander", lang.t("Commander")),
        ("overall", lang.t("Overall")),
        ("inMatches", lang.t("In matches")),
        ("last30", lang.t("Last 30 days")),
        ("ended", lang.t("Ended")),
        ("duration", lang.t("Duration")),
        ("map", lang.t("Map")),
        ("mode", lang.t("Mode")),
        ("result", lang.t("Result")),
        ("place", lang.t("Place")),
        ("team", lang.t("Team")),
        ("points", lang.t("Points")),
        ("win", lang.t("Win")),
        ("loss", lang.t("Loss")),
        ("draw", lang.t("Draw")),
        ("left", lang.t("Left")),
        ("won", lang.t("won")),
        ("older", lang.t("Older matches")),
        ("morePlayers", lang.t("More players")),
        ("moreMatches", lang.t("More matches")),
        ("hours", lang.t("Hours played")),
        ("replay", lang.t("Replay")),
        ("replayPreparing", lang.t("Preparing…")),
        ("replayFile", lang.t("Download")),
        ("today", lang.t("Daily leaders")),
        ("allTime", lang.t("All time")),
        ("shots", lang.t("Shots fired")),
        ("accuracy", lang.t("Accuracy")),
        ("weapons", lang.t("Weapons")),
        ("skills", lang.t("Skills")),
        ("equipment", lang.t("Equipment")),
        // The lobby's own word.
        ("ammo", modifiers::text(lang, "st_filter_ammo")),
        ("emptyKit", lang.t("Nothing in this kit.")),
        ("weapon", lang.t("Weapon")),
        ("armour", lang.t("Armour")),
        ("kit", lang.t("Kit")),
        ("setBonusTotal", lang.t("Set bonus (total)")),
        ("setMark", SET_MARK_PATH.into()),
        ("favourites", lang.t("Favourite equipment")),
        ("accuracyNote", lang.t("1000+ shots")),
        ("averageNote", lang.t("5+ matches")),
        ("headshotRate", lang.t("HS %")),
        ("avgDistance", lang.t("Avg distance")),
        ("wallKills", lang.t("Through walls")),
        ("wallKillRate", lang.t("Walls %")),
        ("ricochetKills", lang.t("Ricochets")),
        ("noWeapons", lang.t("No weapons counted yet.")),
        ("noMatches", lang.t("No public matches yet.")),
        ("noPlayer", lang.t("No player with public matches named “{}”.")),
        ("noPlayerId", lang.t("No player with the id {} has public matches.")),
        ("noClan", lang.t("No clan tagged [{}].")),
        ("noMatch", lang.t("No public match {}.")),
        ("noHistory", lang.t("This server keeps no match history.")),
        ("failed", lang.t("Could not load the stats. Reload the page.")),
        ("nobody", lang.t("Nobody yet.")),
        // The Maps and Modes boards.
        ("maps", lang.t("Maps")),
        ("modes", lang.t("Modes")),
        ("last7", lang.t("Last 7 days")),
        ("last24", lang.t("Last 24 hours")),
        ("avgLength", lang.t("Avg length")),
        ("sides", lang.t("Sides")),
        ("noResult", lang.t("No result")),
        ("weathers", lang.t("Weathers")),
        ("variants", lang.t("Variants")),
        ("share", lang.t("Share")),
        ("trend", lang.t("Trend")),
        ("perHour", lang.t("by hour")),
        ("perDay", lang.t("by day")),
        ("perWeek", lang.t("by week")),
        ("mostPlayed", lang.t("Most played maps and modes")),
    ];
    let mut text: serde_json::Map<String, Value> = words
        .into_iter()
        .map(|(name, word)| (name.to_owned(), Value::String(word)))
        .collect();
    text.insert(
        "replayNo".to_owned(),
        json!({
            "incompatible": lang.t("Recorded by an older game version"),
            "busy": lang.t("Busy, try again in a minute"),
            "other": lang.t("No replay"),
        }),
    );
    Value::Object(text)
}

pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        SCRIPT_PATH => Some(("text/javascript; charset=utf-8", SCRIPT)),
        SET_MARK_PATH => Some(("image/png", SET_MARK)),
        _ => None,
    }
}

/// The page's frame under `header`, in the wiki's look. Its script fills it,
/// as the address says: a player (`?id=<account>`, or `?player=<name>`), a match
/// (`?match=<number>`), a clan (`?clan=<tag>`), else the leaderboards.
/// A player's page (the request's `query` asks for one) carries the wiki's
/// skill trees ([`skills::trees`]) for its Skills tab.
pub(crate) fn page(lang: Lang, header: &str, query: &str) -> Response {
    let stats = lang.t("Stats");
    let query = Query::of(query);
    let trees = if query.text("id").or(query.text("player")).is_some() {
        format!(
            "<template id=stats-skills>{}</template>",
            skills::trees(lang)
        )
    } else {
        String::new()
    };
    let body = frame(lang, PATH, &stats, None, &page_text(lang), &trees);
    wiki::framed(lang, &stats, &lang.t("Skhid"), header, &body)
}

/// A page's body in the stats' look, the stats' script filling it: the way
/// back to `home` (shown on a page under it), `title`, the
/// script's `view` (`None`: the stats), its words, and `more`.
fn frame(
    lang: Lang,
    home: &str,
    title: &str,
    view: Option<&str>,
    text: &Value,
    more: &str,
) -> String {
    format!(
        "<style>{STYLE}</style>\
         <p class=breadcrumb><a href=\"{home}?lang={code}\">{title}</a><span id=stats-crumb></span></p>\
         <div class=wiki-heading><div><h1 id=stats-title>{title}</h1></div></div>\
         <div id=stats data-locale={locale}{view}><noscript><p class=wiki-intro>{noscript}</p></noscript></div>\
         <script type=application/json id=stats-text>{text}</script>{more}\
         <script src=\"{}\"></script>",
        script_url(),
        // The words' language, for the numbers and dates beside them.
        locale = match lang {
            _ if !words::has(lang) => "en",
            // Its words are Latin; `sr` alone is Cyrillic.
            Lang::Sr => "sr-Latn",
            _ => lang.code(),
        },
        view = view.map_or_else(String::new, |view| format!(" data-view={view}")),
        // Data, not markup: no `<` of a text ends the element.
        text = text.to_string().replace('<', "\\u003c"),
        code = lang.code(),
        noscript = lang.t("The stats need JavaScript."),
    )
}

/// The Speedruns page ([`SPEEDRUNS_PATH`], a tab of its own): the bot runs
/// ([`runs`]), drawn by the stats' script with the stats' words and its own.
pub(crate) fn speedruns_page(lang: Lang, header: &str) -> Response {
    let title = lang.t("Speedruns · Bot matches");
    let mut text = page_text(lang);
    if let Value::Object(text) = &mut text {
        let words = [
            ("speedruns", title.clone()),
            ("solo", lang.t("Solo")),
            ("fastest", lang.t("Fastest win")),
            ("mostKills", lang.t("Most kills")),
            ("time", lang.t("Time")),
            ("side", lang.tc("team", "Side")),
            ("teamSize", lang.t("Team size")),
            ("party", lang.t("Party")),
            ("revision", lang.t("Revision")),
            ("allRevisions", lang.t("All revisions")),
            ("allSizes", lang.t("All sizes")),
            ("equipment", lang.t("Equipment level")),
            ("date", lang.t("Date")),
            ("noRuns", lang.t("No runs yet.")),
            ("held", lang.t("held {}")),
            ("newRecord", lang.tc("record", "new")),
        ];
        text.extend(words.map(|(name, word)| (name.to_owned(), Value::String(word))));
    }
    let body = frame(
        lang,
        SPEEDRUNS_PATH,
        &title,
        Some("speedruns"),
        &text,
        "",
    );
    wiki::framed(lang, &title, &lang.t("Skhid"), header, &body)
}

/// A page's length when the request names none.
const PAGE: usize = 15;
/// The days a player's days cover when the request names none, and at most.
const DAYS: u64 = 30;
const MAX_DAYS: u64 = 90;
/// How many lines the best single-match scores have.
const BEST: usize = 20;
/// How many weapons and armour pieces a player's favourites list when the
/// request names no limit.
const FAVOURITES: usize = 10;
/// How many of the names a player left its card lists, the last left first.
const FORMER_NAMES: usize = MatchHistory::MAX_ROWS;
/// What a leaders' list ranks a player's day by.
type Leading = fn(&Totals) -> u64;
/// The day's leaders' lists: each its name and what it ranks by, most first
/// (ties: the older account), of those above 0.
const LEADERS: [(&str, Leading); 5] = [
    ("kills", |totals| totals.kills),
    ("assists", |totals| totals.counters.assists),
    ("score", |totals| totals.score),
    ("wins", |totals| totals.wins),
    ("played_s", |totals| totals.played_ms / 1000),
];
/// How many players a leaders' list names when the request names no limit.
const LEADERS_EACH: usize = 5;
const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;

/// A page of a list: the matches before a match number (all with `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Page {
    before: Option<u64>,
    limit: usize,
}

/// How a player is named.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PlayerKey {
    Id(u32),
    Name(String),
}

/// How a clan is named.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ClanName {
    Id(u32),
    Tag(String),
}

/// The best scores' period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Period {
    Hour,
    Day,
}

impl Period {
    fn seconds(self) -> u64 {
        match self {
            Self::Hour => HOUR,
            Self::Day => DAY,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
        }
    }
}

/// A request of the API, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Endpoint {
    Player(PlayerKey),
    PlayerMatches {
        account_id: u32,
        page: MatchesPage,
    },
    PlayerDays {
        account_id: u32,
        days: u64,
    },
    PlayerEquipment {
        account_id: u32,
        limit: usize,
    },
    /// The kits as the game's "Information about the player" window shows
    /// them ([`crate::kits`]).
    PlayerKits(u32),
    PlayerWeapons {
        account_id: u32,
        by: WeaponRanking,
        order: Order,
        limit: usize,
    },
    Matches {
        page: Page,
        clan: Option<u32>,
    },
    Match(u64),
    Replay(u64),
    Top {
        by: PlayerRanking,
        order: Order,
        after: usize,
        limit: usize,
    },
    Best(Period),
    Today {
        limit: usize,
    },
    AllTime,
    Clans {
        by: ClanRanking,
        order: Order,
        limit: usize,
    },
    Clan(ClanName),
    /// The Maps board: the counted matches of the span by map and mode.
    Maps(plays::Span),
    /// The Modes board: by mode, with each mode's trend, and the most
    /// played map + mode pairs.
    Modes(plays::Span),
    /// The Speedruns page: every bot map's fastest wins and most kills.
    BotRuns(runs::Filter),
}

/// Why a request is not answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    BadRequest,
    NotFound,
    /// srp keeps no database (`SRP_DB=off`).
    NoHistory,
    /// The database refused; logged.
    Failed,
}

impl Refusal {
    fn response(self) -> Response {
        let (status, error) = match self {
            Self::BadRequest => ("400 Bad Request", "bad request"),
            Self::NotFound => ("404 Not Found", "not found"),
            Self::NoHistory => ("503 Service Unavailable", "no history"),
            Self::Failed => ("500 Internal Server Error", "failed"),
        };
        Response {
            status,
            content_type: ContentType::Json,
            body: json!({ "error": error }).to_string(),
        }
    }
}

/// The answer to an address that asks for replays too often.
pub(crate) fn too_many() -> Response {
    Response {
        status: "429 Too Many Requests",
        content_type: ContentType::Json,
        body: json!({ "error": "too many" }).to_string(),
    }
}

impl From<session::persist::PersistError> for Refusal {
    fn from(error: session::persist::PersistError) -> Self {
        log::error!("history: {error}");
        Self::Failed
    }
}

/// The request's parameters, decoded.
struct Query(Vec<(String, String)>);

impl Query {
    fn of(query: &str) -> Self {
        Self(
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(key, value)| (decode(key), decode(value)))
                .collect(),
        )
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// A number parameter: `None` without it, a refusal when it is no
    /// number.
    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>, Refusal> {
        self.text(name)
            .map(|text| text.parse().map_err(|_| Refusal::BadRequest))
            .transpose()
    }

    fn required<T: std::str::FromStr>(&self, name: &str) -> Result<T, Refusal> {
        self.number(name)?.ok_or(Refusal::BadRequest)
    }

    /// `limit`, 1 to [`MatchHistory::MAX_ROWS`].
    fn limit(&self, default: usize) -> Result<usize, Refusal> {
        match self.number::<usize>("limit")? {
            None => Ok(default),
            Some(limit) if (1..=MatchHistory::MAX_ROWS).contains(&limit) => Ok(limit),
            Some(_) => Err(Refusal::BadRequest),
        }
    }

    /// `order`: `desc` (the largest first, the default) or `asc`.
    fn order(&self) -> Result<Order, Refusal> {
        match self.text("order") {
            None | Some("desc") => Ok(Order::Descending),
            Some("asc") => Ok(Order::Ascending),
            Some(_) => Err(Refusal::BadRequest),
        }
    }

    /// `after`: how many of the list come before the page, 0 (the default) to
    /// [`MatchHistory::MAX_AFTER`].
    fn after(&self) -> Result<usize, Refusal> {
        match self.number::<usize>("after")? {
            None => Ok(0),
            Some(after) if after <= MatchHistory::MAX_AFTER => Ok(after),
            Some(_) => Err(Refusal::BadRequest),
        }
    }

    /// The Maps and Modes boards' `period`: `day`, `week`, `month` or
    /// `all` (the default).
    fn span(&self) -> Result<plays::Span, Refusal> {
        plays::Span::parse(self.text("period")).ok_or(Refusal::BadRequest)
    }

    fn page(&self) -> Result<Page, Refusal> {
        Ok(Page {
            before: self.number("before")?,
            limit: self.limit(PAGE)?,
        })
    }
}

fn totals_key(text: &str) -> Option<TotalsKey> {
    Some(match text {
        "matches" => TotalsKey::Matches,
        "wins" => TotalsKey::Wins,
        "kills" => TotalsKey::Kills,
        _ => return None,
    })
}

fn totals_key_name(key: TotalsKey) -> &'static str {
    match key {
        TotalsKey::Matches => "matches",
        TotalsKey::Wins => "wins",
        TotalsKey::Kills => "kills",
    }
}

/// What a player's weapons sort by, as `by` names it.
const WEAPON_RANKINGS: [(&str, WeaponRanking); 10] = [
    ("kills", WeaponRanking::Kills),
    ("kd", WeaponRanking::Kd),
    ("kills_per_minute", WeaponRanking::KillsPerMinute),
    ("headshot_rate", WeaponRanking::HeadshotRate),
    ("accuracy", WeaponRanking::Accuracy),
    ("kill_distance", WeaponRanking::KillDistance),
    ("wall_kills", WeaponRanking::WallKills),
    ("wall_kill_rate", WeaponRanking::WallKillRate),
    ("ricochet_kills", WeaponRanking::RicochetKills),
    ("held", WeaponRanking::Held),
];

/// What the clans' list sorts by, as `by` names it; the first when it names none.
const CLAN_RANKINGS: [(&str, ClanRanking); 9] = [
    ("matches", ClanRanking::Totals(TotalsKey::Matches)),
    ("level", ClanRanking::Level),
    ("members", ClanRanking::Members),
    ("wins", ClanRanking::Totals(TotalsKey::Wins)),
    ("win_rate", ClanRanking::Average(Average::WinRate)),
    ("kills", ClanRanking::Totals(TotalsKey::Kills)),
    ("kd", ClanRanking::Average(Average::Kd)),
    ("score_avg", ClanRanking::Average(Average::ScoreAvg)),
    ("headshot_rate", ClanRanking::Average(Average::HeadshotRate)),
];

/// What a player's matches sort by, as `by` names it.
const MATCH_RANKINGS: [(&str, MatchRanking); 10] = [
    ("ended", MatchRanking::Ended),
    ("level", MatchRanking::Level),
    ("place", MatchRanking::Place),
    ("score", MatchRanking::Score),
    ("kills", MatchRanking::Kills),
    ("deaths", MatchRanking::Deaths),
    ("kd", MatchRanking::Kd),
    ("accuracy", MatchRanking::Accuracy),
    ("assists", MatchRanking::Assists),
    ("headshot_rate", MatchRanking::HeadshotRate),
];

/// Which end of a list comes first, as `order` names it.
fn order_name(order: Order) -> &'static str {
    match order {
        Order::Descending => "desc",
        Order::Ascending => "asc",
    }
}

fn ranking_name(by: PlayerRanking) -> &'static str {
    match by {
        PlayerRanking::Totals(key) => totals_key_name(key),
        PlayerRanking::Accuracy => "accuracy",
        PlayerRanking::ScoreAvg => "score_avg",
        PlayerRanking::WinRate => "win_rate",
        PlayerRanking::Kd => "kd",
        PlayerRanking::HeadshotRate => "headshot_rate",
        PlayerRanking::WallKillRate => "wall_kill_rate",
    }
}

impl Endpoint {
    /// The request at `path` (under [`PREFIX`]) with `query`.
    fn parse(path: &str, query: &str) -> Result<Self, Refusal> {
        let query = Query::of(query);
        let name = path.strip_prefix(PREFIX).ok_or(Refusal::NotFound)?;
        Ok(match name {
            "player" => match (query.number("id")?, query.text("name")) {
                (Some(id), _) => Self::Player(PlayerKey::Id(id)),
                (None, Some(name)) if !name.trim().is_empty() => {
                    Self::Player(PlayerKey::Name(name.trim().to_owned()))
                }
                _ => return Err(Refusal::BadRequest),
            },
            "player/matches" => Self::PlayerMatches {
                account_id: query.required("id")?,
                page: MatchesPage {
                    by: match query.text("by") {
                        None => MatchRanking::Ended,
                        Some(text) => {
                            MATCH_RANKINGS
                                .iter()
                                .find(|(name, _)| *name == text)
                                .ok_or(Refusal::BadRequest)?
                                .1
                        }
                    },
                    order: query.order()?,
                    after: query.after()?,
                    limit: query.limit(PAGE)?,
                },
            },
            "player/days" => Self::PlayerDays {
                account_id: query.required("id")?,
                days: match query.number("days")? {
                    None => DAYS,
                    Some(days) if (1..=MAX_DAYS).contains(&days) => days,
                    Some(_) => return Err(Refusal::BadRequest),
                },
            },
            "player/equipment" => Self::PlayerEquipment {
                account_id: query.required("id")?,
                limit: query.limit(FAVOURITES)?,
            },
            "player/kits" => Self::PlayerKits(query.required("id")?),
            "player/weapons" => Self::PlayerWeapons {
                account_id: query.required("id")?,
                by: match query.text("by") {
                    None => WeaponRanking::Kills,
                    Some(text) => {
                        WEAPON_RANKINGS
                            .iter()
                            .find(|(name, _)| *name == text)
                            .ok_or(Refusal::BadRequest)?
                            .1
                    }
                },
                order: query.order()?,
                limit: query.limit(MatchHistory::MAX_ROWS)?,
            },
            "matches" => Self::Matches {
                page: query.page()?,
                clan: query.number("clan")?,
            },
            "match" => Self::Match(query.required("id")?),
            "replay" => Self::Replay(query.required("id")?),
            "top" => Self::Top {
                by: match query.text("by") {
                    None => PlayerRanking::Totals(TotalsKey::Matches),
                    Some("accuracy") => PlayerRanking::Accuracy,
                    Some("score_avg") => PlayerRanking::ScoreAvg,
                    Some("win_rate") => PlayerRanking::WinRate,
                    Some("kd") => PlayerRanking::Kd,
                    Some("headshot_rate") => PlayerRanking::HeadshotRate,
                    Some("wall_kill_rate") => PlayerRanking::WallKillRate,
                    Some(text) => {
                        PlayerRanking::Totals(totals_key(text).ok_or(Refusal::BadRequest)?)
                    }
                },
                order: query.order()?,
                after: query.after()?,
                limit: query.limit(MatchHistory::MAX_ROWS)?,
            },
            "best" => Self::Best(match query.text("period") {
                None | Some("day") => Period::Day,
                Some("hour") => Period::Hour,
                Some(_) => return Err(Refusal::BadRequest),
            }),
            "today" => Self::Today {
                limit: query.limit(LEADERS_EACH)?,
            },
            "totals" => Self::AllTime,
            "clans" => Self::Clans {
                by: match query.text("by") {
                    None => CLAN_RANKINGS[0].1,
                    Some(text) => {
                        CLAN_RANKINGS
                            .iter()
                            .find(|(name, _)| *name == text)
                            .ok_or(Refusal::BadRequest)?
                            .1
                    }
                },
                order: query.order()?,
                limit: query.limit(MatchHistory::MAX_ROWS)?,
            },
            "clan" => match (query.number("id")?, query.text("tag")) {
                (Some(id), _) => Self::Clan(ClanName::Id(id)),
                (None, Some(tag)) if !tag.trim().is_empty() => {
                    Self::Clan(ClanName::Tag(tag.trim().to_owned()))
                }
                _ => return Err(Refusal::BadRequest),
            },
            "maps" => Self::Maps(query.span()?),
            "modes" => Self::Modes(query.span()?),
            "bot-runs" => Self::BotRuns(runs::Filter {
                runners: runs::Runners::parse(query.text("runners")).ok_or(Refusal::BadRequest)?,
                revision: query.number("revision")?,
                team_size: query.number("team_size")?,
            }),
            _ => return Err(Refusal::NotFound),
        })
    }
}

/// The answer to `GET <path>?<query>` (`path` under [`PREFIX`]).
pub(crate) fn response(
    path: &str,
    query: &str,
    lang: Lang,
    store: &SessionStore,
    game: &Game,
    now: u64,
) -> Response {
    let answer = Endpoint::parse(path, query).and_then(|endpoint| {
        let history = game.accounts.history().ok_or(Refusal::NoHistory)?;
        let banned = |account_id: u32| store.account_ban(account_id).is_some();
        let kits_of = |account_id: u32| {
            let account = game.accounts.get(account_id)?;
            Some(kits::kits(&account.locked(), lang))
        };
        let rooms = game.pools.room_order();
        answer(
            &endpoint,
            history,
            game.replays.as_deref(),
            &banned,
            &kits_of,
            rooms,
            lang,
            now,
        )
    });
    match answer {
        Ok(body) => Response {
            status: "200 OK",
            content_type: ContentType::Json,
            body: body.to_string(),
        },
        Err(refusal) => refusal.response(),
    }
}

#[allow(clippy::too_many_arguments)]
fn answer(
    endpoint: &Endpoint,
    history: &MatchHistory,
    replays: Option<&Replays>,
    banned: &dyn Fn(u32) -> bool,
    // A player's kits now ([`crate::kits`]); `None` for no such account.
    kits_now: &dyn Fn(u32) -> Option<Value>,
    // The rooms' create window's maps in its order: the Maps board's.
    rooms: &[maps::MapId],
    lang: Lang,
    now: u64,
) -> Result<Value, Refusal> {
    Ok(match endpoint {
        Endpoint::Player(key) => {
            let account_id = match key {
                PlayerKey::Id(id) => *id,
                PlayerKey::Name(name) => history.account_by_name(name)?.ok_or(Refusal::NotFound)?,
            };
            let card = history.player(account_id)?.ok_or(Refusal::NotFound)?;
            let names: Vec<Value> = history
                .former_names(account_id, FORMER_NAMES)?
                .iter()
                .map(|former| json!({ "name": former.name, "until": former.until }))
                .collect();
            json!({
                "player": named(&card.player),
                "names": names,
                "level": card.level,
                "experience": card.experience,
                "skills": card.skills,
                "totals": totals(&card.totals),
            })
        }
        Endpoint::PlayerMatches { account_id, page } => {
            let rows = history.player_matches(*account_id, *page)?;
            // The `after` of the page after a full one.
            let next = Some(page.after + rows.len())
                .filter(|after| rows.len() == page.limit && *after <= MatchHistory::MAX_AFTER);
            let matches: Vec<Value> = rows
                .iter()
                .map(|played| {
                    let mut value = match_summary(&played.summary, lang);
                    extend(&mut value, line_fields(&played.line));
                    extend(&mut value, json!({ "kits": kits(&played.kits, lang) }));
                    value
                })
                .collect();
            let by = MATCH_RANKINGS
                .iter()
                .find(|(_, ranking)| *ranking == page.by)
                .map(|(name, _)| *name);
            json!({
                "by": by,
                "order": order_name(page.order),
                "matches": matches,
                "next": next,
            })
        }
        Endpoint::PlayerEquipment { account_id, limit } => {
            // An item the game data no longer has (a retired copy, still in older matches'
            // kits) has no name to show: left out, the next one in its place.
            let favourites = history.favourites(*account_id, MatchHistory::MAX_ROWS)?;
            let dictionary = Dictionary::shared();
            let list = |items: &[ItemTotals]| -> Vec<Value> {
                items
                    .iter()
                    .filter(|item| dictionary.item(item.dict_id).is_some())
                    .take(*limit)
                    .map(|item| {
                        let mut value = item_ref(item.dict_id, lang);
                        extend(&mut value, json!({ "matches": item.matches }));
                        value
                    })
                    .collect()
            };
            json!({
                "weapons": list(&favourites.weapons),
                "armour": list(&favourites.armour),
            })
        }
        // Of a player the site shows (one with a public match), as the
        // game shows anyone's.
        Endpoint::PlayerKits(account_id) => {
            history.player(*account_id)?.ok_or(Refusal::NotFound)?;
            kits_now(*account_id).ok_or(Refusal::NotFound)?
        }
        Endpoint::PlayerWeapons {
            account_id,
            by,
            order,
            limit,
        } => {
            let weapons: Vec<Value> = history
                .player_weapons(*account_id, *by, *order, *limit)?
                .iter()
                .map(|totals| weapon(totals, lang))
                .collect();
            let by = WEAPON_RANKINGS
                .iter()
                .find(|(_, ranking)| ranking == by)
                .map(|(name, _)| *name);
            json!({ "by": by, "order": order_name(*order), "weapons": weapons })
        }
        Endpoint::PlayerDays { account_id, days } => {
            let today = now - now % DAY;
            let since = today.saturating_sub((days - 1) * DAY);
            let days: Vec<Value> = history
                .player_days(*account_id, since)?
                .into_iter()
                .map(|(day, sum)| {
                    let mut value = json!({ "day": day });
                    extend(&mut value, totals(&sum));
                    value
                })
                .collect();
            json!({ "days": days })
        }
        Endpoint::Matches { page, clan } => {
            let rows = history.matches(page.before, page.limit, *clan)?;
            let next = next(page, rows.iter().map(|summary| summary.id));
            let matches: Vec<Value> = rows.iter().map(|row| match_summary(row, lang)).collect();
            json!({ "matches": matches, "next": next })
        }
        Endpoint::Match(id) => {
            let (summary, players) = history.game_match(*id)?.ok_or(Refusal::NotFound)?;
            let players: Vec<Value> = players
                .iter()
                .map(|player| {
                    let mut value =
                        json!({ "player": named(&player.player), "level": player.level });
                    extend(&mut value, line_fields(&player.line));
                    extend(&mut value, json!({ "kits": kits(&player.kits, lang) }));
                    value
                })
                .collect();
            // Whether the page offers its replay: one made, or a recording
            // to make it from.
            let replay = replays.is_some_and(|replays| {
                replays.has_recording(summary.replay_id.match_id(), Instant::now())
            });
            json!({ "match": match_summary(&summary, lang), "players": players, "replay": replay })
        }
        Endpoint::Replay(id) => {
            let (summary, _) = history.game_match(*id)?.ok_or(Refusal::NotFound)?;
            let asked = match replays {
                Some(replays) => replays.ask_for_site(summary.replay_id.match_id(), Instant::now()),
                None => return Ok(json!({ "status": Status::Off.word() })),
            };
            let mut value = json!({ "status": asked.status.word() });
            if asked.status == Status::Preparing {
                extend(&mut value, json!({ "place": asked.place }));
            }
            if let Some(ready) = &asked.ready {
                extend(
                    &mut value,
                    json!({
                        "url": format!("/replays/{}", ready.token),
                        "size": ready.size,
                        "sha256": ready.sha256,
                    }),
                );
            }
            value
        }
        Endpoint::Top {
            by,
            order,
            after,
            limit,
        } => {
            let page = history.top(*by, *order, *after, *limit, &|account_id| {
                !banned(account_id)
            })?;
            let players: Vec<Value> = page
                .players
                .iter()
                .map(|top| {
                    json!({
                        "player": named(&top.player),
                        "level": top.level,
                        "wall_kill_rate": top.wall_kill_rate,
                        "totals": totals(&top.totals),
                    })
                })
                .collect();
            json!({
                "by": ranking_name(*by),
                "order": order_name(*order),
                "after": after,
                "more": page.more,
                "players": players,
            })
        }
        Endpoint::Best(period) => {
            let rows: Vec<Value> = history
                .best(now.saturating_sub(period.seconds()), BEST, &|account_id| {
                    !banned(account_id)
                })?
                .iter()
                .map(|best| {
                    let mut value = json!({
                        "player": named(&best.player),
                        "match": best.summary.id,
                        "ended_at": best.summary.info.ended_at,
                        "level": EquipmentLevel::from_match(best.summary.info.match_level).number(),
                        "score": best.line.score,
                        "kills": best.line.kills,
                        "deaths": best.line.deaths,
                    });
                    extend(&mut value, played(&best.summary.info, lang));
                    value
                })
                .collect();
            json!({ "period": period.name(), "rows": rows })
        }
        Endpoint::Today { limit } => {
            let today = now - now % DAY;
            let all = history.totals_since(today, &|account_id| !banned(account_id))?;
            let mut leaders = serde_json::Map::new();
            for (name, of) in LEADERS {
                let mut ranked: Vec<&(Named, Totals)> =
                    all.iter().filter(|(_, totals)| of(totals) > 0).collect();
                ranked.sort_by_key(|(player, totals)| {
                    (std::cmp::Reverse(of(totals)), player.account_id)
                });
                let rows: Vec<Value> = ranked
                    .iter()
                    .take(*limit)
                    .map(|(player, totals)| json!({ "player": named(player), "value": of(totals) }))
                    .collect();
                leaders.insert(name.to_owned(), Value::Array(rows));
            }
            json!({ "since": today, "leaders": leaders })
        }
        Endpoint::AllTime => {
            let all = history.all_time()?;
            let counters = &all.totals.counters;
            json!({
                "players": all.players,
                "matches": all.matches,
                "kills": all.totals.kills,
                "assists": counters.assists,
                "shots": counters.shots,
                "hits": counters.hits,
                "accuracy": accuracy(counters.shots, counters.hits),
                "played_s": all.totals.played_ms / 1000,
            })
        }
        Endpoint::Clans { by, order, limit } => {
            let clans: Vec<Value> = history
                .clans(*by, *order, *limit)?
                .iter()
                .map(clan_line)
                .collect();
            let by = CLAN_RANKINGS
                .iter()
                .find(|(_, ranking)| ranking == by)
                .map(|(name, _)| *name);
            json!({ "by": by, "order": order_name(*order), "clans": clans })
        }
        Endpoint::Clan(name) => {
            let key = match name {
                ClanName::Id(id) => ClanKey::Id(*id),
                ClanName::Tag(tag) => ClanKey::Tag(tag),
            };
            let card = history.clan(key)?.ok_or(Refusal::NotFound)?;
            let members: Vec<Value> = card
                .members
                .iter()
                .map(|member| {
                    json!({
                        "player": named(&member.player),
                        "commander": member.commander,
                        "level": member.level,
                        "totals": totals(&member.totals),
                    })
                })
                .collect();
            json!({
                "clan": {
                    "id": card.clan.id,
                    "name": card.clan.name,
                    "tag": card.clan.tag,
                    "level": card.clan.level,
                    "members": card.clan.members,
                    "leader": card.leader.as_ref().map(named),
                },
                "totals": totals(&card.clan.totals),
                "members": members,
            })
        }
        // Kept by the history until a match is written (`MatchHistory::plays`).
        Endpoint::Maps(span) => plays::maps(
            &*history.plays(span.window(now))?,
            *span,
            lang,
            &plays::Atlas::shared(),
            rooms,
        ),
        Endpoint::Modes(span) => plays::modes(
            &*history.plays(span.window(now))?,
            *span,
            now,
            lang,
            &plays::Atlas::shared(),
        ),
        Endpoint::BotRuns(filter) => runs::answer(
            &history.bot_runs()?,
            filter,
            &|account_id| !banned(account_id),
            lang,
        ),
    })
}

/// The `before` of the page after a full one; `None` after a short one.
fn next(page: &Page, ids: impl Iterator<Item = u64>) -> Option<u64> {
    let ids: Vec<u64> = ids.collect();
    (ids.len() == page.limit)
        .then(|| ids.last().copied())
        .flatten()
}

/// Adds `more`'s fields to `value` (both objects).
fn extend(value: &mut Value, more: Value) {
    if let (Value::Object(value), Value::Object(more)) = (value, more) {
        value.extend(more);
    }
}

fn round(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

fn named(player: &Named) -> Value {
    json!({
        "id": player.account_id,
        "name": player.name,
        "clan": player.clan.as_ref().map(|clan| json!({ "id": clan.id, "tag": clan.tag })),
    })
}

fn kd(kills: u64, deaths: u64) -> f64 {
    round(kills as f64 / deaths.max(1) as f64, 2)
}

/// `count` a minute of `ms`, to `places` decimals; `None` without a
/// millisecond (the weapons' `kills_per_minute`, the totals' rates).
fn per_minute(count: u64, ms: u64, places: i32) -> Option<f64> {
    (ms > 0).then(|| round(count as f64 * 60_000.0 / ms as f64, places))
}

/// Hits by shots, three decimals; 0 with no shot.
fn accuracy(shots: u64, hits: u64) -> f64 {
    if shots == 0 {
        0.0
    } else {
        round(hits as f64 / shots as f64, 3)
    }
}

fn counters(counters: &Counters) -> Value {
    json!({
        "assists": counters.assists,
        "headshots": counters.headshots,
        "grenade_kills": counters.grenade_kills,
        "melee_kills": counters.melee_kills,
        "batteries": counters.batteries,
        "captures": counters.capture_hundredths as f64 / 100.0,
        "artefacts": counters.artefacts,
        "shots": counters.shots,
        "hits": counters.hits,
        "accuracy": accuracy(counters.shots, counters.hits),
    })
}

/// A kit's counters of one match: a kit's, never one item's.
fn kit_counts(counts: &KitCounts) -> Value {
    json!({
        "kills": counts.kills,
        "headshots": counts.headshots,
        "shots": counts.shots,
        "hits": counts.hits,
        "accuracy": accuracy(counts.shots, counts.hits),
    })
}

/// An item by its dict id, with its items_dict name (`key`: the wiki's
/// pages open an item by it) and its name in `lang`, from the game data;
/// both `null` for an item the game data no longer has.
fn item_ref(dict_id: u16, lang: Lang) -> Value {
    let item = Dictionary::shared().item(dict_id);
    json!({
        "id": dict_id,
        "key": item.map(|item| item.name.as_str()),
        "name": item.map(|_| modifiers::item_name(lang, dict_id)),
        "icon": item.and_then(|item| icons::url(IconSet::Item, &item.name)),
    })
}

/// A weapon of a player's counted public matches, as the games counted it
/// (exe patch 165): the item, the matches it was counted in, and what was
/// done with it. `deaths` are the player's with it in the hands (`kd` is by
/// them); `kills_per_minute` is by the time in the hands (`null` never
/// held); `damage` is in enemies' whole pain pools; `kill_distance_m` is the
/// kills' average (`null` without a kill).
fn weapon(totals: &WeaponTotals, lang: Lang) -> Value {
    let counts = &totals.counts;
    let metres = |decimetres: u64, kills: u64| round(decimetres as f64 / 10.0 / kills as f64, 1);
    let mut value = item_ref(totals.dict_id, lang);
    extend(
        &mut value,
        json!({
            "matches": totals.matches,
            "kills": counts.kills,
            "deaths": counts.deaths,
            "kd": kd(counts.kills, counts.deaths),
            "kills_per_minute": per_minute(counts.kills, counts.held_ms, 2),
            "headshots": counts.headshots,
            "wall_kills": counts.wall_kills,
            "ricochet_kills": counts.ricochet_kills,
            "shots": counts.shots,
            "hits": counts.hits,
            "accuracy": accuracy(counts.shots, counts.hits),
            "damage": round(counts.damage as f64 / 10_000.0, 1),
            "kill_distance_m": (counts.kills > 0)
                .then(|| metres(counts.kill_distance_dm, counts.kills)),
            "longest_kill_m": metres(counts.longest_kill_dm, 1),
            "held_s": counts.held_ms / 1000,
        }),
    );
    value
}

/// The kits a player used in a match: each its place, its counters, and
/// its weapons and armour by slot.
fn kits(kits: &[KitLine], lang: Lang) -> Vec<Value> {
    kits.iter()
        .map(|kit| {
            let of = |gear: Gear| -> Vec<Value> {
                kit.items
                    .iter()
                    .filter(|item| item.slot.gear() == gear)
                    .map(|item| {
                        let mut value = json!({ "slot": item.slot.number() });
                        extend(&mut value, item_ref(item.dict_id, lang));
                        value
                    })
                    .collect()
            };
            let mut value = json!({
                "kit": kit.kit,
                "weapons": of(Gear::Weapon),
                "armour": of(Gear::Armour),
            });
            extend(&mut value, kit_counts(&kit.counts));
            value
        })
        .collect()
}

/// Matches added up: `matches` every one, `mixed_matches` those against bots
/// among them, which count their fights among humans alone; `win_rate` and
/// `score_avg` are of the counted public ones, `null` without one.
/// `kills_per_minute` is by the players' own time in them (`played_s`: each
/// line's stays, not the matches' length); `experience` is what the matches
/// paid for the play (no daily bonus), of those whose lines have it, and
/// `experience_per_minute` is by those matches' time alone. Both rates are
/// `null` without a minute to divide by.
fn totals(totals: &Totals) -> Value {
    let per_match = |value: u64, places| {
        (totals.matches > 0).then(|| round(value as f64 / totals.matches as f64, places))
    };
    let mut value = json!({
        "matches": totals.all_matches(),
        "mixed_matches": totals.mixed_matches,
        "wins": totals.wins,
        "losses": totals.losses,
        "kills": totals.kills,
        "deaths": totals.deaths,
        "score": totals.score,
        "kd": kd(totals.kills, totals.deaths),
        "win_rate": per_match(totals.wins, 3),
        "score_avg": per_match(totals.score, 1),
        "played_s": totals.played_ms / 1000,
        "kills_per_minute": per_minute(totals.kills, totals.played_ms, 2),
        "experience": totals.earned.experience,
        "experience_per_minute": per_minute(totals.earned.experience, totals.earned.played_ms, 1),
    });
    extend(&mut value, counters(&totals.counters));
    value
}

fn winner(winner: Winner) -> Value {
    match winner {
        Winner::FirstTeam => json!(0),
        Winner::SecondTeam => json!(1),
        Winner::Draw => json!("draw"),
        // No winning team: its lines' outcomes say who won.
        Winner::Solo => json!("free_for_all"),
        Winner::Unknown => Value::Null,
    }
}

/// What a match was played on, in `lang`: the map's name, its key in the
/// wiki's Maps page (its project's folder) and its picture as the rooms draw
/// it (all `null` for a map the game data no longer has; the key also for a
/// retired one, [`plays::map_key`]; the picture also for one the lobby has
/// none of), the mode's name as the rooms name it, its section on the wiki's
/// Modes page, and its rules' number (the Maps page's mode).
fn played(info: &MatchInfo, lang: Lang) -> Value {
    let map = maps::map_mode(info.map_id);
    json!({
        "map": map.map(|map| launcher::map_name(lang, map)),
        "map_key": map.and_then(plays::map_key),
        "map_icon": map
            .and_then(|map| icons::url(IconSet::Map, &format!("{}_{}", map.level, map.weather))),
        "mode": launcher::lobby_mode_name(lang, info.mode),
        "mode_url": crate::modes::url(lang, info.mode),
        "rules": info.mode.mode().rules().number(),
    })
}

fn match_summary(summary: &MatchSummary, lang: Lang) -> Value {
    let info = &summary.info;
    let mut value = json!({
        "id": summary.id,
        "replay_id": summary.replay_id.as_str(),
        "ended_at": info.ended_at,
        "duration_s": info.duration_ms.div_ceil(1000),
        "map_id": info.map_id.get(),
        "level": EquipmentLevel::from_match(info.match_level).number(),
        "winner": winner(info.winner),
        "team_points": info.team_points,
        "players": summary.players,
        "eligibility": summary.eligibility.as_str(),
    });
    extend(&mut value, played(info, lang));
    value
}

/// A player's line of a match.
fn line_fields(line: &PlayerLine) -> Value {
    let mut value = json!({
        "team": line.team,
        "place": line.place,
        "outcome": match line.outcome {
            Outcome::Won => "won",
            Outcome::Lost => "lost",
            Outcome::Neither => "neither",
        },
        "left": line.presence == Presence::Left,
        "score": line.score,
        "kills": line.kills,
        "deaths": line.deaths,
        "kd": kd(line.kills, line.deaths),
        "played_s": line.played_ms / 1000,
        "experience": line.experience,
    });
    extend(&mut value, counters(&line.counters));
    value
}

fn clan_line(clan: &ClanLine) -> Value {
    json!({
        "id": clan.id,
        "name": clan.name,
        "tag": clan.tag,
        "level": clan.level,
        "members": clan.members,
        "totals": totals(&clan.totals),
    })
}

mod plays;
mod runs;

#[cfg(test)]
pub(crate) mod tests;
