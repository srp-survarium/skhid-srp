//! The rules of a match: the time limit, the respawns, the mode's own rule, each place's kills
//! and deaths, the blackboard's two flags (`srp_validate::world::Rules`, the rules section).
//!
//! | kind | most | rows | read by |
//! |---|---|---|---|
//! | the time limit | 1 | `time_limit` 16 | every step (the match's phase and clock) |
//! | a place's respawn | 20 | `until` 4 | the respawn rule's step |
//! | a respawn point | 765 | `inside` 2 | a respawn's choice of a point |
//! | the mode | 1 | `mode` 44 | the mode rule's step |
//! | a battery (modes 2, 3) | 16 | `at` 8 | the gather rule's step, a take, a delivery |
//! | a lying battery | 16 | `battery` 1, `motion` 96; `safe` 64, `users` 21 | physics moves `motion`; `safe` and `users` at a take or a fall out of the world |
//! | a container | 2 | `users` 21, `items` 17 | a delivery |
//! | a research unit (mode 5) | 3 | `capture` 16; `marks` 80 | the rule's step reads `capture`; `marks` when a place goes in or out |
//! | a place's last spawns (modes 8, 19, 20) | 20 | `last` 3 | a free-for-all respawn |
//! | Freeze Tag's, Artifact Hunt's, Catch the Artifact's rule, a range's desk | 1 each | the rule's own type: 232, 180, 144, 1060 | that rule's step; the desk at a pick |
//! | a place's kills and deaths | 20 | `kd` 6 | a death |
//! | the blackboard | 1 | 2 | a death (whether its team respawns) |
//!
//! The bounds: a gather rule's `items_mask` is a u16 (16 batteries); a map has a container for
//! each team; Research has `RR_MAX_ZONES` units.
//!
//! The game has no bound for a map's respawn points: the rule's cook allocates what the map
//! lists (0x2C697D), in three groups with a u32 count each (the rule's +194h, +198h, +19Ch),
//! and the choice of a point takes its room from the stack by that count (0x3171ED). Only
//! patch 142's spawn history names a point by a byte, in the third group alone (0 to 254).
//! The table holds all three groups, so its bound is three times what that byte names, 765;
//! the most a map of the game data has is 75.
//!
//! The section has no inner lengths: its shape is the match's (the mode, the map's batteries
//! and respawn points, the roster's places). The rows hold that shape (the tables' lengths, the
//! [`Mode`]), so the section is written back from them alone.
//!
//! The mode's rule is one enum, [`Mode`], in one cell. A variant carries the rule itself where
//! the rule is small (Team Deathmatch, Research's head, a gather rule's head and mode 3's
//! times, Arms Race). What a rule has many of, or what is large, stands in tables beside it
//! that are empty in every other mode: a keep copies a table's live rows, so a Team Deathmatch
//! world pays 44 bytes for its mode and nothing for the desk a shooting range has (1,060
//! bytes) or for sixteen batteries' transforms (some 3,000). One enum holding all of it would
//! copy its largest variant every tick of every mode.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | the map's batteries are made; in mode 3 one appears (`Timed::step`) | [`State::add_battery`] | a battery's number is its for the match |
//! | a battery is picked up, put in a container, taken out of one, let fall (`picked_up`, `Container::gain`, `Container::lose`, `let_go`) | [`State::move_battery`] | a battery lies exactly while it has a body (`lying`, by battery), and is in exactly the container whose list has it, in the order they came |
//! | somebody begins and ends a use of a container or of a lying battery | the list's `push`, `take`, `clear` | the users in the order they came |
//! | the match is made: its respawn points, units, the mode's rule, the roster's scores | each table's `push` | made once; all else changes in place |

use engine_math::{GameTime, Vec3};
use srp_validate::Finite;
use srp_validate::arms_race_rule;
use srp_validate::world as wire;
use srp_validate::world::freeze::FreezeTag;
use srp_validate::world::{Context, Frame};
use srp_validate::writer::Writer;

use crate::bounds::PLACES;
use crate::column::{Cell, Full, List, Row};
use crate::error::{DecodeFault, EncodeFault, Refused};
use crate::id::{Place, PlaceSet};
use crate::units::Moment;
use crate::{fixed, group, index, row, sorted, state_row, table};

/// The batteries a gather rule has at most: its mask's bits.
pub const MAX_BATTERIES: usize = wire::Gather::BATTERIES;
pub const CONTAINERS: usize = wire::Gather::CONTAINERS;
pub const MAX_UNITS: usize = wire::Research::UNITS;
/// The respawn points of a map's three groups, each as many as one byte names (the module's
/// doc).
pub const MAX_RESPAWN_POINTS: usize = 3 * 255;

index! {
    /// A respawn point of the map: its rank in the rule's three groups (team 0's, team 1's,
    /// team 2's), each in the map's order.
    pub struct PointIx(u16) < MAX_RESPAWN_POINTS;
    /// A battery by its number.
    pub struct BatteryIx(u8) < MAX_BATTERIES;
    /// A battery lying in the world: its rank among those.
    pub struct LyingIx(u8) < MAX_BATTERIES;
    /// A container by its id in the rule's vector (the map's, not its team).
    pub struct ContainerIx(u8) < CONTAINERS;
    /// A research unit by its `cp_id`.
    pub struct UnitIx(u8) < MAX_UNITS;
    /// The one rule of a table that holds the mode's rule, or nothing in another mode.
    pub struct Only(u8) < 1;
}

/// One of the match's two teams: the rule's own (`game_core::tickets::Side`), which the
/// statistics name a team by too.
pub use game_core::tickets::Side as Team;

/// Where the match is, with when that began (`timelimit_rule_core::m_current_state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Before the match is ready.
    Inactive,
    WaitingForPlayers { since: GameTime },
    Countdown { since: GameTime },
    /// Play.
    InProcess { since: GameTime },
}

/// Where a battery is, as the gather rule has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryAt {
    /// A player has it: the rule holds nothing of it, his state does.
    Carried,
    InContainer { container: ContainerIx, spotted: u32 },
    /// In the world: one row of [`LyingBatteries`] is its body.
    Lying { spotted: u32 },
}

row! {
    /// The time limit rule.
    pub struct TimeLimit[size 16, align 4] {
        pub phase: Phase = Phase::Inactive,
        /// The rule's last tick: the world's time.
        pub now: GameTime = GameTime(0),
        /// The places that entered and have not left.
        pub players: PlaceSet = PlaceSet::EMPTY,
    }

    /// A gather rule's own state (modes 2 and 3).
    pub struct GatherHead[size 8, align 4] {
        /// `m_spawner_random.seed()`.
        pub seed: u32 = 0,
        /// The batteries in each team's container.
        pub team_points: [u8; 2] = [0; 2],
        pub spare: [u8; 2] = [0; 2],
    }

    /// Mode 3's own state: when its batteries appear. How many have is the batteries' count.
    pub struct Timed[size 20, align 4] {
        pub match_start: GameTime = GameTime(0),
        pub next_spawn: GameTime = GameTime(0),
        pub spawn_time_ms: u32 = 0,
        pub spawn_variation_ms: u32 = 0,
        pub started: bool = false,
        pub spare: [u8; 3] = [0; 3],
    }

    /// Team Deathmatch's rule.
    pub struct Tdm[size 12, align 4] {
        pub alive: PlaceSet = PlaceSet::EMPTY,
        pub active: PlaceSet = PlaceSet::EMPTY,
        pub tickets: [u16; 2] = [0; 2],
    }

    /// Research's rule but its units.
    pub struct ResearchHead[size 20, align 4] {
        /// Each team's points, millionths.
        pub points: [u32; 2] = [0; 2],
        /// When the match ends, once a team has the goal.
        pub ends: Option<Moment> = None,
        /// The places that entered and have not left.
        pub entered: PlaceSet = PlaceSet::EMPTY,
        /// The points shown, whole.
        pub scores: [u16; 2] = [0; 2],
    }

    /// A lying battery's body: what physics moves.
    pub struct Motion[size 96, align 4] {
        pub transform: [f32; 16] = [0.0; 16],
        pub linear_velocity: Vec3 = Vec3::ZERO,
        pub angular_velocity: Vec3 = Vec3::ZERO,
        pub deactivation_time: f32 = 0.0,
        /// The body's activation state.
        pub activation_state: u32 = 0,
    }

    /// A research unit's capture.
    pub struct Capture[size 16, align 4] {
        /// The capture of `taking`, 0 to a whole one (`srp_validate::world::Research::FULL`).
        pub progress: u32 = 0,
        /// Each team's places inside.
        pub inside: [PlaceSet; 2] = [PlaceSet::EMPTY; 2],
        pub taking: Option<Team> = None,
        pub owner: Option<Team> = None,
        pub spare: [u8; 2] = [0; 2],
    }

    /// A roster place's count in the kd stats rule.
    pub struct KillsDeaths[size 6, align 2] {
        pub kills: u16 = 0,
        pub deaths: u16 = 0,
        pub online: bool = false,
        pub spare: u8 = 0,
    }
}

/// The mode's own rule. What a variant does not carry stands in the tables its doc names,
/// which are empty in every other mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Mode 2: [`State::batteries`], [`State::lying`], [`State::containers`].
    Gather(GatherHead),
    /// Mode 3: the same, with when its batteries appear.
    TimedGather { head: GatherHead, timed: Timed },
    /// Mode 4.
    Tdm(Tdm),
    /// Mode 5: [`State::units`].
    Research(ResearchHead),
    /// Mode 8: no rule of its own but [`State::spawns`].
    FreeForAll,
    /// Mode 12: [`State::freeze_tag`].
    FreezeTag,
    /// Mode 13: [`State::artefact_hunt`].
    ArtefactHunt,
    /// Mode 19: [`State::spawns`] and [`State::catch_the_battery`].
    CatchTheBattery,
    /// Mode 20: [`State::spawns`] and each place's rung.
    ArmsRace(arms_race_rule::Rule),
    /// A shooting range (mode 4 with the desk): [`State::desk`], then the tdm rule.
    Range(Tdm),
}

state_row! {
    Team[size 1, align 1] = Team::First;
    Option<Team>[size 1, align 1] = None;
    Phase[size 8, align 4] = Phase::Inactive;
    BatteryAt[size 8, align 4] = BatteryAt::Carried;
    // Its largest variant is Arms Race's rule: a rung of two bytes for each place.
    Mode[size 44, align 4] = Mode::FreeForAll;
    wire::LastSpawns[size 3, align 1] = wire::LastSpawns::None;
    FreezeTag[size 232, align 4] = FreezeTag::EMPTY;
    artefact_hunt_rule::Rule[size 180, align 4] = artefact_hunt_rule::Rule::new(0);
    catch_battery_rule::Rule[size 144, align 4] = catch_battery_rule::Rule::NEW;
    range_desk::State[size 1060, align 4] = range_desk::State::EMPTY;
}

fixed! {
    /// Who waits for a respawn, and until when.
    pub struct Waits[Place; PLACES] {
        hot until: Option<Moment>,
    }

    pub struct Containers[ContainerIx; CONTAINERS] {
        /// The places using it, in their order.
        cold users: List<Place, PLACES>,
        /// The batteries in it, in the order they came.
        cold items: List<BatteryIx, MAX_BATTERIES>,
    }

    /// The points each place last spawned at in a free-for-all, the latest first.
    pub struct Spawns[Place; PLACES] {
        cold last: wire::LastSpawns,
    }
}

table! {
    /// The map's respawn points: each one's two counts of who is inside its zones. Made with
    /// the map; the counts change in place.
    pub struct RespawnPoints[PointIx; MAX_RESPAWN_POINTS] of RespawnPoint with set {
        hot inside: [u8; 2],
    }

    /// The batteries of modes 2 and 3 by number: the map's, in mode 3 those placed so far
    /// ([`State::add_battery`]). A battery's number is its for the match.
    pub struct Batteries[BatteryIx; MAX_BATTERIES] of Battery with nothing {
        hot at: BatteryAt,
    }

    /// Research's units: made with the map.
    pub struct Units[UnitIx; MAX_UNITS] of Unit with set {
        hot capture: Capture,
        /// Each place's mark: its share of the capture when it went in.
        cold marks: [u32; PLACES],
    }

    /// Freeze Tag's rule, from the match's start in its mode.
    pub struct FreezeTagRule[Only; 1] of FreezeTagRow with set {
        hot rule: FreezeTag,
    }

    pub struct ArtefactHuntRule[Only; 1] of ArtefactHuntRow with set {
        hot rule: artefact_hunt_rule::Rule,
    }

    pub struct CatchTheBatteryRule[Only; 1] of CatchTheBatteryRow with set {
        hot rule: catch_battery_rule::Rule,
    }

    /// A shooting range's weapon desk: the match's builds and each place's.
    pub struct Desk[Only; 1] of DeskRow with set {
        cold desk: range_desk::State,
    }

    /// Each roster place's kills and deaths: as many rows as the roster has places, from the
    /// match's start.
    pub struct Scores[Place; PLACES] of Score with set {
        hot kd: KillsDeaths,
    }
}

sorted! {
    /// The bodies of the batteries that lie in the world, by battery: one for each
    /// [`BatteryAt::Lying`].
    pub struct LyingBatteries[LyingIx; MAX_BATTERIES] of LyingBattery by battery: BatteryIx {
        hot motion: Motion,
        /// `m_last_safe_transform`.
        cold safe: [f32; 16],
        /// The places using it, in their order.
        cold users: List<Place, PLACES>,
    }
}

group! {
    /// The rules section of a world.
    pub struct State {
        pub time_limit: Cell<TimeLimit> = Cell::EMPTY,
        pub waits: Waits = Waits::EMPTY,
        /// `m_respawn_random.seed()`.
        pub respawn_seed: Cell<u32> = Cell::EMPTY,
        pub respawn_points: RespawnPoints = RespawnPoints::EMPTY,
        pub mode: Cell<Mode> = Cell::EMPTY,
        pub batteries: Batteries = Batteries::EMPTY,
        pub lying: LyingBatteries = LyingBatteries::EMPTY,
        pub containers: Containers = Containers::EMPTY,
        pub units: Units = Units::EMPTY,
        pub spawns: Spawns = Spawns::EMPTY,
        pub freeze_tag: FreezeTagRule = FreezeTagRule::EMPTY,
        pub artefact_hunt: ArtefactHuntRule = ArtefactHuntRule::EMPTY,
        pub catch_the_battery: CatchTheBatteryRule = CatchTheBatteryRule::EMPTY,
        pub desk: Desk = Desk::EMPTY,
        pub scores: Scores = Scores::EMPTY,
        /// The blackboard's `team_1_respawn`, `team_2_respawn`: whether each team may still
        /// respawn.
        pub team_respawn: Cell<[bool; 2]> = Cell::EMPTY,
    }
}

/// Where a battery goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BatteryTo {
    /// Into a player's hands (`Battery::picked_up`, `Container::lose`): his state has it from
    /// now ([`crate::players::head::State::carry`]).
    Hands,
    /// Into a container (`Container::gain`): behind those in it.
    Container {
        container: ContainerIx,
        spotted: u32,
    },
    /// Onto the ground (`let_go`, or a battery that appears): a body of its own, used by
    /// nobody yet.
    Ground {
        spotted: u32,
        motion: Motion,
        safe: [f32; 16],
    },
}

const NO_BATTERY: Refused = Refused::Missing { table: "Batteries" };

impl State {
    /// The body of battery `battery`, if it lies in the world.
    pub fn lying_body(&self, battery: BatteryIx) -> Option<LyingIx> {
        self.lying.find(battery)
    }

    /// Where `battery` is now is `to`, and nowhere else: out of the container that had it
    /// (those behind it move up) or off the ground (its body and who used it go), and into
    /// the hands, a container's end or onto the ground.
    fn put(&mut self, battery: BatteryIx, to: BatteryTo) -> Result<(), Refused> {
        if let BatteryTo::Container { container, .. } = to
            && self.containers.items[container].len() == MAX_BATTERIES
        {
            return Err(Refused::Full(Full {
                table: "a container's batteries",
                capacity: MAX_BATTERIES,
            }));
        }
        match self.batteries.at[battery] {
            BatteryAt::Carried => {}
            BatteryAt::InContainer { container, .. } => {
                self.containers.items[container].take(&battery);
            }
            BatteryAt::Lying { .. } => {
                self.lying.take(battery);
            }
        }
        self.batteries.at[battery] = match to {
            BatteryTo::Hands => BatteryAt::Carried,
            BatteryTo::Container { container, spotted } => {
                self.containers.items[container].push(battery, "a container's batteries")?;
                BatteryAt::InContainer { container, spotted }
            }
            BatteryTo::Ground {
                spotted,
                motion,
                safe,
            } => {
                // A battery has one body at most, and the table a row for each battery.
                self.lying.put(LyingBattery {
                    battery,
                    motion,
                    safe,
                    users: List::EMPTY,
                })?;
                BatteryAt::Lying { spotted }
            }
        };
        Ok(())
    }

    /// A battery goes somewhere else (`Battery::picked_up`, `Container::gain` and `lose`,
    /// `let_go`). A battery lies exactly while it has a body, and is in exactly the container
    /// whose list has it.
    pub fn move_battery(&mut self, battery: BatteryIx, to: BatteryTo) -> Result<(), Refused> {
        if battery.index() >= self.batteries.len() {
            return Err(NO_BATTERY);
        }
        self.put(battery, to)
    }

    /// One more battery, with the next number: the map's at the match's start, and in mode 3
    /// one that appears (`Timed::step`).
    pub fn add_battery(&mut self, to: BatteryTo) -> Result<BatteryIx, Refused> {
        let battery = self.batteries.put_in(
            usize::MAX,
            Battery {
                at: BatteryAt::Carried,
            },
        )?;
        match self.put(battery, to) {
            Ok(()) => Ok(battery),
            Err(refused) => {
                self.batteries.take_out(battery.index(), 1);
                Err(refused)
            }
        }
    }
}

fn place(place: srp_validate::Place) -> Result<Place, DecodeFault> {
    Place::of_wire(place.get()).ok_or(DecodeFault::Unchecked)
}

fn places(places: srp_validate::Places) -> Result<PlaceSet, DecodeFault> {
    PlaceSet::of_wire(places.bits()).ok_or(DecodeFault::Unchecked)
}

fn users(from: &[srp_validate::Place]) -> Result<List<Place, PLACES>, DecodeFault> {
    let mut list = <List<Place, PLACES> as crate::column::Row>::EMPTY;
    for user in from {
        list.push(place(*user)?, "a usable object's users")?;
    }
    Ok(list)
}

fn team(team: srp_validate::Team) -> Team {
    match team {
        srp_validate::Team::First => Team::First,
        srp_validate::Team::Second => Team::Second,
    }
}

fn tdm(rule: &wire::Tdm) -> Result<Tdm, DecodeFault> {
    Ok(Tdm {
        alive: places(rule.alive_players())?,
        active: places(rule.active_players())?,
        tickets: rule.team_tickets(),
    })
}

fn spawns(history: &wire::SpawnHistory, into: &mut Spawns) -> Result<(), DecodeFault> {
    for each in srp_validate::Place::all() {
        into.last[place(each)?] = history.of(each);
    }
    Ok(())
}

pub(crate) fn decode(frame: &Frame<'_>, context: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let read = wire::Rules::read(&frame.rules(), context).map_err(|_| DecodeFault::Unchecked)?;

    let limit = read.timelimit();
    into.time_limit.set(TimeLimit {
        phase: match limit.phase() {
            wire::Phase::Inactive => Phase::Inactive,
            wire::Phase::WaitingForPlayers { since_ms } => Phase::WaitingForPlayers { since: GameTime(since_ms) },
            wire::Phase::Countdown { since_ms } => Phase::Countdown { since: GameTime(since_ms) },
            wire::Phase::InProcess { since_ms } => Phase::InProcess { since: GameTime(since_ms) },
        },
        now: GameTime(limit.current_time_ms()),
        players: places(limit.players())?,
    });

    let respawn = read.respawn();
    for each in srp_validate::Place::all() {
        // A waiting place has a time that is not the game's "never" (`Respawn::read_head`).
        let until = respawn.time_ms(each).map(|ms| Moment::of_wire(ms).ok_or(DecodeFault::Unchecked));
        into.waits.until[place(each)?] = until.transpose()?;
    }
    into.respawn_seed.set(respawn.seed());
    into.respawn_points.clear();
    for inside in respawn.points() {
        into.respawn_points.push(RespawnPoint { inside: *inside })?;
    }

    into.batteries.clear();
    into.lying.clear();
    into.units.clear();
    into.freeze_tag.clear();
    into.artefact_hunt.clear();
    into.catch_the_battery.clear();
    into.desk.clear();
    for id in ContainerIx::all() {
        into.containers.clear(id);
    }
    for id in Place::all() {
        into.spawns.clear(id);
    }
    let mode = match read.mode_rule() {
        wire::ModeRule::Gather(gather) => {
            let head = GatherHead { seed: gather.seed(), team_points: gather.team_points(), spare: [0; 2] };
            for (number, battery) in gather.batteries().iter().enumerate() {
                let spotted = gather.spotted_mask(number);
                let at = match battery {
                    wire::Battery::Carried => BatteryAt::Carried,
                    wire::Battery::InContainer(container) => BatteryAt::InContainer {
                        container: ContainerIx::new(usize::from(container.get())).ok_or(DecodeFault::Unchecked)?,
                        spotted: spotted.ok_or(DecodeFault::Unchecked)?,
                    },
                    wire::Battery::Free(_) => BatteryAt::Lying { spotted: spotted.ok_or(DecodeFault::Unchecked)? },
                };
                let id = into.batteries.put_in(usize::MAX, Battery { at })?;
                if let wire::Battery::Free(free) = battery {
                    into.lying.put(LyingBattery {
                        motion: Motion {
                            transform: free.transform().map(Finite::get),
                            linear_velocity: Vec3::from_array(free.linear_velocity().map(Finite::get)),
                            angular_velocity: Vec3::from_array(free.angular_velocity().map(Finite::get)),
                            deactivation_time: free.deactivation_time().get(),
                            activation_state: free.activation_state(),
                        },
                        battery: id,
                        safe: free.last_safe_transform().map(Finite::get),
                        users: users(free.users())?,
                    })?;
                }
            }
            for (id, container) in ContainerIx::all().zip(gather.containers()) {
                into.containers.users[id] = users(container.users())?;
                let mut items = <List<BatteryIx, MAX_BATTERIES> as crate::column::Row>::EMPTY;
                for item in container.items() {
                    let battery = BatteryIx::new(usize::from(*item)).ok_or(DecodeFault::Unchecked)?;
                    items.push(battery, "a container's batteries")?;
                }
                into.containers.items[id] = items;
            }
            match gather.timed() {
                None => Mode::Gather(head),
                Some(timed) => Mode::TimedGather {
                    head,
                    timed: Timed {
                        match_start: GameTime(timed.match_start_ms()),
                        next_spawn: GameTime(timed.next_spawn_ms()),
                        spawn_time_ms: timed.spawn_time_ms(),
                        spawn_variation_ms: timed.spawn_variation_ms(),
                        started: timed.started(),
                        spare: [0; 3],
                    },
                },
            }
        }
        wire::ModeRule::Tdm(rule) => Mode::Tdm(tdm(rule)?),
        wire::ModeRule::Research(research) => {
            for unit in research.units() {
                let [first, second] = unit.inside();
                into.units.push(Unit {
                    capture: Capture {
                        progress: unit.progress(),
                        inside: [places(first)?, places(second)?],
                        taking: unit.taking().map(team),
                        owner: unit.owner().map(team),
                        spare: [0; 2],
                    },
                    marks: *unit.marks(),
                })?;
            }
            Mode::Research(ResearchHead {
                points: research.points(),
                ends: research.end_ms().map(|ms| Moment::of_wire(ms).ok_or(DecodeFault::Unchecked)).transpose()?,
                entered: places(research.entered())?,
                scores: research.scores(),
            })
        }
        wire::ModeRule::FreeForAll(history) => {
            spawns(history, &mut into.spawns)?;
            Mode::FreeForAll
        }
        wire::ModeRule::FreezeTag(rule) => {
            into.freeze_tag.push(FreezeTagRow { rule: *rule })?;
            Mode::FreezeTag
        }
        wire::ModeRule::ArtefactHunt(rule) => {
            into.artefact_hunt.push(ArtefactHuntRow { rule: *rule })?;
            Mode::ArtefactHunt
        }
        wire::ModeRule::CatchTheBattery(catch) => {
            spawns(catch.history(), &mut into.spawns)?;
            into.catch_the_battery.push(CatchTheBatteryRow { rule: *catch.rule() })?;
            Mode::CatchTheBattery
        }
        wire::ModeRule::ArmsRace(race) => {
            spawns(race.history(), &mut into.spawns)?;
            Mode::ArmsRace(*race.rule())
        }
        wire::ModeRule::Range(range) => {
            into.desk.push(DeskRow { desk: *range.desk() })?;
            Mode::Range(tdm(range.tdm())?)
        }
    };
    into.mode.set(mode);

    into.scores.clear();
    for kd in read.kills_deaths() {
        into.scores.push(Score {
            kd: KillsDeaths { kills: kd.kills(), deaths: kd.deaths(), online: kd.online(), spare: 0 },
        })?;
    }
    into.team_respawn.set(read.team_respawn());
    Ok(())
}

fn wire_place(place: Place) -> Result<srp_validate::Place, EncodeFault> {
    srp_validate::Place::new(place.wire()).ok_or(EncodeFault::Unsayable("a place past the wire's"))
}

fn wire_places(places: PlaceSet) -> Result<srp_validate::Places, EncodeFault> {
    srp_validate::Places::new(places.wire()).ok_or(EncodeFault::Unsayable("a place past the wire's"))
}

fn wire_team(team: Team) -> srp_validate::Team {
    match team {
        Team::First => srp_validate::Team::First,
        Team::Second => srp_validate::Team::Second,
    }
}

/// A list of users as the wire's places, and how many of them there are.
fn wire_users(users: &List<Place, PLACES>) -> Result<([srp_validate::Place; PLACES], usize), EncodeFault> {
    let mut out = [srp_validate::Place::FIRST; PLACES];
    for (out, user) in out.iter_mut().zip(users.iter()) {
        *out = wire_place(*user)?;
    }
    Ok((out, users.len()))
}

fn wire_history(spawns: &Spawns) -> wire::SpawnHistory {
    wire::SpawnHistory::of_places(*spawns.last.all())
}

fn write_tdm(out: &mut Writer<'_>, rule: &Tdm) -> Result<(), EncodeFault> {
    Ok(wire::Tdm::write(out, rule.tickets, wire_places(rule.alive)?, wire_places(rule.active)?)?)
}

/// The mode names a rule its table does not hold.
const NO_RULE: EncodeFault = EncodeFault::Unsayable("the mode's rule is not in its table");

fn write_gather(from: &State, head: &GatherHead, timed: Option<&Timed>, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let not_carried = from
        .batteries
        .ids()
        .filter(|id| from.batteries.at[*id] != BatteryAt::Carried)
        .fold(0u16, |mask, id| mask | 1 << id.index());
    // Mode 3's `m_available_victory_items_count` is the batteries placed so far: those the rule has.
    let available = timed.map(|_| from.batteries.len() as u32);
    wire::Gather::write_head(out, head.seed, head.team_points, available, not_carried)?;
    for id in from.batteries.ids() {
        match from.batteries.at[id] {
            BatteryAt::Carried => {}
            BatteryAt::InContainer { container, spotted } => {
                let container = wire::ContainerId::of(container.index() as u8)
                    .ok_or(EncodeFault::Unsayable("a container the wire has not"))?;
                wire::Gather::write_battery_in_container(out, spotted, container)?;
            }
            BatteryAt::Lying { spotted } => {
                let body = from.lying_body(id).ok_or(EncodeFault::Unsayable("a lying battery without its body"))?;
                let LyingBattery { motion, safe, users, .. } = from.lying.row(body);
                let (users, count) = wire_users(&users)?;
                wire::FreeBatteryFields {
                    spotted_mask: spotted,
                    last_safe_transform: safe,
                    transform: motion.transform,
                    linear_velocity: motion.linear_velocity.to_array(),
                    angular_velocity: motion.angular_velocity.to_array(),
                    deactivation_time: motion.deactivation_time,
                    activation_state: motion.activation_state,
                    users: &users[..count],
                }
                .write(out)?;
            }
        }
    }
    for id in ContainerIx::all() {
        let (users, count) = wire_users(&from.containers.users[id])?;
        let mut items = [0u8; MAX_BATTERIES];
        let held = &from.containers.items[id];
        for (out, item) in items.iter_mut().zip(held.iter()) {
            *out = item.index() as u8;
        }
        wire::Container::write(out, &users[..count], &items[..held.len()])?;
    }
    if let Some(timed) = timed {
        wire::Timed::write(
            out,
            timed.match_start.0,
            timed.next_spawn.0,
            timed.spawn_time_ms,
            timed.spawn_variation_ms,
            timed.started,
        )?;
    }
    Ok(())
}

pub(crate) fn encode(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let limit = from.time_limit.get();
    let phase = match limit.phase {
        Phase::Inactive => wire::Phase::Inactive,
        Phase::WaitingForPlayers { since } => wire::Phase::WaitingForPlayers { since_ms: since.0 },
        Phase::Countdown { since } => wire::Phase::Countdown { since_ms: since.0 },
        Phase::InProcess { since } => wire::Phase::InProcess { since_ms: since.0 },
    };
    wire::Timelimit::write(out, phase, limit.now.0, wire_places(limit.players)?)?;

    let times = from.waits.until.all().map(|until| until.map(Moment::ms));
    wire::Respawn::write_head(out, &times, *from.respawn_seed.get())?;
    for id in from.respawn_points.ids() {
        wire::Respawn::write_point(out, from.respawn_points.inside[id])?;
    }

    match from.mode.get() {
        Mode::Gather(head) => write_gather(from, head, None, out)?,
        Mode::TimedGather { head, timed } => write_gather(from, head, Some(timed), out)?,
        Mode::Tdm(rule) => write_tdm(out, rule)?,
        Mode::Research(head) => {
            wire::Research::write_head(
                out,
                head.points,
                head.scores,
                head.ends.map(Moment::ms),
                wire_places(head.entered)?,
                from.units.len() as u8,
            )?;
            for id in from.units.ids() {
                let Unit { capture, marks } = from.units.row(id);
                let [first, second] = capture.inside;
                wire::ResearchUnitFields {
                    progress: capture.progress,
                    taking: capture.taking.map(wire_team),
                    owner: capture.owner.map(wire_team),
                    inside: [wire_places(first)?, wire_places(second)?],
                    marks,
                }
                .write(out)?;
            }
        }
        Mode::FreeForAll => out.bytes(&wire_history(&from.spawns).bytes())?,
        // Version 4, the one a game writes. A world of version 3 (read, with no team down to
        // its last one yet) is written back as 4: ten bytes more. None of the 94 recorded
        // Freeze Tag worlds is one.
        Mode::FreezeTag => {
            let only = from.freeze_tag.id(0).ok_or(NO_RULE)?;
            out.bytes(&from.freeze_tag.rule[only].bytes())?;
        }
        Mode::ArtefactHunt => {
            let only = from.artefact_hunt.id(0).ok_or(NO_RULE)?;
            wire::write_artefact_hunt(out, &from.artefact_hunt.rule[only])?;
        }
        Mode::CatchTheBattery => {
            let only = from.catch_the_battery.id(0).ok_or(NO_RULE)?;
            wire::CatchTheBattery::write(out, &wire_history(&from.spawns), &from.catch_the_battery.rule[only])?;
        }
        Mode::ArmsRace(rule) => wire::ArmsRace::write(out, &wire_history(&from.spawns), rule)?,
        Mode::Range(rule) => {
            let only = from.desk.id(0).ok_or(NO_RULE)?;
            wire::Range::write(
                out,
                &from.desk.desk[only],
                rule.tickets,
                wire_places(rule.alive)?,
                wire_places(rule.active)?,
            )?;
        }
    }

    for id in from.scores.ids() {
        let KillsDeaths { kills, deaths, online, .. } = from.scores.kd[id];
        wire::KillsDeaths::write(out, kills, deaths, online)?;
    }
    wire::write_team_respawn(out, *from.team_respawn.get())?;
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

impl crate::told::Tells for Phase {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Phase::Inactive => to.byte(0),
            Phase::WaitingForPlayers { since } => {
                to.byte(1);
                crate::told::Tells::tell(since, to);
            }
            Phase::Countdown { since } => {
                to.byte(2);
                crate::told::Tells::tell(since, to);
            }
            Phase::InProcess { since } => {
                to.byte(3);
                crate::told::Tells::tell(since, to);
            }
        }
    }
}

impl crate::told::Tells for BatteryAt {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            BatteryAt::Carried => to.byte(0),
            BatteryAt::InContainer { container, spotted } => {
                to.byte(1);
                crate::told::Tells::tell(container, to);
                crate::told::Tells::tell(spotted, to);
            }
            BatteryAt::Lying { spotted } => {
                to.byte(2);
                crate::told::Tells::tell(spotted, to);
            }
        }
    }
}

impl crate::told::Tells for Mode {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            Mode::Gather(v0) => {
                to.byte(0);
                crate::told::Tells::tell(v0, to);
            }
            Mode::TimedGather { head, timed } => {
                to.byte(1);
                crate::told::Tells::tell(head, to);
                crate::told::Tells::tell(timed, to);
            }
            Mode::Tdm(v0) => {
                to.byte(2);
                crate::told::Tells::tell(v0, to);
            }
            Mode::Research(v0) => {
                to.byte(3);
                crate::told::Tells::tell(v0, to);
            }
            Mode::FreeForAll => to.byte(4),
            Mode::FreezeTag => to.byte(5),
            Mode::ArtefactHunt => to.byte(6),
            Mode::CatchTheBattery => to.byte(7),
            Mode::ArmsRace(v0) => {
                to.byte(8);
                crate::told::Tells::tell(v0, to);
            }
            Mode::Range(v0) => {
                to.byte(9);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! The modes no recorded world has: Catch the Artifact, Arms Race and a shooting range. Each
    //! rule's state is made by its own crate; the section around it is one the format's reader
    //! and its check of the rules take.

    use std::vec;
    use std::vec::Vec;

    use srp_validate::mode;
    use srp_validate::world::{Desk, LastSpawns, SpawnPoint};

    use super::*;

    const TIME: u32 = 100_000;
    const PLACES: usize = 4;
    const POINTS: usize = 3;

    fn context(game_mode: u8) -> Context<'static> {
        Context {
            time: TIME,
            places: PLACES,
            game_mode,
            batteries: 0,
            respawn_points: Some(POINTS),
            team_2_points: Some(POINTS),
            profiles: None,
            artefacts: None,
            objects: None,
            inventory: None,
            dict_ids: None,
            artefact_hunt: None,
            catch_the_battery: None,
            desk: Desk::Off,
            clips: None,
        }
    }

    fn history() -> wire::SpawnHistory {
        let mut places = [LastSpawns::None; crate::bounds::PLACES];
        places[1] = LastSpawns::One(SpawnPoint::new(2).unwrap());
        places[3] = LastSpawns::Two(SpawnPoint::new(0).unwrap(), SpawnPoint::new(1).unwrap());
        wire::SpawnHistory::of_places(places)
    }

    /// A rules section in play whose mode's rule is what `mode_rule` writes.
    fn section(mode_rule: impl FnOnce(&mut Writer<'_>)) -> Vec<u8> {
        let mut room = vec![0u8; 4096];
        let mut out = Writer::new(&mut room);
        let everyone = srp_validate::Places::new(0b1111).unwrap();
        wire::Timelimit::write(&mut out, wire::Phase::InProcess { since_ms: 10_000 }, TIME, everyone).unwrap();
        let mut times = [None; crate::bounds::PLACES];
        times[2] = Some(TIME + 3_000);
        wire::Respawn::write_head(&mut out, &times, 0x1234_5678).unwrap();
        for point in 0..POINTS as u8 {
            wire::Respawn::write_point(&mut out, [point, 0]).unwrap();
        }
        mode_rule(&mut out);
        for place in 0..PLACES as u16 {
            wire::KillsDeaths::write(&mut out, place, 2 * place, place != 3).unwrap();
        }
        wire::write_team_respawn(&mut out, [true, false]).unwrap();
        out.written().to_vec()
    }

    /// The section read into a state and written back: the same bytes. The state, for a look.
    fn round_trip(rules: &[u8], context: &Context<'_>) -> State {
        // A world of no player: its mask, then the six sections, the rules the fifth.
        let mut body = vec![0u8; 4 + 2 * 4];
        body.extend((rules.len() as u16).to_le_bytes());
        body.extend(rules);
        body.extend([0; 2]);
        let frame = wire::frame(&body, context.places).expect("a frame");
        wire::rules(&frame.rules(), context).expect("rules the format's check takes");
        let mut state = State::EMPTY;
        decode(&frame, context, &mut state).expect("the rules read");
        let mut room = vec![0u8; 4096];
        let mut out = Writer::new(&mut room);
        encode(&state, &mut out).expect("the rules written");
        assert_eq!(out.written(), rules);
        assert_eq!(state.scores.len(), PLACES);
        assert_eq!(state.respawn_points.len(), POINTS);
        state
    }

    #[test]
    fn catch_the_artifact_reads_and_writes_back_the_same() {
        let limits = catch_battery_rule::Limits::new(60, 2).unwrap();
        // One artefact lying since 50 s, one carried by place 1, who has held one for 5 s.
        let mut own = vec![2u8, 0];
        own.extend([1_000i32, -2_000, 3_000].iter().flat_map(|mm| mm.to_le_bytes()));
        own.extend(50_000u32.to_le_bytes());
        own.extend([1, 1]);
        for place in 0..crate::bounds::PLACES {
            own.extend(if place == 1 { 5_000u32 } else { 0 }.to_le_bytes());
        }
        let (rule, _) = catch_battery_rule::Rule::read_head(limits, &own).unwrap();
        let rules = section(|out| wire::CatchTheBattery::write(out, &history(), &rule).unwrap());
        let context = Context { catch_the_battery: Some(limits), ..context(mode::CATCH_THE_BATTERY) };
        let state = round_trip(&rules, &context);
        assert_eq!(*state.mode.get(), Mode::CatchTheBattery);
        assert_eq!(state.catch_the_battery.rule[Only::FIRST], rule);
        assert_eq!(state.spawns.last[Place::new(3).unwrap()], history().of(srp_validate::Place::new(3).unwrap()));
    }

    #[test]
    fn arms_race_reads_and_writes_back_the_same() {
        let mut own = [0u8; arms_race_rule::BYTES];
        own[0] = 3;
        own[2] = 7;
        let (rule, _) = arms_race_rule::Rule::read_head(&own).unwrap();
        let rules = section(|out| wire::ArmsRace::write(out, &history(), &rule).unwrap());
        let state = round_trip(&rules, &context(mode::ARMS_RACE));
        assert_eq!(*state.mode.get(), Mode::ArmsRace(rule));
    }

    #[test]
    fn a_shooting_range_reads_and_writes_back_the_same() {
        use range_desk::{Build, Commit, Item, Parts, Side};
        let build = Build {
            gun: Item::new(2296).unwrap(),
            scope: Item::new(640),
            muzzle: None,
            grip: Item::new(705),
            second_sight: Some((Item::new(641).unwrap(), Side::Right)),
            parts: Parts(0b1001),
            round: Item::new(7).unwrap(),
        };
        // Place 0 listed a build and chose it; place 1 is half way through sending another.
        let mut desk = range_desk::State::EMPTY;
        for value in Commit::New(build).values() {
            desk.step(range_desk::Place::new(0).unwrap(), value);
        }
        for value in Commit::New(Build { scope: None, ..build }).values().take(5) {
            desk.step(range_desk::Place::new(1).unwrap(), value);
        }
        let alive = srp_validate::Places::new(0b0101).unwrap();
        let active = srp_validate::Places::new(0b1111).unwrap();
        let rules = section(|out| wire::Range::write(out, &desk, [40, 38], alive, active).unwrap());
        let context = Context { desk: Desk::Range, ..context(mode::TEAM_DEATHMATCH) };
        let state = round_trip(&rules, &context);
        assert!(matches!(state.mode.get(), Mode::Range(Tdm { tickets: [40, 38], .. })));
        assert_eq!(state.desk.desk[Only::FIRST], desk);
    }
}
