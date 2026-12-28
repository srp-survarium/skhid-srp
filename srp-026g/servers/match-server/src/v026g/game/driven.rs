//! The match server's own bots (`MatchPlayer::driven`, `SRP_SERVER_BOTS`):
//! places with no client (`docs/notes/player_bots.md` §6).
//!
//! A real client simulates every player from the inputs relayed to it,
//! and a relayed input is applied unchecked (`player_bots.md` §1). So the
//! server enters such a place itself (0xE9, as `finish_sync` does for a
//! client) and relays inputs it makes up for it, with nothing to receive:
//! - it enters once a real client simulates and the match has a clock,
//!   [`ROSTER_LEAD_MS`] ahead, so the 0xE9 reaches that client before its
//!   tick, as a second player's does; a client that starts later gets the
//!   entry and the inputs from the history, as it gets anyone's;
//! - its inputs are one a tick at most, on the grid, 50 to 100 ms ahead of
//!   the match clock, so never late, moved or dropped; each is relayed and
//!   kept in the history as a client's is (`Game::input`, from the relay
//!   on);
//! - it is no witness of the world (`Game::is_bot`): no reports, no
//!   uploads, never counted among the clients that agree;
//! - it never times out. A late joiner in the standing BOT room may replace it.
//!   A match with only bots in it is over after [`BOTS_ALONE`] (`check_bots_alone`).
//!
//! Where its inputs come from:
//! - with `SRP_MAPDATA_DIR` ([`Walkers`]): `super::super::bots`, bots that
//!   play (`bots/mod.rs`). They get every player's inputs as relayed
//!   ([`Game::observe_input`]), and the bodies, statistics and batteries of
//!   the worlds the match trusts ([`Game::observe_driven`]); while they
//!   play the clients are asked for a world every `timing.pvb_world` (2 s; `SRP_PVB_WORLD_MS`), and
//!   every [`WAITING_REFRESH`] while one waits to see its body (just
//!   entered, or dead). Until the map's walk grid is built (18 to 47 s on a PC with today's grid rules, a read of its
//!   pre-built files 1.4 to 2.4 s: `release/build-bot-maps`; on a thread of its own) they do not enter, so the clients'
//!   countdown can wait for them ([`MapWait`], [`MapHold`]). If the map has no file they run
//!   the stage 0 script instead. `SRP_BOT_TUNING` (a JSON merge patch over
//!   the defaults, read once when the server starts: a file it cannot use stops the server) changes their numbers; `SRP_BOT_TRACE_DIR` keeps
//!   their decisions (`SRP_BOT_TRACE_MAX_MB` of them); `bot-routes.json` in
//!   the mapdata folder, or the file `SRP_BOT_ROUTES` names (a JSON file,
//!   private: made from the players' saved worlds; empty or `off`: none),
//!   gives them the routes humans took (`bots/routes.rs`);
//! - without it, the stage 0 script (`super::super::drive`);
//! - in a shooting range (`MatchKind::ShootingRange`), whatever the settings: its targets
//!   (`super::super::range_targets`), which stand, crouch and walk their stations and do
//!   nothing else; such a match has no script ([`PlaceDriver::Target`]) and no fighting bot;
//! - in a mission (`MatchKind::Mission`): its people enter where its story has them. With its map's data the bots play them
//!   (`super::super::missions::bots`), and on a server with no maps folder they stand ([`PlaceDriver::Body`]). Until the map
//!   is read nobody is in the match, its player neither: its clock, its story and its people begin together. A map that the
//!   folder cannot give makes no match ([`MapWait::MissionOpens`]).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use mapdata::{Vec3, World};
use ::mission::Drawn;
use ::mission::cast::Changed;
use session::v026g::match_kind::ServerPlaces;
use survarium::v026g::arms_race::{Gun as RungGun, Ladder};
use survarium::v026g::match_msgs::snapshot::{Battery, Decoded};
use survarium::v026g::match_msgs::players::ItemLeft;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use weapon_pickup::{Recipe, WeaponSlot};

use super::*;
use crate::v026g::bots::Kind;
use crate::v026g::bots::body::{Carried, Fix};
use crate::v026g::bots::guns::{ArmError, first_kit, on_rung, picked_rung};
use crate::v026g::bots::legs::LegDamage;
use crate::v026g::bots::hazards::Marking;
use crate::v026g::bots::maps::{MapState, Maps};
use crate::v026g::bots::motor::Hurt;
use crate::v026g::bots::objective::ModeRules;
use crate::v026g::bots::reflex::WeaponKind;
use crate::v026g::bots::grass::{self, Grass};
use crate::v026g::bots::leaves::{self, Leaves, Plants};
use crate::v026g::bots::live_grenades::{Player, Throws};
use crate::v026g::bots::routes::{self, RouteTable};
use crate::v026g::bots::shot_reach;
use crate::v026g::bots::side::{Relations, Scope, Side, Treated};
use crate::v026g::bots::switch_log;
use crate::v026g::bots::tactics::TacticsBase;
use crate::v026g::bots::trace::Trace;
use crate::v026g::bots::view::{ArtefactOnMap, BatteryState, Clock, HuntArtefact, KnownEnd, MatchTime, RoundShown, WorldFacts};
use crate::v026g::bots::{Bots, Note, Seated};
use crate::v026g::drive::{self, Drive};
use crate::v026g::missions::{self, MenInPlaces};
use crate::v026g::shown::{Body, Shown};
use crate::v026g::registry::{BotIdentity, Equipment};

/// While the bots play, a world as often as the settings' `timing.pvb_world` (`SRP_PVB_WORLD_MS`, 2 s unless set;
/// the clients' upload: two of them, 30 to 60 KB each [LIKELY, the worlds saved]). While a bot waits to see its
/// body, at least this often.
const WAITING_REFRESH: Duration = Duration::from_secs(1);

/// While a man calls on a radio, at least this often: the players read that he calls, and only a world says that they have
/// killed him.
pub(crate) const CALLING_REFRESH: Duration = Duration::from_millis(500);

/// The period of the server's world requests with these bots in the match: `every` (the match's own, `timing.refresh` or
/// the starved hashes'), at most `playing` (`timing.pvb_world`) while bots play, at most [`WAITING_REFRESH`] while one
/// waits to see its body ([`Bots::need_world`]) and at most [`CALLING_REFRESH`] while one calls ([`Bots::callers`]). The bench asks its worlds on this rule too (`bots/tests/bench.rs`).
pub(crate) fn world_period(bots: &Bots, every: Duration, playing: Duration) -> Duration {
    if !bots.callers().is_empty() {
        every.min(CALLING_REFRESH).min(playing)
    } else if bots.need_world() {
        every.min(WAITING_REFRESH).min(playing)
    } else if bots.any() {
        every.min(playing)
    } else {
        every
    }
}

/// [owner-14 row 1] The bots' places wait this long at most for their map before they enter anyway, from when a client
/// first simulates. The clients start the countdown once `floor(0.8 x N)` of the N places entered (`start.rs`), so while
/// the bots wait the countdown waits ("Awaiting other players"); after the cap they enter and stand until the map is
/// built, as before. The owner's 14 matches (2026-11-08): 9 built their map in the match, 18-47 s on a PC, against the 20 s
/// countdown, and every bot stood 8-26 s after play began; the players' host is slower (one core). 60 s is the report's
/// proposal (GUESS: one countdown and a half; the clients' own wait for missing players is 5 minutes). A mission has nothing to
/// play without its map: no time limit ends its wait, only a read that fails.
pub(super) const MAP_HOLD_CAP: Duration = Duration::from_secs(60);

/// While a mission waits for its map, its log says so this often.
const MAP_WAIT_LINE_EVERY: Duration = Duration::from_secs(15);

/// A room's match whose bots make room for newcomers can start with one human. Even a slow map must finish loading
/// before the bots spawn. Dedicated PvB retains its countdown and time limit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MapWait {
    EnterNow,
    BeforeCountdown,
    UntilLoaded,
    /// A mission: it has no countdown, so its player is held outside it with its people.
    MissionOpens,
}

/// Whether the bots' entry waits for their map ([`MAP_HOLD_CAP`]): one state a match, one transition ([`MapHold::poll`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapHold {
    /// No client simulates yet: nobody enters.
    NotYet,
    /// The bots have no map yet: their places do not enter, since then. A mission's next log line about it is due at
    /// `line_due`.
    Holding { since: Instant, line_due: Instant },
    /// They enter: their map was ready (or will never be), the countdown began without them, or the cap passed.
    Released,
    /// A mission whose map cannot be read: nobody enters it, and it is not made.
    GivenUp,
}

/// How the bots' map stands, as a hold asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapRead {
    Reading,
    Read,
    /// The server has no such map to read: it will never come.
    Never,
}

/// Why a hold ended, for the log ([`MapHold::poll`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HoldEnd {
    /// Their map is ready, or the map has none (the stage 0 script).
    Ready,
    /// The countdown began with the players alone (they make the clients' number).
    NotTheirs,
    /// [`MAP_HOLD_CAP`] passed.
    Cap,
}

/// What a poll of the hold did, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HoldStep {
    Began,
    /// A mission still waits, and a line about it is due.
    Waits { after: Duration },
    Ended { after: Duration, why: HoldEnd },
    /// [`MapHold::GivenUp`].
    GaveUp { after: Duration },
}

impl MapHold {
    /// With a client simulating: release when the map is read, or when it never will be and the match can go on without it. A
    /// mission cannot: it waits for as long as the map is being read, and its hold is given up when the map cannot be.
    fn poll(self, now: Instant, map: MapRead, wait: MapWait) -> (Self, Option<HoldStep>) {
        let ready = map != MapRead::Reading;
        let end = |since: Instant, why| (Self::Released, Some(HoldStep::Ended { after: now.saturating_duration_since(since), why }));
        let over = |since: Instant| now.saturating_duration_since(since) >= MAP_HOLD_CAP;
        let is_mission = wait == MapWait::MissionOpens;
        let is_lost = is_mission && map == MapRead::Never;
        let give_up = |since: Instant| (Self::GivenUp, Some(HoldStep::GaveUp { after: now.saturating_duration_since(since) }));
        match self {
            Self::Released | Self::GivenUp => (self, None),
            Self::NotYet if is_lost => give_up(now),
            Self::Holding { since, .. } if is_lost => give_up(since),
            Self::NotYet if ready || wait == MapWait::EnterNow => (Self::Released, None),
            Self::NotYet => (Self::Holding { since: now, line_due: now + MAP_WAIT_LINE_EVERY }, Some(HoldStep::Began)),
            Self::Holding { since, .. } if ready => end(since, HoldEnd::Ready),
            Self::Holding { since, .. } if wait == MapWait::EnterNow => end(since, HoldEnd::NotTheirs),
            Self::Holding { since, .. } if wait == MapWait::BeforeCountdown && over(since) => end(since, HoldEnd::Cap),
            Self::Holding { since, line_due } if is_mission && now >= line_due => (
                Self::Holding { since, line_due: line_due + MAP_WAIT_LINE_EVERY },
                Some(HoldStep::Waits { after: now.saturating_duration_since(since) }),
            ),
            Self::Holding { .. } => (self, None),
        }
    }

    /// Whether the bots' places may enter.
    pub(super) fn released(self) -> bool {
        self == Self::Released
    }
}

/// [A331] What a place's speed candidates were worked out for (`bot_skills::profile_kit_speeds`).
#[derive(Clone, Copy, PartialEq, Eq)]
struct SpeedKit {
    kit: u8,
    hands_slot: Option<u8>,
    /// Arms Race's rung whose gun is in the hands slot; `None`: the slot's own gun.
    rung: Option<RungGun>,
}

/// The bots of a match and their map.
pub(super) struct Walkers {
    pub(super) bots: Bots,
    /// The worlds name the kit each place is in (`AvoidTuning::kit_in_use`).
    kit_in_use: bool,
    /// [A331] What each place's speed candidates were last sent for, by place; none: not sent (no profile, or the measured level).
    speed_kits: Vec<Option<SpeedKit>>,
    /// The kit each place's zone armour was last worked out for (`zone_armour_of`): its first until a world names the
    /// kit in use (`Supplies::kit`), as the client prices the live kit.
    armour_kits: Vec<u8>,
    /// [Gap 6] The kit and the hands slot each place's weapon kind and shot reach were last worked out for (`weapon_of`,
    /// `shot_reach::of_profile`): slot 7 of its first kit until a world names the weapon in hands (`combat.weapon_in_hands`); none
    /// with the switch off.
    held_weapons: Vec<Option<(u8, u8, Option<Recipe>)>>,
    /// [Gap 6] Each place's gun picked into its hands slot (client patch 85: the pick's recipe, the donor's profile kit
    /// slot), as the last trusted world's pickup record showed it; `None`: the slot's own gun.
    picked: Vec<Option<Recipe>>,
    /// `FireTuning::weapon_class_by_data`, as the kinds were first worked out with it.
    weapon_by_data: bool,
    maps: Arc<Maps>,
    project: &'static str,
    /// Timed batteries: what the game's draw of the stations in play reads (`mapdata::stations::draw`): the match id the
    /// games are given (`registry::static_id`), the stations in play and the batteries; drawn once the map is loaded.
    station_draw: Option<StationDrawInputs>,
    /// Timed batteries: all the batteries the mode has (the map's `victory_items_count`), for the bots' battery clock
    /// ([`world_facts`]); none in other modes.
    timed_batteries: Option<u32>,
    /// Research: the rule's parameters of the map (`MapMode::research`), to show the bots the units as the HUD does
    /// ([`world_facts`]); none in other modes.
    research: Option<&'static research_rule::Params>,
    /// Catch the Artifact: the rule's parameters of the map (`MapMode::catch_battery`), to show the bots the artefact as the HUD
    /// does ([`world_facts`]); none in other modes.
    catch: Option<&'static survarium::v026g::catch_battery::Params>,
    /// Artifact Hunt: the rule's parameters of the map (`MapMode::artefact_hunt`), to show the bots its rounds and its artefact as the HUD
    /// does ([`HuntWorld`]); none in other modes.
    hunt: Option<&'static artefact_hunt_rule::Params>,
    /// Held once built, so the store may drop it while the match runs.
    world: Option<Arc<World>>,
    /// The bots' tactics being built on a thread of their own (0.4-0.8 s
    /// on the host for a big map, which the match loop, the server's one
    /// thread, must not wait for).
    tactics: Option<Receiver<Arc<TacticsBase>>>,
    /// The map has no walk grid: the stage 0 script drives them.
    absent: bool,
    /// Since when the map waits for room in the store
    /// ([`MapState::Waiting`]), for the log.
    waiting: Option<std::time::Instant>,
    /// Players wait for the map before their match begins: a mission's.
    is_awaited: bool,
    /// The roster events handed to the bots so far.
    events_seen: usize,
    /// Whether their entry waits for their map ([`MAP_HOLD_CAP`]).
    hold: MapHold,
    /// TEST ONLY: how the map is handed to the bots ([`Handover`]).
    #[cfg(test)]
    handover: Handover,
}

/// Timed batteries: the inputs of the stations' draw ([`Walkers::station_draw`]).
#[derive(Clone, Copy, Debug)]
struct StationDrawInputs {
    match_id: u32,
    count: u32,
    batteries: usize,
}

/// TEST ONLY: how the bots' map is handed to them in [`Walkers::world`].
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handover {
    /// As in the server: once it is built.
    Now,
    /// Not yet: the bots stay map-less (their entry held by [`MapHold`]).
    Held,
    /// Once built, and the poll that hands it over takes this much longer (a slow `tactics_ready`, as a big map's on
    /// the server's one thread).
    Slow(Duration),
}

impl Walkers {
    /// With `SRP_MAPDATA_DIR` and a server's bot in the match; the map's
    /// build starts now, with the tuning the server was started on. The bots
    /// run on the tuning taken now (`SRP_BOT_TUNING` read again, with the
    /// admin page's changes: [`crate::v026g::bots::tuning::LiveTuning::for_match`]).
    pub(super) fn new(formed: &Formed, settings: &Settings) -> Option<Self> {
        // No bot: no map load, no map hold.
        if formed.kind.server_places() == ServerPlaces::Targets {
            return None;
        }
        let maps = settings.maps.clone()?;
        let driven: Vec<bool> = formed.places.iter().map(|place| place.driven).collect();
        if !driven.iter().any(|&driven| driven) {
            return None;
        }
        let id = formed.match_id;
        let rules = match ModeRules::of(formed.played.map()) {
            Ok(rules) => rules,
            Err(error) => {
                log::warn!("Match {id:#x}: no bots: {error}");
                return None;
            }
        };
        let shape = rules.mode().shape();
        let sides: Result<Vec<Side>, _> =
            formed.places.iter().enumerate().map(|(index, place)| Side::of(shape, index, place.team)).collect();
        let sides = match sides {
            Ok(sides) => sides,
            Err(error) => {
                log::error!("Match {id:#x}: no bots: {error}");
                return None;
            }
        };
        // `later`: those whose men may all come later, in the bodies of others.
        let (scopes, later, relations) = match &formed.beyond {
            Beyond::Mission { drawn, men_at_start: men, .. } => {
                let groups = missions::bots::groups(&drawn.cast).into_iter().map(|group| missions::bots::scope_of(&drawn.cast, group));
                let relations = missions::bots::relations(&drawn.cast, &Changed::new());
                (missions::bots::scopes(&drawn.cast, men, &sides), groups.collect(), relations)
            }
            Beyond::Plain | Beyond::Range(_) => (sides.into_iter().map(Scope::whole).collect(), Vec::new(), Relations::default()),
        };
        let loaded = settings.bot_tuning.for_match();
        let tuning = loaded.tuning().clone();
        let hash = tuning.hash();
        let trace = match std::env::var_os("SRP_BOT_TRACE_DIR").filter(|dir| !dir.is_empty()) {
            Some(dir) => {
                let max_mb = crate::v026g::parse_number(
                    "SRP_BOT_TRACE_MAX_MB",
                    std::env::var("SRP_BOT_TRACE_MAX_MB").ok().as_deref(),
                    crate::v026g::bots::trace::DEFAULT_MAX_MB,
                );
                Trace::open(dir.as_ref(), id, hash, u64::from(max_mb) << 20)
            }
            None => Trace::none(hash),
        };
        log::info!("Match {id:#x}: the bots run on tuning {hash:08x}");
        // What is on and off, and the data it runs on: one block per match (the report's lines), never per tick.
        for line in tuning.switch_report().lines() {
            log::info!("Match {id:#x}: {line}");
        }
        log::info!(
            "Match {id:#x}: {}",
            switch_log::data_files(
                &loaded.data_line(),
                std::env::var_os("SRP_BOT_ROUTES").as_deref(),
                std::env::var_os("SRP_BOT_LEAVES").as_deref(),
                std::env::var_os("SRP_BOT_GRASS").as_deref(),
                maps.dir(),
            )
        );
        log::info!("Match {id:#x}: {}", switch_log::env_switches());
        let project = session::v026g::pvb::bot_project(formed.played.map());
        // A mission's players wait outside it for this map.
        let is_awaited = formed.beyond.mission().is_some();
        if is_awaited {
            maps.get_awaited(project);
        } else {
            maps.request(project);
        }
        let identities: Vec<Option<BotIdentity>> = formed.places.iter().map(|place| place.bot_identity).collect();
        log::info!(
            "Match {id:#x}: the bots' roles by place {:?}, equipment {:?}",
            identities.iter().map(|bot| bot.map(|bot| bot.role.name())).collect::<Vec<_>>(),
            identities
                .iter()
                .map(|bot| bot.map(|BotIdentity { equipment, .. }| {
                    format!("{} {}", equipment.tier.name(), equipment.rusher.name())
                }))
                .collect::<Vec<_>>()
        );
        let weapons = formed
            .profiles
            .iter()
            .map(|profile| weapon_of(profile, true))
            .collect();
        let throws = formed
            .profiles
            .iter()
            .zip(&driven)
            .map(|(profile, &driven)| Throws::of_profile(profile, Player::of(driven), true))
            .collect();
        let pantries = formed.profiles.iter().map(crate::v026g::bots::stock::Pantry::of_profile).collect();
        // Each place with the kit its first life is in, until a world names the kit in use.
        let first_kits = || formed.profiles.iter().map(|profile| (profile, start_kit(profile)));
        let reach = first_kits().map(|(profile, kit)| shot_reach::of_profile(profile, kit, 7)).collect();
        // [FT1] Each place's weapon 1 and its ammunition (`reflex::EnemyShot`), until a world shows the hands'.
        let enemy_shots: Vec<_> =
            first_kits().map(|(profile, kit)| crate::v026g::bots::reflex::EnemyShot::of_profile(profile, kit, 7)).collect();
        let held_weapons = first_kits().map(|(_, kit)| Some((kit as u8, 7u8, None))).collect();
        let picked = vec![None; formed.profiles.len()];
        let armours: Vec<_> = first_kits().map(|(profile, kit)| zone_armour_of(profile, kit)).collect();
        let armour_kits = first_kits().map(|(_, kit)| kit as u8).collect();
        // The bodies' speed by their first kit's skills and weight, until a
        // world shows a life's own.
        let speed_levels: Vec<Option<f32>> =
            first_kits().map(|(profile, kit)| survarium::v026g::bot_skills::profile_movement_level(profile, kit)).collect();
        // [A331] The first kit's computed speed factor for each weapon in hands (and empty hands), until a world names the kit in use.
        let kit_speeds: Vec<Option<survarium::v026g::bot_skills::KitSpeeds>> =
            first_kits().map(|(profile, kit)| survarium::v026g::bot_skills::profile_kit_speeds(profile, kit)).collect();
        let speed_kits = first_kits()
            .zip(&kit_speeds)
            .map(|((_, kit), speeds)| speeds.as_ref().map(|_| SpeedKit { kit: kit as u8, hands_slot: None, rung: None }))
            .collect();
        let bots = Bots::new_with(
            id,
            rules,
            formed.played.map().level,
            &scopes,
            &driven,
            &identities,
            crate::v026g::bots::tuning::CrewTunings::new(tuning),
            trace,
        )
        .with_scopes(later)
        .with_container_teams(formed.played.map().container_teams)
        // [A241] The players' clients sway the bots' aimed automatic shots as their own.
        .with_client_sway(crate::v026g::bots::recoil::ClientSway::Live);
        // The kits the match issued, the ones the games were given; with a ladder its guns too, each for the rung a world shows them on.
        let bots = match bots.with_issued_kits(&identities, &formed.profiles, formed.equipment.ladder().as_ref()) {
            Ok(bots) => bots.with_twist(formed.played.armed()),
            Err((place, why)) => {
                log::error!("Match {id:#x}: no bots: place {place} cannot be armed: {why}");
                return None;
            }
        };
        Some(Self {
            bots,
            maps,
            project,
            station_draw: rules.items().and_then(|items| match items {
                crate::v026g::bots::objective::Spawns::Clock { stations, .. } => Some(StationDrawInputs {
                    match_id: crate::v026g::registry::static_id(id),
                    count: stations,
                    batteries: formed.played.map().victory_items_count as usize,
                }),
                crate::v026g::bots::objective::Spawns::AtStart => None,
            }),
            timed_batteries: rules.items().and_then(|items| match items {
                crate::v026g::bots::objective::Spawns::Clock { .. } => Some(formed.played.map().victory_items_count),
                crate::v026g::bots::objective::Spawns::AtStart => None,
            }),
            research: formed.played.map().research,
            catch: formed.played.map().catch_battery,
            hunt: formed.played.map().artefact_hunt,
            world: None,
            tactics: None,
            absent: false,
            waiting: None,
            is_awaited,
            events_seen: 0,
            hold: MapHold::NotYet,
            #[cfg(test)]
            handover: Handover::Now,
            kit_in_use: true,
            speed_kits,
            armour_kits,
            held_weapons,
            picked,
            weapon_by_data: true,
        })
        .map(|mut walkers| {
            walkers.bots.set_relations(relations);
            if let Beyond::Mission { drawn: mission, .. } = &formed.beyond {
                if let Err(why) = missions::bots::times(mission).and_then(|times| walkers.bots.keep_watch(&times)) {
                    log::error!("Match {id:#x}: the mission's people go by no alarm: {why}");
                }
                for (helper, helped, way, after_ms, hearing) in missions::bots::helpers(mission) {
                    walkers.bots.comes_to_help(helper, helped, way, after_ms, hearing);
                }
                for (scope, at) in missions::bots::bells(mission) {
                    walkers.bots.hang_the_bell(scope, at);
                }
                for (scope, ground) in missions::bots::quiet_grounds(mission) {
                    walkers.bots.leaves_outside_noises(scope, ground);
                }
                for (scope, home) in missions::bots::home_grounds(mission) {
                    walkers.bots.stays_home(scope, home);
                }
                for (side, at) in missions::bots::traps_that_spare(mission) {
                    walkers.bots.trap_spares(side, at);
                }
            }
            walkers.bots.set_weapons(weapons);
            walkers.bots.set_enemy_shots(enemy_shots);
            walkers.bots.set_throws(throws);
            walkers.bots.set_pantries(pantries);
            walkers.bots.set_shot_reach(reach);
            for (place, (profile, kit)) in first_kits().enumerate() {
                walkers.bots.set_slot_shot_reach_of(
                    place,
                    shot_reach::of_profile(profile, kit, 7),
                    shot_reach::of_profile(profile, kit, 10),
                );
            }
            // [Gap 13] The mode's plain respawn delay (`mode.parameters.respawn_time`, seconds).
            if let Some(ms) = rules.respawn_ms() {
                walkers.bots.set_plain_respawn_ms(ms);
            }
            // Research's units: their stands and watch spots are made with the map's load.
            walkers.bots.set_research_units(formed.played.map().research);
            // The mode's artefact: the stands at its places are made with the map's load too.
            walkers.bots.set_artefact_of(formed.played.map());
            // [Gap 8] The map's spawn protection.
            walkers.bots.set_spawn_protection(formed.played.map().spawn_protection);
            if formed.beyond.mission().is_some() {
                let players = formed.places.iter().enumerate().filter(|(_, place)| !place.driven);
                walkers.bots.protect_players(&players.map(|(index, _)| index).collect::<Vec<_>>(), mission_rule::BACK_SAFE_MS);
            }
            for (place, armour) in armours.into_iter().enumerate() {
                walkers.bots.set_zone_armour(place, armour);
            }
            // [crossing prewarm] Every kit's armour: the crossings a bot can ask all match are made at map load.
            for (place, profile) in formed.profiles.iter().enumerate() {
                walkers.bots.set_kit_armours(place, (0..profile.kits.len()).map(|kit| zone_armour_of(profile, kit)).collect());
                walkers.bots.set_speed_bonuses(place, kit_speed_bonuses(profile, start_kit(profile)));
                walkers.bots.set_quiet_steps(place, kit_quiet_steps(profile, start_kit(profile)));
            }
            walkers.bots.set_speed_levels(&speed_levels);
            for (place, speeds) in kit_speeds.into_iter().enumerate() {
                if let Some(speeds) = speeds {
                    walkers.bots.set_speed_candidates(place, speeds.candidates());
                    walkers.bots.set_none_speed_level(place, Some(speeds.none));
                }
            }
            // Play 17: the routes humans took (a private table; without it
            // the bots roam to the exits).
            let var = std::env::var_os("SRP_BOT_ROUTES");
            if let Some(table) = route_table(id, var.as_deref(), walkers.maps.dir()) {
                walkers.bots.set_routes(&table);
            }
            // A mission's lamps and fires, by which its men see at night.
            if let (Beyond::Mission { .. }, Some(dir)) = (&formed.beyond, walkers.maps.dir()) {
                walkers.bots.read_lamps(dir, project);
            }
            // What hides a man on the map: its plants' leaves and its grass (private files).
            let var = std::env::var_os("SRP_BOT_LEAVES");
            let plants = plants_of(id, project, var.as_deref(), walkers.maps.dir()).unwrap_or_default();
            let var = std::env::var_os("SRP_BOT_GRASS");
            let grass = grass_of(id, project, var.as_deref(), walkers.maps.dir()).unwrap_or_default();
            walkers.bots.set_leaves(Leaves::new(plants, grass));
            // The men behind what is told of every place: each is told with the kit in which he comes.
            if let Beyond::Mission { drawn, men_at_start, numbers, .. } = &formed.beyond {
                for man in 0..drawn.cast.men().len() {
                    // No step of the story has said anything yet, and the thing is in nobody's hands.
                    let treated = missions::bots::treated(drawn, man, &BTreeMap::new(), false);
                    if let Some(Err(why)) = walkers.seat(formed, drawn, men_at_start, man, numbers.kind(man), treated) {
                        log::error!("Match {id:#x}: the mission's man {man} cannot be armed: {why}");
                    }
                }
            }
            walkers
        })
    }

    /// This man of the mission has the body from now on that is his in `men`. Or why he cannot be armed. None: he has none.
    pub(super) fn seat(&mut self, formed: &Formed, mission: &Drawn, men: &MenInPlaces, man: usize, kind: Kind, treated: Treated) -> Option<Result<(), ArmError>> {
        let (place, outfit) = men.place_of(man).zip(men.outfit(man))?;
        let profile = &formed.profiles[place];
        let him = Seated {
            scope: missions::bots::scope_of(&mission.cast, mission.cast.men()[man].group),
            kind,
            treated,
            hides_gun: missions::hides_gun(&mission.cast.men()[man]),
            profile,
            identity: formed.places[place].bot_identity,
            kit: outfit,
            seed: formed.match_id ^ u32::try_from(man).expect("a mission has few men").rotate_left(16),
        };
        if let Err(why) = self.bots.seat(place, him) {
            return Some(Err(why));
        }
        self.bots.set_zone_armour(place, zone_armour_of(profile, outfit));
        self.bots.set_speed_bonuses(place, kit_speed_bonuses(profile, outfit));
        self.bots.set_quiet_steps(place, kit_quiet_steps(profile, outfit));
        self.armour_kits[place] = u8::try_from(outfit).expect("a profile has few kits");
        Some(Ok(()))
    }

    /// Where the map stands in the store; its load starts if none runs.
    fn read_map(&self) -> MapState {
        if self.is_awaited { self.maps.get_awaited(self.project) } else { self.maps.get(self.project) }
    }

    /// What a match that waits for its map waits for, for its log.
    fn waits_for(&self) -> String {
        if self.tactics.is_some() {
            return "its bots' tactics are being made".to_owned();
        }
        match self.read_map() {
            MapState::Waiting(why) => format!("no room for it yet: {why}"),
            _ => self.maps.reading(self.project).unwrap_or_else(|| "its read is about to start".to_owned()),
        }
    }

    /// The map's walk grid, once built, and the bots' tactics on it (built
    /// on a thread, handed to the bots once); `absent` set if there is
    /// none.
    fn world(&mut self, id: u32) -> Option<Arc<World>> {
        #[cfg(test)]
        if self.handover == Handover::Held {
            return self.world.clone();
        }
        if let Some(built) = self.tactics.as_ref() {
            match built.try_recv() {
                Ok(base) => {
                    self.tactics = None;
                    let floors = base.world.grid.len();
                    let summary = self.bots.tactics_ready(base);
                    log::info!(
                        "Match {id:#x}: the bots have the map {} ({floors} floors; {summary})",
                        self.project,
                    );
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    log::warn!(
                        "Match {id:#x}: the bots' tactics for {} were not built; the server's \
                         bots run the stage 0 script",
                        self.project
                    );
                    self.tactics = None;
                    self.absent = true;
                }
            }
        }
        if self.world.is_none() && !self.absent {
            match self.read_map() {
                MapState::Ready(base) => {
                    if let Some(since) = self.waiting.take() {
                        log::info!(
                            "Match {id:#x}: the bots' map {} is loaded, {:.0} s after it began to wait",
                            self.project,
                            since.elapsed().as_secs_f32()
                        );
                    }
                    let world = base.world.clone();
                    let marking = Marking::of(&self.bots.match_wide_tuning().hazard);
                    if marking.same(base.marking()) {
                        // The map's own tactics, shared by every match on it.
                        let floors = world.grid.len();
                        let summary = self.bots.tactics_ready(base);
                        log::info!(
                            "Match {id:#x}: the bots have the map {} ({floors} floors; {summary})",
                            self.project,
                        );
                    } else {
                        // Tuned to another marking: tactics of its own.
                        let (send, built) = std::sync::mpsc::channel();
                        let for_tactics = world.clone();
                        let spawned = std::thread::Builder::new()
                            .name(format!("bot tactics {id:#x}"))
                            .spawn(move || {
                                let started = std::time::Instant::now();
                                let base = Arc::new(TacticsBase::build(for_tactics, marking));
                                log::info!(
                                    "Match {id:#x}: the bots' tactics for {marking:?} built \
                                     in {:.2} s",
                                    started.elapsed().as_secs_f32()
                                );
                                let _ = send.send(base);
                            });
                        match spawned {
                            Ok(_) => self.tactics = Some(built),
                            Err(error) => {
                                log::warn!(
                                    "Match {id:#x}: can't start the bots' tactics build \
                                     ({error}); the server's bots run the stage 0 script"
                                );
                                self.absent = true;
                            }
                        }
                    }
                    // Timed batteries: the stations the minimap shows, by the games' own draw.
                    if let Some(inputs) = self.station_draw.take() {
                        match mapdata::stations::draw(&world.map.stations, inputs.match_id, inputs.count, inputs.batteries) {
                            Some(drawn) => {
                                log::info!("Match {id:#x}: the stations in play {:?}", drawn.in_play);
                                self.bots.set_stations_in_play(crate::v026g::bots::view::StationsInPlay::of(&drawn.in_play));
                            }
                            None => log::warn!(
                                "Match {id:#x}: no stations' draw on {} (map data before version 9): the bots take every station as in play",
                                self.project
                            ),
                        }
                    }
                    self.world = Some(world);
                }
                MapState::Loading => {}
                MapState::Waiting(why) => {
                    if self.waiting.is_none() {
                        log::info!(
                            "Match {id:#x}: the bots' map {} waits ({why}); the server's bots                              run the stage 0 script till it is loaded",
                            self.project
                        );
                        self.waiting = Some(std::time::Instant::now());
                    }
                }
                MapState::Absent(why) => {
                    log::warn!(
                        "Match {id:#x}: no walk grid for {} ({why}); the server's bots run the \
                         stage 0 script",
                        self.project
                    );
                    self.absent = true;
                }
                // [A197] Its built files not there, and nothing built at load: each match on the map says so. The lobby offers and
                // plays a map against bots only with its files there (`lobby_server::v026g::pvb::MapFiles`), so a match that
                // reaches one without them had them removed or refused after that check (an operator's error on a running server).
                MapState::NotPrebuilt(why) => {
                    log::error!(
                        "Match {id:#x}: {}: {}",
                        why.after_the_lobby(),
                        crate::v026g::bots::maps::not_prebuilt_line(self.project, &why)
                    );
                    self.absent = true;
                }
            }
        }
        self.world.clone()
    }
}

/// The kit a place starts the match in ([`first_kit`]); its first for a profile with none loaded, whose place has no body.
fn start_kit(profile: &MatchProfile) -> usize {
    first_kit(profile).unwrap_or(0)
}

/// The rung of Arms Race's ladder whose gun `pick`, a weapon slot's in a pickup record, is. `None`: the slot's own gun, which is
/// the first rung's in that mode, or one from elsewhere.
fn rung_of(pick: Option<Recipe>) -> Option<RungGun> {
    match pick? {
        Recipe::Ladder(gun) => RungGun::new(gun.get()),
        Recipe::Kit(_) | Recipe::Desk(_) => None,
    }
}

/// The gun in a weapon slot as the match's profiles name it: the profile, the kit and the slot of its item.
struct ProfileGun<'a> {
    profile: Cow<'a, MatchProfile>,
    kit: usize,
    slot: usize,
}

impl<'a> ProfileGun<'a> {
    /// The gun `recipe` puts in the hands of the place of profile `own`, in kit `kit` (client patch 85): a kit gun is its donor's,
    /// the profile, kit and slot it was cooked from (a player sees the gun in the hands, whoever's it was); a gun of the
    /// match's `ladder` is his own kit's on that rung. `None`: a donor who is not in the match's list, a kit his own
    /// profile has not, or a build of the shooting range's desk, which no profile holds.
    fn picked(recipe: Recipe, own: &MatchProfile, kit: usize, ladder: Option<&Ladder>, profiles: &'a [MatchProfile]) -> Option<Self> {
        match recipe {
            Recipe::Kit(gun) => {
                let profile = profiles.get(usize::from(gun.place.get()))?;
                Some(Self { profile: Cow::Borrowed(profile), kit: usize::from(gun.kit.get()), slot: usize::from(gun.slot.slot()) })
            }
            Recipe::Ladder(gun) => {
                let rung = picked_rung(gun, ladder)?;
                Some(Self { profile: Cow::Owned(on_rung(own, kit, &rung)?), kit, slot: usize::from(recipe.slot().slot()) })
            }
            Recipe::Desk(_) => None,
        }
    }
}

/// A place's weapon 1 kind from its profile: a bot's by its role, but the
/// rusher's, whose weapon is whatever kit it wears
/// (`loadouts::RusherKit`: an SMG or the SPAS-12), and a player's, by the
/// item in slot 7 (its dictionary category and kind). With `by_data`
/// (`FireTuning::weapon_class_by_data`) every place's is the kind of the item
/// in slot 7 of the kit it starts in by the game data's class and sights, a bot's too: it is
/// the kind the other bots take it for (its own follows the weapon it holds).
fn weapon_of(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    by_data: bool,
) -> Option<WeaponKind> {
    held_kind(profile, start_kit(profile), 7, by_data)
}

/// [Gap 6] [`weapon_of`] for the weapon in kit slot `slot` of kit `kit` (the world's kit in use and hands slot): a bot of
/// a role but the rusher's keeps its role's kind without `by_data`, as at the start.
fn held_kind(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
    slot: usize,
    by_data: bool,
) -> Option<WeaponKind> {
    use survarium::v026g::loadouts::BotRole;
    let role = survarium::v026g::loadouts::bot_role_of(profile);
    if let Some(role) = role.filter(|role| *role != BotRole::Rusher && !by_data) {
        return WeaponKind::of_role(role.name());
    }
    weapon_in(profile, kit, slot, by_data)
        .or_else(|| role.and_then(|role| WeaponKind::of_role(role.name())))
}

/// The kind of the item in slot `slot` of the profile's kit `kit`.
fn weapon_in(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
    slot: usize,
    by_data: bool,
) -> Option<WeaponKind> {
    let kit = profile.kits.get(kit)?;
    let (index, _) = (*kit.slots.get(slot)?)?;
    let item = profile.items.get(usize::from(index))?;
    if by_data {
        let weapon = survarium::v026g::weapons::weapon(item.dict_id)?;
        return Some(WeaponKind::of_weapon(weapon));
    }
    let kind = survarium::v026g::item_params::item_params(item.dict_id)?.kind;
    let category = survarium::v026g::dictionary::Dictionary::shared()
        .item(item.dict_id)?
        .category;
    if WeaponKind::by_fallback(kind, category) {
        log::info!(
            "weapon type {kind} (category {category}) is none the bots know: its band is its category's"
        );
    }
    WeaponKind::of_item(kind, category)
}

/// What a bot wears against a zone's hits (F2, `zone_cost.rs`): the armour among the items of its kit `kit` and that
/// kit's modifiers (`ZoneArmour::of_kit`), as `HazardTuning::zone_pools` reads it.
pub(crate) fn zone_armour_of(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> crate::v026g::bots::zone_cost::ZoneArmour {
    crate::v026g::bots::zone_cost::ZoneArmour::of_profile(profile, kit)
}

/// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `profile`'s `kit`.
fn kit_speed_bonuses(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> crate::v026g::bots::kin::SpeedBonuses {
    let Some(entry) = profile.kits.get(kit) else {
        return crate::v026g::bots::kin::SpeedBonuses::default();
    };
    let aim_skill = survarium::v026g::skills::modifier_index("movement_speed_when_aiming")
        .map_or(0.0, |idx| entry.modifiers[idx]);
    let mut bonuses = crate::v026g::bots::kin::SpeedBonuses {
        aim_sum: aim_skill,
        crouch_speed: 0.0,
        backpedal_speed: 0.0,
    };
    for &(index, _) in entry.slots.iter().flatten() {
        let Some(item) = profile.items.get(usize::from(index)) else {
            continue;
        };
        if survarium::v026g::weapons::weapon(item.dict_id).is_some() {
            continue;
        }
        bonuses.aim_sum += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "movement_speed_when_aiming_modifier",
        );
        bonuses.crouch_speed += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "srp_crouch_speed_modifier",
        );
        bonuses.backpedal_speed += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "srp_backpedal_speed_modifier",
        );
    }
    let set = kit_set_lines(&entry.modifiers);
    bonuses.crouch_speed += set.get(srp_modifier_kinds::SrpModifier::CrouchSpeed);
    bonuses.backpedal_speed += set.get(srp_modifier_kinds::SrpModifier::BackpedalSpeed);
    bonuses
}

/// The srp modifiers of the whole armour set a kit's block carries (its modifier 37, as srp packed
/// it for the game: `survarium::v026g::armour_sets`); none for a kit in no whole set.
fn kit_set_lines(modifiers: &[f32]) -> srp_modifier_kinds::SetLines {
    modifiers
        .get(srp_modifier_kinds::SET_MODIFIER)
        .and_then(|&packed| srp_modifier_kinds::SetLines::parse(packed).ok())
        .unwrap_or_default()
}

/// Active kit's `srp_quiet_steps_modifier` (`#2937`, mods `1412..1414`, and a whole set's: the Nomad's), clamped `0.0..=0.5`.
fn kit_quiet_steps(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> f32 {
    let Some(entry) = profile.kits.get(kit) else {
        return 0.0;
    };
    let sum: f32 = entry
        .slots
        .iter()
        .flatten()
        .filter_map(|&(index, _)| profile.items.get(usize::from(index)))
        .map(|item| {
            survarium::v026g::bot_skills::item_added(
                item.dict_id,
                &item.modifications,
                "srp_quiet_steps_modifier",
            )
        })
        .sum::<f32>()
        + kit_set_lines(&entry.modifiers).get(srp_modifier_kinds::SrpModifier::QuietSteps);
    if sum.is_finite() { sum.clamp(0.0, 0.5) } else { 0.0 }
}

fn log_notes(id: u32, notes: Vec<Note>) {
    for note in notes {
        if note.place == usize::MAX {
            log::info!("Match {id:#x}: the bots at {} ms: {}", note.time, note.text);
        } else {
            log::info!(
                "Match {id:#x}: player {} (the server's bot) at {} ms {}",
                note.place,
                note.time,
                note.text
            );
        }
    }
}

/// What a place carries by the world's word on it (`m_carried_item`).
fn carried_by(world: &world_validation::PlaceWorld) -> Carried {
    world.carried.as_ref().map(|battery| usize::from(battery.id())).into()
}

/// Artifact Hunt: what the HUD shows of one world's rule. The rule's state goes no further: when the artefact comes is on no screen.
struct HuntWorld {
    /// The rounds won, by team.
    score: [u32; 2],
    round: RoundShown<HuntArtefact>,
}

impl HuntWorld {
    /// Of the world of `time`, whose rules are `rules`, on a map with `params`; none in another mode.
    fn of(
        rules: Option<&survarium::v026g::match_msgs::snapshot::Rules>,
        params: Option<&'static artefact_hunt_rule::Params>,
        time: u32,
    ) -> Option<Self> {
        let (state, params) = rules?.artefact_hunt.as_ref().zip(params)?;
        let hud = state.rule(params)?.hud(params, artefact_hunt_rule::Time::from_ms(time));
        Some(Self { score: hud.score.map(u32::from), round: RoundShown::of_hunt(&hud, params, time) })
    }
}

/// A world's statistics and batteries for the bots, and by place who carries a battery (`checked`: the world's typed views).
fn world_facts(
    time: u32,
    decoded: &Decoded,
    checked: &world_validation::Checked,
    timed_batteries: Option<u32>,
    research: Option<&'static research_rule::Params>,
    catch: Option<&'static survarium::v026g::catch_battery::Params>,
    hunt: Option<HuntWorld>,
) -> WorldFacts {
    use survarium::v026g::match_msgs::snapshot::event;
    let stats = decoded
        .statistics
        .as_ref()
        .map(|statistics| {
            statistics
                .players
                .iter()
                .map(|player| {
                    let sum =
                        |e: usize| player.events[e].iter().map(|&n| u32::from(n)).sum::<u32>();
                    (
                        sum(event::KILL),
                        sum(event::DEATH),
                        u32::from(player.killstreak),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let kills = decoded.statistics.as_ref().and_then(|statistics| statistics.deaths.clone());
    let rules = decoded.rules.as_ref();
    // Research: what the HUD shows of the units, made from the world's rule as the game makes its own.
    let research = rules
        .and_then(|rules| rules.research.as_ref())
        .zip(research)
        .and_then(|(rule, params)| crate::v026g::bots::view::UnitsShown::of(rule, params));
    let points = rules.and_then(|rules| {
        rules
            .gather
            .as_ref()
            .map(|gather| gather.team_points.map(u32::from))
            .or_else(|| rules.tdm.map(|tdm| tdm.tickets.map(u32::from)))
            // Research: the scores the HUD shows, whole points.
            .or_else(|| research.as_ref().map(|shown| shown.scores.map(u32::from)))
            // Artifact Hunt: the rounds won.
            .or_else(|| hunt.as_ref().map(|hunt| hunt.score))
    });
    let gather = rules.and_then(|rules| rules.gather.as_ref());
    let batteries = gather
        .map(|gather| {
            gather
                .batteries
                .iter()
                .map(|battery| match battery {
                    Battery::Carried => BatteryState::Carried(None),
                    Battery::InContainer(id) => BatteryState::Home(*id),
                    // As written; the bots settle its frame (`Bots::facts`).
                    Battery::Free { position, .. } => {
                        BatteryState::Free(Vec3::from_array(*position))
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    // The client's HUD of each lying battery (`m_spotted_mask`).
    let marks = gather
        .map(|gather| {
            gather
                .batteries
                .iter()
                .map(|battery| match battery {
                    Battery::Free { spotted_mask, .. } => *spotted_mask,
                    Battery::Carried | Battery::InContainer(_) => 0,
                })
                .collect()
        })
        .unwrap_or_default();
    let container_counts = gather
        .map(|gather| gather.containers.iter().map(|c| c.items.len()).collect())
        .unwrap_or_default();
    // [fix-team logging] Each place's kills by kind, for the death record (`bots::death_log`).
    let kill_kinds = decoded
        .statistics
        .as_ref()
        .map(|statistics| {
            statistics
                .players
                .iter()
                .map(|player| {
                    let sum = |e: usize| player.events[e].iter().map(|&n| u32::from(n)).sum::<u32>();
                    [sum(event::HEADSHOT_KILL), sum(event::MELEE_KILL), sum(event::GRENADE_KILL), sum(event::SILENT_KILL)]
                })
                .collect()
        })
        .unwrap_or_default();
    WorldFacts {
        time,
        stats,
        kills,
        kill_kinds,
        points,
        batteries,
        marks,
        container_counts,
        can_respawn: rules.map(|rules| rules.team_respawn),
        // Timed batteries: what a player sees of the rule (the clock, the config, a message at each battery), never its
        // due time (`m_next_spawn_time_ms`, on no HUD). All the mode has: the map's count (`Walkers::timed_batteries`), so
        // a world with no statistics section still gives the clock.
        battery_clock: gather
            .and_then(|gather| gather.timed.as_ref())
            .zip(timed_batteries)
            .and_then(|(timed, total)| crate::v026g::bots::view::BatteryClock::of_rule(timed, total)),
        research,
        hunt: hunt.map(|hunt| hunt.round),
        lone: rules.and_then(|rules| crate::v026g::bots::view::LoneShown::of(rules, catch)),
        // [Gap 2] Each place's carried battery (`m_carried_item`), where its state was read.
        holders: checked
            .places
            .iter()
            .map(|place| place.as_ref().filter(|world| world.motion.is_some()).map(carried_by))
            .collect(),
        // [Gap 9] Each place's last kill's time.
        kill_times: decoded
            .statistics
            .as_ref()
            .map(|statistics| statistics.players.iter().map(|player| player.last_killed_enemy_ms).collect())
            .unwrap_or_default(),
        // [Gap 13] The respawn rule's waiting places and their respawn times (`player_respawn_rule_core` 0x316F10).
        respawns: rules
            .and_then(|rules| rules.respawn.as_ref())
            .map(|respawn| respawn.times.iter().map(|&(place, at)| (usize::from(place), at)).collect()),
    }
}

/// Each place of a trusted world: alive or not, its feet, yaw, speed, life and whether it has a medkit.
fn shown(checked: &world_validation::Checked) -> Vec<Shown> {
    let places = checked.places.iter();
    places
        .map(|place| match place.as_ref().and_then(|world| Some((world, world.motion.as_ref()?))) {
            None => Shown::Unseen,
            Some((_, motion)) if !motion.alive => Shown::Dead,
            Some((world, motion)) => motion.body.as_ref().map_or(Shown::Unseen, |body| {
                Shown::Alive(Body {
                    feet: body.feet(),
                    yaw: motion.rotation_y,
                    speed: motion.damage.as_ref().map(|damage| damage.linear_horizontal_speed),
                    life: motion.inserted_time_ms,
                    health: motion.damage.as_ref().and_then(|damage| crate::v026g::bots::lethal_pool(&damage.part_health)).unwrap_or(1.0),
                    medkit: has_medkit(&world.supplies),
                })
            }),
        })
        .collect()
}

fn has_medkit(supplies: &Supplies) -> bool {
    let is_there = |item: &ItemLeft| mission_rule::MEDKITS.contains(&item.dict_id) && item.in_hand.is_some_and(|count| count > 0);
    supplies.items.iter().any(is_there)
}

/// What drives one of the server's places.
pub(super) enum PlaceDriver {
    /// The stage 0 script (`super::super::drive`), unless the fighting bots ([`Walkers`]) play it.
    Script(Drive),
    /// A shooting range's target: [`crate::v026g::range_targets::RangeTargets`] makes its inputs, and it has no script at all.
    Target,
    /// A body of a mission, which enters when one of its people comes in ([`mission::People`]). It stands, unless the fighting
    /// bots ([`Walkers`]) play it: it has no script, as the stage 0 script fires.
    Body,
}

impl Game {
    /// What drives each of the server's places, by place, and a shooting range's targets: by what the places are
    /// ([`ServerPlaces`]), only bots run the stage 0 script, which fires.
    pub(super) fn new_drives(formed: &Formed) -> Vec<Option<PlaceDriver>> {
        let driven = formed.places.iter().map(|place| place.driven);
        let driver = || match formed.kind.server_places() {
            ServerPlaces::Bots => PlaceDriver::Script(Drive::new(drive::stage_0())),
            ServerPlaces::Targets => PlaceDriver::Target,
            ServerPlaces::Bodies => PlaceDriver::Body,
        };
        driven.map(|driven| driven.then(driver)).collect()
    }

    /// A place a late joiner takes: never one of the server's bots.
    ///
    /// A team byte that is no side of a match with bots stops that match: its roster is wrong already, and the bots and the game
    /// would count its places apart. No real match gets there: the seating refuses a team over 1 (`session::matchmaking`,
    /// `seat_solo` and `late_seats`).
    pub(super) fn push_driven_place(&mut self, team: u8) {
        self.drives.push(None);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.push_place(team).unwrap_or_else(|error| panic!("a late joiner's {error}"));
        }
    }


    /// Whether the place is a mission's body: one of its people comes in there, now, later or never.
    pub(super) fn is_body(&self, index: usize) -> bool {
        matches!(self.drives[index], Some(PlaceDriver::Body))
    }

    /// Whether the place's last roster change was its leave (a stand-in's,
    /// `start`, is none of the place's own).
    pub(super) fn has_left(&self, index: usize) -> bool {
        self.players_events()
            .filter(|(_, who, _)| *who == index)
            .last()
            .is_some_and(|(_, _, entered)| !entered)
    }

    /// Whether the server's bots have their map's tactics (built on a
    /// thread of their own), for the tests.
    #[cfg(test)]
    pub(crate) fn bots_have_map(&self) -> bool {
        self.walkers
            .as_ref()
            .is_some_and(|walkers| walkers.bots.has_map())
    }

    /// TEST ONLY: how the bots' map is handed to them from now on ([`Handover`]).
    #[cfg(test)]
    pub(crate) fn set_bots_handover(&mut self, handover: Handover) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.handover = handover;
        }
    }

    /// TEST ONLY: the server's bot at `place`'s turn cap now, radians a second ([`crate::v026g::bots::Bots::turn_cap_of`]).
    #[cfg(test)]
    pub(crate) fn driven_turn_cap(&self, place: usize) -> Option<f32> {
        self.walkers.as_ref()?.bots.turn_cap_of(place)
    }

    /// What the server's bot at `place` counts of its drugs, for the tests.
    #[cfg(test)]
    pub(crate) fn driven_pantry(&self, place: usize) -> Option<&crate::v026g::bots::stock::Pantry> {
        self.walkers.as_ref()?.bots.pantry_of(place)
    }

    /// How often to ask for a world, `every` being what the match asks:
    /// sooner while the server's bots play ([`world_period`]).
    pub(super) fn driven_refresh(&self, every: Duration) -> Duration {
        if let Some(range) = self.own.targets() {
            return range.world_period(every, self.settings.timing.pvb_world);
        }
        let is_waited_for = self.own.people().is_some_and(super::mission::People::need_world);
        let every = if is_waited_for { every.min(WAITING_REFRESH) } else { every };
        let Some(walkers) = self.walkers.as_ref().filter(|walkers| !walkers.absent) else {
            return every;
        };
        world_period(&walkers.bots, every, self.settings.timing.pvb_world)
    }

    /// A human's input as relayed, which reached the server `late_ms` after
    /// its tick: the bots hear it and track the body, and a mission's story
    /// learns of the use key and the aim key.
    pub(super) fn observe_input(
        &mut self,
        index: usize,
        time: u32,
        late_ms: u32,
        input: &PlayerInput,
    ) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.input(index, time, late_ms, input);
        }
        if let Some(story) = self.own.story_mut() {
            story.use_key(index, time, input.actions & drive::key::USE != 0);
            story.aim(index, input.actions & drive::key::AIM != 0);
        }
    }

    /// A mission's story learns who speaks in the voice chat at `now`.
    pub(crate) fn hear_voices(&mut self, registry: &crate::v026g::registry::MatchRegistry, now: Instant) {
        let id = self.id;
        if let Some(story) = self.own.story_mut() {
            story.hears(registry.speaking(id, now));
        }
    }

    /// A human's profile input as relayed for `time`: the bots see a Dead Man's Switch smoke by it.
    pub(super) fn observe_profile(&mut self, index: usize, time: u32, value: u8) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.profile_input(index, time, value);
        }
    }

    /// TEST ONLY: the server's bots.
    #[cfg(test)]
    pub(crate) fn driven_bots(&self) -> Option<&Bots> {
        self.walkers.as_ref().map(|walkers| &walkers.bots)
    }

    /// A trusted world: every player's body, and the statistics and
    /// batteries, for the bots. The bodies as the world's check read them
    /// (`checked`: the world format's one definition, read once).
    pub(super) fn observe_driven(&mut self, snapshot: &Snapshot, checked: &world_validation::Checked, decoded: &Decoded) {
        let id = self.id;
        if let Some(range) = self.own.targets_mut() {
            range.world(snapshot.time, &shown(checked));
        }
        if let (Some(people), Some(rules)) = (self.own.people_mut(), &decoded.rules) {
            let shown = shown(checked);
            // Before the world is the newest: where a dead friend fell stands in the one before.
            let fire = people.own_fire(&shown, rules);
            people.world(snapshot.time, shown, rules, &checked.armed_traps);
            if let Some(fire) = fire {
                self.hear_own_fire(&fire);
            }
        }
        let Some(walkers) = self.walkers.as_mut() else {
            return;
        };
        // [Gap 9] Each place's enemy hits (statistics event 23, over its three kits): a bot's hit marker.
        if let Some(statistics) = decoded.statistics.as_ref() {
            use survarium::v026g::match_msgs::snapshot::event;
            let hits: Vec<u32> =
                statistics.players.iter().map(|player| player.events[event::BULLET_HIT].iter().map(|&n| u32::from(n)).sum()).collect();
            walkers.bots.hit_markers(&hits);
            // The match's hit share by shooter: bullets fired (event 22) and hits (event 23) by place.
            let sum = |kits: &[u16]| kits.iter().map(|&n| u32::from(n)).sum::<u32>();
            let counts: Vec<(u32, u32)> = statistics
                .players
                .iter()
                .map(|player| (sum(&player.events[event::BULLET_FIRE]), sum(&player.events[event::BULLET_HIT])))
                .collect();
            walkers.bots.shot_counts(&counts);
            // [accuracy] The bots' bullets and hits: the same events, patch 165's per-weapon counts and the damage by
            // inflictor.
            let weapons = statistics.weapons.as_ref();
            let accuracy: Vec<crate::v026g::bots::accuracy::PlaceCounts> = statistics
                .players
                .iter()
                .enumerate()
                .map(|(place, player)| {
                    let weapons = weapons.and_then(|w| w.get(place)).map(Vec::as_slice);
                    crate::v026g::bots::accuracy::PlaceCounts::of(player, weapons)
                })
                .collect();
            walkers.bots.accuracy_world(&accuracy, snapshot.time);
        }
        // [Gap 14] Each place's received damage from enemies (statistics `received_damage`, over its kits and inflictors).
        if decoded.statistics.is_none() {
            log::debug!(
                "Match {id:#x}: a world at {} ms has no statistics: the bots take any last hit as a fight's ({} such bot worlds so far)",
                snapshot.time,
                walkers.bots.hit_kinds().2
            );
        }
        walkers.bots.received_damage(
            decoded
                .statistics
                .as_ref()
                .map(|statistics| statistics.players.iter().map(|player| player.received_damage.iter().flatten().sum()).collect()),
        );
        // A mission: who of the players is down (`mission_view::is_down`), and how dark it is for the bots.
        let mission = decoded.rules.as_ref().and_then(|rules| rules.own.mission());
        if let (Some(state), Beyond::Mission { tables, .. }) = (mission.as_ref(), &self.formed.beyond) {
            walkers.bots.mission_night(state, tables, snapshot.time);
        }
        // Artifact Hunt: who has the artefact by this world's rule, as the maps show it: his body is slowed from this world on.
        let hunt = HuntWorld::of(decoded.rules.as_ref(), walkers.hunt, snapshot.time);
        let artefact_by = hunt.as_ref().and_then(|hunt| hunt.round.artefact()).and_then(ArtefactOnMap::carrier);
        // [Gap 3, A388 (e) gap 5] The player blocks, for the mixing trees: split at the first body seen reloading, else never.
        let mut blocks: Option<Vec<survarium::v026g::match_msgs::players::PlayerBlock>> = None;
        let ladder = self.formed.equipment.ladder();
        for (place, world) in checked.places.iter().enumerate() {
            let Some(world) = world else {
                continue;
            };
            let Some(motion) = world.motion.as_ref() else {
                log::debug!(
                    "Match {id:#x}: player {place}'s body is not read in the world at {} ms (its kits are not known)",
                    snapshot.time
                );
                continue;
            };
            // [Gap 6] The gun picked into the hands slot, if any (client patch 85's record).
            let pick = world
                .supplies
                .hands_slot
                .and_then(WeaponSlot::from_slot)
                .and_then(|slot| world.pickup.pick(slot))
                .map(|pick| pick.recipe);
            let fix = Fix {
                // [A318] The controller's own vertical speed, down.
                fall: motion.body.as_ref().map(|body| -body.fall_and_slide_velocity[1]),
                time: snapshot.time,
                alive: motion.alive && !mission_view::is_down(mission.as_ref(), place),
                inserted: motion.inserted_time_ms,
                feet: motion
                    .body
                    .as_ref()
                    .map(|body| Vec3::from_array(body.feet())),
                yaw: motion.rotation_y,
                pitch: motion.look_pitch,
                keys: motion.actions_mask,
                speed: motion
                    .damage
                    .as_ref()
                    .map(|damage| damage.linear_horizontal_speed),
                controller: motion.body.as_ref().map(|body| mapdata::controller::tick::Saved {
                    feet: Vec3::from_array(body.feet()),
                    jumping: body.jumping,
                    input_crouch: body.input_crouch,
                    logic_crouch: body.logic_crouch,
                    capsule_crouch: body.capsule_crouch,
                    can_stand: body.can_stand,
                    colliding_with_player: body.colliding_with_player,
                    velocity: Vec3::from_array(body.fall_and_slide_velocity),
                    support_normal: Vec3::from_array(body.supporting_surface_normal),
                    ceiling_normal: Vec3::from_array(body.blocking_ceiling_normal),
                    ceiling_slide: Vec3::from_array(body.blocking_ceiling_slide_velocity),
                }),
                // [Gap 5] Its sprint and aim gates: the controller's sprint flag and the gun with a user.
                gates: motion.body.as_ref().map(|body| crate::v026g::bots::sprint_gates::WorldGates {
                    sprinting: body.sprinting,
                    hands: crate::v026g::bots::sprint_gates::WorldHands::of(&world.guns),
                }),
                // [Gap 10] Its jump: the selector of the object in hands (the one gun with a user, else the carried
                // battery); not read with more than one gun with a user, or with neither.
                jump: {
                    let mut held = world.guns.iter().filter_map(|(_, gun)| gun.in_hand());
                    let portable = match (held.next(), held.next()) {
                        (Some(gun), None) => Some(gun.portable()),
                        (None, _) => world.carried.as_ref().map(|battery| battery.portable()),
                        (Some(_), Some(_)) => None,
                    };
                    portable.map(|portable| crate::v026g::bots::jump_arc::WorldJump::of(portable.selector()))
                },
                carried: Some(match carried_by(world) {
                    Carried::Nothing if artefact_by == Some(place) => Carried::Artefact,
                    carried => carried,
                }),
            };
            let health = motion
                .damage
                .as_ref()
                .and_then(|damage| damage.part_health.first().copied());
            if let Some(damage) = motion.damage.as_ref() {
                let legs = [6, 7].map(|part| damage.part_health.get(part).copied());
                // [F12] A wound the world lists is on: until its forecast end (its leg's regeneration delay past the leg's last
                // hit), or, past that, until a world no longer lists it.
                let delay = walkers.bots.wound_delay_ms(place);
                let leg_ends: Vec<u32> =
                    damage.leg_wounds.iter().map(|&w| crate::v026g::bots::legs::end_listed(w, delay, snapshot.time)).collect();
                let hurt = Hurt::of(legs, walkers.bots.limb_max(place), damage.last_hit_time_ms, snapshot.time)
                    .with_leg_damage(LegDamage::of(&leg_ends, snapshot.time));
                walkers.bots.hurt(place, hurt);
                walkers.bots.hit_kind(place, snapshot.time);
                // [2e] The body's recent hits (`m_recent_hits`): its stagger in the reckoning.
                walkers.bots.hits(place, &motion.recent_hits);
                walkers.bots.pools(place, &damage.part_health);
                walkers.bots.bullet_hit(place, damage.last_hit_time_ms);
            }
            // [F1] The place's saved stamina record (`srp_validate`'s view of the state, the world format's one definition): a
            // bot's own bar is the record's.
            {
                let saved = world.stamina;
                walkers.bots.stamina(
                    place,
                    crate::v026g::bots::stamina::Saved::of(
                        snapshot.time,
                        saved.value().get(),
                        saved.is_low_stamina(),
                        saved.current_time_ms(),
                        saved.last_spending_time_ms(),
                        saved.spending_speed_modifier().get(),
                    ),
                );
            }
            // [A388 (e) gap 5] Any body's gun in hands reloading (index 3 for every gun, `guns::GunAt`): the client refuses its
            // sights and sprint (`weapon_core::can_sprint` 0x2E3A10 wants idle, `can_aim` 0x2E3AA0 ends the aim in a reload)
            // until the reload clip's end, which the place's mixing tree holds (F55, `guns::ReloadClip`). A tube's reload loop
            // (`StateData::ShotgunReload`, the same id 4) is held from the world until a world shows it over (its round clips'
            // time group is not read: `world_tube_reload`). Before the body is fixed, so its reckoned ticks take the gate.
            let in_hand = (world.supplies.alive && world.supplies.inventory_read)
                .then_some(world.supplies.hands_slot)
                .flatten()
                .and_then(|slot| world.guns.iter().find(|(at, _)| *at == slot))
                .and_then(|(_, gun)| gun.in_hand());
            let tube = in_hand.is_some_and(|in_hand| {
                crate::v026g::bots::guns::GunAt::of_index(in_hand.state_index()) == crate::v026g::bots::guns::GunAt::Reloading
                    && matches!(in_hand.state(), srp_validate::world::StateData::ShotgunReload { .. })
            });
            walkers.bots.world_tube_reload(place, snapshot.time, tube);
            // [F42] The crouch selector's state (the gun in hands' portable object, `SelectorState`): whether a body with both legs
            // broken is in the crouch run or on site.
            if let Some(in_hand) = in_hand {
                walkers.bots.creep(place, snapshot.time, crate::v026g::bots::body::Creep::of_selector(in_hand.portable().selector()));
            }
            if !tube
                && in_hand.is_some_and(|in_hand| {
                    crate::v026g::bots::guns::GunAt::of_index(in_hand.state_index()) == crate::v026g::bots::guns::GunAt::Reloading
                })
            {
                let clip = blocks
                    .get_or_insert_with(|| survarium::v026g::match_msgs::players::blocks(decoded.sections.players).unwrap_or_default())
                    .iter()
                    .find(|block| usize::from(block.place) == place)
                    .and_then(|block| block.animation)
                    .and_then(crate::v026g::bots::clip_tree::AnimEvents::read)
                    .and_then(|events| {
                        let clip_s = self.formed.profiles.get(place).and_then(|profile| {
                            crate::v026g::bots::guns::world_reload_clip_s(
                                &world.supplies, &world.guns, pick, ladder.as_ref(), &profile.items,
                            )
                        });
                        crate::v026g::bots::guns::ReloadClip::of(&events, snapshot.time, clip_s)
                    });
                walkers.bots.world_reload(place, snapshot.time, clip);
            }
            walkers.bots.lies(place, fix.feet.filter(|_| mission_view::is_down(mission.as_ref(), place)));
            let notes = walkers.bots.fixed(place, fix, health);
            log_notes(id, notes);
            // [Gap 8] Its spawn protection (the damage model's invulnerability end and fade).
            walkers.bots.protection(place, world.invulnerability_time_ms, world.invulnerability_fade_ms);
            // [S6] What may lower a lethal fall's hit: the second chance armed.
            walkers.bots.fall_save(place, world.have_second_chance);
            // [Gap 7] Its hand wounds (parts 16 and 17's `hand_damage`), held as the client holds them.
            {
                use srp_validate::world::AffectKind;
                let delay = walkers.bots.hand_delay_ms(place);
                let ends: Vec<u32> = [16, 17]
                    .into_iter()
                    .filter_map(|part| {
                        let last_hit = world.part_last_hits.get(part).copied().unwrap_or(0);
                        world.part_affects.get(part)?.iter().find(|affect| affect.kind() == AffectKind::HandDamage).map(
                            |affect| crate::v026g::bots::hands::end_listed(affect.end_time_ms(), last_hit, delay, snapshot.time),
                        )
                    })
                    .collect();
                walkers.bots.hands(place, crate::v026g::bots::hands::Hands::of(&ends, snapshot.time));
            }
            // For the weapon kind.
            if let Some(picked) = walkers.picked.get_mut(place) {
                *picked = pick;
            }
            let own_gun = self.formed.profiles.get(place).and_then(|profile| {
                let pick = (pick, world.stacks.as_slice());
                Some((profile, crate::v026g::bots::guns::GunWorld::of(snapshot.time, &world.supplies, &world.guns, pick, profile)?))
            });
            // [Gap 15] A bot's life in the world's kit in use, before its weapon is read.
            if world.supplies.alive {
                let notes = walkers.bots.worn_kit(place, world.supplies.kit, snapshot.time);
                log_notes(id, notes);
            }
            // [Arms Race] And the gun of its rung, the slot's own on the first (nothing is picked up in that mode).
            if world.supplies.alive && matches!(self.formed.equipment, Equipment::ArmsRace(_)) {
                let rung = rung_of(world.pickup.pick(WeaponSlot::First).map(|pick| pick.recipe)).unwrap_or(RungGun::FIRST);
                let carried = own_gun.as_ref().and_then(|(_, gun)| gun.carried());
                let notes = walkers.bots.hold_rung(place, rung, carried, snapshot.time);
                log_notes(id, notes);
            }
            // [Gap 3, F7] A bot's own weapon in hands: its state, magazine and ammo at the world's time. After the body, so a
            // world that begins a life is laid against that life's ledger (it has no tick yet: not read).
            if let Some((profile, gun)) = own_gun {
                walkers.bots.own_gun(place, gun);
                // [Gap 3] A reload under way: its clip's end from the bot's own block's mixing tree.
                if gun.state == crate::v026g::bots::guns::GunAt::Reloading
                    && let Some(clip) = blocks
                        .get_or_insert_with(|| {
                            survarium::v026g::match_msgs::players::blocks(decoded.sections.players).unwrap_or_default()
                        })
                        .iter()
                        .find(|block| usize::from(block.place) == place)
                        .and_then(|block| block.animation)
                        .and_then(crate::v026g::bots::clip_tree::AnimEvents::read)
                        .and_then(|events| {
                            let clip_s = crate::v026g::bots::guns::world_reload_clip_s(
                                &world.supplies, &world.guns, pick, ladder.as_ref(), &profile.items,
                            );
                            crate::v026g::bots::guns::ReloadClip::of(&events, snapshot.time, clip_s)
                        })
                {
                    let moved = walkers.bots.reload_clip(place, snapshot.time, clip);
                    log::debug!(
                        "Match {id:#x}: player {place} (the server's bot): reload clip at {} ms: {clip:?}, the ledger's end {moved:?}",
                        snapshot.time
                    );
                }
            }
            // [Gap 11] A bot's own pocket stacks of the kit in use: grenades, smokes, traps.
            if let Some(profile) = self.formed.profiles.get(place)
                && let Some(pockets) = crate::v026g::bots::pockets::WorldPockets::of(&world.supplies, profile)
            {
                walkers.bots.own_stacks(place, snapshot.time, &pockets);
            }
            // [Gap 11] A bot's own drug courses (the medkit items' `m_active` and times left) in the kit in use.
            if world.supplies.alive
                && let Some(profile) = self.formed.profiles.get(place)
            {
                let kit = usize::from(world.supplies.kit);
                let shown = crate::v026g::bots::stock::world_courses(kit, &world.medkits, profile, survarium::v026g::dictionary::Dictionary::shared());
                for change in walkers.bots.courses(place, snapshot.time, kit, &shown) {
                    log::debug!(
                        "Match {id:#x}: player {place} (the server's bot): {:?} pressed at {} ms, its course from the world at {} ms: {:?} (was {:?})",
                        change.drug,
                        change.pressed,
                        snapshot.time,
                        change.now,
                        change.was
                    );
                }
            }
        }
        // [Gap 8] Each bot's enemies that cannot be hurt now.
        for (bot, enemy, team, until) in walkers.bots.share_protection() {
            log::debug!(
                "Match {id:#x}: player {bot} (the server's bot) takes player {enemy} as protected by team {}'s base until {until} ms (world {} ms)",
                team.index(),
                snapshot.time
            );
        }
        let notes = walkers.bots.facts(world_facts(snapshot.time, decoded, checked, walkers.timed_batteries, walkers.research, walkers.catch, hunt));
        log_notes(id, notes);
        walkers
            .bots
            .traps_from_world(decoded.sections.objects, snapshot.time);
        // [A302] Each trap that went off, with the body nearest it: the game's own log has no such event.
        for off in walkers.bots.take_traps_went_off() {
            if let Some(story) = self.own.story_mut() {
                story.trap_went_off(missions::unseen::position(off.at));
            }
            let by = off.by.map_or_else(|| "no bot's team knows whose".to_string(), |(side, place)| format!("player {place}'s ({side})"));
            let under = off.under.map_or_else(|| "nobody seen within 3 m".to_string(), |place| format!("player {place}"));
            log::info!(
                "Match {id:#x}: a trap went off at {} ms at ({:.1}, {:.1}, {:.1}), placed at {} ms, {by}; under it: {under}",
                off.time,
                off.at.x,
                off.at.y,
                off.at.z,
                off.placed_ms
            );
        }
        walkers
            .bots
            .grenades_from_world(decoded.sections.objects, snapshot.time);
        let (read, missed) = walkers
            .bots
            .anomalies_from_world(decoded.sections.objects, snapshot.time);
        walkers
            .bots
            .fire_pools_from_world(&checked.fire_pools, snapshot.time);
        if read + missed > 0 {
            log::debug!(
                "Match {id:#x}: anomalies in the world at {} ms: {read} read, {missed} missed",
                snapshot.time
            );
        }
    }

    /// A trusted world's word on what the server's bots hold of drugs:
    /// each bot's block as `players::Supplies` read it (`Observed`), the
    /// quick-use stacks of its kits. Called once `observe` has them.
    pub(super) fn observe_stock(&mut self, time: u32) {
        let Some(walkers) = self.walkers.as_mut() else {
            return;
        };
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let ladder = self.formed.equipment.ladder();
        for (place, supplies) in state.supplies.iter().enumerate() {
            let pick = walkers.picked.get(place).copied().flatten();
            // The kit a place is in, for its throw keys' pockets: a human's too.
            if let (Some(supplies), true) = (supplies, walkers.kit_in_use) {
                walkers.bots.kit_in_use(place, usize::from(supplies.kit));
            }
            // [zone price] A new kit in use: its armour and modifiers against zones (the client prices the live kit).
            if let (Some(supplies), Some(profile)) = (supplies, self.formed.profiles.get(place))
                && walkers.armour_kits.get(place).is_some_and(|&kit| kit != supplies.kit)
                && usize::from(supplies.kit) < profile.kits.len()
            {
                let kit = usize::from(supplies.kit);
                walkers.armour_kits[place] = supplies.kit;
                walkers.bots.set_zone_armour(place, zone_armour_of(profile, kit));
                walkers.bots.set_speed_bonuses(place, kit_speed_bonuses(profile, kit));
                walkers.bots.set_quiet_steps(place, kit_quiet_steps(profile, kit));
            }
            // [A331] A new kit in use, or [A334] a new weapon in hands (`Supplies::hands_slot`): its speed factors. With the
            // hands known, the one value of that weapon in hands; else every weapon's, for a reading to pick. A gun of the
            // ladder counts as the kit's own; one from a drop does not yet (the slot's own gun's value).
            let rung = rung_of(pick);
            if let (Some(supplies), Some(profile)) = (supplies, self.formed.profiles.get(place))
                && let Some(Some(sent)) = walkers.speed_kits.get(place).copied()
                && let now = (SpeedKit { kit: supplies.kit, hands_slot: supplies.hands_slot, rung })
                && sent != now
                && let kit = usize::from(supplies.kit)
                && let on = rung.zip(ladder).and_then(|(gun, ladder)| on_rung(profile, kit, &ladder.gun(gun)))
                && let Some(speeds) = survarium::v026g::bot_skills::profile_kit_speeds(on.as_ref().unwrap_or(profile), kit)
            {
                walkers.speed_kits[place] = Some(now);
                let candidates = match supplies.hands_slot {
                    Some(slot) => vec![speeds.in_hands(Some(slot))],
                    None => speeds.candidates(),
                };
                walkers.bots.set_speed_candidates(place, candidates);
                walkers.bots.set_none_speed_level(place, Some(speeds.none));
            }
            // [Gap 6] A new weapon in hands (the kit in use, the hands slot, a gun picked into it): the kind every bot takes the
            // body for and the reach its shots are heard at. A picked gun (client patch 85) is its recipe's ([`ProfileGun::picked`]).
            if let (Some(supplies), Some(own)) = (supplies, self.formed.profiles.get(place))
                && supplies.alive
                && let Some(slot) = supplies.hands_slot
                && let Some(Some(was)) = walkers.held_weapons.get(place).copied()
                && was != (supplies.kit, slot, pick)
            {
                walkers.held_weapons[place] = Some((supplies.kit, slot, pick));
                // A pick no profile of the match's list holds falls back to the slot's own gun (never the donor's kit and slot
                // read in another profile).
                let kit = usize::from(supplies.kit);
                let picked = pick.and_then(|recipe| ProfileGun::picked(recipe, own, kit, ladder.as_ref(), &self.formed.profiles));
                if pick.is_some() && picked.is_none() {
                    log::debug!("Match {:#x}: player {place} holds a picked gun whose donor's profile is unknown: its slot's own gun", self.id);
                }
                let ProfileGun { profile, kit, slot } =
                    picked.unwrap_or(ProfileGun { profile: Cow::Borrowed(own), kit, slot: usize::from(slot) });
                let kind = held_kind(&profile, kit, slot, walkers.weapon_by_data);
                if pick.is_some() {
                    log::debug!("Match {:#x}: player {place} holds a picked gun: {kind:?}", self.id);
                }
                walkers.bots.set_weapon(place, kind);
                walkers.bots.set_shot_reach_of(place, shot_reach::of_profile(&profile, kit, slot));
                walkers.bots.set_slot_shot_reach_of(
                    place,
                    shot_reach::of_profile(&profile, kit, 7),
                    shot_reach::of_profile(&profile, kit, 10),
                );
                walkers.bots.set_enemy_shot_of(place, crate::v026g::bots::reflex::EnemyShot::of_profile(&profile, kit, slot));
            }
            let driven = self.formed.places.get(place).is_some_and(|p| p.driven);
            if let (true, Some(supplies), Some(profile)) =
                (driven, supplies, self.formed.profiles.get(place))
            {
                let readings = crate::v026g::bots::stock::readings(supplies, profile, dictionary);
                walkers.bots.stock(place, time, &readings);
            }
        }
    }

    /// The match's clock as the bots need it.
    pub(crate) fn bots_clock(&self, clock: u32) -> Clock {
        let total_ms = self.rule.params.match_ms;
        let played_ms = match self.rule.start {
            Some(start) if self.rule.state == rules::state::IN_PROCESS => clock.saturating_sub(start),
            _ => 0,
        };
        let seconds = |ms: u32| ms as f32 / 1000.0;
        let end = match self.formed.beyond {
            Beyond::Mission { .. } => None,
            Beyond::Plain | Beyond::Range(_) => {
                Some(KnownEnd { left_s: seconds(total_ms.saturating_sub(played_ms)), total_s: seconds(total_ms) })
            }
        };
        Clock {
            clock,
            time: MatchTime { played_s: seconds(played_ms), end },
            match_runs: self.rule.state == rules::state::IN_PROCESS
                && self.rule.start.is_some_and(|start| clock >= start),
        }
    }

    /// Stand-ins must never borrow places reserved for bots awaiting their map.
    pub(super) fn waiting_for_bot_map(&self) -> bool {
        self.walkers
            .as_ref()
            .is_some_and(|walkers| !walkers.hold.released())
    }

    /// Whether the players wait outside this match for its map: a mission opens to them once the server has read it
    /// ([`MapWait::MissionOpens`]).
    pub(super) fn holds_the_players(&self) -> bool {
        self.formed.beyond.mission().is_some() && self.waiting_for_bot_map()
    }

    /// A mission's players who were in step while its map was read: they enter now, as one whose game has just loaded does.
    fn let_the_players_in(&mut self, now: Instant) {
        for index in 0..self.players() {
            let is_live = self.peers[index].as_ref().is_some_and(|peer| peer.stage == Stage::Live);
            if !is_live || self.is_bot(index) || self.waiting_entry(index) || self.came_in(index) {
                continue;
            }
            let at = grid_up(self.clock(now) + ROSTER_LEAD_MS);
            let at = self.roster_change(None, index, true, at, now);
            log::info!("Match {:#x}: player {index} entered at {at} ms", self.id);
        }
    }

    /// [owner-14 row 1] With a client simulating: whether the server's bots may enter now, or wait for their map
    /// ([`MapHold`]); logs the hold's start and end. A match with no walkers (the stage 0 script) never waits. A mission
    /// that has waited its cap is finished here, not made.
    fn bots_may_enter(&mut self, now: Instant, clock: u32) -> bool {
        let id = self.id;
        let wait = if self.formed.beyond.mission().is_some() {
            MapWait::MissionOpens
        } else if self.replaces_bots() {
            MapWait::UntilLoaded
        } else if self.rule.state == rules::state::WAITING_FOR_PLAYERS
            && self.formed.room_minimum.is_none()
        {
            MapWait::BeforeCountdown
        } else {
            MapWait::EnterNow
        };
        let Some(walkers) = self.walkers.as_mut() else {
            return true;
        };
        #[cfg(test)]
        let had_map = walkers.bots.has_map();
        walkers.world(id);
        let load_notes = walkers.bots.step_load(clock);
        log_notes(id, load_notes);
        #[cfg(test)]
        if let Handover::Slow(took) = walkers.handover
            && !had_map
            && walkers.bots.has_map()
        {
            std::thread::sleep(took);
        }
        let map = if walkers.absent {
            MapRead::Never
        } else if walkers.bots.has_map() {
            MapRead::Read
        } else {
            MapRead::Reading
        };
        let (hold, step) = walkers.hold.poll(now, map, wait);
        walkers.hold = hold;
        match step {
            Some(HoldStep::Began) if wait == MapWait::MissionOpens => log::info!(
                "Match {id:#x}: its mission waits for its map {}: nobody is in it before the map is read",
                walkers.project
            ),
            Some(HoldStep::Waits { after }) => log::info!(
                "Match {id:#x}: its mission still waits for its map {} after {:.0} s: {}",
                walkers.project,
                after.as_secs_f32(),
                walkers.waits_for()
            ),
            Some(HoldStep::Began) if wait == MapWait::UntilLoaded => log::info!(
                "Match {id:#x}: the room's bots wait for their map {} before entering", walkers.project
            ),
            Some(HoldStep::Began) => log::info!(
                "Match {id:#x}: the server's bots wait for their map {} before they enter (the countdown waits with them, {} s at most)",
                walkers.project,
                MAP_HOLD_CAP.as_secs()
            ),
            Some(HoldStep::Ended { after, why }) => {
                let why = match why {
                    HoldEnd::Ready => "their map is ready",
                    HoldEnd::NotTheirs => "the countdown began without them",
                    HoldEnd::Cap => "the cap passed: they stand until their map is ready",
                };
                log::info!("Match {id:#x}: the server's bots enter after {:.1} s of waiting for their map: {why}", after.as_secs_f32());
            }
            Some(HoldStep::GaveUp { after }) => {
                log::error!(
                    "Match {id:#x}: its mission cannot be played without its map {}, which the server cannot read (after {:.1} s): the match is not made",
                    walkers.project,
                    after.as_secs_f32()
                );
                self.finish(MatchEnd::NotMade, now);
                return false;
            }
            None => {}
        }
        hold.released()
    }

    /// The bots see a player, or see him no more, though he has neither entered nor left.
    pub(super) fn show_to_the_men(&mut self, index: usize, is_there: bool, now: Instant) {
        let clock = self.clock(now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.entered(index, is_there, clock);
        }
    }

    /// Enter the server's bots once somebody simulates (and their map is ready, [`MapHold`]), and relay the
    /// inputs they have due.
    pub(super) fn poll_driven(&mut self, now: Instant) {
        if self.clock_start.is_none()
            || self.finished_at.is_some()
            || self.ending.is_some()
            || self.mode_end_at.is_some()
        {
            return;
        }
        let clock = self.clock(now);
        // [entry clock] The hold's check may hand the bots their map in this poll (`tactics_ready`, about 0.8 s on
        // level_07 on the server's one thread): that time has passed for the clients too. The entries are stamped from
        // the clock after it, else they reach a live client behind its clock (live, 2026-11-28: 15 bots stamped 900 ms
        // reached a client at about 1,300 ms, never acked, never shown). The bots' own clock in this poll stays the poll's.
        let started = Instant::now();
        let may_enter = self.live() > 0 && self.bots_may_enter(now, clock);
        if self.finished_at.is_some() {
            return;
        }
        let entry_now = now + started.elapsed();
        // While a restart is not yet in the games they are told nothing else, and nobody is let in.
        if may_enter && !self.is_restart_unshown() {
            if self.formed.beyond.mission().is_some() {
                self.let_the_players_in(entry_now);
            }
            self.let_people_in(entry_now);
            self.tell_how_guns_are_carried(entry_now);
            self.tell_who_is_calm(entry_now);
            self.go_after_quarries(entry_now);
            self.tell_who_holds_a_pose(entry_now);
            self.call_men_out(entry_now);
            self.post_guards(entry_now);
            self.sound_struck_bells(entry_now);
            self.make_roll_calls(entry_now);
            self.relieve_guards(entry_now);
            self.take_in_and_bring_back(entry_now);
        }
        let mut due = Vec::new();
        for index in 0..self.drives.len() {
            if self.drives[index].is_none() {
                continue;
            }
            let entered = self
                .events
                .iter()
                .any(|(_, who, entered)| *who == index && *entered);
            if !entered {
                if !may_enter || self.is_body(index) {
                    continue;
                }
                let at = grid_up(self.clock(entry_now) + ROSTER_LEAD_MS);
                let at = self.roster_change(None, index, true, at, entry_now);
                match self.drives[index].as_mut() {
                    Some(PlaceDriver::Script(drive)) => drive.entered(at),
                    Some(PlaceDriver::Target) => {
                        if let Some(range) = self.own.targets_mut() {
                            range.entered(index);
                        }
                    }
                    Some(PlaceDriver::Body) | None => {}
                }
                log::info!(
                    "Match {:#x}: player {index} (the server's bot) entered at {at} ms",
                    self.id
                );
                continue;
            }
            if self.walkers.as_ref().is_some_and(|walkers| !walkers.absent) {
                continue;
            }
            if let Some(PlaceDriver::Script(drive)) = self.drives[index].as_mut() {
                for sent in drive.due(clock) {
                    if let Some(part) = sent.what {
                        log::debug!(
                            "Match {:#x}: player {index} (the server's bot) at {} ms: {part}",
                            self.id,
                            sent.time
                        );
                    }
                    due.push((index, sent.time, Relayed::Input(sent.input)));
                }
            }
        }
        // A shooting range's targets: their keys and turns, nothing else (`range_targets::Keys`).
        if let Some(range) = self.own.targets_mut() {
            due.extend(range.due(clock).into_iter().map(|input| (input.place, input.time, Relayed::Input(input.input()))));
        }
        let id = self.id;
        let bots_clock = self.bots_clock(clock);
        #[cfg(feature = "client-test")]
        let mut says: Vec<String> = Vec::new();
        if let Some(walkers) = self.walkers.as_mut() {
            // Every entry and leave since the last poll, the humans' too.
            for &(at, who, entered) in &self.events[walkers.events_seen..] {
                walkers.bots.entered(who, entered, at);
            }
            walkers.events_seen = self.events.len();
            walkers.world(id);
            if !walkers.absent {
                let (made, notes) = walkers.bots.poll(bots_clock);
                log_notes(id, notes);
                #[cfg(feature = "client-test")]
                says.extend(walkers.bots.client_test_says());
                due.extend(
                    made.into_iter()
                        .map(|made| (made.place, made.time, Relayed::Input(made.input))),
                );
                // A kit choice, as a player's 0xDE is relayed (0xF3): at
                // a tick ahead of the clock as its inputs are; it takes
                // effect at the place's next spawn.
                for (index, kit) in walkers.bots.take_kit_choices() {
                    let time = (clock / TICK_MS + 2) * TICK_MS;
                    due.push((
                        index,
                        time,
                        Relayed::Profile {
                            tick: tick_byte(time),
                            value: kit,
                        },
                    ));
                }
            }
        }
        // TEST ONLY: the client tests' lines for the owner (the human of the match) go to his game's chat.
        #[cfg(feature = "client-test")]
        if let Some(owner) = self.formed.places.iter().find(|place| !place.driven && !place.bot) {
            for line in &says {
                crate::v026g::bots::client_tests::say(owner.account_id, line);
            }
        }
        for (index, time, what) in due {
            if self.drives[index].is_none() {
                continue;
            }
            if matches!(what, Relayed::Profile { .. }) {
                self.note_kit_choice(index, time);
            }
            self.relay_to_others(index, &what, time, now);
            self.inputs.push((time, index, what));
        }
    }
}

/// Metadata stamp of a JSON table file used to cache parsed tables across matches
/// without serving stale data if the file is updated or removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
}

impl FileStamp {
    fn of(path: &std::path::Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

type TableMap<K, V> = std::collections::HashMap<K, (FileStamp, Arc<V>)>;

/// Process-wide cache of immutable parsed bot tables keyed by path (and project when per-map)
/// and validated against the file's `(len, mtime)` stamp so `Walkers::new` avoids synchronous disk
/// reads and parsing on repeat match starts.
struct TableCache<K, V> {
    /// With this many tables kept, a new one drops those no match holds.
    keep: usize,
    entries: std::sync::OnceLock<std::sync::Mutex<TableMap<K, V>>>,
}

impl<K: Eq + std::hash::Hash, V> TableCache<K, V> {
    const fn new(keep: usize) -> Self {
        Self {
            keep,
            entries: std::sync::OnceLock::new(),
        }
    }

    fn get_or_load<E>(
        &self,
        path: &std::path::Path,
        key: K,
        load: impl FnOnce() -> Result<V, E>,
    ) -> Result<Arc<V>, E> {
        let stamp = FileStamp::of(path);
        let map = self.entries.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Some(stamp) = stamp
            && let Ok(guard) = map.lock()
            && let Some((cached_stamp, cached)) = guard.get(&key)
            && *cached_stamp == stamp
        {
            return Ok(Arc::clone(cached));
        }
        let loaded = Arc::new(load()?);
        log::debug!("cached bot table from {}", path.display());
        if let Some(stamp) = stamp
            && let Ok(mut guard) = map.lock()
        {
            if guard.len() >= self.keep {
                guard.retain(|_, (_, table)| Arc::strong_count(table) > 1);
            }
            guard.insert(key, (stamp, Arc::clone(&loaded)));
        }
        Ok(loaded)
    }
}

/// The route table a match's bots get (play 17): `var` is `SRP_BOT_ROUTES`,
/// `mapdata` the mapdata folder ([`routes::Source::choose`]). A file that
/// fails to load: a warning; no file: one info line until a restart.
fn route_table(
    id: u32,
    var: Option<&std::ffi::OsStr>,
    mapdata: Option<&std::path::Path>,
) -> Option<Arc<RouteTable>> {
    static CACHE: TableCache<std::path::PathBuf, RouteTable> = TableCache::new(usize::MAX);
    let (path, named) = match routes::Source::choose(var, mapdata) {
        routes::Source::Set(path) => (path, "SRP_BOT_ROUTES"),
        routes::Source::Default(path) => (path, "bot routes"),
        routes::Source::Off => return None,
        routes::Source::Missing => {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                log::info!(
                    "No bot routes: SRP_BOT_ROUTES unset and no {} in the mapdata folder; the bots roam to the exits",
                    routes::DEFAULT_FILE
                )
            });
            return None;
        }
    };
    match CACHE.get_or_load(&path, path.clone(), || RouteTable::load(&path)) {
        Ok(table) => Some(table),
        Err(why) => {
            log::warn!("Match {id:#x}: {named} not used ({why})");
            None
        }
    }
}

/// The leaves of `project`'s plants a match's bots get ([`leaves::file`]): `var` is `SRP_BOT_LEAVES`, `mapdata` the mapdata
/// folder. A file that is missing, cut short or does not list the project is an error: the lobby offers no such map against
/// bots (`bot_map_files`), so only one changed under the running server or damaged inside a map comes here.
fn plants_of(
    id: u32,
    project: &str,
    var: Option<&std::ffi::OsStr>,
    mapdata: Option<&std::path::Path>,
) -> Option<Arc<Plants>> {
    // Up to 4 MB a map, and there are some 60 projects.
    static CACHE: TableCache<(std::path::PathBuf, String), Plants> = TableCache::new(4);
    let path = leaves::file(var, mapdata?)?;
    match CACHE.get_or_load(&path, (path.clone(), project.to_string()), || Plants::load(&path, project)) {
        Ok(plants) => Some(plants),
        Err(why) => {
            log::error!("Match {id:#x}: the bots see through the leaves: {why}");
            None
        }
    }
}

/// The grass of `project`'s level a match's bots get ([`grass::Source::choose_file`]): `var` is
/// `SRP_BOT_GRASS`, `mapdata` the mapdata folder. A file that fails to load: a warning.
fn grass_of(
    id: u32,
    project: &str,
    var: Option<&std::ffi::OsStr>,
    mapdata: Option<&std::path::Path>,
) -> Option<Arc<Grass>> {
    static CACHE: TableCache<(std::path::PathBuf, String), Grass> = TableCache::new(usize::MAX);
    let path = match grass::Source::choose_file(var, mapdata, grass::DEFAULT_FILE) {
        grass::Source::Set(path) | grass::Source::Default(path) => path,
        grass::Source::None => return None,
    };
    match CACHE.get_or_load(&path, (path.clone(), project.to_string()), || Grass::load(&path, project)) {
        Ok(grass) => Some(grass),
        Err(why) => {
            log::warn!("Match {id:#x}: the bot grass not used ({why})");
            None
        }
    }
}

/// TEST ONLY (`bots/jump_test.rs`, cargo feature `jump-test`): the jump test's reach into the match.
#[cfg(feature = "jump-test")]
impl Game {
    /// Whether tries remain: the match does not end.
    pub(super) fn jump_test_holds_end(&self) -> bool {
        self.walkers
            .as_ref()
            .and_then(|walkers| walkers.bots.jump_test.as_ref())
            .is_some_and(|test| test.holds_end())
    }

    /// A world for the test's burst, asked of the best-linked patched client when the test wants one.
    pub(super) fn jump_test_burst(&mut self, now: Instant) {
        let clock = self.clock(now);
        let wants = self
            .walkers
            .as_mut()
            .and_then(|walkers| walkers.bots.jump_test.as_mut())
            .is_some_and(|test| test.wants_world(clock));
        if !wants {
            return;
        }
        let Some(&index) = self.sources(usize::MAX).first() else {
            return;
        };
        if let Some(peer) = self.peers[index].as_mut() {
            // A world of the present, asked as a round's (`Game::send_requests`): main's 0xF6 says which world (patch 211).
            send(peer, &ServerMessage::UploadRequest(UploadWanted::Horizon));
            peer.asked = Some(Asked {
                at: now,
                clock,
                wanted: Wanted::Vote(Round::at(now)),
            });
            peer.unanswered_since.get_or_insert(now);
        }
    }

    /// An upload came: its rows are logged; true when it answered a burst request.
    pub(super) fn jump_test_upload(&mut self, time: u32, clock: u32, bytes: usize, body: &[u8]) -> bool {
        let id = self.id;
        let Some(walkers) = self.walkers.as_mut() else {
            return false;
        };
        let asked = walkers.bots.jump_test.as_mut().is_some_and(|test| test.upload(time, clock, bytes, body));
        if asked {
            log_notes(id, walkers.bots.fix_from_burst());
        }
        asked
    }
}

#[cfg(test)]
mod tests {
    use crate::v026g::bots::live_grenades::KitPockets;
    use super::*;
    use survarium::v026g::loadouts::{BotEquipment, BotMask, BotRole, BotTier, RusherKit, bot_profile};

    /// A team byte that is no side of its match leaves the match without bots: `Walkers::new` reads every place's byte before it
    /// makes them, and the match goes on. The same roster as the seating made it has its bots.
    #[test]
    fn a_team_byte_that_is_no_side_leaves_the_match_without_bots() {
        use crate::v026g::tests as harness;
        let registry = crate::v026g::registry::MatchRegistry::new("127.0.0.1", 1236);
        let mut setup = harness::setup_vs_bots(4, harness::MAP_TDM);
        harness::seat_bots(&mut setup, &[1, 2, 3]);
        let ticket = registry.create(setup).expect("a match");
        let formed = registry.formed(ticket.match_id).expect("its roster");
        let settings = Settings { maps: Some(Maps::new(None)), ..Settings::default() };
        assert!(Walkers::new(&formed, &settings).is_some(), "the match as seated has its bots");
        let mut bad = (*formed).clone();
        bad.places[2].team = 9;
        assert!(Walkers::new(&bad, &settings).is_none(), "team 9 is no side of a match of two teams");
    }

    /// The sections of a world nobody is in.
    fn no_sections() -> survarium::v026g::match_msgs::snapshot::Sections<'static> {
        survarium::v026g::match_msgs::snapshot::Sections {
            active_clients_mask: 0,
            players: &[],
            bullets: &[],
            statistics: &[],
            objects: &[],
            physics: &[],
            rules: &[],
            effects: &[],
        }
    }

    /// A world of Artifact Hunt gives the bots what its rule's own HUD shows at its time, and the rounds won as the points; the same
    /// world on a map without the mode's numbers gives neither.
    #[test]
    fn a_worlds_hunt_reaches_the_bots_as_its_hud() {
        use crate::v026g::bots::view::HuntShown;
        use artefact_hunt_rule::{Event, Place, Position, Rule, Team, Time};
        use survarium::v026g::match_msgs::snapshot::{ArtefactHunt, Rules, SrpState, Timelimit};
        let params = HuntShown::rule_for_test();
        let (start, by) = (Time::from_ms(5_000), Place::new(0).expect("a place"));
        let mut rule = Rule::new(1);
        let mut step = |event| rule = rule.step(params, event).0;
        step(Event::Entered { place: by, team: Team::Zero, now: Time::from_ms(0) });
        step(Event::Start { now: start });
        // The wait is 70 s at the longest.
        let now = Time::from_ms(76_000);
        step(Event::Tick { now });
        step(Event::Take { place: by, now });
        step(Event::Deliver { place: by, now, ground: Position::from_metres([0.0; 3]).expect("on the map") });
        assert_eq!(rule.score(), [1, 0]);
        let rules = Rules {
            timelimit: Timelimit { start: Some(5_000), current: 76_000, players_mask: 1, state: 2 },
            respawn: None,
            gather: None,
            tdm: None,
            own: SrpState::None,
            research: None,
            free_for_all: None,
            freeze_tag: None,
            artefact_hunt: Some(ArtefactHunt::of(&rule)),
            catch_the_battery: None,
            arms_race: None,
            kills_deaths: Vec::new(),
            team_respawn: [true, true],
        };
        let checked = world_validation::Checked::default();
        let facts = |hunt| {
            let decoded = Decoded { sections: no_sections(), statistics: None, rules: Some(rules.clone()) };
            world_facts(76_500, &decoded, &checked, None, None, None, HuntWorld::of(decoded.rules.as_ref(), hunt, 76_500))
        };
        let shown = RoundShown::of_hunt(&rule.hud(params, Time::from_ms(76_500)), params, 76_500);
        assert!(matches!(shown, RoundShown::Restart(_)), "{shown:?}");
        let (with, without) = (facts(Some(params)), facts(None));
        assert_eq!((with.hunt, with.points), (Some(shown), Some([1, 0])));
        assert_eq!((without.hunt, without.points), (None, None));
    }

    /// The world's who-killed-whom table reaches the bots as the games wrote it; a world without one says so.
    #[test]
    fn the_worlds_table_of_kills_reaches_the_bots() {
        use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, Statistics};
        let sections = no_sections();
        let checked = world_validation::Checked::default();
        let place = |place| srp_validate::Place::new(place).expect("a place of the match");
        let mut table = srp_validate::world::death_block::Table::NONE;
        table.count(place(1), srp_validate::world::Death { killer: Some(place(0)), ..Default::default() });
        for deaths in [Some(table.places()[..3].to_vec()), None] {
            let players = vec![PlayerStatistics::default(); 3];
            let statistics = Some(Statistics { players, deaths: deaths.clone(), ..Statistics::default() });
            let facts = world_facts(1_000, &Decoded { sections, statistics, rules: None }, &checked, None, None, None, None);
            assert_eq!((facts.kills, facts.stats.len()), (deaths, 3));
        }
    }

    /// Whether the bot at `place` has its third kit.
    fn has_a_third_kit(bots: &mut Bots, place: usize) -> bool {
        !bots.worn_kit(place, 2, 1_000).is_empty()
    }

    /// A match of the lobby's own kits arms its bots by the profiles it issued, not by their roles: a kit it does not load is no bot's.
    #[test]
    fn a_match_of_the_lobbys_kits_arms_its_bots_by_the_kits_it_issued() {
        use session::v026g::match_kind::{BotsFrom, MatchKind};
        use survarium::v026g::loadouts::RusherKits;
        use survarium::v026g::match_msgs::static_info::KIT_NOT_LOADED;
        let mut setup = crate::v026g::tests::setup(4, crate::v026g::tests::MAP_TDM);
        setup.kind = MatchKind::WithBots(BotsFrom::Play);
        for (n, player) in setup.players.iter_mut().enumerate().skip(2) {
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
            player.profile = bot_profile(n, (n % 2) as u8, BotRole::Flanker, BotEquipment::of(BotTier::Mid, RusherKits::default()));
        }
        let registry = crate::v026g::registry::MatchRegistry::new("127.0.0.1", 1236);
        let ticket = registry.create(setup).expect("a match");
        let three = registry.formed(ticket.match_id).expect("its roster");
        let mut two = (*three).clone();
        two.profiles[3].kits[2].state = KIT_NOT_LOADED;
        let settings = Settings { maps: Some(Maps::new(None)), ..Settings::default() };
        let third_kit = |formed| has_a_third_kit(&mut Walkers::new(formed, &settings).expect("the match has bots").bots, 3);
        assert_eq!((third_kit(&*three), third_kit(&two)), (true, false));
    }

    /// What every other place takes a picked gun for, by its recipe: a drop's by its donor's kit, a gun of Arms Race's ladder by
    /// its holder's own kit on that rung, kind, reach, ammunition and the weight it moves with; a desk build's by none.
    #[test]
    fn a_picked_gun_is_the_one_its_recipe_names() {
        use crate::v026g::bots::reflex::EnemyShot;
        use survarium::v026g::arms_race::{self, Race, Tier};
        use survarium::v026g::bot_skills::profile_kit_speeds;
        use survarium::v026g::loadouts::RusherKits;
        use survarium::v026g::sounds::Muzzle;
        let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
        let camper = bot_profile(1, 0, BotRole::Camper, equipment);
        let mut roll = 0usize;
        let race = Race::draw(Tier::Full, &mut |n| {
            roll += 7;
            roll % n
        })
        .expect("a race");
        let mut racer = bot_profile(2, 0, BotRole::Support, equipment);
        arms_race::arm(&mut racer, &race);
        let profiles = [racer.clone(), camper.clone()];
        let ladder = Some(race.ladder());

        let of_the_camper = Recipe::Kit(weapon_pickup::KitGun {
            place: weapon_pickup::Place::new(1).unwrap(),
            kit: weapon_pickup::Kit::new(2).unwrap(),
            slot: WeaponSlot::First,
        });
        assert_eq!(rung_of(Some(of_the_camper)), None);
        let gun = ProfileGun::picked(of_the_camper, &racer, 0, ladder, &profiles).expect("the donor's in the match");
        assert_eq!((&*gun.profile, gun.kit, gun.slot), (&camper, 2, 7));
        assert!(ProfileGun::picked(of_the_camper, &racer, 0, ladder, &profiles[..1]).is_none(), "no such donor");
        let desk = Recipe::Desk(weapon_pickup::DeskBuild::new(0).unwrap());
        assert!(ProfileGun::picked(desk, &racer, 0, ladder, &profiles).is_none());
        assert_eq!((rung_of(Some(desk)), rung_of(None)), (None, None));

        let mut speeds = std::collections::BTreeSet::new();
        for (gun, rung) in race.ladder().guns().skip(1) {
            let recipe = Recipe::Ladder(weapon_pickup::LadderGun::new(gun.get()).unwrap());
            assert_eq!(rung_of(Some(recipe)), Some(gun));
            let held = ProfileGun::picked(recipe, &racer, 0, ladder, &profiles).expect("a gun of the ladder");
            let weapon = survarium::v026g::weapons::weapon(rung.gun).unwrap();
            let kind = WeaponKind::of_weapon(weapon);
            assert_eq!(held_kind(&held.profile, held.kit, held.slot, true), Some(kind), "{}", weapon.name);
            let dictionary = survarium::v026g::dictionary::Dictionary::shared();
            let muzzle = race.dress(gun).fitted().muzzle.map_or(Muzzle::Own, |_| Muzzle::Device);
            let reach = shot_reach::reach_of_item(dictionary, rung.gun, muzzle);
            assert!(reach.is_some(), "{}", weapon.name);
            assert_eq!(shot_reach::of_profile(&held.profile, held.kit, held.slot), reach, "{}", weapon.name);
            let ammo = &dictionary.item(rung.ammo).unwrap().name;
            let shot = EnemyShot::of_profile(&held.profile, held.kit, held.slot);
            assert_eq!(shot, EnemyShot::named(weapon.name, ammo), "{}", weapon.name);
            assert!(shot.is_some(), "{} fires {ammo}", weapon.name);
            speeds.insert(profile_kit_speeds(&held.profile, 0).unwrap().in_hands(Some(7)).to_bits());
            assert!(ProfileGun::picked(recipe, &racer, 0, None, &profiles).is_none(), "a match of no ladder");
        }
        assert!(speeds.len() > 1, "a body moves with the weight of the gun it holds");
    }

    /// Until a world names a place's kit, what the bots take it for is the kit its first life is in: the lowest the match loads.
    #[test]
    fn a_place_starts_in_its_first_loaded_kit() {
        use survarium::v026g::loadouts::RusherKits;
        use survarium::v026g::match_msgs::static_info::KIT_NOT_LOADED;
        let mut profile = bot_profile(1, 0, BotRole::Support, BotEquipment::of(BotTier::Mid, RusherKits::default()));
        assert_eq!(start_kit(&profile), 0);
        profile.kits[0].state = KIT_NOT_LOADED;
        assert_eq!(start_kit(&profile), 1);
        assert_eq!(weapon_of(&profile, true), weapon_in(&profile, 1, 7, true));
        for kit in &mut profile.kits {
            kit.state = KIT_NOT_LOADED;
        }
        assert_eq!(start_kit(&profile), 0, "no body: any kit does");
    }

    /// A Faction Wars match's bots have its two kits from the start; with a kit one of them cannot use, the match has no bots.
    #[test]
    fn a_faction_wars_match_has_bots_in_its_two_kits_or_none() {
        use session::v026g::match_kind::{BotsFrom, MatchKind};
        use survarium::v026g::loadouts::RusherKits;
        use survarium::v026g::maps::{self, GameMode};
        let map = maps::find(1, maps::weather::EVENING, GameMode::FactionWars).expect("a Faction Wars map");
        let mut setup = crate::v026g::tests::setup(4, map.id);
        setup.kind = MatchKind::WithBots(BotsFrom::Standing);
        for (n, player) in setup.players.iter_mut().enumerate().skip(2) {
            (player.driven, player.session_id, player.account_id) = (true, 0, 0);
            player.profile = bot_profile(n, (n % 2) as u8, BotRole::Flanker, BotEquipment::of(BotTier::Mid, RusherKits::default()));
        }
        let registry = crate::v026g::registry::MatchRegistry::new("127.0.0.1", 1236);
        let ticket = registry.create(setup).expect("a match");
        let formed = registry.formed(ticket.match_id).expect("its roster");
        let settings = Settings { maps: Some(Maps::new(None)), ..Settings::default() };
        let mut walkers = Walkers::new(&formed, &settings).expect("the match has bots");
        assert!(!has_a_third_kit(&mut walkers.bots, 3));
        assert_eq!(walkers.bots.worn_kit(3, 1, 1_000).len(), 1, "the second kit");
        let mut bad = (*formed).clone();
        bad.profiles[3].kits[1].slots[7] = None;
        assert!(Walkers::new(&bad, &settings).is_none(), "a kit with no weapon");
    }

    /// The bots of a match whose twist deals everyone the same kits are told of it: they draw one for every life
    /// ([`Bots::with_twist`]). Those of any other free-for-all are not.
    #[test]
    fn the_bots_of_a_dealt_hand_draw_their_kits() {
        use session::v026g::match_kind::{BotsFrom, MatchKind};
        use survarium::v026g::cowboy::Variation;
        use survarium::v026g::loadouts::RusherKits;
        use survarium::v026g::maps::{self, GameMode, MatchMap};
        use survarium::v026g::twist::{self, OpenPlay, Pick};
        let map = maps::playable_in(GameMode::FreeForAll).find(|map| map.open_play == OpenPlay::Any).expect("a free-for-all's map");
        let map = MatchMap::of(map.id).expect("a playable map");
        let settings = Settings { maps: Some(Maps::new(None)), ..Settings::default() };
        let registry = crate::v026g::registry::MatchRegistry::new("127.0.0.1", 1236);
        for (pick, draws) in [
            (Pick::Roulette, true),
            (Pick::Pistols, true),
            (Pick::Plain, false),
            (Pick::Racket, false),
            (Pick::Cowboy(Variation::Colt), false),
        ] {
            let mut setup = crate::v026g::tests::setup(4, map.map().id);
            setup.played = twist::play(map, 15, pick, &mut |_| 0).expect("a version drawn");
            setup.kind = MatchKind::WithBots(BotsFrom::Play);
            for (n, player) in setup.players.iter_mut().enumerate().skip(1) {
                (player.driven, player.session_id, player.account_id) = (true, 0, 0);
                player.profile = bot_profile(n, 0, BotRole::Support, BotEquipment::of(BotTier::Mid, RusherKits::default()));
            }
            let ticket = registry.create(setup).expect("a match");
            let formed = registry.formed(ticket.match_id).expect("its roster");
            let walkers = Walkers::new(&formed, &settings).expect("the match has bots");
            for place in 1..4 {
                assert_eq!(walkers.bots.draws_its_kits(place), draws, "{pick:?}, place {place}");
            }
            registry.end(ticket.match_id);
        }
    }

    /// [owner-14 row 1] The bots' entry waits while their map is built, and only then: a map ready at the first poll holds
    /// nothing; one being built holds until it is ready, the countdown begins without them, or the cap passes; released,
    /// it stays released.
    #[test]
    fn the_bots_wait_for_their_map_up_to_the_cap() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        assert_eq!(
            MapHold::NotYet.poll(t0, MapRead::Read, MapWait::BeforeCountdown),
            (MapHold::Released, None)
        );
        assert_eq!(
            MapHold::NotYet.poll(t0, MapRead::Reading, MapWait::EnterNow),
            (MapHold::Released, None),
            "a room's, or the countdown began"
        );
        let (held, step) = MapHold::NotYet.poll(t0, MapRead::Reading, MapWait::BeforeCountdown);
        let holding = MapHold::Holding { since: t0, line_due: t0 + MAP_WAIT_LINE_EVERY };
        assert_eq!((held, step), (holding, Some(HoldStep::Began)));
        assert!(!held.released());
        assert_eq!(
            held.poll(at(30), MapRead::Reading, MapWait::BeforeCountdown),
            (held, None)
        );
        let ended = |s, why| (MapHold::Released, Some(HoldStep::Ended { after: Duration::from_secs(s), why }));
        assert_eq!(
            held.poll(at(33), MapRead::Read, MapWait::BeforeCountdown),
            ended(33, HoldEnd::Ready)
        );
        assert_eq!(
            held.poll(at(20), MapRead::Reading, MapWait::EnterNow),
            ended(20, HoldEnd::NotTheirs)
        );
        assert_eq!(
            held.poll(at(MAP_HOLD_CAP.as_secs()), MapRead::Reading, MapWait::BeforeCountdown),
            ended(MAP_HOLD_CAP.as_secs(), HoldEnd::Cap)
        );
        assert_eq!(held.poll(at(100), MapRead::Reading, MapWait::UntilLoaded), (held, None));
        assert_eq!(
            held.poll(at(101), MapRead::Read, MapWait::UntilLoaded),
            ended(101, HoldEnd::Ready)
        );
        assert_eq!(
            MapHold::Released.poll(at(70), MapRead::Reading, MapWait::BeforeCountdown),
            (MapHold::Released, None)
        );
        // A mission waits for as long as its map is read, and a line says every 15 s that it still does.
        let (mut held, _) = MapHold::NotYet.poll(t0, MapRead::Reading, MapWait::MissionOpens);
        for line in 1..=40 {
            let due = line * MAP_WAIT_LINE_EVERY.as_secs();
            assert_eq!(held.poll(at(due - 1), MapRead::Reading, MapWait::MissionOpens), (held, None));
            let step;
            (held, step) = held.poll(at(due), MapRead::Reading, MapWait::MissionOpens);
            assert_eq!(step, Some(HoldStep::Waits { after: Duration::from_secs(due) }));
        }
        assert!(!held.released());
        assert_eq!(held.poll(at(601), MapRead::Read, MapWait::MissionOpens), ended(601, HoldEnd::Ready));
        assert!(!MapHold::GivenUp.released());
        // A map that will never come: a mission gives up at once, and every other match goes on without it.
        let gave_up = (MapHold::GivenUp, Some(HoldStep::GaveUp { after: Duration::ZERO }));
        assert_eq!(MapHold::NotYet.poll(t0, MapRead::Never, MapWait::MissionOpens), gave_up);
        assert_eq!(held.poll(at(3), MapRead::Never, MapWait::MissionOpens).0, MapHold::GivenUp);
        assert_eq!(held.poll(at(3), MapRead::Never, MapWait::UntilLoaded), ended(3, HoldEnd::Ready));
        assert_eq!(MapHold::GivenUp.poll(at(61), MapRead::Read, MapWait::MissionOpens), (MapHold::GivenUp, None));
    }

    /// What the other bots believe of a bot's weapon: its role's, but the
    /// rusher's follows the kit it wears (the SMG is an SMG, the SPAS-12 a
    /// shotgun; A267's bench-only machine gun a rifle, its pistol a pistol),
    /// and the lowest tier's rusher keeps the shotgun it has.
    #[test]
    fn the_rushers_weapon_kind_follows_its_kit() {
        let kind =
            |tier, rusher, role| weapon_of(&bot_profile(1, 0, role, BotEquipment { tier, rusher, mask: BotMask::Table }), false);
        for kit in RusherKit::ALL {
            let wanted = match kit.worn_in(BotTier::Mid) {
                RusherKit::Smg | RusherKit::Alt => WeaponKind::Smg,
                RusherKit::Mg => WeaponKind::Rifle,
                RusherKit::Pistol => WeaponKind::Pistol,
                RusherKit::Slug | RusherKit::Helmet | RusherKit::Control => WeaponKind::Shotgun,
            };
            assert_eq!(
                kind(BotTier::Mid, kit, BotRole::Rusher),
                Some(wanted),
                "{}",
                kit.name()
            );
            // The others by their role, whatever the rusher wears.
            assert_eq!(
                kind(BotTier::Mid, kit, BotRole::Flanker),
                Some(WeaponKind::Smg)
            );
            assert_eq!(
                kind(BotTier::Mid, kit, BotRole::Support),
                Some(WeaponKind::Rifle)
            );
            assert_eq!(
                kind(BotTier::Mid, kit, BotRole::Camper),
                Some(WeaponKind::Sniper)
            );
        }
        assert_eq!(
            kind(BotTier::Low, RusherKit::Smg, BotRole::Rusher),
            Some(WeaponKind::Shotgun)
        );
    }

    /// The profile of a bot with the owner's kit `new` (or the old pockets) and the pocket store given, built explicitly
    /// (`bot_profile` follows the process's `SRP_BOT_KIT` and `SRP_BOT_POCKET_STORE`).
    fn profile_of(
        role: BotRole,
        tier: BotTier,
        new: bool,
        store: survarium::v026g::loadouts::PocketStore,
    ) -> survarium::v026g::match_msgs::static_info::MatchProfile {
        let equipment = BotEquipment { tier, rusher: RusherKit::Smg, mask: BotMask::Table };
        let kits = survarium::v026g::loadouts::bot_kits_in_stored(equipment, role, new, false, store);
        let kits = [&kits[0], &kits[1], &kits[2]];
        survarium::v026g::match_msgs::static_info::MatchProfile::from_loadouts(
            "bot",
            0,
            &kits,
            survarium::v026g::bot_skills::bot_modifiers(&kits),
            survarium::v026g::dictionary::Dictionary::shared(),
            1,
        )
    }

    /// How many grenades a life of the profile's first kit throws with the throw key, and in the next life.
    fn grenades_in_lives(profile: &survarium::v026g::match_msgs::static_info::MatchProfile) -> (u32, u32) {
        use crate::v026g::drive::key;
        let Throws::Bot(mut pockets) = Throws::of_profile(profile, Player::Bot, true) else {
            panic!("a bot's pockets");
        };
        let life = |pockets: &mut KitPockets| {
            let mut thrown = 0;
            while pockets.throw_grenade(key::GRENADE, 0).is_some() && thrown < 10 {
                thrown += 1;
            }
            thrown
        };
        let first = life(&mut pockets);
        pockets.refill();
        (first, life(&mut pockets))
    }

    /// The pockets a bot's profile gives are its kit's, exactly: with the owner's kit only the support carries a grenade,
    /// and only with four pockets open (gear 13-15), the old pockets give every role two; and a new life has the grenade
    /// again exactly when the storage behind the slot has it (the store of 100, not the old count).
    #[test]
    fn a_bots_pockets_are_its_kits_and_a_new_life_follows_the_storage() {
        use survarium::v026g::loadouts::{self, BOT_GRENADE, PocketStore};
        let mut supports_with_one = 0;
        for role in BotRole::ALL {
            for tier in BotTier::ALL {
                // What the owner's kit puts in the pockets the armour opens (`loadouts::bot_pockets`).
                let equipment = BotEquipment { tier, rusher: RusherKit::Smg, mask: BotMask::Table };
                let kit = &loadouts::bot_kits_in_stored(equipment, role, true, false, PocketStore::PerLife)[0];
                let (open, _) = loadouts::pockets(kit);
                let room = loadouts::BotPocketRoom::of_bot(equipment, role, true);
                assert_eq!(room.open, open, "{role:?} {tier:?}: the tests' skills open no pocket");
                let expect_new: u32 = loadouts::bot_pockets(role, room, true)
                    .iter()
                    .filter(|item| item.name == BOT_GRENADE.name)
                    .map(|item| item.count)
                    .sum();
                assert!(expect_new == 0 || role == BotRole::Support, "{role:?} {tier:?}: only the support carries one");
                assert_eq!(loadouts::grenades_in(kit), expect_new, "{role:?} {tier:?}");
                supports_with_one += u32::from(expect_new == 1);
                let at = format!("{role:?} {tier:?}");
                let stocked = profile_of(role, tier, true, PocketStore::PerLife);
                assert_eq!(grenades_in_lives(&stocked), (expect_new, expect_new), "{at}: owner's kit, store of 100");
                let matched = profile_of(role, tier, true, PocketStore::PerMatch);
                assert_eq!(grenades_in_lives(&matched), (expect_new, 0), "{at}: owner's kit, storage at the count");
                let old = profile_of(role, tier, false, PocketStore::PerLife);
                // The old pockets' frag (`loadouts::BOT_GRENADE`): one, an RGD-5 taking two units of a pocket of two.
                let expect_old = u32::from(open >= 3);
                assert_eq!(grenades_in_lives(&old), (expect_old, expect_old), "{at}: the old pockets");
                assert!(matches!(Throws::of_profile(&stocked, Player::Bot, false), Throws::Bot(_)), "{at}");
            }
        }
        assert!(supports_with_one > 0, "some support kit carries the one grenade");
    }

    /// [Gap 6] The weapon kind and shot reach a world's kit in use and hands slot name: the first kit's AK-74U, the second
    /// kit's Mosin, the pistol drawn; a bot of a role keeps its role's kind (without `by_data`), a rusher its kit's weapon.
    #[test]
    fn the_weapon_in_hands_is_the_kits_slot_the_world_names() {
        use survarium::v026g::loadouts::Loadout;
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let first = Loadout::from_names(dictionary, [(7, "ak_74u"), (10, "tt_33")]).expect("a kit");
        let second = Loadout::from_names(dictionary, [(7, "mosin_nagant")]).expect("a kit");
        let profile = survarium::v026g::match_msgs::static_info::MatchProfile::from_loadouts(
            "human",
            0,
            &[&first, &second],
            [0.0; survarium::v026g::skills::MODIFIERS],
            dictionary,
            1,
        );
        // The AK-74U's kind and the Mosin's differ: the kit in use decides.
        assert_eq!(weapon_in(&profile, 0, 7, false), Some(WeaponKind::Smg));
        assert!(weapon_in(&profile, 1, 7, false).is_some_and(|kind| kind != WeaponKind::Smg));
        assert_eq!(weapon_in(&profile, 0, 10, false), Some(WeaponKind::Pistol));
        assert_eq!(weapon_in(&profile, 1, 10, false), None, "an empty slot");
        assert_eq!(weapon_in(&profile, 3, 7, false), None, "no such kit");
        assert!([0, 1].iter().all(|&kit| shot_reach::of_profile(&profile, kit, 7).is_some()));
        let equipment = BotEquipment { tier: BotTier::Mid, rusher: RusherKit::Smg, mask: BotMask::Table };
        let bot = bot_profile(1, 0, BotRole::Camper, equipment);
        assert_eq!(held_kind(&bot, 0, 10, false), WeaponKind::of_role(BotRole::Camper.name()));
        assert_eq!(held_kind(&bot, 0, 7, false), weapon_of(&bot, false), "the start's");
        // A rusher's kind is its kit's weapon, wherever the hands are.
        let rusher = bot_profile(2, 0, BotRole::Rusher, equipment);
        assert_eq!(held_kind(&rusher, 0, 7, false), weapon_in(&rusher, 0, 7, false));
    }

    /// A profile of a human with a kit change: the first kit has no frag, the second one; with `all_kits` off (the
    /// switch `avoid.kit_in_use`) only the first is read and a throw key lists nothing, as at c3dc7241.
    #[test]
    fn a_humans_second_kit_is_read_only_with_the_switch_on() {
        use crate::v026g::drive::key;
        use survarium::v026g::loadouts::{Loadout, POCKET_SLOTS};
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let with = |name: &str| Loadout::from_names(dictionary, [(POCKET_SLOTS[0], name)]).expect("a kit");
        let (first, second) = (with("medkit"), with("rgd-5"));
        let profile = survarium::v026g::match_msgs::static_info::MatchProfile::from_loadouts(
            "human",
            0,
            &[&first, &second],
            [0.0; survarium::v026g::skills::MODIFIERS],
            dictionary,
            1,
        );
        let Throws::Human(mut first_only) = Throws::of_profile(&profile, Player::Human, false) else {
            panic!("pockets");
        };
        assert!(first_only.throw_grenade(key::GRENADE, 0).is_none());
        let Throws::Human(mut all) = Throws::of_profile(&profile, Player::Human, true) else {
            panic!("pockets");
        };
        assert!(all.throw_grenade(key::GRENADE, 0).is_none(), "kit 1 in use: a medkit");
        let kit = all.kit(1).expect("the profile has a second kit");
        all.use_kit(kit);
        assert!(all.throw_grenade(key::GRENADE, 0).is_some(), "kit 2 in use: the frag");
        assert!(all.kit(2).is_none());
    }

    /// On the live game data (`SRP_GAME_DATA`): the 13-15 rusher's P90 and
    /// Kriss are SMGs too. Run alone:
    /// `SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --lib
    /// -- --ignored on_the_live_data_the_rushers_smgs`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_the_rushers_smgs_are_smgs() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        for tier in [BotTier::Mid, BotTier::High] {
            for kit in [RusherKit::Smg, RusherKit::Alt] {
                let profile =
                    bot_profile(1, 0, BotRole::Rusher, BotEquipment { tier, rusher: kit, mask: BotMask::Table });
                assert_eq!(
                    weapon_in(&profile, 0, 7, false),
                    Some(WeaponKind::Smg),
                    "{tier} {}",
                    kit.name()
                );
            }
            for kit in [RusherKit::Slug, RusherKit::Helmet, RusherKit::Control] {
                let profile =
                    bot_profile(1, 0, BotRole::Rusher, BotEquipment { tier, rusher: kit, mask: BotMask::Table });
                assert_eq!(
                    weapon_in(&profile, 0, 7, false),
                    Some(WeaponKind::Shotgun),
                    "{tier} {}",
                    kit.name()
                );
            }
        }
    }

    /// With `SRP_BOT_ROUTES` unset a match's bots get the table in the
    /// mapdata folder; empty or `off`, none; a path, that file.
    #[test]
    fn a_match_takes_the_route_table_in_the_mapdata_folder() {
        let dir = std::env::temp_dir().join(format!("srp-driven-routes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(routes::DEFAULT_FILE);
        std::fs::write(
            &file,
            r#"{"format": 2, "routes": [{"level": "level_03", "mode": 2, "team": 1,
                "lives": 5, "reward": 1.0, "fight": 1.0, "battery": 0.0, "kd": 1.0,
                "died": 0.2, "points": [[1.0, 2.0], [3.0, 4.0]]}]}"#,
        )
        .unwrap();
        let table = route_table(1, None, Some(&dir)).expect("the mapdata folder's table");
        let routes = table.for_map(3, survarium::v026g::maps::RuleMode::Batteries);
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].points.len(), 2);
        assert!(route_table(1, Some("off".as_ref()), Some(&dir)).is_none());
        assert!(route_table(1, Some("".as_ref()), Some(&dir)).is_none());
        assert!(route_table(1, Some(file.as_os_str()), None).is_some_and(|t| t.len() == 1));
        assert!(route_table(1, Some(dir.join("none.json").as_os_str()), Some(&dir)).is_none());
        std::fs::remove_file(&file).unwrap();
        assert!(route_table(1, None, Some(&dir)).is_none());
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn json_table_cache_reuses_unchanged_file_and_invalidates_on_change() {
        let dir = std::env::temp_dir().join(format!("srp-driven-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(routes::DEFAULT_FILE);
        let one_route = r#"{"format": 2, "routes": [{"level": "level_03", "mode": 2, "team": 1,
            "lives": 5, "reward": 1.0, "fight": 1.0, "battery": 0.0, "kd": 1.0,
            "died": 0.2, "points": [[1.0, 2.0], [3.0, 4.0]]}]}"#;
        let two_routes = r#"{"format": 2, "routes": [
            {"level": "level_03", "mode": 2, "team": 1,
             "lives": 5, "reward": 1.0, "fight": 1.0, "battery": 0.0, "kd": 1.0,
             "died": 0.2, "points": [[1.0, 2.0], [3.0, 4.0]]},
            {"level": "level_03", "mode": 2, "team": 0,
             "lives": 5, "reward": 1.0, "fight": 1.0, "battery": 0.0, "kd": 1.0,
             "died": 0.2, "points": [[5.0, 6.0], [7.0, 8.0]]}]}"#;
        std::fs::write(&file, one_route).unwrap();
        let first = route_table(1, None, Some(&dir)).expect("first load");
        let second = route_table(2, None, Some(&dir)).expect("cached load");
        assert!(Arc::ptr_eq(&first, &second), "unchanged file should hit cache");
        assert_eq!(first.len(), 1);
        // Modifying the file invalidates the cache stamp and parses the updated table.
        std::fs::write(&file, two_routes).unwrap();
        let third = route_table(3, None, Some(&dir)).expect("reloaded after edit");
        assert!(!Arc::ptr_eq(&first, &third));
        assert_eq!(third.len(), 2);
        std::fs::remove_file(&file).unwrap();
        assert!(route_table(4, None, Some(&dir)).is_none());
        std::fs::remove_dir(&dir).unwrap();
    }
}
