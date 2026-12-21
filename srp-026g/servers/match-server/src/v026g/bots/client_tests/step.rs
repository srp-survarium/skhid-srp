//! The step: one client test, as data (see the module docs for the API).

use mapdata::Vec3;
use survarium::v026g::loadouts::BotRole;

use super::frame::Frame;
pub(super) use super::guide::Mark;
pub(super) use super::time::{At, Span};
use crate::v026g::bots::control::only_reload;
use crate::v026g::bots::reflex::Override;

/// The longest a step may run once started (the owner's rule: at most 3 min a step).
const MAX_BUDGET: Span = Span::s(180);
/// How long the owner has to start a step (reach its start condition) before the try is void.
const DEFAULT_ARM: Span = Span::s(120);
/// The owner reads the instruction this long before a start can happen.
const DEFAULT_SETTLE: Span = Span::ms(1_500);
/// How many bots of a side a script may name at most.
const MAX_NTH: u8 = 32;
/// The sizes Player vs Bots offers (`lobby-server/pvb.rs`): bots and the owner a side.
const PVB_SIZES: [u8; 3] = [6, 8, 10];

/// The names the owner uses (`docs/notes/modes_maps.md`).
fn map_name(level: u8) -> &'static str {
    match level {
        1 => "Rudnya",
        2 => "School",
        3 => "Vostok Radar Station",
        4 => "Chemical Plant",
        5 => "Tarakanovsky Fort",
        6 => "Mamayev Kurgan",
        7 => "Vector Laboratory",
        8 => "Cologne",
        _ => "an unknown map",
    }
}

/// The modes Player vs Bots offers (mode 3, timed batteries, is not: the panel folds it into batteries).
pub(super) const BATTERIES: u8 = 2;
pub(super) const TEAM_DEATHMATCH: u8 = 4;

fn mode_name(mode: u8) -> &'static str {
    match mode {
        BATTERIES => "batteries",
        TEAM_DEATHMATCH => "team deathmatch",
        _ => "an unknown mode",
    }
}

/// How many places a team has in the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Size {
    /// A step that runs in a match of any size.
    Any,
    /// Places in the larger team.
    PerTeam(u8),
}

/// Where a step runs: a map, a mode and a size. A match change costs the owner a trip to the lobby, so steps are run
/// grouped by this (map first, then mode, then size).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Group {
    pub(super) level: u8,
    pub(super) mode: u8,
    pub(super) size: Size,
}

impl Group {
    pub(super) const fn new(level: u8, mode: u8) -> Self {
        Self { level, mode, size: Size::Any }
    }

    pub(super) const fn of_size(self, per_team: u8) -> Self {
        Self { size: Size::PerTeam(per_team), ..self }
    }

    /// Whether a step of this group runs in `played` (the match's own group, whose size is always a number).
    pub(super) fn fits(self, played: Group) -> bool {
        self.level == played.level
            && self.mode == played.mode
            && match self.size {
                Size::Any => true,
                Size::PerTeam(_) => self.size == played.size,
            }
    }

    /// For the owner: "School, batteries, 6 a side".
    pub(super) fn describe(self) -> String {
        let size = match self.size {
            Size::Any => String::new(),
            Size::PerTeam(n) => format!(", {n} a side"),
        };
        format!("{}, {}{size}", map_name(self.level), mode_name(self.mode))
    }
}

/// A point on the map, x y z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot(pub(super) [f32; 3]);

impl Spot {
    pub(super) const fn at(x: f32, y: f32, z: f32) -> Self {
        Self([x, y, z])
    }

    pub(super) fn vec(self) -> Vec3 {
        Vec3::from_array(self.0)
    }
}

/// Which side a bot is on, as the owner sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Camp {
    /// The owner's team (the bots in it).
    Mates,
    /// The other team.
    Enemies,
}

impl Camp {
    pub(super) fn name(self) -> &'static str {
        match self {
            Camp::Mates => "mate",
            Camp::Enemies => "enemy",
        }
    }
}

/// Which bots a setup is for. Bots of a side are numbered by their place, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "the words a test step is written in, also those no step uses now")]
pub(super) enum Who {
    Nth(Camp, u8),
    All(Camp),
}

/// How fast a scripted bot goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gait {
    Walk,
    Run,
}

/// What the server makes a bot do while a step lasts. The script has the legs, the look and the keys of the bot: nothing else
/// moves it (the reflex's legs, the dodge of a grenade, the reaction to a trap, the step in off a lip are all held back, bar
/// what the setup's [`Grip`] lets through).
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code, reason = "the words a test step is written in, also those no step uses now")]
pub(super) enum Script {
    /// Stands where it is.
    Idle,
    /// Stands where it is, crouched or not.
    Stand { crouch: bool },
    /// Stands where it is looking at `at`, crouched or not.
    Face { at: Spot, crouch: bool },
    /// Goes to `at` and holds it (within `within_m`), crouched once there if told.
    Hold { at: Spot, within_m: f32, crouch: bool },
    /// Walks the points one after another (`looped`: round again, else stops at the last).
    Walk { lane: &'static [Spot], gait: Gait, looped: bool },
    /// Keeps within `within_m` of the owner.
    Follow { within_m: f32, gait: Gait },
    /// From the START, looks at `at` with the throw key held for `wind`, then lets go: one grenade, if it carries one. A flat lob
    /// (GUESS: the throw's speed is the client's); read where it landed with a measure. Before the START it stands. Give it
    /// [`Fight::Never`]: with the reflex free the aim is the reflex's.
    Throw { at: Spot, wind: Span },
}

/// Whether the reflex may aim and fire for a scripted bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fight {
    /// The reflex aims and fires on sight; the script keeps the legs.
    Free,
    /// The reflex has all it wants: aim, trigger, and its legs and side step too (a holder that is to push, a step back out of range);
    /// the script's goal is the bot's when the reflex has no wish for the legs.
    Full,
    /// The script has the look and the keys; the bot fires nothing (the reload only).
    Never,
}

/// Whether the reactions that move a body apply to a scripted bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum React {
    /// None of them: a holder holds when a grenade lands by it.
    None,
    /// The ordinary ones: the trap habit and its reaction, the dodge of a grenade, the step in off a lip.
    Normal,
}

/// What of a scripted bot the script leaves to the bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grip {
    pub(super) fight: Fight,
    pub(super) react: React,
}

impl Grip {
    /// The reflex fights, nothing else moves the bot.
    pub(super) const DEFAULT: Self = Self { fight: Fight::Free, react: React::None };

    /// What a script needs: `Idle` is a dummy that does not fire back and `Throw` owns the look and the keys, so both are
    /// `Fight::Never`; the others are [`Self::DEFAULT`].
    pub(super) const fn for_script(script: Script) -> Self {
        match script {
            Script::Idle | Script::Throw { .. } => Self { fight: Fight::Never, react: React::None },
            Script::Stand { .. } | Script::Face { .. } | Script::Hold { .. } | Script::Walk { .. } | Script::Follow { .. } => Self::DEFAULT,
        }
    }

    pub(crate) fn reacts(self) -> bool {
        self.react == React::Normal
    }

    /// Whether the script keeps the legs: all but a reflex that has them ([`Fight::Full`]).
    pub(crate) fn holds_legs(self) -> bool {
        self.fight != Fight::Full
    }

    /// The reflex's wish as the grip lets it stand.
    pub(crate) fn filter(self, over: Override) -> Override {
        match self.fight {
            Fight::Full => over,
            Fight::Free => Override {
                legs: None,
                strafe: 0,
                strafe_away: false,
                band_m: None,
                ..over
            },
            Fight::Never => only_reload(over),
        }
    }
}

/// A bot's role in the match, asked for by a step: the bot's kits and personality are the role's, from the match's start (a match's
/// profiles are made once, so the role is the match's, not the step's). The enemy bot `n` of a Player vs Bots match is the n-th bot
/// of team 1 by place, a mate the n-th of team 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seat {
    pub(super) side: Camp,
    pub(super) nth: u8,
    pub(super) role: BotRole,
}

/// Setup the server does for a step: `who` follows `script`, with `grip`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Setup {
    pub(super) who: Who,
    pub(super) script: Script,
    pub(super) grip: Grip,
}

/// A start condition of a package's own: `holds` at every poll while the step waits, given the frame and the time since the
/// instruction was told; `describe` is the line of the card ("you are on the roof").
#[derive(Clone, Copy, Debug)]
pub(super) struct WaitFor {
    pub(super) describe: &'static str,
    pub(super) holds: fn(&Frame, Span) -> bool,
}

/// What a try has seen so far, for an end condition of a package's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Progress {
    pub(super) since_start: Span,
    /// The owner's kills and deaths since the start.
    pub(super) owner_kills: u32,
    pub(super) owner_deaths: u32,
}

/// An end condition of a package's own: the try ends the first poll `holds`; `reason` is its word in the row's `ended_by`.
#[derive(Clone, Copy, Debug)]
pub(super) struct EndWhen {
    pub(super) reason: &'static str,
    pub(super) describe: &'static str,
    pub(super) holds: fn(&Frame, &Progress) -> bool,
}

/// A condition of the start; the step starts when all of them hold at once.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "the words a test step is written in, also those no step uses now")]
pub(super) enum Cond {
    /// The owner, alive, within `r_m` (flat) of `at`.
    OwnerNear { at: Spot, r_m: f32 },
    /// Every bot with a [`Script::Hold`] is at its spot.
    BotsInPlace,
    /// This long since the step was armed (its instruction told).
    After(Span),
    /// A condition of the package's own.
    Custom(WaitFor),
}

/// A condition of the end; the step ends when the first of them holds, or at its budget.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "the words a test step is written in, also those no step uses now")]
pub(super) enum End {
    OwnerDied,
    /// The owner has made this many kills since the start.
    OwnerKills(u32),
    /// The owner is further than `r_m` (flat) from `at`.
    OwnerLeft { at: Spot, r_m: f32 },
    /// Any bot of `who` that is scripted died since the start.
    ScriptedDied(Who),
    /// A condition of the package's own.
    Custom(EndWhen),
}

/// What the server measures of a try, from its own view: the world's positions, health and statistics and the bots' notes. A
/// measure has one name, or several for a custom one; a [`Bar`] tests a name.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "the words a test step is written in, also those no step uses now")]
pub(super) enum Measure {
    ElapsedMs,
    OwnerKills,
    OwnerDeaths,
    /// Time from the start to the owner's first kill, ms (none: no kill).
    FirstKillMs,
    /// Time from the start to the owner's death, ms (none: alive at the end).
    DiedAtMs,
    /// The lowest health of the owner, [0, 1].
    MinHealth,
    /// Metres the owner walked (flat).
    TravelM,
    /// Kills the bots of a side made.
    SideKills(Camp),
    /// The nearest the owner came to a living bot of a side, m.
    NearestBotM(Camp),
    /// Bot notes (the server's log lines about a bot) that contain `contains`.
    Notes { name: &'static str, contains: &'static str },
    /// Seconds with at least one living bot of `side` within `r_m` (flat) of `at`.
    SecondsInArea { name: &'static str, side: Camp, at: Spot, r_m: f32 },
    /// Measures of the package's own, each name with a value: `make` builds the [`CustomMeter`] at the try's start; it sees every
    /// frame and gives the value of each of `names` by its index at the end (one call a name: a package cannot give too few or too
    /// many).
    Custom {
        names: &'static [&'static str],
        make: fn(&TryStart) -> Box<dyn CustomMeter>,
    },
}

impl Measure {
    /// The names this measure gives its row.
    fn names(&self) -> &'static [&'static str] {
        match self {
            Measure::ElapsedMs => &["elapsed_ms"],
            Measure::OwnerKills => &["owner_kills"],
            Measure::OwnerDeaths => &["owner_deaths"],
            Measure::FirstKillMs => &["first_kill_ms"],
            Measure::DiedAtMs => &["died_at_ms"],
            Measure::MinHealth => &["min_health"],
            Measure::TravelM => &["travel_m"],
            Measure::SideKills(Camp::Mates) => &["mate_kills"],
            Measure::SideKills(Camp::Enemies) => &["enemy_kills"],
            Measure::NearestBotM(Camp::Mates) => &["nearest_mate_m"],
            Measure::NearestBotM(Camp::Enemies) => &["nearest_enemy_m"],
            Measure::Notes { .. } | Measure::SecondsInArea { .. } => &[],
            Measure::Custom { names, .. } => names,
        }
    }

    /// The names, with the one a [`Measure::Notes`] or [`Measure::SecondsInArea`] carries.
    pub(super) fn all_names(&self) -> Vec<&'static str> {
        match self {
            Measure::Notes { name, .. } | Measure::SecondsInArea { name, .. } => vec![name],
            other => other.names().to_vec(),
        }
    }
}

/// How a try began: when, and the owner's kills and deaths then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TryStart {
    pub(super) started: At,
    pub(super) kills: u32,
    pub(super) deaths: u32,
}

/// What a [`Measure::Custom`] keeps between frames, in a type of its own.
pub(super) trait CustomMeter: std::fmt::Debug + Send {
    /// One frame of the try (the owner is in it).
    fn sample(&mut self, frame: &Frame);
    /// The value of the measure's `n`-th name at the end of the try; none: no value.
    fn value(&self, n: usize) -> Option<f64>;
}

/// What a bar asks of a measure's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Test {
    AtLeast(f64),
    AtMost(f64),
    Within(f64, f64),
}

impl Test {
    pub(super) fn holds(self, value: f64) -> bool {
        match self {
            Test::AtLeast(low) => value >= low,
            Test::AtMost(high) => value <= high,
            Test::Within(low, high) => (low..=high).contains(&value),
        }
    }

    pub(super) fn describe(self) -> String {
        match self {
            Test::AtLeast(low) => format!(">= {low}"),
            Test::AtMost(high) => format!("<= {high}"),
            Test::Within(low, high) => format!("{low}..{high}"),
        }
    }
}

/// The pass bar: the measure `measure` (by name) must hold `test`; a measure with no value fails it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bar {
    pub(super) measure: &'static str,
    pub(super) test: Test,
}

impl Bar {
    const fn new(measure: &'static str, test: Test) -> Self {
        Self { measure, test }
    }
}

/// One client test.
#[derive(Clone, Debug)]
pub struct Step {
    /// Unique across all packages: `<package>-<what>`.
    pub(super) id: &'static str,
    /// Set by the registry from the file the step lives in.
    pub(super) package: &'static str,
    pub(super) group: Group,
    /// One line, said to the owner when the step is armed.
    pub(super) instruction: &'static str,
    pub(super) setup: Vec<Setup>,
    /// Roles the match's bots must have for this step (see [`Seat`]).
    pub(super) roster: Vec<Seat>,
    pub(super) start: Vec<Cond>,
    pub(super) end: Vec<End>,
    pub(super) measures: Vec<Measure>,
    pub(super) bars: Vec<Bar>,
    /// How many tries are run (a row each).
    pub(super) tries: u8,
    /// The longest the step runs once started.
    pub(super) budget: Span,
    /// The longest the owner has to start it.
    pub(super) arm: Span,
    /// How long the owner has to read the instruction before the step may start (the check of the message starts at once).
    pub(super) settle: Span,
    /// Where the owner is to go for the start, when the start waits for him at a spot of a package's own condition (a start with
    /// [`Cond::OwnerNear`] has its mark without it): the runner tells him the way there while the step waits.
    mark: Option<Mark>,
}

impl Step {
    /// A step with no setup, starting at once, ending at its budget (60 s), one try.
    pub(super) fn new(id: &'static str, group: Group, instruction: &'static str) -> Self {
        Self {
            id,
            package: "",
            group,
            instruction,
            setup: Vec::new(),
            roster: Vec::new(),
            start: vec![Cond::After(Span(0))],
            end: Vec::new(),
            measures: Vec::new(),
            bars: Vec::new(),
            tries: 1,
            budget: Span::s(60),
            arm: DEFAULT_ARM,
            settle: DEFAULT_SETTLE,
            mark: None,
        }
    }

    /// `who` follows `script` with the grip the script wants ([`Grip::for_script`]): a throwing bot and an idle one fire nothing,
    /// the others let the reflex aim and fire; nothing else moves the bot.
    pub(super) fn setup(self, who: Who, script: Script) -> Self {
        self.setup_with(who, script, Grip::for_script(script))
    }

    pub(super) fn setup_with(mut self, who: Who, script: Script, grip: Grip) -> Self {
        self.setup.push(Setup { who, script, grip });
        self
    }

    /// The bot `nth` of `side` is a `role` for the whole match (its kits and weapons are the role's): the match is formed with it.
    /// Two steps of one match may not ask for two roles of one seat (the plan refuses it).
    #[cfg(test)]
    pub(super) fn seat(mut self, side: Camp, nth: u8, role: BotRole) -> Self {
        self.roster.retain(|seat| !(seat.side == side && seat.nth == nth));
        self.roster.push(Seat { side, nth, role });
        self
    }

    /// Replaces the start condition.
    pub(super) fn start(mut self, conds: &[Cond]) -> Self {
        self.start = conds.to_vec();
        self
    }

    pub(super) fn end(mut self, ends: &[End]) -> Self {
        self.end = ends.to_vec();
        self
    }

    pub(super) fn measure(mut self, measure: Measure) -> Self {
        self.measures.push(measure);
        self
    }

    pub(super) fn bar(mut self, measure: &'static str, test: Test) -> Self {
        self.bars.push(Bar::new(measure, test));
        self
    }

    pub(super) fn tries(mut self, tries: u8) -> Self {
        self.tries = tries;
        self
    }

    pub(super) fn budget_s(mut self, seconds: u32) -> Self {
        self.budget = Span::s(seconds);
        self
    }

    /// The step may start as soon as it is armed (`Span(0)`), or after this long (default 1.5 s).
    pub(super) fn settle(mut self, settle: Span) -> Self {
        self.settle = settle;
        self
    }

    pub(super) fn arm_s(mut self, seconds: u32) -> Self {
        self.arm = Span::s(seconds);
        self
    }

    /// Where the owner is to go for the start (see [`Step::guide`]).
    pub(super) fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// The spot the runner guides the owner to while the step waits: the step's own mark, or else its [`Cond::OwnerNear`].
    pub(super) fn guide(&self) -> Option<Mark> {
        self.mark.or_else(|| {
            self.start.iter().find_map(|cond| match *cond {
                Cond::OwnerNear { at, r_m } => Some(Mark::Spot { at, r_m, landmark: "" }),
                _ => None,
            })
        })
    }

    /// Every measure name the step declares.
    fn names(&self) -> Vec<&'static str> {
        self.measures.iter().flat_map(Measure::all_names).collect()
    }

    /// Why this step cannot be run, if so. The registry test checks every registered step with it, and a plan refuses a step that
    /// fails it.
    pub(super) fn check(&self) -> Result<(), String> {
        let bad = |why: &str| Err(format!("step {}: {why}", self.id));
        if self.id.is_empty() || !self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return bad("the id is lowercase letters, digits and dashes");
        }
        if self.instruction.is_empty() || self.instruction.contains('\n') || self.instruction.len() > 160 {
            return bad("the instruction is one line of at most 160 characters");
        }
        if self.budget == Span(0) || self.budget > MAX_BUDGET {
            return bad("the budget is 1 ms to 3 min");
        }
        if self.tries == 0 {
            return bad("it runs at least one try");
        }
        if !(1..=8).contains(&self.group.level) {
            return bad("the map is a level 1-8");
        }
        if !matches!(self.group.mode, BATTERIES | TEAM_DEATHMATCH) {
            return bad("Player vs Bots offers batteries (2) and team deathmatch (4); the owner cannot start another");
        }
        if let Size::PerTeam(n) = self.group.size
            && !PVB_SIZES.contains(&n)
        {
            return bad("Player vs Bots offers 6, 8 and 10 a side");
        }
        if self.start.is_empty() {
            return bad("it needs a start condition (`Cond::After(Span(0))` for none)");
        }
        if self.instruction.contains("mark") && self.guide().is_none() {
            return bad("the instruction names a marker, which the game does not show: `.mark(..)` it so the runner tells the way");
        }
        let names = self.names();
        if let Some(dup) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)) {
            return bad(&format!("the measure {} is declared twice", dup.1));
        }
        if let Some(bar) = self.bars.iter().find(|bar| !names.contains(&bar.measure)) {
            return bad(&format!("a bar names the measure {}, which the step does not declare", bar.measure));
        }
        if self.roster.iter().any(|seat| seat.nth >= MAX_NTH) {
            return bad("a seat number is out of range");
        }
        let nth = |who: &Who| matches!(who, Who::Nth(_, n) if *n >= MAX_NTH);
        if self.setup.iter().any(|s| nth(&s.who)) || self.end.iter().any(|e| matches!(e, End::ScriptedDied(w) if nth(w))) {
            return bad("a bot number is out of range");
        }
        if self.start.iter().any(|c| matches!(c, Cond::BotsInPlace)) && !self.setup.iter().any(|s| matches!(s.script, Script::Hold { .. })) {
            return bad("`BotsInPlace` needs a bot with a `Hold` script");
        }
        if self.setup.iter().any(|s| matches!(s.script, Script::Throw { .. } | Script::Idle) && s.grip.fight != Fight::Never) {
            return bad("a `Throw` needs `Fight::Never` (with the reflex free the aim is the reflex's), and so does an `Idle` dummy (it must not fire back)");
        }
        Ok(())
    }
}
