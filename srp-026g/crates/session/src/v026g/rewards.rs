//! What a finished 0.26g match gives its players, and the results screen
//! that shows it (`docs/notes/results.md`).
//!
//! The match server hands over a [`MatchResult`] (a plain copy of its own
//! `match_server::v026g::MatchResult`, field for field, so the adapter is a
//! move of each field). [`Results::settle`] changes each player's
//! [`Account`] and keeps a [`MatchReport`]: the results screen (`97`) for
//! each player, the equipment a click on a row shows (`93`), and the
//! notices. Nothing here knows of sockets: the lobby sends what
//! [`MatchReport::lobby_push`] lists when the player's client is in the
//! lobby again, or [`MatchReport::screen_for`] after a sign-in.
//!
//! # The rules
//!
//! The 0.26g data has no reward values, as 0.21d's had none. The numbers
//! are fitted to two results screens of the time and to the wiki and
//! patch notes of 0.24 to 0.27 (`progression_sources.md`, `results.md`
//! §10); they are all in [`super::pay`], each with its tag.
//!
//! - **Score.** The client counts 28 events a kit and weighs them
//!   (`score += round(count × weight × k)`, k = 0.01 for the three battery
//!   events counted in hundredths). At the end of a match the client adds,
//!   by itself, event 11 (participating) for those still in, event 12 (won)
//!   for the winning team and event 27 for a player under new-player
//!   protection, all to kit 0 (PROVEN: 0.26g `shared_statistics::
//!   finish_match` 0x2F4CF0; 0.21d's also added event 16, 0.26g's does
//!   not). The last snapshot the server holds is from before that, so the
//!   server adds the first two itself, as 0.21d's did (their weights are
//!   0).
//! - **The pay is by the screen's three rows**, each cell its plain
//!   amount times the level-15 multiplier (`match_levels_dict`:
//!   `money_k`, `experience_k`, `reputation_k`), rounded down after
//!   multiplying (PROVEN by the second screen):
//!   - *Enemies killed*: [`pay::SRP_KILL`] a kill (50 silver, 6
//!     experience, 1 reputation: twice the original's [`pay::KILL`] silver
//!     and experience, the owner's of 2026-11-13). A team kill is in the
//!     row and pays nothing.
//!   - *Help ally*: [`pay::HELP`] (10 / 1 / 1) an assist, a teammate
//!     cured or a teammate rescued.
//!   - *Match Activity Rewards*: a fixed part for a match played to the
//!     end ([`pay::ACTIVITY_WON`]; [`pay::ACTIVITY_NOT_WON`] of it when
//!     the match was not won; none for a player who left early) and
//!     [`pay::ACTIVITY_PER_SCORE`] for each point of "other score": the
//!     score of the row's own events (every event that is no kill and no
//!     help), counted with the weights the match was played with
//!     ([`Terms::score_weights`], the ones the scoreboard used; a Research
//!     match's weigh its captures and its "kill invader": `static_info::
//!     RESEARCH_WEIGHTS`).
//! - **30,000 silver for staying to the end** ([`pay::FINISH_SILVER`], the
//!   owner's of 2026-11-13): flat, to every player who finished a paid
//!   match, in its main kit's activity cell; no rate, level or factor
//!   touches it. Forfeited matches pay nothing.
//! - **The rates** use the old level-15 row for everyone. Silver uses
//!   `SRP_MONEY_RATE` percent (default 330) on top of that row,
//!   their experience times `SRP_EXPERIENCE_RATE` (default 3); their
//!   reputation and the quests' times `SRP_REPUTATION_RATE` percent
//!   (default 180). Each is half again of what it was before 2026-11-09:
//!   what premium paid.
//! - **Reputation** goes to the faction whose quests the account takes;
//!   none until it chose one (PROVEN: patch note 0.25a).
//! - **No premium account** (the owner, 2026-11-09): the half again of
//!   the rows it paid is in the rates, for every account
//!   (`docs/notes/premium.md`); the screen's premium block is empty.
//! - **The daily bonus**: the first three victories of a day pay the
//!   rows' experience and reputation once more, and no silver
//!   ([`super::bonus`]; PROVEN by the first screen). So the total is rows
//!   + daily.
//! - **Levels**: the account's table ([`Account::add_experience`]); each
//!   level pays [`pay::level_reward`].
//! - **The balance rating** (srp's own, for the sides of a match:
//!   [`balance`]): moved by a match that had `SRP_BALANCE_RATED_PLAYERS`
//!   players or more in it (default 4), each by its share of the match.
//! - **Quests**: [`quests::evaluate_scaled`] with the match's numbers:
//!   a quest's silver and reputation times the level-15 multipliers,
//!   its reputation times `SRP_REPUTATION_RATE` percent too, and twice in
//!   one of the day's doubled matches.
//! - **A match against the server's bots** ("Player vs Bots",
//!   [`MatchResult::paid_as`]) uses the same base payout and item levels.
//!   A player whose
//!   score is 0 finds no drop (the owner's of 2026-12-03); nor does one
//!   below `SRP_PVB_MIN_ACTIONS` kills, assists and twice its batteries, a
//!   late joiner its share of them (`Shared::min_actions`), which withholds
//!   the flat silver for staying and the floor too. Quests and the daily
//!   bonus count in it as in any match, whatever the player did there, but
//!   only for one who played it to its end (below: a forfeited match counts
//!   for neither) and was in it from play's start or for [`COUNTED_STAY_MS`],
//!   and not offline ([`Counts`]). As every match with a bot
//!   of the server's, it moves no balance rating; of a public one the K/D
//!   counts what its humans did to each other alone
//!   ([`PlayerResult::against_humans`]). **It pays only when it came to its own end** (the
//!   mode's rule or the time limit) with its player in it (the owner's of
//!   2026-10-23: a match left at once ended at once and paid what was
//!   made, so leaving was a way to farm). One its player left, lost, or
//!   stood still in (`SRP_PVB_STALL_S`), or whose world was lost, ends
//!   `Deserted` and pays nothing: no silver, experience, reputation, quest,
//!   daily bonus, drop or drop card ([`Reward::forfeited`]). What it used is taken as in any
//!   match (supplies, autobuy). Its screen shows the match's numbers with
//!   every cell 0.
//! - **A room with a PIN's match** ([`MatchResult::paid_as`]; the
//!   owner's of 2026-10-20): pays nothing to anyone in it, late joiners
//!   too: no experience, silver, reputation, quest, daily bonus or drop, and
//!   takes nothing (no supplies used, no autobuy after it). Its screen opens with the match's numbers and
//!   nothing paid, and takes no drop card.
//! - **A mission** ([`MatchResult::paid_as`]): pays silver and experience as a match against bots, to the same
//!   screen, whose rows are its players alone (`servers/srp`): nothing unless it came to its own end with its player
//!   in it, the same quests and daily bonus, no rating, no drop card, and no gift at its end
//!   ([`pay::MISSION_GIFT`]); what it gives at random is what the squad found in it: each found stash, at a won
//!   mission's end, one roll as a drop card's for every player there ([`Results::settle`]). Two other differences. **Won**, everyone there at its end has the finishers' silver
//!   and the floor, however little they shot (a mission rewards slipping past), and the bonus its story names
//!   ([`MatchResult::story_bonus`]), on the quests' row. **Lost**, it asks for actions as a match against bots does,
//!   and pays the finishers' silver only after [`pay::MISSION_LOST_FINISH_AFTER_MS`] of play (it can be lost on
//!   purpose). The history keeps it as a mission's, which the site serves in no list.
//! - **No wear** (the owner's choice of 2026-10-13, and no repair since
//!   2026-11-08): a match wears no item.
//! - **A drop**: for a player who stayed to the end, always one roll of
//!   `drop_card_drop` at the player's equipment level, as a drop card's (the
//!   owner's of 2026-11-04): a weapon, an armour piece or a camouflage or
//!   decal not owned yet, whole; never money or a voucher. The screen shows
//!   its chance, 100 %, as the first of its parts.
//! - **A drop card** (`drop_card`, used on the results screen) is one
//!   roll of `drop_card_drop` at the same level odds, and only one for each
//!   player that finished the match: [`Results::use_drop_card`]
//!   (`docs/notes/drop_cards.md`).
//! - **Consumables used** are taken off the stacks as far as the last
//!   trusted snapshot proves them used, and autobuy (always on, no setting)
//!   buys them back as far as the silver goes: [`super::autobuy`]. A round
//!   is every account's and never used up ([`super::rounds`]). The screen's money total is net of what they
//!   spent: the client takes it off itself, from the lists the inventory
//!   push carries (`VictoryScreen.updateMoney`); the rows here are gross.
//! - **A level reached** is told with important message 14
//!   ([`super::notices`]).
//!
//! # Who gets what
//!
//! | the player | gets |
//! |---|---|
//! | stayed to the end | everything above |
//! | stayed to the end of a match against bots with a score of 0, or below its actions floor | everything above but the drop (and, below the floor, the floor and the flat silver for staying) |
//! | came late into a match against bots and was in it for less than [`COUNTED_STAY_MS`] | everything above but the quests and the daily bonus |
//! | of a match against bots that did not come to its own end, or that it was not in at the end | nothing paid, no quest and no daily bonus counted; what it used is taken ([`Reward::forfeited`]) |
//! | left early | what its counters earned (kills, help, other score), quests; nothing of the activity row's fixed part, no floor, no 30,000 for staying, no daily bonus and no drop |
//! | never got into the match | nothing |
//! | left by its own word and came into the match again (a new place) | its latest place's as above; the place it left counts for nothing ([`MatchResult::latest_places`]) |
//! | any, when play never began (`played_ms` is `None`) | nothing |
//! | any, when no snapshot was trusted (`trusted_by` 0) | no counters and no winner: the fixed part of a match not won, the 30,000 for staying, a drop (none against bots: the score is 0) |
//! | any, when one client alone vouched (`trusted_by` 1) | in full, as 0.21d paid a match one client was alone in (its numbers passed the match server's checks) |
//!
//! A match no client ever reached ([`MatchEnd::NoShow`]) has no report, nor
//! has a room's match called off before its countdown
//! ([`MatchEnd::NotMade`]): no screen, pay or quest.
//! A deserted match is a match all of whose players left early.
//!
//! # What the screen shows
//!
//! The three score lines are the game's own
//! (`gameplay/ui/victory_screen.options`: `categories` and
//! `event_categories`): kills, help, and everything else. A line's amount
//! is how many of its paying events the kit made (finishing and winning
//! count one each); the server sends nothing more for a column whose
//! amount is 0. Each line carries its own silver, experience and
//! reputation: the screen shows them row by row.
//! The daily block is the day's double pay ([`super::bonus`]); the
//! equipment block what the kit's items add (`items_rules::kit_bonuses`).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use survarium::v026g::dictionary::{Dictionary, MatchLevel};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::drops::{self, DropTable, Drops, Rng};
use survarium::v026g::lobby::{
    MissionPage, StashItem,
    self, AccountBody, BonusColumn, FULL_CONDITION, FullResult, ItemDescr, ResultRow,
    ServerMessage, TitleHolder, WireError, limits,
};
use survarium::v026g::catch_battery::{self, HeldMs, SoloRank};
use survarium::v026g::arms_race::{self, Climb};
use survarium::v026g::maps::{GameMode, RuleMode};
use survarium::v026g::match_msgs::snapshot::{EVENTS, HUNDREDTHS, KITS, PlayerStatistics, event};
use survarium::v026g::match_msgs::static_info::{self, SCORE_WEIGHTS};
use survarium::v026g::quests::MatchStats as QuestStats;
use survarium::v026g::twist::Armed;
use survarium::v026g::twist::LobbyMode;

use super::account::Account;
use super::level_stats::{AgainstHumans, KillsDeaths};
use super::match_kind::PaidAs;
use super::pay::{self, Pay};
use super::persist::GameRepository;
use super::persist::history::{self, MatchKind, MatchRecord};
use super::quests::{self, Notice, REPUTATION_LEVEL_MESSAGE};
use super::replays::ReplayId;
use super::{GameAccounts, balance, items_rules, wire};
use crate::LockExt;

/// The winner value of a draw (`survarium::v026g::match_msgs::rules::DRAW`).
pub const DRAW: u8 = survarium::v026g::match_msgs::rules::DRAW;
/// The winner byte of a screen whose match has no known result (0.21d's
/// `game_team_id` for it). The client only compares the byte with the
/// player's team.
pub const NO_WINNER: u8 = 3;

/// A free-for-all's winners' kills: the most anyone of `kills` has, the
/// winners all who have it (ties share the win); `None` with no kill at
/// all (`docs/notes/ffa.md`).
pub fn ffa_top_kills(kills: impl IntoIterator<Item = u16>) -> Option<u16> {
    kills.into_iter().max().filter(|&most| most > 0)
}

/// A free-for-all's screen for the player `player_id`: the screen calls a
/// match won when the player's row's team is the winner team, so the
/// winner team is his column's when he has the winners' kills, the other's
/// when not.
fn ffa_screen(stats: &lobby::MatchStats, player_id: u32) -> lobby::MatchStats {
    let top = ffa_top_kills(stats.rows.iter().map(|row| row.kills));
    solo_screen(stats, player_id, |row| top == Some(row.kills))
}

/// A mode of each for himself's screen for the player `player_id`, who won when `won` says so of
/// his row: the winner team his column's then, the other's when not ([`ffa_screen`]).
fn solo_screen(
    stats: &lobby::MatchStats,
    player_id: u32,
    won: impl Fn(&ResultRow) -> bool,
) -> lobby::MatchStats {
    let own = stats.rows.iter().find(|row| row.player_id == player_id);
    let winner_team = match own {
        Some(row) if won(row) => row.team,
        Some(row) => 1 - row.team,
        None => NO_WINNER,
    };
    lobby::MatchStats {
        winner_team,
        ..stats.clone()
    }
}

/// Who won a match, as its mode decides it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Winners {
    /// One of the two teams (0 or 1), [`DRAW`], or `None`: not known.
    Team(Option<u8>),
    /// A free-for-all: everyone with this many kills, the most
    /// ([`ffa_top_kills`]); `None`: not known, or nobody killed.
    MostKills(Option<u16>),
    /// Catch the Battery: everyone who held a battery this long, the longest
    /// ([`catch_battery::top_held`]); `None`: not known, or nobody held one.
    LongestHeld(Option<HeldMs>),
    /// Arms Race: everyone who climbed this far, the highest ([`arms_race::top_climb`]: the
    /// battery strike's winner alone, else the most ladder kills); `None`: not known, or nobody made
    /// a ladder kill.
    Ladder(Option<Climb>),
}

impl Winners {
    /// The winner team of a match of teams; none of a mode of each for
    /// himself, whose balance rating stays unchanged.
    fn team(self) -> Option<u8> {
        match self {
            Self::Team(team) => team,
            Self::MostKills(_) | Self::LongestHeld(_) | Self::Ladder(_) => None,
        }
    }

    /// Whether its winners are players, each on his own: a mode of each for himself
    /// ([`survarium::v026g::maps::Sides::Own`]).
    fn solo(self) -> bool {
        match self {
            Self::Team(_) => false,
            Self::MostKills(_) | Self::LongestHeld(_) | Self::Ladder(_) => true,
        }
    }

    /// Whether players won it: a team, or players of a mode of each for himself.
    fn decided(self) -> bool {
        matches!(
            self,
            Self::Team(Some(0 | 1)) | Self::MostKills(Some(_)) | Self::LongestHeld(Some(_)) | Self::Ladder(Some(_))
        )
    }
}

/// A mode of each for himself's results screen rows (`docs/notes/ffa.md`): one ranking in the
/// screen's two columns, by what decides the match ([`SoloRank::order`]: the held time in Catch
/// the Battery, then kills, score, fewer deaths, the roster place; a free-for-all's held times
/// are none, so it ranks by kills), the upper half (the extra one of an odd count) team 0, the
/// rest team 1: the screen takes no other team. Each row with its held time.
fn solo_columns(rows: &mut [(ResultRow, HeldMs, Option<Climb>)]) {
    let rank = |(row, held, climb): &(ResultRow, HeldMs, Option<Climb>)| SoloRank {
        climb: climb.map_or(0, Climb::key),
        held: *held,
        kills: u32::from(row.kills),
        score: u32::from(row.score),
        deaths: u32::from(row.deaths),
        place: row.player_id,
    };
    rows.sort_by(|a, b| rank(a).order(&rank(b)));
    let upper = rows.len().div_ceil(2);
    for (rank, (row, _, _)) in rows.iter_mut().enumerate() {
        row.team = u8::from(rank >= upper);
    }
}

/// The three lines of the score: their localization keys and whether the
/// amount is shown (`gameplay/ui/victory_screen.options`, `categories`).
pub const SCORE_LINES: [(&str, bool); 3] = [
    ("st_statistics_score_kills", true),
    ("st_statistics_score_help", true),
    ("st_statistics_score_game_events", false),
];
/// The line each event counts in (the same file, `event_categories`).
pub const EVENT_LINES: [usize; EVENTS] = [
    0, 1, 2, 2, 0, 2, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
];
/// The line of the match activity: the fixed part for finishing and
/// winning, and the other score.
const ACTIVITY_LINE: usize = 2;

/// Event 25: a kill with a weapon of `item_category_grenades` (PROVEN:
/// `shared_statistics::on_player_killed` 0x2F5141 compares the weapon's
/// category with it and counts event 25).
pub const GRENADE_KILL: usize = 25;
/// Event 21: an enemy caught in a trap (0.21d's name for it; LIKELY kept).
pub const ENTRAP_ENEMY: usize = 21;

/// The silver as a dropped item. The client keeps it out of its inventory
/// (`results.md` §3: dict ids 0xD6 and 0xD7, silver and gold, are never
/// added). No drop is gold (`drops::dropped`).
pub const GENERIC_MONEY: u16 = 214;
/// The drop card's item name (`use_drop_card`).
pub const DROP_CARD: &str = "drop_card";

/// The first id the lobby movie gives an item it bought by guess until the
/// buy's answer names it (`Guesses.FIRST_GUESSED_ID`,
/// `docs/notes/lobby-prediction.md`): far above any an account's counter
/// reaches ([`Account::next_item_id`], from 1). A request naming one is the
/// movie's mistake: it is refused as an item the account does not have, and
/// logged as such.
pub const FIRST_GUESSED_ITEM_ID: u32 = 0x7000_0000;

/// The reports kept for players asking again (`41 00`, `3D 00`).
const KEPT: usize = 64;

/// How many of the last matches settled are remembered, so that none is settled again. A repeat can only come from a
/// match server that still has the match, moments after its first result.
const SETTLED_REMEMBERED: usize = 1024;

/// How long a report is kept past [`KEPT`] for an account that was shown
/// its screen: the results screen asks for a row's player when it is
/// clicked (`3D 00 <player> <match>`), for as long as it stays open, and
/// the client has nothing to show for a report that is gone (no "empty"
/// 0x93: `results.md` §2). [srp's own choice: two hours; the client does
/// not say when the screen is closed.]
const SHOWN_FOR_SECONDS: u64 = 2 * 60 * 60;

/// Why a match was over (the match server's `MatchEnd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MatchEnd {
    ModeRule,
    TimeLimit,
    Deserted,
    NoShow,
    /// A room's match called off before its countdown.
    NotMade,
}

impl MatchEnd {
    /// Whether the match came to its own end by the mode's rules: the
    /// mode's rule (a score, the batteries, the tickets) or the time limit.
    /// Not a match everyone left, or whose players stood still or lost its
    /// world (`Deserted`), nor one never played.
    pub fn is_own_end(self) -> bool {
        matches!(self, Self::ModeRule | Self::TimeLimit)
    }
}

/// One roster place of a finished match (the match server's
/// `PlayerResult`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerResult {
    pub place: u8,
    pub session_id: u32,
    pub account_id: u32,
    pub name: String,
    pub team: u8,
    /// The match server's own bot (a match against bots): no account (0),
    /// no session; it is shown and paid nothing.
    pub driven: bool,
    /// Whether the player was ever in the match.
    pub entered: bool,
    pub present_at_end: bool,
    pub left: bool,
    pub time_in_match_ms: u32,
    /// Its counters in the last trusted snapshot, by event and kit.
    pub statistics: Option<PlayerStatistics>,
    /// Payment-only counters after anti-farming limits. `None` pays the
    /// ordinary statistics; scores and quests never use this copy.
    pub pay_statistics: Option<PlayerStatistics>,
    /// The scoreboard's score from those counters.
    pub score: u32,
    pub kills: u16,
    pub deaths: u16,
    pub longest_killstreak: u16,
    /// Its kit choices for a tick before play began (the match server's
    /// `PlayerResult::kit_changes`): each may have been a respawn in place
    /// with the new kit's supplies (patch 31), a life more than its deaths
    /// for what the match used.
    pub kit_changes: u16,
    /// How often a round started again since it came in, respawning it with
    /// the kit's load (Artifact Hunt, `artefact_hunt.md`, "Respawns"; Freeze
    /// Tag); 0 in the modes without rounds.
    pub round_starts: u16,
    /// What the player had left in the last trusted snapshot: alive or
    /// not, the kit in use, and what is left of every item of its profile
    /// (`Supplies::left` adds a stack item up). `None`: not known.
    pub supplies: Option<survarium::v026g::match_msgs::players::Supplies>,
    /// What it did with each weapon, in the last trusted snapshot (the
    /// match server's `PlayerResult::weapons`); empty: not known.
    pub weapons: Vec<survarium::v026g::match_msgs::snapshot::WeaponCounts>,
    /// Catch the Battery: its held time in the last trusted snapshot (the match server's
    /// `PlayerResult::held`); `None`: another mode, or not known.
    pub held: Option<HeldMs>,
    /// Arms Race: how far it climbed in the last trusted snapshot (the match server's
    /// `PlayerResult::climb`); `None`: another mode, or not known.
    pub climb: Option<Climb>,
    /// A human's of a public match against the server's bots: what it did to
    /// its other humans (the match server's `PlayerResult::against_humans`),
    /// all that match counts of it in the K/D and the site's totals. `None`
    /// in any other match, and with no human killed by it nor killing it.
    pub against_humans: Option<AgainstHumans>,
    /// A mission's report to him (the match server's `PlayerResult::mission_page`).
    pub mission_page: Option<MissionPage>,
}

/// How a match ended (the match server's `MatchResult`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchResult {
    pub match_id: u32,
    /// The same match for good (`replays::ReplayId`): the history's key.
    pub replay_id: ReplayId,
    pub map_id: survarium::v026g::maps::MapId,
    /// Its mode; in Blackout (`docs/notes/blackout.md`) every point a
    /// player earns counts twice, in its score and in what the score pays
    /// ([`BLACKOUT_FACTOR`]); the counts (kills, batteries) are as played.
    pub mode: GameMode,
    /// A free-for-all's twist: its kits were not the accounts' own
    /// (`survarium::v026g::twist`), so the counters alone prove no use of
    /// an account's stacks (`autobuy::used`).
    pub twist: Option<Armed>,
    pub match_level: u16,
    pub end: MatchEnd,
    /// 0 or 1, [`DRAW`], or `None` when no trusted snapshot gave a standing.
    pub winner: Option<u8>,
    /// Batteries home (modes 2, 3), tickets left (mode 4) or Research's
    /// points (mode 5).
    pub team_points: [u16; 2],
    pub duration_ms: u32,
    /// `None` if play never began.
    pub played_ms: Option<u32>,
    pub trusted_snapshot_ms: Option<u32>,
    /// How many clients vouched for the snapshot the numbers are from; 0
    /// with none.
    pub trusted_by: u8,
    /// By roster place.
    pub players: Vec<PlayerResult>,
    /// What it pays, of its kind (the match server's `MatchSetup::kind`).
    pub paid_as: PaidAs,
    /// Silver for each player who is there when it is won, on top of what its kind pays, as the match's story names
    /// it: a mission's bonus. 0 in a match whose story names none.
    pub story_bonus: u32,
    /// How many of a mission's stashes the squad had found at its verdict: each gives every player of a won mission who
    /// is there at its end an item. 0 in any other match.
    pub stashes_found: u8,
}

/// What a Blackout match's score and pay are worth: the owner's of
/// 2026-10-25, "in blackout everything should give twice as much match
/// points".
pub const BLACKOUT_FACTOR: f64 = 2.0;

impl MatchResult {
    /// These modes replace all worn items before the match. The account's
    /// gear earns no bonuses and its supplies cannot have been spent.
    fn supplied(&self) -> bool {
        matches!(self.mode, GameMode::ArmsRace | GameMode::FactionWars)
            || self.twist.is_some_and(|twist| !twist.keeps_own_items())
    }

    /// How long each account was in the match, over all the places it had
    /// ([`Self::latest_places`] keeps the latest one's own time alone), on
    /// the match's clock, which runs before play begins too.
    fn stays(&self) -> HashMap<u32, u32> {
        let mut stays: HashMap<u32, u32> = HashMap::new();
        for player in &self.players {
            let stay = stays.entry(player.account_id).or_default();
            *stay = stay.saturating_add(player.time_in_match_ms);
        }
        stays
    }

    /// The result with each account's latest place only: a player that
    /// left the match by its own word and came into it again is a new
    /// place, and the place it left counts for nothing, as if it was not
    /// there (the owner's of 2026-10-19). The server's own bots (account
    /// 0) are all kept.
    pub fn latest_places(&self) -> MatchResult {
        let players = self
            .players
            .iter()
            .enumerate()
            .filter(|(index, player)| {
                player.account_id == 0
                    || !self.players[index + 1..]
                        .iter()
                        .any(|later| later.account_id == player.account_id)
            })
            .map(|(_, player)| player.clone())
            .collect();
        MatchResult {
            players,
            ..self.clone()
        }
    }
}

/// What the rewards of a match are counted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terms {
    /// Unix seconds.
    pub now: u64,
    /// What a match's experience is multiplied by.
    pub experience_rate: u32,
    /// The same base reward row for every equipment level and match type.
    pub multipliers: MatchLevel,
    /// The percent of base silver paid on the match rows.
    pub money_rate: u32,
    /// The percent of the original's reputation the match's rows and its
    /// quests pay.
    pub reputation_rate: u32,
    /// The score weights of the matches of modes 2 to 4; a Research
    /// match's are these with its own three ([`static_info::weights_of`]),
    /// as the match server sends them.
    pub score_weights: [f32; EVENTS],
    /// The fewest players a match must have had in it to move the balance
    /// rating ([`balance::players_in`]). 1: every match does.
    pub rated_players: u32,
    /// What a kill pays before the rates and multipliers: srp's
    /// [`pay::SRP_KILL`], or the original's [`pay::KILL`].
    pub kill: Pay,
    /// The flat silver a player who stays to the end of a paid match gets
    /// on top of its rows ([`pay::FINISH_SILVER`]; 0, the original's: none).
    pub finish_silver: u32,
    /// Minimum `kills + assists + 2 * batteries` required in PvB for finish silver,
    /// median floor top-up, and end-of-match drops (`SRP_PVB_MIN_ACTIONS`, default 8; 0 disables).
    /// Over the whole of play; a player that came in late needs its share (`Shared::min_actions`).
    pub pvb_min_actions: u32,
    /// [`pay::MISSION_WON_MIN_ACTIONS`]: what [`Self::pvb_min_actions`] is to a won mission.
    pub mission_won_min_actions: u32,
    /// [`pay::MISSION_LOST_FINISH_AFTER_MS`].
    pub mission_lost_finish_after_ms: u32,
    /// [`pay::MISSION_GIFT`].
    pub mission_gift: pay::Gift,
    pub counts: Counts,
}

/// How long a player who came late into a match against bots must have been
/// in it for its quests and the daily bonus to count, 3 minutes, over all its
/// stays ([`MatchResult::stays`]). The BOT room takes players into a running
/// round until its last half minute: without this a side about to win is a
/// victory for the taking.
pub const COUNTED_STAY_MS: u32 = 3 * 60_000;

/// What this server's matches count for besides their pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    /// The account's quests and its daily bonus.
    QuestsAndDailyBonus,
    /// Nothing: `srp_offline`'s (`docs/notes/offline-mode.md`). The real
    /// server takes the pay of an offline match alone, and its copy of the
    /// account replaces the local one at a sign-in: a quest met offline would be open
    /// again, and each sign-in would give the day three more doubled
    /// victories.
    PayAlone,
}

impl Terms {
    /// Runtime economy settings, independent of the selected equipment.
    pub fn at(now: u64) -> Self {
        Self {
            now,
            experience_rate: pay::experience_rate(),
            multipliers: pay::multipliers(),
            money_rate: pay::money_rate(),
            reputation_rate: pay::reputation_rate(),
            score_weights: SCORE_WEIGHTS,
            rated_players: balance::rated_players(),
            kill: pay::SRP_KILL,
            finish_silver: pay::FINISH_SILVER,
            pvb_min_actions: super::pvb::min_actions(),
            mission_won_min_actions: pay::MISSION_WON_MIN_ACTIONS,
            mission_lost_finish_after_ms: pay::MISSION_LOST_FINISH_AFTER_MS,
            mission_gift: pay::MISSION_GIFT,
            counts: Counts::QuestsAndDailyBonus,
        }
    }

    /// The same on a player's own server ([`Counts::PayAlone`]).
    pub fn offline(self) -> Self {
        Self { counts: Counts::PayAlone, ..self }
    }
}

/// How a player's match went, for the rewards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Standing {
    /// It was in the match when it ended.
    Finished,
    /// It was in the match and left before the end.
    Left,
    /// Its game never got into the match.
    #[default]
    Absent,
    /// Play never began.
    NotPlayed,
}

/// The item a match dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Dropped {
    pub dict_id: u16,
    /// Units of a stack (silver, gold, vouchers); 1 for anything else.
    pub count: u32,
    /// The instance in the inventory; 0 for silver and gold, which go to
    /// the balances.
    pub item_id: u32,
    /// What the screen is told: a stack's rarity as rolled; for a weapon
    /// or armour its rank, the modifications it was given (as many as its
    /// rarity, `items_rules::roll_modifications`).
    pub rarity: u8,
    /// What the table rolled.
    pub rolled_rarity: u8,
}

/// What a match gave one player.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reward {
    /// Locked on entry, including for a card opened later. Older reports
    /// have only the match grade.
    #[serde(default)]
    pub equipment_level: Option<EquipmentLevel>,
    pub standing: Standing,
    pub won: bool,
    /// The score with the end-of-match events.
    pub score: u32,
    /// What the account got for the match itself: not the quests' pay, not
    /// the levels' rewards.
    pub experience: u32,
    /// Of `experience`, what the daily bonus paid once more (0 in a match
    /// that was none of the day's first three victories); the rest is what
    /// the play earned, which the history keeps ([`Self::played_experience`]).
    #[serde(default)]
    pub daily_experience: u32,
    pub money: u32,
    /// 0: no faction chosen, no reputation.
    pub reputation_faction: u8,
    pub reputation: u32,
    /// The silver of the story's bonus ([`MatchResult::story_bonus`]), paid beside [`Self::money`]; the screen
    /// adds it to the quests' row.
    #[serde(default)]
    pub story_bonus: u32,
    /// The levels reached, and what they paid.
    pub levels: Vec<u8>,
    pub level_money: u32,
    /// The reputation levels the match's own reputation reached.
    pub reputation_levels: Vec<u8>,
    pub quest_money: u32,
    /// `(faction, points)`.
    pub quest_reputation: Vec<(u8, u32)>,
    pub drop: Option<Dropped>,
    /// The chance the drop was rolled with, all its parts together; 0
    /// with no roll.
    pub drop_chance: f32,
    /// The match was one of the day's first three victories: its
    /// experience and reputation were paid once more ([`super::bonus`]).
    pub daily_bonus: bool,
    /// `(dict id, units)` of the stacks the match is known to have used
    /// ([`super::autobuy`]); a report kept before rounds may name ammunition.
    pub supplies_used: Vec<(u16, u32)>,
    /// What autobuy spent after the match: the lists the
    /// results screen shows.
    pub spent: lobby::SpentMoney,
    /// A match against the server's bots ([`MatchResult::vs_bots`]) that
    /// did not come to its own end (the mode's rule or the time limit) with
    /// the player in it: it paid nothing, and takes no drop card. Absent
    /// from a report kept before the rule: not forfeited.
    #[serde(default)]
    pub forfeited: bool,
}

impl Reward {
    /// The experience the play itself earned: its rows and the items' bonus,
    /// without the daily bonus's second pay of the rows.
    pub fn played_experience(&self) -> u32 {
        self.experience.saturating_sub(self.daily_experience)
    }
}

/// One player of a [`MatchReport`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlayerReport {
    pub account_id: u32,
    /// The id the screen knows the player by: its roster place + 1.
    pub player_id: u32,
    pub reward: Reward,
    /// The player's own part of `97`.
    pub full: FullResult,
    /// Its kits as the match left them, for `93`.
    pub body: AccountBody,
    /// Important messages for its client: `(type, text)`. The lobby gives
    /// each its message id.
    pub notices: Vec<Notice>,
    /// A mission's report to him, shown with the screen. None in a report kept before missions had one.
    #[serde(default)]
    pub mission_page: Option<MissionPage>,
}

/// What a match is now ([`Results::per_match`]): the means of its finished
/// results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerMatch {
    /// The experience.
    pub experience: NonZeroU32,
    /// The seconds played.
    pub seconds: NonZeroU32,
}

/// A finished match as the lobby shows it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MatchReport {
    pub match_id: u32,
    pub end: MatchEnd,
    pub match_level: u16,
    /// A private room's screen takes no drop card. Kept as `private` and
    /// `vs_bots` ([`kept_pay`]); a report kept before them is paid as usual.
    #[serde(flatten, with = "kept_pay")]
    pub paid_as: PaidAs,
    /// The part of `97` every player gets.
    pub stats: lobby::MatchStats,
    /// By roster place.
    pub players: Vec<PlayerReport>,
}

/// [`MatchReport::paid_as`] as a kept report has it: the fields `private` and
/// `vs_bots`, either absent in a report kept before it.
mod kept_pay {
    use super::PaidAs;

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Kept {
        #[serde(default)]
        private: bool,
        #[serde(default)]
        vs_bots: bool,
        #[serde(default)]
        mission: bool,
    }

    pub fn serialize<S: serde::Serializer>(paid_as: &PaidAs, to: S) -> Result<S::Ok, S::Error> {
        // A mission's is marked private too: a server from before missions reads it as one that paid nothing.
        let (private, vs_bots, mission) = match paid_as {
            PaidAs::Normal => (false, false, false),
            PaidAs::PrivateRoom => (true, false, false),
            PaidAs::WithBots => (false, true, false),
            PaidAs::Mission => (true, false, true),
        };
        serde::Serialize::serialize(&Kept { private, vs_bots, mission }, to)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<PaidAs, D::Error> {
        let kept: Kept = serde::Deserialize::deserialize(from)?;
        Ok(match (kept.mission, kept.private, kept.vs_bots) {
            (true, _, _) => PaidAs::Mission,
            (false, true, _) => PaidAs::PrivateRoom,
            (false, false, true) => PaidAs::WithBots,
            (false, false, false) => PaidAs::Normal,
        })
    }
}

impl MatchReport {
    pub fn index_of(&self, account_id: u32) -> Option<usize> {
        self.players
            .iter()
            .position(|player| player.account_id == account_id)
    }

    pub fn player(&self, account_id: u32) -> Option<&PlayerReport> {
        self.index_of(account_id).map(|index| &self.players[index])
    }

    /// The results screen of the account's player, for its session `asking`, in the order to send it: a mission's report
    /// (`0xA8`, made for the session whose mission panel spoke alone) and then `97`, which opens the screen. The answer
    /// to `41 00 <match id>` too.
    pub fn screen_for(&self, account_id: u32, asking: u32) -> Option<Result<Vec<ServerMessage>, WireError>> {
        let page = self.player(account_id)?.mission_page.as_ref();
        let page = page.and_then(|page| page.message(self.match_id, asking));
        let screen = self.stats_screen(account_id)?;
        Some(screen.map(|screen| page.into_iter().chain([screen]).collect()))
    }

    /// `97` for the account's player.
    fn stats_screen(&self, account_id: u32) -> Option<Result<ServerMessage, WireError>> {
        let player = self.player(account_id)?;
        if self.stats.game_mode == RuleMode::FreeForAll.number() {
            return Some(lobby::match_stats(
                &ffa_screen(&self.stats, player.player_id),
                &player.full,
            ));
        }
        // Catch the Battery's rows do not say who held longest: the player's own settlement does.
        if self.stats.game_mode == RuleMode::CatchTheBattery.number() || self.stats.game_mode == RuleMode::ArmsRace.number() {
            let won = player.reward.won;
            return Some(lobby::match_stats(
                &solo_screen(&self.stats, player.player_id, |_| won),
                &player.full,
            ));
        }
        Some(lobby::match_stats(&self.stats, &player.full))
    }

    /// `93`, the answer to `3D 00 <player id> <match id>`: the kits of the
    /// player a row of the screen names.
    pub fn player_details(&self, player_id: u32) -> Option<Result<ServerMessage, WireError>> {
        let player = self
            .players
            .iter()
            .find(|player| player.player_id == player_id)?;
        Some(lobby::player_details(
            &FullResult::empty(player_id),
            &player.body,
        ))
    }

    /// The player a row of the screen names.
    pub fn player_of_row(&self, player_id: u32) -> Option<&PlayerReport> {
        self.players.iter().find(|player| player.player_id == player_id)
    }

    /// `89` with the money autobuy spent for the account's
    /// player after the match, for the results screen's lists; `None` when
    /// nothing was spent. Send it before the screen (`97`): a client that
    /// signed in after the match has its inventory without the lists.
    pub fn spent_inventory(
        &self,
        account_id: u32,
        account: &Account,
    ) -> Option<Result<ServerMessage, WireError>> {
        let spent = &self.player(account_id)?.reward.spent;
        (*spent != lobby::SpentMoney::default()).then(|| wire::inventory_with_spent(account, spent))
    }

    /// The notices of the account's player.
    pub fn notices_for(&self, account_id: u32) -> &[Notice] {
        self.player(account_id)
            .map_or(&[], |player| &player.notices)
    }

    /// Everything a client that sat through the match needs when it is in
    /// the lobby again, in order: what the match changed of the account
    /// (inventory before the account, then money, level, reputations,
    /// quests and, with `own`, its row of the Players page), then the
    /// screen. The account goes first because the screen's experience and
    /// reputation bars are read from what the client holds when `97`
    /// arrives (`LobbyMenu.fill_victory_screen`). The notices go after, by
    /// the lobby's own numbering. After the screen the client sends `3C 00`
    /// (answer: the quests).
    pub fn lobby_push(
        &self,
        account_id: u32,
        account: &Account,
        now: u64,
        own: Option<wire::OwnRow>,
        asking: u32,
    ) -> Option<Result<Vec<ServerMessage>, WireError>> {
        let screen = self.screen_for(account_id, asking)?;
        Some((|| -> Result<Vec<ServerMessage>, WireError> {
            let mut push = wire::after_change(account)?;
            // The inventory carries what autobuy spent.
            if let Some(spent) = self.spent_inventory(account_id, account) {
                let spent = spent?;
                if let Some(inventory) = push.iter_mut().find(|message| message.id() == spent.id()) {
                    *inventory = spent;
                }
            }
            push.push(wire::level_and_skills(account)?);
            push.push(wire::reputations(account)?);
            push.push(wire::quests(account, now));
            if let Some(own) = own {
                push.push(wire::player_row(own));
            }
            push.extend(screen?);
            Ok(push)
        })())
    }
}

/// What a signed-in client has not been shown yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Unseen {
    /// The last match it has not seen the screen of.
    pub report: Arc<MatchReport>,
    /// The notices of every match since it was last shown one, in order.
    pub notices: Vec<Notice>,
}

/// The repository row with who has not seen what and the play periods
/// ([`State`]).
const STATE_KEY: &str = "state";
/// A report's row is under this and its match id.
const REPORT_KEY: &str = "report:";

fn report_key(match_id: u32) -> String {
    format!("{REPORT_KEY}{match_id}")
}

/// A stored weapon kit names several modules in a single record. Its outer
/// id can be a muzzle device or a grip even though the wire slot is 3. Check
/// its logical slots together against the body parts worn in the report.
fn report_kit_fits(
    dictionary: &Dictionary,
    modules: &survarium::v026g::weapon_modules::Modules,
    host: u16,
    modifications: &[lobby::Modification],
    record: lobby::Upgrade,
) -> bool {
    use survarium::v026g::modifications::Modifications;
    use survarium::v026g::weapon_modules::{self, Fitted, Kind};
    use survarium::v026g::{scopes::SCOPE_CATEGORY, weapon_kit};

    let Ok(slots) = weapon_kit::unpack(&[record]) else { return false };
    let mut fitted = Fitted::default();
    for slot in slots {
        let Ok(id) = u16::try_from(slot.a) else { return false };
        let Some(item) = dictionary.item(id) else { return false };
        if let Some(kind) = weapon_modules::kind_of_slot(slot.param) {
            fitted = fitted.with(kind, Some(id));
            if kind == Kind::SecondSight {
                let Some(side) = weapon_modules::side_of(slot.value) else { return false };
                fitted = fitted.on_side(side);
            }
        } else if item.category == SCOPE_CATEGORY {
            return false;
        }
    }
    let Some(set) = dictionary.part_set(host) else {
        return modules.check(host, fitted).is_ok();
    };
    let table = Modifications::shared();
    let parts: Vec<_> = modifications.iter()
        .filter(|entry| !entry.state)
        .filter_map(|entry| table.weapon_part(host, entry.id))
        .collect();
    modules.check_selection(set, &parts, fitted).is_ok()
}

/// Remove a report's missing upgrades and obsolete fits (including old
/// scope variants for which a report keeps no inventory to find a replacement).
pub(crate) fn drop_stale_upgrades(report: &mut MatchReport) -> usize {
    use survarium::v026g::scopes::SCOPE_CATEGORY;
    use survarium::v026g::{weapon_kit, weapon_modules::Modules};
    let dictionary = Dictionary::shared();
    let modules = Modules::shared();
    let mut taken = 0;
    let mut clean = |item: &mut lobby::ItemDescr| {
        let host = item.dict_id;
        let before = item.upgrades.len();
        item.upgrades.retain(|record| {
            if record.param == weapon_kit::KIT_SLOT && items_rules::is_weapon(host) {
                return report_kit_fits(dictionary, modules, host, &item.modifications, *record);
            }
            u16::try_from(record.a).ok().and_then(|id| dictionary.item(id))
                .is_some_and(|upgrade| upgrade.category != SCOPE_CATEGORY)
        });
        taken += before - item.upgrades.len();
    };
    for player in &mut report.players {
        if let Some(dropped) = &mut player.full.dropped {
            clean(dropped);
        }
        for item in player.mission_page.iter_mut().flat_map(MissionPage::stash_descriptions_mut) {
            clean(item);
        }
        for item in &mut player.body.items {
            clean(item);
        }
    }
    taken
}

/// The modifications a kept report's items name that the data no longer rolls
/// for them, as the account load replaces an owned one
/// (`survarium::v026g::retired_rolls`): a removed grade or a retired kind
/// becomes its replacement; one of a removed kind (reliability), which the
/// load draws by the item, leaves the screen. Returns how many changed.
pub(crate) fn replace_retired_rolls(report: &mut MatchReport) -> usize {
    use survarium::v026g::modifications::{self, Modifications};
    use survarium::v026g::retired_rolls;
    let table = Modifications::shared();
    let mut changed = 0;
    let mut replace = |item: &mut lobby::ItemDescr| {
        let takes = modifications::item_mods(item.dict_id).map_or(0, |mods| mods.modifications);
        let before = item.modifications.len();
        item.modifications
            .retain(|entry| entry.state || !retired_rolls::of_removed_kind(entry.id));
        changed += before - item.modifications.len();
        for entry in item.modifications.iter_mut().filter(|entry| !entry.state) {
            if table.weapon_part(item.dict_id, entry.id).is_some() {
                continue;
            }
            if let Ok(Some(new)) = retired_rolls::replacement(table, takes, entry.id) {
                entry.id = new;
                changed += 1;
            }
        }
    };
    for player in &mut report.players {
        if let Some(dropped) = &mut player.full.dropped {
            replace(dropped);
        }
        for item in player.mission_page.iter_mut().flat_map(MissionPage::stash_descriptions_mut) {
            replace(item);
        }
        for item in &mut player.body.items {
            replace(item);
        }
    }
    changed
}

/// Reports keep the descriptor sent on the wire, without the account inventory.
/// Recreate the gun-specific modifiers a migrated account now sends.
pub(super) fn restore_descriptor(item: &mut lobby::ItemDescr, dictionary: &Dictionary) {
    item.dict_id = survarium::v026g::retired_items::current(item.dict_id);
    if let Some((base, parts)) = dictionary.legacy_parts(item.dict_id) {
        item.dict_id = base;
        for &(_, part) in parts {
            let fit = dictionary.part_fit(base, part).expect("a legacy part belongs to its gun");
            item.modifications.push(lobby::Modification { id: fit.modification, state: false });
        }
    }
}

/// Make each retired copy or historical form its current item. Return the number changed.
pub(crate) fn retired_items_to_plain(report: &mut MatchReport) -> usize {
    let dictionary = Dictionary::shared();
    let mut changed = 0;
    for player in &mut report.players {
        if let Some(drop) = &mut player.reward.drop {
            let now = survarium::v026g::retired_items::current_in(dictionary, drop.dict_id);
            changed += usize::from(now != drop.dict_id);
            drop.dict_id = now;
        }
        let stashed = player.mission_page.iter_mut().flat_map(MissionPage::stash_descriptions_mut);
        for item in player.full.dropped.iter_mut().chain(stashed).chain(&mut player.body.items) {
            let before = item.dict_id;
            restore_descriptor(item, dictionary);
            changed += usize::from(item.dict_id != before);
        }
    }
    changed
}

/// The reports of a repository's rows that read ([`Results::restored`]
/// keeps those a state lists), for the start's check of what they name
/// (`super::known`).
pub(crate) fn kept_reports(rows: &[(String, String)]) -> Vec<MatchReport> {
    rows.iter()
        .filter(|(key, _)| key.starts_with(REPORT_KEY))
        .filter_map(|(_, body)| serde_json::from_str(body).ok())
        .collect()
}

/// What of [`Inner`] is written beside the reports, as JSON under
/// [`STATE_KEY`]. Lists, sorted: the same state is the same text.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct State {
    /// The matches whose reports are kept, oldest first.
    reports: Vec<u32>,
    /// `(account, the matches it has yet to be shown)`.
    unseen: Vec<(u32, Vec<u32>)>,
    /// `(account, notices of reports no longer kept)`.
    stray: Vec<(u32, Vec<Notice>)>,
    /// `(account, when its last match ended, games of the play period)`.
    periods: Vec<(u32, u64, u32)>,
}

/// What changed since the repository was last written.
#[derive(Default)]
struct Changes {
    /// Anything of [`State`].
    state: bool,
    /// Reports made.
    saved: Vec<u32>,
    /// Reports no longer kept.
    deleted: Vec<u32>,
    /// Matches for the history ([`history`]), not written yet.
    history: Vec<PendingRecord>,
}

/// How many saves in a row may fail to write a match to the history before
/// it is dropped (at [`crate::SAVE_INTERVAL`], 5 minutes: longer than a
/// database stays locked). A match is one transaction under strict CHECKs,
/// so a row that breaks one would fail for ever.
pub(crate) const RECORD_TRIES: u16 = 150;

/// A match on its way to the history.
struct PendingRecord {
    record: MatchRecord,
    /// Saves that failed to write it so far.
    failures: u16,
}

impl Changes {
    fn is_empty(&self) -> bool {
        !self.state && self.saved.is_empty() && self.deleted.is_empty() && self.history.is_empty()
    }
}

#[derive(Default)]
struct MatchGear {
    highest: u8,
    players: HashMap<u32, EquipmentLevel>,
}

#[derive(Default)]
struct Inner {
    changes: Changes,
    reports: VecDeque<Arc<MatchReport>>,
    /// The last matches settled, oldest first ([`SETTLED_REMEMBERED`]). By [`ReplayId`], as a match id alone comes
    /// again after a restart. Not kept across one, which ends the matches.
    settled: VecDeque<ReplayId>,
    /// The matches each account has yet to be shown, oldest first.
    unseen: HashMap<u32, Vec<u32>>,
    /// Matches whose results are not written yet ([`Results::hold`]): nobody is shown them. Not kept across a restart,
    /// which finds only what was written.
    held: HashSet<u32>,
    /// Notices of reports no longer kept.
    stray: HashMap<u32, Vec<Notice>>,
    /// `(when its last match ended, games of the play period)`.
    periods: HashMap<u32, (u64, u32)>,
    /// The match whose results screen each account's client was last sent,
    /// and when (Unix seconds): the screen may still be open, so the
    /// report stays ([`SHOWN_FOR_SECONDS`]).
    shown: HashMap<u32, (u32, u64)>,
    /// The equipment level of each match being played, by the id its
    /// players were sent with: the highest gear level of its players
    /// ([`Results::record_gear`]). Not kept across a restart, which
    /// ends the matches.
    gear: HashMap<u32, MatchGear>,
}

impl Inner {
    /// Takes the match as settled: false if it was already.
    fn settle_once(&mut self, replay_id: &ReplayId) -> bool {
        if self.settled.contains(replay_id) {
            return false;
        }
        if self.settled.len() == SETTLED_REMEMBERED {
            self.settled.pop_front();
        }
        self.settled.push_back(replay_id.clone());
        true
    }

    fn find(&self, match_id: u32) -> Option<Arc<MatchReport>> {
        self.reports
            .iter()
            .rev()
            .find(|report| report.match_id == match_id)
            .cloned()
    }

    /// Make room for one more report: all but the newest `KEPT - 1` go,
    /// except those whose screen an account was sent less than
    /// [`SHOWN_FOR_SECONDS`] before `now` (they are not counted).
    fn make_room(&mut self, now: u64) {
        self.shown
            .retain(|_, &mut (_, at)| now.saturating_sub(at) < SHOWN_FOR_SECONDS);
        let open: Vec<u32> = self.shown.values().map(|&(match_id, _)| match_id).collect();
        let mut free = KEPT - 1;
        let mut gone = Vec::new();
        let mut kept = VecDeque::with_capacity(self.reports.len());
        for report in std::mem::take(&mut self.reports).into_iter().rev() {
            if open.contains(&report.match_id) {
                kept.push_front(report);
            } else if free > 0 {
                free -= 1;
                kept.push_front(report);
            } else {
                gone.push(report);
            }
        }
        self.reports = kept;
        for gone in gone {
            self.changes.state = true;
            self.changes.deleted.push(gone.match_id);
            // Its screen is lost to who has not seen it; its notices are not.
            for player in &gone.players {
                let waits = self
                    .unseen
                    .get(&player.account_id)
                    .is_some_and(|ids| ids.contains(&gone.match_id));
                if waits && !player.notices.is_empty() {
                    self.stray
                        .entry(player.account_id)
                        .or_default()
                        .extend(player.notices.iter().cloned());
                }
            }
        }
    }

    /// Which game of its play period this is for the account, from 1. A
    /// period ends when the account finishes no match for `play_period`
    /// minutes [GUESS: the data has the number 60 and no unit or rule].
    fn game_of_period(&mut self, account_id: u32, now: u64) -> u32 {
        let period = Self::play_period();
        self.changes.state = true;
        let entry = self.periods.entry(account_id).or_insert((now, 0));
        if now.saturating_sub(entry.0) >= period {
            entry.1 = 0;
        }
        *entry = (now, entry.1.saturating_add(1));
        entry.1
    }

    /// A play period's length in seconds.
    fn play_period() -> u64 {
        u64::from(Drops::shared().playtime.play_period) * 60
    }

    /// What is written under [`STATE_KEY`].
    fn state(&self) -> State {
        let mut unseen: Vec<(u32, Vec<u32>)> = self
            .unseen
            .iter()
            .map(|(&account, ids)| (account, ids.clone()))
            .collect();
        unseen.sort_unstable();
        let mut stray: Vec<(u32, Vec<Notice>)> = self
            .stray
            .iter()
            .map(|(&account, notices)| (account, notices.clone()))
            .collect();
        stray.sort_unstable_by_key(|&(account, _)| account);
        // A period that ended a whole period before the newest match did
        // is over whenever its account plays next: not kept.
        let newest = self.periods.values().map(|&(at, _)| at).max().unwrap_or(0);
        let mut periods: Vec<(u32, u64, u32)> = self
            .periods
            .iter()
            .filter(|&(_, &(at, _))| newest.saturating_sub(at) < Self::play_period())
            .map(|(&account, &(at, games))| (account, at, games))
            .collect();
        periods.sort_unstable();
        State {
            reports: self.reports.iter().map(|report| report.match_id).collect(),
            unseen,
            stray,
            periods,
        }
    }
}

/// The finished matches of a running srp: their reports, who has not seen
/// its own yet, and each account's play period.
///
/// [`Results::new`] keeps them in memory only. [`Results::attached`] keeps
/// them in the accounts' repository as well (`g26_results`), so that a
/// restart forgets neither a results screen not shown yet (with its
/// notices) nor
/// which game of its play period an account's next match is.
///
/// The last [`KEPT`] reports stay, and past them any whose screen a client
/// may still have open ([`SHOWN_FOR_SECONDS`]): a click on a row of an open
/// results screen is always answered. (A restart is no gap either: the
/// lobby link of a client does not outlive srp, so no results screen does,
/// and which screens were open is not kept.)
#[derive(Default)]
pub struct Results {
    inner: Mutex<Inner>,
}

impl Results {
    pub fn new() -> Self {
        Self::default()
    }

    /// The equipment level of the match being played that its players
    /// were sent to as `match_id`: the highest gear level of its players
    /// so far ([`Self::record_gear`]); `None` for one it does not
    /// know.
    pub fn match_gear(&self, match_id: u32) -> Option<u8> {
        self.inner.locked().gear.get(&match_id).map(|gear| gear.highest)
    }

    /// A player of gear grade `grade` is in the match `match_id` (made, or
    /// let in late): the match's equipment level is the highest of its
    /// players' (the owner's of 2026-11-01), what its kills and deaths are
    /// counted at when it is settled (`level_stats`). The level now.
    pub fn record_gear(&self, match_id: u32, account_id: u32, grade: u8) -> u8 {
        let mut inner = self.inner.locked();
        let gear = inner.gear.entry(match_id).or_default();
        gear.players.entry(account_id).or_insert_with(|| EquipmentLevel::from_grade(grade));
        gear.highest = gear.highest.max(grade);
        gear.highest
    }

    /// The results kept in `accounts`' repository: what it had of them
    /// when it was opened ([`GameAccounts::take_restored_results`]), and
    /// every change from here written at each [`GameAccounts::flush`]
    /// (the saver's passes, and the one after a match is settled). With
    /// accounts kept in memory it is [`Results::new`].
    pub fn attached(accounts: &GameAccounts) -> Arc<Self> {
        let results = Arc::new(Self::restored(accounts.take_restored_results()));
        let kept = Arc::downgrade(&results);
        accounts.on_flush(Box::new(move |repository| {
            if let Some(results) = kept.upgrade() {
                results.save_changes(repository);
            }
        }));
        results
    }

    /// The results a repository's rows hold ([`Results::save_changes`]
    /// wrote them). A row that does not read (written by other code, or
    /// damaged) is left out with a warning, and a report nothing lists is
    /// deleted at the next save: what is lost is a screen, never anything
    /// an account was given.
    pub fn restored(rows: Vec<(String, String)>) -> Self {
        let mut inner = Inner::default();
        let mut state = State::default();
        let mut bodies: HashMap<u32, String> = HashMap::new();
        for (key, body) in rows {
            if key == STATE_KEY {
                match serde_json::from_str(&body) {
                    Ok(read) => state = read,
                    Err(error) => {
                        log::warn!(
                            "The kept results' state does not read ({error}): the screens not \
                             shown and the play periods of before the restart are forgotten"
                        );
                        inner.changes.state = true;
                    }
                }
            } else if let Some(match_id) =
                key.strip_prefix(REPORT_KEY).and_then(|id| id.parse().ok())
            {
                bodies.insert(match_id, body);
            }
        }
        for match_id in state.reports {
            let Some(body) = bodies.remove(&match_id) else {
                // Listed and not there (its write failed, or the id came twice).
                inner.changes.state = true;
                continue;
            };
            match serde_json::from_str::<MatchReport>(&body) {
                Ok(mut report) if report.match_id == match_id => {
                    let plain = retired_items_to_plain(&mut report);
                    if plain > 0 {
                        log::info!(
                            "The kept report of match {match_id:#x} named {plain} item(s) of a copy no \
                             longer in the game; made their plain items"
                        );
                        inner.changes.saved.push(match_id);
                    }
                    let stale = drop_stale_upgrades(&mut report);
                    if stale > 0 {
                        log::warn!(
                            "The kept report of match {match_id:#x} named {stale} upgrade \
                             record(s) the game data no longer has or fits (a withdrawn scope \
                             pair); taken off"
                        );
                        if !inner.changes.saved.contains(&match_id) {
                            inner.changes.saved.push(match_id);
                        }
                    }
                    let replaced = replace_retired_rolls(&mut report);
                    if replaced > 0 {
                        log::info!(
                            "The kept report of match {match_id:#x} named {replaced} \
                             modification(s) the game data no longer rolls; replaced as the \
                             account load replaces them (retired_rolls)"
                        );
                        if !inner.changes.saved.contains(&match_id) {
                            inner.changes.saved.push(match_id);
                        }
                    }
                    inner.reports.push_back(Arc::new(report));
                }
                Ok(_) => {
                    log::warn!(
                        "The kept report of match {match_id:#x} is another match's; dropped"
                    );
                    inner.changes.state = true;
                    inner.changes.deleted.push(match_id);
                }
                Err(error) => {
                    log::warn!(
                        "The kept report of match {match_id:#x} does not read ({error}); dropped"
                    );
                    inner.changes.state = true;
                    inner.changes.deleted.push(match_id);
                }
            }
        }
        // Reports no state lists: written, and srp ended before the state was.
        inner.changes.deleted.extend(bodies.into_keys());
        inner.unseen = state.unseen.into_iter().collect();
        inner.stray = state.stray.into_iter().collect();
        inner.periods = state
            .periods
            .into_iter()
            .map(|(account, at, games)| (account, (at, games)))
            .collect();
        if !inner.reports.is_empty() || !inner.unseen.is_empty() || !inner.periods.is_empty() {
            log::info!(
                "Restored {} match reports, {} accounts with a results screen not shown yet, {} \
                 play periods",
                inner.reports.len(),
                inner.unseen.len(),
                inner.periods.len()
            );
        }
        Self {
            inner: Mutex::new(inner),
        }
    }

    /// Write what changed since the last call to `repository`: the matches
    /// settled are kept in the history ([`history`], each in one
    /// transaction), the reports no longer kept are deleted, the new ones
    /// written, then the state that lists them. Each row is its own write:
    /// srp ending between two leaves rows [`Results::restored`] puts right.
    /// A write that fails is tried again at the next call; a match that
    /// cannot be written in [`RECORD_TRIES`] calls is dropped, said loudly.
    pub fn save_changes(&self, repository: &mut dyn GameRepository) {
        let (state, saved, deleted, matches) = {
            let mut inner = self.inner.locked();
            if inner.changes.is_empty() {
                return;
            }
            let changes = std::mem::take(&mut inner.changes);
            let state = changes.state.then(|| serde_json::to_string(&inner.state()));
            let saved: Vec<(u32, Result<String, serde_json::Error>)> = changes
                .saved
                .iter()
                .filter_map(|&match_id| {
                    let report = inner.find(match_id)?;
                    Some((match_id, serde_json::to_string(&*report)))
                })
                .collect();
            (state, saved, changes.deleted, changes.history)
        };
        let mut again = Changes::default();
        for mut pending in matches {
            let Err(error) = repository.record_match(&pending.record) else {
                continue;
            };
            pending.failures += 1;
            let replay_id = pending.record.replay_id.as_str();
            if pending.failures >= RECORD_TRIES {
                log::error!(
                    "Match {replay_id} dropped from the history: {RECORD_TRIES} saves could not \
                     write it, the last with {error}"
                );
            } else {
                // Once, not at every save.
                if pending.failures == 1 {
                    log::error!("Match {replay_id} not kept in the history: {error}; retrying");
                }
                again.history.push(pending);
            }
        }
        for match_id in deleted {
            if let Err(error) = repository.delete_result(&report_key(match_id)) {
                log::error!("Match {match_id:#x}'s report not deleted: {error}; retrying");
                again.deleted.push(match_id);
            }
        }
        for (match_id, body) in saved {
            match body {
                Ok(body) => {
                    if let Err(error) = repository.save_result(&report_key(match_id), &body) {
                        log::error!("Match {match_id:#x}'s report not saved: {error}; retrying");
                        again.saved.push(match_id);
                    }
                }
                Err(error) => log::error!(
                    "Match {match_id:#x}'s report cannot be written ({error}): a restart forgets it"
                ),
            }
        }
        match state {
            Some(Ok(body)) => {
                if let Err(error) = repository.save_result(STATE_KEY, &body) {
                    log::error!("The results' state not saved: {error}; retrying");
                    again.state = true;
                }
            }
            Some(Err(error)) => log::error!("The results' state cannot be written: {error}"),
            None => {}
        }
        if !again.is_empty() {
            let mut inner = self.inner.locked();
            inner.changes.state |= again.state;
            inner.changes.saved.extend(again.saved);
            inner.changes.deleted.extend(again.deleted);
            inner.changes.history.extend(again.history);
        }
    }

    /// A match is over: give each player what it earned and keep the
    /// report. Every account changed is marked for saving
    /// ([`GameAccounts::mark_dirty`]); call [`GameAccounts::flush`] after,
    /// with no account locked. `None` for a match nobody reached, and for one
    /// settled already, which gives nothing again. `result` with every place
    /// (not [`MatchResult::latest_places`]): how long an account was in the
    /// match is the time of all it had.
    ///
    /// It locks one account at a time; call it with none locked.
    pub fn settle(
        &self,
        result: &MatchResult,
        accounts: &GameAccounts,
        terms: &Terms,
        rng: &mut Rng,
    ) -> Option<Arc<MatchReport>> {
        // The match's equipment level is of no use past its end.
        let entered = {
            let mut inner = self.inner.locked();
            if !inner.settle_once(&result.replay_id) {
                log::warn!(
                    "Match {:#x} ({}) is settled already; a second result ({:?}) gives nothing",
                    result.match_id,
                    result.replay_id.as_str(),
                    result.end
                );
                return None;
            }
            inner.gear.remove(&result.match_id)
        };
        let gear = entered.as_ref().map(|g| g.highest);
        if matches!(result.end, MatchEnd::NoShow | MatchEnd::NotMade) {
            return None;
        }
        // An account's place it left and came back from counts for
        // nothing: its latest one is its result.
        let stays = result.stays();
        let latest = result.latest_places();
        let result = &latest;
        match result.paid_as {
            PaidAs::PrivateRoom => log::info!("Match {:#x}: private room, no rewards", result.match_id),
            PaidAs::WithBots if !result.end.is_own_end() => log::info!(
                "Match {:#x}: against bots, over before its end ({:?}); no rewards",
                result.match_id,
                result.end
            ),
            PaidAs::Mission if !result.end.is_own_end() => log::info!(
                "Match {:#x}: a mission, over before its end ({:?}); no rewards",
                result.match_id,
                result.end
            ),
            PaidAs::Normal | PaidAs::WithBots | PaidAs::Mission => {}
        }
        let mut shared = Shared::of(result, terms);
        shared.stays = stays;
        // Test bots (`super::bots`; none unless `SRP_BOT_ACCOUNTS` names
        // them) and the match server's own (in every match against bots):
        // a bot is paid no daily bonus. Only a normal match moves
        // the balance rating, and not with a test bot in it; a match against
        // bots moves none by its kind, whoever filled its places.
        let bots: Vec<bool> = result
            .players
            .iter()
            .map(|player| player.driven || accounts.is_bot(player.account_id))
            .collect();
        let unrated_kind = match result.paid_as {
            PaidAs::Normal => false,
            PaidAs::PrivateRoom | PaidAs::WithBots => true,
            PaidAs::Mission => true,
        };
        shared.unrated = unrated_kind
            || result
                .players
                .iter()
                .any(|player| accounts.is_bot(player.account_id));
        shared.money_floor = shared.money_floor(&bots);

        // What the screen's rows need of every account.
        let held: Vec<Option<(u8, String)>> = result
            .players
            .iter()
            .map(|player| {
                accounts.get(player.account_id).map(|account| {
                    let account = account.locked();
                    (account.level(), account.clan_tag.clone())
                })
            })
            .collect();
        let balance_changes = shared.balance_changes(accounts);

        let mut players = Vec::with_capacity(result.players.len());
        // The kits each account used, as its kits were when the match
        // ended (before it is settled), for the history.
        let mut kits = Vec::with_capacity(result.players.len());
        for (index, player) in result.players.iter().enumerate() {
            let standing = shared.standing(player);
            kits.push(
                accounts
                    .get(player.account_id)
                    .map_or_else(Vec::new, |account| {
                        shared.kits_used(&account.locked(), player)
                    }),
            );
            // Only a player who stayed has a game of its play period; a
            // private match is nobody's, nor is a match against bots or a
            // mission that paid nothing.
            let of_period = match result.paid_as {
                PaidAs::Normal | PaidAs::WithBots => !shared.forfeits(player),
                PaidAs::PrivateRoom => false,
                PaidAs::Mission => !shared.forfeits(player),
            };
            let game = if standing == Standing::Finished && held[index].is_some() && of_period {
                self.inner
                    .locked()
                    .game_of_period(player.account_id, terms.now)
            } else {
                0
            };
            let report = match accounts.get(player.account_id) {
                Some(account) => {
                    let mut account = account.locked();
                    if let Some(change) = balance_changes[index] {
                        account.balance = account.balance.moved(change);
                        // A match that moves the balance rating counts its
                        // kills and deaths at its equipment level
                        // (`level_stats`), and no other does.
                        if let Some(gear) = gear {
                            let played = KillsDeaths {
                                kills: u32::from(player.kills),
                                deaths: u32::from(player.deaths),
                            };
                            account.level_stats.played(gear, played);
                        }
                    }
                    // A public match against the server's bots moves no
                    // balance rating; it counts at its level what its humans
                    // did to each other, and nothing of its bots.
                    if let (Some(fights), Some(gear)) = (player.against_humans, gear) {
                        account.level_stats.played(gear, fights.kills_deaths());
                    }
                    let level = entered.as_ref()
                        .and_then(|gear| gear.players.get(&player.account_id).copied())
                        .unwrap_or_else(|| EquipmentLevel::from_match(result.match_level));
                    let (reward, full, notices) = shared.settle_player(
                        &mut account,
                        player,
                        game,
                        bots[index],
                        level,
                        rng,
                    );
                    let stash_items = self.give_stashes(result, player.account_id, &mut account, &reward, level, rng);
                    let body = wire::account_body(&account);
                    drop(account);
                    accounts.mark_dirty(player.account_id);
                    PlayerReport {
                        account_id: player.account_id,
                        player_id: player_id(player),
                        reward,
                        full,
                        body,
                        notices,
                        mission_page: player.mission_page.clone().map(|page| page.with_stash_items(stash_items)),
                    }
                }
                // No 0.26g account: a row of the screen and nothing else.
                None => PlayerReport {
                    account_id: player.account_id,
                    player_id: player_id(player),
                    reward: Reward::default(),
                    full: shared.empty_full(player_id(player)),
                    body: AccountBody {
                        team: wire::LOBBY_TEAM,
                        name: player.name.clone(),
                        clan_tag: String::new(),
                        protection: lobby::NO_PROTECTION,
                        kits: Vec::new(),
                        items: Vec::new(),
                    },
                    notices: Vec::new(),
                    mission_page: None,
                },
            };
            log::info!("{}", reward_line(result, player, &report.reward));
            players.push(report);
        }

        let stats = shared.match_stats(&held);
        let record = shared.history_record(&bots, &players, kits, accounts, gear);
        // The Players page's favourite weapons take the match now, not when
        // the history is next written.
        if let Some(record) = &record {
            accounts.record_favourites(record);
        }
        let report = Arc::new(MatchReport {
            match_id: result.match_id,
            end: result.end,
            match_level: result.match_level,
            paid_as: result.paid_as,
            stats,
            players,
        });
        let mut inner = self.inner.locked();
        // The server's own bots have no account (0) to show it to.
        for player in report
            .players
            .iter()
            .filter(|player| player.account_id != 0)
        {
            inner
                .unseen
                .entry(player.account_id)
                .or_default()
                .push(report.match_id);
        }
        inner.make_room(super::quests::now());
        inner.reports.push_back(report.clone());
        inner.changes.state = true;
        inner.changes.saved.push(report.match_id);
        inner
            .changes
            .history
            .extend(record.map(|record| PendingRecord {
                record,
                failures: 0,
            }));
        Some(report)
    }

    /// What the stashes give a player of a won mission who is there at its end: for each that the squad found, one roll
    /// of `drop_card_drop` at his level, as a drop card's.
    fn give_stashes(
        &self,
        result: &MatchResult,
        account_id: u32,
        account: &mut Account,
        reward: &Reward,
        level: EquipmentLevel,
        rng: &mut Rng,
    ) -> Vec<StashItem> {
        let earned = result.paid_as == PaidAs::Mission && reward.won && !reward.forfeited;
        if !earned {
            return Vec::new();
        }
        let table = &Drops::shared().drop_card;
        (0..result.stashes_found)
            .filter_map(|_| {
                let rolled = drops::match_drop(table, Dictionary::shared(), &account.owned_dict_ids(), level, rng)?;
                let (dropped, item) = give_drop(account, &rolled, rng);
                log::info!(
                    "Match {:#x}: a stash gave account {:#x} {} of item {}",
                    result.match_id,
                    account_id,
                    dropped.count,
                    dropped.dict_id
                );
                Some(StashItem { item, rarity: dropped.rarity })
            })
            .collect()
    }

    /// What the account's client has not been shown, once: call it when the
    /// client is in the lobby (after the match, or after its sign-in's
    /// pushes) and send [`MatchReport::lobby_push`] or
    /// [`MatchReport::screen_for`], then the notices.
    pub fn take_unseen(&self, account_id: u32) -> Option<Unseen> {
        let mut inner = self.inner.locked();
        let ids = inner.unseen.remove(&account_id).unwrap_or_default();
        let (held, ids): (Vec<u32>, Vec<u32>) = ids.into_iter().partition(|id| inner.held.contains(id));
        if !held.is_empty() {
            inner.unseen.insert(account_id, held);
        }
        let mut notices = inner.stray.remove(&account_id).unwrap_or_default();
        if !ids.is_empty() || !notices.is_empty() {
            inner.changes.state = true;
        }
        let mut last = None;
        for match_id in ids {
            if let Some(report) = inner.find(match_id) {
                notices.extend(report.notices_for(account_id).iter().cloned());
                last = Some(report);
            }
        }
        // The lobby sends its screen now: kept while it may be open.
        if let Some(report) = &last {
            inner
                .shown
                .insert(account_id, (report.match_id, super::quests::now()));
        }
        last.map(|report| Unseen { report, notices })
    }

    /// The account's client was sent the screen of `match_id` again (the
    /// answer to `41 00 <match id>`): its report is kept while the screen
    /// may be open, as after [`Results::take_unseen`].
    pub fn shown(&self, account_id: u32, match_id: u32) {
        self.inner
            .locked()
            .shown
            .insert(account_id, (match_id, super::quests::now()));
    }

    /// Whether the account has a match it was not shown and may be now.
    pub fn has_unseen(&self, account_id: u32) -> bool {
        let inner = self.inner.locked();
        inner.unseen.get(&account_id).is_some_and(|ids| ids.iter().any(|id| !inner.held.contains(id)))
    }

    /// Nobody is shown the results of `match_id` till [`Results::release`]: for a match settled by one who writes them
    /// afterwards, called before it is settled. A player is told a result only once it is kept.
    pub fn hold(&self, match_id: u32) {
        self.inner.locked().held.insert(match_id);
    }

    /// The results of `match_id` are written: its players may be shown them.
    pub fn release(&self, match_id: u32) {
        self.inner.locked().held.remove(&match_id);
    }

    /// A kept report, for `41 00 <match id>` and `3D 00 <player> <match>`.
    pub fn find(&self, match_id: u32) -> Option<Arc<MatchReport>> {
        self.inner.locked().find(match_id)
    }

    /// What a match is now, of the kept reports (the newest [`KEPT`]): the
    /// means of every player who finished a paid match against players (no
    /// room with a PIN, no match against bots): its experience and its
    /// seconds played. `None` with no such result, or none
    /// that gave experience or was played.
    pub fn per_match(&self) -> Option<PerMatch> {
        let inner = self.inner.locked();
        let finished = inner
            .reports
            .iter()
            .filter(|report| match report.paid_as {
                PaidAs::Normal => true,
                PaidAs::PrivateRoom | PaidAs::WithBots => false,
                PaidAs::Mission => false,
            })
            .flat_map(|report| &report.players)
            .filter(|player| player.reward.standing == Standing::Finished);
        let (mut experience, mut seconds, mut results) = (0_u64, 0_u64, 0_u64);
        for player in finished {
            experience += u64::from(player.reward.experience);
            seconds += player
                .full
                .play_seconds
                .iter()
                .map(|&s| u64::from(s))
                .sum::<u64>();
            results += 1;
        }
        let mean = |total: u64| {
            let mean = total.checked_div(results)?;
            NonZeroU32::new(u32::try_from(mean).unwrap_or(u32::MAX))
        };
        Some(PerMatch {
            experience: mean(experience)?,
            seconds: mean(seconds)?,
        })
    }

    /// `46 03`: the account uses a drop card on the results screen of
    /// `match_id` at the player's equipment level on entry. One card for
    /// each player that finished the match, once (the owner's rule,
    /// 2026-10-20; the original's screen takes one card too:
    /// `docs/notes/drop_cards.md`). Refused, and nothing changed, for a
    /// match not kept, one the account was not in or left before its end,
    /// a room with a PIN's match (it gives nothing), a match against bots
    /// that paid nothing ([`Reward::forfeited`]), one it used a card
    /// for already, an item that is no drop card of the account, or a roll
    /// that gave nothing. Lock the account before calling it; mark it dirty
    /// after.
    /// Returns the match's level and what the card did.
    ///
    /// The mark is the account's own ([`Account::drop_cards`]): it is
    /// checked and made under the account's lock, which the caller holds
    /// from the check to the grant, and it is written in the same
    /// transaction as the card taken and the item given. So a card is
    /// never taken twice for a match, across a crash too. The results'
    /// lock is held only to read the report and which marks are of reports
    /// still kept, never over the roll.
    pub fn use_drop_card(
        &self,
        match_id: u32,
        account_id: u32,
        account: &mut Account,
        card_item_id: u32,
        rng: &mut Rng,
    ) -> Result<(u16, Result<DropCardUse, WireError>), DropCardRefusal> {
        self.use_drop_card_from(
            &Drops::shared().drop_card,
            match_id,
            account_id,
            account,
            card_item_id,
            rng,
        )
    }

    /// [`Results::use_drop_card`] with the table rolled.
    fn use_drop_card_from(
        &self,
        table: &DropTable,
        match_id: u32,
        account_id: u32,
        account: &mut Account,
        card_item_id: u32,
        rng: &mut Rng,
    ) -> Result<(u16, Result<DropCardUse, WireError>), DropCardRefusal> {
        // With the report, the marks of the matches whose reports are still
        // kept: a card for another is refused anyway, so those go.
        let (report, kept) = {
            let inner = self.inner.locked();
            let report = inner.find(match_id).ok_or(DropCardRefusal::NoMatch)?;
            let mut kept = account.drop_cards.clone();
            kept.retain(|&id| inner.find(id).is_some());
            (report, kept)
        };
        let reward = &report
            .player(account_id)
            .filter(|_| account_id != 0)
            .ok_or(DropCardRefusal::NotAPlayer)?
            .reward;
        if reward.standing != Standing::Finished {
            return Err(DropCardRefusal::NotFinished(reward.standing));
        }
        match report.paid_as {
            PaidAs::PrivateRoom => return Err(DropCardRefusal::Private),
            PaidAs::Mission => return Err(DropCardRefusal::Mission),
            PaidAs::Normal | PaidAs::WithBots => {}
        }
        if reward.forfeited {
            return Err(DropCardRefusal::Forfeited);
        }
        if account.drop_cards.contains(&match_id) {
            return Err(DropCardRefusal::Used);
        }
        let level = reward.equipment_level.unwrap_or_else(|| EquipmentLevel::from_match(report.match_level));
        let used = use_card(account, card_item_id, level, table, rng)?;
        // Marked even when its `98` cannot be written: the card is spent
        // and the item given.
        account.drop_cards = kept;
        if let Err(at) = account.drop_cards.binary_search(&match_id) {
            account.drop_cards.insert(at, match_id);
        }
        Ok((report.match_level, used))
    }
}

/// Why [`Results::use_drop_card`] took no card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropCardRefusal {
    /// No report of the match is kept.
    NoMatch,
    /// The account was not in the match.
    NotAPlayer,
    /// The account was not in the match at its end: it left early, or its
    /// game never got into it.
    NotFinished(Standing),
    /// The account used a card for the match already.
    Used,
    /// A room with a PIN's match: it gives nothing
    /// ([`MatchReport::paid_as`]).
    Private,
    /// A mission's: its stashes are what it gives at random.
    Mission,
    /// A match against bots that did not come to its own end with the
    /// player in it: it paid nothing ([`Reward::forfeited`]).
    Forfeited,
    /// The item is no drop card of the account.
    NoCard,
    /// The item is none of the account's, and its id one the lobby movie
    /// gives an item it bought by guess ([`FIRST_GUESSED_ITEM_ID`]): the
    /// movie sent it before the buy's answer named the item.
    GuessedId,
    /// The roll gave nothing (`drop_card_drop` always gives: a table the
    /// game data broke). The card is kept.
    NoRoll,
}

impl std::fmt::Display for DropCardRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoMatch => f.write_str("no such match kept"),
            Self::NotAPlayer => f.write_str("not a player of the match"),
            Self::NotFinished(standing) => {
                write!(f, "did not finish the match ({standing:?})")
            }
            Self::Used => f.write_str("a card was used for the match already"),
            Self::Private => f.write_str("private match"),
            Self::Mission => f.write_str("a mission"),
            Self::Forfeited => f.write_str("a match against bots not played to its end"),
            Self::NoCard => f.write_str("no drop card of the account"),
            Self::GuessedId => f.write_str(
                "no drop card of the account: an id the lobby guessed for an item it bought, not the server's",
            ),
            Self::NoRoll => f.write_str("the drop card table rolled nothing; card kept"),
        }
    }
}

/// The log's one line of what `result` paid `player`. The mode ([`LobbyMode::number`]) and the
/// player's time are in it so that what a mode pays an hour can be counted from the log alone; the
/// roster place, as the match server's own lines of the match's end name a player by it.
fn reward_line(result: &MatchResult, player: &PlayerResult, reward: &Reward) -> String {
    let bonus = match reward.story_bonus {
        0 => String::new(),
        silver => format!(", story bonus {silver}"),
    };
    format!(
        "Match {:#x}: {} ({:?}) gets {} experience, {} money, {} reputation with faction {}, quests \
         {} money{bonus}, drop {:?} (score {}, {} kills, {} s in the match; roster place {}, mode {}, paid as {:?})",
        result.match_id,
        player.name,
        reward.standing,
        reward.experience,
        reward.money,
        reward.reputation,
        reward.reputation_faction,
        reward.quest_money,
        reward.drop,
        reward.score,
        player.kills,
        player.time_in_match_ms / 1000,
        player.place,
        LobbyMode::of(result.mode, result.twist).number(),
        result.paid_as,
    )
}

/// The id a screen's row names a player by.
fn player_id(player: &PlayerResult) -> u32 {
    u32::from(player.place) + 1
}

/// Adds experience and pays the levels it reaches: `(levels, silver)`,
/// by [`pay::level_reward`].
pub(super) fn pay_levels(account: &mut Account, experience: u32) -> (Vec<u8>, u32) {
    let levels = account.add_experience(experience);
    let silver = levels.iter().fold(0_u32, |sum, &level| {
        sum.saturating_add(pay::level_reward(level))
    });
    account.generic_money = account.generic_money.saturating_add(silver);
    (levels, silver)
}

/// A player's counters by event and kit; none without statistics.
fn counters(player: &PlayerResult) -> [[u16; KITS]; EVENTS] {
    player
        .statistics
        .as_ref()
        .map_or([[0; KITS]; EVENTS], |statistics| statistics.events)
}

fn total(events: &[[u16; KITS]; EVENTS], event: usize) -> u32 {
    events[event].iter().map(|&count| u32::from(count)).sum()
}

/// Mode-independent gameplay participation count for PvB finish bonuses & drops:
/// `kills + assists + 2 * batteries`.
fn pvb_actions(events: &[[u16; KITS]; EVENTS]) -> u32 {
    total(events, event::KILL)
        .saturating_add(total(events, event::ASSIST))
        .saturating_add(total(events, event::PUT_VICTORY_ITEM_IN_CONTAINER).saturating_mul(2))
}

fn clamp_u16(value: u32) -> u16 {
    value.min(u32::from(u16::MAX)) as u16
}

/// What a match's result says, as its settlement reads it: whether its
/// numbers can be used, and who won.
#[derive(Clone, Copy, Debug)]
pub struct Judged<'a> {
    result: &'a MatchResult,
    /// Play began and a snapshot was trusted.
    trusted: bool,
    /// Who won, when trusted.
    winners: Winners,
}

impl<'a> Judged<'a> {
    pub fn of(result: &'a MatchResult) -> Self {
        let trusted = result.played_ms.is_some() && result.trusted_by > 0;
        Self {
            result,
            trusted,
            winners: match result.mode {
                GameMode::FreeForAll => Winners::MostKills(
                    trusted
                        .then(|| ffa_top_kills(result.players.iter().map(|player| player.kills)))
                        .flatten(),
                ),
                GameMode::CatchTheBattery => Winners::LongestHeld(
                    trusted
                        .then(|| {
                            catch_battery::top_held(
                                result.players.iter().map(|player| player.held.unwrap_or(HeldMs::ZERO)),
                            )
                        })
                        .flatten(),
                ),
                GameMode::ArmsRace => Winners::Ladder(
                    trusted
                        .then(|| {
                            arms_race::top_climb(
                                result.players.iter().map(|player| player.climb.unwrap_or(Climb::Climbing { progress: 0 })),
                            )
                        })
                        .flatten(),
                ),
                GameMode::Batteries
                | GameMode::TimedBatteries
                | GameMode::TeamDeathmatch
                | GameMode::Research
                | GameMode::FreezeTag
                | GameMode::Blackout
                | GameMode::FactionWars
                | GameMode::ArtefactHunt
                | GameMode::Mission => {
                    Winners::Team(result.winner.filter(|&winner| trusted && winner <= DRAW))
                }
            },
        }
    }

    pub fn standing(&self, player: &PlayerResult) -> Standing {
        if self.result.played_ms.is_none() {
            Standing::NotPlayed
        } else if !player.entered {
            Standing::Absent
        } else if player.present_at_end {
            Standing::Finished
        } else {
            Standing::Left
        }
    }

    fn won(&self, player: &PlayerResult) -> bool {
        matches!(self.standing(player), Standing::Finished | Standing::Left)
            && match self.winners {
                Winners::Team(winner) => player.team < 2 && winner == Some(player.team),
                Winners::MostKills(top) => top == Some(player.kills),
                Winners::LongestHeld(top) => top.is_some() && top == player.held,
                Winners::Ladder(top) => top.is_some_and(|top| player.climb.is_some_and(|climb| climb.key() == top.key())),
            }
    }

    /// A player's counters, if the result's numbers can be used.
    fn events(&self, player: &PlayerResult) -> [[u16; KITS]; EVENTS] {
        if self.trusted {
            counters(player)
        } else {
            [[0; KITS]; EVENTS]
        }
    }

    /// The kits a player used, as the history keeps them
    /// ([`history::KitLine`]): of its `kits` (at most [`KITS`]), every kit
    /// with a counter above 0 in the trusted snapshot (as
    /// [`Results::wear`] counts a kit worn); with none (no trusted
    /// snapshot, or nothing done), `fallback`, the kit it plays, if known.
    /// Each with its own kills, headshots, shots and hits, and what
    /// `items` says it held by slot.
    pub fn kit_lines(
        &self,
        player: &PlayerResult,
        kits: usize,
        fallback: Option<usize>,
        items: impl Fn(usize) -> Vec<history::KitItem>,
    ) -> Vec<history::KitLine> {
        let events = self.events(player);
        let kits = kits.min(KITS);
        let mut used: Vec<usize> = (0..kits)
            .filter(|&kit| events.iter().any(|counts| counts[kit] > 0))
            .collect();
        if used.is_empty() {
            used.extend(fallback.filter(|&kit| kit < kits));
        }
        used.into_iter()
            .map(|index| history::KitLine {
                kit: index as u8,
                counts: history::KitCounts {
                    kills: u64::from(events[event::KILL][index]),
                    headshots: u64::from(events[event::HEADSHOT_KILL][index]),
                    shots: u64::from(events[event::BULLET_FIRE][index]),
                    hits: u64::from(events[event::BULLET_HIT][index]),
                },
                items: items(index),
            })
            .collect()
    }

    /// What a player did with each weapon, as its games counted it, if the
    /// result's numbers can be used. A form of a part set counts as its gun
    /// (`Dictionary::base_of`): two of one gun, as a picked-up other form,
    /// add up (the longest kill: the longer).
    fn weapons(&self, player: &PlayerResult) -> BTreeMap<u16, history::WeaponCounts> {
        if !self.trusted {
            return BTreeMap::new();
        }
        let dictionary = Dictionary::shared();
        let mut weapons: BTreeMap<u16, history::WeaponCounts> = BTreeMap::new();
        for (dict_id, counts) in player
            .weapons
            .iter()
            .map(|weapon| {
                let counts = history::WeaponCounts {
                    kills: u64::from(weapon.kills),
                    headshots: u64::from(weapon.headshots),
                    wall_kills: u64::from(weapon.wall_kills),
                    ricochet_kills: u64::from(weapon.ricochet_kills),
                    deaths: u64::from(weapon.deaths),
                    shots: u64::from(weapon.shots),
                    hits: u64::from(weapon.hits),
                    damage: u64::from(weapon.damage),
                    kill_distance_dm: u64::from(weapon.kill_distance_dm),
                    longest_kill_dm: u64::from(weapon.longest_kill_dm),
                    held_ms: u64::from(weapon.held_ms),
                };
                (dictionary.base_of(weapon.dict_id), counts)
            })
        {
            let kept = weapons.entry(dict_id).or_default();
            *kept = kept.and(counts);
        }
        weapons
    }
}

/// Who the history may name, and their clans: the accounts srp holds.
pub trait HistoryPeople {
    /// Whether the account is one srp has.
    fn known(&self, account_id: u32) -> bool;
    /// The registered clan the account is of.
    fn clan_of(&self, account_id: u32) -> Option<u32>;
}

impl HistoryPeople for GameAccounts {
    fn known(&self, account_id: u32) -> bool {
        self.get(account_id).is_some()
    }

    fn clan_of(&self, account_id: u32) -> Option<u32> {
        self.clans()
            .clan_of(account_id)
            .filter(|clan| clan.registered)
            .map(|clan| clan.id)
    }
}

/// The match as the history keeps it ([`history`]): every account that was
/// in it, each with its line, what its settlement said of it (`paid`: its
/// experience, when known) and the kits it used
/// (`kits`, [`Judged::kit_lines`]); no bot (`bots`), and nobody `people`
/// does not know. All by roster place. `None` when no account was in it.
/// srp's settlement ([`Results::settle`]) and the matches made again from
/// their recordings (`srp-history-backfill`) both write through it, so a
/// line is worked out the same way.
pub fn history_record(
    judged: &Judged,
    bots: &[bool],
    paid: &[history::Paid],
    kits: Vec<Vec<history::KitLine>>,
    people: &dyn HistoryPeople,
    ended_at: u64,
    source: history::Source,
) -> Option<MatchRecord> {
    let result = judged.result;
    let research = result.mode == GameMode::Research;
    // Catch the Battery counts its held-time marks in event 20 (`static_info::CATCH_BATTERY_WEIGHTS`):
    // no battery is delivered.
    let delivers = !matches!(result.mode, GameMode::Research | GameMode::CatchTheBattery | GameMode::ArmsRace);
    let decided = judged.winners.decided();
    let mut players: Vec<history::PlayerRecord> = Vec::new();
    // By line: its held time (Catch the Battery's), when the numbers can be used.
    let mut held: Vec<HeldMs> = Vec::new();
    // And how far it climbed (Arms Race's), when the numbers can be used.
    let mut climbs: Vec<u8> = Vec::new();
    for (((player, &bot), paid), kits) in result.players.iter().zip(bots).zip(paid).zip(kits) {
        let presence = match judged.standing(player) {
            Standing::Finished => history::Presence::Finished,
            Standing::Left => history::Presence::Left,
            Standing::Absent | Standing::NotPlayed => continue,
        };
        if bot || player.account_id == 0 || !people.known(player.account_id) {
            continue;
        }
        // One who left lost whatever its team did.
        let outcome = if presence == history::Presence::Finished && judged.won(player) {
            history::Outcome::Won
        } else if decided {
            history::Outcome::Lost
        } else {
            history::Outcome::Neither
        };
        let events = judged.events(player);
        let count = |event| u64::from(total(&events, event));
        held.push(if judged.trusted { player.held.unwrap_or(HeldMs::ZERO) } else { HeldMs::ZERO });
        climbs.push(if judged.trusted { player.climb.map_or(0, Climb::key) } else { 0 });
        players.push(history::PlayerRecord {
            account_id: player.account_id,
            clan_id: people.clan_of(player.account_id),
            line: history::PlayerLine {
                team: player.team,
                place: 0,
                seat: player.place,
                presence,
                outcome,
                score: u64::from(player.score),
                kills: u64::from(player.kills),
                deaths: u64::from(player.deaths),
                counters: history::Counters {
                    assists: count(event::ASSIST),
                    headshots: count(event::HEADSHOT_KILL),
                    grenade_kills: count(event::GRENADE_KILL),
                    melee_kills: count(event::MELEE_KILL),
                    // Research counts its captures where a battery
                    // mode counts a delivery's share (`event`).
                    batteries: if delivers {
                        count(event::PUT_VICTORY_ITEM_IN_CONTAINER)
                    } else {
                        0
                    },
                    capture_hundredths: if research {
                        count(event::RESEARCH_CAPTURE)
                    } else {
                        0
                    },
                    // Every artefact taken from an anomaly, the
                    // results' explorer count; not patch 80's
                    // empty-slot bonus (event 16).
                    artefacts: count(event::ARTEFACT),
                    shots: count(event::BULLET_FIRE),
                    hits: count(event::BULLET_HIT),
                },
                played_ms: player.time_in_match_ms,
                experience: paid.experience,
            },
            kits,
            weapons: judged.weapons(player),
            whole: whole(player, result.played_ms),
            against_humans: player.against_humans,
        });
    }
    if players.is_empty() {
        return None;
    }
    // The place in its team by score, or among everyone of a mode of each
    // for himself by held time (Catch the Battery's; none in a free-for-all),
    // kills, then score; a tie goes to the roster's order.
    let free_for_all = judged.winners.solo();
    let rank = |index: usize| {
        let line = &players[index].line;
        if free_for_all {
            (climbs[index], held[index], line.kills, line.score)
        } else {
            (0, HeldMs::ZERO, line.score, 0)
        }
    };
    let places: Vec<u8> = players
        .iter()
        .enumerate()
        .map(|(index, me)| {
            let ahead = players.iter().enumerate().filter(|&(other, them)| {
                (free_for_all || them.line.team == me.line.team)
                    && (rank(other) > rank(index) || (rank(other) == rank(index) && other < index))
            });
            u8::try_from(ahead.count() + 1).unwrap_or(u8::MAX)
        })
        .collect();
    for (player, place) in players.iter_mut().zip(places) {
        player.line.place = place;
    }
    let kind = match result.paid_as {
        PaidAs::PrivateRoom => MatchKind::Private,
        PaidAs::WithBots => MatchKind::VsBots,
        PaidAs::Mission => MatchKind::Mission,
        PaidAs::Normal => MatchKind::Public(history::Eligibility::of(
            bots.contains(&true),
            players.len(),
            result.played_ms,
            judged.trusted,
        ))
    };
    Some(MatchRecord {
        replay_id: result.replay_id.clone(),
        kind,
        info: history::MatchInfo {
            ended_at,
            duration_ms: result.duration_ms,
            map_id: result.map_id,
            mode: LobbyMode::of(result.mode, result.twist),
            match_level: result.match_level,
            winner: match judged.winners {
                Winners::Team(team) => history::Winner::of(team, DRAW),
                Winners::MostKills(_) | Winners::LongestHeld(_) | Winners::Ladder(_) => history::Winner::Solo,
            },
            team_points: result.team_points,
        },
        play: play_of(result.end, result.played_ms, &result.players),
        players,
        source,
    })
}

/// A match's [`history::Play`] from its result's end, play time and
/// players: none if play never began, nor of a match that was never reached
/// or made. Its conditions are none known: srp's settlement sets them
/// (`Shared::history_record`). The same for a match made again from its
/// recording (`srp-history-backfill plays`).
pub fn play_of(
    end: MatchEnd,
    played_ms: Option<u32>,
    players: &[PlayerResult],
) -> Option<history::Play> {
    let end = match end {
        MatchEnd::ModeRule => history::End::ModeRule,
        MatchEnd::TimeLimit => history::End::TimeLimit,
        MatchEnd::Deserted => history::End::Deserted,
        MatchEnd::NoShow | MatchEnd::NotMade => return None,
    };
    let mut places = [0_usize; 2];
    for player in players {
        if let Some(team) = places.get_mut(usize::from(player.team)) {
            *team += 1;
        }
    }
    Some(history::Play {
        played_ms: played_ms?,
        end,
        team_size: u8::try_from(places[0].max(places[1])).unwrap_or(u8::MAX),
        conditions: history::Conditions::default(),
    })
}

/// Whether a player of a match `played_ms` long was in it from play's start
/// to its end, never away ([`history::PlayerRecord::whole`]): its time in the
/// match is over all its stays, on the match's clock, so as long as play or
/// longer only for a player in it before play began and never away since.
pub fn whole(player: &PlayerResult, played_ms: Option<u32>) -> bool {
    !player.left
        && player.present_at_end
        && played_ms.is_some_and(|played| player.time_in_match_ms >= played)
}

/// The server's patch revision, `SRP_MIN_PATCH_REVISION` (the release sets
/// it to its own at the swap); `None` unset or 0: a server of no release.
/// Read once.
fn server_revision() -> Option<std::num::NonZeroU8> {
    static REVISION: std::sync::OnceLock<Option<std::num::NonZeroU8>> = std::sync::OnceLock::new();
    *REVISION.get_or_init(|| {
        std::env::var("SRP_MIN_PATCH_REVISION")
            .ok()
            .and_then(|value| value.trim().parse().ok())
    })
}

/// What a finished player's own doing opens to it ([`Shared::earned`]), by the kind of its match.
#[derive(Clone, Copy)]
struct Earned {
    /// The floor's top-up and a drop.
    floor_and_drop: bool,
    /// [`pay::FINISH_SILVER`].
    finish_silver: bool,
}

/// What every player of a match is settled with.
struct Shared<'a> {
    result: &'a MatchResult,
    terms: &'a Terms,
    /// Whether the numbers of the result can be used: play began and a
    /// snapshot was trusted.
    trusted: bool,
    /// Who won, when trusted.
    winners: Winners,
    /// Whether the match is of a mode with batteries (2 and 3): the
    /// battery quests, the drop chance a battery and a robbed base count in
    /// it only.
    batteries: bool,
    /// Which teams took a battery from the other's base.
    stole: [bool; 2],
    /// The weights its score was counted with: the terms', with Research's
    /// own in mode 5 ([`static_info::weights_of`]).
    weights: [f32; EVENTS],
    /// The common multipliers for money, experience and reputation.
    multipliers: (f64, f64, f64),
    /// A test bot was in the match, or it is not a normal one
    /// ([`MatchResult::paid_as`]): nobody's balance rating moves.
    unrated: bool,
    /// The silver of the rows a player who takes the floor is paid at
    /// least ([`Shared::money_floor`]); 0 for none.
    money_floor: u32,
    /// How long each account was in the match ([`MatchResult::stays`]).
    stays: HashMap<u32, u32>,
}

impl<'a> Shared<'a> {
    fn of(result: &'a MatchResult, terms: &'a Terms) -> Self {
        let Judged {
            trusted, winners, ..
        } = Judged::of(result);
        let batteries = result.mode.rules().has_batteries();
        let mut stole = [false; 2];
        if trusted && batteries {
            for player in &result.players {
                if player.team < 2 && total(&counters(player), event::STEAL_VICTORY_ITEM) > 0 {
                    stole[usize::from(player.team)] = true;
                }
            }
        }
        let row = terms.multipliers;
        let multipliers = (
            pay::multiplier(row.money_k),
            pay::multiplier(row.experience_k),
            pay::multiplier(row.reputation_k),
        );
        Self {
            result,
            terms,
            trusted,
            winners,
            batteries,
            stole,
            weights: static_info::weights_of(result.mode.rules(), terms.score_weights),
            multipliers,
            unrated: false,
            money_floor: 0,
            stays: result.stays(),
        }
    }

    fn money_k(&self) -> f64 {
        self.multipliers.0 * f64::from(self.terms.money_rate) / 100.0
    }

    /// The silver of a player's rows, before every bonus.
    fn rows_money(&self, player: &PlayerResult, main: usize) -> u32 {
        let k = self.money_k();
        self.lines(player, main)
            .iter()
            .flatten()
            .filter(|(amount, _)| *amount > 0.0)
            .map(|(_, base)| pay::cell(base.money, k).min(f64::from(u32::MAX)) as u32)
            .fold(0, u32::saturating_add)
    }

    /// The floor of the match's lowest: [`pay::FLOOR_OF_MEDIAN`] of the
    /// rows' silver of its median player, of those who stayed to the end
    /// (bots not counted; the lower of two middle ones).
    fn money_floor(&self, bots: &[bool]) -> u32 {
        let has_floor = match self.result.paid_as {
            PaidAs::Normal | PaidAs::WithBots => true,
            PaidAs::PrivateRoom => false,
            PaidAs::Mission => true,
        };
        if !has_floor || !self.trusted {
            return 0;
        }
        let mut paid: Vec<u32> = self
            .result
            .players
            .iter()
            .zip(bots)
            .filter(|(player, bot)| !**bot && self.standing(player) == Standing::Finished)
            .map(|(player, _)| self.rows_money(player, 0))
            .collect();
        if paid.is_empty() {
            return 0;
        }
        paid.sort_unstable();
        (f64::from(paid[(paid.len() - 1) / 2]) * pay::FLOOR_OF_MEDIAN) as u32
    }

    /// What the result says, as every player is settled by it.
    fn judged(&self) -> Judged<'a> {
        Judged {
            result: self.result,
            trusted: self.trusted,
            winners: self.winners,
        }
    }

    /// Whether a match against the server's bots pays the player nothing:
    /// it did not come to its own end ([`MatchEnd::is_own_end`]), or the
    /// player was not in it at that end (the owner's of 2026-10-23: a
    /// match left, lost or stood still in is no way to be paid).
    fn forfeits(&self, player: &PlayerResult) -> bool {
        match self.result.paid_as {
            PaidAs::WithBots => !(self.result.end.is_own_end() && self.standing(player) == Standing::Finished),
            PaidAs::Normal | PaidAs::PrivateRoom => false,
            // As a match against the bots: a mission left, deserted or stood still in pays nothing.
            PaidAs::Mission => !(self.result.end.is_own_end() && self.standing(player) == Standing::Finished),
        }
    }

    /// Whether the match counts for the player's quests and its daily bonus.
    /// A match against bots only for a player it pays ([`Self::forfeits`]) that
    /// was in it for [`COUNTED_STAY_MS`], or for all of a shorter one's play.
    fn counts(&self, player: &PlayerResult) -> bool {
        self.terms.counts == Counts::QuestsAndDailyBonus
            && match self.result.paid_as {
                PaidAs::Normal => true,
                PaidAs::PrivateRoom => false,
                PaidAs::WithBots | PaidAs::Mission => {
                    let asked = self.result.played_ms.map_or(0, |played| played.min(COUNTED_STAY_MS));
                    let stay = self.stays.get(&player.account_id).copied().unwrap_or(0);
                    !self.forfeits(player) && stay >= asked
                }
            }
    }

    /// Whether the floor's top-up (`pay::FLOOR_OF_MEDIAN`) is for a player
    /// who stayed to the end with `score`: from [`pay::FLOOR_MIN_SCORE`], but
    /// a won mission asks no score.
    fn gives_floor(&self, score: u32, won: bool) -> bool {
        let scored = score >= pay::FLOOR_MIN_SCORE;
        match self.result.paid_as {
            PaidAs::Normal | PaidAs::WithBots => scored,
            PaidAs::PrivateRoom => false,
            PaidAs::Mission => won || scored,
        }
    }

    /// Whether a player who stayed to the end of the match with `score`
    /// ([`Reward::score`], the results screen's) finds its drop: always, but
    /// against the server's bots only with a score above 0 (the owner's of
    /// 2026-12-03: "if you end up with score 0, you don't get any loot"), and
    /// so in a lost mission, a won one asking no score, where a mission gives
    /// the gift at all ([`Terms::mission_gift`]).
    fn gives_drop(&self, score: u32, won: bool) -> bool {
        match self.result.paid_as {
            PaidAs::Normal => true,
            PaidAs::WithBots => score > 0,
            PaidAs::PrivateRoom => false,
            PaidAs::Mission => match self.terms.mission_gift {
                pay::Gift::None => false,
                pay::Gift::AsAgainstBots => won || score > 0,
            },
        }
    }

    /// What the player's own doing opens to it, at the end of a match it stayed to.
    fn earned(&self, player: &PlayerResult, reward: &Reward) -> Earned {
        let did = |asked: u32| pvb_actions(&self.events(player)) >= self.share_of(player, asked);
        // Against the server's bots: not idle.
        let active = reward.score > 0 && did(self.terms.pvb_min_actions);
        match self.result.paid_as {
            PaidAs::Normal | PaidAs::PrivateRoom => Earned { floor_and_drop: true, finish_silver: true },
            PaidAs::WithBots => Earned { floor_and_drop: active, finish_silver: active },
            PaidAs::Mission if reward.won => {
                let enough = did(self.terms.mission_won_min_actions);
                Earned { floor_and_drop: enough, finish_silver: enough }
            }
            PaidAs::Mission => {
                let after = self.terms.mission_lost_finish_after_ms;
                let long = self.result.played_ms.is_some_and(|played| played >= after);
                Earned { floor_and_drop: active, finish_silver: active && long }
            }
        }
    }

    /// The actions ([`pvb_actions`]) `player` is asked for of the `floor` that
    /// one in the whole of play is (`SRP_PVB_MIN_ACTIONS` of a match against
    /// bots): the share of it it was in, rounded up, for one that came in late
    /// (the BOT room seats players in a running round: the owner's match of
    /// 2026-12-14, in for its last 139 s of 900, 3 kills against a floor of 12,
    /// and no drop).
    fn share_of(&self, player: &PlayerResult, floor: u32) -> u32 {
        match self.result.played_ms {
            Some(played) if player.time_in_match_ms < played => (u64::from(floor)
                * u64::from(player.time_in_match_ms))
            .div_ceil(u64::from(played)) as u32,
            _ => floor,
        }
    }

    fn standing(&self, player: &PlayerResult) -> Standing {
        self.judged().standing(player)
    }

    fn won(&self, player: &PlayerResult) -> bool {
        self.judged().won(player)
    }

    /// The kits `account` used in the match, as the history keeps them
    /// ([`history::KitLine`]): every kit with a counter above 0 in the
    /// trusted snapshot; with none
    /// (no trusted snapshot, or nothing done), the kit the account plays,
    /// the one the match took. Each with its own kills, headshots, shots and
    /// hits, and its weapons and armour by slot.
    fn kits_used(&self, account: &Account, player: &PlayerResult) -> Vec<history::KitLine> {
        self.judged().kit_lines(
            player,
            account.kits.len(),
            account.kit_index(account.active_kit),
            |index| self.kit_items(account, index),
        )
    }

    /// What the history keeps of `account`'s kit `index`
    /// ([`history::GearSlot`]): its items by slot. None in a twist's match:
    /// its kits were not the account's own.
    fn kit_items(&self, account: &Account, index: usize) -> Vec<history::KitItem> {
        if self.result.mode == GameMode::FactionWars || self.result.twist.is_some() {
            return Vec::new();
        }
        account.kits[index]
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, held)| {
                Some(history::KitItem {
                    slot: history::GearSlot::of(slot)?,
                    dict_id: Dictionary::shared().base_of(account.item(held.as_ref()?.item_id)?.dict_id),
                })
            })
            .collect()
    }

    /// The match as the history keeps it ([`history_record`]), each line
    /// with its experience (`reports`).
    fn history_record(
        &self,
        bots: &[bool],
        reports: &[PlayerReport],
        kits: Vec<Vec<history::KitLine>>,
        accounts: &GameAccounts,
        gear_level: Option<u8>,
    ) -> Option<MatchRecord> {
        let paid: Vec<history::Paid> = reports
            .iter()
            .map(|report| history::Paid {
                experience: Some(report.reward.played_experience()),
            })
            .collect();
        let mut record = history_record(
            &self.judged(),
            bots,
            &paid,
            kits,
            accounts,
            self.terms.now,
            history::Source::Live,
        )?;
        if let Some(play) = &mut record.play {
            play.conditions = history::Conditions {
                revision: server_revision(),
                gear_level,
            };
        }
        Some(record)
    }

    /// A player's counters, if the result's numbers can be used.
    fn events(&self, player: &PlayerResult) -> [[u16; KITS]; EVENTS] {
        self.judged().events(player)
    }

    /// The score with what the client adds at the end of a match.
    fn score(&self, player: &PlayerResult) -> u32 {
        let weights = &self.weights;
        let bonus = |given: bool, event: usize| {
            if given {
                f64::from(weights[event]).round().max(0.0) as u32
            } else {
                0
            }
        };
        let base = if self.trusted { player.score } else { 0 };
        let score = base
            .saturating_add(bonus(
                self.standing(player) == Standing::Finished,
                event::PARTICIPATING,
            ))
            .saturating_add(bonus(self.won(player), event::WON));
        (f64::from(score) * self.points_factor()).min(f64::from(u32::MAX)) as u32
    }

    /// What a point is worth: twice in a Blackout match.
    fn points_factor(&self) -> f64 {
        if matches!(self.result.mode, GameMode::Blackout | GameMode::FactionWars) {
            BLACKOUT_FACTOR
        } else {
            1.0
        }
    }

    /// How the match moves each balance rating ([`balance::changes`]), by
    /// roster place; `None` for a player it does not move. The players
    /// are the ranking's: those who were in the match, one who left with
    /// its team's result and nothing more. A match with a test bot, one not
    /// normal (a room with a PIN's, one against bots), one with no known
    /// winner, or one left by a whole side ([`MatchEnd::Deserted`]: its
    /// winner is who stayed) moves none. Nor
    /// does a match of few players ([`Terms::rated_players`], by default
    /// one against one and two against one): it is not one more match of anybody's either, so
    /// it adds nothing to how far a rating is trusted.
    ///
    /// Each counts for the share of the match it was in
    /// ([`balance::changes_by_share`]): its time in the match against the
    /// longest anybody's was. One who came late or left early is that part
    /// of a player to its side, and is moved by that part.
    fn balance_changes(&self, accounts: &GameAccounts) -> Vec<Option<i32>> {
        let mut changes = vec![None; self.result.players.len()];
        let Some(winner) = self.winners.team() else {
            return changes;
        };
        if self.unrated || self.result.end == MatchEnd::Deserted {
            return changes;
        }
        let rated: Vec<(usize, u8, balance::Balance, u32)> = self
            .result
            .players
            .iter()
            .enumerate()
            .filter(|(_, player)| {
                player.team < 2
                    && matches!(self.standing(player), Standing::Finished | Standing::Left)
            })
            .filter_map(|(index, player)| {
                let account = accounts.get(player.account_id)?;
                let held = account.locked().balance;
                Some((index, player.team, held, player.time_in_match_ms))
            })
            .collect();
        // The whole match is the longest stay: a result that names no
        // times (0 for all) counts everybody in full.
        let longest = rated.iter().map(|rated| rated.3).max().unwrap_or(0);
        let list: Vec<(u8, balance::Balance, f64)> = rated
            .iter()
            .map(|&(_, team, held, time)| {
                let share = if longest == 0 {
                    1.0
                } else {
                    f64::from(time) / f64::from(longest)
                };
                (team, held, share)
            })
            .collect();
        // One side only: no match to learn from, and none counted.
        if !(0..2).all(|team| list.iter().any(|player| player.0 == team)) {
            return changes;
        }
        let players = balance::players_in(&list);
        if players < self.terms.rated_players {
            log::info!(
                "Match {:#x} moves no balance rating: {players} players were in it for half of \
                 it or more, and it takes {}",
                self.result.match_id,
                self.terms.rated_players
            );
            return changes;
        }
        for (&(index, ..), change) in rated.iter().zip(balance::changes_by_share(&list, winner)) {
            changes[index] = Some(change);
        }
        changes
    }

    /// A full result with the score's lines named and nothing in them.
    fn empty_full(&self, player_id: u32) -> FullResult {
        let mut full = FullResult::empty(player_id);
        for (component, (key, shown)) in full.components.iter_mut().zip(SCORE_LINES) {
            component.name_key = key.to_owned();
            component.show_amount = shown;
        }
        full
    }

    /// The score's lines for a player: for each line and kit, how many
    /// paying events and what they pay before the rates and the match
    /// level ([`pay`]).
    fn lines(&self, player: &PlayerResult, main: usize) -> [[(f64, Pay); KITS]; 3] {
        let events = if self.trusted {
            player
                .pay_statistics
                .as_ref()
                .map_or_else(|| counters(player), |s| s.events)
        } else {
            [[0; KITS]; EVENTS]
        };
        let weights = &self.weights;
        let factor = self.points_factor();
        let mut lines = [[(0.0, Pay::NONE); KITS]; 3];
        for (event, counts) in events.iter().enumerate() {
            // Freeze Tag's thaw is in the kills' line and pays as a kill.
            let thaw = self.result.mode == GameMode::FreezeTag && event == event::THAW;
            let line = if thaw {
                EVENT_LINES[event::KILL]
            } else {
                EVENT_LINES[event]
            };
            // What one of the event pays. A kill and a help pay by the
            // event; an event of the activity line by its score, with the
            // weight the scoreboard counted it with. An event that scores
            // nothing is no part of a line's amount (a team kill is in the
            // kills' line and is no enemy killed); the two end-of-match
            // events are the fixed part, added below.
            let each = match event {
                event::KILL => self.terms.kill,
                _ if thaw => self.terms.kill,
                event::ASSIST | event::TEAMMATE_CURE | event::TEAMMATE_RESCUE => pay::HELP,
                event::PARTICIPATING | event::WON => continue,
                _ if line == ACTIVITY_LINE && weights[event] > 0.0 => {
                    pay::ACTIVITY_PER_SCORE.times(f64::from(weights[event]))
                }
                _ => continue,
            };
            let unit = if HUNDREDTHS.contains(&event) {
                0.01
            } else {
                1.0
            };
            for (kit, &count) in counts.iter().enumerate() {
                let cell = &mut lines[line][kit];
                let units = f64::from(count) * unit;
                cell.0 += units;
                cell.1 = cell.1.plus(each.times(units * factor));
            }
        }
        // The fixed part: for one who stayed to the end, in full when its
        // team won (`pay`'s block has what is known of it).
        if self.standing(player) == Standing::Finished {
            let cell = &mut lines[ACTIVITY_LINE][main];
            let won = self.won(player);
            cell.0 += if won { 2.0 } else { 1.0 };
            let share = if won { 1.0 } else { pay::ACTIVITY_NOT_WON };
            cell.1 = cell.1.plus(pay::ACTIVITY_WON.times(share * factor));
        }
        lines
    }

    /// What the match's quests ask of a player.
    fn quest_stats(&self, player: &PlayerResult) -> QuestStats {
        let events = self.events(player);
        let count = |event: usize| clamp_u16(total(&events, event));
        let batteries = self.batteries;
        let (kills, deaths, streak) = if self.trusted {
            (player.kills, player.deaths, player.longest_killstreak)
        } else {
            (0, 0, 0)
        };
        QuestStats {
            won: self.won(player),
            kills,
            deaths,
            headshots: count(event::HEADSHOT_KILL),
            max_killstreak: streak,
            grenade_kills: count(GRENADE_KILL),
            melee_kills: count(event::MELEE_KILL),
            trapped: count(ENTRAP_ENEMY),
            shots: total(&events, event::BULLET_FIRE),
            hits: total(&events, event::BULLET_HIT),
            artefacts: count(event::ARTEFACT),
            // The game's own count for "Find and bring batteries", not
            // every battery put into the container (`quests::MatchStats`).
            delivered: count(event::SOLO_DELIVERY),
            // The game's own count for "Steal a battery", by ones; not
            // the shared credit for a stolen battery (event 17).
            stolen: count(event::STOLEN_AND_DELIVERED),
            team_batteries: if batteries && self.trusted && player.team < 2 {
                self.result.team_points[usize::from(player.team)]
            } else {
                0
            },
            base_robbed: batteries && player.team < 2 && self.stole[usize::from(1 - player.team)],
            battery_mode: batteries,
        }
    }

    /// Give one player what the match earned. `game` which game of its play period
    /// this is (0: no drop is rolled); `bot` whether the account is a test
    /// bot (no daily bonus). A room with a PIN's match
    /// ([`MatchResult::paid_as`]) gives and takes nothing: only the
    /// screen's numbers are filled. A match against bots that did not come
    /// to its own end with the player in it ([`Reward::forfeited`]) gives
    /// nothing, counts for no quest and no daily bonus, and takes what it used.
    fn settle_player(
        &self,
        account: &mut Account,
        player: &PlayerResult,
        game: u32,
        bot: bool,
        equipment_level: EquipmentLevel,
        rng: &mut Rng,
    ) -> (Reward, FullResult, Vec<Notice>) {
        let now = self.terms.now;
        let standing = self.standing(player);
        let mut full = self.empty_full(player_id(player));
        let mut reward = Reward {
            equipment_level: (standing == Standing::Finished).then_some(equipment_level),
            standing,
            won: self.won(player),
            score: self.score(player),
            reputation_faction: account.quest_faction,
            forfeited: self.forfeits(player),
            ..Reward::default()
        };
        full.faction = account.quest_faction;
        let mut notices = Vec::new();
        if !matches!(standing, Standing::Finished | Standing::Left) {
            return (reward, full, notices);
        }

        // The kit the bonuses and the play time are shown with: the one
        // the account plays (the result does not say how long each was
        // used).
        let main = account
            .kit_index(account.active_kit)
            .unwrap_or(0)
            .min(KITS - 1);
        full.play_seconds[main] = clamp_u16(player.time_in_match_ms / 1000);
        // A room with a PIN's match pays nothing and takes nothing: no
        // experience, silver, reputation, quest, daily bonus or drop, and
        // no supplies used or autobuy after it (the
        // owner's of 2026-10-20). Its screen shows the match with nothing
        // paid.
        match self.result.paid_as {
            PaidAs::PrivateRoom => return (reward, full, notices),
            PaidAs::Normal | PaidAs::WithBots | PaidAs::Mission => {}
        }

        // What the match used of the account's stacks (`autobuy`), counted
        // before its pay or drop adds to one.
        if super::premium::settings().ammo_use {
            let events = self.events(player);
            let respawns = total(&events, event::DEATH)
                .saturating_add(u32::from(player.kit_changes))
                .saturating_add(u32::from(player.round_starts));
            reward.supplies_used = if self.result.supplied() {
                Vec::new()
            } else {
                super::autobuy::used(account, player.supplies.as_ref(), respawns, self.result.twist)
            };
        }
        // Every kind that pays uses the same rates. A forfeited match pays nothing.
        let forfeited = reward.forfeited;
        let counts = self.counts(player);
        let earned = self.earned(player, &reward);
        let rate = if forfeited { 0.0 } else { f64::from(self.terms.experience_rate) };
        let reputation_share = if forfeited {
            0.0
        } else {
            f64::from(self.terms.reputation_rate) / 100.0
        };
        let cell_money_k = if forfeited { 0.0 } else { self.money_k() };
        let (money_k, experience_k, reputation_k) = self.multipliers;
        let faction = account.quest_faction;
        let lines = self.lines(player, main);
        // The floor of the match's lowest (`pay::FLOOR_OF_MEDIAN`): what
        // its rows lack of it goes into the main kit's activity cell, so
        // the items' bonus counts it too.
        let top_up = if standing == Standing::Finished
            && !bot
            && !forfeited
            && earned.floor_and_drop
            && self.gives_floor(reward.score, reward.won)
        {
            self.money_floor
                .saturating_sub(self.rows_money(player, main))
        } else {
            0
        };
        // Completion silver is flat. Keep the existing participation rules.
        let finish_silver = if standing == Standing::Finished && !bot && !forfeited && earned.finish_silver {
            self.terms.finish_silver
        } else {
            0
        };
        let (mut money, mut experience, mut reputation) = (0_u32, 0_u32, 0_u32);
        // The daily bonus: the account is seen today, and a victory it
        // stayed for may be one of the day's first three.
        if standing == Standing::Finished && !bot && counts {
            super::bonus::visit(account, now);
            if reward.won {
                reward.daily_bonus = super::bonus::count_win(account);
            }
        }
        let mut daily_pay = (0_u32, 0_u32);
        for kit in 0..KITS {
            let mut column = (0_u32, 0_u32, 0_u32);
            for (line, component) in full.components.iter_mut().enumerate() {
                let (amount, base) = lines[line][kit];
                if amount <= 0.0 {
                    continue;
                }
                let mut cell_money =
                    pay::cell(base.money, cell_money_k).min(f64::from(u32::MAX)) as u32;
                if kit == main && line == ACTIVITY_LINE {
                    cell_money = cell_money
                        .saturating_add(top_up)
                        .saturating_add(finish_silver);
                }
                // What the wire's s16 holds.
                let cell = |plain: f64, k: f64| pay::cell(plain, k).min(f64::from(i16::MAX)) as i16;
                let cell_experience = cell(base.experience, experience_k * rate);
                let cell_reputation = if faction == 0 {
                    0
                } else {
                    cell(base.reputation, reputation_k * reputation_share)
                };
                component.columns[kit] =
                    (amount as f32, cell_money, cell_experience, cell_reputation);
                column.0 = column.0.saturating_add(cell_money);
                column.1 += cell_experience as u32;
                column.2 += cell_reputation as u32;
            }
            // The day's double pay (`bonus`): the column's experience and
            // reputation once more, the screen's "daily" block with its
            // "(+100%)".
            if reward.daily_bonus {
                let daily = BonusColumn {
                    experience: clamp_u16(column.1),
                    reputation: clamp_u16(column.2),
                    bonus_experience: if column.1 > 0 { 100 } else { 0 },
                    bonus_reputation: if column.2 > 0 { 100 } else { 0 },
                    ..BonusColumn::default()
                };
                full.daily.columns[kit] = daily;
                daily_pay.0 += u32::from(daily.experience);
                daily_pay.1 += u32::from(daily.reputation);
            }
            // What the kit's items add (the premium copies' bonuses, given and
            // rolled, `items_rules::kit_bonuses`): the screen's "premium
            // items" column. [GUESS: the
            // three bytes are the percents.]
            // None in Roulette, Pistols and Arms Race: their kits were not the account's.
            let gear = if self.result.supplied() {
                survarium::v026g::modifications::Bonuses::default()
            } else {
                items_rules::kit_bonuses(account, kit)
            };
            let gear_reputation = match faction {
                1..=4 => gear.reputation[usize::from(faction) - 1],
                _ => 0.0,
            };
            let share = |value: u32, bonus: f32| (f64::from(value) * f64::from(bonus)) as u32;
            let percent = |bonus: f32| (bonus * 100.0).round().clamp(0.0, 255.0) as u8;
            let flat = if kit == main { finish_silver } else { 0 };
            let items = BonusColumn {
                money: share(column.0.saturating_sub(flat), gear.money),
                experience: clamp_u16(share(column.1, gear.experience)),
                reputation: clamp_u16(share(column.2, gear_reputation)),
                bonus_money: percent(gear.money),
                bonus_experience: percent(gear.experience),
                bonus_reputation: percent(gear_reputation),
            };
            if items.money != 0 || items.experience != 0 || items.reputation != 0 {
                full.premium_items.columns[kit] = items;
            }
            money = money.saturating_add(column.0).saturating_add(items.money);
            experience += column.1 + u32::from(items.experience);
            reputation += column.2 + u32::from(items.reputation);
        }
        experience += daily_pay.0;
        reputation += daily_pay.1;
        reward.money = money;
        reward.experience = experience;
        reward.daily_experience = daily_pay.0;
        reward.reputation = reputation;
        account.generic_money = account.generic_money.saturating_add(money);
        (reward.levels, reward.level_money) = pay_levels(account, experience);
        notices.extend(super::notices::levels_reached(&reward.levels));
        if faction != 0 {
            reward.reputation_levels = account.add_reputation(faction, reputation);
            for &level in &reward.reputation_levels {
                notices.push((REPUTATION_LEVEL_MESSAGE, format!("#ru[{faction}:{level}]")));
            }
        }

        // The quests; one a player left counts too, but not against the
        // server's bots.
        if counts {
            let scale = quests::Scale {
                money_k,
                reputation_k,
                reputation_share,
                doubled: reward.daily_bonus,
            };
            let pay = quests::evaluate_scaled(account, &self.quest_stats(player), &scale, now, rng);
            reward.quest_money = pay.money;
            full.quest_money = pay.money;
            full.quest_reputation = clamp_u16(
                pay.reputation
                    .iter()
                    .find(|&&(id, _)| id == faction)
                    .map_or(0, |&(_, points)| points),
            );
            reward.quest_reputation = pay.reputation;
            notices.extend(pay.notices);
        }

        // The story's bonus, for everyone there when it is won: the screen's "for completed missions" row.
        if standing == Standing::Finished && !bot && !forfeited && reward.won && self.result.story_bonus > 0 {
            reward.story_bonus = self.result.story_bonus;
            account.generic_money = account.generic_money.saturating_add(reward.story_bonus);
            full.quest_money = full.quest_money.saturating_add(reward.story_bonus);
        }

        // One roll per qualifying finish, using the player's entry level.
        if standing == Standing::Finished
            && game > 0
            && !forfeited
            && earned.floor_and_drop
            && self.gives_drop(reward.score, reward.won)
        {
            let table = &Drops::shared().drop_card;
            reward.drop_chance = table.item_chance();
            full.drop_chances = [reward.drop_chance, 0.0, 0.0, 0.0];
            if let Some(rolled) = drops::match_drop(
                table,
                Dictionary::shared(),
                &account.owned_dict_ids(),
                equipment_level,
                rng,
            ) {
                let (dropped, shown) = give_drop(account, &rolled, rng);
                full.dropped = Some(shown);
                full.drop_rarity = dropped.rarity;
                reward.drop = Some(dropped);
            }
        }
        // The supplies used are taken, and autobuy buys
        // them back, paid from what it has now (the match's pay included).
        reward.spent = super::autobuy::settle(account, &reward.supplies_used).spent;
        account.sync_kits();
        (reward, full, notices)
    }

    /// The part of the screen every player gets: the winner, the teams'
    /// points, the four titles and a row a player.
    fn match_stats(&self, held: &[Option<(u8, String)>]) -> lobby::MatchStats {
        let result = self.result;
        struct Line<'a> {
            player: &'a PlayerResult,
            tag: &'a str,
            score: u32,
            shots: u32,
            accuracy: u32,
            support: u32,
            artefacts: u32,
            items: u32,
        }
        let lines: Vec<Line> = result
            .players
            .iter()
            .zip(held)
            // A mission's own men, whom the match server plays, have no line: not in the rows, and no title.
            .filter(|(player, _)| !(result.paid_as == PaidAs::Mission && player.driven))
            .map(|(player, held)| {
                let events = self.events(player);
                let shots = total(&events, event::BULLET_FIRE);
                let hits = total(&events, event::BULLET_HIT);
                Line {
                    player,
                    tag: held.as_ref().map_or("", |held| held.1.as_str()),
                    score: self.score(player),
                    shots,
                    accuracy: (hits * 100).checked_div(shots).unwrap_or(0).min(100),
                    support: total(&events, event::TEAMMATE_CURE)
                        + total(&events, event::TEAMMATE_RESCUE),
                    artefacts: total(&events, event::ARTEFACT),
                    items: total(&events, event::VICTORY_ITEM_FOUND),
                }
            })
            .collect();
        // The best of a title, if anyone has any of it (0.21d's titles).
        let best = |key: &dyn Fn(&Line) -> u32| {
            lines
                .iter()
                .filter(|line| line.player.entered && key(line) > 0)
                .max_by_key(|line| key(line))
        };
        let holder = |line: Option<&Line>| {
            line.map_or_else(TitleHolder::default, |line| TitleHolder {
                name: line.player.name.clone(),
                clan_tag: line.tag.to_owned(),
            })
        };
        let player = best(&|line| line.score);
        let shooter = best(&|line| line.accuracy * 0x1_0000 + line.shots.min(0xFFFF));
        let support = best(&|line| line.support);
        let explorer = best(&|line| line.artefacts + line.items);
        let free_for_all = self.winners.solo();
        let team_size = |team: u8| {
            result
                .players
                .iter()
                .filter(|player| player.team == team)
                .count() as u32
        };
        lobby::MatchStats {
            match_id: result.match_id,
            unknown: 0,
            winner_team: self.winners.team().unwrap_or(NO_WINNER),
            team_scores: if self.trusted {
                result
                    .team_points
                    .map(|points| points.min(u16::from(u8::MAX)) as u8)
            } else {
                [0, 0]
            },
            // Read by the screen only in Team Deathmatch with both scores
            // 0, as the top of a bar whose value is the team's rows [GUESS:
            // the players a team had].
            // A free-for-all has no teams to total.
            team_params: if free_for_all {
                [0, 0]
            } else {
                [team_size(0), team_size(1)]
            },
            game_mode: result.mode.rules().number(),
            best_player: holder(player),
            best_player_score: clamp_u16(player.map_or(0, |line| line.score)),
            best_shooter: holder(shooter),
            shooter_accuracy_percent: shooter.map_or(0, |line| line.accuracy) as u8,
            shooter_shots: clamp_u16(shooter.map_or(0, |line| line.shots)),
            best_support: holder(support),
            support_value: clamp_u16(support.map_or(0, |line| line.support)),
            best_explorer: holder(explorer),
            explorer_artefacts: clamp_u16(explorer.map_or(0, |line| line.artefacts)),
            explorer_items: clamp_u16(explorer.map_or(0, |line| line.items)),
            rows: {
                let mut rows: Vec<(ResultRow, HeldMs, Option<Climb>)> = lines
                    .iter()
                    .zip(held)
                    // A team past 1 would corrupt the client's stack: a
                    // free-for-all's own teams become its columns.
                    .filter(|(line, _)| free_for_all || line.player.team < 2)
                    .take(limits::RESULT_ROWS)
                    .map(|(line, held)| {
                        let row = ResultRow {
                            name: line.player.name.clone(),
                            clan_tag: line.tag.to_owned(),
                            player_id: player_id(line.player),
                            score: clamp_u16(line.score),
                            kills: if self.trusted { line.player.kills } else { 0 },
                            deaths: if self.trusted { line.player.deaths } else { 0 },
                            team: line.player.team,
                            level: held.as_ref().map_or(0, |held| u16::from(held.0)),
                        };
                        let battery = line.player.held.filter(|_| self.trusted).unwrap_or(HeldMs::ZERO);
                        (row, battery, line.player.climb.filter(|_| self.trusted))
                    })
                    .collect();
                if free_for_all {
                    solo_columns(&mut rows);
                }
                // Catch the Battery's screen shows the held time in the score column, m:ss (the
                // lobby movie's `PlayerList.held`; the owner, 2026-12-02: "no need for normal
                // score, all sorting and all is done like this"): the row's score is the whole
                // seconds held, once ranked. Its real score stays in pay, history and the
                // best player's title, which read the lines, never these rows.
                // Arms Race's shows the kills that counted for the ladder there, 0 to 31 (the owner, 2026-12-03:
                // "enough to just show number of kills").
                let catch_battery = result.mode == GameMode::CatchTheBattery;
                let arms_race = result.mode == GameMode::ArmsRace;
                rows.into_iter()
                    .map(|(row, held, climb)| {
                        if catch_battery {
                            ResultRow { score: clamp_u16(held.seconds()), ..row }
                        } else if arms_race {
                            let kills = climb.unwrap_or(Climb::Climbing { progress: 0 }).key();
                            ResultRow { score: u16::from(kills), ..row }
                        } else {
                            row
                        }
                    })
                    .collect()
            },
        }
    }
}

/// Gives the account a rolled drop: silver to the balance (a drop is never
/// gold, `drops::dropped`), a
/// stack onto the one owned, anything else as a new item with the
/// modifications of its rarity (`items_rules::roll_modifications`), whole.
/// Returns what was given and the item as a message describes it (a
/// stack's value is the units dropped, not the stack's size).
pub(super) fn give_drop(account: &mut Account, rolled: &drops::Drop, rng: &mut Rng) -> (Dropped, ItemDescr) {
    let dictionary = Dictionary::shared();
    let mut shown = None;
    let (item_id, value, rarity) = match rolled.dict_id {
        GENERIC_MONEY => {
            account.generic_money = account.generic_money.saturating_add(rolled.count);
            (0, rolled.count, rolled.rarity)
        }
        dict_id if dictionary.is_stack(dict_id) => (
            account.add_to_stack(dict_id, rolled.count),
            rolled.count,
            rolled.rarity,
        ),
        dict_id => {
            let item_id = account.add_item(dict_id, FULL_CONDITION);
            let rank = items_rules::roll_modifications(account, item_id, rolled.rarity, rng);
            shown = account.item(item_id).map(wire::item_descr);
            (item_id, FULL_CONDITION, rank)
        }
    };
    (
        Dropped {
            dict_id: rolled.dict_id,
            count: rolled.count,
            item_id,
            rarity,
            rolled_rarity: rolled.rarity,
        },
        shown.unwrap_or_else(|| ItemDescr::plain(item_id, rolled.dict_id, value)),
    )
}

/// What using a drop card did.
#[derive(Clone, Debug, PartialEq)]
pub struct DropCardUse {
    pub dropped: Dropped,
    /// The cards left.
    pub cards_left: u32,
    /// `98`: the client adds the item to its inventory and sets the card's
    /// count. Send the account's inventory, account and money after it
    /// ([`wire::after_change`]): a card stack used up is still in the
    /// client's inventory with a count of 0, and silver or gold is not in
    /// `98` at all.
    pub message: ServerMessage,
}

/// Use a drop card (the voucher `drop_card`, the screen's stash map): one
/// card for one roll at the given match grade. Refused, and nothing
/// changed, when the item is no drop card of the account
/// ([`DropCardRefusal::NoCard`]) or the roll gives nothing
/// ([`DropCardRefusal::NoRoll`]): deny with the game's
/// `st_cannot_use_drop_card`. The lobby goes through
/// [`Results::use_drop_card`], which allows one card a finisher of a match.
pub fn use_drop_card(
    account: &mut Account,
    card_item_id: u32,
    match_level: u16,
    rng: &mut Rng,
) -> Result<Result<DropCardUse, WireError>, DropCardRefusal> {
    use_card(account, card_item_id, EquipmentLevel::from_match(match_level), &Drops::shared().drop_card, rng)
}

/// [`use_drop_card`] with the table rolled, its item level drawn from `level`.
fn use_card(
    account: &mut Account,
    card_item_id: u32,
    level: EquipmentLevel,
    table: &DropTable,
    rng: &mut Rng,
) -> Result<Result<DropCardUse, WireError>, DropCardRefusal> {
    let dictionary = Dictionary::shared();
    let card = dictionary
        .item_named(DROP_CARD)
        .ok_or(DropCardRefusal::NoCard)?
        .dict_id;
    let owned = account.item(card_item_id).ok_or(if card_item_id >= FIRST_GUESSED_ITEM_ID {
        DropCardRefusal::GuessedId
    } else {
        DropCardRefusal::NoCard
    })?;
    if owned.dict_id != card || owned.condition_or_stack == 0 {
        return Err(DropCardRefusal::NoCard);
    }
    // Rolled before anything changes: a roll that gives nothing keeps the
    // card.
    let rolled = drops::match_drop(table, dictionary, &account.owned_dict_ids(), level, rng)
        .ok_or(DropCardRefusal::NoRoll)?;
    let (dropped, shown) = give_drop(account, &rolled, rng);
    let cards_left = match account
        .inventory
        .iter()
        .position(|item| item.item_id == card_item_id)
    {
        Some(index) if account.inventory[index].condition_or_stack > 1 => {
            account.inventory[index].condition_or_stack -= 1;
            account.inventory[index].condition_or_stack
        }
        Some(index) => {
            account.inventory.remove(index);
            0
        }
        None => 0,
    };
    account.sync_kits();
    Ok(
        lobby::drop(&shown, card_item_id, cards_left, dropped.rarity).map(|message| DropCardUse {
            dropped,
            cards_left,
            message,
        }),
    )
}

#[cfg(test)]
mod tests;
