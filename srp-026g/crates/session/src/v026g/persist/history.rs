//! The match history in srp's SQLite file (`docs/notes/match_history.md`):
//! every finished match ([`MatchRecord`], made by
//! [`crate::v026g::rewards::Results::settle`]) and its players, with the
//! counted public matches' totals by player and by clan added up as each is
//! written, and what the humans of a match against the server's bots did
//! to each other. [`MatchHistory`] reads them for the site, on read-only
//! connections of its own: only public matches are ever served.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, Transaction, params};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::maps::MapId;
use survarium::v026g::twist::LobbyMode;

use crate::LockExt;
use crate::persist::PersistError;
use crate::v026g::account::level_at;
use crate::v026g::clans::{self, status};
use crate::v026g::level_stats::AgainstHumans;
use crate::v026g::replays::ReplayId;

/// The schema step that adds the history. A database of before has no
/// matches: the history starts with the first match after it.
pub(super) const MIGRATION: &str = "
    CREATE TABLE g26_matches (
        -- The history's own number, counting up: the site's match id.
        id            INTEGER PRIMARY KEY,
        -- The match server's id: random, it can come again after a restart.
        game_match_id INTEGER NOT NULL,
        -- That id with the second the match was made (`ReplayId`): its
        -- recording's file stem, one match's alone.
        replay_id     TEXT NOT NULL UNIQUE,
        -- Unix seconds.
        ended_at      INTEGER NOT NULL,
        duration_ms   INTEGER NOT NULL,
        -- maps_dict's id.
        map_id        INTEGER NOT NULL,
        -- Its lobby number (`LobbyMode::number`): a mode's, or a
        -- free-for-all's twist's.
        game_mode     INTEGER NOT NULL,
        match_level   INTEGER NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN ('public', 'private', 'vs_bots')),
        -- A public match's: whether it counts in the totals and top lists
        -- (`Eligibility`); none for another kind.
        eligibility   TEXT CHECK (eligibility IN
            ('counted', 'with_bots', 'few_players', 'short', 'no_result')),
        -- `most_kills`: a free-for-all, which no team wins.
        winner        TEXT NOT NULL
            CHECK (winner IN ('team0', 'team1', 'draw', 'unknown', 'most_kills')),
        team0_points  INTEGER NOT NULL,
        team1_points  INTEGER NOT NULL,
        CHECK ((kind = 'public') = (eligibility IS NOT NULL))
    );
    CREATE INDEX g26_matches_public ON g26_matches (id) WHERE kind = 'public';
    CREATE INDEX g26_matches_by_end ON g26_matches (ended_at);
    -- One row a player who was in the match; no bot.
    CREATE TABLE g26_match_players (
        match_id      INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id    INTEGER NOT NULL,
        -- The registered clan it was of then, if any.
        clan_id       INTEGER,
        team          INTEGER NOT NULL,
        -- In its team by score, from 1; of a free-for-all among everyone,
        -- by kills.
        place         INTEGER NOT NULL,
        -- Its place in the match's roster.
        seat          INTEGER NOT NULL,
        presence      TEXT NOT NULL CHECK (presence IN ('finished', 'left')),
        outcome       TEXT NOT NULL CHECK (outcome IN ('won', 'lost', 'neither')),
        rating        INTEGER NOT NULL,
        score         INTEGER NOT NULL,
        kills         INTEGER NOT NULL,
        deaths        INTEGER NOT NULL,
        assists       INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        grenade_kills INTEGER NOT NULL,
        melee_kills   INTEGER NOT NULL,
        batteries     INTEGER NOT NULL,
        -- Research's captures, in hundredths of one.
        captures      INTEGER NOT NULL,
        -- Artefacts taken from an anomaly.
        artefacts     INTEGER NOT NULL,
        -- Bullets fired and bullets that hit (events 22 and 23).
        shots         INTEGER NOT NULL,
        hits          INTEGER NOT NULL,
        -- How long it was in the match.
        played_ms     INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id)
    ) WITHOUT ROWID;
    CREATE INDEX g26_match_players_by_account ON g26_match_players (account_id, match_id);
    CREATE INDEX g26_match_players_by_clan ON g26_match_players (clan_id, match_id)
        WHERE clan_id IS NOT NULL;
    -- The counted public matches added up, by player and by clan; a player
    -- of public matches none of which counted has a row of zeros.
    CREATE TABLE g26_player_totals (
        account_id    INTEGER PRIMARY KEY,
        matches       INTEGER NOT NULL,
        wins          INTEGER NOT NULL,
        losses        INTEGER NOT NULL,
        score         INTEGER NOT NULL,
        kills         INTEGER NOT NULL,
        deaths        INTEGER NOT NULL,
        assists       INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        grenade_kills INTEGER NOT NULL,
        melee_kills   INTEGER NOT NULL,
        batteries     INTEGER NOT NULL,
        captures      INTEGER NOT NULL,
        artefacts     INTEGER NOT NULL,
        shots         INTEGER NOT NULL,
        hits          INTEGER NOT NULL,
        played_ms     INTEGER NOT NULL
    );
    CREATE INDEX g26_player_totals_matches ON g26_player_totals (matches);
    CREATE INDEX g26_player_totals_wins ON g26_player_totals (wins);
    CREATE INDEX g26_player_totals_kills ON g26_player_totals (kills);
    -- The average score top list: the players with at least 20 matches
    -- (`SCORE_AVG_MIN_MATCHES`, the same number).
    CREATE INDEX g26_player_totals_score_avg ON g26_player_totals (CAST(score AS REAL) / matches)
        WHERE matches >= 20;
    -- The accuracy top list: the players with at least 1000 shots
    -- (`ACCURACY_MIN_SHOTS`, the same number).
    CREATE INDEX g26_player_totals_accuracy ON g26_player_totals (CAST(hits AS REAL) / shots)
        WHERE shots >= 1000;
    -- A match counts once for a clan, however many of its members played:
    -- a win if members won it and none lost it; score, kills and the
    -- counters are the members' rows added up.
    CREATE TABLE g26_clan_totals (
        clan_id       INTEGER PRIMARY KEY,
        matches       INTEGER NOT NULL,
        wins          INTEGER NOT NULL,
        losses        INTEGER NOT NULL,
        score         INTEGER NOT NULL,
        kills         INTEGER NOT NULL,
        deaths        INTEGER NOT NULL,
        assists       INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        grenade_kills INTEGER NOT NULL,
        melee_kills   INTEGER NOT NULL,
        batteries     INTEGER NOT NULL,
        captures      INTEGER NOT NULL,
        artefacts     INTEGER NOT NULL,
        shots         INTEGER NOT NULL,
        hits          INTEGER NOT NULL,
        played_ms     INTEGER NOT NULL
    );
    -- The kits a player used in a match ([`KitLine`]; no bot): one row a
    -- kit, with that kit's own counters.
    CREATE TABLE g26_match_kits (
        match_id      INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id    INTEGER NOT NULL,
        -- Its place among the account's kits: the counters' kit.
        kit           INTEGER NOT NULL CHECK (kit BETWEEN 0 AND 2),
        kills         INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        shots         INTEGER NOT NULL,
        hits          INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id, kit)
    ) WITHOUT ROWID;
    -- What a kit of `g26_match_kits` held: its weapons (profile slots 7
    -- and 10) and its armour (0..=6), by items_dict id.
    CREATE TABLE g26_match_kit_items (
        match_id      INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id    INTEGER NOT NULL,
        kit           INTEGER NOT NULL,
        slot          INTEGER NOT NULL CHECK (slot BETWEEN 0 AND 7 OR slot = 10),
        dict_id       INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id, kit, slot)
    ) WITHOUT ROWID;
    -- The counted public matches in which a kit the player used held the
    -- item.
    CREATE TABLE g26_player_items (
        account_id    INTEGER NOT NULL,
        dict_id       INTEGER NOT NULL,
        gear          TEXT NOT NULL CHECK (gear IN ('weapon', 'armour')),
        matches       INTEGER NOT NULL,
        PRIMARY KEY (account_id, dict_id)
    ) WITHOUT ROWID;
    CREATE INDEX g26_player_items_by_matches ON g26_player_items (account_id, gear, matches);
    -- What the site looks a player up by, and a player's clan.
    CREATE INDEX g26_accounts_by_name ON g26_accounts (name COLLATE NOCASE);
    CREATE INDEX g26_accounts_by_rating ON g26_accounts (rating);
    CREATE INDEX g26_clan_members_by_account ON g26_clan_members (account_id);
    ";

/// The schema step that adds what a player did with each weapon, as the
/// games count it (exe patch 165). A match of before has none.
pub(super) const WEAPONS_MIGRATION: &str = "
    -- One row a weapon a player's games counted something of in the match
    -- ([`WeaponCounts`]), by items_dict id; 0: no weapon known.
    CREATE TABLE g26_match_weapons (
        match_id         INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id       INTEGER NOT NULL,
        dict_id          INTEGER NOT NULL,
        kills            INTEGER NOT NULL,
        headshots        INTEGER NOT NULL,
        wall_kills       INTEGER NOT NULL,
        ricochet_kills   INTEGER NOT NULL,
        -- With it in the hands.
        deaths           INTEGER NOT NULL,
        shots            INTEGER NOT NULL,
        hits             INTEGER NOT NULL,
        -- In ten-thousandths of a pain pool.
        damage           INTEGER NOT NULL,
        -- The kills' distances added up, and the longest, in decimetres.
        kill_distance_dm INTEGER NOT NULL,
        longest_kill_dm  INTEGER NOT NULL,
        held_ms          INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id, dict_id)
    ) WITHOUT ROWID;
    -- The counted public matches added up by weapon (the longest kill: the
    -- longest of them); `matches`: those with a row of it.
    CREATE TABLE g26_player_weapons (
        account_id       INTEGER NOT NULL,
        dict_id          INTEGER NOT NULL,
        matches          INTEGER NOT NULL,
        kills            INTEGER NOT NULL,
        headshots        INTEGER NOT NULL,
        wall_kills       INTEGER NOT NULL,
        ricochet_kills   INTEGER NOT NULL,
        deaths           INTEGER NOT NULL,
        shots            INTEGER NOT NULL,
        hits             INTEGER NOT NULL,
        damage           INTEGER NOT NULL,
        kill_distance_dm INTEGER NOT NULL,
        longest_kill_dm  INTEGER NOT NULL,
        held_ms          INTEGER NOT NULL,
        PRIMARY KEY (account_id, dict_id)
    ) WITHOUT ROWID;
    ";

/// The schema step that lowers the average score list's bound from 20
/// matches to [`SCORE_AVG_MIN_MATCHES`] (the owner, 2026-11-20): its partial
/// index made anew, the same number.
pub(super) const SCORE_AVG_BOUND_MIGRATION: &str = "
    DROP INDEX g26_player_totals_score_avg;
    CREATE INDEX g26_player_totals_score_avg ON g26_player_totals (CAST(score AS REAL) / matches)
        WHERE matches >= 5;
    ";

/// The schema step that keeps the names an account leaves: a row each time
/// its name changes, whoever changed it (a trigger of `g26_accounts`: no
/// writer can forget it). The names of before the step are not known.
pub(super) const NAMES_MIGRATION: &str = "
    CREATE TABLE g26_account_names (
        account_id INTEGER NOT NULL,
        name       TEXT NOT NULL,
        -- When the account took another (UTC seconds).
        until      INTEGER NOT NULL,
        PRIMARY KEY (account_id, until, name)
    ) WITHOUT ROWID;
    CREATE INDEX g26_account_names_by_name ON g26_account_names (name COLLATE NOCASE, until);
    CREATE TRIGGER g26_account_names_keep AFTER UPDATE OF name ON g26_accounts
    WHEN OLD.name <> NEW.name
    BEGIN
        INSERT OR IGNORE INTO g26_account_names (account_id, name, until)
        VALUES (OLD.account_id, OLD.name, CAST(strftime('%s', 'now') AS INTEGER));
    END;
    ";

/// The schema step that keeps the experience each match paid a player for
/// its play ([`PlayerLine::experience`]), and its sums in the totals with the
/// time of the matches that have it ([`Earned`]). New columns only, nullable
/// or 0 by default: a line of before has none (NULL), and nothing can
/// recompute it (the items' bonus, the rates and the daily bonus of then
/// are not kept), so the totals of before count neither its experience nor
/// its time.
pub(super) const EXPERIENCE_MIGRATION: &str = "
    ALTER TABLE g26_match_players ADD COLUMN experience INTEGER;
    ALTER TABLE g26_player_totals ADD COLUMN experience INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE g26_player_totals ADD COLUMN experience_played_ms INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE g26_clan_totals ADD COLUMN experience INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE g26_clan_totals ADD COLUMN experience_played_ms INTEGER NOT NULL DEFAULT 0;
    ";

/// The schema step that lets the history hold matches of before it, made
/// again from their recordings (`srp-history-backfill`,
/// `docs/notes/match_history.md`, "Matches of before the history"):
/// - a match says where it comes from ([`Source`]): `live`, as srp wrote it
///   at its end, or `recording`, written later from its recording;
/// - a line's rating may be unknown (NULL): a recording does not say it;
/// - the matches are in the order they ended, not by their number, so a
///   line keeps its match's end (`ended_at`) for the lists of a player and a
///   clan, and the public matches are listed by their end (`id` breaks a
///   tie). The numbers of the matches stay as they were.
///
/// A line's table is made anew (SQLite cannot drop a NOT NULL), the same
/// columns with the match's end added.
pub(super) const BACKFILL_MIGRATION: &str = "
    CREATE TABLE g26_match_players_new (
        match_id      INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id    INTEGER NOT NULL,
        clan_id       INTEGER,
        team          INTEGER NOT NULL,
        place         INTEGER NOT NULL,
        seat          INTEGER NOT NULL,
        presence      TEXT NOT NULL CHECK (presence IN ('finished', 'left')),
        outcome       TEXT NOT NULL CHECK (outcome IN ('won', 'lost', 'neither')),
        -- The visible rating after the match; NULL: not known.
        rating        INTEGER,
        score         INTEGER NOT NULL,
        kills         INTEGER NOT NULL,
        deaths        INTEGER NOT NULL,
        assists       INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        grenade_kills INTEGER NOT NULL,
        melee_kills   INTEGER NOT NULL,
        batteries     INTEGER NOT NULL,
        captures      INTEGER NOT NULL,
        artefacts     INTEGER NOT NULL,
        shots         INTEGER NOT NULL,
        hits          INTEGER NOT NULL,
        played_ms     INTEGER NOT NULL,
        experience    INTEGER,
        -- Its match's end (Unix seconds): the order of a player's matches.
        ended_at      INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id)
    ) WITHOUT ROWID;
    INSERT INTO g26_match_players_new (match_id, account_id, clan_id, team, place, seat, presence,
        outcome, rating, score, kills, deaths, assists, headshots, grenade_kills, melee_kills,
        batteries, captures, artefacts, shots, hits, played_ms, experience, ended_at)
    SELECT p.match_id, p.account_id, p.clan_id, p.team, p.place, p.seat, p.presence, p.outcome,
        p.rating, p.score, p.kills, p.deaths, p.assists, p.headshots, p.grenade_kills,
        p.melee_kills, p.batteries, p.captures, p.artefacts, p.shots, p.hits, p.played_ms,
        p.experience, m.ended_at
    FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id;
    DROP TABLE g26_match_players;
    ALTER TABLE g26_match_players_new RENAME TO g26_match_players;
    CREATE INDEX g26_match_players_by_account
        ON g26_match_players (account_id, ended_at, match_id);
    CREATE INDEX g26_match_players_by_clan ON g26_match_players (clan_id, ended_at, match_id)
        WHERE clan_id IS NOT NULL;
    ALTER TABLE g26_matches ADD COLUMN source TEXT NOT NULL DEFAULT 'live'
        CHECK (source IN ('live', 'recording'));
    DROP INDEX g26_matches_public;
    CREATE INDEX g26_matches_public ON g26_matches (ended_at, id) WHERE kind = 'public';
    -- Where the public matches come from, and since when (`MatchHistory::all_time`).
    CREATE INDEX g26_matches_by_source ON g26_matches (source, ended_at) WHERE kind = 'public';
    ";

/// The schema step that lets a match be a mission ([`MatchKind::Mission`]): SQLite can widen a `CHECK` only by
/// making the table anew, its columns, rows and indexes the same. It runs as a step that remakes a referred-to table
/// (`persist::REMAKES`): the players' lines and every other row that refers to a match stay. `release/db-back-to-40.py`
/// takes it back.
pub(super) const MISSION_MIGRATION: &str = "
    CREATE TABLE g26_matches_new (
        id            INTEGER PRIMARY KEY,
        game_match_id INTEGER NOT NULL,
        replay_id     TEXT NOT NULL UNIQUE,
        ended_at      INTEGER NOT NULL,
        duration_ms   INTEGER NOT NULL,
        map_id        INTEGER NOT NULL,
        game_mode     INTEGER NOT NULL,
        match_level   INTEGER NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN ('public', 'private', 'vs_bots', 'mission')),
        eligibility   TEXT CHECK (eligibility IN
            ('counted', 'with_bots', 'few_players', 'short', 'no_result')),
        winner        TEXT NOT NULL
            CHECK (winner IN ('team0', 'team1', 'draw', 'unknown', 'most_kills')),
        team0_points  INTEGER NOT NULL,
        team1_points  INTEGER NOT NULL,
        source        TEXT NOT NULL DEFAULT 'live' CHECK (source IN ('live', 'recording')),
        played_ms     INTEGER,
        match_end     TEXT CHECK (match_end IN ('mode_rule', 'time_limit', 'deserted')),
        team_size     INTEGER,
        revision      INTEGER,
        gear_level    INTEGER,
        CHECK ((kind = 'public') = (eligibility IS NOT NULL))
    );
    INSERT INTO g26_matches_new (id, game_match_id, replay_id, ended_at, duration_ms, map_id, game_mode, match_level,
        kind, eligibility, winner, team0_points, team1_points, source, played_ms, match_end, team_size, revision,
        gear_level)
    SELECT id, game_match_id, replay_id, ended_at, duration_ms, map_id, game_mode, match_level, kind, eligibility,
        winner, team0_points, team1_points, source, played_ms, match_end, team_size, revision, gear_level
    FROM g26_matches;
    DROP TABLE g26_matches;
    ALTER TABLE g26_matches_new RENAME TO g26_matches;
    CREATE INDEX g26_matches_by_end ON g26_matches (ended_at);
    CREATE INDEX g26_matches_public ON g26_matches (ended_at, id) WHERE kind = 'public';
    CREATE INDEX g26_matches_by_source ON g26_matches (source, ended_at) WHERE kind = 'public';
    CREATE INDEX g26_matches_bot_runs ON g26_matches (id)
        WHERE kind = 'vs_bots' AND played_ms IS NOT NULL;
    ";

/// The schema step that keeps what the site's bot runs need
/// ([`MatchHistory::bot_runs`]): a match's [`Play`] and whether each line was
/// in it from play's start to its end ([`PlayerRecord::whole`]). New columns
/// only, NULL in a match of before: nothing kept says them (`duration_ms`
/// counts the warm-up, a line's `played_ms` its own stays), so only the
/// matches written from this step on have runs.
pub(super) const PLAY_MIGRATION: &str = "
    -- From the countdown's end to the match's end; NULL: play never began,
    -- or a match of before.
    ALTER TABLE g26_matches ADD COLUMN played_ms INTEGER;
    ALTER TABLE g26_matches ADD COLUMN match_end TEXT
        CHECK (match_end IN ('mode_rule', 'time_limit', 'deserted'));
    -- The most roster places a team had, bots too.
    ALTER TABLE g26_matches ADD COLUMN team_size INTEGER;
    -- The server's patch revision then; NULL: a server of no release.
    ALTER TABLE g26_matches ADD COLUMN revision INTEGER;
    -- The highest equipment level of its players; NULL: not known.
    ALTER TABLE g26_matches ADD COLUMN gear_level INTEGER;
    ALTER TABLE g26_match_players ADD COLUMN whole INTEGER CHECK (whole IN (0, 1));
    CREATE INDEX g26_matches_bot_runs ON g26_matches (id)
        WHERE kind = 'vs_bots' AND played_ms IS NOT NULL;
    ";

/// The schema step that keeps what the humans of a public match against the
/// server's bots did to each other ([`PlayerRecord::against_humans`]), which
/// the totals add up. A match of before has none: nothing kept says who its
/// kills were of.
pub(super) const AGAINST_HUMANS_MIGRATION: &str = "
    -- One row a player of a match against bots who killed a human in it or
    -- died at one's hand: those kills and deaths alone.
    CREATE TABLE g26_match_humans (
        match_id      INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE,
        account_id    INTEGER NOT NULL,
        kills         INTEGER NOT NULL,
        headshots     INTEGER NOT NULL,
        melee_kills   INTEGER NOT NULL,
        grenade_kills INTEGER NOT NULL,
        deaths        INTEGER NOT NULL,
        PRIMARY KEY (match_id, account_id)
    ) WITHOUT ROWID;
    ";

/// The schema step that counts a match against the server's bots in the
/// matches of each human who fought a human in it ([`Totals::mixed_matches`];
/// the owner, 2026-12-14: those matches did not count "even though people
/// there play against people too"): a column of the player and clan totals,
/// counted from what [`AGAINST_HUMANS_MIGRATION`] kept, and the Matches top
/// list's index made anew of every match.
pub(super) const MIXED_MATCHES_MIGRATION: &str = "
    ALTER TABLE g26_player_totals ADD COLUMN mixed_matches INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE g26_clan_totals ADD COLUMN mixed_matches INTEGER NOT NULL DEFAULT 0;
    UPDATE g26_player_totals SET mixed_matches = (
        SELECT COUNT(*) FROM g26_match_humans h
        WHERE h.account_id = g26_player_totals.account_id);
    UPDATE g26_clan_totals SET mixed_matches = (
        SELECT COUNT(DISTINCT h.match_id) FROM g26_match_humans h
        JOIN g26_match_players p ON p.match_id = h.match_id AND p.account_id = h.account_id
        WHERE p.clan_id = g26_clan_totals.clan_id);
    DROP INDEX g26_player_totals_matches;
    CREATE INDEX g26_player_totals_matches ON g26_player_totals (matches + mixed_matches);
    ";

/// How a played match came to its end (the match server's `MatchEnd` of a
/// match that was made and reached).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The mode's own rule: a team brought every battery home, or ran out
    /// of tickets.
    ModeRule,
    TimeLimit,
    /// Everyone left, or its only player stalled.
    Deserted,
}

impl End {
    fn as_str(self) -> &'static str {
        match self {
            Self::ModeRule => "mode_rule",
            Self::TimeLimit => "time_limit",
            Self::Deserted => "deserted",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "mode_rule" => Self::ModeRule,
            "time_limit" => Self::TimeLimit,
            "deserted" => Self::Deserted,
            _ => return None,
        })
    }

    /// Whether the match came to its own end by its rules.
    pub fn is_own_end(self) -> bool {
        matches!(self, Self::ModeRule | Self::TimeLimit)
    }
}

/// A match's play ([`PLAY_MIGRATION`]): none of a match that never began, nor
/// of one written before the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Play {
    /// From the countdown's end to the match's end.
    pub played_ms: u32,
    pub end: End,
    /// The most roster places a team had, the server's bots too: a match
    /// against bots is that many a side.
    pub team_size: u8,
    pub conditions: Conditions,
}

/// What a match was played under, as srp knew it then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    /// The server's patch revision (`SRP_MIN_PATCH_REVISION`, which the
    /// release sets to its own); `None`: a server of no release.
    pub revision: Option<std::num::NonZeroU8>,
    /// The highest equipment level of its players (`Results::match_gear`);
    /// `None`: not known (a restart in between).
    pub gear_level: Option<u8>,
}

/// A human of a match against the server's bots ([`MatchHistory::bot_runs`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotRunner {
    pub player: Named,
    pub team: u8,
    pub kills: u64,
    /// In the match from play's start to its end, never away.
    pub whole: bool,
}

/// A match against the server's bots with its [`Play`] kept, and its humans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotMatch {
    pub ended_at: u64,
    pub map_id: MapId,
    pub mode: KeptMode,
    pub winner: Winner,
    pub play: Play,
    pub humans: Vec<BotRunner>,
}

/// Where a match of the history comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Written by srp when the match ended.
    Live,
    /// Made again from its recording after the fact (`srp-history-backfill`):
    /// a match of before the history.
    Recording,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Recording => "recording",
        }
    }
}

/// Who could join a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    /// Matchmaking or an open room: the only kind ever served; whether it
    /// counts in the totals and top lists.
    Public(Eligibility),
    /// A room with a PIN.
    Private,
    /// One player against the server's bots.
    VsBots,
    /// A mission: its players, and nothing of the people its story plays.
    /// Not served, and in no total, top list or bot run.
    Mission,
}

impl MatchKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Public(_) => "public",
            Self::Private => "private",
            Self::VsBots => "vs_bots",
            Self::Mission => "mission",
        }
    }

    fn eligibility(self) -> Option<Eligibility> {
        match self {
            Self::Public(eligibility) => Some(eligibility),
            Self::Private | Self::VsBots | Self::Mission => None,
        }
    }
}

/// Whether a public match counts in the totals and the top lists: a real
/// match, not a few players' warm-up or one abandoned at its start. The
/// match itself is served either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eligibility {
    Counted,
    /// A test bot or a server bot played in it (it moved no balance rating either).
    WithBots,
    /// Fewer than [`Eligibility::MIN_HUMANS`] accounts were in it.
    FewPlayers,
    /// Played for less than [`Eligibility::MIN_PLAYED_MS`], or never began.
    Short,
    /// No snapshot of it was trusted: it has no winner and no numbers, and
    /// paid for none (`rewards`).
    NoResult,
}

impl Eligibility {
    /// The accounts that must have been in it, late joiners and leavers
    /// counted: two (the owner, 2026-12-04: "count all matches with at least
    /// 2 ppl, just not bot matches"; six until then).
    pub const MIN_HUMANS: usize = 2;
    /// Its least play time (from the match clock's start, the warm-up
    /// left out): five minutes. srp has no rule of a match's length to
    /// take; a match given up at its start ends sooner.
    pub const MIN_PLAYED_MS: u32 = 5 * 60_000;

    /// A public match with `humans` accounts in it, `bots` whether a bot
    /// played, `played_ms` its play time (`None`: play never began),
    /// `trusted` whether its numbers are a trusted snapshot's.
    pub fn of(bots: bool, humans: usize, played_ms: Option<u32>, trusted: bool) -> Self {
        if bots {
            Self::WithBots
        } else if humans < Self::MIN_HUMANS {
            Self::FewPlayers
        } else if played_ms.is_none_or(|played| played < Self::MIN_PLAYED_MS) {
            Self::Short
        } else if !trusted {
            Self::NoResult
        } else {
            Self::Counted
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Counted => "counted",
            Self::WithBots => "with_bots",
            Self::FewPlayers => "few_players",
            Self::Short => "short",
            Self::NoResult => "no_result",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "counted" => Self::Counted,
            "with_bots" => Self::WithBots,
            "few_players" => Self::FewPlayers,
            "short" => Self::Short,
            "no_result" => Self::NoResult,
            _ => return None,
        })
    }
}

/// How a match ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winner {
    /// Team 0 won.
    FirstTeam,
    /// Team 1 won.
    SecondTeam,
    Draw,
    /// No trusted snapshot said.
    Unknown,
    /// A mode of each for himself (a free-for-all, Catch the Battery): no team wins it, its lines
    /// say who did. Kept as `most_kills`, its name from when the free-for-all was the only one.
    Solo,
}

impl Winner {
    /// The match server's winner byte: 0 or 1, the draw, else unknown.
    pub fn of(winner: Option<u8>, draw: u8) -> Self {
        match winner {
            Some(0) => Self::FirstTeam,
            Some(1) => Self::SecondTeam,
            Some(value) if value == draw => Self::Draw,
            _ => Self::Unknown,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::FirstTeam => "team0",
            Self::SecondTeam => "team1",
            Self::Draw => "draw",
            Self::Unknown => "unknown",
            Self::Solo => "most_kills",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "team0" => Self::FirstTeam,
            "team1" => Self::SecondTeam,
            "draw" => Self::Draw,
            "unknown" => Self::Unknown,
            "most_kills" => Self::Solo,
            _ => return None,
        })
    }
}

/// What a match was for one of its players, said once, when it is settled
/// (`rewards`): one who left a match that had a
/// winner lost it, whatever its team did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    /// A draw, or a match without a known winner.
    Neither,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Won => "won",
            Self::Lost => "lost",
            Self::Neither => "neither",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "won" => Self::Won,
            "lost" => Self::Lost,
            "neither" => Self::Neither,
            _ => return None,
        })
    }
}

/// Whether a player was still in the match at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Finished,
    Left,
}

impl Presence {
    fn as_str(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Left => "left",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "finished" => Some(Self::Finished),
            "left" => Some(Self::Left),
            _ => None,
        }
    }
}

/// The game events counted for the site, of one match or added up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub assists: u64,
    pub headshots: u64,
    pub grenade_kills: u64,
    pub melee_kills: u64,
    /// Batteries put into a container.
    pub batteries: u64,
    /// Research's captures, in hundredths of one.
    pub capture_hundredths: u64,
    /// Artefacts taken from an anomaly (event 5, every pickup).
    pub artefacts: u64,
    /// Bullets fired (event 22) and bullets that hit (event 23).
    pub shots: u64,
    pub hits: u64,
}

/// The fewest shots a player's totals need for the accuracy top list, so
/// that a handful of lucky ones does not top it (`g26_player_totals_accuracy`
/// is the same number).
pub const ACCURACY_MIN_SHOTS: u64 = 1000;
/// The fewest counted matches a player's totals need for the average score
/// top list and the other ratios', so that one good match does not top them
/// (`g26_player_totals_score_avg` is the same number, as
/// [`SCORE_AVG_BOUND_MIGRATION`] makes it).
pub const SCORE_AVG_MIN_MATCHES: u64 = 5;

/// What a kit's counters say of one match, or of the matches added up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KitCounts {
    pub kills: u64,
    pub headshots: u64,
    pub shots: u64,
    pub hits: u64,
}

/// What an item in a [`GearSlot`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    Weapon,
    Armour,
}

impl Gear {
    fn as_str(self) -> &'static str {
        match self {
            Self::Weapon => "weapon",
            Self::Armour => "armour",
        }
    }
}

/// A profile slot of a kit the history keeps: a weapon's (7 and 10,
/// `rules::WEAPON_SLOTS`) or an armour piece's (0..=6). Ammo and the
/// pockets are not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GearSlot(u8);

impl GearSlot {
    /// The kit's slot `slot`, if the history keeps it.
    pub fn of(slot: usize) -> Option<Self> {
        match slot {
            0..=7 | 10 => Some(Self(slot as u8)),
            _ => None,
        }
    }

    /// The profile slot.
    pub fn number(self) -> u8 {
        self.0
    }

    pub fn gear(self) -> Gear {
        match self.0 {
            7 | 10 => Gear::Weapon,
            _ => Gear::Armour,
        }
    }
}

/// An item a kit held: items_dict's id, by slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitItem {
    pub slot: GearSlot,
    pub dict_id: u16,
}

/// A kit a player used in a match: its own counters and what it held
/// (`docs/notes/match_history.md`, "What is kept": which kits count as used).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitLine {
    /// Its place among the account's kits, 0..=2: the counters' kit.
    pub kit: u8,
    pub counts: KitCounts,
    /// By slot.
    pub items: Vec<KitItem>,
}

/// How many of a player's counted public matches a kit it used held the
/// item in. No kills or shots: the game counts those by kit, not by item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemTotals {
    pub dict_id: u16,
    pub matches: u64,
}

/// What a player did with one weapon, as its games counted it (exe patch
/// 165, `snapshot::WeaponCounts`): of one match, or of matches added up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponCounts {
    /// Enemies killed with it; of them, those by a headshot, by a bullet
    /// that had pierced something, and by one that had bounced.
    pub kills: u64,
    pub headshots: u64,
    pub wall_kills: u64,
    pub ricochet_kills: u64,
    /// The player's deaths with it in the hands.
    pub deaths: u64,
    /// Bullets fired with it and those that hit an enemy, a pellet each.
    pub shots: u64,
    pub hits: u64,
    /// The pain its hits took off enemies, in ten-thousandths of a pain
    /// pool.
    pub damage: u64,
    /// Its kills' distances added up, in decimetres.
    pub kill_distance_dm: u64,
    /// Its longest kill, in decimetres.
    pub longest_kill_dm: u64,
    /// How long it was in the hands of the player alive.
    pub held_ms: u64,
}

impl WeaponCounts {
    /// Both added up, as the totals add them: the longest kill the longer.
    pub fn and(self, other: Self) -> Self {
        Self {
            kills: self.kills + other.kills,
            headshots: self.headshots + other.headshots,
            wall_kills: self.wall_kills + other.wall_kills,
            ricochet_kills: self.ricochet_kills + other.ricochet_kills,
            deaths: self.deaths + other.deaths,
            shots: self.shots + other.shots,
            hits: self.hits + other.hits,
            damage: self.damage + other.damage,
            kill_distance_dm: self.kill_distance_dm + other.kill_distance_dm,
            longest_kill_dm: self.longest_kill_dm.max(other.longest_kill_dm),
            held_ms: self.held_ms + other.held_ms,
        }
    }

    /// The counters in the order of [`WEAPON`].
    fn values(&self) -> [u64; WEAPON_COLUMNS] {
        [
            self.kills,
            self.headshots,
            self.wall_kills,
            self.ricochet_kills,
            self.deaths,
            self.shots,
            self.hits,
            self.damage,
            self.kill_distance_dm,
            self.longest_kill_dm,
            self.held_ms,
        ]
    }

    fn of_values(values: [u64; WEAPON_COLUMNS]) -> Self {
        let [
            kills,
            headshots,
            wall_kills,
            ricochet_kills,
            deaths,
            shots,
            hits,
            damage,
            kill_distance_dm,
            longest_kill_dm,
            held_ms,
        ] = values;
        Self {
            kills,
            headshots,
            wall_kills,
            ricochet_kills,
            deaths,
            shots,
            hits,
            damage,
            kill_distance_dm,
            longest_kill_dm,
            held_ms,
        }
    }
}

/// What a player's weapons sort by, the largest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponRanking {
    Kills,
    /// Kills by the deaths with it in the hands.
    Kd,
    /// Kills by the time in the hands: a weapon never held comes last
    /// either way.
    KillsPerMinute,
    /// Headshots by kills, hits by shots, the kills' average distance: a
    /// weapon without a kill (a shot) comes last either way.
    HeadshotRate,
    Accuracy,
    KillDistance,
    WallKills,
    WallKillRate,
    RicochetKills,
    Held,
}

impl WeaponRanking {
    /// The number it sorts by, of `g26_player_weapons`; NULL (the smallest)
    /// where nothing divides.
    fn order(self) -> &'static str {
        match self {
            Self::Kills => "kills",
            Self::Kd => "CAST(kills AS REAL) / max(deaths, 1)",
            Self::KillsPerMinute => "CAST(kills AS REAL) / nullif(held_ms, 0)",
            Self::HeadshotRate => "CAST(headshots AS REAL) / nullif(kills, 0)",
            Self::Accuracy => "CAST(hits AS REAL) / nullif(shots, 0)",
            Self::KillDistance => "CAST(kill_distance_dm AS REAL) / nullif(kills, 0)",
            Self::WallKills => "wall_kills",
            Self::WallKillRate => "CAST(wall_kills AS REAL) / nullif(kills, 0)",
            Self::RicochetKills => "ricochet_kills",
            Self::Held => "held_ms",
        }
    }

    /// A rate (a number divided by another) is noise on a few kills: by one,
    /// the weapons with fewer than [`RATE_MIN_KILLS`] kills come after the
    /// others, either way (the owner, 2026-12-10: "so that they don't smear
    /// the stats").
    fn is_rate(self) -> bool {
        matches!(
            self,
            Self::Kd | Self::KillsPerMinute | Self::HeadshotRate | Self::Accuracy | Self::KillDistance | Self::WallKillRate
        )
    }
}

/// The kills a weapon needs for its rates to sort among the others
/// ([`WeaponRanking::is_rate`]).
pub const RATE_MIN_KILLS: u64 = 50;

/// What a player's matches sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchRanking {
    /// The match's end: the newest first.
    Ended,
    Level,
    Place,
    Score,
    Kills,
    Deaths,
    /// Kills by deaths.
    Kd,
    /// Hits by shots: a match without a shot comes last either way.
    Accuracy,
    Assists,
    /// Headshots by kills: a match without a kill comes last either way.
    HeadshotRate,
}

impl MatchRanking {
    /// The `ORDER BY` of a player's lines `p` of matches `m`, then the
    /// newest first.
    fn order(self, order: Order) -> String {
        let number = match self {
            Self::Ended => {
                let order = order.sql();
                return format!("p.ended_at {order}, p.match_id {order}");
            }
            Self::Level => "m.match_level",
            Self::Place => "p.place",
            Self::Score => "p.score",
            Self::Kills => "p.kills",
            Self::Deaths => "p.deaths",
            Self::Kd => "CAST(p.kills AS REAL) / max(p.deaths, 1)",
            Self::Accuracy => "CAST(p.hits AS REAL) / nullif(p.shots, 0)",
            Self::Assists => "p.assists",
            Self::HeadshotRate => "CAST(p.headshots AS REAL) / nullif(p.kills, 0)",
        };
        format!(
            "{number} {} NULLS LAST, p.ended_at DESC, p.match_id DESC",
            order.sql()
        )
    }
}

/// A page of a player's matches: `limit` after the first `after` by `by`
/// in `order`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchesPage {
    pub by: MatchRanking,
    pub order: Order,
    pub after: usize,
    pub limit: usize,
}

impl MatchesPage {
    /// The newest `limit`.
    pub fn newest(limit: usize) -> Self {
        Self {
            by: MatchRanking::Ended,
            order: Order::Descending,
            after: 0,
            limit,
        }
    }
}

/// A weapon of a player's counted public matches added up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponTotals {
    pub dict_id: u16,
    /// The matches its games counted something of it in.
    pub matches: u64,
    pub counts: WeaponCounts,
}

/// A player's line of one match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerLine {
    pub team: u8,
    /// In its team by score, from 1; of a free-for-all among everyone, by
    /// kills.
    pub place: u8,
    /// Its place in the match's roster.
    pub seat: u8,
    pub presence: Presence,
    pub outcome: Outcome,
    pub score: u64,
    pub kills: u64,
    pub deaths: u64,
    pub counters: Counters,
    /// How long it was in the match.
    pub played_ms: u32,
    /// The experience the match paid it for its play, the daily bonus
    /// left out (`rewards::Reward::played_experience`); `None` in a line
    /// written before the history kept it.
    pub experience: Option<u32>,
}

/// What a match's settlement said of one of its players, for its line:
/// `None` where it is not known (a match made again from its recording).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paid {
    /// The experience the match paid for its play.
    pub experience: Option<u32>,
}

/// One player of a [`MatchRecord`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRecord {
    pub account_id: u32,
    /// The registered clan it is of.
    pub clan_id: Option<u32>,
    pub line: PlayerLine,
    /// The kits it used, by place.
    pub kits: Vec<KitLine>,
    /// What it did with each weapon, by items_dict id (0: no weapon known);
    /// empty when its games counted none.
    pub weapons: BTreeMap<u16, WeaponCounts>,
    /// In the match from play's start to its end without a break; kept
    /// with the match's [`Play`] only.
    pub whole: bool,
    /// Of a match against the server's bots: what it did to the other
    /// humans in it, which the totals count of that match with its time in
    /// it (`rewards::PlayerResult::against_humans`). `None` of any other.
    pub against_humans: Option<AgainstHumans>,
}

/// What a match was, whoever played it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchInfo {
    /// Unix seconds.
    pub ended_at: u64,
    pub duration_ms: u32,
    pub map_id: MapId,
    /// The mode as the lobby calls it: a free-for-all's twist is one.
    pub mode: LobbyMode,
    pub match_level: u16,
    pub winner: Winner,
    pub team_points: [u16; 2],
}

/// A finished match as the history keeps it: no bots in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchRecord {
    /// The match server's id with when it was made.
    pub replay_id: ReplayId,
    pub kind: MatchKind,
    pub info: MatchInfo,
    /// `None`: play never began.
    pub play: Option<Play>,
    pub players: Vec<PlayerRecord>,
    pub source: Source,
}

/// Public matches added up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Counted public matches: the wins, losses and score are theirs.
    pub matches: u64,
    /// Matches against the server's bots in which it killed a human or died
    /// at one's hand: they count those fights alone ([`Totals::against_humans`]).
    pub mixed_matches: u64,
    pub wins: u64,
    /// The rest were draws or had no known winner.
    pub losses: u64,
    pub score: u64,
    pub kills: u64,
    pub deaths: u64,
    pub counters: Counters,
    /// Time in the matches.
    pub played_ms: u64,
    /// The experience of the matches whose lines have it.
    pub earned: Earned,
}

/// The experience matches paid for their play, and the time in those
/// matches alone: a rate of the two leaves out the matches written before
/// the history kept experience ([`PlayerLine::experience`] `None`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Earned {
    pub experience: u64,
    pub played_ms: u64,
}

impl Earned {
    /// A line's: none of a line without experience.
    fn of_line(line: &PlayerLine) -> Self {
        line.experience.map_or(Self::default(), |experience| Self {
            experience: u64::from(experience),
            played_ms: u64::from(line.played_ms),
        })
    }

    fn plus(self, more: Self) -> Self {
        Self {
            experience: self.experience + more.experience,
            played_ms: self.played_ms + more.played_ms,
        }
    }
}

/// A total the top lists sort by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TotalsKey {
    Matches,
    Wins,
    Kills,
}

impl TotalsKey {
    /// Its number, of `g26_player_totals` and `g26_clan_totals` alike: the
    /// matches are every match ([`Totals::all_matches`]).
    fn number(self) -> &'static str {
        match self {
            Self::Matches => "t.matches + t.mixed_matches",
            Self::Wins => "t.wins",
            Self::Kills => "t.kills",
        }
    }
}

/// Which end of a sorted list comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// The largest.
    #[default]
    Descending,
    Ascending,
}

impl Order {
    fn sql(self) -> &'static str {
        match self {
            Self::Descending => "DESC",
            Self::Ascending => "ASC",
        }
    }
}

/// What the players' top list sorts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerRanking {
    Totals(TotalsKey),
    /// Hits by shots, of the players with [`ACCURACY_MIN_SHOTS`] or more.
    Accuracy,
    /// Score a match, of the players with [`SCORE_AVG_MIN_MATCHES`] or more.
    ScoreAvg,
    /// Wins by matches, kills by deaths and headshots by kills, of the same
    /// players.
    WinRate,
    Kd,
    HeadshotRate,
    /// Through-wall kills among kills with recorded weapon stats.
    WallKillRate,
}

/// A ratio of totals, of those with [`SCORE_AVG_MIN_MATCHES`] or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Average {
    ScoreAvg,
    WinRate,
    Kd,
    HeadshotRate,
}

impl Average {
    /// Its number, of `g26_player_totals` and `g26_clan_totals` alike.
    fn number(self) -> &'static str {
        match self {
            Self::ScoreAvg => "CAST(t.score AS REAL) / t.matches",
            Self::WinRate => "CAST(t.wins AS REAL) / t.matches",
            Self::Kd => "CAST(t.kills AS REAL) / max(t.deaths, 1)",
            Self::HeadshotRate => "CAST(t.headshots AS REAL) / max(t.kills, 1)",
        }
    }

    /// The matches its bound ([`SCORE_AVG_MIN_MATCHES`]) counts: those its
    /// number is of. A match against bots has a fight's kills and deaths,
    /// never a win or a score.
    fn matches(self) -> &'static str {
        match self {
            Self::ScoreAvg | Self::WinRate => "t.matches",
            Self::Kd | Self::HeadshotRate => "t.matches + t.mixed_matches",
        }
    }
}

/// What the clans' list sorts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClanRanking {
    /// Its level: its experience.
    Level,
    /// Its accepted members.
    Members,
    Totals(TotalsKey),
    Average(Average),
}

/// A registered clan, as a player's tag links it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanRef {
    pub id: u32,
    pub tag: String,
}

/// A player as the site names it: its in-game name and current clan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub account_id: u32,
    pub name: String,
    pub clan: Option<ClanRef>,
}

/// A name an account had, and when it took another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerName {
    pub name: String,
    pub until: u64,
}

/// A player's card: who it is now and its totals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerCard {
    pub player: Named,
    pub level: u8,
    pub experience: u32,
    /// `(skill id, points)` of the skills it has points in, as it took them.
    pub skills: Vec<(u16, u8)>,
    pub totals: Totals,
}

/// A public match of the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchSummary {
    /// The history's number.
    pub id: u64,
    /// The match for good: its recording's name.
    pub replay_id: ReplayId,
    pub info: MatchInfo,
    /// Whether it counts in the totals and top lists.
    pub eligibility: Eligibility,
    /// How many players the history has of it.
    pub players: u32,
}

/// A player's line of a match with who it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchPlayer {
    pub player: Named,
    pub level: u8,
    pub line: PlayerLine,
    pub kits: Vec<KitLine>,
}

/// A public match of a player's: the match, its line and its kits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerMatch {
    pub summary: MatchSummary,
    pub line: PlayerLine,
    pub kits: Vec<KitLine>,
}

/// A player's weapons of one match ([`MatchHistory::held_since`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldMatch {
    pub match_id: i64,
    pub account_id: u32,
    /// Unix seconds.
    pub ended_at: u64,
    /// By items_dict id: `held_ms` and `kills` alone.
    pub weapons: BTreeMap<u16, WeaponCounts>,
}

/// A player's most used items of its public matches, most matches first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favourites {
    pub weapons: Vec<ItemTotals>,
    pub armour: Vec<ItemTotals>,
}

/// One line of the players' top list.
#[derive(Clone, Debug, PartialEq)]
pub struct TopPlayer {
    pub player: Named,
    /// None if the player has no kills with recorded weapon stats.
    pub wall_kill_rate: Option<f64>,
    pub level: u8,
    pub totals: Totals,
}

/// A page of the players' top list.
#[derive(Clone, Debug, PartialEq)]
pub struct TopPage {
    pub players: Vec<TopPlayer>,
    /// Whether the list goes on after them.
    pub more: bool,
}

/// One line of the best single-match scores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BestLine {
    pub player: Named,
    pub summary: MatchSummary,
    pub line: PlayerLine,
}

/// Everything counted, added up: how many players have a counted match, how
/// many counted matches there are, and the players' totals together (their
/// `matches` are lines: a match once a player).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllTime {
    pub players: u64,
    pub matches: u64,
    pub totals: Totals,
}

/// The stretch of time the site's maps and modes views add up
/// ([`MatchHistory::plays`]): the counted public matches that ended at
/// `since` or later, and those that ended at `steps_from` or later counted
/// again by mode in steps of `step` seconds (the modes' trend).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayWindow {
    pub since: u64,
    pub steps_from: u64,
    /// Above 0.
    pub step: u64,
}

/// A match's mode as the history keeps it ([`LobbyMode::number`]): one srp
/// plays, or the number of one it no longer knows, so that a mode taken out
/// of srp leaves its matches in the sums ([`MatchHistory::plays`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptMode {
    Known(LobbyMode),
    Unknown(u8),
}

impl KeptMode {
    pub fn of_number(number: u8) -> Self {
        LobbyMode::of_number(number).map_or(Self::Unknown(number), Self::Known)
    }

    pub fn number(self) -> u8 {
        match self {
            Self::Known(mode) => mode.number(),
            Self::Unknown(number) => number,
        }
    }
}

/// Counted public matches of one map id and mode that ended one way, added
/// up: how many, and their lengths together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    pub map_id: MapId,
    pub mode: KeptMode,
    pub winner: Winner,
    pub matches: u64,
    pub duration_ms: u64,
}

/// How many counted public matches of a mode ended in one step of a
/// [`PlayWindow`] (`step`: its number, from `steps_from`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeStep {
    pub mode: KeptMode,
    pub step: u64,
    pub matches: u64,
}

/// What a [`PlayWindow`] adds up: by map id, mode and winner, and by mode
/// and step. As many rows as such groups, not as matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plays {
    pub played: Vec<Played>,
    pub steps: Vec<ModeStep>,
}

/// A [`Plays`] read, with the newest match the history had then: it holds
/// until another match is written.
struct KeptPlays {
    newest: Option<u64>,
    plays: std::sync::Arc<Plays>,
}

/// The bot runs' matches read ([`MatchHistory::bot_runs`]), with the newest
/// match the history had then: they hold until another match is written.
struct KeptBotRuns {
    newest: Option<u64>,
    matches: std::sync::Arc<Vec<BotMatch>>,
}

/// A registered clan with its totals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanLine {
    pub id: u32,
    pub name: String,
    pub tag: String,
    pub level: u8,
    pub members: u32,
    pub totals: Totals,
}

/// A member of a [`ClanCard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanMember {
    pub player: Named,
    pub commander: bool,
    pub level: u8,
    /// All its public matches, in the clan or not.
    pub totals: Totals,
}

/// A registered clan: its totals and its members with a public match (a
/// name is most often still the login), commander first, then by score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanCard {
    pub clan: ClanLine,
    /// `None` when the commander has no public match.
    pub leader: Option<Named>,
    pub members: Vec<ClanMember>,
}

/// How the site names a clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClanKey<'a> {
    Id(u32),
    Tag(&'a str),
}

/// Writes a match and adds a counted public one to the totals, or of one
/// against the server's bots what its humans did to each other
/// ([`add_against_humans`]), in one transaction. A match of a replay id
/// kept already is not written again: a failed write is retried.
pub(super) fn record(
    connection: &mut Connection,
    record: &MatchRecord,
) -> Result<(), PersistError> {
    let transaction = connection.transaction()?;
    let kept = transaction
        .query_row(
            "SELECT 1 FROM g26_matches WHERE replay_id = ?1",
            [record.replay_id.as_str()],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if kept {
        return Ok(());
    }
    let info = &record.info;
    transaction.execute(
        "INSERT INTO g26_matches (game_match_id, replay_id, ended_at, duration_ms, map_id,
             game_mode, match_level, kind, eligibility, winner, team0_points, team1_points,
             source, played_ms, match_end, team_size, revision, gear_level)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
             ?18)",
        params![
            record.replay_id.match_id(),
            record.replay_id.as_str(),
            info.ended_at.min(i64::MAX as u64) as i64,
            info.duration_ms,
            info.map_id.get(),
            info.mode.number(),
            info.match_level,
            record.kind.as_str(),
            record.kind.eligibility().map(Eligibility::as_str),
            info.winner.as_str(),
            info.team_points[0],
            info.team_points[1],
            record.source.as_str(),
            record.play.map(|play| play.played_ms),
            record.play.map(|play| play.end.as_str()),
            record.play.map(|play| play.team_size),
            record.play.and_then(|play| play.conditions.revision).map(|revision| revision.get()),
            record.play.and_then(|play| play.conditions.gear_level),
        ],
    )?;
    let match_id = transaction.last_insert_rowid();
    let ended_at = info.ended_at.min(i64::MAX as u64) as i64;
    for player in &record.players {
        let line = &player.line;
        let counters = &line.counters;
        transaction.execute(
            "INSERT INTO g26_match_players (match_id, account_id, clan_id, team, place, presence,
                 score, kills, deaths, assists, headshots, grenade_kills, melee_kills,
                 batteries, captures, artefacts, shots, hits, seat, outcome, played_ms, experience,
                 ended_at, whole)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                 ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
            params![
                match_id,
                player.account_id,
                player.clan_id,
                line.team,
                line.place,
                line.presence.as_str(),
                line.score as i64,
                line.kills as i64,
                line.deaths as i64,
                counters.assists as i64,
                counters.headshots as i64,
                counters.grenade_kills as i64,
                counters.melee_kills as i64,
                counters.batteries as i64,
                counters.capture_hundredths as i64,
                counters.artefacts as i64,
                counters.shots as i64,
                counters.hits as i64,
                line.seat,
                line.outcome.as_str(),
                line.played_ms,
                line.experience,
                ended_at,
                record.play.map(|_| player.whole),
            ],
        )?;
        record_kits(&transaction, match_id, player)?;
        record_weapons(&transaction, match_id, player)?;
        if let Some(fights) = player.against_humans {
            transaction.execute(
                "INSERT INTO g26_match_humans (match_id, account_id, kills, headshots,
                     melee_kills, grenade_kills, deaths)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    match_id,
                    player.account_id,
                    fights.kills,
                    fights.headshots,
                    fights.melee_kills,
                    fights.grenade_kills,
                    fights.deaths,
                ],
            )?;
        }
    }
    match record.kind {
        MatchKind::Private | MatchKind::Mission => {}
        MatchKind::VsBots => add_against_humans(&transaction, &record.players)?,
        MatchKind::Public(Eligibility::Counted) => add_counted(&transaction, &record.players)?,
        // A public match that does not count still names its players (a row
        // of zeros): the site names whoever has a public match.
        MatchKind::Public(
            Eligibility::WithBots
            | Eligibility::FewPlayers
            | Eligibility::Short
            | Eligibility::NoResult,
        ) => {
            for player in &record.players {
                add_totals(
                    &transaction,
                    "g26_player_totals",
                    "account_id",
                    player.account_id,
                    &Totals::default(),
                )?;
            }
        }
    }
    transaction.commit()?;
    Ok(())
}

/// Adds a counted public match to the totals: each player's line, the items
/// its kits held and its weapons; each clan once, whoever of it played
/// (members on both sides: it neither won nor lost).
fn add_counted(transaction: &Transaction, players: &[PlayerRecord]) -> Result<(), PersistError> {
    let mut clans: BTreeMap<u32, Totals> = BTreeMap::new();
    for player in players {
        let own = Totals::of_match(&player.line);
        add_totals(
            transaction,
            "g26_player_totals",
            "account_id",
            player.account_id,
            &own,
        )?;
        add_items(transaction, player)?;
        add_weapons(transaction, player)?;
        if let Some(clan_id) = player.clan_id {
            clans
                .entry(clan_id)
                .and_modify(|clan| *clan = clan.with_member(&own))
                .or_insert(own);
        }
    }
    for (clan_id, mut totals) in clans {
        if totals.wins > 0 && totals.losses > 0 {
            (totals.wins, totals.losses) = (0, 0);
        }
        add_totals(transaction, "g26_clan_totals", "clan_id", clan_id, &totals)?;
    }
    Ok(())
}

/// Adds what the humans of a match against the server's bots did to each
/// other to their totals and their clans' ([`Totals::against_humans`]): a
/// mixed match, no win, loss or score, which its bots shaped; a clan's once,
/// whoever of it fought. A player who killed no human there and died at no
/// human's hand adds nothing.
fn add_against_humans(
    transaction: &Transaction,
    players: &[PlayerRecord],
) -> Result<(), PersistError> {
    let mut clans: BTreeMap<u32, Totals> = BTreeMap::new();
    for player in players {
        let Some(fights) = player.against_humans else {
            continue;
        };
        let own = Totals::against_humans(fights, player.line.played_ms);
        add_totals(
            transaction,
            "g26_player_totals",
            "account_id",
            player.account_id,
            &own,
        )?;
        if let Some(clan_id) = player.clan_id {
            clans
                .entry(clan_id)
                .and_modify(|clan| *clan = clan.with_member(&own))
                .or_insert(own);
        }
    }
    for (clan_id, totals) in clans {
        add_totals(transaction, "g26_clan_totals", "clan_id", clan_id, &totals)?;
    }
    Ok(())
}

/// The `g26_meta` key that says the public matches of two to five accounts
/// written `few_players` (six were needed until 2026-12-04) were counted
/// again ([`recount_few_players`]); its value: how many were counted.
pub(super) const FEW_PLAYERS_RECOUNTED: &str = "few_players_recounted";

/// What [`recount_few_players`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recount {
    /// Made `counted` and added to the totals.
    pub counted: usize,
    /// Of two accounts or more, left `few_players`: under five minutes, or
    /// no line with a number.
    pub left: usize,
}

/// Counts again, once in the database's life ([`FEW_PLAYERS_RECOUNTED`]),
/// the public matches written `few_players` before two accounts were enough
/// (the owner, 2026-12-04), as [`record`] counts a new one, by the best
/// evidence kept: the play time without the warm-up is not kept, so the
/// longer of the match's length and its longest line stands for it; whether
/// a snapshot was trusted is not kept, so a line with any score, kill or
/// death stands for that (an untrusted match has no numbers). A match whose
/// evidence falls short stays as it was. No bot played in one: that is
/// `with_bots`, judged first. One transaction with its mark: a recount that
/// is cut off left nothing.
pub(super) fn recount_few_players(
    connection: &mut Connection,
) -> Result<Option<Recount>, PersistError> {
    let transaction = connection.transaction()?;
    let done: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM g26_meta WHERE key = ?1)",
        [FEW_PLAYERS_RECOUNTED],
        |row| row.get(0),
    )?;
    if done {
        return Ok(None);
    }
    let matches: Vec<(i64, u32)> = transaction
        .prepare(
            "SELECT id, duration_ms FROM g26_matches
             WHERE kind = 'public' AND eligibility = 'few_players' ORDER BY id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut recount = Recount {
        counted: 0,
        left: 0,
    };
    for (match_id, duration_ms) in matches {
        let players = players_of(&transaction, match_id)?;
        let played = players
            .iter()
            .map(|player| player.line.played_ms)
            .fold(duration_ms, u32::max);
        let numbers = players.iter().any(|player| {
            let line = &player.line;
            line.score > 0 || line.kills > 0 || line.deaths > 0
        });
        match Eligibility::of(false, players.len(), Some(played), numbers) {
            Eligibility::Counted => {
                transaction.execute(
                    "UPDATE g26_matches SET eligibility = 'counted' WHERE id = ?1",
                    [match_id],
                )?;
                add_counted(&transaction, &players)?;
                recount.counted += 1;
            }
            Eligibility::FewPlayers => {}
            Eligibility::WithBots | Eligibility::Short | Eligibility::NoResult => {
                recount.left += 1;
            }
        }
    }
    transaction.execute(
        "INSERT INTO g26_meta (key, value) VALUES (?1, ?2)",
        params![FEW_PLAYERS_RECOUNTED, recount.counted as i64],
    )?;
    transaction.commit()?;
    Ok(Some(recount))
}

/// The `g26_meta` key that says the history's rows of retired copies were
/// made their plain items' ([`retired_to_plain`]); its value: the rows
/// changed. The first pass (`history_retired_made_plain`, revision 91) ran
/// before the Snow-20 pieces were retired (revision 100): this one makes
/// theirs plain too.
pub(super) const RETIRED_MADE_PLAIN: &str = "history_retired_made_plain_2";

/// The `g26_meta` key [`retired_to_plain`] sets once it made every row of a form of a part set
/// (the AK-74's, the RPD's bipod, the parts 0.69d0 guns wear; the retired PPSh-41 "Drum", the
/// PPSh wearing the drum) its base's. Run again for records written since v101.
pub(super) const FORMS_MADE_BASE: &str = "history_forms_made_base_2";

/// A copy no longer in the game and the plain item an owned one is made
/// (`survarium`'s `retired_items`). A plain item is never a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CopyToPlain {
    pub copy: u16,
    pub plain: u16,
}

impl CopyToPlain {
    /// Current alternate forms and the removed weapon forms. A server upgrading
    /// directly from before v101 can still have rows of the separately sold Drum.
    pub fn forms(dictionary: &Dictionary) -> Vec<Self> {
        let forms = dictionary.items.iter().filter_map(|item| Some(Self { copy: item.dict_id, plain: item.form_of? }));
        let legacy = dictionary.part_sets.iter().flat_map(|set| {
            set.legacy.keys().map(move |&copy| Self { copy, plain: set.base() })
        });
        let retired = survarium::v026g::retired_items::COPIES.iter().filter_map(|retired| {
            let plain = dictionary.base_of(retired.plain);
            (plain != retired.plain).then_some(Self { copy: retired.copy, plain })
        });
        forms.chain(legacy).chain(retired).collect()
    }

    /// Every copy no longer in the game, by its id.
    pub fn all() -> Vec<Self> {
        survarium::v026g::retired_items::COPIES
            .iter()
            .map(|retired| Self {
                copy: retired.copy,
                plain: survarium::v026g::retired_items::current_in(Dictionary::shared(), retired.copy),
            })
            .collect()
    }
}

/// What [`retired_to_plain`] made of one copy's rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlainRows {
    /// The matches with a row of it.
    pub matches: usize,
    /// Its rows of what a player did with it in a match; of them, those
    /// added to the plain item's row of the same match and player.
    pub weapon_rows: usize,
    pub weapon_rows_added: usize,
    /// Its rows of what a kit held.
    pub kit_items: usize,
    /// Its rows of the players' totals by weapon and by item.
    pub weapon_totals: usize,
    pub item_totals: usize,
}

impl PlainRows {
    fn changed(&self) -> usize {
        self.weapon_rows + self.kit_items + self.weapon_totals + self.item_totals
    }
}

/// Makes every row of the history that names a retired copy name its plain
/// item, once in the database's life ([`RETIRED_MADE_PLAIN`]; the owner,
/// 2026-12-10: the favourite weapon and every number by item count a copy as
/// what it is now). Each match's rows, as [`record`] would have written them
/// had the player held the plain item: a weapon's counters added to the
/// plain item's of the same match and player (the longest kill: the
/// longer), a kit's item renamed; the totals as [`add_counted`] would have
/// added those up: a match that had both counts once. The recordings are not
/// touched. One transaction with its mark: a run that is cut off left
/// nothing. A new match names no copy: an owned one is its plain item from
/// the account's load (`items_rules::retired_items_to_plain`). Returns each
/// copy that had rows, with them.
/// With [`FORMS_MADE_BASE`] for `mark`, the forms' rows made their bases' the same way.
pub(super) fn retired_to_plain(
    connection: &mut Connection,
    mark: &str,
    retired: &[CopyToPlain],
) -> Result<Option<Vec<(CopyToPlain, PlainRows)>>, PersistError> {
    let transaction = connection.transaction()?;
    let done: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM g26_meta WHERE key = ?1)",
        [mark],
        |row| row.get(0),
    )?;
    if done {
        return Ok(None);
    }
    let mut made = Vec::new();
    for &pair in retired {
        let ids = params![pair.copy, pair.plain];
        let of_copy = |sql: &str| -> rusqlite::Result<usize> {
            transaction.query_row(sql, [pair.copy], |row| row.get(0))
        };
        let rows = PlainRows {
            matches: of_copy(
                "SELECT COUNT(*) FROM (SELECT match_id FROM g26_match_weapons WHERE dict_id = ?1
                     UNION SELECT match_id FROM g26_match_kit_items WHERE dict_id = ?1)",
            )?,
            weapon_rows: of_copy("SELECT COUNT(*) FROM g26_match_weapons WHERE dict_id = ?1")?,
            weapon_rows_added: transaction.query_row(
                "SELECT COUNT(*) FROM g26_match_weapons a JOIN g26_match_weapons b
                     ON b.match_id = a.match_id AND b.account_id = a.account_id AND b.dict_id = ?2
                 WHERE a.dict_id = ?1",
                ids,
                |row| row.get(0),
            )?,
            kit_items: 0,
            weapon_totals: 0,
            item_totals: 0,
        };
        // The totals first, while the matches still tell which had both.
        let weapon_totals = transaction.execute(
            &format!(
                "WITH both_held AS (
                     SELECT a.account_id, COUNT(*) AS matches
                     FROM g26_match_weapons a
                     JOIN g26_match_weapons b ON b.match_id = a.match_id
                         AND b.account_id = a.account_id AND b.dict_id = ?2
                     JOIN g26_matches m ON m.id = a.match_id
                     WHERE a.dict_id = ?1 AND m.kind = 'public' AND m.eligibility = 'counted'
                     GROUP BY a.account_id)
                 INSERT INTO g26_player_weapons (account_id, dict_id, matches, {WEAPON})
                 SELECT c.account_id, ?2, c.matches - coalesce(o.matches, 0), {WEAPON}
                 FROM g26_player_weapons c LEFT JOIN both_held o ON o.account_id = c.account_id
                 WHERE c.dict_id = ?1
                 ON CONFLICT(account_id, dict_id) DO UPDATE SET
                     matches = matches + excluded.matches, {WEAPON_SUMS}"
            ),
            ids,
        )?;
        transaction.execute("DELETE FROM g26_player_weapons WHERE dict_id = ?1", [pair.copy])?;
        let item_totals = transaction.execute(
            "WITH both_held AS (
                 SELECT a.account_id, COUNT(DISTINCT a.match_id) AS matches
                 FROM g26_match_kit_items a
                 JOIN g26_match_kit_items b ON b.match_id = a.match_id
                     AND b.account_id = a.account_id AND b.dict_id = ?2
                 JOIN g26_matches m ON m.id = a.match_id
                 WHERE a.dict_id = ?1 AND m.kind = 'public' AND m.eligibility = 'counted'
                 GROUP BY a.account_id)
             INSERT INTO g26_player_items (account_id, dict_id, gear, matches)
             SELECT c.account_id, ?2, c.gear, c.matches - coalesce(o.matches, 0)
             FROM g26_player_items c LEFT JOIN both_held o ON o.account_id = c.account_id
             WHERE c.dict_id = ?1
             ON CONFLICT(account_id, dict_id) DO UPDATE SET matches = matches + excluded.matches",
            ids,
        )?;
        transaction.execute("DELETE FROM g26_player_items WHERE dict_id = ?1", [pair.copy])?;
        transaction.execute(
            &format!(
                "INSERT INTO g26_match_weapons (match_id, account_id, dict_id, {WEAPON})
                 SELECT match_id, account_id, ?2, {WEAPON} FROM g26_match_weapons WHERE dict_id = ?1
                 ON CONFLICT(match_id, account_id, dict_id) DO UPDATE SET {WEAPON_SUMS}"
            ),
            ids,
        )?;
        transaction.execute("DELETE FROM g26_match_weapons WHERE dict_id = ?1", [pair.copy])?;
        let kit_items = transaction.execute(
            "UPDATE g26_match_kit_items SET dict_id = ?2 WHERE dict_id = ?1",
            ids,
        )?;
        let rows = PlainRows { kit_items, weapon_totals, item_totals, ..rows };
        if rows.changed() > 0 {
            made.push((pair, rows));
        }
    }
    let changed: usize = made.iter().map(|(_, rows)| rows.changed()).sum();
    transaction.execute(
        "INSERT INTO g26_meta (key, value) VALUES (?1, ?2)",
        params![mark, changed as i64],
    )?;
    transaction.commit()?;
    Ok(Some(made))
}

/// A written match's players as [`record`] was given them: line, clan of
/// then, kits and weapons.
fn players_of(
    transaction: &Transaction,
    match_id: i64,
) -> Result<Vec<PlayerRecord>, PersistError> {
    let mut kits = kits_of(&mut transaction.prepare_cached(&kits_query(""))?, [match_id])?;
    let mut weapons: BTreeMap<u32, BTreeMap<u16, WeaponCounts>> = BTreeMap::new();
    {
        let mut statement = transaction.prepare_cached(&format!(
            "SELECT account_id, dict_id, {WEAPON} FROM g26_match_weapons WHERE match_id = ?1"
        ))?;
        let mut rows = statement.query([match_id])?;
        while let Some(row) = rows.next()? {
            let mut values = [0; WEAPON_COLUMNS];
            for (index, value) in values.iter_mut().enumerate() {
                *value = u64_at(row, 2 + index)?;
            }
            weapons
                .entry(row.get(0)?)
                .or_default()
                .insert(row.get(1)?, WeaponCounts::of_values(values));
        }
    }
    let mut statement = transaction.prepare_cached(&format!(
        "SELECT p.account_id, p.clan_id, p.whole, {LINE} FROM g26_match_players p
         WHERE p.match_id = ?1 ORDER BY p.seat"
    ))?;
    let players = statement
        .query_map([match_id], |row| {
            let account_id: u32 = row.get(0)?;
            Ok(PlayerRecord {
                account_id,
                clan_id: row.get(1)?,
                line: line_at(row, 3)?,
                kits: kits.remove(&account_id).unwrap_or_default(),
                weapons: weapons.remove(&account_id).unwrap_or_default(),
                whole: row.get::<_, Option<bool>>(2)?.unwrap_or(false),
                against_humans: None,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(players)
}

impl Totals {
    /// A player's line of one match.
    fn of_match(line: &PlayerLine) -> Self {
        Self {
            matches: 1,
            mixed_matches: 0,
            wins: u64::from(line.outcome == Outcome::Won),
            losses: u64::from(line.outcome == Outcome::Lost),
            score: line.score,
            kills: line.kills,
            deaths: line.deaths,
            counters: line.counters,
            played_ms: u64::from(line.played_ms),
            earned: Earned::of_line(line),
        }
    }

    /// What a player of a match against the server's bots did to its other
    /// humans, in its `played_ms` there: a mixed match, its kills, deaths and
    /// the kinds of kill, and the time; no win, loss or score.
    fn against_humans(fights: AgainstHumans, played_ms: u32) -> Self {
        Self {
            mixed_matches: 1,
            kills: u64::from(fights.kills),
            deaths: u64::from(fights.deaths),
            counters: Counters {
                headshots: u64::from(fights.headshots),
                melee_kills: u64::from(fights.melee_kills),
                grenade_kills: u64::from(fights.grenade_kills),
                ..Counters::default()
            },
            played_ms: u64::from(played_ms),
            ..Self::default()
        }
    }

    /// Every match the totals count: the counted public ones and the mixed.
    pub fn all_matches(&self) -> u64 {
        self.matches + self.mixed_matches
    }

    /// A clan's one match with another member's line of it added: still
    /// one match, won if any member won it and lost if any lost it (both:
    /// [`record`] counts neither), the rest added up.
    fn with_member(&self, member: &Self) -> Self {
        Self {
            matches: self.matches.max(member.matches),
            mixed_matches: self.mixed_matches.max(member.mixed_matches),
            wins: self.wins.max(member.wins),
            losses: self.losses.max(member.losses),
            ..self.plus(member)
        }
    }

    /// Both added up.
    fn plus(&self, more: &Self) -> Self {
        let (own, theirs) = (&self.counters, &more.counters);
        Self {
            matches: self.matches + more.matches,
            mixed_matches: self.mixed_matches + more.mixed_matches,
            wins: self.wins + more.wins,
            losses: self.losses + more.losses,
            score: self.score + more.score,
            kills: self.kills + more.kills,
            deaths: self.deaths + more.deaths,
            counters: Counters {
                assists: own.assists + theirs.assists,
                headshots: own.headshots + theirs.headshots,
                grenade_kills: own.grenade_kills + theirs.grenade_kills,
                melee_kills: own.melee_kills + theirs.melee_kills,
                batteries: own.batteries + theirs.batteries,
                capture_hundredths: own.capture_hundredths + theirs.capture_hundredths,
                artefacts: own.artefacts + theirs.artefacts,
                shots: own.shots + theirs.shots,
                hits: own.hits + theirs.hits,
            },
            played_ms: self.played_ms + more.played_ms,
            earned: self.earned.plus(more.earned),
        }
    }
}

/// Writes the kits `player` used in the match `match_id` and what they
/// held.
fn record_kits(
    transaction: &Transaction,
    match_id: i64,
    player: &PlayerRecord,
) -> Result<(), PersistError> {
    for kit in &player.kits {
        let counts = &kit.counts;
        transaction.execute(
            "INSERT INTO g26_match_kits (match_id, account_id, kit, kills, headshots, shots, hits)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                match_id,
                player.account_id,
                kit.kit,
                counts.kills as i64,
                counts.headshots as i64,
                counts.shots as i64,
                counts.hits as i64,
            ],
        )?;
        for item in &kit.items {
            transaction.execute(
                "INSERT INTO g26_match_kit_items (match_id, account_id, kit, slot, dict_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    match_id,
                    player.account_id,
                    kit.kit,
                    item.slot.number(),
                    item.dict_id
                ],
            )?;
        }
    }
    Ok(())
}

/// The counters of a [`WeaponCounts`], as both weapon tables name them
/// ([`WEAPON_COLUMNS`] of them, [`WeaponCounts::values`]' order).
const WEAPON: &str = "kills, headshots, wall_kills, ricochet_kills, deaths, shots, hits, damage,
     kill_distance_dm, longest_kill_dm, held_ms";
const WEAPON_COLUMNS: usize = 11;
/// A row of [`WEAPON`] with another's (`excluded`) added: the counters
/// summed, the longest kill the longer.
const WEAPON_SUMS: &str = "kills = kills + excluded.kills, headshots = headshots + excluded.headshots,
     wall_kills = wall_kills + excluded.wall_kills,
     ricochet_kills = ricochet_kills + excluded.ricochet_kills,
     deaths = deaths + excluded.deaths, shots = shots + excluded.shots,
     hits = hits + excluded.hits, damage = damage + excluded.damage,
     kill_distance_dm = kill_distance_dm + excluded.kill_distance_dm,
     longest_kill_dm = max(longest_kill_dm, excluded.longest_kill_dm),
     held_ms = held_ms + excluded.held_ms";

/// A [`WeaponCounts`]' values as SQLite keeps them.
fn weapon_values(counts: &WeaponCounts) -> [i64; WEAPON_COLUMNS] {
    counts
        .values()
        .map(|value| value.min(i64::MAX as u64) as i64)
}

/// Writes what `player` did with each weapon in the match `match_id`.
fn record_weapons(
    transaction: &Transaction,
    match_id: i64,
    player: &PlayerRecord,
) -> Result<(), PersistError> {
    for (&dict_id, counts) in &player.weapons {
        let [a, b, c, d, e, f, g, h, i, j, k] = weapon_values(counts);
        transaction.execute(
            &format!(
                "INSERT INTO g26_match_weapons (match_id, account_id, dict_id, {WEAPON})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"
            ),
            params![
                match_id,
                player.account_id,
                dict_id,
                a,
                b,
                c,
                d,
                e,
                f,
                g,
                h,
                i,
                j,
                k
            ],
        )?;
    }
    Ok(())
}

/// Adds a counted public match to `player`'s weapon totals.
fn add_weapons(transaction: &Transaction, player: &PlayerRecord) -> Result<(), PersistError> {
    for (&dict_id, counts) in &player.weapons {
        let [a, b, c, d, e, f, g, h, i, j, k] = weapon_values(counts);
        transaction.execute(
            &format!(
                "INSERT INTO g26_player_weapons (account_id, dict_id, matches, {WEAPON})
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(account_id, dict_id) DO UPDATE SET
                     matches = matches + 1, {WEAPON_SUMS}"
            ),
            params![player.account_id, dict_id, a, b, c, d, e, f, g, h, i, j, k],
        )?;
    }
    Ok(())
}

/// Adds a counted public match to `player`'s item totals: each item the
/// kits it used held, once.
fn add_items(transaction: &Transaction, player: &PlayerRecord) -> Result<(), PersistError> {
    let held: BTreeMap<u16, Gear> = player
        .kits
        .iter()
        .flat_map(|kit| &kit.items)
        .map(|item| (item.dict_id, item.slot.gear()))
        .collect();
    for (dict_id, gear) in held {
        transaction.execute(
            "INSERT INTO g26_player_items (account_id, dict_id, gear, matches)
             VALUES (?1, ?2, ?3, 1)
             ON CONFLICT(account_id, dict_id) DO UPDATE SET matches = matches + 1",
            params![player.account_id, dict_id, gear.as_str()],
        )?;
    }
    Ok(())
}

/// Adds one match's `totals` to the row of `id` in `table`.
fn add_totals(
    transaction: &Transaction,
    table: &str,
    key: &str,
    id: u32,
    totals: &Totals,
) -> Result<(), PersistError> {
    let counters = &totals.counters;
    transaction.execute(
        &format!(
            "INSERT INTO {table} ({key}, matches, wins, losses, score, kills, deaths, assists,
                 headshots, grenade_kills, melee_kills, batteries, captures, artefacts, shots, hits,
                 played_ms, experience, experience_played_ms, mixed_matches)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                 ?18, ?19, ?20)
             ON CONFLICT({key}) DO UPDATE SET
                 matches = matches + excluded.matches, wins = wins + excluded.wins,
                 losses = losses + excluded.losses,
                 score = score + excluded.score, kills = kills + excluded.kills,
                 deaths = deaths + excluded.deaths, assists = assists + excluded.assists,
                 headshots = headshots + excluded.headshots,
                 grenade_kills = grenade_kills + excluded.grenade_kills,
                 melee_kills = melee_kills + excluded.melee_kills,
                 batteries = batteries + excluded.batteries,
                 captures = captures + excluded.captures,
                 artefacts = artefacts + excluded.artefacts,
                 shots = shots + excluded.shots, hits = hits + excluded.hits,
                 played_ms = played_ms + excluded.played_ms,
                 experience = experience + excluded.experience,
                 experience_played_ms = experience_played_ms + excluded.experience_played_ms,
                 mixed_matches = mixed_matches + excluded.mixed_matches"
        ),
        params![
            id,
            totals.matches as i64,
            totals.wins as i64,
            totals.losses as i64,
            totals.score as i64,
            totals.kills as i64,
            totals.deaths as i64,
            counters.assists as i64,
            counters.headshots as i64,
            counters.grenade_kills as i64,
            counters.melee_kills as i64,
            counters.batteries as i64,
            counters.capture_hundredths as i64,
            counters.artefacts as i64,
            counters.shots as i64,
            counters.hits as i64,
            totals.played_ms as i64,
            totals.earned.experience as i64,
            totals.earned.played_ms as i64,
            totals.mixed_matches as i64,
        ],
    )?;
    Ok(())
}

/// The columns a [`Named`] is read from, `a` being `g26_accounts`: id,
/// name, clan id, clan tag (four).
const NAMED: &str = "a.account_id, a.name, c.clan_id, c.tag";
const _: () = assert!(status::ACCEPTED == 0);
/// Joins the account's current registered clan to `a` (status 0:
/// accepted).
const CLAN_JOIN: &str = "LEFT JOIN g26_clan_members cm
         ON cm.account_id = a.account_id AND cm.status = 0
     LEFT JOIN g26_clans c ON c.clan_id = cm.clan_id AND c.registered != 0";
/// The columns of a [`MatchSummary`] of a public match `m`
/// ([`SUMMARY_COLUMNS`]).
const SUMMARY: &str = "m.id, m.ended_at, m.duration_ms, m.map_id, m.game_mode, m.match_level,
     m.winner, m.team0_points, m.team1_points,
     (SELECT COUNT(*) FROM g26_match_players n WHERE n.match_id = m.id), m.eligibility,
     m.replay_id";
const SUMMARY_COLUMNS: usize = 12;
/// The columns of a [`PlayerLine`] of `p` (nineteen).
const LINE: &str = "p.team, p.place, p.presence, p.score, p.kills, p.deaths, p.assists,
     p.headshots, p.grenade_kills, p.melee_kills, p.batteries, p.captures, p.artefacts, p.shots,
     p.hits, p.seat, p.outcome, p.played_ms, p.experience";
/// The columns of [`Totals`] of `t` ([`TOTALS_COLUMNS`]).
const TOTALS_COLUMNS: usize = 19;
const TOTALS: &str = "t.matches, t.wins, t.losses, t.score, t.kills, t.deaths, t.assists, t.headshots,
     t.grenade_kills, t.melee_kills, t.batteries, t.captures, t.artefacts, t.shots, t.hits,
     t.played_ms, t.experience, t.experience_played_ms, t.mixed_matches";
/// The [`Totals`] of the lines `p` of counted public matches added up, in [`TOTALS`]' order (the
/// matches: their count).
const LINE_SUMS: &str = "COUNT(*), SUM(p.outcome = 'won'), SUM(p.outcome = 'lost'), SUM(p.score),
     SUM(p.kills), SUM(p.deaths), SUM(p.assists), SUM(p.headshots), SUM(p.grenade_kills),
     SUM(p.melee_kills), SUM(p.batteries), SUM(p.captures), SUM(p.artefacts), SUM(p.shots),
     SUM(p.hits), SUM(p.played_ms), SUM(p.experience),
     SUM(CASE WHEN p.experience IS NULL THEN 0 ELSE p.played_ms END), 0";
/// What a human did to the other humans of a mixed match, of `h`
/// (`g26_match_humans`), with its time there, of its line `p` (six).
const FIGHTS: &str = "h.kills, h.headshots, h.melee_kills, h.grenade_kills, h.deaths, p.played_ms";
/// [`FIGHTS`] at `at`, as the totals add them up ([`Totals::against_humans`]).
fn fights_at(row: &Row, at: usize) -> rusqlite::Result<Totals> {
    let fights = AgainstHumans {
        kills: row.get(at)?,
        headshots: row.get(at + 1)?,
        melee_kills: row.get(at + 2)?,
        grenade_kills: row.get(at + 3)?,
        deaths: row.get(at + 4)?,
    };
    Ok(Totals::against_humans(fights, row.get(at + 5)?))
}
/// A match's kits and what they held, of `k` and `i`, by account and
/// place, then slot (eight columns: account, kit, its four counters, slot,
/// dict id); `{filter}` narrows `k` further.
fn kits_query(filter: &str) -> String {
    format!(
        "SELECT k.account_id, k.kit, k.kills, k.headshots, k.shots, k.hits, i.slot, i.dict_id
         FROM g26_match_kits k LEFT JOIN g26_match_kit_items i
             ON i.match_id = k.match_id AND i.account_id = k.account_id AND i.kit = k.kit
         WHERE k.match_id = ?1 {filter}
         ORDER BY k.account_id, k.kit, i.slot"
    )
}
/// A player's items of a gear, most matches first.
const FAVOURITES: &str = "SELECT dict_id, matches
     FROM g26_player_items WHERE account_id = ?1 AND gear = ?2
     ORDER BY matches DESC, dict_id DESC LIMIT ?3";

/// The rows of [`kits_query`], by account.
fn kits_of(
    statement: &mut rusqlite::CachedStatement,
    params: impl rusqlite::Params,
) -> rusqlite::Result<BTreeMap<u32, Vec<KitLine>>> {
    let mut kits: BTreeMap<u32, Vec<KitLine>> = BTreeMap::new();
    let mut rows = statement.query(params)?;
    while let Some(row) = rows.next()? {
        let account_id: u32 = row.get(0)?;
        let kit: u8 = row.get(1)?;
        let lines = kits.entry(account_id).or_default();
        if lines.last().is_none_or(|line| line.kit != kit) {
            lines.push(KitLine {
                kit,
                counts: counts_at(row, 2)?,
                items: Vec::new(),
            });
        }
        if let Some(slot) = row.get::<_, Option<i64>>(6)? {
            let slot = usize::try_from(slot)
                .ok()
                .and_then(GearSlot::of)
                .ok_or_else(|| bad("slot", &slot.to_string()))?;
            let line = lines.last_mut().expect("pushed above");
            line.items.push(KitItem {
                slot,
                dict_id: row.get(7)?,
            });
        }
    }
    Ok(kits)
}

fn counts_at(row: &Row, at: usize) -> rusqlite::Result<KitCounts> {
    Ok(KitCounts {
        kills: u64_at(row, at)?,
        headshots: u64_at(row, at + 1)?,
        shots: u64_at(row, at + 2)?,
        hits: u64_at(row, at + 3)?,
    })
}

fn bad(what: &str, text: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        format!("{what} {text:?}").into(),
    )
}

/// A name of `g26_account_names n` the site may say: none an administrator
/// took from the account.
const SAID: &str = "NOT EXISTS (SELECT 1 FROM g26_admin_actions x
     WHERE x.account_id = n.account_id AND x.kind = 'nickname' AND x.before = n.name)";

fn u64_at(row: &Row, index: usize) -> rusqlite::Result<u64> {
    Ok(row.get::<_, Option<i64>>(index)?.unwrap_or(0).max(0) as u64)
}

fn named_at(row: &Row, at: usize) -> rusqlite::Result<Named> {
    let clan = match (
        row.get::<_, Option<u32>>(at + 2)?,
        row.get::<_, Option<String>>(at + 3)?,
    ) {
        (Some(id), Some(tag)) => Some(ClanRef { id, tag }),
        _ => None,
    };
    Ok(Named {
        account_id: row.get(at)?,
        name: row.get(at + 1)?,
        clan,
    })
}

fn summary_at(row: &Row, at: usize) -> rusqlite::Result<MatchSummary> {
    let winner: String = row.get(at + 6)?;
    let mode: u8 = row.get(at + 4)?;
    let eligibility: String = row.get(at + 10)?;
    let replay_id: String = row.get(at + 11)?;
    Ok(MatchSummary {
        id: u64_at(row, at)?,
        replay_id: ReplayId::parse(&replay_id).ok_or_else(|| bad("replay id", &replay_id))?,
        info: MatchInfo {
            ended_at: u64_at(row, at + 1)?,
            duration_ms: row.get(at + 2)?,
            map_id: MapId::new(row.get(at + 3)?),
            mode: LobbyMode::of_number(mode)
                .ok_or_else(|| bad("game mode", &mode.to_string()))?,
            match_level: row.get(at + 5)?,
            winner: Winner::parse(&winner).ok_or_else(|| bad("winner", &winner))?,
            team_points: [row.get(at + 7)?, row.get(at + 8)?],
        },
        players: row.get(at + 9)?,
        eligibility: Eligibility::parse(&eligibility)
            .ok_or_else(|| bad("eligibility", &eligibility))?,
    })
}

fn line_at(row: &Row, at: usize) -> rusqlite::Result<PlayerLine> {
    let presence: String = row.get(at + 2)?;
    let outcome: String = row.get(at + 16)?;
    Ok(PlayerLine {
        team: row.get(at)?,
        place: row.get(at + 1)?,
        seat: row.get(at + 15)?,
        presence: Presence::parse(&presence).ok_or_else(|| bad("presence", &presence))?,
        outcome: Outcome::parse(&outcome).ok_or_else(|| bad("outcome", &outcome))?,
        score: u64_at(row, at + 3)?,
        kills: u64_at(row, at + 4)?,
        deaths: u64_at(row, at + 5)?,
        counters: Counters {
            assists: u64_at(row, at + 6)?,
            headshots: u64_at(row, at + 7)?,
            grenade_kills: u64_at(row, at + 8)?,
            melee_kills: u64_at(row, at + 9)?,
            batteries: u64_at(row, at + 10)?,
            capture_hundredths: u64_at(row, at + 11)?,
            artefacts: u64_at(row, at + 12)?,
            shots: u64_at(row, at + 13)?,
            hits: u64_at(row, at + 14)?,
        },
        played_ms: row.get(at + 17)?,
        experience: row.get(at + 18)?,
    })
}

/// [`Totals`] at `at`.
fn totals_at(row: &Row, at: usize) -> rusqlite::Result<Totals> {
    Ok(Totals {
        matches: u64_at(row, at)?,
        wins: u64_at(row, at + 1)?,
        losses: u64_at(row, at + 2)?,
        score: u64_at(row, at + 3)?,
        kills: u64_at(row, at + 4)?,
        deaths: u64_at(row, at + 5)?,
        counters: Counters {
            assists: u64_at(row, at + 6)?,
            headshots: u64_at(row, at + 7)?,
            grenade_kills: u64_at(row, at + 8)?,
            melee_kills: u64_at(row, at + 9)?,
            batteries: u64_at(row, at + 10)?,
            capture_hundredths: u64_at(row, at + 11)?,
            artefacts: u64_at(row, at + 12)?,
            shots: u64_at(row, at + 13)?,
            hits: u64_at(row, at + 14)?,
        },
        played_ms: u64_at(row, at + 15)?,
        earned: Earned {
            experience: u64_at(row, at + 16)?,
            played_ms: u64_at(row, at + 17)?,
        },
        mixed_matches: u64_at(row, at + 18)?,
    })
}

fn level_of(experience: u32) -> u8 {
    level_at(experience).0
}

/// The history as the site reads it: public matches only, on read-only
/// connections of its own. The file is in WAL mode
/// ([`super::SqliteGameRepository::open`]), so a read never waits for the
/// writer nor the writer for a read. Every query is an indexed lookup of at
/// most [`MatchHistory::MAX_ROWS`] rows (a clan card's members: up to
/// `clans::MAX_MEMBERS`; a list a `keep` filters reads up to
/// [`MatchHistory::MAX_READ`]; a player's matches by another number than
/// their end sort all its lines).
pub struct MatchHistory {
    /// A slow request holds one; when all are busy the next waits.
    connections: Vec<Mutex<Connection>>,
    /// The connection a read waits for when all are busy, in turn.
    next: AtomicUsize,
    /// The maps and modes views' sums ([`Self::plays`]) by window, each
    /// kept until a match is written.
    plays: Mutex<BTreeMap<PlayWindow, KeptPlays>>,
    /// The bot runs' matches ([`Self::bot_runs`]).
    bot_runs: Mutex<Option<KeptBotRuns>>,
}

impl MatchHistory {
    /// The most rows a list gives.
    pub const MAX_ROWS: usize = 50;
    /// The most players a page of the top list may come after.
    pub const MAX_AFTER: usize = 10_000;
    /// The most rows a list that a `keep` filters (`top`, `best`) reads to
    /// find its [`Self::MAX_ROWS`]: the ones `keep` leaves out (the banned,
    /// which the accounts' store knows) are read past.
    pub const MAX_READ: usize = 500;
    /// How many requests read at once: the host has one CPU, the rest wait.
    pub const READERS: usize = 4;

    /// Opens the file at `path`, which [`super::SqliteGameRepository`]
    /// made, put in WAL mode and brought to this schema.
    pub(super) fn open(path: &Path) -> Result<Self, PersistError> {
        let connections = (0..Self::READERS)
            .map(|_| {
                let connection = Connection::open_with_flags(
                    path,
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                )?;
                connection.execute_batch("PRAGMA busy_timeout = 2000;")?;
                Ok(Mutex::new(connection))
            })
            .collect::<Result<_, PersistError>>()?;
        Ok(Self {
            connections,
            next: AtomicUsize::new(0),
            plays: Mutex::new(BTreeMap::new()),
            bot_runs: Mutex::new(None),
        })
    }

    /// A free connection, else the next one in turn once it is free.
    fn reader(&self) -> MutexGuard<'_, Connection> {
        for connection in &self.connections {
            match connection.try_lock() {
                Ok(connection) => return connection,
                Err(TryLockError::Poisoned(poisoned)) => return poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => {}
            }
        }
        let turn = self.next.fetch_add(1, Ordering::Relaxed) % self.connections.len();
        self.connections[turn].locked()
    }

    /// The account with this in-game name (Latin letters in any case), of
    /// those with a public match: a name is most often still the login, so
    /// no other account is ever found. With no account of the name now,
    /// the one that left it last ([`Self::former_names`]).
    pub fn account_by_name(&self, name: &str) -> Result<Option<u32>, PersistError> {
        let connection = self.reader();
        let now = connection
            .query_row(
                "SELECT a.account_id FROM g26_accounts a
                 JOIN g26_player_totals t ON t.account_id = a.account_id
                 WHERE a.name = ?1 COLLATE NOCASE
                 ORDER BY a.account_id LIMIT 1",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if now.is_some() {
            return Ok(now);
        }
        Ok(connection
            .query_row(
                &format!(
                    "SELECT n.account_id FROM g26_account_names n
                     JOIN g26_player_totals t ON t.account_id = n.account_id
                     WHERE n.name = ?1 COLLATE NOCASE AND {SAID}
                     ORDER BY n.until DESC, n.account_id LIMIT 1"
                ),
                [name],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The names the account left that the site may say, the last left
    /// first, at most `limit`: not one an administrator took from it (the
    /// audit trail's `nickname` rows), which was taken for a reason, nor
    /// the one it has again now.
    pub fn former_names(
        &self,
        account_id: u32,
        limit: usize,
    ) -> Result<Vec<FormerName>, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT n.name, MAX(n.until) FROM g26_account_names n
             WHERE n.account_id = ?1 AND {SAID}
                 AND n.name <> (SELECT a.name FROM g26_accounts a WHERE a.account_id = ?1)
             GROUP BY n.name ORDER BY MAX(n.until) DESC, n.name LIMIT ?2"
        ))?;
        let names = statement
            .query_map(params![account_id, bounded(limit)], |row| {
                Ok(FormerName {
                    name: row.get(0)?,
                    until: u64_at(row, 1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }

    /// The account's card; `None` for no account or one without a public
    /// match (its name is most often still the login).
    pub fn player(&self, account_id: u32) -> Result<Option<PlayerCard>, PersistError> {
        let connection = self.reader();
        let skills = connection
            .prepare_cached(
                // The build in effect: the active loadout's (`skill-loadouts.md`; no row:
                // loadout 1, build 1).
                "SELECT skill_id, points FROM g26_skills
                 WHERE account_id = ?1 AND points > 0 AND build = COALESCE((
                     SELECT b.build FROM g26_preset_builds b
                     WHERE b.account_id = ?1 AND b.preset = COALESCE((
                         SELECT a.preset - 1 FROM g26_preset_active a WHERE a.account_id = ?1
                     ), 0)
                 ), 0)
                 ORDER BY seq",
            )?
            .query_map([account_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {NAMED}, a.exp_total, {TOTALS}
                     FROM g26_accounts a {CLAN_JOIN}
                     JOIN g26_player_totals t ON t.account_id = a.account_id
                     WHERE a.account_id = ?1"
                ),
                [account_id],
                |row| {
                    let experience: u32 = row.get(4)?;
                    Ok(PlayerCard {
                        player: named_at(row, 0)?,
                        level: level_of(experience),
                        experience,
                        skills,
                        totals: totals_at(row, 5)?,
                    })
                },
            )
            .optional()?)
    }

    /// A page of the account's public matches (its private ones and those
    /// against bots are read past); `page.after` at most
    /// [`MatchHistory::MAX_AFTER`]. By their end, they are read off the
    /// account's index; by another number, all its lines are sorted.
    pub fn player_matches(
        &self,
        account_id: u32,
        page: MatchesPage,
    ) -> Result<Vec<PlayerMatch>, PersistError> {
        let connection = self.reader();
        let mut statement =
            connection.prepare_cached(&player_matches_query(page.by, page.order))?;
        let after = page.after.min(MatchHistory::MAX_AFTER) as i64;
        let rows = statement
            .query_map(params![account_id, bounded(page.limit), after], |row| {
                Ok((summary_at(row, 0)?, line_at(row, SUMMARY_COLUMNS)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        // Each match's kits of the player: by the primary key.
        let mut kits = connection.prepare_cached(&kits_query("AND k.account_id = ?2"))?;
        let mut matches = Vec::with_capacity(rows.len());
        for (summary, line) in rows {
            let kits = kits_of(&mut kits, params![summary.id as i64, account_id])?
                .remove(&account_id)
                .unwrap_or_default();
            matches.push(PlayerMatch {
                summary,
                line,
                kits,
            });
        }
        Ok(matches)
    }

    /// The account's most used weapons and armour of its public matches,
    /// at most `limit` of each.
    pub fn favourites(&self, account_id: u32, limit: usize) -> Result<Favourites, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(FAVOURITES)?;
        let mut of = |gear: Gear| -> rusqlite::Result<Vec<ItemTotals>> {
            statement
                .query_map(params![account_id, gear.as_str(), bounded(limit)], |row| {
                    Ok(ItemTotals {
                        dict_id: row.get(0)?,
                        matches: u64_at(row, 1)?,
                    })
                })?
                .collect()
        };
        Ok(Favourites {
            weapons: of(Gear::Weapon)?,
            armour: of(Gear::Armour)?,
        })
    }

    /// What each player held of each weapon in the counted public matches
    /// that ended at `since` or later (`held_ms` and `kills` alone): the
    /// players' favourite weapons ([`crate::v026g::favourite`]), read once
    /// at srp's start. By match and player, with the match's end.
    pub fn held_since(&self, since: u64) -> Result<Vec<HeldMatch>, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare(
            "SELECT w.match_id, w.account_id, m.ended_at, w.dict_id, w.held_ms, w.kills
             FROM g26_matches m JOIN g26_match_weapons w ON w.match_id = m.id
             WHERE m.ended_at >= ?1 AND m.kind = 'public' AND m.eligibility = 'counted'
             ORDER BY w.match_id, w.account_id",
        )?;
        let mut rows = statement.query(params![since.min(i64::MAX as u64) as i64])?;
        let mut held: Vec<HeldMatch> = Vec::new();
        while let Some(row) = rows.next()? {
            let match_id: i64 = row.get(0)?;
            let account_id: u32 = row.get(1)?;
            let counts = WeaponCounts {
                held_ms: u64_at(row, 4)?,
                kills: u64_at(row, 5)?,
                ..WeaponCounts::default()
            };
            match held.last_mut() {
                Some(last) if last.match_id == match_id && last.account_id == account_id => {
                    last.weapons.insert(row.get(3)?, counts);
                }
                _ => held.push(HeldMatch {
                    match_id,
                    account_id,
                    ended_at: u64_at(row, 2)?,
                    weapons: BTreeMap::from([(row.get(3)?, counts)]),
                }),
            }
        }
        Ok(held)
    }

    /// The weapons the account fired or killed with in its counted public
    /// matches, by `by` in `order` (then most kills), at most `limit`.
    /// Not what the games counted under no weapon (dict id 0), nor an item
    /// only held.
    pub fn player_weapons(
        &self,
        account_id: u32,
        by: WeaponRanking,
        order: Order,
        limit: usize,
    ) -> Result<Vec<WeaponTotals>, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT dict_id, matches, {WEAPON} FROM g26_player_weapons
             WHERE account_id = ?1 AND dict_id != 0 AND (kills > 0 OR shots > 0)
             ORDER BY {}{} {} NULLS LAST, kills DESC, shots DESC, dict_id LIMIT ?2",
            if by.is_rate() { format!("kills < {RATE_MIN_KILLS}, ") } else { String::new() },
            by.order(),
            order.sql()
        ))?;
        let weapons = statement
            .query_map(params![account_id, bounded(limit)], |row| {
                let mut values = [0; WEAPON_COLUMNS];
                for (index, value) in values.iter_mut().enumerate() {
                    *value = u64_at(row, 2 + index)?;
                }
                Ok(WeaponTotals {
                    dict_id: row.get(0)?,
                    matches: u64_at(row, 1)?,
                    counts: WeaponCounts::of_values(values),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(weapons)
    }

    /// The account's counted public and mixed matches that ended at `since`
    /// or later, added up by UTC day (`YYYY-MM-DD`), oldest first.
    pub fn player_days(
        &self,
        account_id: u32,
        since: u64,
    ) -> Result<Vec<(String, Totals)>, PersistError> {
        let connection = self.reader();
        let since = since.min(i64::MAX as u64) as i64;
        let mut days: BTreeMap<String, Totals> = BTreeMap::new();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT date(m.ended_at, 'unixepoch') AS day, {LINE_SUMS}
             FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id
             WHERE p.account_id = ?1 AND p.ended_at >= ?2 AND m.eligibility = 'counted'
             GROUP BY day"
        ))?;
        for row in statement.query_map(params![account_id, since], |row| {
            Ok((row.get(0)?, totals_at(row, 1)?))
        })? {
            let (day, totals) = row?;
            days.insert(day, totals);
        }
        let mut statement = connection.prepare_cached(&format!(
            "SELECT date(p.ended_at, 'unixepoch'), {FIGHTS}
             FROM g26_match_players p JOIN g26_match_humans h
                 ON h.match_id = p.match_id AND h.account_id = p.account_id
             WHERE p.account_id = ?1 AND p.ended_at >= ?2"
        ))?;
        for row in statement.query_map(params![account_id, since], |row| {
            Ok((row.get::<_, String>(0)?, fights_at(row, 1)?))
        })? {
            let (day, fights) = row?;
            let totals = days.entry(day).or_default();
            *totals = totals.plus(&fights);
        }
        Ok(days.into_iter().collect())
    }

    /// Public matches before `before`, newest first, at most `limit`; with
    /// `clan`, those a player of that clan played in.
    pub fn matches(
        &self,
        before: Option<u64>,
        limit: usize,
        clan: Option<u32>,
    ) -> Result<Vec<MatchSummary>, PersistError> {
        let connection = self.reader();
        let Some((end, id)) = cursor(&connection, before)? else {
            return Ok(Vec::new());
        };
        let rows: Vec<MatchSummary> = match clan {
            None => {
                let mut statement = connection.prepare_cached(&format!(
                    "SELECT {SUMMARY} FROM g26_matches m
                     WHERE m.kind = 'public' AND (m.ended_at, m.id) < (?1, ?2)
                     ORDER BY m.ended_at DESC, m.id DESC LIMIT ?3"
                ))?;
                let rows = statement
                    .query_map(params![end, id, bounded(limit)], |row| summary_at(row, 0))?;
                rows.collect::<Result<_, _>>()?
            }
            Some(clan_id) => {
                let mut statement = connection.prepare_cached(&format!(
                    "SELECT {SUMMARY}
                     FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id
                     WHERE p.clan_id = ?1 AND (p.ended_at, p.match_id) < (?2, ?3)
                       AND m.kind = 'public'
                     GROUP BY p.ended_at, p.match_id
                     ORDER BY p.ended_at DESC, p.match_id DESC LIMIT ?4"
                ))?;
                let rows = statement
                    .query_map(params![clan_id, end, id, bounded(limit)], |row| {
                        summary_at(row, 0)
                    })?;
                rows.collect::<Result<_, _>>()?
            }
        };
        Ok(rows)
    }

    /// A public match and its players, by team, then place (a
    /// free-for-all's: each its own team, by roster place).
    pub fn game_match(
        &self,
        id: u64,
    ) -> Result<Option<(MatchSummary, Vec<MatchPlayer>)>, PersistError> {
        let connection = self.reader();
        let summary = connection
            .query_row(
                &format!(
                    "SELECT {SUMMARY} FROM g26_matches m WHERE m.id = ?1 AND m.kind = 'public'"
                ),
                [id.min(i64::MAX as u64) as i64],
                |row| summary_at(row, 0),
            )
            .optional()?;
        let Some(summary) = summary else {
            return Ok(None);
        };
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {NAMED}, a.exp_total, {LINE}
             FROM g26_match_players p JOIN g26_accounts a ON a.account_id = p.account_id
             {CLAN_JOIN}
             WHERE p.match_id = ?1 ORDER BY p.team, p.place"
        ))?;
        let mut kits = kits_of(
            &mut connection.prepare_cached(&kits_query(""))?,
            [summary.id as i64],
        )?;
        let rows = statement.query_map([summary.id as i64], |row| {
            let player = named_at(row, 0)?;
            Ok(MatchPlayer {
                kits: kits.remove(&player.account_id).unwrap_or_default(),
                player,
                level: level_of(row.get(4)?),
                line: line_at(row, 5)?,
            })
        })?;
        Ok(Some((summary, rows.collect::<Result<_, _>>()?)))
    }

    /// The `limit` players after the first `after` (at most
    /// [`MatchHistory::MAX_AFTER`]) by `by` in `order`, of those with a
    /// counted public or mixed match and that `keep` keeps (it is asked of each in
    /// order until enough, of [`MatchHistory::MAX_READ`] past `after`), and
    /// whether one more follows.
    pub fn top(
        &self,
        by: PlayerRanking,
        order: Order,
        after: usize,
        limit: usize,
        keep: &dyn Fn(u32) -> bool,
    ) -> Result<TopPage, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(&top_query(by, order))?;
        let after = after.min(MatchHistory::MAX_AFTER);
        let mut rows = statement.query([(after + MatchHistory::MAX_READ) as i64])?;
        let (limit, mut passed, mut more) = (bounded(limit) as usize, 0, false);
        let mut top = Vec::new();
        while let Some(row) = rows.next()? {
            let player = named_at(row, 0)?;
            if !keep(player.account_id) {
                continue;
            }
            if passed < after {
                passed += 1;
                continue;
            }
            if top.len() == limit {
                more = true;
                break;
            }
            top.push(TopPlayer {
                player,
                wall_kill_rate: row.get(5 + TOTALS_COLUMNS)?,
                level: level_of(row.get(4)?),
                totals: totals_at(row, 5)?,
            });
        }
        Ok(TopPage { players: top, more })
    }

    /// The best `limit` single-match scores of counted public matches that
    /// ended at `since` or later, of the players that `keep` keeps (it is asked
    /// of each in order until enough, of the first [`MatchHistory::MAX_READ`]).
    pub fn best(
        &self,
        since: u64,
        limit: usize,
        keep: &dyn Fn(u32) -> bool,
    ) -> Result<Vec<BestLine>, PersistError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(&best_query())?;
        let mut rows = statement.query(params![
            since.min(i64::MAX as u64) as i64,
            MatchHistory::MAX_READ as i64
        ])?;
        let mut best = Vec::new();
        while best.len() < bounded(limit) as usize
            && let Some(row) = rows.next()?
        {
            let player = named_at(row, 0)?;
            if !keep(player.account_id) {
                continue;
            }
            best.push(BestLine {
                player,
                summary: summary_at(row, 4)?,
                line: line_at(row, 4 + SUMMARY_COLUMNS)?,
            });
        }
        Ok(best)
    }

    /// Each player's counted public and mixed matches that ended at `since`
    /// or later, added up as the totals add them, of the players that `keep`
    /// keeps: the day's leaders are read from it. As many rows as players of
    /// the period (a day's lines are read: its matches by
    /// `g26_matches_by_end`, each one's players and fights by the primary key).
    pub fn totals_since(
        &self,
        since: u64,
        keep: &dyn Fn(u32) -> bool,
    ) -> Result<Vec<(Named, Totals)>, PersistError> {
        let connection = self.reader();
        let since = since.min(i64::MAX as u64) as i64;
        let mut all: BTreeMap<u32, (Named, Totals)> = BTreeMap::new();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {NAMED}, {LINE_SUMS}
             FROM g26_matches m CROSS JOIN g26_match_players p ON p.match_id = m.id
             JOIN g26_accounts a ON a.account_id = p.account_id
             {CLAN_JOIN}
             WHERE m.ended_at >= ?1 AND m.eligibility = 'counted'
             GROUP BY a.account_id"
        ))?;
        for row in statement.query_map([since], |row| {
            Ok((named_at(row, 0)?, totals_at(row, 4)?))
        })? {
            let (player, totals) = row?;
            all.insert(player.account_id, (player, totals));
        }
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {NAMED}, {FIGHTS}
             FROM g26_matches m CROSS JOIN g26_match_humans h ON h.match_id = m.id
             JOIN g26_match_players p ON p.match_id = h.match_id AND p.account_id = h.account_id
             JOIN g26_accounts a ON a.account_id = h.account_id
             {CLAN_JOIN}
             WHERE m.ended_at >= ?1"
        ))?;
        for row in statement.query_map([since], |row| {
            Ok((named_at(row, 0)?, fights_at(row, 4)?))
        })? {
            let (player, fights) = row?;
            all.entry(player.account_id)
                .and_modify(|(_, totals)| *totals = totals.plus(&fights))
                .or_insert((player, fights));
        }
        Ok(all
            .into_values()
            .filter(|(player, _)| keep(player.account_id))
            .collect())
    }

    /// Everything counted, added up ([`AllTime`]): one pass over the
    /// players' totals and one over the matches, the mixed by their fights.
    pub fn all_time(&self) -> Result<AllTime, PersistError> {
        let connection = self.reader();
        let columns = TOTALS
            .split(',')
            .map(|column| format!("SUM({})", column.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let (players, totals) = connection.query_row(
            &format!("SELECT SUM(t.matches + t.mixed_matches > 0), {columns} FROM g26_player_totals t"),
            [],
            |row| Ok((u64_at(row, 0)?, totals_at(row, 1)?)),
        )?;
        let matches = connection.query_row(
            "SELECT (SELECT COUNT(*) FROM g26_matches WHERE eligibility = 'counted')
                 + (SELECT COUNT(DISTINCT match_id) FROM g26_match_humans)",
            [],
            |row| u64_at(row, 0),
        )?;
        Ok(AllTime {
            players,
            matches,
            totals,
        })
    }

    /// The counted public matches of `window` added up by map id, mode and
    /// winner, and by mode and step ([`Plays`]): the site's maps and modes
    /// views. Read once (the period's matches by `g26_matches_by_end`, or
    /// every match for all time, as [`Self::all_time`] counts them) and
    /// kept until a match is written: an ask while none was is the newest
    /// match's id, read by the primary key, and the kept sums.
    pub fn plays(&self, window: PlayWindow) -> Result<std::sync::Arc<Plays>, PersistError> {
        // A window of before, as the time goes on: gone, so that a few at most are kept.
        const KEPT: usize = 16;
        let connection = self.reader();
        let newest: Option<u64> = connection
            .query_row("SELECT MAX(id) FROM g26_matches", [], |row| row.get::<_, Option<i64>>(0))?
            .map(|id| id as u64);
        if let Some(kept) = self.plays.locked().get(&window)
            && kept.newest == newest
        {
            return Ok(kept.plays.clone());
        }
        let at = |time: u64| time.min(i64::MAX as u64) as i64;
        let mode_at =
            |row: &Row, index: usize| -> rusqlite::Result<KeptMode> { Ok(KeptMode::of_number(row.get(index)?)) };
        let mut statement = connection.prepare_cached(
            "SELECT map_id, game_mode, winner, COUNT(*), SUM(duration_ms) FROM g26_matches
             WHERE ended_at >= ?1 AND eligibility = 'counted'
             GROUP BY map_id, game_mode, winner",
        )?;
        let played = statement
            .query_map([at(window.since)], |row| {
                let winner: String = row.get(2)?;
                Ok(Played {
                    map_id: MapId::new(row.get(0)?),
                    mode: mode_at(row, 1)?,
                    winner: Winner::parse(&winner).ok_or_else(|| bad("winner", &winner))?,
                    matches: u64_at(row, 3)?,
                    duration_ms: u64_at(row, 4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut statement = connection.prepare_cached(
            "SELECT game_mode, (ended_at - ?1) / ?2, COUNT(*) FROM g26_matches
             WHERE ended_at >= ?1 AND eligibility = 'counted'
             GROUP BY 1, 2",
        )?;
        let steps = statement
            .query_map(params![at(window.steps_from), at(window.step.max(1))], |row| {
                Ok(ModeStep {
                    mode: mode_at(row, 0)?,
                    step: u64_at(row, 1)?,
                    matches: u64_at(row, 2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let plays = std::sync::Arc::new(Plays { played, steps });
        let mut kept = self.plays.locked();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(
            window,
            KeptPlays {
                newest,
                plays: plays.clone(),
            },
        );
        Ok(plays)
    }

    /// Every match against the server's bots with its [`Play`] kept, with its
    /// humans, the oldest first: the site's bot runs are chosen from them
    /// (`web-server` `history::runs`). Read once (the matches by
    /// `g26_matches_bot_runs`, each one's lines by the primary key) and kept
    /// until a match is written, as [`Self::plays`].
    pub fn bot_runs(&self) -> Result<std::sync::Arc<Vec<BotMatch>>, PersistError> {
        let connection = self.reader();
        let newest: Option<u64> = connection
            .query_row("SELECT MAX(id) FROM g26_matches", [], |row| row.get::<_, Option<i64>>(0))?
            .map(|id| id as u64);
        if let Some(kept) = &*self.bot_runs.locked()
            && kept.newest == newest
        {
            return Ok(kept.matches.clone());
        }
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.id, m.ended_at, m.map_id, m.game_mode, m.winner, m.played_ms, m.match_end,
                 m.team_size, m.revision, m.gear_level, p.team, p.kills, p.whole, {NAMED}
             FROM g26_matches m CROSS JOIN g26_match_players p ON p.match_id = m.id
             JOIN g26_accounts a ON a.account_id = p.account_id
             {CLAN_JOIN}
             WHERE m.kind = 'vs_bots' AND m.played_ms IS NOT NULL
             ORDER BY m.id, p.seat"
        ))?;
        let mut rows = statement.query([])?;
        let mut matches: Vec<(i64, BotMatch)> = Vec::new();
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            let runner = BotRunner {
                team: row.get(10)?,
                kills: u64_at(row, 11)?,
                whole: row.get::<_, Option<bool>>(12)?.unwrap_or(false),
                player: named_at(row, 13)?,
            };
            if let Some((last, kept)) = matches.last_mut()
                && *last == id
            {
                kept.humans.push(runner);
                continue;
            }
            let winner: String = row.get(4)?;
            let end: String = row.get(6)?;
            matches.push((
                id,
                BotMatch {
                    ended_at: u64_at(row, 1)?,
                    map_id: MapId::new(row.get(2)?),
                    mode: KeptMode::of_number(row.get(3)?),
                    winner: Winner::parse(&winner).ok_or_else(|| bad("winner", &winner))?,
                    play: Play {
                        played_ms: row.get(5)?,
                        end: End::parse(&end).ok_or_else(|| bad("match_end", &end))?,
                        team_size: row.get(7)?,
                        conditions: Conditions {
                            revision: row
                                .get::<_, Option<u8>>(8)?
                                .and_then(std::num::NonZeroU8::new),
                            gear_level: row.get(9)?,
                        },
                    },
                    humans: vec![runner],
                },
            ));
        }
        let runs = std::sync::Arc::new(matches.into_iter().map(|(_, kept)| kept).collect());
        *self.bot_runs.locked() = Some(KeptBotRuns {
            newest,
            matches: std::sync::Arc::clone(&runs),
        });
        Ok(runs)
    }

    /// The top `limit` registered clans by `by` (an average: of those with
    /// [`SCORE_AVG_MIN_MATCHES`] or more).
    pub fn clans(
        &self,
        by: ClanRanking,
        order: Order,
        limit: usize,
    ) -> Result<Vec<ClanLine>, PersistError> {
        let connection = self.reader();
        let (filter, number) = match by {
            ClanRanking::Level => (String::new(), "c.experience".to_owned()),
            ClanRanking::Members => (String::new(), "members".to_owned()),
            ClanRanking::Totals(key) => (String::new(), key.number().to_owned()),
            ClanRanking::Average(average) => (
                format!("AND {} >= {SCORE_AVG_MIN_MATCHES}", average.matches()),
                average.number().to_owned(),
            ),
        };
        let mut statement = connection.prepare_cached(&format!(
            "SELECT c.clan_id, c.name, c.tag, c.experience,
                 (SELECT COUNT(*) FROM g26_clan_members cm
                  WHERE cm.clan_id = c.clan_id AND cm.status = 0) AS members,
                 {TOTALS}
             FROM g26_clan_totals t JOIN g26_clans c ON c.clan_id = t.clan_id
             WHERE c.registered != 0 {filter}
             ORDER BY {number} {}, t.clan_id LIMIT ?1",
            order.sql()
        ))?;
        let rows = statement.query_map([bounded(limit)], clan_line)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// A registered clan's card.
    pub fn clan(&self, key: ClanKey) -> Result<Option<ClanCard>, PersistError> {
        let connection = self.reader();
        let (filter, value) = match key {
            ClanKey::Id(id) => ("c.clan_id = ?1", rusqlite::types::Value::from(id)),
            ClanKey::Tag(tag) => ("c.tag = ?1 COLLATE NOCASE", tag.to_owned().into()),
        };
        let found = connection
            .query_row(
                &format!(
                    "SELECT c.clan_id, c.name, c.tag, c.experience,
                         (SELECT COUNT(*) FROM g26_clan_members cm
                          WHERE cm.clan_id = c.clan_id AND cm.status = 0),
                         {TOTALS}, c.leader
                     FROM g26_clans c LEFT JOIN g26_clan_totals t ON t.clan_id = c.clan_id
                     WHERE {filter} AND c.registered != 0
                     ORDER BY c.clan_id LIMIT 1"
                ),
                [value],
                // c.leader: after the five of the clan and TOTALS.
                |row| Ok((clan_line(row)?, row.get::<_, u32>(5 + TOTALS_COLUMNS)?)),
            )
            .optional()?;
        let Some((clan, leader_id)) = found else {
            return Ok(None);
        };
        // Its accepted members and its commander (who is one of them), of
        // those with a public match.
        let mut statement = connection.prepare_cached(&format!(
            "SELECT {NAMED}, a.exp_total, {TOTALS}
             FROM g26_clan_members m JOIN g26_accounts a ON a.account_id = m.account_id
             {CLAN_JOIN}
             JOIN g26_player_totals t ON t.account_id = a.account_id
             WHERE m.clan_id = ?1 AND (m.status = ?2 OR m.account_id = ?3)
             ORDER BY a.account_id != ?3, t.score DESC, a.account_id"
        ))?;
        let rows = statement.query_map(params![clan.id, status::ACCEPTED, leader_id], |row| {
            let player = named_at(row, 0)?;
            Ok(ClanMember {
                commander: player.account_id == leader_id,
                player,
                level: level_of(row.get(4)?),
                totals: totals_at(row, 5)?,
            })
        })?;
        let members: Vec<ClanMember> = rows.collect::<Result<_, _>>()?;
        let leader = members
            .iter()
            .find(|member| member.commander)
            .map(|member| member.player.clone());
        Ok(Some(ClanCard {
            clan,
            leader,
            members,
        }))
    }
}

fn clan_line(row: &Row) -> rusqlite::Result<ClanLine> {
    let experience: u32 = row.get(3)?;
    Ok(ClanLine {
        id: row.get(0)?,
        name: row.get(1)?,
        tag: row.get(2)?,
        level: clans::level_of(experience),
        members: row.get(4)?,
        totals: totals_at(row, 5)?,
    })
}

/// [`MatchHistory::top`]'s query by `by`. Accuracy and the average score
/// read their partial indexes (`g26_player_totals_accuracy`,
/// `g26_player_totals_score_avg`): the expressions and the bounds are the
/// migration's, word for word. The other ratios sort the players with
/// their matches: a few thousand rows at most.
fn top_query(by: PlayerRanking, order: Order) -> String {
    let averaged = |matches: &str| format!("WHERE {matches} >= {SCORE_AVG_MIN_MATCHES}");
    let average = |of: Average| (averaged(of.matches()), of.number().to_owned(), "t.account_id");
    // What is left out, the number sorted by, and what parts equal ones.
    let (filter, number, tie) = match by {
        PlayerRanking::Totals(key) => (
            format!("WHERE {} > 0", TotalsKey::Matches.number()),
            key.number().to_owned(),
            "t.account_id",
        ),
        PlayerRanking::Accuracy => (
            format!("WHERE t.shots >= {ACCURACY_MIN_SHOTS}"),
            "CAST(t.hits AS REAL) / t.shots".to_owned(),
            "t.account_id",
        ),
        PlayerRanking::ScoreAvg => average(Average::ScoreAvg),
        PlayerRanking::WinRate => average(Average::WinRate),
        PlayerRanking::Kd => average(Average::Kd),
        PlayerRanking::HeadshotRate => average(Average::HeadshotRate),
        // Of the weapons of counted public matches alone.
        PlayerRanking::WallKillRate => (averaged("t.matches"), "wall_kill_rate".to_owned(), "t.account_id"),
    };
    format!(
        "SELECT {NAMED}, a.exp_total, {TOTALS},
                (SELECT CAST(sum(w.wall_kills) AS REAL) / nullif(sum(w.kills), 0)
                 FROM g26_player_weapons w WHERE w.account_id = t.account_id) AS wall_kill_rate
         FROM g26_player_totals t JOIN g26_accounts a ON a.account_id = t.account_id
         {CLAN_JOIN}
         {filter}
         ORDER BY {number} {} NULLS LAST, {tie} LIMIT ?1",
        order.sql()
    )
}

/// [`MatchHistory::player_matches`]' query.
fn player_matches_query(by: MatchRanking, order: Order) -> String {
    format!(
        "SELECT {SUMMARY}, {LINE}
         FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id
         WHERE p.account_id = ?1 AND m.kind = 'public'
         ORDER BY {} LIMIT ?2 OFFSET ?3",
        by.order(order)
    )
}

/// [`MatchHistory::best`]'s query: from the matches that ended in the
/// period (`g26_matches_by_end`) to their players, never the other way
/// round, which reads every player row (`CROSS JOIN` keeps the order).
fn best_query() -> String {
    format!(
        "SELECT {NAMED}, {SUMMARY}, {LINE}
         FROM g26_matches m CROSS JOIN g26_match_players p ON p.match_id = m.id
         JOIN g26_accounts a ON a.account_id = p.account_id
         {CLAN_JOIN}
         WHERE m.ended_at >= ?1 AND m.eligibility = 'counted'
         ORDER BY p.score DESC, m.id DESC LIMIT ?2"
    )
}

/// A page's upper bound: everything with `None`.
/// Where a list of matches "before `before`" starts: past the match
/// numbered `before`, in the order the matches ended (`ended_at`, then the
/// number). `None` for the newest first; a number that names no match is
/// past the latest match numbered under it. `None` back: no match is before
/// it.
fn cursor(connection: &Connection, before: Option<u64>) -> rusqlite::Result<Option<(i64, i64)>> {
    let Some(before) = before else {
        return Ok(Some((i64::MAX, i64::MAX)));
    };
    let before = before.min(i64::MAX as u64) as i64;
    if let Some(found) = connection
        .query_row(
            "SELECT ended_at, id FROM g26_matches WHERE id = ?1",
            [before],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
    {
        return Ok(Some(found));
    }
    connection
        .query_row(
            "SELECT ended_at, id + 1 FROM g26_matches WHERE id < ?1 ORDER BY id DESC LIMIT 1",
            [before],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
}

/// A list's length, 1 to [`MatchHistory::MAX_ROWS`].
fn bounded(limit: usize) -> i64 {
    limit.clamp(1, MatchHistory::MAX_ROWS) as i64
}

#[cfg(test)]
mod tests {
    use super::super::{GameRepository, MIGRATIONS, SqliteGameRepository};
    use super::*;
    use crate::persist::DB_FILE;
    use crate::v026g::account::Account;
    use crate::v026g::clans::{Clan, Member};
    use crate::v026g::moderation::AdminAction;
    use survarium::v026g::maps::GameMode;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "srp-g26-history-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn db(&self) -> std::path::PathBuf {
            self.0.join(DB_FILE)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A line of a match team 0 won.
    fn line(team: u8, place: u8, score: u64, kills: u64, deaths: u64) -> PlayerLine {
        PlayerLine {
            team,
            place,
            seat: place,
            presence: Presence::Finished,
            outcome: if team == 0 {
                Outcome::Won
            } else {
                Outcome::Lost
            },
            score,
            kills,
            deaths,
            counters: Counters {
                assists: 1,
                headshots: 2,
                grenade_kills: 0,
                melee_kills: 0,
                batteries: 1,
                capture_hundredths: 50,
                artefacts: 3,
                shots: 100,
                hits: 40,
            },
            played_ms: 600_000,
            experience: Some(150),
        }
    }

    /// The AK (dict 155) in slot 7, the pistol (dict 60) in 10 and a
    /// helmet (dict 300) in 0.
    const AK: u16 = 155;
    const PISTOL: u16 = 60;
    const HELMET: u16 = 300;

    fn kit(place: u8, kills: u64, held: &[(usize, u16)]) -> KitLine {
        KitLine {
            kit: place,
            counts: KitCounts {
                kills,
                headshots: 1,
                shots: 100,
                hits: 40,
            },
            items: held
                .iter()
                .map(|&(slot, dict_id)| KitItem {
                    slot: GearSlot::of(slot).unwrap(),
                    dict_id,
                })
                .collect(),
        }
    }

    /// A grenade (dict 400): it kills, and fires no bullet.
    const GRENADE: u16 = 400;

    /// A player's weapons of a match: the AK with `shots` bullets, the
    /// pistol, and what its games counted under no weapon.
    fn weapons(kills: u64, shots: u64) -> BTreeMap<u16, WeaponCounts> {
        BTreeMap::from([
            (
                0,
                WeaponCounts {
                    deaths: 2,
                    hits: 2,
                    damage: 5_000,
                    held_ms: 50_000,
                    ..WeaponCounts::default()
                },
            ),
            (
                PISTOL,
                WeaponCounts {
                    kills: 4,
                    shots: 20,
                    hits: 8,
                    held_ms: 100_000,
                    ..WeaponCounts::default()
                },
            ),
            (
                AK,
                WeaponCounts {
                    kills,
                    headshots: 2,
                    wall_kills: 1,
                    ricochet_kills: 1,
                    deaths: 4,
                    shots,
                    hits: 30,
                    damage: 95_000,
                    kill_distance_dm: 2_500,
                    longest_kill_dm: 620,
                    held_ms: 400_000,
                },
            ),
        ])
    }

    /// A public match that counts.
    const PUBLIC: MatchKind = MatchKind::Public(Eligibility::Counted);

    /// Alice (10, of clan 7) beats Bob (11) on team 0's win; a match of
    /// its own (its replay id is new each call).
    fn record(kind: MatchKind, ended_at: u64) -> MatchRecord {
        static MATCHES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        MatchRecord {
            source: Source::Live,
            play: None,
            replay_id: ReplayId::new(
                MATCHES.fetch_add(1, Ordering::Relaxed),
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at),
            ),
            kind,
            info: MatchInfo {
                ended_at,
                duration_ms: 845_000,
                map_id: MapId::new(3),
                mode: LobbyMode::Plain(GameMode::Batteries),
                match_level: 12,
                winner: Winner::FirstTeam,
                team_points: [5, 3],
            },
            players: vec![
                PlayerRecord {
                    account_id: 10,
                    clan_id: Some(7),
                    line: line(0, 1, 300, 14, 6),
                    kits: vec![
                        kit(0, 10, &[(0, HELMET), (7, AK), (10, PISTOL)]),
                        kit(2, 4, &[(7, PISTOL)]),
                    ],
                    weapons: weapons(10, 80),
                    whole: false,
                    against_humans: None,
                },
                PlayerRecord {
                    account_id: 11,
                    clan_id: None,
                    line: line(1, 1, 100, 6, 14),
                    kits: vec![kit(1, 6, &[(7, AK)])],
                    weapons: BTreeMap::new(),
                    whole: false,
                    against_humans: None,
                },
            ],
        }
    }

    /// A repository with Alice, Bob and Alice's clan, and its reader.
    fn repository(dir: &TempDir) -> (SqliteGameRepository, MatchHistory) {
        let mut repository = SqliteGameRepository::open(&dir.db()).unwrap();
        let mut alice = Account::new("Alice");
        *alice.skills_mut() = vec![(103, 2), (101, 5)];
        repository.save(10, &alice).unwrap();
        repository.save(11, &Account::new("Bob")).unwrap();
        repository
            .save_clan(&Clan {
                id: 7,
                name: "Skhid".to_owned(),
                tag: "SKH".to_owned(),
                registered: true,
                leader: 10,
                ranks: Vec::new(),
                members: vec![Member {
                    account_id: 10,
                    rank: 0,
                    status: status::ACCEPTED,
                }],
                daily_message: String::new(),
                experience: 0,
                money: 0,
            })
            .unwrap();
        let history = repository.history().unwrap().unwrap();
        (repository, history)
    }

    /// Step 41 lets the history keep a mission and loses no match or line there was, and
    /// `release/db-back-to-40.py` takes it back, keeping a mission as a room's with a PIN.
    #[test]
    fn the_step_of_a_mission_in_the_history_can_be_taken_back() {
        let dir = TempDir::new("step-41-back");
        // The whole srp.db, 0.21d's tables with it: their nickname index has an order of srp's own.
        drop(crate::persist::SqliteRepository::open(&dir.db()).unwrap());
        let connection = Connection::open(dir.db()).unwrap();
        let kinds = |connection: &Connection| -> Vec<String> {
            let mut statement = connection.prepare("SELECT kind FROM g26_matches ORDER BY id").unwrap();
            statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
        };
        let lines = |connection: &Connection| -> i64 {
            connection.query_row("SELECT count(*) FROM g26_match_players", [], |row| row.get(0)).unwrap()
        };
        // The matches' columns and indexes: what a server of before made, to the letter.
        let shape = |connection: &Connection| -> Vec<String> {
            let query = "SELECT name || ' ' || type || ' ' || \"notnull\" || ' ' || ifnull(dflt_value, '') || ' ' || pk
                         FROM pragma_table_info('g26_matches')
                         UNION ALL
                         SELECT \"unique\" || ' ' || origin || ' ' || partial FROM pragma_index_list('g26_matches')
                         UNION ALL
                         SELECT sql FROM sqlite_schema WHERE tbl_name = 'g26_matches' AND type = 'index' AND sql NOT NULL
                         ORDER BY 1";
            let mut statement = connection.prepare(query).unwrap();
            let rows = statement.query_map([], |row| row.get::<_, String>(0)).unwrap();
            rows.map(|line| line.unwrap().split_whitespace().collect::<Vec<_>>().join(" ")).collect()
        };
        let older = Connection::open_in_memory().unwrap();
        let steps = MIGRATIONS.iter().position(|&step| step == MISSION_MIGRATION).expect("among the steps");
        for step in &MIGRATIONS[..steps] {
            older.execute_batch(step).unwrap();
        }
        let mut repository = SqliteGameRepository::open(&dir.db()).unwrap();
        for kind in [MatchKind::Private, MatchKind::VsBots, MatchKind::Mission] {
            repository.record_match(&record(kind, 300)).unwrap();
        }
        drop(repository);
        assert_eq!(kinds(&connection), ["private", "vs_bots", "mission"]);
        assert_eq!(shape(&connection), shape(&older), "the same columns and indexes");
        let written = lines(&connection);
        assert!(written > 0);

        // What the release's script runs, its lines and no copy of them, by a program that knows that order by name.
        connection.create_collation("skhid_nickname", |_, _| panic!("a nickname is compared")).unwrap();
        let script = include_str!("../../../../../../release/db-back-to-40.py");
        let (_, back) = script.split_once("STEP_BACK = \"\"\"").expect("its lines");
        let (back, _) = back.split_once("\"\"\"").expect("their end");
        connection.execute_batch(&format!("PRAGMA foreign_keys = OFF; BEGIN; {back} COMMIT; PRAGMA foreign_keys = ON;")).unwrap();
        assert_eq!((kinds(&connection), lines(&connection)), (vec!["private".into(), "vs_bots".into(), "private".into()], written));
        assert_eq!(shape(&connection), shape(&older), "the same columns and indexes");
        let mission = "UPDATE g26_matches SET kind = 'mission'";
        assert!(connection.execute(mission, []).is_err(), "the older check again");
        let version: i64 = connection
            .query_row("SELECT value FROM g26_meta WHERE key = 'schema'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(usize::try_from(version), Ok(steps));

        // The step again, over matches with their lines: the old table is dropped, and no line goes with it.
        let mut repository = SqliteGameRepository::open(&dir.db()).unwrap();
        repository.record_match(&record(MatchKind::Mission, 600)).unwrap();
        drop(repository);
        assert_eq!(kinds(&connection), ["private", "vs_bots", "private", "mission"]);
        assert_eq!(lines(&connection), written + written / 3, "three matches' lines and the fourth's");
        let checked: String = connection
            .query_row("PRAGMA integrity_check(g26_matches)", [], |row| row.get(0))
            .unwrap();
        assert_eq!(checked, "ok");
    }

    /// The experience step adds columns only: a line of before has no
    /// experience (`None`) and the totals of before none of its time, a
    /// match after it adds both, and the writes of a server of before (no
    /// experience columns named) still go in.
    #[test]
    fn the_experience_step_keeps_the_lines_of_before_without_experience() {
        let dir = TempDir::new("experience-step");
        let own = MIGRATIONS
            .iter()
            .position(|step| *step == EXPERIENCE_MIGRATION)
            .expect("the step is in the list");
        // The writes of the server of before, as it made them.
        let old_match = |connection: &Connection, ended_at: u64, played_ms: u32| {
            let replay_id = ReplayId::new(
                9_000 + ended_at as u32,
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(ended_at),
            );
            connection
                .execute(
                    "INSERT INTO g26_matches (game_match_id, replay_id, ended_at, duration_ms,
                         map_id, game_mode, match_level, kind, eligibility, winner, team0_points,
                         team1_points)
                     VALUES (?1, ?2, ?3, 900000, 3, ?4, 12, 'public', 'counted', 'team0', 5, 3)",
                    params![
                        replay_id.match_id(),
                        replay_id.as_str(),
                        ended_at as i64,
                        LobbyMode::Plain(GameMode::Batteries).number(),
                    ],
                )
                .unwrap();
            let match_id = connection.last_insert_rowid();
            connection
                .execute(
                    "INSERT INTO g26_match_players (match_id, account_id, clan_id, team, place,
                         presence, rating, score, kills, deaths, assists, headshots,
                         grenade_kills, melee_kills, batteries, captures, artefacts, shots, hits,
                         seat, outcome, played_ms)
                     VALUES (?1, 10, NULL, 0, 1, 'finished', 100, 200, 9, 3, 0, 0, 0, 0, 0, 0, 0,
                         0, 0, 0, 'won', ?2)",
                    params![match_id, played_ms],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO g26_player_totals (account_id, matches, wins, losses, score,
                         kills, deaths, assists, headshots, grenade_kills, melee_kills,
                         batteries, captures, artefacts, shots, hits, played_ms)
                     VALUES (10, 1, 1, 0, 200, 9, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, ?1)
                     ON CONFLICT(account_id) DO UPDATE SET
                         matches = matches + excluded.matches, kills = kills + excluded.kills,
                         played_ms = played_ms + excluded.played_ms",
                    [played_ms],
                )
                .unwrap();
        };
        {
            let connection = Connection::open(dir.db()).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE g26_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);",
                )
                .unwrap();
            for earlier in &MIGRATIONS[..own] {
                connection.execute_batch(earlier).unwrap();
            }
            connection
                .execute(
                    "INSERT INTO g26_meta (key, value) VALUES ('schema', ?1)",
                    [own as i64],
                )
                .unwrap();
            old_match(&connection, 500, 900_000);
        }
        let (mut repository, history) = repository(&dir);
        assert_eq!(repository.version().unwrap(), MIGRATIONS.len() as i64);
        let card = history.player(10).unwrap().unwrap();
        assert_eq!((card.totals.matches, card.totals.played_ms), (1, 900_000));
        assert_eq!(card.totals.earned, Earned::default());
        assert_eq!(history.player_matches(10, MatchesPage::newest(1)).unwrap()[0].line.experience, None);

        // A match after the step: its line says what it paid, and the totals
        // count that with its time alone.
        repository.record_match(&record(PUBLIC, 1000)).unwrap();
        let card = history.player(10).unwrap().unwrap();
        assert_eq!(card.totals.played_ms, 900_000 + 600_000);
        let earned = Earned {
            experience: 150,
            played_ms: 600_000,
        };
        assert_eq!(card.totals.earned, earned);
        let lines = history.player_matches(10, MatchesPage::newest(2)).unwrap();
        let experience: Vec<Option<u32>> = lines.iter().map(|played| played.line.experience).collect();
        assert_eq!(experience, [Some(150), None]);
        // The day sums and the period's sums leave the old line out alike.
        let days = history.player_days(10, 0).unwrap();
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].1.earned, earned);
        assert_eq!(days[0].1.played_ms, 1_500_000);
        let since = history.totals_since(0, &|_| true).unwrap();
        let alice = since.iter().find(|(player, _)| player.account_id == 10).unwrap();
        assert_eq!(alice.1.earned, earned);
        assert_eq!(history.all_time().unwrap().totals.earned.experience, 150 + 150);
        // A server of before the step no longer writes into the tables: the
        // backfill's step after it (26) gives a line its match's end, and a
        // server of before refuses the newer schema (`NewerSchema`).
    }

    #[test]
    fn a_database_of_before_gets_the_tables_and_keeps_its_accounts() {
        let dir = TempDir::new("upgrade");
        let own = MIGRATIONS
            .iter()
            .position(|step| *step == MIGRATION)
            .expect("the step is in the list");
        {
            let connection = Connection::open(dir.db()).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE g26_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);",
                )
                .unwrap();
            for earlier in &MIGRATIONS[..own] {
                connection.execute_batch(earlier).unwrap();
            }
            connection
                .execute(
                    "INSERT INTO g26_meta (key, value) VALUES ('schema', ?1)",
                    [own as i64],
                )
                .unwrap();
            // The columns of the first step; the later ones have defaults.
            connection
                .execute(
                    "INSERT INTO g26_accounts (
                        account_id, name, clan_tag, generic_money, premium_money, premium_until,
                        exp_total, quest_faction, rating, rating_before, active_kit, autobuy,
                        next_item_id, next_quest_instance, tutorial_step, tutorial_done
                     ) VALUES (10, 'Alice', '', 777, 0, 0, 0, 0, 1000, 1000, 1, 0, 1, 1, 0, 0)",
                    [],
                )
                .unwrap();
        }
        let mut repository = SqliteGameRepository::open(&dir.db()).unwrap();
        assert_eq!(repository.version().unwrap(), MIGRATIONS.len() as i64);
        assert_eq!(repository.load_all().unwrap().len(), 1);
        repository.record_match(&record(PUBLIC, 1000)).unwrap();
        let history = repository.history().unwrap().unwrap();
        let card = history.player(10).unwrap().unwrap();
        assert_eq!(card.totals.matches, 1);
        assert_eq!(
            (card.totals.counters.shots, card.totals.counters.hits),
            (100, 40)
        );
        assert_eq!(
            history.player_matches(10, MatchesPage::newest(1)).unwrap()[0].kits.len(),
            2
        );
        assert_eq!(history.favourites(10, 10).unwrap().weapons.len(), 2);
        assert_eq!(history.player_weapons(10, WeaponRanking::Kills, Order::Descending, 10).unwrap().len(), 2);
    }

    /// A match of before the history written after it (made again from its
    /// recording) takes the next number, and is listed by its end: after
    /// the newer ones in every list, pages and days alike. The matches of srp
    /// keep their numbers.
    #[test]
    fn matches_are_listed_by_their_end_whatever_their_number() {
        let dir = TempDir::new("by-end");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 5_000)).unwrap();
        repository.record_match(&record(PUBLIC, 6_000)).unwrap();
        let mut old = record(PUBLIC, 1_000);
        old.source = Source::Recording;
        repository.record_match(&old).unwrap();
        repository.record_match(&record(PUBLIC, 7_000)).unwrap();
        // Numbers in the order of writing: 1 (5000), 2 (6000), 3 (1000), 4 (7000).
        let ids = |list: Vec<MatchSummary>| list.iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(history.matches(None, 10, None).unwrap()), [4, 2, 1, 3]);
        assert_eq!(ids(history.matches(Some(2), 10, None).unwrap()), [1, 3]);
        assert_eq!(ids(history.matches(Some(1), 1, None).unwrap()), [3]);
        assert_eq!(
            ids(history.matches(Some(3), 10, None).unwrap()),
            Vec::<u64>::new()
        );
        // A number of no match: past the latest one numbered under it.
        assert_eq!(
            ids(history.matches(Some(99), 10, None).unwrap()),
            [4, 2, 1, 3]
        );
        assert_eq!(
            ids(history.matches(None, 10, Some(7)).unwrap()),
            [4, 2, 1, 3]
        );
        assert_eq!(ids(history.matches(Some(1), 10, Some(7)).unwrap()), [3]);
        let played: Vec<u64> = history
            .player_matches(10, MatchesPage::newest(10))
            .unwrap()
            .iter()
            .map(|played| played.summary.id)
            .collect();
        assert_eq!(played, [4, 2, 1, 3]);
        let paged: Vec<u64> = history
            .player_matches(10, MatchesPage { after: 3, ..MatchesPage::newest(10) })
            .unwrap()
            .iter()
            .map(|played| played.summary.id)
            .collect();
        assert_eq!(paged, [3]);
        // The days of a period hold the old match by its end.
        assert_eq!(history.player_days(10, 0).unwrap()[0].1.matches, 4);
        assert_eq!(history.player_days(10, 2_000).unwrap()[0].1.matches, 3);
    }

    /// The backfill's step (26) on a file of the step before: the lines keep
    /// everything, with their match's end; the matches are srp's own.
    #[test]
    fn the_backfill_step_keeps_the_lines_and_gives_them_their_end() {
        let dir = TempDir::new("backfill-step");
        let own = MIGRATIONS
            .iter()
            .position(|step| *step == BACKFILL_MIGRATION)
            .expect("the step is in the list");
        {
            let connection = Connection::open(dir.db()).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE g26_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);",
                )
                .unwrap();
            for earlier in &MIGRATIONS[..own] {
                connection.execute_batch(earlier).unwrap();
            }
            connection
                .execute(
                    "INSERT INTO g26_meta (key, value) VALUES ('schema', ?1)",
                    [own as i64],
                )
                .unwrap();
            connection
                .execute_batch(
                    "INSERT INTO g26_matches (game_match_id, replay_id, ended_at, duration_ms, map_id,
                         game_mode, match_level, kind, eligibility, winner, team0_points, team1_points)
                     VALUES (7, 'rec026g_20261121-000000_00000007', 4242, 900000, 3, 2, 12, 'public',
                         'counted', 'team0', 5, 3);
                     INSERT INTO g26_match_players (match_id, account_id, clan_id, team, place,
                         presence, rating, score, kills, deaths, assists, headshots, grenade_kills,
                         melee_kills, batteries, captures, artefacts, shots, hits, seat, outcome,
                         played_ms, experience)
                     VALUES (1, 10, NULL, 0, 1, 'finished', 123, 200, 9, 3, 1, 2, 0, 0, 0, 0, 0,
                         50, 20, 0, 'won', 900000, 77);",
                )
                .unwrap();
        }
        let (_repository, history) = repository(&dir);
        let connection = Connection::open(dir.db()).unwrap();
        let (ended, rating, experience): (i64, Option<u16>, Option<u32>) = connection
            .query_row(
                "SELECT ended_at, rating, experience FROM g26_match_players WHERE match_id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!((ended, rating, experience), (4242, Some(123), Some(77)));
        let source: String = connection
            .query_row("SELECT source FROM g26_matches WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(source, "live");
        let played = history.player_matches(10, MatchesPage::newest(5)).unwrap();
        assert_eq!((played.len(), played[0].line.kills), (1, 9));
    }

    /// The recount of the matches written `few_players` while six were
    /// needed leaves the totals as if each that had the evidence had been
    /// written counted, and runs once.
    #[test]
    fn the_few_players_recount_adds_up_as_a_counted_match_once() {
        let few = MatchKind::Public(Eligibility::FewPlayers);
        // Each match with whether it is counted now.
        let matches = || -> Vec<(MatchRecord, bool)> {
            let plain = record(few, 100);
            // Alice's clan on both sides: neither won nor lost for it.
            let mut both_sides = record(few, 200);
            both_sides.players[1].clan_id = Some(7);
            let mut short = record(few, 300);
            short.info.duration_ms = 200_000;
            for player in &mut short.players {
                player.line.played_ms = 200_000;
            }
            // Its length is short of five minutes, a line's stay is not.
            let mut long_stay = record(few, 400);
            long_stay.info.duration_ms = 200_000;
            let mut no_numbers = record(few, 500);
            for player in &mut no_numbers.players {
                (player.line.score, player.line.kills, player.line.deaths) = (0, 0, 0);
            }
            let mut alone = record(few, 600);
            alone.players.truncate(1);
            vec![
                (plain, true),
                (both_sides, true),
                (short, false),
                (long_stay, true),
                (no_numbers, false),
                (alone, false),
            ]
        };
        let dump = |history: &MatchHistory| -> Vec<Vec<rusqlite::types::Value>> {
            let connection = history.reader();
            let mut rows = Vec::new();
            for query in [
                "SELECT * FROM g26_player_totals ORDER BY 1",
                "SELECT * FROM g26_clan_totals ORDER BY 1",
                "SELECT * FROM g26_player_items ORDER BY 1, 2",
                "SELECT * FROM g26_player_weapons ORDER BY 1, 2",
                "SELECT id, eligibility FROM g26_matches ORDER BY id",
            ] {
                let mut statement = connection.prepare(query).unwrap();
                let columns = statement.column_count();
                let found = statement
                    .query_map([], |row| {
                        (0..columns).map(|at| row.get(at)).collect::<rusqlite::Result<Vec<_>>>()
                    })
                    .unwrap();
                rows.extend(found.map(Result::unwrap));
                rows.push(Vec::new());
            }
            rows
        };
        let dir = TempDir::new("recount");
        let (mut recounting, history) = repository(&dir);
        recounting.record_match(&record(PUBLIC, 50)).unwrap();
        for (written, _) in matches() {
            recounting.record_match(&written).unwrap();
        }
        let before = dump(&history);
        assert_eq!(
            recounting.recount_few_players_once().unwrap(),
            Some(Recount {
                counted: 3,
                left: 2
            })
        );
        let recounted = dump(&history);
        assert_ne!(recounted, before);

        let counted_dir = TempDir::new("recount-counted");
        let (mut counted, counted_history) = repository(&counted_dir);
        counted.record_match(&record(PUBLIC, 50)).unwrap();
        for (mut written, counts) in matches() {
            if counts {
                written.kind = PUBLIC;
            }
            counted.record_match(&written).unwrap();
        }
        assert_eq!(recounted, dump(&counted_history));

        assert_eq!(recounting.recount_few_players_once().unwrap(), None);
        assert_eq!(dump(&history), recounted);
    }

    /// The history of retired copies made plain once is the history of the
    /// same matches played with the plain items: a match held with the copy
    /// and the plain gun has one row of it, summed, and counts once; the
    /// favourite weapon is judged on the sums.
    #[test]
    fn retired_copies_are_their_plain_items_in_the_history_once() {
        use crate::v026g::favourite::{Favourite, FavouriteWeapons};

        const VSSK: u16 = 365;
        const DUSK: u16 = 2250;
        const HELMET_COPY: u16 = 301;
        let retired = [
            CopyToPlain { copy: HELMET_COPY, plain: HELMET },
            CopyToPlain { copy: DUSK, plain: VSSK },
        ];
        let plain_of = |dict_id: u16| {
            retired.iter().find(|pair| pair.copy == dict_id).map_or(dict_id, |pair| pair.plain)
        };
        let held = |held_ms: u64, kills: u64| WeaponCounts {
            kills,
            shots: 10 * kills,
            longest_kill_dm: 100 * kills,
            held_ms,
            ..WeaponCounts::default()
        };
        // Alice's weapons and kits of each match: the Dusk alone; the Dusk
        // and the VSSK, each held shorter than the AK, together longer; the
        // VSSK alone; a private match with the Dusk.
        let matches = || -> Vec<MatchRecord> {
            let played = [
                (PUBLIC, vec![(DUSK, held(400_000, 10))], vec![kit(0, 10, &[(0, HELMET_COPY), (7, DUSK)])]),
                (
                    PUBLIC,
                    vec![(DUSK, held(100_000, 2)), (VSSK, held(150_000, 3)), (AK, held(200_000, 1))],
                    vec![kit(0, 2, &[(0, HELMET_COPY), (7, DUSK)]), kit(2, 3, &[(0, HELMET), (7, VSSK)])],
                ),
                (PUBLIC, vec![(VSSK, held(300_000, 5))], vec![kit(0, 5, &[(0, HELMET), (7, VSSK)])]),
                (MatchKind::Private, vec![(DUSK, held(500_000, 7))], vec![kit(0, 7, &[(7, DUSK)])]),
            ];
            played
                .into_iter()
                .enumerate()
                .map(|(at, (kind, weapons, kits))| {
                    let mut written = record(kind, 100 * (at as u64 + 1));
                    written.players[0].weapons = weapons.into_iter().collect();
                    written.players[0].kits = kits;
                    written
                })
                .collect()
        };
        let dump = |history: &MatchHistory| -> Vec<Vec<rusqlite::types::Value>> {
            let connection = history.reader();
            let mut rows = Vec::new();
            for query in [
                "SELECT * FROM g26_player_items ORDER BY 1, 2",
                "SELECT * FROM g26_player_weapons ORDER BY 1, 2",
                "SELECT * FROM g26_match_weapons ORDER BY 1, 2, 3",
                "SELECT * FROM g26_match_kit_items ORDER BY 1, 2, 3, 4",
            ] {
                let mut statement = connection.prepare(query).unwrap();
                let columns = statement.column_count();
                let found = statement
                    .query_map([], |row| {
                        (0..columns).map(|at| row.get(at)).collect::<rusqlite::Result<Vec<_>>>()
                    })
                    .unwrap();
                rows.extend(found.map(Result::unwrap));
                rows.push(Vec::new());
            }
            rows
        };

        let dir = TempDir::new("retired-to-plain");
        let (mut made_once, history) = repository(&dir);
        for written in matches() {
            made_once.record_match(&written).unwrap();
        }
        let made = made_once.history_retired_to_plain_once(&retired).unwrap().unwrap();
        assert_eq!(
            made,
            [
                (
                    retired[0],
                    PlainRows {
                        matches: 2,
                        kit_items: 2,
                        item_totals: 1,
                        ..PlainRows::default()
                    }
                ),
                (
                    retired[1],
                    PlainRows {
                        matches: 3,
                        weapon_rows: 3,
                        weapon_rows_added: 1,
                        kit_items: 3,
                        weapon_totals: 1,
                        item_totals: 1,
                    }
                ),
            ]
        );
        let made_plain = dump(&history);

        let plain_dir = TempDir::new("retired-to-plain-played");
        let (mut played, played_history) = repository(&plain_dir);
        for mut written in matches() {
            let alice = &mut written.players[0];
            let mut weapons: BTreeMap<u16, WeaponCounts> = BTreeMap::new();
            for (&dict_id, counts) in &alice.weapons {
                let sum = weapons.entry(plain_of(dict_id)).or_default();
                let (before, more) = (sum.values(), counts.values());
                let added = WeaponCounts::of_values(std::array::from_fn(|at| before[at] + more[at]));
                *sum = WeaponCounts {
                    longest_kill_dm: sum.longest_kill_dm.max(counts.longest_kill_dm),
                    ..added
                };
            }
            alice.weapons = weapons;
            for item in alice.kits.iter_mut().flat_map(|kit| &mut kit.items) {
                item.dict_id = plain_of(item.dict_id);
            }
            played.record_match(&written).unwrap();
        }
        assert_eq!(made_plain, dump(&played_history));

        let vssk = history.player_weapons(10, WeaponRanking::Held, Order::Descending, 10).unwrap();
        assert_eq!((vssk[0].dict_id, vssk[0].matches, vssk[0].counts.held_ms), (VSSK, 3, 950_000));
        let favourites = history.favourites(10, 10).unwrap();
        assert_eq!(favourites.weapons[0], ItemTotals { dict_id: VSSK, matches: 3 });
        assert_eq!(favourites.armour, [ItemTotals { dict_id: HELMET, matches: 3 }]);
        let mut favourite = FavouriteWeapons::of_history(&history.held_since(0).unwrap());
        assert_eq!(favourite.of(10, 400), Some(Favourite { weapon: VSSK, kills: 10 + 2 + 3 + 5 }));

        assert_eq!(made_once.history_retired_to_plain_once(&retired).unwrap(), None);
        assert_eq!(dump(&history), made_plain);
    }

    #[test]
    fn weapon_forms_written_after_the_first_migration_merge_with_the_base_once() {
        let dir = TempDir::new("forms-to-base");
        let (mut repository, history) = repository(&dir);
        const PPSH: u16 = 106;
        let forms = [2295, 3853].map(|copy| CopyToPlain { copy, plain: PPSH });
        // v101 set the first marker before players acquired further forms.
        retired_to_plain(&mut repository.connection, "history_forms_made_base", &forms).unwrap();
        let mut written = record(PUBLIC, 100);
        written.players[0].weapons.clear();
        written.players[0].kits.clear();
        for (place, id, kills) in [(0, PPSH, 2), (1, 2295, 3), (2, 3853, 5)] {
            written.players[0].weapons.insert(id, WeaponCounts {
                kills,
                held_ms: 1000 * kills,
                ..WeaponCounts::default()
            });
            written.players[0].kits.push(kit(place, kills, &[(7, id)]));
        }
        repository.record_match(&written).unwrap();
        let merged = repository.history_forms_to_base_once(&forms).unwrap().unwrap();
        assert_eq!(merged.len(), 2);
        let weapons = history.player_weapons(10, WeaponRanking::Held, Order::Descending, 10).unwrap();
        assert_eq!(weapons.len(), 1);
        assert_eq!((weapons[0].dict_id, weapons[0].matches, weapons[0].counts.kills), (PPSH, 1, 10));
        assert_eq!(history.favourites(10, 10).unwrap().weapons, [ItemTotals { dict_id: PPSH, matches: 1 }]);
        assert_eq!(repository.history_forms_to_base_once(&forms).unwrap(), None);
    }

    #[test]
    fn a_players_weapons_add_up_over_its_counted_public_matches() {
        let dir = TempDir::new("weapons");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        // A longer kill with the AK, and a grenade's (one kill, no shot).
        let mut second = record(PUBLIC, 200);
        let alice = &mut second.players[0].weapons;
        alice.get_mut(&AK).unwrap().longest_kill_dm = 900;
        alice.remove(&PISTOL);
        alice.insert(
            GRENADE,
            WeaponCounts {
                kills: 1,
                ..WeaponCounts::default()
            },
        );
        // An item only held.
        alice.insert(
            HELMET,
            WeaponCounts {
                held_ms: 4_000,
                ..WeaponCounts::default()
            },
        );
        repository.record_match(&second).unwrap();
        // Kept, never added up.
        for kind in [
            MatchKind::Private,
            MatchKind::VsBots,
            MatchKind::Public(Eligibility::Short),
        ] {
            repository.record_match(&record(kind, 300)).unwrap();
        }
        let first = weapons(10, 80);
        assert_eq!(
            history.player_weapons(10, WeaponRanking::Kills, Order::Descending, 10).unwrap(),
            [
                WeaponTotals {
                    dict_id: AK,
                    matches: 2,
                    counts: WeaponCounts {
                        kills: 20,
                        headshots: 4,
                        wall_kills: 2,
                        ricochet_kills: 2,
                        deaths: 8,
                        shots: 160,
                        hits: 60,
                        damage: 190_000,
                        kill_distance_dm: 5_000,
                        longest_kill_dm: 900,
                        held_ms: 800_000,
                    },
                },
                WeaponTotals {
                    dict_id: PISTOL,
                    matches: 1,
                    counts: first[&PISTOL],
                },
                WeaponTotals {
                    dict_id: GRENADE,
                    matches: 1,
                    counts: WeaponCounts {
                        kills: 1,
                        ..WeaponCounts::default()
                    },
                },
            ]
        );
        assert_eq!(
            history
                .player_weapons(10, WeaponRanking::Kills, Order::Descending, 1)
                .unwrap()
                .len(),
            1
        );
        assert!(
            history
                .player_weapons(99, WeaponRanking::Kills, Order::Descending, 10)
                .unwrap()
                .is_empty()
        );
        // By any of its numbers, either end first; one with nothing to
        // divide last either way.
        let number = |by: WeaponRanking, counts: &WeaponCounts| -> Option<f64> {
            let ratio = |of: u64, by: u64| (by != 0).then(|| of as f64 / by as f64);
            match by {
                WeaponRanking::Kills => Some(counts.kills as f64),
                WeaponRanking::Kd => ratio(counts.kills, counts.deaths.max(1)),
                WeaponRanking::KillsPerMinute => ratio(counts.kills, counts.held_ms),
                WeaponRanking::HeadshotRate => ratio(counts.headshots, counts.kills),
                WeaponRanking::Accuracy => ratio(counts.hits, counts.shots),
                WeaponRanking::KillDistance => ratio(counts.kill_distance_dm, counts.kills),
                WeaponRanking::WallKills => Some(counts.wall_kills as f64),
                WeaponRanking::WallKillRate => ratio(counts.wall_kills, counts.kills),
                WeaponRanking::RicochetKills => Some(counts.ricochet_kills as f64),
                WeaponRanking::Held => Some(counts.held_ms as f64),
            }
        };
        for by in [
            WeaponRanking::Kills,
            WeaponRanking::Kd,
            WeaponRanking::KillsPerMinute,
            WeaponRanking::HeadshotRate,
            WeaponRanking::Accuracy,
            WeaponRanking::KillDistance,
            WeaponRanking::WallKills,
            WeaponRanking::WallKillRate,
            WeaponRanking::RicochetKills,
            WeaponRanking::Held,
        ] {
            let numbers = |order: Order| -> Vec<Option<f64>> {
                history
                    .player_weapons(10, by, order, 10)
                    .unwrap()
                    .iter()
                    .map(|weapon| number(by, &weapon.counts))
                    .collect()
            };
            for order in [Order::Descending, Order::Ascending] {
                let listed = numbers(order);
                assert_eq!(listed.len(), 3, "{by:?}");
                assert!(in_order(&listed, order), "{by:?} {order:?}: {listed:?}");
            }
        }
        let rows = |table: &str, account_id: u32| -> i64 {
            history
                .reader()
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE account_id = ?1"),
                    [account_id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        // Three weapons and no weapon in four matches, four in the second.
        assert_eq!(rows("g26_match_weapons", 10), 3 * 4 + 4);
        // The same with what was counted under no weapon, and the item held.
        assert_eq!(rows("g26_player_weapons", 10), 5);
    }

    #[test]
    fn a_read_in_progress_blocks_neither_the_writer_nor_other_reads() {
        let dir = TempDir::new("readers");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        let count = |connection: &Connection| -> i64 {
            connection
                .query_row("SELECT COUNT(*) FROM g26_matches", [], |row| row.get(0))
                .unwrap()
        };
        let slow = history.reader();
        slow.execute_batch("BEGIN").unwrap();
        assert_eq!(count(&slow), 1);
        repository.record_match(&record(PUBLIC, 200)).unwrap();
        assert_eq!(history.player(10).unwrap().unwrap().totals.matches, 2);
        // The slow one still reads what it began with.
        assert_eq!(count(&slow), 1);
        slow.execute_batch("COMMIT").unwrap();
    }

    #[test]
    fn a_public_match_that_does_not_count_is_served_and_names_its_players_only() {
        let dir = TempDir::new("uncounted");
        let (mut repository, history) = repository(&dir);
        let short = MatchKind::Public(Eligibility::Short);
        repository.record_match(&record(short, 100)).unwrap();
        let (summary, players) = history.game_match(1).unwrap().unwrap();
        assert_eq!(summary.eligibility, Eligibility::Short);
        assert_eq!(players.len(), 2);
        assert_eq!(history.player_matches(10, MatchesPage::newest(10)).unwrap().len(), 1);
        assert_eq!(history.account_by_name("Alice").unwrap(), Some(10));
        assert_eq!(
            history.player(10).unwrap().unwrap().totals,
            Totals::default()
        );
        let everything = |_| true;
        assert!(
            history
                .top(PlayerRanking::Totals(TotalsKey::Kills), Order::Descending, 0, 10, &everything)
                .unwrap().players
                .is_empty()
        );
        assert!(
            history
                .top(PlayerRanking::Totals(TotalsKey::Matches), Order::Descending, 0, 10, &everything)
                .unwrap().players
                .is_empty()
        );
        assert!(history.best(0, 10, &everything).unwrap().is_empty());
        assert!(history.player_days(10, 0).unwrap().is_empty());
        assert!(history.clans(ClanRanking::Totals(TotalsKey::Matches), Order::Descending, 10).unwrap().is_empty());
        assert_eq!(history.favourites(10, 10).unwrap(), Favourites::default());
        // The next one counts.
        repository.record_match(&record(PUBLIC, 200)).unwrap();
        assert_eq!(history.player(10).unwrap().unwrap().totals.matches, 1);
    }

    #[test]
    fn the_kits_used_are_kept_with_what_they_held() {
        let dir = TempDir::new("kits");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        let alice_kits = vec![
            kit(0, 10, &[(0, HELMET), (7, AK), (10, PISTOL)]),
            kit(2, 4, &[(7, PISTOL)]),
        ];
        let matches = history.player_matches(10, MatchesPage::newest(10)).unwrap();
        assert_eq!(matches[0].kits, alice_kits);
        assert_eq!(
            (
                matches[0].line.counters.shots,
                matches[0].line.counters.hits
            ),
            (100, 40)
        );
        let (_, players) = history.game_match(1).unwrap().unwrap();
        assert_eq!(players[0].kits, alice_kits);
        assert_eq!(players[1].kits, [kit(1, 6, &[(7, AK)])]);
        // No kit kept: an empty list, the line still there.
        let mut bare = record(PUBLIC, 200);
        bare.players[1].kits.clear();
        repository.record_match(&bare).unwrap();
        let (_, players) = history.game_match(2).unwrap().unwrap();
        assert!(players[1].kits.is_empty());
        assert_eq!(players[1].line.kills, 6);
    }

    #[test]
    fn favourites_count_the_matches_an_item_was_held_in() {
        let dir = TempDir::new("favourites");
        let (mut repository, history) = repository(&dir);
        for (kind, at) in [
            (PUBLIC, 100),
            (PUBLIC, 200),
            // Not public: kept, not added up.
            (MatchKind::Private, 300),
        ] {
            repository.record_match(&record(kind, at)).unwrap();
        }
        let favourites = history.favourites(10, 10).unwrap();
        // The pistol is in both of Alice's kits: one match each time.
        let item = |dict_id| ItemTotals {
            dict_id,
            matches: 2,
        };
        assert_eq!(favourites.weapons, [item(AK), item(PISTOL)]);
        assert_eq!(favourites.armour.len(), 1);
        assert_eq!(
            (favourites.armour[0].dict_id, favourites.armour[0].matches),
            (HELMET, 2)
        );
        assert_eq!(history.favourites(10, 1).unwrap().weapons.len(), 1);
        assert_eq!(history.favourites(11, 10).unwrap().weapons[0].matches, 2);
        assert_eq!(history.favourites(99, 10).unwrap(), Favourites::default());
    }

    #[test]
    fn the_lists_read_past_more_banned_than_they_hold() {
        let dir = TempDir::new("banned");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        let banned = 100..100 + MatchHistory::MAX_ROWS as u32 + 10;
        let mut theirs = record(PUBLIC, 200);
        theirs.players = banned
            .clone()
            .map(|account_id| {
                repository
                    .save(account_id, &Account::new(&format!("Banned{account_id}")))
                    .unwrap();
                PlayerRecord {
                    account_id,
                    clan_id: None,
                    line: line(0, 1, 1000 + u64::from(account_id), 50, 0),
                    kits: Vec::new(),
                    weapons: BTreeMap::new(),
                    whole: false,
                    against_humans: None,
                }
            })
            .collect();
        repository.record_match(&theirs).unwrap();
        let keep = |account_id| !banned.contains(&account_id);
        let names = |top: Vec<TopPlayer>| -> Vec<String> {
            top.into_iter().map(|top| top.player.name).collect()
        };
        let by_score = PlayerRanking::Totals(TotalsKey::Kills);
        let top = |limit| names(history.top(by_score, Order::Descending, 0, limit, &keep).unwrap().players);
        assert_eq!(top(10), ["Alice", "Bob"]);
        assert_eq!(top(1), ["Alice"]);
        // A page says whether the list goes on; the next one starts after it.
        let page = |after| {
            let page = history
                .top(by_score, Order::Descending, after, 1, &keep)
                .unwrap();
            (names(page.players), page.more)
        };
        assert_eq!(page(0), (vec!["Alice".to_owned()], true));
        assert_eq!(page(1), (vec!["Bob".to_owned()], false));
        assert_eq!(page(2), (Vec::new(), false));
        let best: Vec<String> = history
            .best(0, 10, &keep)
            .unwrap()
            .into_iter()
            .map(|best| best.player.name)
            .collect();
        assert_eq!(best, ["Alice", "Bob"]);
        // Unfiltered, the banned fill the list.
        assert_eq!(
            history.top(by_score, Order::Descending, 0, 100, &|_| true).unwrap().players.len(),
            MatchHistory::MAX_ROWS
        );
    }

    #[test]
    fn the_accuracy_list_needs_its_shots() {
        let dir = TempDir::new("accuracy");
        let (mut repository, history) = repository(&dir);
        // Alice: 100 shots, 40 hits a match; Bob 20 hits of the same.
        let mut played = record(PUBLIC, 100);
        played.players[1].line.counters.hits = 20;
        for _ in 0..9 {
            repository
                .record_match(&MatchRecord {
                    source: Source::Live,
                    play: None,
                    replay_id: record(PUBLIC, 100).replay_id,
                    ..played.clone()
                })
                .unwrap();
        }
        let top = |history: &MatchHistory| -> Vec<String> {
            history
                .top(PlayerRanking::Accuracy, Order::Descending, 0, 10, &|_| true)
                .unwrap().players
                .into_iter()
                .map(|top| top.player.name)
                .collect()
        };
        assert!(top(&history).is_empty(), "900 shots are not enough");
        repository.record_match(&played).unwrap();
        repository.record_match(&played).unwrap();
        assert_eq!(top(&history), ["Alice", "Bob"]);
        let accurate = history.top(PlayerRanking::Accuracy, Order::Descending, 0, 1, &|id| id != 10)
            .unwrap().players;
        assert_eq!(accurate[0].player.name, "Bob");
        assert_eq!(accurate[0].totals.matches, 10, "a match is kept once");
    }

    #[test]
    fn public_matches_are_served_and_added_up_the_others_only_kept() {
        let dir = TempDir::new("kinds");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 1000)).unwrap();
        repository
            .record_match(&record(MatchKind::Private, 2000))
            .unwrap();
        repository
            .record_match(&record(MatchKind::VsBots, 3000))
            .unwrap();
        repository.record_match(&record(PUBLIC, 4000)).unwrap();

        let kept: i64 = Connection::open(dir.db())
            .unwrap()
            .query_row("SELECT COUNT(*) FROM g26_matches", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept, 4, "every match is kept");

        let card = history.player(10).unwrap().unwrap();
        assert_eq!(card.player.name, "Alice");
        assert_eq!(
            card.player.clan,
            Some(ClanRef {
                id: 7,
                tag: "SKH".to_owned()
            })
        );
        assert_eq!(card.skills, [(103, 2), (101, 5)]);
        // The build of the active loadout (`skill-loadouts.md`): loadout 3, carrying build 2.
        let mut alice = Account::new("Alice");
        *alice.skills_mut() = vec![(103, 2), (101, 5)];
        crate::v026g::presets::choose(&mut alice, 3, 0).unwrap();
        crate::v026g::presets::choose_skill_build(&mut alice, survarium::v026g::skills::BuildId::ALL[1]);
        *alice.skills_mut() = vec![(201, 4)];
        repository.save(10, &alice).unwrap();
        assert_eq!(history.player(10).unwrap().unwrap().skills, [(201, 4)]);
        crate::v026g::presets::choose(&mut alice, 1, 0).unwrap();
        repository.save(10, &alice).unwrap();
        assert_eq!(history.player(10).unwrap().unwrap().skills, [(103, 2), (101, 5)]);
        assert_eq!(
            card.totals,
            Totals {
                matches: 2,
                mixed_matches: 0,
                wins: 2,
                losses: 0,
                score: 600,
                kills: 28,
                deaths: 12,
                counters: Counters {
                    assists: 2,
                    headshots: 4,
                    grenade_kills: 0,
                    melee_kills: 0,
                    batteries: 2,
                    capture_hundredths: 100,
                    artefacts: 6,
                    shots: 200,
                    hits: 80,
                },
                played_ms: 1_200_000,
                earned: Earned {
                    experience: 300,
                    played_ms: 1_200_000,
                },
            }
        );
        let bob = history.player(11).unwrap().unwrap();
        assert_eq!(
            (bob.totals.matches, bob.totals.wins, bob.totals.losses),
            (2, 0, 2)
        );
        assert_eq!(bob.player.clan, None);

        let ids: Vec<u64> = history.matches(None, 50, None)
            .unwrap()
            .iter()
            .map(|summary| summary.id)
            .collect();
        assert_eq!(ids, [4, 1]);
        assert!(history.game_match(2).unwrap().is_none());
        assert!(history.game_match(3).unwrap().is_none());
        let (summary, players) = history.game_match(4).unwrap().unwrap();
        assert_eq!(summary.players, 2);
        assert_eq!(summary.info.winner, Winner::FirstTeam);
        assert_eq!(summary.info.team_points, [5, 3]);
        assert_eq!(players[0].player.name, "Alice");
        assert_eq!(players[0].line, line(0, 1, 300, 14, 6));
        assert_eq!(players[1].line.team, 1);
        assert!(history.player(99).unwrap().is_none());
    }

    /// A match against the server's bots adds to its players' totals and
    /// their clans' what its humans did to each other, with their time in it:
    /// Alice killed Bob twice (once by a headshot), whatever her lines say of
    /// its bots. A mixed match, no win, loss or score; a clan's once. The
    /// day's totals, the days, the top lists and all time count it so. One
    /// without it adds nothing.
    #[test]
    fn a_match_against_bots_adds_up_what_its_humans_did_to_each_other() {
        let dir = TempDir::new("against-humans");
        let (mut repository, history) = repository(&dir);
        let none = record(MatchKind::VsBots, 500);
        repository.record_match(&none).unwrap();
        assert_eq!(history.player(10).unwrap(), None, "nothing counted: nobody named");
        let mut fought = record(MatchKind::VsBots, 1000);
        fought.players[0].against_humans = Some(AgainstHumans {
            kills: 2,
            headshots: 1,
            ..AgainstHumans::default()
        });
        fought.players[1].against_humans = Some(AgainstHumans {
            deaths: 2,
            ..AgainstHumans::default()
        });
        // Bob played for Alice's clan then.
        fought.players[1].clan_id = Some(7);
        repository.record_match(&fought).unwrap();

        let alice = Totals {
            mixed_matches: 1,
            kills: 2,
            counters: Counters {
                headshots: 1,
                ..Counters::default()
            },
            played_ms: 600_000,
            ..Totals::default()
        };
        assert_eq!(history.player(10).unwrap().unwrap().totals, alice);
        let bob = Totals {
            mixed_matches: 1,
            deaths: 2,
            played_ms: 600_000,
            ..Totals::default()
        };
        assert_eq!(history.player(11).unwrap().unwrap().totals, bob);
        let clan = history.clan(ClanKey::Id(7)).unwrap().unwrap().clan.totals;
        assert_eq!(
            (clan.mixed_matches, clan.kills, clan.deaths, clan.played_ms),
            (1, 2, 2, 1_200_000)
        );
        let mut day = history.totals_since(0, &|_| true).unwrap();
        day.sort_by_key(|(player, _)| player.account_id);
        let day: Vec<Totals> = day.into_iter().map(|(_, totals)| totals).collect();
        assert_eq!(day, [alice, bob]);
        assert_eq!(history.player_days(10, 0).unwrap(), [("1970-01-01".to_owned(), alice)]);
        let top = |by| -> Vec<u32> {
            let page = history.top(by, Order::Descending, 0, 10, &|_| true).unwrap();
            page.players.iter().map(|top| top.player.account_id).collect()
        };
        assert_eq!(top(PlayerRanking::Totals(TotalsKey::Matches)), [10, 11]);
        assert_eq!(top(PlayerRanking::Kd), [0_u32; 0], "one match is not enough");
        let kept: (u32, u32, u32) = Connection::open(dir.db())
            .unwrap()
            .query_row(
                "SELECT kills, headshots, deaths FROM g26_match_humans WHERE account_id = 10",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(kept, (2, 1, 0));

        // A counted public match adds itself as before.
        repository.record_match(&record(PUBLIC, 2000)).unwrap();
        let alice = history.player(10).unwrap().unwrap().totals;
        assert_eq!(
            (alice.all_matches(), alice.wins, alice.kills, alice.deaths, alice.played_ms),
            (2, 1, 16, 6, 1_200_000)
        );
        let day = history.totals_since(0, &|_| true).unwrap();
        assert!(day.iter().any(|(player, totals)| player.account_id == 10 && *totals == alice));
        let all = history.all_time().unwrap();
        assert_eq!((all.players, all.matches, all.totals.kills), (2, 2, 16 + 6));
    }

    #[test]
    fn a_players_matches_come_by_page_newest_first() {
        let dir = TempDir::new("pages");
        let (mut repository, history) = repository(&dir);
        for at in 1..=5 {
            repository.record_match(&record(PUBLIC, at * 100)).unwrap();
        }
        repository
            .record_match(&record(MatchKind::Private, 600))
            .unwrap();
        let page: Vec<u64> = history.player_matches(10, MatchesPage::newest(2))
            .unwrap()
            .iter()
            .map(|played| played.summary.id)
            .collect();
        assert_eq!(page, [5, 4]);
        let next: Vec<u64> = history.player_matches(10, MatchesPage { after: 2, ..MatchesPage::newest(2) })
            .unwrap()
            .iter()
            .map(|played| played.summary.id)
            .collect();
        assert_eq!(next, [3, 2]);
        // A limit is 1 to 50.
        assert_eq!(history.player_matches(10, MatchesPage::newest(0)).unwrap().len(), 1);
        assert_eq!(history.matches(Some(3), 50, None).unwrap().len(), 2);
        // The clan's: Alice's matches, not Bob's alone.
        assert_eq!(history.matches(None, 50, Some(7)).unwrap().len(), 5);
        assert!(history.matches(None, 50, Some(8)).unwrap().is_empty());
    }

    /// Whether `numbers` come in `order`, the ones without a number last.
    fn in_order(numbers: &[Option<f64>], order: Order) -> bool {
        let known = numbers.iter().take_while(|number| number.is_some()).count();
        numbers[known..].iter().all(Option::is_none)
            && numbers[..known].windows(2).all(|pair| match order {
                Order::Descending => pair[0] >= pair[1],
                Order::Ascending => pair[0] <= pair[1],
            })
    }

    #[test]
    fn a_players_matches_sort_by_any_of_their_numbers() {
        let dir = TempDir::new("match-sorts");
        let (mut repository, history) = repository(&dir);
        // (place, score, kills, deaths, assists, headshots, shots, hits)
        let lines = [
            (1, 300, 14, 6, 1, 2, 100, 40),
            (3, 120, 0, 9, 4, 0, 0, 0),
            (2, 210, 5, 2, 0, 5, 60, 30),
            (5, 80, 2, 0, 2, 1, 30, 3),
        ];
        for (at, (place, score, kills, deaths, assists, headshots, shots, hits)) in
            lines.into_iter().enumerate()
        {
            let mut record = record(PUBLIC, 100 * (at as u64 + 1));
            record.info.match_level = 10 + (at as u16 * 7) % 4;
            let line = &mut record.players[0].line;
            (line.place, line.score, line.kills, line.deaths) = (place, score, kills, deaths);
            (line.counters.assists, line.counters.headshots) = (assists, headshots);
            (line.counters.shots, line.counters.hits) = (shots, hits);
            repository.record_match(&record).unwrap();
        }
        repository
            .record_match(&record(MatchKind::Private, 900))
            .unwrap();
        let ratio = |of: u64, by: u64| (by != 0).then(|| of as f64 / by as f64);
        let number = |by: MatchRanking, played: &PlayerMatch| -> Option<f64> {
            let line = &played.line;
            match by {
                MatchRanking::Ended => Some(played.summary.info.ended_at as f64),
                MatchRanking::Level => Some(played.summary.info.match_level as f64),
                MatchRanking::Place => Some(line.place as f64),
                MatchRanking::Score => Some(line.score as f64),
                MatchRanking::Kills => Some(line.kills as f64),
                MatchRanking::Deaths => Some(line.deaths as f64),
                MatchRanking::Kd => ratio(line.kills, line.deaths.max(1)),
                MatchRanking::Accuracy => ratio(line.counters.hits, line.counters.shots),
                MatchRanking::Assists => Some(line.counters.assists as f64),
                MatchRanking::HeadshotRate => ratio(line.counters.headshots, line.kills),
            }
        };
        for by in [
            MatchRanking::Ended,
            MatchRanking::Level,
            MatchRanking::Place,
            MatchRanking::Score,
            MatchRanking::Kills,
            MatchRanking::Deaths,
            MatchRanking::Kd,
            MatchRanking::Accuracy,
            MatchRanking::Assists,
            MatchRanking::HeadshotRate,
        ] {
            for order in [Order::Descending, Order::Ascending] {
                let page = |after, limit| {
                    history
                        .player_matches(10, MatchesPage { by, order, after, limit })
                        .unwrap()
                };
                let all = page(0, 10);
                let numbers: Vec<Option<f64>> = all.iter().map(|played| number(by, played)).collect();
                assert_eq!(numbers.len(), 4, "{by:?}");
                assert!(in_order(&numbers, order), "{by:?} {order:?}: {numbers:?}");
                // Its pages follow one another in the same order.
                let pages: Vec<u64> = [page(0, 3), page(3, 3)]
                    .iter()
                    .flatten()
                    .map(|played| played.summary.id)
                    .collect();
                let ids: Vec<u64> = all.iter().map(|played| played.summary.id).collect();
                assert_eq!(pages, ids, "{by:?} {order:?}");
            }
        }
    }

    #[test]
    fn days_add_up_by_utc_day() {
        let dir = TempDir::new("days");
        let (mut repository, history) = repository(&dir);
        const DAY: u64 = 86_400;
        for at in [DAY + 10, DAY + 20, 3 * DAY + 5] {
            repository.record_match(&record(PUBLIC, at)).unwrap();
        }
        let days = history.player_days(10, 0).unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].0, "1970-01-02");
        assert_eq!(
            (days[0].1.matches, days[0].1.wins, days[0].1.kills),
            (2, 2, 28)
        );
        assert_eq!(days[1].0, "1970-01-04");
        let since = history.player_days(10, 2 * DAY).unwrap();
        assert_eq!(since.len(), 1);
        let bob = history.player_days(11, 0).unwrap()[0].1;
        assert_eq!((bob.wins, bob.losses), (0, 2));
    }

    /// A line's outcome, said when the match is settled, is what the totals
    /// and the days count: one who left lost, and a draw is neither.
    #[test]
    fn wins_and_losses_are_the_lines_outcomes() {
        let dir = TempDir::new("outcomes");
        let (mut repository, history) = repository(&dir);
        // Alice left the match her team won.
        let mut left = record(PUBLIC, 100);
        left.players[0].line.presence = Presence::Left;
        left.players[0].line.outcome = Outcome::Lost;
        repository.record_match(&left).unwrap();
        let mut draw = record(PUBLIC, 200);
        draw.info.winner = Winner::Draw;
        for player in &mut draw.players {
            player.line.outcome = Outcome::Neither;
        }
        repository.record_match(&draw).unwrap();
        // A free-for-all: Bob had the most kills.
        let mut ffa = record(PUBLIC, 300);
        // A twist of it, kept as the lobby calls it.
        ffa.info.mode = LobbyMode::Racket;
        ffa.info.winner = Winner::Solo;
        ffa.players[0].line.outcome = Outcome::Lost;
        ffa.players[1].line.outcome = Outcome::Won;
        repository.record_match(&ffa).unwrap();
        let of = |id| {
            let totals = history.player(id).unwrap().unwrap().totals;
            (totals.matches, totals.wins, totals.losses)
        };
        assert_eq!(of(10), (3, 0, 2));
        assert_eq!(of(11), (3, 1, 1));
        let day = history.player_days(10, 0).unwrap()[0].1;
        assert_eq!((day.matches, day.wins, day.losses), (3, 0, 2));
        let (summary, players) = history.game_match(3).unwrap().unwrap();
        assert_eq!(summary.info.winner, Winner::Solo);
        assert_eq!(summary.info.mode, LobbyMode::Racket);
        assert_eq!(players[1].line.outcome, Outcome::Won);
    }

    #[test]
    fn a_periods_totals_and_all_time_add_up_the_counted_matches() {
        let dir = TempDir::new("periods");
        let (mut repository, history) = repository(&dir);
        for (kind, at) in [
            (PUBLIC, 100),
            (PUBLIC, 5_000),
            (PUBLIC, 6_000),
            // Neither counts: too short, and not public.
            (MatchKind::Public(Eligibility::Short), 7_000),
            (MatchKind::Private, 8_000),
        ] {
            repository.record_match(&record(kind, at)).unwrap();
        }
        let since = |from, keep: &dyn Fn(u32) -> bool| -> Vec<(String, u64, u64)> {
            let mut rows: Vec<_> = history
                .totals_since(from, keep)
                .unwrap()
                .into_iter()
                .map(|(player, totals)| (player.name, totals.matches, totals.kills))
                .collect();
            rows.sort();
            rows
        };
        assert_eq!(
            since(5_000, &|_| true),
            [("Alice".to_owned(), 2, 28), ("Bob".to_owned(), 2, 12)]
        );
        assert_eq!(since(5_000, &|id| id != 10), [("Bob".to_owned(), 2, 12)]);
        assert!(since(9_000, &|_| true).is_empty());
        let all = history.all_time().unwrap();
        assert_eq!((all.players, all.matches), (2, 3));
        assert_eq!(
            (all.totals.matches, all.totals.kills, all.totals.deaths),
            (6, 60, 60)
        );
        assert_eq!(all.totals.played_ms, 6 * 600_000);
    }

    /// A match of every mode the lobby has a number for is read back as it was kept: a mode the summary does not know
    /// is an error, and with it the whole list.
    #[test]
    fn a_match_of_every_mode_is_read_back() {
        let dir = TempDir::new("every-mode");
        let (mut repository, history) = repository(&dir);
        for (at, mode) in (1_000..).zip(LobbyMode::ALL) {
            let kept = record(PUBLIC, at);
            repository.record_match(&MatchRecord { info: MatchInfo { mode, ..kept.info }, ..kept }).unwrap();
        }
        let mut read: Vec<LobbyMode> =
            history.matches(None, 100, None).unwrap().into_iter().map(|summary| summary.info.mode).collect();
        read.reverse();
        assert_eq!(read, LobbyMode::ALL);
    }

    /// The maps and modes views' sums: the counted public matches of the
    /// window by map, mode and winner, and by mode and step; kept until a
    /// match is written, of any kind.
    #[test]
    fn plays_add_up_the_counted_matches_by_map_mode_winner_and_step() {
        let dir = TempDir::new("plays");
        let (mut repository, history) = repository(&dir);
        let tdm = LobbyMode::Plain(GameMode::TeamDeathmatch);
        let batteries = LobbyMode::Plain(GameMode::Batteries);
        let played = |kind, at, map, mode, winner, minutes: u32| {
            let mut record = record(kind, at);
            record.info.map_id = MapId::new(map);
            record.info.mode = mode;
            record.info.winner = winner;
            record.info.duration_ms = minutes * 60_000;
            record
        };
        for record in [
            played(PUBLIC, 100, 3, batteries, Winner::FirstTeam, 10),
            played(PUBLIC, 1_000, 3, batteries, Winner::FirstTeam, 12),
            played(PUBLIC, 1_100, 3, batteries, Winner::Draw, 15),
            played(PUBLIC, 1_200, 7, tdm, Winner::SecondTeam, 9),
            played(PUBLIC, 2_100, 7, tdm, Winner::FirstTeam, 11),
            // None counts.
            played(MatchKind::Public(Eligibility::Short), 1_300, 3, batteries, Winner::SecondTeam, 4),
            played(MatchKind::Private, 1_400, 3, batteries, Winner::SecondTeam, 10),
            played(MatchKind::VsBots, 1_500, 7, tdm, Winner::SecondTeam, 10),
        ] {
            repository.record_match(&record).unwrap();
        }
        let window = PlayWindow {
            since: 1_000,
            steps_from: 1_000,
            step: 1_000,
        };
        let plays = history.plays(window).unwrap();
        let mut sums: Vec<_> = plays
            .played
            .iter()
            .map(|played| (played.map_id.get(), played.mode.number(), played.winner, played.matches, played.duration_ms))
            .collect();
        sums.sort_by_key(|&(map, mode, winner, ..)| (map, mode, winner.as_str()));
        assert_eq!(
            sums,
            [
                (3, batteries.number(), Winner::Draw, 1, 15 * 60_000),
                (3, batteries.number(), Winner::FirstTeam, 1, 12 * 60_000),
                (7, tdm.number(), Winner::FirstTeam, 1, 11 * 60_000),
                (7, tdm.number(), Winner::SecondTeam, 1, 9 * 60_000),
            ]
        );
        let mut steps: Vec<_> = plays
            .steps
            .iter()
            .map(|step| (step.mode.number(), step.step, step.matches))
            .collect();
        steps.sort_unstable();
        let mut expected = vec![(batteries.number(), 0, 2), (tdm.number(), 0, 1), (tdm.number(), 1, 1)];
        expected.sort_unstable();
        assert_eq!(steps, expected);
        // All time: the first match too.
        let all = history
            .plays(PlayWindow { since: 0, ..window })
            .unwrap();
        assert_eq!(all.played.iter().map(|played| played.matches).sum::<u64>(), 5);
        // Kept: the same sums until a match is written, then read again.
        assert!(std::sync::Arc::ptr_eq(&plays, &history.plays(window).unwrap()));
        repository
            .record_match(&played(MatchKind::Private, 3_000, 3, batteries, Winner::FirstTeam, 10))
            .unwrap();
        let again = history.plays(window).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&plays, &again));
        assert_eq!(*again, *plays, "a private match counts in none");
        repository
            .record_match(&played(PUBLIC, 3_100, 7, tdm, Winner::Draw, 10))
            .unwrap();
        let more = history.plays(window).unwrap();
        assert_eq!(more.played.iter().map(|played| played.matches).sum::<u64>(), 5);
        assert!(more.steps.contains(&ModeStep { mode: KeptMode::Known(tdm), step: 2, matches: 1 }));
        assert_eq!(KeptMode::of_number(tdm.number()), KeptMode::Known(tdm));
        assert_eq!(KeptMode::of_number(250), KeptMode::Unknown(250), "a mode srp no longer plays");
        assert_eq!(KeptMode::Unknown(250).number(), 250);
    }

    #[test]
    fn the_top_lists_skip_who_is_left_out() {
        let dir = TempDir::new("top");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        let by_kills = history.top(PlayerRanking::Totals(TotalsKey::Kills), Order::Descending, 0, 10, &|_| true)
            .unwrap().players;
        let names: Vec<&str> = by_kills
            .iter()
            .map(|top| top.player.name.as_str())
            .collect();
        assert_eq!(names, ["Alice", "Bob"]);
        let without = history.top(PlayerRanking::Totals(TotalsKey::Matches), Order::Descending, 0, 10, &|id| id != 10)
            .unwrap().players;
        assert_eq!(without.len(), 1);
        assert_eq!(without[0].player.name, "Bob");
        assert_eq!(
            history
                .top(PlayerRanking::Totals(TotalsKey::Matches), Order::Descending, 0, 1, &|_| true)
                .unwrap().players
                .len(),
            1
        );

        let best = history.best(0, 20, &|_| true).unwrap();
        assert_eq!(best[0].player.name, "Alice");
        assert_eq!(best[0].line.score, 300);
        assert!(history.best(101, 20, &|_| true).unwrap().is_empty());
        let without_alice = history.best(0, 1, &|id| id != 10).unwrap();
        assert_eq!(without_alice.len(), 1);
        assert_eq!(without_alice[0].player.name, "Bob");
    }

    #[test]
    fn a_clan_has_its_members_rows_added_up_and_its_members() {
        let dir = TempDir::new("clan");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 100)).unwrap();
        repository
            .record_match(&record(MatchKind::Private, 200))
            .unwrap();
        let clans = history.clans(ClanRanking::Totals(TotalsKey::Matches), Order::Descending, 10).unwrap();
        assert_eq!(clans.len(), 1);
        assert_eq!(
            (clans[0].tag.as_str(), clans[0].level, clans[0].members),
            ("SKH", 1, 1)
        );
        assert_eq!((clans[0].totals.matches, clans[0].totals.score), (1, 300));

        for key in [ClanKey::Id(7), ClanKey::Tag("skh")] {
            let card = history.clan(key).unwrap().unwrap();
            assert_eq!(card.clan.name, "Skhid");
            assert_eq!(card.leader.unwrap().name, "Alice");
            assert_eq!(card.members.len(), 1);
            assert!(card.members[0].commander);
            assert_eq!(card.members[0].totals.kills, 14);
        }
        assert!(history.clan(ClanKey::Id(8)).unwrap().is_none());

        // Carol (12), its commander now, has no public match: counted, but
        // neither named nor listed.
        repository.save(12, &Account::new("Carol")).unwrap();
        let member = |account_id| Member {
            account_id,
            rank: 0,
            status: status::ACCEPTED,
        };
        repository
            .save_clan(&Clan {
                id: 7,
                name: "Skhid".to_owned(),
                tag: "SKH".to_owned(),
                registered: true,
                leader: 12,
                ranks: Vec::new(),
                members: vec![member(10), member(12)],
                daily_message: String::new(),
                experience: 0,
                money: 0,
            })
            .unwrap();
        let card = history.clan(ClanKey::Id(7)).unwrap().unwrap();
        assert_eq!(card.clan.members, 2);
        assert_eq!(card.leader, None);
        let names: Vec<&str> = card
            .members
            .iter()
            .map(|member| member.player.name.as_str())
            .collect();
        assert_eq!(names, ["Alice"]);
        assert!(!card.members[0].commander);
    }

    #[test]
    fn a_match_counts_once_for_a_clan_however_many_members_played() {
        let dir = TempDir::new("clan-once");
        let (mut repository, history) = repository(&dir);
        // Carol (12) and Dave (13) join Alice in clan 7.
        repository.save(12, &Account::new("Carol")).unwrap();
        repository.save(13, &Account::new("Dave")).unwrap();
        let member = |account_id| Member {
            account_id,
            rank: 0,
            status: status::ACCEPTED,
        };
        repository
            .save_clan(&Clan {
                id: 7,
                name: "Skhid".to_owned(),
                tag: "SKH".to_owned(),
                registered: true,
                leader: 10,
                ranks: Vec::new(),
                members: vec![member(10), member(12), member(13)],
                daily_message: String::new(),
                experience: 0,
                money: 0,
            })
            .unwrap();
        let of_clan = |account_id, line| PlayerRecord {
            account_id,
            clan_id: Some(7),
            line,
            kits: Vec::new(),
            weapons: BTreeMap::new(),
            whole: false,
            against_humans: None,
        };
        let with = |winner, players: Vec<PlayerRecord>| {
            let mut played = record(PUBLIC, 100);
            played.info.winner = winner;
            played.players = players;
            played
        };
        let bob = |team| PlayerRecord {
            account_id: 11,
            clan_id: None,
            line: line(team, 1, 100, 6, 14),
            kits: Vec::new(),
            weapons: BTreeMap::new(),
            whole: false,
            against_humans: None,
        };
        for played in [
            // Three members on the winning team: one match, one win.
            with(
                Winner::FirstTeam,
                vec![
                    of_clan(10, line(0, 1, 300, 14, 6)),
                    of_clan(12, line(0, 2, 200, 8, 5)),
                    of_clan(13, line(0, 3, 100, 3, 7)),
                    bob(1),
                ],
            ),
            // Members on both teams: one match, neither won nor lost.
            with(
                Winner::FirstTeam,
                vec![
                    of_clan(10, line(0, 1, 300, 10, 4)),
                    of_clan(12, line(1, 1, 250, 9, 9)),
                ],
            ),
            // Two members, both on the losing team: one match, no win.
            with(
                Winner::FirstTeam,
                vec![
                    bob(0),
                    of_clan(10, line(1, 1, 50, 1, 10)),
                    of_clan(13, line(1, 2, 40, 2, 11)),
                ],
            ),
            // A draw: one match, no win.
            with(
                Winner::Draw,
                vec![of_clan(
                    12,
                    PlayerLine {
                        outcome: Outcome::Neither,
                        ..line(0, 1, 10, 0, 0)
                    },
                )],
            ),
            // Not public: never counted.
            MatchRecord {
                source: Source::Live,
                play: None,
                kind: MatchKind::Private,
                ..with(Winner::FirstTeam, vec![of_clan(10, line(0, 1, 999, 99, 0))])
            },
        ] {
            repository.record_match(&played).unwrap();
        }

        let totals = history.clan(ClanKey::Id(7)).unwrap().unwrap().clan.totals;
        assert_eq!(
            totals,
            Totals {
                matches: 4,
                mixed_matches: 0,
                wins: 1,
                losses: 1,
                score: 300 + 200 + 100 + 300 + 250 + 50 + 40 + 10,
                kills: 14 + 8 + 3 + 10 + 9 + 1 + 2,
                deaths: 6 + 5 + 7 + 4 + 9 + 10 + 11,
                counters: Counters {
                    assists: 8,
                    headshots: 16,
                    grenade_kills: 0,
                    melee_kills: 0,
                    batteries: 8,
                    capture_hundredths: 400,
                    artefacts: 24,
                    shots: 800,
                    hits: 320,
                },
                played_ms: 4_800_000,
                earned: Earned {
                    experience: 8 * 150,
                    played_ms: 4_800_000,
                },
            }
        );
        // The list of clans and the clan's matches agree with the card.
        assert_eq!(
            history.clans(ClanRanking::Totals(TotalsKey::Matches), Order::Descending, 10).unwrap()[0].totals,
            totals
        );
        let listed = history.matches(None, 50, Some(7)).unwrap();
        assert_eq!(listed.len() as u64, totals.matches);
        let ids: Vec<u64> = listed.iter().map(|summary| summary.id).collect();
        assert_eq!(ids, [4, 3, 2, 1]);
        // Each member keeps its own matches.
        let matches_of = |id| history.player(id).unwrap().unwrap().totals;
        assert_eq!((matches_of(10).matches, matches_of(10).wins), (3, 2));
        assert_eq!((matches_of(12).matches, matches_of(12).wins), (3, 1));
        assert_eq!((matches_of(13).matches, matches_of(13).wins), (2, 1));
    }

    #[test]
    fn a_player_is_found_by_its_name_once_it_played_a_public_match() {
        let dir = TempDir::new("name");
        let (mut repository, history) = repository(&dir);
        // No public match yet: names are most often logins, none is found.
        assert_eq!(history.account_by_name("alice").unwrap(), None);
        assert!(history.player(10).unwrap().is_none());
        repository
            .record_match(&record(MatchKind::Private, 100))
            .unwrap();
        assert_eq!(history.account_by_name("alice").unwrap(), None);
        assert!(history.player(10).unwrap().is_none());
        repository.record_match(&record(PUBLIC, 200)).unwrap();
        assert_eq!(history.account_by_name("alice").unwrap(), Some(10));
        assert_eq!(history.account_by_name("Bob").unwrap(), Some(11));
        assert_eq!(history.account_by_name("Carol").unwrap(), None);
        // Carol is an account, but has played no public match.
        repository.save(12, &Account::new("Carol")).unwrap();
        assert_eq!(history.account_by_name("Carol").unwrap(), None);
        assert!(history.player(12).unwrap().is_none());
    }

    #[test]
    fn the_queries_use_their_indexes() {
        let dir = TempDir::new("plans");
        let (_repository, _history) = repository(&dir);
        let connection = Connection::open(dir.db()).unwrap();
        let plan = |sql: &str| -> String {
            let mut statement = connection
                .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                .unwrap();
            let rows = statement
                .query_map([], |row| row.get::<_, String>(3))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            rows.join("; ")
        };
        // A player's matches by their end: off its index, unsorted; by
        // another number: its own lines alone, sorted.
        for order in [Order::Descending, Order::Ascending] {
            let plan = plan_of(&dir, &player_matches_query(MatchRanking::Ended, order), params![1, 5, 0]);
            assert!(plan.contains("g26_match_players_by_account (account_id=?)"), "{plan}");
            assert!(!plan.contains("TEMP B-TREE"), "{plan}");
            let plan = plan_of(&dir, &player_matches_query(MatchRanking::HeadshotRate, order), params![1, 5, 0]);
            assert!(plan.contains("g26_match_players_by_account (account_id=?)"), "{plan}");
            assert!(plan.contains("SEARCH m USING INTEGER PRIMARY KEY"), "{plan}");
        }
        for (sql, index) in [
            (
                "SELECT id FROM g26_matches m WHERE m.kind = 'public'
                   AND (m.ended_at, m.id) < (9, 9)
                 ORDER BY m.ended_at DESC, m.id DESC LIMIT 5",
                "g26_matches_public",
            ),
            (
                "SELECT p.match_id FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id
                 WHERE p.clan_id = 7 AND (p.ended_at, p.match_id) < (9, 9) AND m.kind = 'public'
                 GROUP BY p.ended_at, p.match_id
                 ORDER BY p.ended_at DESC, p.match_id DESC LIMIT 5",
                "g26_match_players_by_clan",
            ),
            (
                "SELECT * FROM g26_player_totals t ORDER BY t.kills DESC LIMIT 5",
                "g26_player_totals_kills",
            ),
            (
                "SELECT a.account_id FROM g26_accounts a
                 JOIN g26_player_totals t ON t.account_id = a.account_id
                 WHERE a.name = 'x' COLLATE NOCASE ORDER BY a.account_id LIMIT 1",
                "g26_accounts_by_name",
            ),
            (
                "SELECT id FROM g26_matches WHERE ended_at >= 5 ORDER BY ended_at LIMIT 1",
                "g26_matches_by_end",
            ),
        ] {
            let plan = plan(sql);
            assert!(
                !plan.contains("SCAN") || plan.contains("USING"),
                "{sql}: {plan}"
            );
            assert!(!plan.contains("TEMP B-TREE"), "{sql}: {plan}");
            assert!(plan.contains(index), "{sql}: {plan}");
        }
        // A player's days read its lines of the period alone, by their end
        // (their sums by day need a sort: 90 days at most).
        let days = plan(
            "SELECT date(m.ended_at, 'unixepoch') AS day, COUNT(*)
             FROM g26_match_players p JOIN g26_matches m ON m.id = p.match_id
             WHERE p.account_id = 1 AND p.ended_at >= 5 AND m.eligibility = 'counted'
             GROUP BY day",
        );
        assert!(
            days.contains("g26_match_players_by_account (account_id=? AND ended_at>?)"),
            "{days}"
        );
    }

    #[test]
    fn the_best_scores_start_from_the_matches_of_the_period() {
        let dir = TempDir::new("best-plan");
        let (_repository, _history) = repository(&dir);
        let connection = Connection::open(dir.db()).unwrap();
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {}", best_query()))
            .unwrap();
        let plan = statement
            .query_map(params![0, 20], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join("; ");
        assert!(
            plan.contains("SEARCH m USING INDEX g26_matches_by_end (ended_at>?)"),
            "{plan}"
        );
        // The players of those matches only, by the primary key.
        assert!(!plan.contains("SCAN p"), "{plan}");
        assert!(plan.contains("SEARCH p USING PRIMARY KEY"), "{plan}");
    }

    fn plan_of(dir: &TempDir, sql: &str, values: impl rusqlite::Params) -> String {
        let connection = Connection::open(dir.db()).unwrap();
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        statement
            .query_map(values, |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join("; ")
    }

    #[test]
    fn the_kits_and_items_queries_use_their_keys() {
        let dir = TempDir::new("kit-plans");
        let (_repository, _history) = repository(&dir);
        for (sql, values) in [
            (kits_query(""), vec![5_i64]),
            (kits_query("AND k.account_id = ?2"), vec![5, 10]),
        ] {
            let plan = plan_of(&dir, &sql, rusqlite::params_from_iter(values));
            assert!(
                plan.contains("SEARCH k USING PRIMARY KEY (match_id=?"),
                "{plan}"
            );
            assert!(
                plan.contains("SEARCH i USING PRIMARY KEY (match_id=? AND account_id=? AND kit=?)"),
                "{plan}"
            );
            assert!(!plan.contains("SCAN"), "{plan}");
            assert!(!plan.contains("TEMP B-TREE"), "{plan}");
        }
        let plan = plan_of(&dir, FAVOURITES, params![10, "weapon", 10]);
        assert!(
            plan.contains("INDEX g26_player_items_by_matches"),
            "{plan}"
        );
        assert!(!plan.contains("TEMP B-TREE"), "{plan}");
    }

    #[test]
    fn the_accuracy_and_average_score_lists_read_their_partial_indexes() {
        let dir = TempDir::new("accuracy-plan");
        let (_repository, _history) = repository(&dir);
        for (by, index) in [
            (PlayerRanking::Accuracy, "g26_player_totals_accuracy"),
            (PlayerRanking::ScoreAvg, "g26_player_totals_score_avg"),
        ] {
            let plan = plan_of(&dir, &top_query(by, Order::Descending), [10]);
            assert!(plan.contains(&format!("SCAN t USING INDEX {index}")), "{plan}");
            // Only the ties are sorted further, by account.
            assert!(!plan.contains("USE TEMP B-TREE FOR ORDER BY"), "{plan}");
        }
    }

    #[test]
    fn the_names_an_account_leaves_are_kept() {
        let dir = TempDir::new("names");
        let (mut repository, history) = repository(&dir);
        repository.record_match(&record(PUBLIC, 1_000)).unwrap();
        let names = |history: &MatchHistory| -> Vec<String> {
            history
                .former_names(10, 10)
                .unwrap()
                .into_iter()
                .map(|former| former.name)
                .collect()
        };
        // Saved as it is: no name left.
        repository.save(10, &Account::new("Alice")).unwrap();
        assert!(names(&history).is_empty());
        repository.save(10, &Account::new("Alisa")).unwrap();
        let left = history.former_names(10, 10).unwrap();
        assert_eq!(names(&history), ["Alice"]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(left[0].until <= now && left[0].until + 60 > now, "{left:?}");
        // Found by the name it left, while nobody has it now.
        assert_eq!(history.account_by_name("alice").unwrap(), Some(10));
        assert_eq!(history.account_by_name("Alisa").unwrap(), Some(10));
        repository.save(11, &Account::new("Alice")).unwrap();
        assert_eq!(history.account_by_name("Alice").unwrap(), Some(11));
        assert_eq!(names(&history), ["Alice"]);
        assert_eq!(
            history.former_names(11, 10).unwrap()[0].name,
            "Bob",
            "each account its own"
        );
        // A name an administrator took from it is not said, nor found by.
        let renamed = Account::new("Alina");
        repository
            .save_admin(
                10,
                Some(&renamed),
                &[AdminAction {
                    at: now,
                    admin: "127.0.0.1".to_owned(),
                    account_id: 10,
                    account: "Alina".to_owned(),
                    kind: "nickname".to_owned(),
                    change: "nickname changed".to_owned(),
                    reason: "test".to_owned(),
                    before: "Alisa".to_owned(),
                    after: "Alina".to_owned(),
                }],
            )
            .unwrap();
        assert_eq!(names(&history), ["Alice"]);
        assert_eq!(history.account_by_name("Alisa").unwrap(), None);
        assert_eq!(history.former_names(99, 10).unwrap(), []);
        // A name taken again is the name now, not one left.
        repository.save(11, &Account::new("Bob")).unwrap();
        let left: Vec<String> = history
            .former_names(11, 10)
            .unwrap()
            .into_iter()
            .map(|former| former.name)
            .collect();
        assert_eq!(left, ["Alice"]);
    }

    #[test]
    fn the_average_score_list_needs_its_matches() {
        let dir = TempDir::new("score-avg");
        let (mut repository, history) = repository(&dir);
        let top = |history: &MatchHistory| -> Vec<String> {
            history
                .top(PlayerRanking::ScoreAvg, Order::Descending, 0, 10, &|_| true)
                .unwrap().players
                .into_iter()
                .map(|top| top.player.name)
                .collect()
        };
        for at in 1..SCORE_AVG_MIN_MATCHES {
            repository.record_match(&record(PUBLIC, at * 100)).unwrap();
        }
        assert!(top(&history).is_empty(), "one match short");
        repository.record_match(&record(PUBLIC, 9_000)).unwrap();
        assert_eq!(top(&history), ["Alice", "Bob"]);
        // The other ratios list the same players, the better first.
        for by in [
            PlayerRanking::WinRate,
            PlayerRanking::Kd,
            PlayerRanking::HeadshotRate,
        ] {
            let listed = history.top(by, Order::Descending, 0, 10, &|_| true).unwrap().players;
            assert_eq!(listed.len(), 2, "{by:?}");
            let names = |listed: &[TopPlayer]| -> Vec<String> {
                listed.iter().map(|top| top.player.name.clone()).collect()
            };
            let mut turned = history.top(by, Order::Ascending, 0, 10, &|_| true).unwrap().players;
            turned.reverse();
            assert_eq!(names(&turned), names(&listed), "{by:?} from the other end");
            let of = |totals: &Totals| match by {
                PlayerRanking::WinRate => totals.wins as f64 / totals.matches as f64,
                PlayerRanking::Kd => totals.kills as f64 / totals.deaths.max(1) as f64,
                _ => totals.counters.headshots as f64 / totals.kills.max(1) as f64,
            };
            assert!(of(&listed[0].totals) >= of(&listed[1].totals), "{by:?}");
        }
    }
}
