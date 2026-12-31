//! "Player vs Bots" ("Гравець проти ботів"): one player against the match
//! server's own bots, chosen in the match settings panel of srp's changed
//! lobby movie (`private/pvb-mode/DESIGN.md`, the owner's decisions of
//! 2026-10-16; the wire contract `docs/notes/lobby.md` §2.16.2).
//!
//! The movie asks with the ranking page's own request (`3B`) at starts no
//! ranking page has, as the list of the matches does:
//!
//! 1. **Status** (`3B 00 <PVB_STATUS_START> <count>`, when the panel opens):
//!    whether the player may play against bots now and why not
//!    ([`lobby::PvbCode`]), its equipment level and the most allowed, the
//!    bot matches running and the most at once, the sizes and the maps
//!    offered with their free slots ([`lobby::pvb_status`]), a free-for-all's
//!    with the versions a match of the player's level may play there
//!    ([`menu_versions`]).
//! 2. **Choose** (`3B 00 <PVB_CHOOSE_BASE + mode × 100000 + size × 1000 +
//!    map> 1`, [`lobby::PvbChoice`]): checked by the same rule
//!    ([`Core::pvb_fit`]); `B2;ok` holds the choice for the player for
//!    [`HOLD`] (one hold an account, a new choice replaces it), its version
//!    armed ([`chosen`]), `B2;no;<code>;…` says why not.
//! 3. **Play** (`2F <kit>`, the movie presses it on `ok`): with a live hold
//!    the rule is checked again and the match made at once with this player
//!    alone, on team 0 against the server's bots, the teams fixed
//!    (`Matchmaking::seat_solo`): N − 1 bots on its side and N on the
//!    other (`play::server_bot_teams`), in a free-for-all every player
//!    alone, the size less one of them bots; on the map chosen. The bots wear
//!    the equipment of the player's tier (`loadouts::BotTier::of_gear` of
//!    its equipment level, `matchmaking::gear_level`: 0-5 → bots of level
//!    4-5, 6 → 6, 7-10 → 9-10, 11-15 → 13-15; `docs/notes/pvb-tiers.md`). No rule
//!    of two parties, of levels or of a gather window; the play counts towards no
//!    map rotation. A Play whose hold ran out within [`EXPIRED_REFUSED`]
//!    is refused (`st_cant_change_ready_state`) and never goes into a
//!    room: the player meant bots.
//!
//! A match against bots takes no late joiner (its teams are fixed:
//! `play::late_admission`). Its rewards are
//! the same base pay and item levels as PvP, quests and the daily bonus
//! too; no rating. It pays nothing, and counts for no quest and no daily bonus,
//! unless the match came to its own end (the mode's rule or the time limit)
//! with its player in it: left, lost or stalled, it pays nothing
//! (`rewards::Reward::forfeited`). The match server
//! ends it when its player stops uploading the worlds it is asked for
//! (`SRP_PVB_STALL_S`), and keeps one bots' map in memory for each match
//! that may run (`SRP_PVB_MAX_MATCHES`).
//!
//! # The rule ([`Core::pvb_fit`])
//!
//! The first reason of this order is the one said: the mode is off (6);
//! the player's game is too old (5: it does not play in growing rosters);
//! it is in a match, sent to one, or has a place in one (4); it waits with
//! its clan team (3); it is in a squad with others (2); it is in
//! its clan's team (9); its equipment level (the client's, of the kits it
//! can play: `matchmaking::gear_level`) is over [`Config::max_gear`] (1:
//! never by default, the highest level there is);
//! a planned maintenance is 30 minutes away or less (8); as many matches
//! against bots run, or are held for players who chose one, as
//! [`Config::max_matches`] (7).
//!
//! # Settings (environment, read once at start)
//!
//! | Setting | Default | What | Read by |
//! |---|---|---|---|
//! | `SRP_PVB` | on | `off`: the mode is not offered | the lobby, the match server |
//! | `SRP_PVB_MAX_MATCHES` | 5 | the most matches against bots at once (rooms' with bots too, `rooms`, also one that started full of players while it may still get a bot), 1 to 20; the match server keeps up to that many bots' maps in memory | the lobby, the match server |
//! | `SRP_PVB_MAX_TEAM_SIZE` | 8 | upper cap on players per side offered for Player vs Bots (and private rooms with bots), filtering `rooms.options`'s `pvb/sizes` (`6`, `8`); Free for All's sizes (`pvb/ffa_sizes`, players in all) are not cut | the lobby |
//! | `SRP_PVB_RUSHER_KIT` | `9-10=alt,13-15=smg` | what the rusher bots of tiers 9-10 and 13-15 wear: the owner's `9-10=alt,13-15=smg` when unset; `control` (the old kit: the SPAS-12 with buckshot), `smg` (the tier's SMG: `sr2m`, `fn_p90`), `alt` (`ump45`, `kriss_vector`), `slug` / `helmet` (the SPAS-12 with slugs / buckshot and the SMG kit's helmet); one word for both tiers or `9-10=alt,13-15=smg`; a kit whose items the game data lacks is the old kit (`loadouts::RusherKit`) | the lobby |
//! | `SRP_PVB_STALL_S` | 60 | a match whose only player uploads no world it is asked for this long is over, 10 to 3600 | the match server |
//! | `SRP_BOT_REFILL_S` | 30 | a room's match with bots takes one again for a player who left it: this long after his link was lost, 0 to 300 s; at once when he left by himself; `0` or `off`: never | the lobby, the match server |
//! | `SRP_BOT_REFILL_KEEP` | 2 | the places of a match's 20 that new bots leave for players who come, 0 to 20 (a bot that comes back takes its own place) | the lobby |
//! | `SRP_PVB_WORLD_MS` | 2000 | while the bots play, a world is asked for this often, ms, 250 to 2000 (client-test plays: denser worlds in the recording) | the match server |
//!
//! Paid matches use the same level-15 rates as PvP.

use std::time::{Duration, Instant};

use session::v026g::match_kind::BotsFrom;
use session::v026g::{matchmaking, quests};
use session::{LockExt, QueuePool};
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::loadouts::{Masks, RusherKits};
use survarium::v026g::lobby::requests::id;
use survarium::v026g::lobby::rooms::{RoomSize, SizeOffer, rules};
use survarium::v026g::lobby::{self, PvbChoice, PvbCode, PvbMap, PvbNumbers, PvbPlays, PvbStatus};
use survarium::v026g::maps::{self, MapId, MapMode, MatchMap, Sides};
use survarium::v026g::twist::{self, LobbyMode, Pick, Played, Version};

use super::core::{Core, Who};

/// The game's text for a Play the choice no longer makes: "Error changing
/// readiness status." in the player's language, what the game says of a
/// Play-like press it could not carry out (the clan team's ready, `clans`).
pub(super) const PLAY_REFUSED: &str = "st_cant_change_ready_state";

/// What the server's bots play, by where the match is made ([`BotsFrom`]): the menu here asks with
/// [`BotsFrom::Play`], the rooms with their own.
pub use session::v026g::pvb::{MAPS, bot_project, offered_maps};
/// Default `SRP_PVB_MAX_TEAM_SIZE`: at most 8 players per side (8 v 8) unless overridden.
pub const DEFAULT_MAX_TEAM_SIZE: u8 = 8;
/// Default `SRP_PVB_AFK_COOLDOWN_S`: 5 minutes before a player kicked for
/// inactivity in a bot match may start solo PvB or create a bot room.
pub const DEFAULT_AFK_COOLDOWN_S: u64 = 300;
/// The map the movie shows first (the team sizes and the size it shows first: `PvbRules`).
pub const DEFAULT_MAP: MapId = MapId::new(61);
/// How long a choice is held for the player's Play.
pub const HOLD: Duration = Duration::from_secs(10);
/// A Play this long after its hold ran out is still taken as one meant for
/// bots: refused, never into a room.
pub const EXPIRED_REFUSED: Duration = Duration::from_secs(30);

/// The mode's settings in the lobby.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// `SRP_PVB` (default on).
    pub enabled: bool,
    /// The highest equipment level let in (`PvbRules::max_gear`).
    pub max_gear: u8,
    /// `SRP_PVB_MAX_MATCHES` (default 5).
    pub max_matches: usize,
    /// `SRP_PVB_MAX_TEAM_SIZE` (default 8): caps players per side offered from `PvbRules::sizes`.
    pub max_team_size: u8,
    /// `SRP_PVB_AFK_COOLDOWN_S` (default 300 s; `0` or `off` disables): per-account
    /// cooldown after an inactivity kick from a bot match (solo PvB or bot room).
    pub afk_cooldown: Duration,
    /// `SRP_PVB_RUSHER_KIT` (default `9-10=alt,13-15=smg`, the owner's; `control` is the old table): the kit the
    /// rusher bots of each tier wear; `SRP_PVB_MASKS` (default `top`; `off`): whether every bot wears the respirator
    /// the top players of its tier wear.
    pub rusher_kits: RusherKits,
    /// The maps rooms with bots may hold: those the match server has the files of ([`Self::with_built`]), none before it
    /// named them. Each kind of room its own of them, and none with the mode off ([`Self::bot_maps_ready`]).
    pub bot_maps: Vec<MapId>,
    /// [A197] Which maps have the bots' built files ([`MapFiles`]): only those are offered or played against bots.
    pub map_files: MapFiles,
}

/// [A197] Which bots' maps have their built files (the grid, the sight tree and the tactics the match server reads at
/// load): the match server builds no map at load, so a map without them is neither offered nor played against bots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapFiles {
    /// Not checked: every map (the lobby's own tests, which run no match server).
    Unchecked,
    /// Named by the match server's store ([`BuiltMaps`]); a lobby that was given none offers no bots' map.
    Checked(BuiltMaps),
}

/// [A197] The built files of the bots' maps, as the match server's store names them at its keys (`srp` asks it at its
/// start: `match_server::v026g::bot_map_files`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuiltMaps {
    /// The built folder (`SRP_MAPDATA_BUILT`); `None`: none, so no map has its files.
    pub dir: Option<std::path::PathBuf>,
    /// Each map's project (`level_01/day_4`) and the names of its three files, or why they could not be named.
    pub files: Vec<(String, Result<[String; 3], String>)>,
}

impl BuiltMaps {
    /// Whether `project`'s three files are in the built folder now; else why not (the file it lacks).
    pub fn ready(&self, project: &str) -> Result<(), String> {
        let dir = self.dir.as_ref().ok_or("no built folder (SRP_MAPDATA_BUILT=off or SRP_MAPDATA_DIR unset)")?;
        let names = match self.files.iter().find(|(p, _)| p == project) {
            None => return Err("its built files were not named at the start".into()),
            Some((_, Err(why))) => return Err(why.clone()),
            Some((_, Ok(names))) => names,
        };
        match names.iter().map(|name| dir.join(name)).find(|path| !path.is_file()) {
            Some(path) => Err(format!("{} is not there", path.display())),
            None => Ok(()),
        }
    }
}

impl MapFiles {
    /// Whether `map` has its built files now ([`BuiltMaps::ready`]).
    pub fn ready(&self, map: &MapMode) -> Result<(), String> {
        match self {
            Self::Unchecked => Ok(()),
            Self::Checked(built) => built.ready(bot_project(map)),
        }
    }
}

impl Default for Config {
    /// On; the owner's numbers.
    fn default() -> Self {
        Self {
            enabled: session::v026g::pvb::DEFAULT_ENABLED,
            max_gear: rules().pvb.max_gear,
            max_matches: session::v026g::pvb::DEFAULT_MAX_MATCHES,
            max_team_size: DEFAULT_MAX_TEAM_SIZE,
            afk_cooldown: Duration::from_secs(DEFAULT_AFK_COOLDOWN_S),
            rusher_kits: RusherKits::owners(),
            bot_maps: Vec::new(),
            map_files: MapFiles::Unchecked,
        }
    }
}

/// Parses `SRP_PVB_AFK_COOLDOWN_S`: unset or empty uses [`DEFAULT_AFK_COOLDOWN_S`]
/// (300 s); `0` or `off` disables; invalid values log an error and fall back to default.
pub(crate) fn parse_afk_cooldown(value: Option<&str>) -> Duration {
    let Some(raw) = value.map(str::trim).filter(|s| !s.is_empty()) else {
        return Duration::from_secs(DEFAULT_AFK_COOLDOWN_S);
    };
    if raw.eq_ignore_ascii_case("off") {
        return Duration::ZERO;
    }
    match raw.parse::<u64>() {
        Ok(secs) => Duration::from_secs(secs),
        Err(_) => {
            log::error!(
                "SRP_PVB_AFK_COOLDOWN_S is `{raw}`; it must be `off`, `0`, or seconds. Using {DEFAULT_AFK_COOLDOWN_S}"
            );
            Duration::from_secs(DEFAULT_AFK_COOLDOWN_S)
        }
    }
}

/// Parses `SRP_PVB_MAX_TEAM_SIZE`: unset or empty uses [`DEFAULT_MAX_TEAM_SIZE`]; invalid values
/// log an error and fall back to [`DEFAULT_MAX_TEAM_SIZE`].
pub(crate) fn parse_max_team_size(value: Option<&str>) -> u8 {
    let Some(raw) = value.map(str::trim).filter(|s| !s.is_empty()) else {
        return DEFAULT_MAX_TEAM_SIZE;
    };
    match raw.parse::<u8>() {
        Ok(n) if n >= 1 => n,
        _ => {
            log::error!(
                "SRP_PVB_MAX_TEAM_SIZE is `{raw}`; it must be a positive number. Using {DEFAULT_MAX_TEAM_SIZE}"
            );
            DEFAULT_MAX_TEAM_SIZE
        }
    }
}

impl Config {
    /// The environment's.
    pub fn from_env() -> Self {
        let mut rusher_kits = match std::env::var("SRP_PVB_RUSHER_KIT") {
            Ok(value) => parse_rusher_kits(&value).unwrap_or_else(|why| {
                log::error!("SRP_PVB_RUSHER_KIT is `{value}` ({why}). Using the owner's kits");
                RusherKits::owners()
            }),
            Err(_) => RusherKits::owners(),
        };
        // The respirator is the owner's unless the environment says `off`: a kit set alone does not take it away.
        rusher_kits.masks = match std::env::var("SRP_PVB_MASKS") {
            Ok(value) if !value.trim().is_empty() => Masks::parse(&value).unwrap_or_else(|why| {
                log::error!("SRP_PVB_MASKS is `{value}` ({why}). Using the top players'");
                Masks::TopPlayers
            }),
            _ => Masks::TopPlayers,
        };
        // [A372] The bots' skills, resolved against the players' tree once and logged; a build the tree refuses starts no bots.
        let enabled = session::v026g::pvb::enabled()
            && match survarium::v026g::bot_skills::BotBuilds::shared() {
                Ok(_) => true,
                Err(refused) => {
                    log::error!("Player vs Bots is off: {refused}");
                    false
                }
            };
        let max_team_size = parse_max_team_size(std::env::var("SRP_PVB_MAX_TEAM_SIZE").ok().as_deref());
        let afk_cooldown =
            parse_afk_cooldown(std::env::var("SRP_PVB_AFK_COOLDOWN_S").ok().as_deref());
        let config = Self {
            enabled,
            max_gear: rules().pvb.max_gear,
            max_matches: session::v026g::pvb::max_matches(),
            max_team_size,
            afk_cooldown,
            rusher_kits,
            // [A197] None named until the match server's store names them (`srp`, [`Config::with_built`]).
            bot_maps: Vec::new(),
            map_files: MapFiles::Checked(BuiltMaps::default()),
        };
        if config.enabled {
            log::info!(
                "Player vs Bots is on: equipment level {} at most, {} matches at once, max team \
                 size {} ({:?}), AFK cooldown {} s, rusher kits {:?}",
                config.max_gear,
                config.max_matches,
                config.max_team_size,
                config.sizes(),
                config.afk_cooldown.as_secs(),
                config.rusher_kits
            );
        }
        config
    }

    /// Team sizes offered for Player vs Bots after applying [`Self::max_team_size`].
    /// Never empty: if the cap is below the smallest configured size, keeps the smallest size.
    pub fn sizes(&self) -> Vec<u8> {
        let all = &rules().pvb.sizes;
        let kept: Vec<u8> = all
            .iter()
            .copied()
            .filter(|&size| size <= self.max_team_size)
            .collect();
        if kept.is_empty() {
            all.iter().copied().min().into_iter().collect()
        } else {
            kept
        }
    }

    /// Default team size shown first in Player vs Bots (and used for private rooms with bots),
    /// clamped into [`Self::sizes`].
    pub fn default_size(&self) -> u8 {
        let offered = self.sizes();
        let wanted = rules().pvb.default_size;
        if offered.contains(&wanted) {
            wanted
        } else {
            offered.into_iter().max().unwrap_or(wanted)
        }
    }

    /// The sizes Player vs Bots offers now ([`lobby::pvb_status`] sends them, a choice is read
    /// against them): the team sizes after [`Self::max_team_size`], and Free for All's as the
    /// game data has them. The cap counts a side's players; a free-for-all has no side of
    /// players, so it cuts none of its sizes.
    pub fn offer(&self) -> SizeOffer {
        SizeOffer {
            team_sizes: self.sizes(),
            team_default: self.default_size(),
            ffa: rules().pvb.ffa.clone(),
        }
    }
}

impl Config {
    /// [A197] With the bots' built files `built` (`srp` names them through the match server's store at its start): the maps
    /// against bots, offered and in rooms, are those whose files are there, in the folder the match server reads.
    /// Logs the maps offered and, as ERROR, each map left out with the file it lacks.
    pub fn with_built(self, built: BuiltMaps) -> Self {
        let map_files = MapFiles::Checked(built);
        let bot_maps: Vec<MapId> = offered_maps().filter(|map| map_files.ready(map).is_ok()).map(|map| map.id).collect();
        if self.enabled {
            let mut offered = Vec::new();
            for map in offered_maps().filter(|map| map.is_playable()) {
                match map_files.ready(map) {
                    Ok(()) => offered.push(map.id),
                    Err(why) => log::error!("Player vs Bots: map {} ({}) is not offered: {why}", map.id, map.project),
                }
            }
            log::info!(
                "Player vs Bots: {} of {} maps offered, with their bots' built files: {offered:?}; {} maps for rooms with bots",
                offered.len(),
                MAPS.len(),
                bot_maps.len()
            );
        }
        let config = Self { bot_maps, map_files, ..self };
        if config.enabled
            && let Some(note) = left_out_note(&fit_menu(config.menu_rows(EquipmentLevel::Three.cap(), 0)).left_out)
        {
            log::error!("Player vs Bots: {note}");
        }
        config
    }

    /// The rows of every map the menu of a player whose matches are of `max_level` offers, in the menu's order: the
    /// modes of two teams first, as before the free-for-all. `free` is [`PvbMap::free`].
    fn menu_rows(&self, max_level: u8, free: u32) -> Vec<PvbMap> {
        let row = |map: MatchMap| {
            let MapMode { id, level, weather, .. } = *map.map();
            let plays = menu_plays(map, max_level)?;
            Some(PvbMap { map_id: id, level, weather, free, plays })
        };
        let (mut maps, lone): (Vec<PvbMap>, Vec<PvbMap>) = menu_maps()
            .filter(|map| self.map_files.ready(map.map()).is_ok())
            .filter_map(row)
            .partition(|map| matches!(map.plays, PvbPlays::Teams(_)));
        maps.extend(lone);
        maps
    }

    /// [A197] The maps a room whose bots are from one of `places` may hold now: [`Self::bot_maps`] restricted to the maps
    /// offered there (`session::v026g::pvb::maps`: a setting that names another is not taken) whose bots' built
    /// files are there at this call; empty when the mode is off.
    pub fn bot_maps_ready(&self, places: &[BotsFrom]) -> Vec<MapId> {
        if !self.enabled {
            return Vec::new();
        }
        self.bot_maps
            .iter()
            .copied()
            .filter(|id| places.iter().any(|&from| session::v026g::pvb::maps(from).contains(id)))
            .filter(|&id| maps::map_mode(id).is_some_and(|map| self.map_files.ready(map).is_ok()))
            .collect()
    }
}

/// `SRP_PVB_RUSHER_KIT`: empty is the default (the owner's kits); else one kit
/// for both tiers (`alt`, or `control` for the old table) or a kit a tier
/// (`9-10=alt,13-15=smg`; a tier left out keeps the old table's).
fn parse_rusher_kits(value: &str) -> Result<RusherKits, String> {
    if value.trim().is_empty() {
        return Ok(RusherKits::owners());
    }
    let kits = RusherKits::parse(value)?;
    // [A267] The bench's calibration kits are not the players' opponents'.
    match [kits.mid, kits.high].into_iter().find(|kit| kit.bench_only()) {
        Some(kit) => Err(format!("`{}` is a bench-only kit", kit.name())),
        None => Ok(kits),
    }
}

/// Whether `map` is offered against bots somewhere: whose files are looked for.
fn is_offered(map: &MapMode) -> bool {
    offered_maps().any(|offered| offered == map)
}

/// The maps Player vs Bots offers, whether their bots' built files are there or not.
fn menu_maps() -> impl Iterator<Item = MatchMap> {
    session::v026g::pvb::maps(BotsFrom::Play).iter().filter_map(|&id| MatchMap::of(id))
}

/// The rows of the menu, those a status has room for and the rest ([`fit_menu`]), each in the menu's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Menu {
    kept: Vec<PvbMap>,
    left_out: Vec<PvbMap>,
}

/// `rows` as a status can hold them ([`lobby::PVB_MAP_ROWS`]). Of too many the newest are left out, so that none a player
/// knows goes for a new one: the maps of the mode added last ([`session::v026g::pvb::added`]), of a mode the rain before
/// the evening before the day, of those the last.
fn fit_menu(rows: Vec<PvbMap>) -> Menu {
    let mut oldest_first: Vec<usize> = (0..rows.len()).collect();
    // Stable: of rows alike the first stays.
    oldest_first.sort_by_key(|&at| {
        let row = &rows[at];
        (session::v026g::pvb::added(mode_of(row)), maps::weather::list_place(row.weather))
    });
    let mut kept = vec![false; rows.len()];
    for &at in oldest_first.iter().take(lobby::PVB_MAP_ROWS) {
        kept[at] = true;
    }
    let mut menu = Menu::default();
    for (row, kept) in rows.into_iter().zip(kept) {
        let part = if kept { &mut menu.kept } else { &mut menu.left_out };
        part.push(row);
    }
    menu
}

/// The mode of a row's map.
fn mode_of(row: &PvbMap) -> maps::GameMode {
    match row.plays {
        PvbPlays::Teams(mode) => mode,
        PvbPlays::Versions(_) => maps::GameMode::FreeForAll,
    }
}

/// What the log says of the rows [`fit_menu`] left out: how many, and of which modes. `None`: every row fits.
fn left_out_note(left_out: &[PvbMap]) -> Option<String> {
    if left_out.is_empty() {
        return None;
    }
    let mut by_mode: Vec<(maps::GameMode, usize)> = Vec::new();
    for mode in left_out.iter().map(mode_of) {
        match by_mode.iter_mut().find(|(each, _)| *each == mode) {
            Some((_, count)) => *count += 1,
            None => by_mode.push((mode, 1)),
        }
    }
    let modes: Vec<String> = by_mode.iter().map(|(mode, count)| format!("{count} of {mode:?}")).collect();
    Some(format!(
        "the menu holds {} maps and {} are offered: {} left out, {}",
        lobby::PVB_MAP_ROWS,
        lobby::PVB_MAP_ROWS + left_out.len(),
        left_out.len(),
        modes.join(", ")
    ))
}

/// The room level of a match against bots, which its player makes alone: the cap of an open room of its equipment
/// level, so the menu offers a player what the rooms of its level deal ([`twist::choices`]). Never 0, any level.
fn room_level(gear: u8) -> u8 {
    EquipmentLevel::from_grade(gear).cap()
}

/// [`room_level`] of `who`'s equipment now.
fn level_of(who: &Who) -> u8 {
    room_level(matchmaking::gear_level(&who.account.locked(), quests::now()))
}

/// The versions the menu lists for a free-for-all `map`, of those `offered` there, in the wiki's order.
fn menu_versions(offered: &[Pick], max_level: u8) -> Vec<LobbyMode> {
    let listed = twist::versions_in_order().into_iter().filter(|pick| offered.contains(pick));
    listed.filter_map(|pick| pick.lobby_mode(max_level)).collect()
}

/// What `map` is offered for in the menu of a player whose matches are of `max_level`. `None`: nothing, or it is a
/// version's own map (Catch the Battery's, Arms Race's), which the row of the free-for-all's map offers.
fn menu_plays(map: MatchMap, max_level: u8) -> Option<PvbPlays> {
    match Played::plain(map).version() {
        None => Some(PvbPlays::Teams(map.mode())),
        Some(Version::Plain) => {
            let offered: Vec<Pick> = session::v026g::pvb::versions(map, max_level, BotsFrom::Play).collect();
            let modes = menu_versions(&offered, max_level);
            (!modes.is_empty()).then_some(PvbPlays::Versions(modes))
        }
        Some(Version::Twist(_) | Version::CatchTheBattery | Version::ArmsRace) => None,
    }
}

/// What a choice of `mode` on `map` plays: a map of two teams as it is, a free-for-all's version of `offered` there,
/// armed for the match as a room's card is (`below(n)`: a roll below `n`). No mode named, as an older menu asks, is the
/// map's plain one. `None`: not offered.
fn chosen(
    map: MatchMap,
    mode: Option<LobbyMode>,
    offered: &[Pick],
    max_level: u8,
    below: &mut impl FnMut(usize) -> usize,
) -> Option<Played> {
    let plain = Played::plain(map);
    match plain.version() {
        None => mode.is_none_or(|mode| mode == LobbyMode::Plain(map.mode())).then_some(plain),
        Some(Version::Plain) => {
            let pick = mode.map_or(Some(Pick::Plain), LobbyMode::pick)?;
            offered.contains(&pick).then(|| twist::play(map, max_level, pick, below)).flatten()
        }
        Some(Version::Twist(_) | Version::CatchTheBattery | Version::ArmsRace) => None,
    }
}

/// Offered maps whose shared bot project has a file in `dir` (`SRP_MAPDATA_DIR`).
pub fn bot_maps<'a>(maps: impl Iterator<Item = &'a MapMode>, dir: &std::path::Path) -> Vec<MapId> {
    maps.filter(|map| is_offered(map) && dir.join(mapdata::format::file_name(bot_project(map))).is_file())
        .map(|map| map.id)
        .collect()
}

/// What a match against bots is made of (`play::launch` takes it): its
/// size, of `played`'s sides, and what it plays, armed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Choice {
    pub size: RoomSize,
    pub played: Played,
}

/// "8 v 8 on map 61 (mode 2)", for the log.
impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} on map {} (mode {})", self.size, self.played.map().id, self.played.lobby_number())
    }
}

/// [A197] What is played in place of `choice`, whose map lost its bots' built files: its size, on the first of `maps` with
/// its files (`ready`) that may stand in for it. For two teams any map of two teams, whatever its mode; for a
/// free-for-all's version a map it is `offered` on, armed anew by the rules of [`chosen`]. `None`: there is none, and the
/// match is not made: a size in all fits no map of two teams, and another version is not what the player chose.
fn elsewhere(
    choice: Choice,
    mut maps: impl Iterator<Item = MatchMap>,
    offered: impl Fn(MatchMap) -> Vec<Pick>,
    ready: impl Fn(&MapMode) -> bool,
    max_level: u8,
    below: &mut impl FnMut(usize) -> usize,
) -> Option<Choice> {
    let played = match LobbyMode::of(choice.played.mode(), choice.played.armed()).pick() {
        None => maps.find(|map| map.mode().sides() == Sides::Teams && ready(map.map())).map(Played::plain),
        Some(pick) => maps
            .filter(|&map| offered(map).contains(&pick))
            .filter_map(|map| twist::play(map, max_level, pick, below))
            .find(|played| ready(played.map())),
    }?;
    Some(Choice { played, ..choice })
}

/// A choice held for a player's Play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hold {
    pub choice: Choice,
    pub until: Instant,
}

/// Why not, in words for the log.
fn why(code: PvbCode) -> &'static str {
    match code {
        PvbCode::Allowed => "allowed",
        PvbCode::GearTooHigh => "equipment level too high",
        PvbCode::InSquad => "in a squad",
        PvbCode::Searching => "waits in the queue",
        PvbCode::InMatch => "in a match or holding a place in one",
        PvbCode::Outdated => "its game is too old",
        PvbCode::Off => "the mode is off",
        PvbCode::AtLimit => "the most bot matches run",
        PvbCode::Maintenance => "a maintenance is near",
        PvbCode::ClanTeam => "in its clan's team",
        PvbCode::UnknownChoice => "no size or map offered",
    }
}

impl Core<'_> {
    /// The matches the server's bots play in running now (made, and not
    /// over at the match server): against bots, and rooms' with bots, also
    /// one that started full of players while it may still get a bot.
    pub(super) fn pvb_running(&self) -> usize {
        self.matches
            .values()
            .filter(|running| running.has_or_may_get_bots() && self.host.is_open(running.ticket.match_id))
            .count()
    }

    /// The choices held now for players other than `asker`.
    pub(super) fn pvb_held(&self, asker: u32, now: Instant) -> usize {
        self.pvb_holds
            .iter()
            .filter(|(account_id, hold)| **account_id != asker && hold.until > now)
            .count()
    }

    /// What a refusal is shown with: the asker's equipment level and the
    /// most, the matches running or held for others and the most.
    fn pvb_numbers(&self, who: &Who, now: Instant) -> PvbNumbers {
        let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
        PvbNumbers {
            gear,
            max_gear: self.settings.pvb.max_gear,
            running: (self.pvb_running() + self.pvb_held(who.account_id, now)) as u32,
            max_matches: self.settings.pvb.max_matches as u32,
        }
    }

    /// Remaining PvB AFK re-queue cooldown for `account_id`, if active.
    pub(super) fn pvb_cooldown_remaining(
        &self,
        account_id: u32,
        now: Instant,
    ) -> Option<Duration> {
        self.pvb_cooldowns
            .get(&account_id)
            .and_then(|&until| until.checked_duration_since(now))
            .filter(|remaining| !remaining.is_zero())
    }

    /// Whether `who` may start a match against bots now (the module's
    /// rule, its reasons in its order). A choice it holds itself is no
    /// other player's.
    pub(super) fn pvb_fit(&self, who: &Who, now: Instant) -> Result<(), PvbCode> {
        let config = &self.settings.pvb;
        if !config.enabled {
            return Err(PvbCode::Off);
        }
        if self.pool_for_sessions([who.session_id]) != Some(QueuePool::GrowingRoster) {
            return Err(PvbCode::Outdated);
        }
        let Some(player) = self.player(who.addr) else {
            return Err(PvbCode::InMatch);
        };
        if player.in_match.is_some()
            || player.connect.is_some()
            || self.at_range(who.session_id)
            || self
                .store
                .matchmaking()
                .pool_of_account(who.account_id)
                .is_some()
        {
            return Err(PvbCode::InMatch);
        }
        if player.queued_since.is_some() {
            return Err(PvbCode::Searching);
        }
        if self.store.squads().of(who.account_id).is_some() {
            return Err(PvbCode::InSquad);
        }
        if self.accounts.clans().team_of(who.account_id).is_some() {
            return Err(PvbCode::ClanTeam);
        }
        if matchmaking::gear_level(&who.account.locked(), quests::now()) > config.max_gear {
            return Err(PvbCode::GearTooHigh);
        }
        if self.maintenance_is_near() {
            return Err(PvbCode::Maintenance);
        }
        if self.pvb_cooldown_remaining(who.account_id, now).is_some() {
            return Err(PvbCode::AtLimit);
        }
        if self.pvb_running() + self.pvb_held(who.account_id, now) >= config.max_matches {
            return Err(PvbCode::AtLimit);
        }
        Ok(())
    }

    /// Holds that ran out longer ago than [`EXPIRED_REFUSED`] and expired PvB cooldowns go.
    fn pvb_forget_old(&mut self, now: Instant) {
        self.pvb_holds
            .retain(|_, hold| now < hold.until + EXPIRED_REFUSED);
        self.pvb_cooldowns.retain(|_, until| *until > now);
    }

    /// `3B 00 <PVB_STATUS_START> <count>`: the status ([`lobby::pvb_status`]).
    pub(super) fn pvb_status(&mut self, who: &Who, count: u8, now: Instant) {
        self.pvb_forget_old(now);
        let code = self.pvb_fit(who, now).err().unwrap_or(PvbCode::Allowed);
        let numbers = self.pvb_numbers(who, now);
        let free = if self.settings.pvb.enabled {
            numbers.max_matches.saturating_sub(numbers.running)
        } else {
            0
        };
        let sizes = self.settings.pvb.offer();
        // What is left out was said at the start ([`Config::with_built`]).
        let maps = fit_menu(self.settings.pvb.menu_rows(room_level(numbers.gear), free)).kept;
        let status = PvbStatus { code, numbers, sizes, default_map: DEFAULT_MAP };
        log::debug!(
            "{}: vs bots status: code {} ({}), gear {} of {}, {} of {} bot matches",
            who.name,
            code as u8,
            why(code),
            numbers.gear,
            numbers.max_gear,
            numbers.running,
            numbers.max_matches
        );
        self.send_made(who.addr, lobby::pvb_status(&status, &maps, count));
    }

    /// `3B 00 <PVB_CHOOSE_BASE + mode × 100000 + size × 1000 + map> <count>`: a
    /// choice. It replaces the asker's choice held before, granted or not. Its size is
    /// read by the sides of the map chosen: a side's players for two teams, players in
    /// all for a free-for-all ([`RoomSize::parse`] against [`Config::offer`]).
    pub(super) fn pvb_choose(&mut self, who: &Who, start: u32, now: Instant) {
        self.pvb_forget_old(now);
        self.pvb_holds.remove(&who.account_id);
        let choice = PvbChoice::of_start(start).and_then(|asked| Some((asked, self.pvb_chosen(who, asked)?)));
        // Its place in a match against bots held for it since it timed out
        // (the match server's `SRP_PVB_REJOIN_S`): the movie's Play with
        // bots chosen asks for a choice first, so the choice is granted, and
        // its Play takes it back to that place (`play::play`), not into a
        // new match.
        let back = self.held_for_rejoin(who.account_id, now);
        if let Some(ago) = back {
            log::info!(
                "{}: vs bots, start {start}: its place in a match against bots is held for it \
                 since it timed out {:.1} s ago: ok, and its Play takes it back there",
                who.name,
                ago.as_secs_f32()
            );
        }
        let fit = match choice {
            None => Err(PvbCode::UnknownChoice),
            Some(choice) if back.is_some() => Ok(choice),
            Some(choice) => self.pvb_fit(who, now).map(|()| choice),
        };
        match fit {
            Ok((asked, choice)) => {
                self.pvb_holds.insert(who.account_id, Hold { choice, until: now + HOLD });
                log::info!("{}: vs bots, {choice}: ok, held for {} s", who.name, HOLD.as_secs());
                self.send_made(who.addr, lobby::pvb_choose_ok(asked));
            }
            Err(code) => {
                let numbers = self.pvb_numbers(who, now);
                let cooldown = self.pvb_cooldown_remaining(who.account_id, now);
                log::info!(
                    "{}: vs bots, start {start}: no, code {} ({}{}); gear {} of {}, {} of {} bot \
                     matches",
                    who.name,
                    code as u8,
                    why(code),
                    cooldown.map_or_else(String::new, |d| format!(", cooldown {} s left", d.as_secs())),
                    numbers.gear,
                    numbers.max_gear,
                    numbers.running,
                    numbers.max_matches
                );
                self.send_made(who.addr, lobby::pvb_choose_no(start, code, numbers));
                if let Some(remaining) = cooldown {
                    self.pvb_send_cooldown_notice(who.addr, remaining);
                }
            }
        }
    }

    /// What `asked` is a choice of now; `None`: a map, a version or a size not offered to `who`.
    fn pvb_chosen(&mut self, who: &Who, asked: PvbChoice) -> Option<Choice> {
        let map = menu_maps().find(|map| map.map().id == asked.map_id)?;
        let max_level = level_of(who);
        let offered: Vec<Pick> = session::v026g::pvb::versions(map, max_level, BotsFrom::Play).collect();
        let rng = &mut self.rng;
        let played = chosen(map, asked.mode, &offered, max_level, &mut |bound| rng.below(bound as u32) as usize)?;
        let size = RoomSize::parse(played.mode().sides(), asked.size, &self.settings.pvb.offer())?;
        // [A197] A map whose bots' built files are not there is not played against bots (not offered: a choice of it is a
        // race with the files' removal).
        if let Err(why) = self.settings.pvb.map_files.ready(played.map()) {
            log::error!(
                "{}: vs bots on map {}: refused, its bots' built files are not there: {why}",
                who.name,
                played.map().id
            );
            return None;
        }
        Some(Choice { size, played })
    }

    /// [A197] `choice` if its map's bots' built files are there; else on the first offered map that may stand in for it
    /// ([`elsewhere`]; the default map first); else why its own map has none.
    fn pvb_choice_with_files(&mut self, who: &Who, choice: Choice) -> Result<Choice, String> {
        let files = &self.settings.pvb.map_files;
        let Err(why) = files.ready(choice.played.map()) else {
            return Ok(choice);
        };
        let max_level = level_of(who);
        let rng = &mut self.rng;
        elsewhere(
            choice,
            MatchMap::of(DEFAULT_MAP).into_iter().chain(menu_maps()),
            |map| session::v026g::pvb::versions(map, max_level, BotsFrom::Play).collect(),
            |map| files.ready(map).is_ok(),
            max_level,
            &mut |bound| rng.below(bound as u32) as usize,
        )
        .ok_or(why)
    }

    /// Play with a choice held (`hold`, live): the rule is checked again,
    /// and the match is made at once with this player alone against the
    /// server's bots (`play::launch` takes the choice). Otherwise the Play
    /// is refused ([`PLAY_REFUSED`]) and the player stays in the lobby, in
    /// no room.
    pub(super) fn play_vs_bots(&mut self, who: &Who, kit_id: u32, hold: Hold, now: Instant) {
        let refuse = |core: &mut Self, why: String| {
            log::info!("{}: Play vs bots ({}): refused ({why}); not queued", who.name, hold.choice);
            core.deny(who.addr, id::PLAY, PLAY_REFUSED);
        };
        if let Err(code) = self.pvb_fit(who, now) {
            if let Some(remaining) = self.pvb_cooldown_remaining(who.account_id, now) {
                self.pvb_send_cooldown_notice(who.addr, remaining);
            }
            refuse(self, format!("{}; code {}", why(code), code as u8));
            return;
        }
        // [A197] Its map's bots' built files gone since the choice: another offered map that has them and may stand in for it,
        // else no match.
        let choice = match self.pvb_choice_with_files(who, hold.choice) {
            Ok(choice) => choice,
            Err(why) => {
                log::error!("{}: Play vs bots, {}: no offered map that may stand in for its own has its bots' built files ({why})", who.name, hold.choice);
                refuse(self, "no map for it has its bots' built files".to_owned());
                return;
            }
        };
        if choice != hold.choice {
            log::error!(
                "{}: Play vs bots, {}: its map's bots' built files are not there; played as {choice} instead",
                who.name,
                hold.choice
            );
        }
        let Some(pool) = self.pool_for_sessions([who.session_id]) else {
            refuse(self, "its game's revision is not known".to_owned());
            return;
        };
        let player = session::Player {
            session_id: who.session_id,
            account_id: who.account_id,
            profile_id: kit_id,
        };
        let Some(match_id) = self.store.matchmaking().seat_solo(player, 0, now, pool) else {
            refuse(self, "it has a place in a match".to_owned());
            return;
        };
        if let Some(account) = self.store.account(who.account_id) {
            account.locked().play = Some(player);
        }
        let order_id = self.next_order_id;
        // 0xFFFFFFFF is the client's "not queued".
        self.next_order_id = (self.next_order_id + 1) % 0x7FFF_FFFF + 1;
        if let Some(state) = self.player_mut(who.addr) {
            state.queued_since = Some(now);
            state.order_id = order_id;
        }
        log::info!("{} pressed Play vs bots with kit {kit_id}: {choice}", who.name);
        self.pvb_launching.insert(match_id, choice);
        self.squads_dirty = true;
        // "Match found" and where the match server is (0x82): the match is
        // made on the way (`launch`).
        self.queue_status(who.addr, now);
        self.pvb_launching.remove(&match_id);
    }
}

#[cfg(test)]
mod tests {
    use session::v026g::pvb::{BOT_PLAYS, EVERYWHERE};
    use survarium::v026g::twist::Twist;

    use super::*;

    /// Whether the bots' table has a row of `mode`.
    fn bots_play(mode: maps::GameMode) -> bool {
        BOT_PLAYS.iter().any(|play| play.what.mode() == mode)
    }

    #[test]
    fn the_bot_choices_use_verified_layouts_in_every_bot_mode() {
        assert_eq!(offered_maps().count(), MAPS.len());
        let mut seen = std::collections::HashSet::new();
        for (n, map) in offered_maps().enumerate() {
            assert!(map.is_playable(), "{} is not playable", map.id);
            let (level, weather) = match map.level {
                9 if map.weather == maps::weather::RAIN => (9, map.weather),
                _ if map.is_stalker() => (map.level, maps::weather::DAY),
                1..=9 | 12 | 32 => (map.level, maps::weather::DAY),
                // The v0.21 ports of School and Chemical Plant share the originals' Team Deathmatch files alone.
                25 if map.mode == maps::GameMode::TeamDeathmatch => (2, maps::weather::DAY),
                31 if map.mode == maps::GameMode::TeamDeathmatch => (4, maps::weather::DAY),
                25 | 31 => (map.level, maps::weather::DAY),
                33 => (33, map.weather),
                _ => panic!("{} is level {}", map.id, map.level),
            };
            let source = maps::find(level, weather, map.mode).unwrap();
            assert_eq!(bot_project(map), source.project);
            assert_eq!(map.id, MAPS[n]);
            assert!(bots_play(map.mode), "{} is mode {:?}", map.id, map.mode);
            assert!(seen.insert((map.level, map.mode, map.weather)), "{} twice", map.id);
            if matches!(map.mode, maps::GameMode::Blackout | maps::GameMode::FactionWars) {
                let twin = maps::find(map.level, map.weather, maps::GameMode::Batteries).unwrap();
                assert!(MAPS.contains(&twin.id));
                assert_eq!(map.project, twin.project);
            }
        }
        // The versions of a free-for-all are one row.
        let rows = menu_maps().filter_map(|map| menu_plays(map, 15)).count();
        assert!(rows <= survarium::v026g::lobby::PVB_MAP_ROWS, "{rows} rows");
        let vostok = maps::find(33, maps::weather::DAY, maps::GameMode::Batteries);
        // Older game data may have only some of the ported modes and weathers.
        // Check each playable choice against the dictionary independently of the aliases.
        let modes = [
            maps::GameMode::Batteries,
            maps::GameMode::TeamDeathmatch,
            maps::GameMode::Blackout,
            maps::GameMode::FactionWars,
        ];
        let mut expected = (8 + usize::from(vostok.is_some())) * 3 * modes.len();
        // Timed batteries and Research: the eight levels in their three weathers, where the data has them (the tests'
        // data has no Research pack).
        for mode in [maps::GameMode::TimedBatteries, maps::GameMode::Research] {
            for level in 1..=8 {
                let rain = if level == 8 { maps::weather::PRERAIN } else { maps::weather::RAIN };
                for weather in [maps::weather::DAY, maps::weather::EVENING, rain] {
                    if maps::find(level, weather, mode).is_some_and(|map| map.is_playable()) {
                        assert!(seen.contains(&(level, mode, weather)), "missing {level} {mode:?} {weather}");
                        expected += 1;
                    }
                }
            }
        }
        // Artifact Hunt: the same levels, by day alone, where the data has it (the tests' data has no pack of it).
        let hunt = |map: &MapMode| map.mode == maps::GameMode::ArtefactHunt;
        let hunt_here = |map: &MapMode| hunt(map) && map.level <= 8 && map.weather == maps::weather::DAY;
        for map in maps::playable().filter(|map| hunt_here(map)) {
            assert!(seen.contains(&(map.level, map.mode, map.weather)), "missing {}", map.id);
            expected += 1;
        }
        let london = |map: &MapMode| {
            map.project.starts_with("v032a_level_09/") || map.project.starts_with("v044a_level_09/")
        };
        // Every player alone (the free-for-all, and its versions with maps of their own): on these levels alone, and none
        // by game data made before Free for All's sizes.
        let sized = rules().pvb.ffa.is_some();
        let alone = |map: &MapMode| map.mode.sides() == Sides::Own;
        let alone_here = |map: &MapMode| sized && alone(map) && (map.level <= 8 || map.is_stalker());
        for map in maps::playable().filter(|map| {
            alone_here(map)
                || (!alone(map) && !hunt(map) && (matches!(map.level, 12 | 25 | 31) || london(map)) && bots_play(map.mode))
        }) {
            assert!(seen.contains(&(map.level, map.mode, map.weather)), "missing {}", map.id);
            expected += 1;
        }
        assert_eq!(seen.len(), expected);
        for level in (1..=8).chain(vostok.map(|map| map.level)) {
            for mode in modes {
                let rain = if level == 8 { maps::weather::PRERAIN } else { maps::weather::RAIN };
                for weather in [maps::weather::DAY, maps::weather::EVENING, rain] {
                    assert!(seen.contains(&(level, mode, weather)), "missing {level} {mode:?} {weather}");
                }
            }
        }
        for map in maps::all() {
            let extended = matches!(map.mode, maps::GameMode::TimedBatteries | maps::GameMode::Research);
            if matches!(map.level, 13 | 88)
                || !bots_play(map.mode)
                || (alone(map) && !alone_here(map))
                || (hunt(map) && !hunt_here(map))
                || ((extended || matches!(map.level, 9 | 32)) && map.level > 8 && !london(map))
            {
                assert!(!MAPS.contains(&map.id), "{} is offered", map.id);
            }
        }
        assert!(MAPS.contains(&DEFAULT_MAP));
    }

    /// Every offered map is on a release's game data (`SRP_GAME_DATA`, with the Research pack), the day of its level in
    /// a mode the bots play. Run alone: `SRP_GAME_DATA=<server-game-data.db> cargo test -p lobby-server --lib --
    /// --ignored --exact v026g::pvb::tests::every_offered_map_is_on_the_game_data`.
    #[test]
    #[ignore = "needs SRP_GAME_DATA: a release's server game data; run alone"]
    fn every_offered_map_is_on_the_game_data() {
        let path = std::env::var_os(survarium::v026g::game_data::GAME_DATA_ENV).expect("SRP_GAME_DATA");
        survarium::v026g::game_data::init_from(std::path::Path::new(&path)).expect("its data, alone");
        assert_eq!(offered_maps().count(), MAPS.len(), "an offered map the data does not have");
        the_bot_choices_use_verified_layouts_in_every_bot_mode();
        let mut london: Vec<_> = offered_maps().filter(|map| matches!(map.level, 9 | 32)).map(|map| map.id.get()).collect();
        london.sort_unstable();
        assert_eq!(london, [181, 182, 183, 203, 245, 276, 277, 278, 279, 280, 281,
            290, 291, 292, 293, 294, 295, 296, 297, 298, 748]);
        // What an open room plays on a map (`MapMode::open_play`) is what bots play there: on Station Racket alone, on Military
        // Warehouses never the plain mode, on Close Combat no version with a map of its own, as it has none.
        let versions_on = |project: &str| -> Vec<Version> {
            let map = offered_maps().find(|map| map.project == project && map.mode == maps::GameMode::FreeForAll).unwrap();
            session::v026g::pvb::versions(MatchMap::of(map.id).unwrap(), 0, BotsFrom::Play).map(Pick::version).collect()
        };
        assert_eq!(versions_on("v010b_soc_ug_station/day_8"), [Version::Twist(Twist::Racket)]);
        let without = |left_out: &[Version]| {
            let mut all = versions_on("v010b_cs_mp_bath/day_8");
            all.retain(|version| !left_out.contains(version));
            all
        };
        assert_eq!(versions_on("v010b_cs_mp_military_1/day_8"), without(&[Version::Plain]));
        assert_eq!(versions_on("v010b_cop_close_combat/day_8"), without(&[Version::CatchTheBattery, Version::ArmsRace]));
        // Artifact Hunt on the eight original levels by day, each with a bot project of its own.
        let hunt: Vec<&MapMode> = offered_maps().filter(|map| map.mode == maps::GameMode::ArtefactHunt).collect();
        let levels: Vec<_> = hunt.iter().map(|map| (map.level, map.weather)).collect();
        assert_eq!(levels, (1..=8).map(|level| (level, maps::weather::DAY)).collect::<Vec<_>>());
        assert!(hunt.iter().all(|map| bot_project(map) == map.project));
        // Timed batteries and Research on the eight original levels in all three weathers.
        for (mode, days) in [
            (maps::GameMode::TimedBatteries, [62, 68, 74, 80, 86, 92, 98, 104]),
            (maps::GameMode::Research, [145, 184, 185, 146, 186, 147, 148, 149]),
        ] {
            let offered: Vec<&MapMode> = offered_maps().filter(|map| map.mode == mode && map.level <= 8).collect();
            assert_eq!(offered.len(), 24, "{mode:?}");
            for (level, day) in (1..=8).zip(days) {
                let rain = if level == 8 { maps::weather::PRERAIN } else { maps::weather::RAIN };
                for weather in [maps::weather::DAY, maps::weather::EVENING, rain] {
                    let map = maps::find(level, weather, mode).unwrap_or_else(|| panic!("{mode:?} {level} {weather}"));
                    assert!(MAPS.contains(&map.id), "{mode:?} {level} {weather}: not offered");
                    assert_eq!(bot_project(map), maps::find(level, maps::weather::DAY, mode).unwrap().project);
                }
                assert_eq!(maps::find(level, maps::weather::DAY, mode).unwrap().id.get(), day, "{mode:?} {level}");
            }
        }
    }

    /// `count` rows of maps of two teams in `mode`: levels from 1, each by day, in the evening and in the rain.
    fn rows_of(mode: maps::GameMode, count: usize) -> impl Iterator<Item = PvbMap> {
        let weathers = [maps::weather::DAY, maps::weather::EVENING, maps::weather::RAIN];
        (0..count).map(move |at| PvbMap {
            map_id: MapId::new(at as u16 + 1),
            level: (at / 3) as u8 + 1,
            weather: weathers[at % 3],
            free: 1,
            plays: PvbPlays::Teams(mode),
        })
    }

    /// A menu of as many maps as a status holds is whole; one of more loses the newest, and the log's note names them.
    #[test]
    fn a_menu_too_long_leaves_out_the_newest_maps_and_says_which() {
        use maps::GameMode::{ArtefactHunt, FreezeTag, TeamDeathmatch};
        let known = |count: usize| rows_of(TeamDeathmatch, count);
        let menu = fit_menu(known(254).collect());
        assert_eq!((menu.kept.len(), menu.left_out.len()), (254, 0));
        assert_eq!(left_out_note(&menu.left_out), None);
        // The bots' table has no Freeze Tag: it is newer than every mode there, wherever its rows stand. Of the modes
        // there Artifact Hunt is the newest.
        assert_eq!(session::v026g::pvb::added(FreezeTag), BOT_PLAYS.len());
        assert_eq!(session::v026g::pvb::added(ArtefactHunt), BOT_PLAYS.len() - 1);
        let menu = fit_menu(rows_of(FreezeTag, 1).chain(known(254)).collect());
        assert_eq!(menu.kept, known(254).collect::<Vec<_>>());
        assert_eq!(
            left_out_note(&menu.left_out).as_deref(),
            Some("the menu holds 254 maps and 255 are offered: 1 left out, 1 of FreezeTag")
        );
        // Of a mode the rain goes first, then the evening, the last level's before the others': the day stays longest.
        let menu = fit_menu(rows_of(ArtefactHunt, 9).chain(known(250)).collect());
        let left: Vec<(u8, u8)> = menu.left_out.iter().map(|row| (row.level, row.weather)).collect();
        let (evening, rain) = (maps::weather::EVENING, maps::weather::RAIN);
        assert_eq!(left, [(1, rain), (2, evening), (2, rain), (3, evening), (3, rain)]);
        assert_eq!(menu.kept.len(), 254);
        // More modes than one.
        let menu = fit_menu(known(260).chain(rows_of(ArtefactHunt, 2)).collect());
        assert_eq!(
            left_out_note(&menu.left_out).as_deref(),
            Some("the menu holds 254 maps and 262 are offered: 8 left out, 6 of TeamDeathmatch, 2 of ArtefactHunt")
        );
    }

    /// The menu of the game data in use fits, and is the offer's own order.
    #[test]
    fn the_menu_of_the_data_is_whole() {
        let rows = Config::default().menu_rows(15, 0);
        assert!(!rows.is_empty());
        assert_eq!(fit_menu(rows.clone()), Menu { kept: rows, left_out: Vec::new() });
    }

    /// What Player vs Bots offers: the team sizes cut by the cap on a side's players as before
    /// (and never empty), Free for All's as the game data has them whatever the cap.
    #[test]
    fn the_cap_cuts_team_sizes_and_no_free_for_all_size() {
        use survarium::v026g::lobby::rooms::FfaSizes;
        let ffa = FfaSizes::new(vec![8, 10], 10).ok();
        for (cap, team_sizes, team_default) in [(8, vec![6, 8], 8), (10, vec![6, 8], 8), (6, vec![6], 6), (4, vec![6], 6)] {
            let config = Config { max_team_size: cap, ..Config::default() };
            assert_eq!(config.offer(), SizeOffer { team_sizes, team_default, ffa: ffa.clone() }, "cap {cap}");
        }
    }

    /// On every map of two teams offered against bots a choice's size is read as it was before
    /// sizes knew their sides: the same sizes taken, each a side's players, at every cap; and a
    /// free-for-all's map reads Free for All's sizes in all, whatever the cap.
    #[test]
    fn a_choice_on_an_offered_map_takes_the_sizes_of_its_sides() {
        for cap in [4, 6, 8, 10, 20] {
            let config = Config { max_team_size: cap, ..Config::default() };
            let offer = config.offer();
            let sizes = config.sizes();
            for map in offered_maps() {
                for n in 0..=u8::MAX {
                    let size = match map.mode.sides() {
                        Sides::Teams => sizes.contains(&n).then_some(RoomSize::ASide(n)),
                        Sides::Own => [8, 10].contains(&n).then_some(RoomSize::InAll(n)),
                    };
                    assert_eq!(RoomSize::parse(map.mode.sides(), n, &offer), size, "{n} on {}", map.id);
                }
            }
        }
    }

    fn free_for_all(open: twist::OpenPlay) -> MatchMap {
        let map = maps::playable_in(maps::GameMode::FreeForAll).find(|map| map.open_play == open).expect("such a map");
        MatchMap::of(map.id).expect("it is playable")
    }

    /// What a room of the level may deal on the map: what the table offers, every version being in it.
    fn every_version(map: MatchMap, max_level: u8) -> Vec<Pick> {
        twist::choices(map, max_level).map(|(pick, _)| pick).collect()
    }

    /// The menu lists what an open room of the player's equipment level deals on the map, in the wiki's order, Roulette
    /// once (its bands share one name). The test data has no map of Catch the Battery's or Arms Race's own.
    #[test]
    fn the_menu_lists_a_free_for_alls_versions_as_the_rooms_of_the_players_level_deal_them() {
        use twist::{OpenPlay, Twist};
        assert_eq!([0, 6, 7, 10, 11, 15].map(room_level), [6, 6, 10, 10, 15, 15]);
        let numbers = |open, gear| {
            let map = free_for_all(open);
            let listed = menu_versions(&every_version(map, room_level(gear)), room_level(gear));
            listed.into_iter().map(LobbyMode::number).collect::<Vec<_>>()
        };
        assert_eq!(numbers(OpenPlay::Any, 0), [8, 9, 14, 18, 10, 11]);
        assert_eq!(numbers(OpenPlay::Any, 7), [8, 9, 15, 18, 10, 11]);
        assert_eq!(numbers(OpenPlay::Any, 15), [8, 9, 16, 18, 10, 11]);
        assert_eq!(numbers(OpenPlay::Twisted, 15), [9, 16, 18, 10, 11]);
        assert_eq!(numbers(OpenPlay::Only(Twist::Racket), 15), [9]);
        assert!(menu_versions(&[], 15).is_empty());
    }

    /// The rows: an offered map of two teams is its own mode's, a free-for-all's all its versions', and one the bots have
    /// no project for has none.
    #[test]
    fn every_offered_map_has_its_row() {
        for map in menu_maps().filter(|map| map.mode().sides() == Sides::Teams) {
            assert_eq!(menu_plays(map, 15), Some(PvbPlays::Teams(map.mode())), "{}", map.map().id);
        }
        let mut offered = 0;
        for map in maps::playable_in(maps::GameMode::FreeForAll).filter_map(|map| MatchMap::of(map.id)) {
            let versions = MAPS.contains(&map.map().id).then(|| {
                offered += 1;
                PvbPlays::Versions(menu_versions(&every_version(map, 15), 15))
            });
            assert_eq!(menu_plays(map, 15), versions, "{}", map.map().id);
        }
        assert!(offered > 0);
    }

    /// A choice plays the version it names, armed for the player's level; one that names none, an older menu's, the
    /// map's plain mode; and never what the map's row does not have.
    #[test]
    fn a_choice_plays_the_version_it_names() {
        use twist::{OpenPlay, Twist};
        let mut roll = 0;
        let mut below = |bound: usize| {
            roll += 7;
            roll % bound
        };
        for gear in [0, 7, 15] {
            let level = room_level(gear);
            for open in [OpenPlay::Any, OpenPlay::Twisted, OpenPlay::Only(Twist::Racket)] {
                let map = free_for_all(open);
                let offered = every_version(map, level);
                let listed = menu_versions(&offered, level);
                for mode in LobbyMode::ALL {
                    let played = chosen(map, Some(mode), &offered, level, &mut below);
                    let named = listed.iter().any(|each| each.pick() == mode.pick());
                    assert_eq!(played.is_some(), named, "{mode:?} on {open:?}, level {level}");
                    if let Some(played) = played {
                        let made = LobbyMode::of_number(played.lobby_number()).unwrap();
                        assert_eq!((made.pick(), played.match_map()), (mode.pick(), map), "{mode:?}");
                    }
                }
                let as_it_is = chosen(map, None, &offered, level, &mut below);
                assert_eq!(as_it_is, (open == OpenPlay::Any).then(|| Played::plain(map)), "{open:?}");
                assert_eq!(chosen(map, Some(LobbyMode::Racket), &[], level, &mut below), None, "not offered");
            }
        }
        // A map of two teams: its own mode, named or not, and no other.
        let teams = MatchMap::of(DEFAULT_MAP).unwrap();
        for mode in std::iter::once(None).chain(LobbyMode::ALL.map(Some)) {
            let own = mode.is_none_or(|mode| mode == LobbyMode::Plain(maps::GameMode::Batteries));
            let played = chosen(teams, mode, &[], 15, &mut |_| panic!("a roll"));
            assert_eq!(played, own.then(|| Played::plain(teams)), "{mode:?}");
        }
    }

    /// A choice whose map lost its bots' files goes to a map of its own sides that offers its version, with its size, and
    /// nowhere else: a free-for-all's never to a map of two teams, nor to a free-for-all map without its version, though
    /// they have their files; and a choice for two teams never to a free-for-all's map.
    #[test]
    fn a_choice_moves_only_to_a_map_of_its_sides_that_offers_its_version() {
        use twist::{OpenPlay, Twist};
        let level = 15;
        let [any, racket_alone, twisted] =
            [OpenPlay::Any, OpenPlay::Only(Twist::Racket), OpenPlay::Twisted].map(free_for_all);
        let teams = MatchMap::of(DEFAULT_MAP).unwrap();
        // The map gone is `choice`'s own; the others in the menu's order, the map of two teams first.
        let moved = |choice: Choice, ready: &[MatchMap]| {
            let own = choice.played.map().id;
            let maps = [teams, any, racket_alone, twisted].into_iter();
            let there = |map: &MapMode| map.id != own && ready.iter().any(|each| each.map().id == map.id);
            elsewhere(choice, maps, |map| every_version(map, level), there, level, &mut |_| 0)
        };
        let every = [teams, any, racket_alone, twisted];
        let size = RoomSize::InAll(10);
        for mode in menu_versions(&every_version(any, level), level) {
            let pick = mode.pick().unwrap();
            let played = twist::play(any, level, pick, &mut |_| 0).unwrap();
            let choice = Choice { size, played };
            // Racket on the map that plays it alone, a twist on the map of twists, the plain mode on neither.
            let to = match pick {
                Pick::Plain => None,
                Pick::Racket => Some(racket_alone),
                _ => Some(twisted),
            };
            let there = moved(choice, &every);
            assert_eq!(there.map(|choice| (choice.size, choice.played.match_map())), to.map(|map| (size, map)), "{mode:?}");
            let made = there.map(|choice| LobbyMode::of(choice.played.mode(), choice.played.armed()).pick());
            assert_eq!(made, to.map(|_| Some(pick)), "{mode:?}");
            assert_eq!(moved(choice, &[teams]), None, "{mode:?}");
            assert_eq!(moved(choice, &[]), None, "{mode:?}");
        }
        let choice = Choice { size: RoomSize::ASide(8), played: Played::plain(teams) };
        assert_eq!(moved(choice, &every), None, "no free-for-all's map for two teams");
        let school = MatchMap::of(MapId::new(67)).unwrap();
        let choice = Choice { played: Played::plain(school), ..choice };
        assert_eq!(moved(choice, &every), Some(Choice { played: Played::plain(teams), ..choice }));
    }

    #[test]
    fn the_settings_read_as_documented() {
        let config = Config::default();
        assert!(config.enabled, "on unless SRP_PVB says off");
        assert_eq!(
            (config.max_gear, config.max_matches),
            (rules().pvb.max_gear, 5)
        );
        assert!(config.bot_maps.is_empty());
    }

    /// Compare fresh dumps from the same resources, for every project that
    /// shares another's files, offered or not yet. Every pair must match
    /// apart from its project name or have both complete dumps reviewed.
    /// Any change to either side of an exception requires another review.
    #[test]
    #[ignore = "run alone with matching SRP_GAME_DATA and SRP_BOT_PROJECT_DUMPS"]
    fn shared_projects_have_only_reviewed_differences() {
        survarium::v026g::game_data::init().unwrap();
        let dir = std::path::PathBuf::from(std::env::var_os("SRP_BOT_PROJECT_DUMPS").unwrap());
        let load = |project: &str| {
            let map = mapdata::MapData::read(&dir.join(mapdata::format::file_name(project))).unwrap();
            assert_eq!(map.project, project);
            map
        };
        let mut checked = std::collections::HashSet::new();
        let mut differences = Vec::new();
        for map in maps::playable() {
            let source = bot_project(map);
            if source != map.project && checked.insert(map.project) {
                let mut variant = load(map.project);
                variant.project = source.to_owned();
                let original = load(source).to_bytes();
                let actual = variant.to_bytes();
                if original != actual {
                    let mut pair = mapdata::digest::Digest128::default();
                    pair.u64(original.len() as u64);
                    pair.bytes(&original);
                    pair.bytes(&actual);
                    differences.push(format!("{source}\t{}\t{:032x}", map.project, pair.finish()));
                }
            }
        }
        // The original 78 aliases, three evening projects on London 0.32, six weather variants on 0.42 and Free for
        // All's 16 on levels 1 to 8.
        assert_eq!(checked.len(), 103);
        differences.sort_unstable();
        let expected: Vec<_> = include_str!("bot-project-exceptions.tsv")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        assert_eq!(differences, expected, "review the changed projects before sharing their bot files");
    }

    /// Only the independent projects need files.
    #[test]
    fn the_bots_play_their_modes_maps_with_a_file() {
        let dir = std::env::temp_dir().join(format!("srp-bot-maps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for source in session::v026g::pvb::bot_projects() {
            std::fs::write(dir.join(mapdata::format::file_name(source)), b"").unwrap();
        }
        let found = bot_maps(maps::playable(), &dir);
        // Another layout is not theirs even if it has a file.
        let other = MapMode { project: "level_01/day_99", ..*maps::map_mode(DEFAULT_MAP).unwrap() };
        std::fs::write(dir.join(mapdata::format::file_name(other.project)), b"").unwrap();
        assert!(bot_maps([&other].into_iter(), &dir).is_empty());
        assert_eq!(bot_maps(offered_maps(), &dir), MAPS.as_slice());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.len(), MAPS.len());
        assert!(MAPS.iter().all(|id| found.contains(id)));
        // Nor is a map named that is not offered.
        let unoffered: Vec<_> = maps::all().iter().filter(|map| !MAPS.contains(&map.id)).map(|map| map.id).collect();
        assert!(!unoffered.is_empty());
        assert!(unoffered.iter().all(|id| !found.contains(id)));
        let config = Config {
            bot_maps: unoffered,
            ..Config::default()
        };
        assert!(config.bot_maps_ready(EVERYWHERE).is_empty());
        let disabled = Config {
            enabled: false,
            bot_maps: MAPS.to_vec(),
            ..Config::default()
        };
        assert!(disabled.bot_maps_ready(EVERYWHERE).is_empty());
        // Free for All where its project is a bots' one. Both variants of Batteries share its files.
        let of = |mode| maps::playable_in(mode).map(|map| map.id).collect::<Vec<MapId>>();
        let free_for_all = of(maps::GameMode::FreeForAll);
        assert!(free_for_all.iter().any(|id| found.contains(id)));
        assert!(free_for_all.iter().all(|id| found.contains(id) == MAPS.contains(id)));
        for mode in [maps::GameMode::Blackout, maps::GameMode::FactionWars] {
            let variants = of(mode);
            // Some London layouts have Batteries without a Blackout or Faction Wars twin.
            for variant in maps::playable_in(mode).filter(|map| found.contains(&map.id)) {
                let twin = maps::find(variant.level, variant.weather, maps::GameMode::Batteries).unwrap();
                assert!(found.contains(&twin.id));
                assert_eq!(bot_project(variant), bot_project(twin));
            }
            assert!(variants.iter().all(|id| found.contains(id) == MAPS.contains(id)));
        }
    }

    /// Rooms with bots hold every offered map whose files the match server named, and none before that. Offline such a room
    /// is the one way to a bots' match.
    #[test]
    fn rooms_with_bots_hold_the_maps_the_match_server_has_the_files_of() {
        let dir = std::env::temp_dir().join(format!("srp-bot-rooms-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let names = ["grid", "sight", "tactics"].map(|name| format!("{name}-0.bin"));
        for name in &names {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let project = bot_project(maps::map_mode(DEFAULT_MAP).unwrap());
        let built = BuiltMaps { dir: Some(dir.clone()), files: vec![(project.to_owned(), Ok(names))] };
        let config = Config::default();
        assert!(config.bot_maps_ready(EVERYWHERE).is_empty());
        let ready = config.with_built(built).bot_maps_ready(EVERYWHERE);
        std::fs::remove_dir_all(&dir).unwrap();
        let expected: Vec<MapId> = offered_maps().filter(|map| bot_project(map) == project).map(|map| map.id).collect();
        assert!(expected.contains(&DEFAULT_MAP));
        assert_eq!(ready, expected);
    }

    /// Only listed timed batteries layouts can be played with bots, even with files for all of them.
    #[test]
    fn the_bots_play_the_offered_timed_batteries_maps() {
        assert!(bots_play(maps::GameMode::TimedBatteries));
        let timed: Vec<&MapMode> = maps::playable_in(maps::GameMode::TimedBatteries).collect();
        let offered: Vec<MapId> = timed.iter().map(|map| map.id).filter(|id| MAPS.contains(id)).collect();
        let expected: Vec<_> = timed.iter().filter(|map| {
            (1..=8).contains(&map.level) || matches!(map.project.split_once('/'),
                Some(("v032a_level_09" | "v044a_level_09", _)))
        }).map(|map| map.id).collect();
        assert_eq!(offered, expected);
        assert!(offered.len() > 8, "the evening and rain maps too");
        let dir = std::env::temp_dir().join(format!("srp-bot-maps-timed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for map in &timed {
            std::fs::write(dir.join(mapdata::format::file_name(map.project)), b"").unwrap();
        }
        let found = bot_maps(timed.iter().copied(), &dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, offered);
        let config = Config {
            bot_maps: timed.iter().map(|map| map.id).collect(),
            ..Config::default()
        };
        assert_eq!(config.bot_maps_ready(EVERYWHERE), offered);
    }

    /// Freeze Tag is none of the bots' modes: a map of it with a bots' map
    /// file is still not theirs. Research and Artifact Hunt are, since they play them.
    #[test]
    fn the_bots_play_artefact_hunt_and_no_freeze_tag() {
        let dir = std::env::temp_dir().join(format!("srp-bot-maps-freeze-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tdm = offered_maps()
            .find(|map| map.mode == maps::GameMode::TeamDeathmatch)
            .unwrap();
        std::fs::write(dir.join(mapdata::format::file_name(tdm.project)), b"").unwrap();
        let freeze = MapMode {
            mode: maps::GameMode::FreezeTag,
            ..*tdm
        };
        let found = bot_maps([tdm, &freeze].into_iter(), &dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, [tdm.id]);
        assert!(bots_play(maps::GameMode::Research) && bots_play(maps::GameMode::ArtefactHunt));
        assert!(!bots_play(maps::GameMode::FreezeTag));
    }

    /// The rusher kit setting: the owner's kits (`alt` at 9-10, `smg` at 13-15, the top players' respirator) unless set, `control`
    /// for the old table, one word for both tiers, or the per-tier form the RK sweep's pick is given in.
    #[test]
    fn the_rusher_kit_setting_is_the_owners_unless_set_and_reads_a_kit_a_tier() {
        use survarium::v026g::loadouts::{BotTier, Masks, RusherKit};
        let owners = RusherKits::owners();
        assert_eq!((owners.of(BotTier::Mid), owners.of(BotTier::High), owners.masks), (RusherKit::Alt, RusherKit::Smg, Masks::TopPlayers));
        assert_eq!(Config::default().rusher_kits, owners);
        assert_eq!(parse_rusher_kits(""), Ok(owners));
        assert_eq!(parse_rusher_kits("  "), Ok(owners));
        let off = RusherKits::both(RusherKit::Control);
        assert_eq!(parse_rusher_kits("control"), Ok(off));
        let picked = parse_rusher_kits("9-10=alt,13-15=smg").unwrap();
        assert_eq!(picked.of(BotTier::Mid), RusherKit::Alt);
        assert_eq!(picked.of(BotTier::High), RusherKit::Smg);
        assert_eq!(picked.of(BotTier::Low), RusherKit::Control);
        assert_eq!(
            parse_rusher_kits(" 9-10 = alt , 13-15 = smg "),
            Ok(picked),
            "spaces around the words are let"
        );
        let one_tier = parse_rusher_kits("13-15=smg").unwrap();
        assert_eq!(one_tier.of(BotTier::Mid), RusherKit::Control);
        assert_eq!(one_tier.of(BotTier::High), RusherKit::Smg);
        assert!(parse_rusher_kits("9-10=nope").is_err());
        // [A267] The bench's calibration kits are refused.
        assert!(parse_rusher_kits("mg").is_err());
        assert!(parse_rusher_kits("13-15=pistol").is_err());
    }
}
