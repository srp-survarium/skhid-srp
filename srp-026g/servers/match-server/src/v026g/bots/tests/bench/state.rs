//! One match of the bench: what its stages (`tick.rs`, `world.rs`, `poll.rs`, `report.rs`) thread between them.

use super::*;
use super::super::super::view::MatchTime;
use std::collections::BTreeMap;
use std::time::Duration;

/// The match as it runs. A stage takes the fields it works on by name, at its head.
pub(super) struct MatchBench<'a> {
    pub(super) run: &'a Run,
    pub(super) map: &'a MapBench,
    /// The match's name in the lines ([`room_label`]).
    pub(super) room: String,
    /// Who sits at each place.
    pub(super) seats: Vec<Seat>,
    /// `SRP_BENCH_PROTECTION`.
    pub(super) protection_on: bool,
    pub(super) roster: BenchRoster,
    pub(super) bots: Bots,
    pub(super) game: Game,
    /// The points the match started with (`SRP_BENCH_START`).
    pub(super) start: [u32; 2],
    pub(super) late_map: Option<(u32, Arc<super::super::tactics::TacticsBase>)>,
    pub(super) summary: String,
    pub(super) ready_ms: f32,
    pub(super) ready_mb: Option<f64>,
    /// The match's time limit, ms (`SRP_BENCH_SECONDS`): it ends then, or at its mode's goal first ([`Self::goal_reached`]).
    pub(super) limit_ms: u32,
    /// The match's clock, ms.
    pub(super) clock: u32,
    /// `SRP_BENCH_CAMPER_START=spot`: the stand-in camper's lives start on his spot (`open.rs`).
    pub(super) camper_start_spot: bool,
    pub(super) times: Times,
    pub(super) decisions: Decisions,
    pub(super) fight: fight_tally::FightTally,
    pub(super) raids: RaidTally,
    pub(super) events: BenchEvents,
    pub(super) fingerprint: super::super::fingerprint::Fingerprint,
    pub(super) carry: CarryTally,
    /// None once its line is told.
    pub(super) routes: Option<RouteTally>,
    /// None once its line is told.
    pub(super) push: Option<PushTally>,
    pub(super) human: Option<HumanTally>,
    /// A match of lone players' own counts.
    pub(super) lone: Option<LoneTally>,
    pub(super) smoke_habit: Option<standin_smoke::SmokeHabit>,
    pub(super) trap_habit: Option<standin_trap_habit::TrapHabit>,
    pub(super) blocks: BlockTally,
    pub(super) view_error: Option<ViewError>,
    pub(super) hits: HitTally,
    pub(super) owner: owner::OwnerTally,
    pub(super) before: Before,
    pub(super) worlds: Worlds,
    pub(super) takes: Takes,
    pub(super) stood: Stood,
    pub(super) by: ByPlay,
    pub(super) collects: Collects,
    pub(super) holders: Holders,
    pub(super) lives: Lives,
    pub(super) zones: Zones,
}

/// The thread's counters as the match started: they count on over the run.
pub(super) struct Before {
    pub(super) clock_reads_before: u64,
    pub(super) searches_before: path::Searches,
    pub(super) carrier_before: (u64, u64),
    pub(super) crossings_before: [u64; 7],
    pub(super) rays_before: u64,
    pub(super) threat_searches_before: [u64; 4],
    pub(super) threat_checks_before: [u64; 2],
    pub(super) threat_spent_before: [u64; 3],
    pub(super) perch_before: [u64; 33],
}

/// The worlds given to the bots, and what their handling took.
pub(super) struct Worlds {
    pub(super) world_ms: u32,
    pub(super) refresh: Duration,
    pub(super) next_world: u32,
    pub(super) worlds_waiting: u32,
    /// The bots' handling of the worlds (their hurts, hits, stamina, bodies and facts, as `game/driven.rs` hands them
    /// over): its CPU time (`thread_cpu`), the worlds handled, the most one took, and that world's clock and parts (the
    /// hurts, hits and stamina; the bodies, `Bots::fixed`; the facts, `Bots::facts`).
    pub(super) world_bots: Duration,
    pub(super) worlds_fed: u32,
    pub(super) world_bots_max: Duration,
    pub(super) world_max_at: (u32, [Duration; 3]),
    /// The kit in use each place was last shown with (`world.rs`, `kits_in_use`).
    pub(super) kits_shown: Vec<usize>,
}

impl Worlds {
    pub(super) fn start(world_ms: u32, refresh: Duration, next_world: u32, places: usize) -> Self {
        Self {
            world_ms,
            refresh,
            next_world,
            worlds_waiting: 0,
            world_bots: Duration::ZERO,
            worlds_fed: 0,
            world_bots_max: Duration::ZERO,
            world_max_at: (0, [Duration::ZERO; 3]),
            kits_shown: vec![0; places],
        }
    }
}

#[derive(Default)]
pub(super) struct Takes {
    /// Takes: plays ended "could not take it", and stands given up.
    pub(super) take_ends: u32,
    pub(super) stands_given_up: u32,
    pub(super) stands_stale: u32,
    pub(super) theft_looks: u32,
    pub(super) stolen_known: Vec<(usize, u32)>,
    /// World-seconds a stolen battery that fell lay unknown to its
    /// owners (fell alive, at death).
    pub(super) lying_unknown: [u32; 2],
    /// Every play taken (F3: churn).
    pub(super) takes_all: u32,
}

/// The bots that stand with a goal, and the searches that found no way.
pub(super) struct Stood {
    /// Living bots' ticks with a goal to walk to, and those of them
    /// with no route: a bot standing where it means to walk. By team.
    pub(super) goal_ticks: [u64; 2],
    pub(super) stood_ticks: [u64; 2],
    /// Of those, the ticks a route was missing: not while the reflex
    /// had the legs (a fight: it stands where the reflex wants it), not
    /// on a play taken since its last motor tick (no tick yet to plan).
    pub(super) stood_routing: [u64; 2],
    pub(super) stood_by: BTreeMap<String, u64>,
    /// [diag close] Once a second, for each living bot and each living enemy 4-12 m away: moments, no frag, in a fight (a target in sight), quiet and an enemy track within 3 m, quiet and none.
    pub(super) close_truth: [[u64; 5]; 2],
    /// By the bot's play: its searches that found no way (each sets
    /// `NoWayMemory::held` afresh) and its ticks stood at a goal one of them
    /// was for, while it is not searched again (`NO_WAY_RETRY_MS`).
    pub(super) no_way_by: BTreeMap<String, [u64; 2]>,
    /// [goal check] The same by what set the no-way (`NoWayMemory::bench_held_why`): "<play>:<cause>".
    pub(super) no_way_why: BTreeMap<String, [u64; 2]>,
    pub(super) no_way_lines: Vec<u8>,
    pub(super) no_way_seen: Vec<Option<u32>>,
}

impl Stood {
    pub(super) fn start(places: usize) -> Self {
        Self {
            goal_ticks: [0; 2],
            stood_ticks: [0; 2],
            stood_routing: [0; 2],
            stood_by: BTreeMap::new(),
            close_truth: [[0; 5]; 2],
            no_way_by: BTreeMap::new(),
            no_way_why: BTreeMap::new(),
            no_way_lines: vec![0; places],
            no_way_seen: vec![None; places],
        }
    }
}

pub(super) struct ByPlay {
    /// The bots' notes by their first words.
    pub(super) plays: BTreeMap<String, u32>,
    /// By the bot's play: takes (and those scoring under 0.05),
    /// kills, deaths, steals (the objective plays' yield, F2).
    pub(super) by_play: BTreeMap<String, [u32; 5]>,
    /// By team, the attacks on the enemy's container (F0): takes,
    /// living bot ticks on one, those with a teammate on one too,
    /// kills and deaths on one; and all steals; attacks replaced
    /// within 10 s of their take (the churn PR 123 cut).
    pub(super) by_team: [[u64; 7]; 2],
    pub(super) last_take: Vec<Option<(bool, u32)>>,
    /// Living bots' ticks looking at a spawner's spot (Collect at a
    /// `TargetRef::Spawner`), and their deaths while at it.
    pub(super) search_ticks: u64,
    pub(super) search_deaths: u64,
    pub(super) was_alive: Vec<bool>,
    /// Carriers killed with a battery, by the shooter's play.
    pub(super) carrier_kills: BTreeMap<String, u32>,
    /// How many of the match's carrier kills (`Game::carrier_kills`, which grows over the match) are read.
    pub(super) carrier_kills_read: usize,
    /// Living bots' ticks and deaths by their play and team
    /// (`Kind/team`).
    pub(super) play_ticks: BTreeMap<String, u64>,
    pub(super) deaths_by: BTreeMap<String, u32>,
    /// Carriers killed with a battery, by the carrier's team.
    pub(super) carriers_killed: [u32; 2],
    pub(super) carrier_deaths: CarrierDeaths,
}

impl ByPlay {
    pub(super) fn start(game: &Game) -> Self {
        Self {
            plays: BTreeMap::new(),
            by_play: BTreeMap::new(),
            by_team: [[0; 7]; 2],
            last_take: vec![None; game.bodies.len()],
            search_ticks: 0,
            search_deaths: 0,
            was_alive: game.bodies.iter().map(|b| b.alive).collect(),
            carrier_kills: BTreeMap::new(),
            carrier_kills_read: 0,
            play_ticks: BTreeMap::new(),
            deaths_by: BTreeMap::new(),
            carriers_killed: [0; 2],
            carrier_deaths: CarrierDeaths::default(),
        }
    }
}

#[derive(Default)]
pub(super) struct Collects {
    /// Deaths on a Collect of a lying battery with 4 or more living
    /// enemies within 25 m of it, by the team: what
    /// `collect::COLLECT_ENEMY_MARGIN` may cost.
    pub(super) collect_crowd_deaths: [u32; 2],
    /// Deaths on a Collect of a lying battery the bot itself knew 4 or
    /// more enemies by (its remembered tracks within 25 m: the count
    /// `COLLECT_ENEMY_MARGIN` holds it through), by the team; of
    /// those, the ones with 4 or more living enemies there too.
    pub(super) collect_held_deaths: [u32; 2],
    pub(super) collect_held_crowd_deaths: [u32; 2],
    /// Those held deaths by the bot's ground distance to the battery
    /// (up to 3 m, 10 m, farther), and by whether it had an enemy in
    /// sight then (seen, not): which narrower hold would have let it go.
    pub(super) collect_held_dist: [u32; 3],
    pub(super) collect_held_seen: [u32; 2],
    /// Each crowded Collect death: the battery's spot (x, z, m), the
    /// bot's distance to it (m), held (1) or not, an enemy in sight
    /// (1) or not, and the team.
    pub(super) collect_crowd_spots: Vec<[i32; 6]>,
}

/// The container holder (`guard_lead::is_holder_slot`), by team:
/// living holder ticks, those within 22 m of the team's container
/// (on its post: guard spots are 12-20 m out), its deaths, thefts
/// from the team's container while it had a holder alive, and
/// ticks of a need with none (a theft this match, a battery home,
/// no holder alive).
#[derive(Default)]
pub(super) struct Holders {
    pub(super) holder_ticks: [u64; 2],
    pub(super) holder_post_ticks: [u64; 2],
    pub(super) holder_deaths: [u32; 2],
    pub(super) holder_thefts: [u32; 2],
    pub(super) unheld_ticks: [u64; 2],
}

#[derive(Default)]
pub(super) struct Lives {
    /// The bots' seconds alive on a floor, and those on an upper level (`upper::storey_under`: a floor a storey or more
    /// under it), by team, looked at once a second: the `upper:` line, read beside the players' own share (the routes
    /// study's positions).
    pub(super) on_floor_s: [u32; 2],
    pub(super) upper_s: [u32; 2],
    /// Ticks a pair's two bodies are alive more than 60 m apart.
    pub(super) pair_apart: u64,
    /// The same ticks split by the pair's younger life: under `leader_settle_s` (20 s, `plays::buddy`) into it, which is where the
    /// respawn rule (`buddy.respawn_rule`) leaves a follower forward on purpose, and later (the real separation).
    pub(super) pair_apart_settling: u64,
    pub(super) bot_deaths: u32,
    pub(super) bot_ticks: u64,
    pub(super) detour_ticks: u64,
    pub(super) detour_deaths: u32,
    pub(super) threat_changes: u32,
}

/// The zones' own shapes, for their hits on the bodies; batteries
/// taken from floors of zones on all match, and their spots.
pub(super) struct Zones {
    /// The zones' damage to the stand-in's bodies, with
    /// SRP_BENCH_ZONE_DAMAGE=1 only (the client's zones hurt every body
    /// in their sensor: PROVEN, `hit_objects` 0x319AF0, s4-effects
    /// `notes-effects.md` 1.3): off, the bench decides as before.
    pub(super) zone_damage: bool,
    pub(super) anomaly_energy: bool,
    pub(super) inside: Hazards,
    pub(super) zone_takes: u32,
    pub(super) zone_spots: Vec<Vec3>,
    /// [#2081 v6] The stand-in's catches already read for the believed-against-true line.
    pub(super) catches_read: usize,
}

impl MatchBench<'_> {
    /// Whether the match's mode has ended it before its time limit, as the live match ends there: a Research team reached the
    /// goal (the rule's end, after which nothing moves), Artifact Hunt's rule is over, or a lone player won.
    pub(super) fn goal_reached(&self) -> bool {
        self.game.research.as_ref().is_some_and(|research| research.reached_ms().is_some())
            || self.game.hunt.as_ref().is_some_and(|hunt| hunt.result().is_some())
            || self.game.lone.as_ref().is_some_and(|lone| lone.won.is_some())
    }

    /// The match's clock now, s: what is left and the whole of it. Of the bench's time limit; Artifact Hunt's is its rule's, which goes by
    /// the match time whatever the limit is.
    pub(super) fn match_time(&self) -> MatchTime {
        match &self.game.hunt {
            Some(hunt) => hunt.match_time(self.clock),
            None => MatchTime::before_the_end((self.limit_ms - self.clock) as f32 / 1000.0, self.map.limit_s as f32),
        }
    }

    /// The seconds the match was played, whole, rounded up: its time limit, or less when its goal ended it. What the
    /// report's lines a second of play divide by.
    pub(super) fn played_s(&self) -> u32 {
        self.clock.min(self.limit_ms).div_ceil(1000)
    }
}
