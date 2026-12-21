//! The Breach job on a held spot (K2, `design-p1c.md` §1, items 13, 14, 16, 18): when a held spot's Flank failed or found no
//! flank spot, two crossers gather out of his lanes and out of his sight, wait for each other, go on one tick to two cover
//! points picked before the go that see his spot from two bearings out of his lanes, and the second keeps the spot in view to
//! trade the first; a pinner, when one is free, holds him from Crossfire's spot meanwhile.
//!
//! The live humans' numbers it takes (`fx-gear-breach-human-note.md`, 478 ended campers in 402 recordings of 12+ players): two
//! comers is the common group push; half go within 5 s of each other; 84 % from two or more 45-degree sectors, the nearest pair a
//! median 12 m apart (P25 7 m); the camper dies a median 8 s after his last kill, and a pusher he kills is traded a median 4 s later.
//!
//! One state a phase ([`Phase`]) and one transition function ([`Breach::step`]) from what the team sees this tick ([`Facts`]);
//! the team's jobs by [`tick`]; what a try cost is the team's spot memory's (`concede.rs`, [`Failed`]).

use mapdata::Vec3;

use super::concede::{Abort, Failed};
use super::rng::Rng;
use super::tactics::{SpotQuery, Tactics, WayTo};
use super::threat::{Busy, HeldLine, Holder, Job, Mate, Role};
use super::view::Place;

/// The crossers of a Breach: two (humans' group push; with the pinner, the three bots a spot at most, §4).
pub(super) const CROSSERS: usize = 2;

/// A team runs this many Breaches at once at most (three bots each).
const BREACHES_MAX: usize = 1;

/// A spot whose Flank failed may get a Breach within this, ms; then it is no longer due (the try is stale).
pub(super) const DUE_MS: u32 = 20_000;

/// A crosser within this of its gather point is there, m, and within this of its cover point.
pub(super) const AT_GATHER_M: f32 = 2.0;
pub(super) const AT_COVER_M: f32 = 1.5;

/// A Breach's numbers, parsed once from `ThreatTuning::breach` (`tuning::Breach::rules`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BreachRules {
    pub(super) gather_ms: u32,
    /// A crosser's walk to its gather point, m at most.
    pub(super) walk_max_m: f32,
    pub(super) go_ms: u32,
    pub(super) hold_ms: u32,
    pub(super) trade_ms: u32,
    /// The cover points' distance apart, m: at least, at most.
    pub(super) apart_m: (f32, f32),
    pub(super) bearing_min_deg: f32,
    /// The cover points' distance from his spot, and a gather point's from its cover point, m.
    pub(super) cover_m: (f32, f32),
    pub(super) gather_m: (f32, f32),
}

/// A crosser: its bot, where it gathers (out of his lanes and his sight) and the cover point it goes to (out of his lanes, his
/// spot in sight), both picked when the job opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crosser {
    pub(super) holder: Holder,
    pub(super) gather: Vec3,
    pub(super) cover: Vec3,
}

/// How a Breach ended well, or at least not as a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Done {
    /// Its shooter died: by one of the job's bots, or by someone else.
    ShooterDied { by_job: bool },
    /// The spot is no longer held for another reason (faded, cleared, unsensed): nothing to breach.
    Unheld,
}

/// A Breach's phase: what each phase needs and nothing else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    /// The crossers walk to their gather points and wait there, until `until` (the longer walk at the walk cap, and
    /// [`BreachRules::gather_ms`] more).
    Gather { until: u32 },
    /// The go tick was `at`: the crossers walk to their cover points.
    Go { at: u32 },
    /// At the cover points since `since`; the first crosser death and when, if any.
    Hold { since: u32, first_death: Option<u32> },
    Done { at: u32, done: Done },
    Failed { at: u32, why: Failed },
}

impl Phase {
    pub(super) fn ended(&self) -> bool {
        matches!(self, Phase::Done { .. } | Phase::Failed { .. })
    }

    fn name(&self) -> &'static str {
        match self {
            Phase::Gather { .. } => "gather",
            Phase::Go { .. } => "go",
            Phase::Hold { .. } => "hold",
            Phase::Done { .. } => "done",
            Phase::Failed { .. } => "failed",
        }
    }
}

/// A crosser's bot this tick, as the team sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CrosserNow {
    /// Dead: its role is lost, a death.
    Down,
    /// Alive, but no longer free (a carrier, dry) or it did not take the play: its role is lost, no death.
    Gone,
    /// On its way, or at neither point.
    Moving,
    AtGather,
    AtCover,
}

impl CrosserNow {
    fn lost(self) -> bool {
        matches!(self, CrosserNow::Down | CrosserNow::Gone)
    }
}

/// The pinner's bot this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinnerNow {
    Down,
    Gone,
    Up,
}

/// The spot's shooter as the team sees it this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shooter {
    /// The spot is held.
    Holds,
    /// The kill feed shows him dead since the job opened; `by_job` when the killer is one of its bots.
    Died { by_job: bool },
    /// The spot is not held any more for another reason.
    Unheld,
}

/// What [`Breach::step`] reads: the team's view of the job this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Facts {
    crossers: [CrosserNow; CROSSERS],
    /// The pinner, if the job has one.
    pinner: Option<PinnerNow>,
    shooter: Shooter,
    /// The team's objective state is worse than when the job opened (§16).
    objective_worse: bool,
    /// The target held spot is currently in a post-frag flush window (`HeldLine::is_flushed`):
    /// release `Gather -> Go` immediately when a crosser is ready so the team swings on the displaced camper.
    flushed: bool,
}

/// One change, for the notes and the counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    /// Both crossers gathered after `waited_ms`: the go.
    Went { waited_ms: u32 },
    /// The crossers came to their cover points (or the go's time ran) after `took_ms`.
    Holding { took_ms: u32 },
    /// A crosser went down at `at` (the first).
    FirstDeath { at: u32 },
    /// The pinner was lost (`down`: dead); the job goes on without it.
    PinnerLost { down: bool },
    Ended(Phase),
}

/// The Breach job on spot `spot` (its shooter's place `shooter`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Breach {
    pub(super) spot: u32,
    pub(super) shooter: Place,
    /// Where his spot was when the job opened.
    pub(super) at: Vec3,
    /// Its lanes cover an objective area: objective work, outside the team's cap (§4, §13).
    pub(super) objective: bool,
    pub(super) since: u32,
    /// The pinner, while it has one.
    pub(super) pinner: Option<Holder>,
    pub(super) crossers: [Crosser; CROSSERS],
    /// The team's points (batteries home) and the enemy's when it opened, in the battery modes (§16).
    pub(super) points_at_open: Option<[u32; 2]>,
    pub(super) phase: Phase,
}

impl Breach {
    /// A new job: the crossers start for their gather points, the longer walk `walk_ms` at the walk cap.
    #[allow(clippy::too_many_arguments, reason = "the job it opens: each is a field of it, or of its rules")]
    fn open(
        line: &HeldLine,
        objective: bool,
        pinner: Option<Holder>,
        crossers: [Crosser; CROSSERS],
        points_at_open: Option<[u32; 2]>,
        walk_ms: u32,
        now: u32,
        rules: &BreachRules,
    ) -> Self {
        Self {
            spot: line.id,
            shooter: line.shooter,
            at: line.at,
            objective,
            since: now,
            pinner,
            crossers,
            points_at_open,
            phase: Phase::Gather { until: now + walk_ms + rules.gather_ms },
        }
    }

    /// The job's role of `place`, if it has one.
    pub(super) fn role_of(&self, place: Place) -> Option<BreachRole> {
        if self.pinner.is_some_and(|p| p.place == place) {
            return Some(BreachRole::Pinner);
        }
        self.crossers.iter().position(|c| c.holder.place == place).map(BreachRole::Crosser)
    }

    /// The bots it holds.
    pub(super) fn places(&self) -> impl Iterator<Item = Place> + '_ {
        self.pinner.iter().map(|p| p.place).chain(self.crossers.iter().map(|c| c.holder.place))
    }

    /// Where its try came from: the middle of its cover points (the spot memory's bearing, `geom::compass_deg`).
    pub(super) fn from(&self) -> Vec3 {
        let [a, b] = [self.crossers[0].cover, self.crossers[1].cover];
        Vec3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, (a.z + b.z) * 0.5)
    }

    /// The transition: the phase from what the team sees at `now`, and what changed. An ended job stays ended.
    fn step(&mut self, facts: &Facts, now: u32, rules: &BreachRules) -> Vec<Step> {
        let mut steps = Vec::new();
        if !self.phase.ended()
            && let Some(p) = facts.pinner.filter(|p| *p != PinnerNow::Up)
            && self.pinner.is_some()
        {
            self.pinner = None;
            steps.push(Step::PinnerLost { down: p == PinnerNow::Down });
        }
        let next = self.next(facts, now, rules, &mut steps);
        if next != self.phase {
            if next.ended() {
                steps.push(Step::Ended(next));
            }
            self.phase = next;
        }
        steps
    }

    fn next(&self, facts: &Facts, now: u32, rules: &BreachRules, steps: &mut Vec<Step>) -> Phase {
        if self.phase.ended() {
            return self.phase;
        }
        match facts.shooter {
            Shooter::Died { by_job } => return Phase::Done { at: now, done: Done::ShooterDied { by_job } },
            Shooter::Unheld => return Phase::Done { at: now, done: Done::Unheld },
            Shooter::Holds => {}
        }
        if facts.objective_worse && matches!(self.phase, Phase::Gather { .. }) {
            return Phase::Failed { at: now, why: Failed::Aborted(Abort::ObjectiveWorse) };
        }
        let down = facts.crossers.iter().filter(|c| **c == CrosserNow::Down).count();
        let lost = facts.crossers.iter().filter(|c| c.lost()).count();
        match self.phase {
            Phase::Gather { until } => {
                if down > 0 {
                    Phase::Failed { at: now, why: Failed::HolderDown { role: Role::Crosser } }
                } else if lost > 0 {
                    Phase::Failed { at: now, why: Failed::Aborted(Abort::NoCrossers) }
                } else if facts.crossers.iter().all(|c| *c == CrosserNow::AtGather)
                    || (facts.flushed && facts.crossers.contains(&CrosserNow::AtGather))
                {
                    if facts.flushed && !facts.crossers.iter().all(|c| *c == CrosserNow::AtGather) {
                        log::debug!(
                            "breach: spot {} releasing Gather -> Go early on post-frag flush at {now} ms",
                            self.spot
                        );
                    }
                    steps.push(Step::Went { waited_ms: now.saturating_sub(self.since) });
                    Phase::Go { at: now }
                } else if now >= until {
                    Phase::Failed { at: now, why: Failed::GatherTimedOut }
                } else {
                    self.phase
                }
            }
            Phase::Go { at } => {
                let first_death = (down > 0).then_some(now);
                if let Some(at) = first_death {
                    steps.push(Step::FirstDeath { at });
                }
                if lost == CROSSERS {
                    Phase::Failed { at: now, why: Self::all_lost(down) }
                } else if down > 0 || facts.crossers.iter().all(|c| *c == CrosserNow::AtCover || c.lost()) || now >= at + rules.go_ms {
                    steps.push(Step::Holding { took_ms: now.saturating_sub(at) });
                    Phase::Hold { since: now, first_death }
                } else {
                    self.phase
                }
            }
            Phase::Hold { since, first_death } => {
                let first_death = first_death.or_else(|| {
                    (down > 0).then(|| {
                        steps.push(Step::FirstDeath { at: now });
                        now
                    })
                });
                if lost == CROSSERS {
                    Phase::Failed { at: now, why: Self::all_lost(down) }
                } else if first_death.is_some_and(|d| now >= d + rules.trade_ms) {
                    Phase::Failed { at: now, why: Failed::Untraded }
                } else if now >= since + rules.hold_ms {
                    Phase::Failed { at: now, why: Failed::Time }
                } else {
                    Phase::Hold { since, first_death }
                }
            }
            ended => ended,
        }
    }

    /// Both crossers lost after the go: a death among them is a holder down, else no crossers are left.
    fn all_lost(down: usize) -> Failed {
        if down > 0 { Failed::HolderDown { role: Role::Crosser } } else { Failed::Aborted(Abort::NoCrossers) }
    }
}

/// The Flank job a Breach just opened on `spot` takes over, if any: the job on that spot, or, for a battery's held line
/// ([take.clear_first], `threat::BATTERY_LINE_ID`), its shooter's job wherever it is (one job a shooter).
pub(super) fn taken_over(jobs: &[super::threat::Job], spot: u32, breaches: &[Breach]) -> Option<usize> {
    let battery_shooter =
        (spot >= super::threat::BATTERY_LINE_ID).then(|| breaches.iter().find(|b| b.spot == spot).map(|b| b.shooter)).flatten();
    jobs.iter().position(|j| j.spot == spot || Some(j.shooter) == battery_shooter)
}

/// [take.clear_first] The holds a Flank job may open on: none of a shooter a running Breach on a battery's held line works
/// (it took his Flank over, and his kill spot's rest, `threat::JOB_REST_MS`, is shorter than a Breach may run).
pub(super) fn flank_holds(holds: &mut Vec<HeldLine>, breaches: &[Breach]) {
    holds.retain(|l| {
        !breaches.iter().any(|b| b.spot >= super::threat::BATTERY_LINE_ID && b.shooter == l.shooter && !b.phase.ended())
    });
}

/// A role of a Breach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BreachRole {
    /// Holds him from Crossfire's spot, out of his lanes.
    Pinner,
    /// Crosser 0 or 1.
    Crosser(usize),
}

impl BreachRole {
    /// The team's role kind (the spot memory's and the mates' `playing`).
    pub(super) fn role(self) -> Role {
        match self {
            BreachRole::Pinner => Role::Pinner,
            BreachRole::Crosser(_) => Role::Crosser,
        }
    }
}

/// This bot's Breach and its role among the team's `breaches`.
pub(super) fn role_in(breaches: &[Breach], place: Place) -> Option<(&Breach, BreachRole)> {
    breaches.iter().find_map(|b| b.role_of(place).map(|role| (b, role)))
}

/// A crosser's two points, and its walk to the first, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    gather: Vec3,
    cover: Vec3,
    walk_m: f32,
}

/// Why no Breach could be planned on a spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoPlan {
    /// No point sees his spot from the cover band out of every held lane.
    NoCover,
    /// Cover points, but no two the rules' distance and bearings apart.
    NoPair,
    /// A pair, but one of them has no gather point out of his sight and out of the lanes.
    NoGather,
    /// Gather points, but a crosser's walk to its own is over [`BreachRules::walk_max_m`].
    TooFar,
}

/// Distinct high-bit tag for [`Tactics::spot_key`] raw Breach cover rings.
const COVER_SPOT_TAG: u32 = 0x8042_5245;

/// How long a raw Breach cover ring stays cached in [`Tactics::spots_kept`], ms.
const COVER_KEEP_MS: u32 = 20_000;

/// The cover and gather points of a Breach on `line` for crossers standing at `feet` (§1, item 18): cover points in the
/// cover band round his spot that see it (crouched eye to his chest), out of every held line `lanes` (his own included), fine
/// goals out of the spawn areas; two of them [`BreachRules::apart_m`] apart and [`BreachRules::bearing_min_deg`] apart in
/// bearing from his spot, the pair with the shortest walk for the crossers; a gather point for each in the gather band round
/// its cover point, out of his sight (no bullet line from his spot) and out of the lanes, the nearest walk from the crosser
/// ([`walk_m`]; a point no walk reaches is none), that walk within [`BreachRules::walk_max_m`] (else [`NoPlan::TooFar`]).
#[allow(clippy::too_many_arguments, reason = "one planner with one caller: the map, the spot, the lanes and the crossers")]
pub(super) fn plan(
    tactics: &Tactics,
    line: &HeldLine,
    lanes: &[HeldLine],
    feet: [Vec3; CROSSERS],
    side: Option<i32>,
    now: u32,
    rules: &BreachRules,
    allow_own_spawn: bool,
    rng: &mut Rng,
) -> Result<[Plan; CROSSERS], NoPlan> {
    let out_of_lanes = |p: Vec3| !lanes.iter().any(|l| l.covers(p));
    // `fine_goal` already excludes the enemy spawn area; `allow_own_spawn` permits
    // our own spawn area for cover/gather points during a spawn-exit breach.
    let fine = |p: Vec3| tactics.fine_goal(p, now, side) && (allow_own_spawn || !tactics.in_spawn_area(p, None));
    let bearing = |p: Vec3| (p.z - line.at.z).atan2(p.x - line.at.x).to_degrees();
    let cover_tag =
        (COVER_SPOT_TAG ^ rules.cover_m.0.to_bits().rotate_left(7) ^ rules.cover_m.1.to_bits()) | 0x8000_0000;
    let key = Tactics::spot_key(cover_tag, side, line.at);
    let raw_covers = tactics.spots_kept_uncapped(key, now, COVER_KEEP_MS, || {
        let cover_query = SpotQuery {
            sight_to: Some(line.at),
            column_m: super::threat::JOB_LEVELS_M,
            side,
            samples: 48,
            ..SpotQuery::ring(line.at, rules.cover_m.0, rules.cover_m.1)
        };
        let mut cache_rng = Rng::new(key ^ u64::from(now));
        tactics
            .spots(&cover_query, now, 24, &mut cache_rng)
            .into_iter()
            .map(|s| s.at)
            .collect()
    });
    let mut sector_counts = [0usize; 8];
    let mut covers: Vec<Vec3> = Vec::with_capacity(24);
    for &p in raw_covers.iter() {
        if !out_of_lanes(p) || !fine(p) {
            continue;
        }
        let sec = (((bearing(p) + 180.0) / 45.0).floor() as isize).rem_euclid(8) as usize;
        if sector_counts[sec] < 3 {
            sector_counts[sec] += 1;
            covers.push(p);
        }
    }
    if covers.is_empty() {
        return Err(NoPlan::NoCover);
    }
    // The pairs the rules allow, by the crossers' walk (each to the nearer of the two in the order that walks less).
    let apart_deg = |a: f32, b: f32| {
        let d = (a - b).abs() % 360.0;
        if d > 180.0 { 360.0 - d } else { d }
    };
    let mut pairs: Vec<(f32, [Vec3; CROSSERS])> = Vec::new();
    for (i, &a) in covers.iter().enumerate() {
        for &b in &covers[i + 1..] {
            let d = a.distance_xz(b);
            if d < rules.apart_m.0 || d > rules.apart_m.1 || apart_deg(bearing(a), bearing(b)) < rules.bearing_min_deg {
                continue;
            }
            let straight = feet[0].distance_xz(a) + feet[1].distance_xz(b);
            let crossed = feet[0].distance_xz(b) + feet[1].distance_xz(a);
            pairs.push(if straight <= crossed { (straight, [a, b]) } else { (crossed, [b, a]) });
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    if pairs.is_empty() {
        return Err(NoPlan::NoPair);
    }
    // The best pair whose cover points both have a gather point within the crosser's walk.
    let mut far = false;
    for (_, cover) in pairs.into_iter().take(2) {
        let mut plans = [Plan { gather: cover[0], cover: cover[0], walk_m: 0.0 }; CROSSERS];
        let mut all = true;
        for k in 0..CROSSERS {
            let query = SpotQuery {
                unseen_by: Some(line.at),
                column_m: super::threat::JOB_LEVELS_M,
                side,
                samples: 20,
                ..SpotQuery::ring(cover[k], rules.gather_m.0, rules.gather_m.1)
            };
            let start = tactics.world.grid.locate(feet[k], WALK_FLOOR_M);
            let reach = start.map(|s| tactics.reach(s, side, allow_own_spawn));
            let mut candidates: Vec<(Vec3, f32)> = tactics
                .spots(&query, now, 4, rng)
                .into_iter()
                .map(|s| s.at)
                .filter(|&p| out_of_lanes(p) && fine(p) && p.distance_xz(line.at) >= cover[k].distance_xz(line.at) - 2.0)
                .filter(|&p| {
                    let Some(goal) = super::path::goal_floor(&tactics.world.grid, p) else {
                        return false;
                    };
                    reach.as_ref().is_none_or(|r| r.way(goal) != WayTo::Never)
                })
                .map(|p| (p, feet[k].distance_xz(p)))
                .collect();
            let had_reachable = !candidates.is_empty();
            candidates.retain(|&(_, d)| d <= rules.walk_max_m);
            candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut walk_over_cap = false;
            let gather = candidates
                .into_iter()
                .take(2)
                .filter_map(|(p, _)| walk_m(tactics, feet[k], p).map(|walk| (p, walk)))
                .inspect(|&(_, walk)| walk_over_cap |= walk > rules.walk_max_m)
                .filter(|&(_, walk)| walk <= rules.walk_max_m)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match gather {
                Some((gather, walk_m)) => plans[k] = Plan { gather, cover: cover[k], walk_m },
                None => {
                    far |= had_reachable || walk_over_cap;
                    all = false;
                    break;
                }
            }
        }
        if all {
            return Ok(plans);
        }
    }
    Err(if far { NoPlan::TooFar } else { NoPlan::NoGather })
}

/// The walk from `from` to `to`, m: the regions' way between their floors ([`Tactics::walk_estimate`]), at least the straight
/// line; the straight line where `from` has no floor under it to tell; `None` where `to` has no floor or no way reaches it (a
/// crosser sent there ended its play "no way to its goal").
fn walk_m(tactics: &Tactics, from: Vec3, to: Vec3) -> Option<f32> {
    let grid = &tactics.world.grid;
    let straight = from.distance_xz(to);
    let goal = super::path::goal_floor(grid, to)?;
    match grid.locate(from, WALK_FLOOR_M) {
        Some(start) => tactics.walk_estimate(start, goal).map(|walk| walk.max(straight)),
        None => Some(straight),
    }
}

/// A crosser's feet are on a floor within this, m (`Ctx::storey_walk_dist`'s reach).
const WALK_FLOOR_M: f32 = 1.5;

/// A crosser's walk to its gather point is timed at the client's walk cap, m/s (`plays::crossfire::WALK_M_S`, PROVEN); it
/// sprints where it may, so this is the slowest it goes upright.
const WALK_M_S: f32 = super::plays::crossfire::WALK_M_S;

/// Why a held spot is due a Breach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DueKind {
    /// Its Flank failed (its flanker down, its time run, nobody to hold it, or no flank spot).
    #[default]
    FlankFailed,
    /// Its lanes cover one of our team's spawn points (`threat.spawn_exit_breach`).
    SpawnExit,
    /// Its shooter holds a loose battery (`take.clear_first`).
    Battery,
}

/// Backoff (ms) before retrying a transiently blocked `Due` spot (`NoCrossers` / `TooFar`).
const DUE_RETRY_MS: u32 = 2_500;

/// A held spot due a Breach until `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Due {
    pub(super) spot: u32,
    until: u32,
    next_try: u32,
    kind: DueKind,
}

impl Due {
    pub(super) fn flank(spot: u32, until: u32) -> Self {
        Self { spot, until, next_try: 0, kind: DueKind::FlankFailed }
    }

    pub(super) fn spawn_exit(spot: u32, until: u32) -> Self {
        Self { spot, until, next_try: 0, kind: DueKind::SpawnExit }
    }

    pub(super) fn battery(spot: u32, until: u32) -> Self {
        Self { spot, until, next_try: 0, kind: DueKind::Battery }
    }
}

/// An enemy the team killed lately, as the kill feed showed: the victim and the team's killer if one was told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kill {
    pub(super) victim: Place,
    pub(super) killer: Option<Place>,
    pub(super) time: u32,
}

/// The team as [`tick`] reads it.
pub(super) struct Team<'a> {
    /// The team's living bots that may take a role (`Mate::free`), with the job play each runs.
    pub(super) mates: &'a [Mate],
    /// Its players, bots and humans (the cap's count, `threat::JOB_SHARE`).
    pub(super) size: usize,
    pub(super) objective_areas: &'a [Vec3],
    /// The Flank jobs (K2): their spots, shooters and bots are not the Breach's.
    pub(super) flank_jobs: &'a [Job],
    /// The enemies it killed lately (the kill feed).
    pub(super) kills: &'a [Kill],
    /// Its points and the enemy's in the battery modes ([`Breach::points_at_open`]).
    pub(super) points: Option<[u32; 2]>,
    /// Its bots in a fight now ([`IN_FIGHT_MS`]): none is made a crosser.
    pub(super) in_fight: &'a [Place],
    /// Fixed 4-slot post-frag flush zones `(at, from_ms, until_ms)` from [`super::know::TeamKnowledge::flushed_zones`].
    pub(super) flushed_zones: [(Vec3, u32, u32); 4],
}

/// A bot is in a fight while its reflex has a target, and this long after a bullet hit it, ms: a crosser picked in a fight died
/// before the go 9 times in 25, one picked out of it 7 in 47 (traces d-g1, d-w1, dw-s2A/s3B/s4A, the 3 s before the pick; LIKELY,
/// z ~2). GUESS: the traces' window.
pub(super) const IN_FIGHT_MS: u32 = 3_000;

/// What a tick of the team's Breaches did, for the notes and the counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Event {
    /// A Breach opened on `spot`, with a pinner or not; its crossers and their walks to their gather points (m), and the
    /// time the gather has (ms).
    Opened { spot: u32, pinner: bool, objective: bool, crossers: [(Place, f32); CROSSERS], gather_ms: u32 },
    /// A due spot got none: no plan (and why), too few free crossers, the team's cap, or the spot memory refused it.
    NotOpened { spot: u32, why: NotOpened },
    /// A phase change of the Breach on `spot` (his spot `at` when it opened, its try from `from`) from phase `was`, its first
    /// crosser death so far, its bots, and its crossers as the team saw them this tick.
    Stepped {
        spot: u32,
        shooter: Place,
        at: Vec3,
        from: Vec3,
        was: Phase,
        step: Step,
        life_ms: u32,
        first_death: Option<u32>,
        bots: [Option<Place>; 3],
        crossers: [CrosserNow; CROSSERS],
    },
}

impl Event {
    /// Its note line.
    pub(super) fn note(&self) -> String {
        match *self {
            Event::Opened { spot, pinner, objective, crossers: [(a, wa), (b, wb)], gather_ms } => format!(
                "breach on threat spot {spot} opened ({}{}): crossers {a} ({wa:.0} m to its gather point) and {b} ({wb:.0} m), {:.1} s to gather",
                if pinner { "two crossers and a pinner" } else { "two crossers, no pinner free" },
                if objective { ", objective work" } else { "" },
                gather_ms as f32 / 1000.0
            ),
            Event::NotOpened { spot, why: NotOpened::NoCrossers(refused) } => {
                format!("breach on threat spot {spot} not opened: NoCrossers: {refused}")
            }
            Event::NotOpened { spot, why } => format!("breach on threat spot {spot} not opened: {why:?}"),
            Event::Stepped { spot, step, life_ms, crossers, .. } => {
                let what = match step {
                    Step::Went { waited_ms } => format!("the crossers go after {:.1} s gathering", waited_ms as f32 / 1000.0),
                    Step::Holding { took_ms } => format!("the crossers hold after {:.1} s going", took_ms as f32 / 1000.0),
                    Step::FirstDeath { .. } => "a crosser went down".to_string(),
                    Step::PinnerLost { down } => format!("the pinner was lost ({})", if down { "down" } else { "not free" }),
                    Step::Ended(Phase::Done { done, .. }) => format!("ends: {done:?}"),
                    Step::Ended(Phase::Failed { why, .. }) => format!("fails: {why:?} (crossers {:?}, {:?})", crossers[0], crossers[1]),
                    Step::Ended(phase) => format!("ends in {}", phase.name()),
                };
                format!("breach on threat spot {spot}: {what} ({:.1} s in)", life_ms as f32 / 1000.0)
            }
        }
    }
}

/// Why a due spot got no Breach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotOpened {
    Plan(NoPlan),
    /// Fewer than [`CROSSERS`] bots could cross; the team's bots near the spot, and why the others could not.
    NoCrossers(Refused),
    Cap,
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
    Conceded,
}

/// The team's living bots within `threat::JOB_NEAR_M` of a due spot that got no Breach for want of crossers
/// ([`NotOpened::NoCrossers`]): how many could cross, and why each of the others could not (the first reason that held, in
/// this order: not free, holding another role, in a fight, in his lanes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Refused {
    /// Could cross (fewer than [`CROSSERS`]).
    free: u8,
    /// Not free, by kind ([`Busy::ALL`]'s order).
    busy: [u8; Busy::ALL.len()],
    /// Holding a role of a Flank job or of another Breach.
    role: u8,
    /// In a fight ([`IN_FIGHT_MS`]).
    fight: u8,
    /// Standing in one of the held lanes.
    lane: u8,
}

impl std::fmt::Display for Refused {
    /// `free 1 (retreat 2, strike 3, fight 1)`: the reasons with none left out.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "free {}", self.free)?;
        let busy = Busy::ALL.iter().zip(self.busy).map(|(b, n)| (b.word(), n));
        let others = [("role", self.role), ("fight", self.fight), ("lane", self.lane)];
        let mut first = true;
        for (word, n) in busy.chain(others).filter(|&(_, n)| n > 0) {
            write!(f, "{}{word} {n}", if first { " (" } else { ", " })?;
            first = false;
        }
        if !first {
            f.write_str(")")?;
        }
        Ok(())
    }
}

/// What finds a Breach's points on a held spot for crossers at their feet ([`plan`] with the map, or a test's stand-in);
/// the third argument is `allow_own_spawn` (`true` for a spawn-exit breach).
type Planner<'a> = dyn FnMut(&HeldLine, [Vec3; CROSSERS], bool) -> Result<[Plan; CROSSERS], NoPlan> + 'a;

/// Whether the spot memory lets a Breach be tried on a held spot from a point (its cover points' middle).
type MayTry<'a> = dyn Fn(&HeldLine, Vec3) -> Result<(), NotOpened> + 'a;

/// Holding a role: alive, free, and its play taken within this of the role, ms (`threat::JOB_START_MS`).
const START_MS: u32 = super::threat::JOB_START_MS;

/// The team's Breaches at `now`: each running one stepped by what the team sees (its bots in `team.mates`, the kill feed,
/// the held lines `held`, the objective points), ended ones dropped; then a due spot (`due`, the Flank's failures) that is
/// held, has no job of either kind and whose shooter has none, gets one when two free crossers out of a fight stand out of every held line
/// within `threat::JOB_NEAR_M`, the team's cap allows its bots (off the objective; a spot covering an objective area is
/// objective work, §13, and goes first), and `may_try` (the spot memory) lets it. `plan` finds its points.
#[allow(clippy::too_many_arguments, reason = "one commander step: the team's jobs, the lines, and the two tests it is handed")]
pub(super) fn tick(
    breaches: &mut Vec<Breach>,
    due: &mut Vec<Due>,
    holds: &[HeldLine],
    lanes: &[HeldLine],
    team: &Team,
    may_try: &MayTry,
    plan: &mut Planner,
    now: u32,
    rules: &BreachRules,
) -> Vec<Event> {
    let mut events = Vec::new();
    let mate = |place: Place| team.mates.iter().find(|m| m.place == place);
    for b in breaches.iter_mut() {
        let spot = b.spot;
        let crosser = |c: &Crosser| match mate(c.holder.place) {
            None => CrosserNow::Down,
            Some(m) if !m.free() => CrosserNow::Gone,
            Some(m) if m.playing != Some((Role::Crosser, spot)) && now >= c.holder.since + START_MS => CrosserNow::Gone,
            // Do not report AtCover/AtGather before the bot has actually switched to PlayKind::Breach.
            Some(m) if m.playing != Some((Role::Crosser, spot)) => CrosserNow::Moving,
            Some(m) if m.feet.distance_xz(c.cover) <= AT_COVER_M => CrosserNow::AtCover,
            Some(m) if m.feet.distance_xz(c.gather) <= AT_GATHER_M => CrosserNow::AtGather,
            Some(_) => CrosserNow::Moving,
        };
        let crossers = [crosser(&b.crossers[0]), crosser(&b.crossers[1])];
        let pinner = b.pinner.map(|p| match mate(p.place) {
            None => PinnerNow::Down,
            Some(m) if !m.free() => PinnerNow::Gone,
            Some(m) if m.playing != Some((Role::Pinner, spot)) && now >= p.since + START_MS => PinnerNow::Gone,
            Some(_) => PinnerNow::Up,
        });
        let spot_line = lanes.iter().find(|l| l.id == spot);
        let shooter = match team.kills.iter().find(|k| k.victim == b.shooter && k.time >= b.since) {
            Some(k) => Shooter::Died { by_job: k.killer.is_some_and(|q| b.places().any(|p| p == q)) },
            None if spot_line.is_some() => Shooter::Holds,
            None => Shooter::Unheld,
        };
        let flushed = spot_line.is_some_and(|l| l.is_flushed(now))
            || super::know::zone_flushed_in(&team.flushed_zones, b.at, now, super::threat::AREA_M);
        let objective_worse = match (b.points_at_open, team.points) {
            (Some([ours, theirs]), Some([ours_now, theirs_now])) => theirs_now > theirs || ours_now < ours,
            _ => false,
        };
        let facts = Facts { crossers, pinner, shooter, objective_worse, flushed };
        let (shooter, at, from, was, life_ms) = (b.shooter, b.at, b.from(), b.phase, now.saturating_sub(b.since));
        let bots = [Some(b.crossers[0].holder.place), Some(b.crossers[1].holder.place), b.pinner.map(|p| p.place)];
        let mut first_death = match b.phase {
            Phase::Hold { first_death, .. } => first_death,
            _ => None,
        };
        for step in b.step(&facts, now, rules) {
            if let Step::FirstDeath { at } = step {
                first_death = Some(at);
            }
            events.push(Event::Stepped { spot, shooter, at, from, was, step, life_ms, first_death, bots, crossers });
        }
    }
    breaches.retain(|b| !b.phase.ended());
    // Due spots: still held and fresh.
    due.retain(|d| now < d.until && holds.iter().any(|l| l.id == d.spot));
    if breaches.len() >= BREACHES_MAX || !due.iter().any(|d| d.next_try <= now) {
        return events;
    }
    let share = team.size.div_ceil(super::threat::JOB_SHARE);
    let off_objective_roles: usize = team
        .flank_jobs
        .iter()
        .filter(|j| !j.objective)
        .map(|j| usize::from(j.flanker.is_some()) + usize::from(j.pinner.is_some()))
        .sum::<usize>()
        + breaches.iter().filter(|b| !b.objective).map(|b| b.places().count()).sum::<usize>();
    // Objective spots first (§13), then the oldest due.
    let mut order: Vec<(bool, Due)> = due
        .iter()
        .filter(|d| d.next_try <= now)
        // [take.clear_first] A held line at a loose battery or covering our spawn exit is objective work.
        .filter_map(|d| {
            holds.iter().find(|l| l.id == d.spot).map(|l| {
                (
                    l.battery.is_some()
                        || d.kind == DueKind::SpawnExit
                        || team.objective_areas.iter().any(|&a| l.covers(a)),
                    *d,
                )
            })
        })
        .collect();
    order.sort_by_key(|(objective, d)| (!*objective, d.until));
    let mut spent = Vec::new();
    let mut retry = Vec::new();
    let mut planned_this_tick = false;
    for (objective, d) in order {
        if breaches.len() >= BREACHES_MAX {
            break;
        }
        let Some(line) = holds.iter().find(|l| l.id == d.spot) else {
            continue;
        };
        let spawn_exit = d.kind == DueKind::SpawnExit;
        // A Flank job on this spot is taken over (its bots are free for the Breach, its pinner first); one on another spot of
        // the same shooter keeps him (one job a shooter). [take.clear_first] A battery's held line takes over its shooter's
        // Flank job wherever it is: the Breach replaces it.
        let replaced = team.flank_jobs.iter().find(|j| j.spot == line.id || (line.battery.is_some() && j.shooter == line.shooter));
        let replaced_spot = replaced.map(|j| j.spot);
        if team.flank_jobs.iter().any(|j| j.shooter == line.shooter && Some(j.spot) != replaced_spot)
            || breaches.iter().any(|b| b.shooter == line.shooter)
        {
            continue;
        }
        let freed = replaced.filter(|j| !j.objective).map_or(0, |j| usize::from(j.flanker.is_some()) + usize::from(j.pinner.is_some()));
        let busy = |place: Place| {
            team.flank_jobs.iter().any(|j| Some(j.spot) != replaced_spot && j.role_of(place).is_some())
                || breaches.iter().any(|b| b.role_of(place).is_some())
        };
        let mut free: Vec<&Mate> = team
            .mates
            .iter()
            .filter(|m| m.free() && !busy(m.place) && !team.in_fight.contains(&m.place))
            .filter(|m| m.feet.distance_xz(line.at) <= super::threat::JOB_NEAR_M)
            .filter(|m| spawn_exit || !lanes.iter().any(|l| l.covers(m.feet)))
            .collect();
        // The Flank's pinner keeps the pin: last in the order, so it is not taken as a crosser.
        let pinning = replaced.and_then(|j| j.pinner).map(|h| h.place);
        free.sort_by(|a, b| (Some(a.place) == pinning).cmp(&(Some(b.place) == pinning)).then(a.feet.distance_xz(line.at).total_cmp(&b.feet.distance_xz(line.at))));
        if free.len() < CROSSERS {
            retry.push(d.spot);
            // PL3: who was near and why each could not cross, for the note.
            let mut refused = Refused { free: free.len() as u8, ..Refused::default() };
            for m in team.mates.iter().filter(|m| m.feet.distance_xz(line.at) <= super::threat::JOB_NEAR_M) {
                let count = match m.busy {
                    Some(b) => &mut refused.busy[b as usize],
                    None if busy(m.place) => &mut refused.role,
                    None if team.in_fight.contains(&m.place) => &mut refused.fight,
                    None if !spawn_exit && lanes.iter().any(|l| l.covers(m.feet)) => &mut refused.lane,
                    None => continue,
                };
                *count = count.saturating_add(1);
            }
            events.push(Event::NotOpened { spot: d.spot, why: NotOpened::NoCrossers(refused) });
            continue;
        }
        let with_pinner = free.len() > CROSSERS;
        let roles = CROSSERS + usize::from(with_pinner);
        let taken = off_objective_roles.saturating_sub(freed);
        if !objective && taken + CROSSERS > share {
            spent.push(d.spot);
            events.push(Event::NotOpened { spot: d.spot, why: NotOpened::Cap });
            continue;
        }
        // The pinner only inside the cap (the crossers first).
        let with_pinner = with_pinner && (objective || taken + roles <= share);
        let feet = [free[0].feet, free[1].feet];
        if feet.iter().any(|f| f.distance_xz(line.at) > rules.walk_max_m + rules.cover_m.1 + rules.gather_m.1) {
            retry.push(d.spot);
            events.push(Event::NotOpened { spot: d.spot, why: NotOpened::Plan(NoPlan::TooFar) });
            continue;
        }
        if planned_this_tick {
            continue;
        }
        planned_this_tick = true;
        let plans = match plan(line, feet, spawn_exit) {
            Ok(plans) => plans,
            Err(why) => {
                if why == NoPlan::TooFar {
                    retry.push(d.spot);
                } else {
                    spent.push(d.spot);
                }
                events.push(Event::NotOpened { spot: d.spot, why: NotOpened::Plan(why) });
                continue;
            }
        };
        let crossers = [0, 1].map(|k| Crosser { holder: Holder { place: free[k].place, since: now }, gather: plans[k].gather, cover: plans[k].cover });
        let walk_ms = (plans.iter().map(|p| p.walk_m).fold(0.0, f32::max) / WALK_M_S * 1000.0) as u32;
        let from = {
            let [a, b] = [plans[0].cover, plans[1].cover];
            Vec3::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, (a.z + b.z) * 0.5)
        };
        if let Err(why) = may_try(line, from) {
            spent.push(d.spot);
            events.push(Event::NotOpened { spot: d.spot, why });
            continue;
        }
        spent.push(d.spot);
        // The Flank's pinner if it is free here, else the next nearest.
        let pinner = with_pinner.then(|| {
            let place = pinning.filter(|p| free[CROSSERS..].iter().any(|m| m.place == *p)).unwrap_or(free[CROSSERS].place);
            Holder { place, since: now }
        });
        breaches.push(Breach::open(line, objective, pinner, crossers, team.points, walk_ms, now, rules));
        events.push(Event::Opened {
            spot: d.spot,
            pinner: pinner.is_some(),
            objective,
            crossers: [0, 1].map(|k| (free[k].place, plans[k].walk_m)),
            gather_ms: walk_ms + rules.gather_ms,
        });
    }
    due.retain(|d| !spent.contains(&d.spot));
    for d in due.iter_mut() {
        if retry.contains(&d.spot) {
            d.next_try = now.saturating_add(DUE_RETRY_MS);
        }
    }
    events
}

/// The bench's counts of the Breach, by team (`tests/tallies/owner/breach.rs`).
#[cfg(test)]
pub(super) mod tally {
    use super::{Event, NoPlan, NotOpened, Step};
    use crate::v026g::bots::concede::{Abort, Failed};
    use crate::v026g::bots::side::{Side, two_teams};

    pub(crate) const NAMES: [&str; 28] = [
        "due",
        "opened",
        "opened_with_pinner",
        "opened_objective",
        "no_cover",
        "no_pair",
        "no_gather",
        "too_far",
        "no_crossers",
        "cap",
        "conceded",
        "like_the_last",
        "went",
        "gather_wait_ms",
        "crossers_at_go",
        "holding",
        "first_death",
        "traded",
        "trade_ms",
        "shooter_killed_by_job",
        "shooter_died_other",
        "unheld",
        "failed_holder_down",
        "failed_untraded",
        "failed_gather_timeout",
        "failed_objective_worse",
        "failed_no_crossers",
        "failed_time",
    ];
    pub(crate) const PINNER_LOST: usize = NAMES.len();
    pub(crate) const CROSSER_DOWNS: usize = NAMES.len() + 1;
    /// Thinks an objective player waited out of a held lane for the team's Breach (§13, §14).
    pub(crate) const OBJECTIVE_WAITS: usize = NAMES.len() + 2;
    /// Frags a Breach's bots let go at a held spot while in the job (A170's held-spot rule: the Breach has no throw of its own).
    pub(crate) const FRAGS_AT_SPOT: usize = NAMES.len() + 3;
    /// [take.clear_first] The planner's runs ([`super::plan`]) and their time, µs.
    pub(crate) const PLAN_RUNS: usize = NAMES.len() + 4;
    pub(crate) const PLAN_US: usize = NAMES.len() + 5;
    pub(crate) const ALL: usize = NAMES.len() + 6;

    /// One run of the planner, `took` long.
    pub(crate) fn planned(side: Side, took: std::time::Duration) {
        add(side, PLAN_RUNS, 1);
        add(side, PLAN_US, took.as_micros() as u64);
    }

    // A match runs on one thread: its counts are the thread's (the topic reads the difference from its start).
    thread_local! {
        static COUNTS: std::cell::Cell<[[u64; ALL]; 2]> = const { std::cell::Cell::new([[0; ALL]; 2]) };
    }

    pub(crate) fn add(side: Side, i: usize, n: u64) {
        COUNTS.with(|cell| {
            let mut all = cell.get();
            all[two_teams::index(side)][i] += n;
            cell.set(all);
        });
    }

    pub(crate) fn counted() -> [[u64; ALL]; 2] {
        COUNTS.with(|cell| cell.get())
    }

    thread_local! {
        /// By team: each Breach bot's frags at held spots this life at the last tick.
        static FRAGS: std::cell::RefCell<[Vec<(usize, u32)>; 2]> = const { std::cell::RefCell::new([Vec::new(), Vec::new()]) };
    }

    /// The team's Breach bots and their frags at held spots this life (`GrenadeStats::thrown_at_spots`) at a tick: the rise since
    /// the last tick of each bot that was in a job then too is counted; a new life (fewer than before) counts from 0.
    pub(crate) fn frags(side: Side, now: &[(usize, u32)]) {
        let t = two_teams::index(side);
        let rise: u64 = FRAGS.with(|f| {
            let before = &f.borrow()[t];
            now.iter()
                .filter_map(|&(place, n)| before.iter().find(|(p, _)| *p == place).map(|&(_, b)| if n >= b { n - b } else { n }))
                .map(u64::from)
                .sum()
        });
        FRAGS.with(|f| f.borrow_mut()[t] = now.to_vec());
        if rise > 0 {
            add(side, FRAGS_AT_SPOT, rise);
        }
    }

    fn idx(name: &str) -> usize {
        NAMES.iter().position(|n| *n == name).expect("a breach tally")
    }

    /// One spot made due.
    pub(crate) fn due(side: Side) {
        add(side, idx("due"), 1);
    }

    /// An event of [`super::tick`].
    pub(crate) fn event(side: Side, event: &Event) {
        let one = |name: &str| add(side, idx(name), 1);
        match *event {
            Event::Opened { pinner, objective, .. } => {
                one("opened");
                if pinner {
                    one("opened_with_pinner");
                }
                if objective {
                    one("opened_objective");
                }
            }
            Event::NotOpened { why, .. } => one(match why {
                NotOpened::Plan(NoPlan::NoCover) => "no_cover",
                NotOpened::Plan(NoPlan::NoPair) => "no_pair",
                NotOpened::Plan(NoPlan::NoGather) => "no_gather",
                NotOpened::Plan(NoPlan::TooFar) => "too_far",
                NotOpened::NoCrossers(_) => "no_crossers",
                NotOpened::Cap => "cap",
                NotOpened::Conceded => "conceded",
            }),
            Event::Stepped { step, first_death, .. } => match step {
                Step::Went { waited_ms } => {
                    one("went");
                    add(side, idx("gather_wait_ms"), u64::from(waited_ms));
                    add(side, idx("crossers_at_go"), super::CROSSERS as u64);
                }
                Step::Holding { .. } => one("holding"),
                Step::FirstDeath { .. } => {
                    one("first_death");
                    add(side, CROSSER_DOWNS, 1);
                }
                Step::PinnerLost { .. } => add(side, PINNER_LOST, 1),
                Step::Ended(phase) => match phase {
                    super::Phase::Done { at, done: super::Done::ShooterDied { by_job } } => {
                        one(if by_job { "shooter_killed_by_job" } else { "shooter_died_other" });
                        if let Some(d) = first_death {
                            one("traded");
                            add(side, idx("trade_ms"), u64::from(at.saturating_sub(d)));
                        }
                    }
                    super::Phase::Done { .. } => one("unheld"),
                    super::Phase::Failed { why, .. } => one(match why {
                        Failed::HolderDown { .. } => "failed_holder_down",
                        Failed::Untraded => "failed_untraded",
                        Failed::GatherTimedOut => "failed_gather_timeout",
                        Failed::Aborted(Abort::ObjectiveWorse) => "failed_objective_worse",
                        Failed::Aborted(Abort::NoCrossers) => "failed_no_crossers",
                        Failed::Time => "failed_time",
                    }),
                    _ => {}
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: BreachRules = BreachRules {
        gather_ms: 8_000,
        walk_max_m: 1_000.0,
        go_ms: 6_000,
        hold_ms: 10_000,
        trade_ms: 5_000,
        apart_m: (6.0, 12.0),
        bearing_min_deg: 30.0,
        cover_m: (8.0, 22.0),
        gather_m: (5.0, 15.0),
    };

    fn line() -> HeldLine {
        HeldLine::for_test(4, 9, Vec3::new(0.0, 0.0, 30.0), &[Vec3::new(0.0, 0.0, 60.0)], Some(0))
    }

    fn job(now: u32) -> Breach {
        let h = |place| Holder { place, since: now };
        let c = |place, x| Crosser { holder: h(place), gather: Vec3::new(x, 0.0, 0.0), cover: Vec3::new(x, 0.0, 10.0) };
        Breach::open(&line(), false, Some(h(1)), [c(2, 0.0), c(3, 8.0)], None, 0, now, &RULES)
    }

    fn facts(a: CrosserNow, b: CrosserNow) -> Facts {
        Facts { crossers: [a, b], pinner: Some(PinnerNow::Up), shooter: Shooter::Holds, objective_worse: false, flushed: false }
    }

    fn failed(b: &Breach) -> Option<Failed> {
        match b.phase {
            Phase::Failed { why, .. } => Some(why),
            _ => None,
        }
    }

    use CrosserNow::*;

    /// [Breach] Gather -> Go when both are at their gather points; Go -> Hold at the cover points; the camper's death by the job
    /// ends it Done; the counts' steps on the way.
    #[test]
    fn a_breach_gathers_goes_on_one_tick_holds_and_ends_with_the_camper() {
        let mut b = job(1_000);
        assert!(b.step(&facts(AtGather, Moving), 2_000, &RULES).is_empty());
        assert_eq!(b.phase, Phase::Gather { until: 9_000 });
        assert_eq!(b.step(&facts(AtGather, AtGather), 4_000, &RULES), vec![Step::Went { waited_ms: 3_000 }]);
        assert_eq!(b.phase, Phase::Go { at: 4_000 });
        assert_eq!(b.step(&facts(AtCover, AtCover), 7_000, &RULES), vec![Step::Holding { took_ms: 3_000 }]);
        assert_eq!(b.phase, Phase::Hold { since: 7_000, first_death: None });
        let died = Facts { shooter: Shooter::Died { by_job: true }, ..facts(AtCover, AtCover) };
        let end = Phase::Done { at: 9_000, done: Done::ShooterDied { by_job: true } };
        assert_eq!(b.step(&died, 9_000, &RULES), vec![Step::Ended(end)]);
        // Ended stays ended.
        assert!(b.step(&facts(Down, Down), 10_000, &RULES).is_empty());
        assert_eq!(b.phase, end);
    }

    /// [Breach] The fails, each with its reason: no gather in time, a crosser down or gone before the go, a crosser untraded,
    /// both down, the hold's time, the objective worse; an unheld spot is Done, not a failure; a lost pinner is no failure.
    #[test]
    fn a_breach_fails_with_its_reason() {
        let mut b = job(0);
        b.step(&facts(AtGather, Moving), 8_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::GatherTimedOut));
        let mut b = job(0);
        b.step(&facts(AtGather, Down), 1_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::HolderDown { role: Role::Crosser }));
        let mut b = job(0);
        b.step(&facts(Gone, Moving), 1_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::Aborted(Abort::NoCrossers)));
        // The pinner lost: noted, the job goes on.
        let mut b = job(0);
        let steps = b.step(&Facts { pinner: Some(PinnerNow::Down), ..facts(Moving, Moving) }, 1_000, &RULES);
        assert_eq!(steps, vec![Step::PinnerLost { down: true }]);
        assert_eq!((b.pinner, b.phase), (None, Phase::Gather { until: 8_000 }));
        // Go: the first crosser down -> Hold with its death; untraded after trade_ms.
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        let steps = b.step(&facts(Down, Moving), 2_000, &RULES);
        assert_eq!(steps, vec![Step::FirstDeath { at: 2_000 }, Step::Holding { took_ms: 1_000 }]);
        assert_eq!(b.phase, Phase::Hold { since: 2_000, first_death: Some(2_000) });
        b.step(&facts(Down, AtCover), 6_999, &RULES);
        assert!(!b.phase.ended());
        b.step(&facts(Down, AtCover), 7_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::Untraded));
        // Traded: the camper dies within the window.
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        b.step(&facts(Down, Moving), 2_000, &RULES);
        b.step(&Facts { shooter: Shooter::Died { by_job: true }, ..facts(Down, AtCover) }, 5_000, &RULES);
        assert_eq!(b.phase, Phase::Done { at: 5_000, done: Done::ShooterDied { by_job: true } });
        // Both down at once in Go; both gone after the go.
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        b.step(&facts(Down, Down), 2_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::HolderDown { role: Role::Crosser }));
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        b.step(&facts(Gone, Gone), 2_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::Aborted(Abort::NoCrossers)));
        // The go's time runs: Hold, then its time.
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        b.step(&facts(Moving, AtCover), 7_000, &RULES);
        assert_eq!(b.phase, Phase::Hold { since: 7_000, first_death: None });
        b.step(&facts(AtCover, AtCover), 17_000, &RULES);
        assert_eq!(failed(&b), Some(Failed::Time));
        // The objective worse aborts during Gather.
        let mut b = job(0);
        b.step(&Facts { objective_worse: true, ..facts(Moving, Moving) }, 500, &RULES);
        assert_eq!(failed(&b), Some(Failed::Aborted(Abort::ObjectiveWorse)));
        // Unheld: Done.
        let mut b = job(0);
        b.step(&Facts { shooter: Shooter::Unheld, ..facts(Moving, Moving) }, 500, &RULES);
        assert_eq!(b.phase, Phase::Done { at: 500, done: Done::Unheld });
    }

    #[test]
    fn objective_worse_does_not_abort_breach_in_go_or_hold() {
        // Once crossers have committed to Go or Hold, objective_worse must not abort mid-assault.
        let mut b = job(0);
        b.step(&facts(AtGather, AtGather), 1_000, &RULES);
        assert_eq!(b.phase, Phase::Go { at: 1_000 });
        assert!(
            b.step(&Facts { objective_worse: true, ..facts(Moving, Moving) }, 2_000, &RULES).is_empty(),
            "Go phase must not abort on ObjectiveWorse"
        );
        assert_eq!(b.phase, Phase::Go { at: 1_000 });
        // Transition to Hold even with objective_worse still true.
        assert_eq!(
            b.step(&Facts { objective_worse: true, ..facts(AtCover, AtCover) }, 3_000, &RULES),
            vec![Step::Holding { took_ms: 2_000 }]
        );
        assert_eq!(b.phase, Phase::Hold { since: 3_000, first_death: None });
        // Stay in Hold while objective_worse remains true.
        assert!(
            b.step(&Facts { objective_worse: true, ..facts(AtCover, AtCover) }, 5_000, &RULES).is_empty(),
            "Hold phase must not abort on ObjectiveWorse"
        );
        assert_eq!(b.phase, Phase::Hold { since: 3_000, first_death: None });
    }

    #[test]
    fn a_role_is_found_by_its_bot() {
        let b = job(0);
        assert_eq!(b.role_of(1), Some(BreachRole::Pinner));
        assert_eq!(b.role_of(3), Some(BreachRole::Crosser(1)));
        assert_eq!(b.role_of(7), None);
        assert_eq!(b.places().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(b.from(), Vec3::new(4.0, 0.0, 10.0));
    }

    fn team<'a>(mates: &'a [Mate], kills: &'a [Kill]) -> Team<'a> {
        Team { mates, size: 12, objective_areas: &[], flank_jobs: &[], kills, points: None, in_fight: &[], flushed_zones: Default::default() }
    }

    fn mate(place: Place, x: f32, z: f32, playing: Option<(Role, u32)>) -> Mate {
        Mate { place, feet: Vec3::new(x, 0.0, z), busy: None, playing, offer: None }
    }

    /// [Breach] A due spot opens with the two nearest free crossers out of his lanes and the next as the pinner; a crosser that
    /// does not take the play loses its role; his death by a crosser ends it Done.
    #[test]
    fn a_due_spot_opens_staffs_and_ends_with_his_death() {
        let held = [line()];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        // Bot 5 stands in his lane (z 30 -> 60, x 0): not taken; 1, 2, 3 out of it.
        let mates = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None), mate(3, 25.0, 0.0, None), mate(5, 0.0, 50.0, None)];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f + Vec3::new(0.0, 0.0, 5.0), walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 1_000, &RULES);
        assert_eq!(events, vec![Event::Opened { spot: 4, pinner: true, objective: false, crossers: [(1, 0.0), (2, 0.0)], gather_ms: 8_000 }]);
        assert!(due.is_empty());
        let b = &breaches[0];
        assert_eq!((b.crossers[0].holder.place, b.crossers[1].holder.place, b.pinner.map(|p| p.place)), (1, 2, Some(3)));
        // All took their plays; at the gather points: the go.
        let playing = [
            mate(1, 20.0, 20.0, Some((Role::Crosser, 4))),
            mate(2, -20.0, 20.0, Some((Role::Crosser, 4))),
            mate(3, 25.0, 0.0, Some((Role::Pinner, 4))),
        ];
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&playing, &[]), &ok, &mut plan, 2_000, &RULES);
        assert!(matches!(events[..], [Event::Stepped { step: Step::Went { .. }, .. }]), "{events:?}");
        // His death by crosser 2.
        let kills = [Kill { victim: 9, killer: Some(2), time: 3_000 }];
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&playing, &kills), &ok, &mut plan, 3_000, &RULES);
        assert!(
            matches!(events[..], [Event::Stepped { step: Step::Ended(Phase::Done { done: Done::ShooterDied { by_job: true }, .. }), .. }]),
            "{events:?}"
        );
        assert!(breaches.is_empty());
        // A crosser that never takes the play: gone after START_MS, the job aborted before the go.
        let mut due = vec![Due::flank(4, 20_000)];
        tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 10_000, &RULES);
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 10_000 + START_MS, &RULES);
        assert!(
            matches!(events.last(), Some(Event::Stepped { step: Step::Ended(Phase::Failed { why: Failed::Aborted(Abort::NoCrossers), .. }), .. })),
            "{events:?}"
        );
    }

    /// [take.clear_first] A man held off from at a loose battery: his held line of no lanes opens a Breach as objective work
    /// (outside the team's cap) with every free mate near him a crosser (no lanes to stand in), and his spot's fading ends it.
    #[test]
    fn a_battery_line_opens_as_objective_work_and_ends_when_his_spot_fades() {
        let hold = crate::v026g::bots::know::BatteryHold::new(9, Vec3::new(0.0, 0.0, 30.0), 900, 2, Vec3::new(0.0, 0.0, 28.0));
        let line = HeldLine::at_battery(&hold);
        let held = [line.clone()];
        let mut breaches = Vec::new();
        let mut due = vec![Due::battery(line.id, 20_000)];
        let mates = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None), mate(5, 0.0, 50.0, None)];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 1_000, &RULES);
        assert!(matches!(events[..], [Event::Opened { objective: true, .. }]), "{events:?}");
        assert_eq!(breaches[0].spot, line.id);
        // His spot faded: the line is gone from the held lines, the Breach is done (unheld).
        let events = tick(&mut breaches, &mut due, &[], &[], &team(&mates, &[]), &ok, &mut plan, 2_000, &RULES);
        assert!(matches!(events[..], [Event::Stepped { step: Step::Ended(Phase::Done { done: Done::Unheld, .. }), .. }]), "{events:?}");
    }

    /// [take.clear_first] A Flank job on his kill spot already runs when he holds a loose battery: the battery's Breach is not
    /// blocked by it (one job a shooter) but takes it over, its flanker a crosser; a kill spot's own due line of his stays
    /// blocked by that Flank as before.
    #[test]
    fn a_battery_line_takes_over_a_flank_on_its_shooter() {
        use crate::v026g::bots::threat::Job;
        let hold = crate::v026g::bots::know::BatteryHold::new(9, Vec3::new(0.0, 0.0, 30.0), 900, 2, Vec3::new(0.0, 0.0, 28.0));
        let line = HeldLine::at_battery(&hold);
        let held = [line.clone(), HeldLine::for_test(7, 9, Vec3::new(0.0, 0.0, 30.0), &[Vec3::new(0.0, 0.0, 60.0)], Some(0))];
        let flank = [Job::for_test(4, 9, 0, Some(Holder { place: 1, since: 0 }), Some(Holder { place: 3, since: 0 }))];
        let mates = [mate(1, 20.0, 20.0, Some((Role::Flanker, 4))), mate(2, -20.0, 20.0, None), mate(3, 25.0, 0.0, Some((Role::Pinner, 4)))];
        let team = Team { mates: &mates, size: 12, objective_areas: &[], flank_jobs: &flank, kills: &[], points: None, in_fight: &[], flushed_zones: Default::default() };
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        // His kill spot 7's own due line: blocked by the Flank on spot 4 (one job a shooter).
        let (mut breaches, mut due) = (Vec::new(), vec![Due::flank(7, 20_000)]);
        tick(&mut breaches, &mut due, &held, &held, &team, &ok, &mut plan, 1_000, &RULES);
        assert!(breaches.is_empty());
        // The battery's line: opens, the flanker a crosser, the pinner kept pinning.
        let (mut breaches, mut due) = (Vec::new(), vec![Due::battery(line.id, 20_000)]);
        let events = tick(&mut breaches, &mut due, &held, &held, &team, &ok, &mut plan, 1_000, &RULES);
        assert!(matches!(events[..], [Event::Opened { objective: true, .. }]), "{events:?}");
        let b = &breaches[0];
        assert!(b.crossers.iter().any(|c| c.holder.place == 1), "the flanker crosses: {b:?}");
        assert_eq!(b.pinner.map(|p| p.place), Some(3), "the pinner keeps the pin");
        // The commander's takeover (`commander.rs`, Opened): the Flank job on his kill spot 4 is the one taken over; it is
        // removed and its own spot rests.
        let mut jobs = flank.to_vec();
        let i = taken_over(&jobs, line.id, &breaches).expect("his Flank is taken over");
        let job = jobs.remove(i);
        assert_eq!((job.spot, job.shooter), (4, 9));
        let mut rested = vec![(job.spot, 1_000 + crate::v026g::bots::threat::JOB_REST_MS)];
        // The next ticks: his kill spot 4 (held, no job on it or on him) opens no Flank while the battery's Breach runs, even
        // once the spot's rest is over; without the hold-off it would.
        use crate::v026g::bots::threat::{JobEnd, JobTeam, Opening, jobs_tick};
        let kill = HeldLine::for_test(4, 9, Vec3::new(0.0, 0.0, 30.0), &[Vec3::new(0.0, 0.0, 60.0)], Some(0));
        let others: Vec<Mate> = (10..14).map(|p| mate(p, -25.0 - p as f32, 10.0, None)).collect();
        let job_team = JobTeam {
            mates: &others,
            size: 12,
            objective_areas: &[],
            breach_roles: 3,
            flank_from: None,
            role_offer: false,
            strongest_first: false,
            spot: &crate::v026g::bots::threat::any_spot,
        };
        let unheld = |_| JobEnd::Faded;
        for now in [1_500, 1_000 + crate::v026g::bots::threat::JOB_REST_MS + 500] {
            let mut holds = vec![kill.clone()];
            flank_holds(&mut holds, &breaches);
            jobs_tick(&mut jobs, &mut rested, &holds, &held, Opening::Staffed, &job_team, &unheld, now);
            assert!(jobs.is_empty(), "no second job on him at {now} ms: {jobs:?}");
        }
        let mut without = Vec::new();
        jobs_tick(&mut without, &mut Vec::new(), std::slice::from_ref(&kill), &held, Opening::Staffed, &job_team, &unheld, 30_000);
        assert!(without.iter().any(|j| j.shooter == 9), "without the hold-off a Flank opens on him: {without:?}");
    }

    /// [Breach] No Breach without two free crossers, over the cap, or where the memory refuses it; the refusals are events.
    #[test]
    fn a_due_spot_is_refused_with_its_reason() {
        let held = [line()];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let one = [mate(1, 20.0, 20.0, None)];
        let two = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None)];
        let run = |mates: &[Mate], size, may: &MayTry, plan: &mut Planner| {
            let mut breaches = Vec::new();
            let mut due = vec![Due::flank(4, 20_000)];
            let team = Team { mates, size, objective_areas: &[], flank_jobs: &[], kills: &[], points: None, in_fight: &[], flushed_zones: Default::default() };
            tick(&mut breaches, &mut due, &held, &held, &team, may, plan, 1_000, &RULES)
        };
        assert_eq!(run(&one, 12, &ok, &mut plan), vec![Event::NotOpened { spot: 4, why: NotOpened::NoCrossers(Refused { free: 1, ..Refused::default() }) }]);
        // A team of 3 has a cap of 1 bot in jobs off the objective.
        assert_eq!(run(&two, 3, &ok, &mut plan), vec![Event::NotOpened { spot: 4, why: NotOpened::Cap }]);
        let conceded = |_: &HeldLine, _: Vec3| Err(NotOpened::Conceded);
        assert_eq!(run(&two, 12, &conceded, &mut plan), vec![Event::NotOpened { spot: 4, why: NotOpened::Conceded }]);
        let mut no_cover = |_: &HeldLine, _: [Vec3; CROSSERS], _: bool| Err(NoPlan::NoCover);
        assert_eq!(run(&two, 12, &ok, &mut no_cover), vec![Event::NotOpened { spot: 4, why: NotOpened::Plan(NoPlan::NoCover) }]);
        // With two only: no pinner.
        assert_eq!(
            run(&two, 12, &ok, &mut plan),
            vec![Event::Opened { spot: 4, pinner: false, objective: false, crossers: [(1, 0.0), (2, 0.0)], gather_ms: 8_000 }]
        );
    }

    #[test]
    fn spawn_exit_breach_is_objective_and_recruits_spawn_trapped_crossers() {
        let held = [line()];
        // Both teammates stand inside the camper's lane (z = 50, x = 0), trapped at spawn, on a small team (size 3).
        let trapped = [mate(1, 0.0, 48.0, None), mate(2, 0.0, 52.0, None)];
        assert!(held[0].covers(trapped[0].feet) && held[0].covers(trapped[1].feet));
        let mut saw_allow_own_spawn = false;
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], allow_own_spawn: bool| {
            saw_allow_own_spawn = allow_own_spawn;
            Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }))
        };
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let team = Team { mates: &trapped, size: 3, objective_areas: &[], flank_jobs: &[], kills: &[], points: None, in_fight: &[], flushed_zones: Default::default() };
        let mut breaches = Vec::new();
        let mut due = vec![Due::spawn_exit(4, 20_000)];
        let events = tick(&mut breaches, &mut due, &held, &held, &team, &ok, &mut plan, 1_000, &RULES);
        assert!(
            matches!(events[..], [Event::Opened { spot: 4, objective: true, .. }]),
            "spawn_exit breach should bypass JOB_SHARE cap and recruit trapped crossers: {events:?}"
        );
        assert!(saw_allow_own_spawn, "spawn_exit breach should allow own-spawn gather/cover spots");
    }

    /// [Breach] A bot in a fight is no crosser: with bot 1 of the three free ones fighting, 2 and 3 cross and no pinner is left.
    #[test]
    fn a_bot_in_a_fight_is_no_crosser() {
        let held = [line()];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let mates = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None), mate(3, 25.0, 0.0, None)];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let fighting = Team { in_fight: &[1], ..team(&mates, &[]) };
        let events = tick(&mut breaches, &mut due, &held, &held, &fighting, &ok, &mut plan, 1_000, &RULES);
        assert_eq!(events, vec![Event::Opened { spot: 4, pinner: false, objective: false, crossers: [(2, 0.0), (3, 0.0)], gather_ms: 8_000 }]);
    }

    /// [PL3] A bot on Retreat or holding a TDM strike role is no crosser (7ddf8190, 455,258 ms: crossers 1 on Retreat and 6 on
    /// the strike's Flank were picked and `Gone` 5 s later): with two of the four near bots busy so, the other two cross; with
    /// three busy, the spot is not opened and the note names who was near and why each could not cross.
    #[test]
    fn a_bot_on_retreat_or_in_a_strike_role_is_no_crosser() {
        let held = [line()];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok(feet.map(|f| Plan { gather: f, cover: f, walk_m: 0.0 }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let busy = |m: Mate, busy| Mate { busy: Some(busy), ..m };
        let mates = [
            busy(mate(1, 20.0, 20.0, None), Busy::Retreat),
            busy(mate(2, -20.0, 20.0, None), Busy::Strike),
            mate(3, 25.0, 0.0, None),
            mate(4, -25.0, 0.0, None),
        ];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 1_000, &RULES);
        assert_eq!(events, vec![Event::Opened { spot: 4, pinner: false, objective: false, crossers: [(3, 0.0), (4, 0.0)], gather_ms: 8_000 }]);

        let fighting = [mates[0], mates[1], busy(mates[2], Busy::Strike), mates[3]];
        let (mut breaches, mut due) = (Vec::new(), vec![Due::flank(4, 20_000)]);
        let team = Team { in_fight: &[4], ..team(&fighting, &[]) };
        let events = tick(&mut breaches, &mut due, &held, &held, &team, &ok, &mut plan, 1_000, &RULES);
        let mut refused = Refused { free: 0, fight: 1, ..Refused::default() };
        refused.busy[Busy::Retreat as usize] = 1;
        refused.busy[Busy::Strike as usize] = 2;
        assert_eq!(events, vec![Event::NotOpened { spot: 4, why: NotOpened::NoCrossers(refused) }]);
        assert_eq!(events[0].note(), "breach on threat spot 4 not opened: NoCrossers: free 0 (retreat 1, strike 2, fight 1)");
        assert!(breaches.is_empty());
    }

    /// [Breach] On the soak field the plan finds two cover points the rules' distance and bearings apart that see his spot,
    /// out of his lanes, and a gather point for each out of his sight.
    #[test]
    fn the_plan_finds_two_cover_points_out_of_his_lanes_and_hidden_gather_points() {
        let tactics = Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut rng = Rng::new(7);
        let mut found = None;
        // Some spot of the field with a plan: the field's open middle and its walls.
        'search: for x in (-30..=30).step_by(10) {
            for z in (-30..=30).step_by(10) {
                let at = Vec3::new(x as f32, 0.0, z as f32);
                let Some(node) = tactics.world.grid.locate(Vec3::new(at.x, 1.0, at.z), 2.0) else {
                    continue;
                };
                let at = tactics.world.grid.position(node);
                let held = HeldLine::for_test(1, 9, at, &[at + Vec3::new(0.0, 0.0, 30.0)], Some(0));
                let feet = [at + Vec3::new(30.0, 0.0, 0.0), at + Vec3::new(-30.0, 0.0, 0.0)];
                let again = rng.clone();
                if let Ok(plans) = plan(&tactics, &held, std::slice::from_ref(&held), feet, None, 0, &RULES, false, &mut rng) {
                    found = Some((held, plans, again));
                    break 'search;
                }
            }
        }
        let (held, plans, mut again) = found.expect("a spot of the field with a plan");
        let [a, b] = [plans[0].cover, plans[1].cover];
        assert!((RULES.apart_m.0..=RULES.apart_m.1).contains(&a.distance_xz(b)), "{plans:?}");
        for p in plans {
            assert!(!held.covers(p.cover) && !held.covers(p.gather), "{p:?}");
            assert!((RULES.cover_m.0..=RULES.cover_m.1).contains(&p.cover.distance_xz(held.at)), "{p:?}");
            assert!(p.gather.distance_xz(held.at) >= p.cover.distance_xz(held.at) - 2.0, "{p:?}");
        }
        // Each walk is at least the straight line from the crosser.
        for (p, f) in plans.iter().zip(feet_of(&held)) {
            assert!(p.walk_m >= f.distance_xz(p.gather) - 1e-3, "{p:?}");
        }
        // The same spot with the crossers' walk capped under theirs: too far, not "no gather".
        let near = BreachRules { walk_max_m: 1.0, ..RULES };
        assert_eq!(plan(&tactics, &held, std::slice::from_ref(&held), feet_of(&held), None, 0, &near, false, &mut again), Err(NoPlan::TooFar));
    }

    fn feet_of(held: &HeldLine) -> [Vec3; CROSSERS] {
        [held.at + Vec3::new(30.0, 0.0, 0.0), held.at + Vec3::new(-30.0, 0.0, 0.0)]
    }

    /// [Breach] The gather has the longer crosser's walk at the walk cap, then `gather_ms`: a crosser 35 m off its gather
    /// point is given 10 s to walk it (the bench's first runs timed out with one crosser still on its way).
    #[test]
    fn the_gather_time_counts_the_longer_walk() {
        let held = [line()];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let mates = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None)];
        let walks = [35.0, 7.0];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| Ok([0, 1].map(|k| Plan { gather: feet[k], cover: feet[k], walk_m: walks[k] }));
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&mates, &[]), &ok, &mut plan, 1_000, &RULES);
        assert_eq!(events, vec![Event::Opened { spot: 4, pinner: false, objective: false, crossers: [(1, 35.0), (2, 7.0)], gather_ms: 17_433 }]);
        assert_eq!(breaches[0].phase, Phase::Gather { until: 18_433 });
    }

    /// Crossers standing on their gather points must not trigger Phase::Go before they have actually taken PlayKind::Breach.
    #[test]
    fn unstarted_crossers_on_gather_do_not_trigger_premature_go() {
        let held = [line()];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let mut plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| {
            Ok([0, 1].map(|k| Plan { gather: feet[k], cover: feet[k] + Vec3::new(0.0, 0.0, 5.0), walk_m: 0.0 }))
        };
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let not_playing = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None)];
        tick(&mut breaches, &mut due, &held, &held, &team(&not_playing, &[]), &ok, &mut plan, 1_000, &RULES);
        assert!(matches!(breaches[0].phase, Phase::Gather { .. }));
        // Within START_MS, both crossers are at gather distance but neither is playing Breach yet -> must remain Gather.
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&not_playing, &[]), &ok, &mut plan, 2_000, &RULES);
        assert!(events.is_empty(), "must not step to Go before crossers take Breach: {events:?}");
        assert!(matches!(breaches[0].phase, Phase::Gather { .. }));
        // Once both take PlayKind::Breach on spot 4, standing at gather triggers Phase::Go.
        let playing = [
            mate(1, 20.0, 20.0, Some((Role::Crosser, 4))),
            mate(2, -20.0, 20.0, Some((Role::Crosser, 4))),
        ];
        let events = tick(&mut breaches, &mut due, &held, &held, &team(&playing, &[]), &ok, &mut plan, 2_500, &RULES);
        assert!(!events.is_empty(), "should transition to Go once both crossers play Breach");
        assert!(matches!(breaches[0].phase, Phase::Go { .. }));
    }

    /// Post-frag flush window on a Breach's target HeldLine releases Gather -> Go early once one
    /// crosser is ready so the team swings on the displaced camper.
    #[test]
    fn post_frag_flush_releases_breach_gather_to_go_early() {
        let mut b = job(1_000);
        // Without flush, one crosser AtGather + one Moving stays in Gather.
        assert!(b.step(&facts(AtGather, Moving), 2_000, &RULES).is_empty());
        assert!(matches!(b.phase, Phase::Gather { .. }));
        // With target HeldLine in post-blast flush window, Gather -> Go releases immediately!
        let flushed_facts = Facts { flushed: true, ..facts(AtGather, Moving) };
        let steps = b.step(&flushed_facts, 2_500, &RULES);
        assert_eq!(steps, vec![Step::Went { waited_ms: 1_500 }]);
        assert_eq!(b.phase, Phase::Go { at: 2_500 });
    }

    #[test]
    fn bounded_plan_caches_raw_cover_bounds_walks_and_tick_defers_overflow() {
        let tactics = Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut rng = Rng::new(7);
        let mut found = None;
        'search: for x in (-30..=30).step_by(10) {
            for z in (-30..=30).step_by(10) {
                let at = Vec3::new(x as f32, 0.0, z as f32);
                let Some(node) = tactics.world.grid.locate(Vec3::new(at.x, 1.0, at.z), 2.0) else {
                    continue;
                };
                let at = tactics.world.grid.position(node);
                let held = HeldLine::for_test(1, 9, at, &[at + Vec3::new(0.0, 0.0, 30.0)], Some(0));
                let feet = [at + Vec3::new(30.0, 0.0, 0.0), at + Vec3::new(-30.0, 0.0, 0.0)];
                if let Ok(plans) = plan(&tactics, &held, std::slice::from_ref(&held), feet, None, 0, &RULES, false, &mut rng) {
                    found = Some((held, plans, feet));
                    break 'search;
                }
            }
        }
        let (held, plans, feet) = found.expect("field must yield a breach plan");
        let stats = tactics.walk_stats();
        assert!(
            stats.hits + stats.misses <= 8,
            "bounded plan must call walk_estimate at most 8 times, got {:?}",
            stats
        );
        let cached_len = tactics.spot_lists_len();
        // Blocking all cached cover spots via a fresh dynamic HeldLine reuses the cached cover ring
        // without adding another cache entry while still filtering dynamic lanes fresh.
        let blocking: Vec<HeldLine> = plans
            .iter()
            .enumerate()
            .map(|(i, p)| HeldLine::for_test(100 + i as u32, 9, held.at, &[p.cover], Some(0)))
            .collect();
        let all_blocked: Vec<HeldLine> = std::iter::once(held.clone()).chain(blocking).collect();
        let _ = plan(&tactics, &held, &all_blocked, feet, None, 0, &RULES, false, &mut rng);
        assert_eq!(tactics.spot_lists_len(), cached_len, "raw cover cache key must be reused across lane changes");

        // Tick straight-line pre-filter rejects far crossers with 0 plan calls, and caps plan() to 1/tick.
        let held_list = [
            HeldLine::for_test(4, 9, Vec3::new(0.0, 0.0, 30.0), &[Vec3::new(0.0, 0.0, 60.0)], Some(0)),
            HeldLine::for_test(5, 10, Vec3::new(20.0, 0.0, 30.0), &[Vec3::new(20.0, 0.0, 60.0)], Some(0)),
        ];
        let ok = |_: &HeldLine, _: Vec3| Ok(());
        let far_mates = [mate(1, 20.0, 20.0, None), mate(2, 45.0, 30.0, None)];
        let tight_rules = BreachRules { walk_max_m: 5.0, ..RULES };
        let plan_calls = std::cell::Cell::new(0usize);
        let mut count_plan = |_: &HeldLine, _: [Vec3; CROSSERS], _: bool| -> Result<[Plan; CROSSERS], NoPlan> {
            plan_calls.set(plan_calls.get() + 1);
            Err(NoPlan::NoCover)
        };
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let events = tick(&mut breaches, &mut due, &held_list[..1], &held_list[..1], &team(&far_mates, &[]), &ok, &mut count_plan, 1_000, &tight_rules);
        assert_eq!(plan_calls.get(), 0, "straight-line pre-filter must reject TooFar before plan()");
        assert_eq!(events, vec![Event::NotOpened { spot: 4, why: NotOpened::Plan(NoPlan::TooFar) }]);

        let mates = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None)];
        let mut due = vec![Due::flank(4, 20_000), Due::flank(5, 25_000)];
        let events = tick(&mut breaches, &mut due, &held_list, &held_list, &team(&mates, &[]), &ok, &mut count_plan, 1_000, &RULES);
        assert_eq!(plan_calls.get(), 1, "at most 1 breach::plan() per tick");
        assert_eq!(events, vec![Event::NotOpened { spot: 4, why: NotOpened::Plan(NoPlan::NoCover) }]);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].spot, 5, "second Due spot must stay deferred to next tick");
        let events2 = tick(&mut breaches, &mut due, &held_list, &held_list, &team(&mates, &[]), &ok, &mut count_plan, 2_000, &RULES);
        assert_eq!(plan_calls.get(), 2);
        assert_eq!(events2, vec![Event::NotOpened { spot: 5, why: NotOpened::Plan(NoPlan::NoCover) }]);
        assert!(due.is_empty());
    }

    #[test]
    fn breach_geometry_supports_wide_crossfire_and_transient_due_retry() {
        // Verify widened default BreachRules bounds.
        let default_rules = crate::v026g::bots::tuning::Tuning::default()
            .threat
            .breach
            .expect("breach on by default")
            .rules();
        assert_eq!(default_rules.apart_m, (5.0, 28.0));
        assert_eq!(default_rules.cover_m, (8.0, 24.0));
        assert_eq!(default_rules.walk_max_m, 55.0);

        // Verify wide crossfire plan constraints on the soak field (avoiding 20 m spawn zones).
        let tactics = Tactics::new(super::super::tactics::tests::field(), 1.0);
        let mut rng = Rng::new(11);
        let held_line = HeldLine::for_test(
            1,
            9,
            Vec3::new(50.0, 0.0, 20.0),
            &[Vec3::new(65.0, 0.0, 20.0)],
            Some(0),
        );
        let feet = [Vec3::new(28.0, 0.0, 30.0), Vec3::new(45.0, 0.0, 35.0)];
        let plans = plan(&tactics, &held_line, std::slice::from_ref(&held_line), feet, None, 0, &default_rules, false, &mut rng)
            .expect("widened breach rules find wide crossfire plan on field");
        let sep = plans[0].cover.distance_xz(plans[1].cover);
        assert!((5.0..=28.0).contains(&sep), "sep={sep}");
        for p in plans {
            assert!((8.0..=24.0).contains(&p.cover.distance_xz(held_line.at)));
            assert!(p.gather.distance_xz(held_line.at) >= p.cover.distance_xz(held_line.at) - 2.0);
            assert!(p.walk_m <= 55.0);
        }

        // Verify Due::next_try sets 2_500 ms backoff on transient failures (NoCrossers / TooFar)
        // and immediately spends static failures (Cap / NoCover).
        let held = [line()];
        let one = [mate(1, 20.0, 20.0, None)];
        let two = [mate(1, 20.0, 20.0, None), mate(2, -20.0, 20.0, None)];
        let mut breaches = Vec::new();
        let mut due = vec![Due::flank(4, 20_000)];
        let mut ok_plan = |_: &HeldLine, feet: [Vec3; CROSSERS], _: bool| {
            Ok(feet.map(|f| Plan { gather: f, cover: f + Vec3::new(0.0, 0.0, 5.0), walk_m: 0.0 }))
        };
        let mut far_plan = |_: &HeldLine, _: [Vec3; CROSSERS], _: bool| Err(NoPlan::TooFar);
        let ok = |_: &HeldLine, _: Vec3| Ok(());

        let ev = tick(&mut breaches, &mut due, &held, &held, &team(&one, &[]), &ok, &mut ok_plan, 1_000, &default_rules);
        assert_eq!(ev, vec![Event::NotOpened { spot: 4, why: NotOpened::NoCrossers(Refused { free: 1, ..Refused::default() }) }]);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].next_try, 1_000 + DUE_RETRY_MS);

        // Before 1_000 + DUE_RETRY_MS: skipped cleanly (no repeated NotOpened even with 2 bots ready).
        assert!(tick(&mut breaches, &mut due, &held, &held, &team(&two, &[]), &ok, &mut ok_plan, 2_000, &default_rules).is_empty());
        // At 1_000 + DUE_RETRY_MS with TooFar: retries and sets another backoff.
        let ev2 = tick(&mut breaches, &mut due, &held, &held, &team(&two, &[]), &ok, &mut far_plan, 3_500, &default_rules);
        assert_eq!(ev2, vec![Event::NotOpened { spot: 4, why: NotOpened::Plan(NoPlan::TooFar) }]);
        assert_eq!(due[0].next_try, 3_500 + DUE_RETRY_MS);
        // Once next_try arrives and crossers + plan succeed: opens and consumes Due!
        let ev3 = tick(&mut breaches, &mut due, &held, &held, &team(&two, &[]), &ok, &mut ok_plan, 6_000, &default_rules);
        assert!(matches!(ev3[..], [Event::Opened { spot: 4, .. }]));
        assert!(due.is_empty());

        // Static NoCover spends Due immediately.
        breaches.clear();
        let mut due_static = vec![Due::flank(4, 20_000)];
        let mut no_cover = |_: &HeldLine, _: [Vec3; CROSSERS], _: bool| Err(NoPlan::NoCover);
        tick(&mut breaches, &mut due_static, &held, &held, &team(&two, &[]), &ok, &mut no_cover, 7_000, &default_rules);
        assert!(due_static.is_empty());
    }
}
