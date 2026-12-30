//! [anomaly batteries] Collect's take of a battery whose stand lies in an energy core's zones that switch (level_02's fruit
//! cloud: `switch_take`'s forecast). No crossing reaches such a stand (`collect::crossing_to` finds no dry floor in a line, and
//! the routed crossing walks only zones on all match), so the take walks its own way: from the cheapest dry entry over walk
//! links to the stand ([`switch_take::way_in`]), the stand, and the same way back out, by straight steps the play vouches for
//! (`Intent::straight` + `Intent::zone_ok`; no route, no way out of the zone walked for it meanwhile).
//!
//! The decision ([`decide`]), one event line each time it changes:
//! - rule (a): no zone of the core that switches comes on over the plan (the energy forecast with this body's move, the
//!   others moving in or bound there, and a container's use at the take), and the cost of the zones on all the while (the
//!   core's low states) is borne by the crossings' spend ([`Ctx::zone_spend`]);
//! - rule (b): else, with its team behind on points, the whole plan's cost (the zones that come on included, each at the
//!   floor's place in it, through the bot's armour into the pools) borne by that spend, which keeps a reserve in every pool it
//!   takes from.
//!
//! The take re-forecasts what is left every [`CHECK_MS`] and walks out at once when the rule that let it in no longer holds
//! (or neither does). The stand is the client's use ([`hold_ms`]): the press on the tick the view ray meets the box, carried
//! once the holster ends; a world past that with no carry is a use that started nothing, and the take walks out.

use std::sync::Arc;

use mapdata::{NodeId, Vec3};

use super::{Ctx, Intent, Look, Pace, Step, TargetRef};
use crate::v026g::bots::anomalies::EnergyCore;
use crate::v026g::bots::guns::HandTimes;
use crate::v026g::bots::nav_log::{self, Kind, PREFIX};
use crate::v026g::bots::switch_take::{self, CARRIER_SHARE, Forecast, Pace as Gait, Part, RUN_MPS, SPRINT_MPS};
use crate::v026g::bots::view::TeamPoints;
use crate::v026g::bots::zone_cost::{Cost, Reserve};

/// [anomaly batteries] How long a use of a battery on the ground takes from the press to the carry, ms: the holster of the
/// weapon in the hands, `hide_time / (1 + S22)` on the 50 ms tick (`tick_active_object` 0x2D7650, the holster's clip
/// stretched over `max(0, 1 + S22)` 0x30D9C0 -> 0x30DF10; `docs/notes/using_the_world.md`: the rule matched 1,958 of 1,973
/// bot takes in the live recordings). The bot's own: its kit's gun, its skill 104 ([`HandTimes`]; the longest of the game
/// data's weapons with no skill for a bot whose kit is not known). The carry state's `take_time` (0.5 s,
/// `states[0]/take_time`) plays after the carry and does not hold the body; Dexterous Hands (401) only speeds that.
pub(super) fn hold_ms(cx: &Ctx) -> u32 {
    hold_of(cx.bot.hands)
}

/// [`hold_ms`] of hands `hands`.
fn hold_of(hands: HandTimes) -> u32 {
    let tick = crate::v026g::bots::anomalies::TICK_MS;
    hands.holster_ms.div_ceil(tick) * tick
}

/// [`hold_ms`] in seconds, for the forecast's stand.
fn hold_s(cx: &Ctx) -> f32 {
    hold_ms(cx) as f32 / 1000.0
}
/// How often the take forecasts what is left of it again, ms.
const CHECK_MS: u32 = 500;
/// A body moving toward the way's entry or the stand and this near it, m (across), counts as bound for the core's zones (a
/// step or two from going in; a teammate walking along farther off, an escort, is not).
const HEADING_IN_M: f32 = 5.0;
/// A body moving at least this fast, m/s, adds its rise (the client: a speed of 0.001 or more, `notify_actions_subscribers`;
/// the view's velocity is a world's, so a little slack).
const MOVING_MPS: f32 = 0.3;
/// The way's next point the straight walk heads for, m along the way ahead of the body.
const AHEAD_M: f32 = 2.5;
/// A walk on the way (in or out) has stalled when it made less than this share of its pace's way over [`STALL_WINDOW_MS`],
/// or stayed on one floor of the way over [`STALL_LEG_MS`]: a straight walk has no stuck or pocket handling of its own
/// (`Intent::straight`), so the take watches it.
const STALL_SHARE: f32 = 0.5;
const STALL_WINDOW_MS: u32 = 1_000;
const STALL_LEG_MS: u32 = 2_000;
/// A walk's start (from a stand, or turned round for the way out) is given this long before the watch runs, ms.
const STALL_GRACE_MS: u32 = 500;
/// The pace a walk on the way is expected to make, m/s: a carrier's walk (`kin::CarrierSprint`, the run's 3.5 x 0.95), the
/// slowest the take walks; a sprint is asked for, not sure (the way may not allow it).
const STALL_MPS: f32 = RUN_MPS * CARRIER_SHARE;
/// The last stretch of the way in, m: at a walk with the view on the battery, USE pressed when the ray meets it (the client
/// refuses a use while sprinting, `can_use` 0x300710).
const LAST_M: f32 = 3.0;

/// Which rule let the take in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// (a): no zone that switches comes on over the plan.
    Off,
    /// (b): its team behind, the plan's whole cost borne with the reserve.
    Behind,
}

/// A take decided on: its way in (dry entry first, the stand last), the gait in and the forecast that let it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    pub(super) way: Arc<Vec<NodeId>>,
    gait: Gait,
    rule: Rule,
    forecast: Forecast,
}

/// Where a take stands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Walking the way in.
    In,
    /// At the stand since `since`.
    Stand { since: u32 },
    /// Walking the way back out, for `why`.
    Out { why: &'static str },
}

/// A take under way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Take {
    plan: Plan,
    phase: Phase,
    /// The floor of the way the body is at (its index).
    along: usize,
    /// When what is left was last forecast.
    checked: u32,
    /// The pools at the begin: the exit line's loss against the forecast.
    start: Reserve,
    /// The stall watch of the walk in or out.
    watch: Watch,
    /// When the take began, and when its USE was pressed (the drive's press on the view ray's meet), if it was.
    begun: u32,
    pressed: Option<u32>,
}

/// [stall] A straight walk's progress along the way: since when the window runs and the metres along the way then; the floor
/// of the way the body is on and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Watch {
    window: (u32, f32),
    leg: (usize, u32),
}

impl Watch {
    /// Afresh at `now`, the body on floor `along` of the way, `m` metres along it: it runs from [`STALL_GRACE_MS`] on.
    fn from(now: u32, along: usize, m: f32) -> Self {
        let start = now + STALL_GRACE_MS;
        Self { window: (start, m), leg: (along, start) }
    }

    /// Whether the walk at `mps` stalled ([`STALL_SHARE`]), the body on floor `along`, `m` metres along the way at `now`:
    /// why, else `None`.
    fn stalled(&mut self, now: u32, along: usize, m: f32, mps: f32) -> Option<&'static str> {
        if along != self.leg.0 {
            self.leg = (along, now);
        } else if now > self.leg.1 + STALL_LEG_MS {
            return Some("stalled: on one floor of the way over 2 s");
        }
        let (since, from) = self.window;
        if now >= since + STALL_WINDOW_MS {
            let expected = mps * now.saturating_sub(since) as f32 / 1000.0;
            if (m - from).abs() < STALL_SHARE * expected {
                return Some("stalled: under half its pace's way over 1 s");
            }
            self.window = (now, m);
        }
        None
    }
}

/// What a take's step says.
pub(super) enum Next {
    Step(Step),
    /// Out of the zones with the battery: home with it.
    Bring,
}

/// [core ways] Why a battery in an energy core's zones is not taken yet: its way in is being worked out (`Memo::zone_way_ask`).
pub(super) const WAY_PENDING: &str = "its way in is being worked out";

/// The energy core whose zone that switches marks the floor `stand`, if one does.
fn core_at<'a>(cx: &Ctx<'a>, stand: NodeId) -> Option<EnergyCore<'a>> {
    let hazards = &cx.tactics.hazards;
    let anomalies = hazards.anomalies()?;
    hazards.zones_at(stand).filter(|zone| zone.switches()).find_map(|zone| anomalies.energy_core(zone.zone))
}

/// The floor of the stand to take the battery lying at `at` from.
fn stand_node(cx: &Ctx, at: Vec3) -> Option<NodeId> {
    let stand = cx.tactics.stand_to_take(at)?;
    cx.tactics.world.grid.locate(stand, 3.0)
}

/// Whether the battery lying at `at` stands in an energy core's zones that switch: its take is this module's.
pub(super) fn in_core(cx: &Ctx, at: Vec3) -> bool {
    stand_node(cx, at).is_some_and(|node| core_at(cx, node).is_some())
}

/// The other bodies moving in the core's zones (the feet or the body's middle in a zone's own shape, no margin), or bound there
/// (within [`HEADING_IN_M`] of `entry` or `stand` and moving toward it): how many, and what they add a second (each at the
/// core's sprint rise, the most a body adds: their gait is not known).
fn others(cx: &Ctx, core: EnergyCore, entry: Vec3, stand: Vec3) -> (usize, f32) {
    let hazards = &cx.tactics.hazards;
    let in_shape = |feet: Vec3| {
        let middle = feet + Vec3::new(0.0, 0.9, 0.0);
        hazards
            .zones
            .iter()
            .filter(|zone| core.has_zone(zone.zone))
            .any(|zone| zone.shapes.iter().any(|shape| shape.contains(feet) || shape.contains(middle)))
    };
    let n = cx
        .view
        .places
        .iter()
        .filter(|p| p.place != cx.me.place && p.present && p.alive)
        .filter(|p| p.velocity[0].hypot(p.velocity[1]) >= MOVING_MPS)
        .filter(|p| {
            let toward = |to: Vec3| {
                p.feet.distance_xz(to) <= HEADING_IN_M && p.velocity[0] * (to.x - p.feet.x) + p.velocity[1] * (to.z - p.feet.z) > 0.0
            };
            toward(entry)
                || toward(stand)
                || in_shape(p.feet)
        })
        .count();
    (n, n as f32 * core.rise().sprint)
}

/// The forecast of the plan left from floor `along` of `way` in: the rest of the way in at `gait`, `stand_s` at the stand,
/// the container's use, the whole way back out at a carrier's pace (`out_from`: the floor the way out starts from).
#[allow(clippy::too_many_arguments, reason = "one plan as the take has it now: the way, how far along it, and how it goes on")]
fn forecast_rest(
    cx: &Ctx,
    core: EnergyCore,
    way: &[NodeId],
    along: usize,
    gait: Gait,
    stand_s: f32,
    bump: bool,
    others_per_s: f32,
) -> Forecast {
    let mps = match gait {
        Gait::Sprint => SPRINT_MPS,
        Gait::Run => RUN_MPS,
    };
    let back: Vec<NodeId> = way.iter().rev().copied().collect();
    let stand = *way.last().expect("a way has its stand");
    let mut parts = Vec::with_capacity(4);
    let rest = &way[along.min(way.len() - 1)..];
    if rest.len() > 1 {
        parts.push(Part::Walk { nodes: rest, mps, pace: gait });
    }
    if stand_s > 0.0 {
        parts.push(Part::Stand { node: stand, seconds: stand_s });
    }
    if bump {
        parts.push(Part::Bump { energy: core.container_use() });
    }
    parts.push(Part::Walk { nodes: &back, mps: RUN_MPS * CARRIER_SHARE, pace: Gait::Run });
    let rule = super::memo::RoutedRule::of(&cx.tuning.hazard, cx.tactics.world.grid.body().radius);
    switch_take::forecast(&cx.tactics.hazards, &cx.tactics.world.grid, core, &parts, cx.now, others_per_s, cx.zone_armour(), rule.hurt)
}

/// The forecast out from floor `along` now (the way back from there), at a carrier's pace.
fn forecast_out(cx: &Ctx, core: EnergyCore, way: &[NodeId], along: usize, others_per_s: f32) -> Forecast {
    let back: Vec<NodeId> = way[..=along.min(way.len() - 1)].iter().rev().copied().collect();
    let parts = [Part::Walk { nodes: &back, mps: RUN_MPS * CARRIER_SHARE, pace: Gait::Run }];
    let rule = super::memo::RoutedRule::of(&cx.tuning.hazard, cx.tactics.world.grid.body().radius);
    switch_take::forecast(&cx.tactics.hazards, &cx.tactics.world.grid, core, &parts, cx.now, others_per_s, cx.zone_armour(), rule.hurt)
}

/// This team's points over the other's; none for a lone side, which is behind no one.
fn score_gap(cx: &Ctx) -> Option<f32> {
    cx.view.standing.points(cx.me.side).map(TeamPoints::gap)
}

/// Rules (a) and (b) on `f`: the rule that lets it, else why each failed.
fn judge(cx: &Ctx, f: &Forecast, spend_left: f32, spend_share: f32) -> Result<Rule, String> {
    let budget = cx.budget();
    let borne = budget.reserve.refusal(f.cost, spend_share, spend_left);
    let a = match (f.switch_on, &borne) {
        (false, None) => return Ok(Rule::Off),
        (true, _) => format!(
            "rule (a) checked: a zone that switches is on {:.2} s of the plan (energy peak {:.0}, state threshold {})",
            f.on_s,
            f.energy_peak,
            f.peak_threshold.map_or("-".to_owned(), |t| format!("{t:.0}"))
        ),
        (false, Some(why)) => format!("rule (a) checked: no zone that switches comes on, but the cost is not borne: {why}"),
    };
    let Some(gap) = score_gap(cx) else {
        return Err(format!("{a}; rule (b): a side alone is behind no one"));
    };
    let b = if gap >= 0.0 {
        format!("rule (b): the team is not behind (points {gap:+.0})")
    } else if let Some(why) = borne {
        format!("rule (b): behind {gap:+.0}, the cost is not borne: {why}")
    } else {
        return Ok(Rule::Behind);
    };
    Err(format!("{a}; {b}"))
}

/// The event line of a decision or a take's turn.
#[allow(clippy::too_many_arguments, reason = "a log line: what it writes")]
fn line(cx: &Ctx, at: Vec3, core: EnergyCore, what: &str, entry: Vec3, way_m: f32, gait: Gait, n_others: usize, f: &Forecast) -> String {
    let budget = cx.budget();
    let r = &budget.reserve;
    let energy = core.energy();
    format!(
        "{PREFIX}zone take battery at {} ({}, energy {energy:.0}, state {}): {what}; way {way_m:.1} m from {}, gait {gait:?}, \
         {:.2} s moving + {:.2} s standing, energy peak {:.0} end {:.0} (threshold {}), switching zone on {:.2} s, others moving {n_others} \
         (+{:.0}/s at sprint), container use +{:.0} counted (not proven), damage {}, health body {:.3} head {:.3} infection {:.3} pain {:.3}",
        nav_log::at(at),
        core.name(),
        core.state_at(energy).map_or("-".to_owned(), |s| s.to_string()),
        nav_log::at(entry),
        f.moving_s,
        f.standing_s,
        f.energy_peak,
        f.energy_end,
        f.peak_threshold.map_or("-".to_owned(), |t| format!("{t:.0}")),
        f.on_s,
        n_others as f32 * core.rise().sprint,
        core.container_use(),
        cost_text(f.cost),
        r.body,
        r.head,
        r.infection,
        r.pain,
    )
}

fn cost_text(c: Cost) -> String {
    format!("body {:.3} head {:.3} infection {:.3} pain {:.3}", c.body, c.head, c.infection, c.pain)
}

/// [anomaly batteries] Whether the battery lying at `at` (its stand in a core's zones that switch, [`in_core`]) is taken now,
/// by which rule and plan; else why not. Each verdict writes its event line once per battery, verdict, energy step and health
/// step (`Ctx::lines`, keyed); `every`: each time (the walk to the entry's own decision).
pub(super) fn decide(cx: &Ctx, at: Vec3, every: bool) -> Result<Plan, &'static str> {
    let Some(stand) = stand_node(cx, at) else {
        return Err("no stand to take it from");
    };
    let Some(core) = core_at(cx, stand) else {
        return Err("no energy core at its stand");
    };
    let Some(side) = cx.bot.map_side else {
        return Err("no side known");
    };
    let grid = &cx.tactics.world.grid;
    let key = |verdict: &str, energy: f32, n: usize| {
        (!every).then(|| nav_log::key((
            "zone take",
            (at.x * 4.0) as i32,
            (at.z * 4.0) as i32,
            verdict.to_owned(),
            (energy / 250.0) as i32,
            (cx.budget().health() * 10.0) as i32,
            n,
            cx.view.standing.points(cx.me.side),
        )))
    };
    // [core ways] Its way in under way (not kept for the zones and live fields now): no take yet.
    let way = match cx.memo.zone_way_ask(cx.tactics, core, side, stand) {
        crate::v026g::bots::plays::memo::ZoneWayAsk::Pending => return Err(WAY_PENDING),
        crate::v026g::bots::plays::memo::ZoneWayAsk::Way(way) => way,
    };
    let Some(way) = way else {
        let text = format!(
            "{PREFIX}zone take battery at {} ({}): refused: no way in over walk links from a dry floor the side reaches",
            nav_log::at(at),
            core.name()
        );
        cx.lines.push(Kind::ZoneTake, key("no way", 0.0, 0), text);
        return Err("no way into its zone");
    };
    let entry = grid.position(way[0]);
    let way_m = switch_take::way_m(grid, &way);
    let (n, others_per_s) = others(cx, core, entry, grid.position(stand));
    // The gait in with the least damage (the most of any pool), then the lower energy peak.
    let (gait, f) = [Gait::Run, Gait::Sprint]
        .into_iter()
        .map(|gait| (gait, forecast_rest(cx, core, &way, 0, gait, hold_s(cx), true, others_per_s)))
        .min_by(|(_, a), (_, b)| a.cost.most().total_cmp(&b.cost.most()).then(a.energy_peak.total_cmp(&b.energy_peak)))
        .expect("two gaits");
    let spend = cx.zone_spend();
    match judge(cx, &f, spend.left, spend.share) {
        Ok(rule) => {
            let what = match rule {
                Rule::Off => "taken by rule (a)".to_owned(),
                Rule::Behind => format!("taken by rule (b): behind {:+.0}", score_gap(cx).expect("rule (b) lets a team in, behind by a gap")),
            };
            if !every {
                cx.lines.push(Kind::ZoneTake, key(&what, core.energy(), n), line(cx, at, core, &what, entry, way_m, gait, n, &f));
            }
            Ok(Plan { way, gait, rule, forecast: f })
        }
        Err(why) => {
            let what = format!("refused: {why}");
            cx.lines.push(Kind::ZoneTake, key("refused", core.energy(), n), line(cx, at, core, &what, entry, way_m, gait, n, &f));
            Err("its zone's take is refused")
        }
    }
}

/// [OB2 pit entry] How near the entry, m across, collect's walk to a take's entry goes on to once the body is near it and not
/// begun ([`fetch_intent`]): within it the feet are on the entry's own floor (the next floor's centre is a cell, 0.25 m, off),
/// so the walk ends on the floor the take starts from. A walk ended where every walk ends ([`crate::v026g::bots::tactics::ARRIVE_M`],
/// 0.6 m) could stop one floor short of the entry across a link the take's straight walk does not make (a crouch-only or a
/// walk-marked link, a riser under 0.5 m), where [`fetch_begins`] refuses and the motor walks no further.
pub(crate) const ENTRY_ARRIVE_M: f32 = 0.1;

/// [OB2 pit entry] Whether feet at `feet` are beside a spot `at`: within `reach_m` across and 1.5 m up or down.
fn beside_entry(feet: Vec3, at: Vec3, reach_m: f32) -> bool {
    feet.distance_xz(at) <= reach_m && (feet.y - at.y).abs() < 1.5
}

/// [OB2 pit entry] Whether feet at `feet` are near a take's entry at `entry` for collect's fetch: beside it ([`beside_entry`],
/// the fetch's `reach_m`), or beside the point the drive moves a plain walk's goal to off a lip (`path::off_lip`, up to
/// `path::REST_SHIFT_M` in): a plain walk to an entry on or near a lip ends within 0.6 m of that point, which may lie farther
/// from the entry than the reach. Near it, the fetch asks its begin test and walks on to the entry itself.
pub(crate) fn fetch_near(grid: &mapdata::WalkGrid, feet: Vec3, entry: Vec3, reach_m: f32) -> bool {
    beside_entry(feet, entry, reach_m) || crate::v026g::bots::path::off_lip(grid, entry).is_some_and(|moved| beside_entry(feet, moved, reach_m))
}

/// [OB2 pit entry] Collect's walk to a take's entry at `entry` at `pace`, the feet at `feet`: from farther off than
/// [`fetch_near`], a route to the spot ended where every walk ends (within 0.6 m across, so near it); near it and not begun,
/// the same route walked on to within [`ENTRY_ARRIVE_M`] (the motor's exact end, `drive::exact_end_radius`), the spot kept
/// where it is (the drive moves no exact spot off a lip): onto the entry's floor, by the route's own crouch, sprint or jump,
/// its last [`ENTRY_WALK_M`] at a walk.
pub(crate) fn fetch_intent(grid: &mapdata::WalkGrid, feet: Vec3, entry: Vec3, pace: Pace, reach_m: f32) -> Intent {
    // A plain walk ends within the motor's arrive radius; the fetch's reach must hold that end, or it would never be near.
    debug_assert!(reach_m > crate::v026g::bots::tactics::ARRIVE_M, "reach {reach_m} m within the motor's end");
    if !fetch_near(grid, feet, entry, reach_m) {
        return Intent::to(entry, pace).within(0.0);
    }
    // The last [`ENTRY_WALK_M`] at a walk: the exact end has no let-go lead, and at a run the body slid ~0.6 m past the entry,
    // was planned back and rocked across it until a think landed inside its cell.
    let pace = if feet.distance_xz(entry) <= ENTRY_WALK_M { Pace::Walk } else { pace };
    Intent { exact_arrive_m: Some(ENTRY_ARRIVE_M), ..Intent::to(entry, pace).within(0.0) }
}

/// [OB2 pit entry] How near the entry, m across, [`fetch_intent`]'s exact walk goes at a walk ([`Pace::Walk`]): a running
/// body's stop carried it past the entry's floor (the motor's exact end lets go of no key early), and the fetch asks its begin
/// test only on the play's thinks; at a walk the body stops on the entry.
const ENTRY_WALK_M: f32 = 1.0;

/// [OB2 pit entry] How collect's fetch began a take ([`fetch_begins`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Begun {
    /// The feet's floor is the entry's.
    OnEntry,
    /// Where the motor ends the fetch's exact walk to the entry.
    Arrived,
    /// From a floor beside the entry whose straight lines to it and to the take's first step are walked ([`walked_line`]).
    Line,
}

/// [OB2 pit entry] What a straight line was walked to ([`NotBegun::LineBroken`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LineTo {
    /// The way's entry.
    Entry,
    /// The way's floor the take's first step heads for (the point [`AHEAD_M`] along the way from the way's floor nearest the
    /// feet, as the take's own step finds it).
    FirstStep(NodeId),
}

/// [OB2 pit entry] Why collect's fetch did not begin a take ([`fetch_begins`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NotBegun {
    /// No floor under the feet ([`mapdata::WalkGrid::locate`] within 1.5 m).
    NoFloor,
    /// The feet's floor is not beside the entry (the fetch's reach).
    NotBeside,
    /// The straight line from the feet's floor to `to` is not walked: it breaks after floor `at`.
    LineBroken { to: LineTo, at: NodeId },
}

/// [OB2 pit entry] Whether collect's fetch begins a take of `way` now, the feet at `feet` and the fetch's reach `reach_m`:
/// - the feet's floor (the nearest, [`mapdata::WalkGrid::locate`]) is the entry's ([`Begun::OnEntry`]);
/// - the feet are where the motor ends [`fetch_intent`]'s exact walk to the entry (`motor::exact_end_arrived`, the motor's own
///   rule, the route left taken as the feet's distance across: a play has no route; a walk the motor ended farther along a
///   route than across is planned again from the body, a route of that distance) ([`Begun::Arrived`]): so the fetch never
///   stands where its walk has ended while its begin test refuses;
/// - the feet's floor is beside the entry and the straight lines from it to the entry and to the take's first step are each
///   walked floor by floor ([`walked_line`]): the take walks by keys with no route, and a body beside the entry over a rail or
///   a ledge (floors joined only by jumps or drops, a crouch-only, walk-marked or side-line link, or walks that bend round the
///   rail's end) walked its keys into the rail and stalled there (School's pit stair, #3250's bench) ([`Begun::Line`]).
///
/// Otherwise the fetch walks on to the entry ([`fetch_intent`]) and says why ([`not_begun`]).
pub(crate) fn fetch_begins(grid: &mapdata::WalkGrid, feet: Vec3, way: &[NodeId], reach_m: f32) -> Result<Begun, NotBegun> {
    let entry = way[0];
    let at = grid.position(entry);
    let here = grid.locate(feet, 1.5);
    if here == Some(entry) {
        return Ok(Begun::OnEntry);
    }
    if crate::v026g::bots::motor::exact_end_arrived(feet.distance_xz(at), feet, at, ENTRY_ARRIVE_M) {
        return Ok(Begun::Arrived);
    }
    let here = here.ok_or(NotBegun::NoFloor)?;
    if !beside_entry(grid.position(here), at, reach_m) {
        return Err(NotBegun::NotBeside);
    }
    walked_line(grid, here, entry).map_err(|at| NotBegun::LineBroken { to: LineTo::Entry, at })?;
    let first = way[ahead(grid, way, track(grid, way, 0, feet, false), false).0];
    walked_line(grid, here, first).map_err(|at| NotBegun::LineBroken { to: LineTo::FirstStep(first), at })?;
    Ok(Begun::Line)
}

/// How near a point of the line a floor's centre is to stand for it, m: inside its cell (half a 0.25 m cell's diagonal).
const LINE_FLOOR_M: f32 = 0.18;
/// The step along the line between the points [`walked_line`] looks at, m.
const LINE_STEP_M: f32 = 0.1;

/// [OB2 pit entry] Whether the straight line from floor `from` to floor `to` is walked floor by floor: at each point of the
/// line, every [`LINE_STEP_M`], the floor under it is the one before or reached from it by a Walk link walked both ways
/// ([`walked_both_ways`]) to the linked floor nearest the point (and nearer it than the one before); the last is `to`. Else
/// the last floor reached.
fn walked_line(grid: &mapdata::WalkGrid, from: NodeId, to: NodeId) -> Result<(), NodeId> {
    let (a, b) = (grid.position(from), grid.position(to));
    let n = ((a.distance_xz(b) / LINE_STEP_M).ceil() as usize).max(1);
    let mut here = from;
    for i in 1..=n {
        let p = a + (b - a) * (i as f32 / n as f32);
        loop {
            let d = grid.position(here).distance_xz(p);
            if d <= LINE_FLOOR_M {
                break;
            }
            let next = grid
                .links(here)
                .map(|(c, _)| c)
                .filter(|&c| walked_both_ways(grid, here, c))
                .min_by(|&c, &e| grid.position(c).distance_xz(p).total_cmp(&grid.position(e).distance_xz(p)));
            match next {
                Some(c) if grid.position(c).distance_xz(p) < d => here = c,
                _ => return Err(here),
            }
        }
    }
    if here == to { Ok(()) } else { Err(here) }
}

/// Whether the straight walk makes the Walk link `a` -> `b` and back: both ways a Walk link any gait walks
/// ([`mapdata::WalkGrid::link_gait`] `WalkGait::Any`: no step up the walked step's height, no riser's press, not crouched
/// only), which the grid plans and the client's walk tick walks on its centre line (not [`mapdata::WalkGrid::walk_marked`],
/// and not [`mapdata::WalkGrid::walk_lane`]: a link the walk check passed only on a side line, which a body on the centre line
/// does not walk).
fn walked_both_ways(grid: &mapdata::WalkGrid, a: NodeId, b: NodeId) -> bool {
    let walked = |from: NodeId, to: NodeId| {
        grid.link_gait(from, to) == Some(mapdata::grid::WalkGait::Any)
            && grid.plans(from, to)
            && !grid.walk_marked(from, to)
            && grid.walk_lane(from, to).is_none()
    };
    walked(a, b) && walked(b, a)
}

/// [OB2 pit entry] The event line of a fetch near its take's entry `entry` whose begin test refused (`why`): the take is not
/// begun, the fetch walks on to the entry. Once a bot, entry and floor (`Lines` keyed), not once a tick.
pub(super) fn not_begun(cx: &Ctx, at: Vec3, entry: NodeId, why: NotBegun) {
    let grid = &cx.tactics.world.grid;
    let here = grid.locate(cx.me.feet, 1.5);
    let key = (u64::from(entry) << 32) | u64::from(here.unwrap_or(u32::MAX));
    let e = grid.position(entry);
    let floor = here.map_or("none".to_string(), |h| nav_log::at(grid.position(h)));
    let why = match why {
        NotBegun::NoFloor => "no floor under the feet".to_owned(),
        NotBegun::NotBeside => format!("the floor is {:.2} m across from the entry, past the reach", here.map_or(f32::NAN, |h| grid.position(h).distance_xz(e))),
        NotBegun::LineBroken { to: LineTo::Entry, at } => {
            format!("the straight line to the entry is not walked: it breaks after floor {}", nav_log::at(grid.position(at)))
        }
        NotBegun::LineBroken { to: LineTo::FirstStep(first), at } => format!(
            "the straight line to the take's first step {} is not walked: it breaks after floor {}",
            nav_log::at(grid.position(first)),
            nav_log::at(grid.position(at))
        ),
    };
    let moved = crate::v026g::bots::path::off_lip(grid, e).map_or(String::new(), |m| format!(" (on a lip: a plain walk's goal is moved to {})", nav_log::at(m)));
    cx.lines.push(
        Kind::ZoneTake,
        Some(key),
        format!(
            "{PREFIX}zone take battery at {}: not begun: feet {}, floor {floor}, entry {}{moved} {:.2} m across: {why}; walking on to the entry",
            nav_log::at(at),
            nav_log::at(cx.me.feet),
            nav_log::at(e),
            cx.me.feet.distance_xz(e)
        ),
    );
}

/// [OB2 pit entry] The event line of a take collect's fetch begins: the feet, the entry and which of [`fetch_begins`]'s tests
/// began it.
pub(super) fn begun_by(cx: &Ctx, at: Vec3, entry: NodeId, how: Begun) {
    let e = cx.tactics.world.grid.position(entry);
    let how = match how {
        Begun::OnEntry => "on the entry's floor",
        Begun::Arrived => "where the walk to the entry ends",
        Begun::Line => "beside the entry, the straight lines to it and to the first step walked",
    };
    cx.lines.push(
        Kind::ZoneTake,
        None,
        format!(
            "{PREFIX}zone take battery at {}: begun from feet {}, entry {} {:.2} m across: {how}",
            nav_log::at(at),
            nav_log::at(cx.me.feet),
            nav_log::at(e),
            cx.me.feet.distance_xz(e)
        ),
    );
}

/// The event line of a walk to a take's entry given up (`collect::State::Fetch`): the verdict now, `why` (the decision's own line
/// says what it forecast, unless the same one was written before).
pub(super) fn fetch_ended(cx: &Ctx, at: Vec3, why: &str) {
    cx.lines.push(Kind::ZoneTake, None, format!("{PREFIX}zone take battery at {}: walk to its entry ended: {why}", nav_log::at(at)));
}

impl Take {
    /// A take of `plan` begun at `now` (the body at its entry); its event line.
    pub(super) fn begin(cx: &Ctx, at: Vec3, plan: Plan) -> Self {
        if let Some(core) = core_at(cx, *plan.way.last().expect("a way has its stand")) {
            let grid = &cx.tactics.world.grid;
            let text = line(cx, at, core, "begun", grid.position(plan.way[0]), switch_take::way_m(grid, &plan.way), plan.gait, 0, &plan.forecast);
            cx.lines.push(Kind::ZoneTake, None, text);
        }
        Self { plan, phase: Phase::In, along: 0, checked: cx.now, start: cx.budget().reserve, watch: Watch::from(cx.now, 0, 0.0), begun: cx.now, pressed: None }
    }
}

/// The pools lost since `start`, against the plan's forecast `forecast`: the exit line's part.
fn loss_text(cx: &Ctx, start: Reserve, forecast: Cost) -> String {
    let now = cx.budget().reserve;
    format!(
        "lost body {:.3} head {:.3} infection {:.3} pain {:.3} (enemy fire counts), forecast for the whole plan {}",
        start.body - now.body,
        start.head - now.head,
        start.infection - now.infection,
        start.pain - now.pain,
        cost_text(forecast)
    )
}

/// How far along the way from its last floor the body is looked for, m: more than a sprint covers between two of the play's
/// steps (the floors are 0.25 m apart; a window of floors lagged a sprinting body, and the point ahead fell behind it).
const TRACK_M: f32 = 8.0;

/// The floor of `way` the body at `feet` is at: the nearest within [`TRACK_M`] of `along` along the way (ahead on the way
/// in, back on the way out).
fn track(grid: &mapdata::WalkGrid, way: &[NodeId], along: usize, feet: Vec3, out: bool) -> usize {
    let along = along.min(way.len() - 1);
    let gap = |i: usize| (grid.position(way[i]) - feet).length();
    let (mut best, mut best_d) = (along, gap(along));
    let (mut i, mut walked) = (along, 0.0);
    loop {
        let next = if out { i.checked_sub(1) } else { (i + 1 < way.len()).then_some(i + 1) };
        let Some(next) = next else { break };
        walked += (grid.position(way[next]) - grid.position(way[i])).length();
        if walked > TRACK_M {
            break;
        }
        i = next;
        let d = gap(i);
        if d < best_d {
            (best, best_d) = (i, d);
        }
    }
    best
}

/// The point [`AHEAD_M`] along `way` from floor `from`, toward its end (`out`: toward its start).
fn ahead(grid: &mapdata::WalkGrid, way: &[NodeId], from: usize, out: bool) -> (usize, Vec3) {
    let mut i = from;
    let mut d = 0.0;
    loop {
        let next = if out { i.checked_sub(1) } else { (i + 1 < way.len()).then_some(i + 1) };
        let Some(next) = next else {
            return (i, grid.position(way[i]));
        };
        d += (grid.position(way[next]) - grid.position(way[i])).length();
        i = next;
        if d >= AHEAD_M {
            return (i, grid.position(way[i]));
        }
    }
}

/// One step of a take under way (`collect::State::ZoneTake`).
pub(super) fn step(take: &mut Take, target: TargetRef, cx: &Ctx) -> Next {
    let grid = &cx.tactics.world.grid;
    let way = take.plan.way.clone();
    let stand_node = *way.last().expect("a way has its stand");
    let Some(core) = core_at(cx, stand_node) else {
        return Next::Step(Step::Failed("no energy core at its stand"));
    };
    let me = cx.me.feet;
    let has_it = cx.me.carried.battery().is_some();
    let lying = match target {
        TargetRef::Battery(b) => cx.battery_lying(b),
        _ => None,
    };
    let at = lying.unwrap_or_else(|| grid.position(stand_node));
    let out = matches!(take.phase, Phase::Out { .. });
    take.along = track(grid, &way, take.along, me, out);
    let entry = grid.position(way[0]);
    let way_m = switch_take::way_m(grid, &way);
    let along_m = switch_take::way_m(grid, &way[..=take.along.min(way.len() - 1)]);
    let leave = |take: &mut Take, why: &'static str, f: Option<&Forecast>| {
        let (n, others_per_s) = others(cx, core, entry, grid.position(stand_node));
        let f = f.copied().unwrap_or_else(|| forecast_out(cx, core, &way, take.along, others_per_s));
        cx.lines.push(Kind::ZoneTake, None, line(cx, at, core, &format!("walking out: {why}"), entry, way_m, take.plan.gait, n, &f));
        take.phase = Phase::Out { why };
        take.watch = Watch::from(cx.now, take.along, along_m);
    };
    // [stall] The way in or out walked by straight steps makes its pace's way, or the take gives it up: in, it walks out;
    // out, it hands the bot back to the motor at once (its own stuck and pocket handling, its way out of the zone).
    let mps = match take.phase {
        Phase::In | Phase::Out { .. } => STALL_MPS,
        Phase::Stand { .. } => 0.0,
    };
    if mps > 0.0
        && let Some(stall) = take.watch.stalled(cx.now, take.along, along_m, mps)
    {
        // The stall's trace: the feet, the floor of the way and where the next straight step went.
        cx.lines.push(
            Kind::ZoneTake,
            None,
            format!(
                "{PREFIX}zone take battery at {}: {stall}: feet {}, floor {} of {} ({along_m:.1} of {way_m:.1} m), heading for {}",
                nav_log::at(at),
                nav_log::at(me),
                take.along,
                way.len(),
                nav_log::at(ahead(grid, &way, take.along, out).1)
            ),
        );
        if out {
            let f = forecast_out(cx, core, &way, take.along, 0.0);
            let what = format!("{stall} on the way out: handed to the motor; {}", loss_text(cx, take.start, take.plan.forecast.cost));
            cx.lines.push(Kind::ZoneTake, None, line(cx, at, core, &what, entry, way_m, take.plan.gait, 0, &f));
            return Next::Step(Step::Failed("stalled on the way out of its zone"));
        }
        leave(take, stall, None);
    }
    let out = matches!(take.phase, Phase::Out { .. });
    // The take's USE, pressed by the drive on the tick the view ray met the box (kept: the drive's note lasts while asked).
    // [take.press_on_meet] The drive's presses go on while the ray meets, until this step stops asking: the judge waits from
    // the last of them (one of them may be the press that started the use, and a use runs a holster from its press).
    if take.pressed.is_none()
        && let Some(presses) = cx.bot.use_pressed
        && presses.were_at(at)
        && presses.last >= take.begun
    {
        take.pressed = Some(presses.last);
    }
    if !out {
        if has_it {
            leave(take, "carrying the battery", None);
        } else if lying.is_none() {
            leave(take, "the battery is gone", None);
        } else if let Some(pressed) = take.pressed
            && cx.me.seen_at >= pressed + hold_ms(cx)
        {
            // A world past the press and the hold, and no carry: the use started nothing (an ended use starts whole again at
            // a new press, 0x2D88B1; no second hold was forecast). Its trace: the press's time, the world's, the eye's reach now.
            cx.lines.push(
                Kind::ZoneTake,
                None,
                format!(
                    "{PREFIX}zone take battery at {}: the use started nothing: pressed at {pressed}, world at {}, hold {} ms, feet {} ({:.2} m across, eye {:.2} m from it)",
                    nav_log::at(at),
                    cx.me.seen_at,
                    hold_ms(cx),
                    nav_log::at(me),
                    me.distance_xz(at),
                    (cx.me.eye() - at).length()
                ),
            );
            leave(take, "the use started nothing (a world past the press and the hold shows no carry)", None);
        } else if take.pressed.is_none()
            && let Phase::Stand { since } = take.phase
            && cx.now > since + STALL_LEG_MS
        {
            leave(take, "stalled: no press at the stand over 2 s", None);
        } else if cx.now >= take.checked + CHECK_MS {
            take.checked = cx.now;
            // What is left, forecast again from here: the rule that let the take in, or the other, must still hold, and the
            // pools keep what a crossing walking inside gives up at (`Ctx::zone_give_up_left`).
            let (n, others_per_s) = others(cx, core, entry, grid.position(stand_node));
            let stand_s = match take.pressed {
                Some(pressed) => (pressed + hold_ms(cx)).saturating_sub(cx.now) as f32 / 1000.0,
                None => hold_s(cx),
            };
            let along = if matches!(take.phase, Phase::Stand { .. }) { way.len() - 1 } else { take.along };
            let f = forecast_rest(cx, core, &way, along, take.plan.gait, stand_s.max(0.0), true, others_per_s);
            let spend = cx.zone_spend();
            let verdict = judge(cx, &f, spend.left, spend.share);
            let leaves = cx.budget().reserve.leaves(f.cost, cx.zone_give_up_left());
            match verdict {
                Ok(rule) if leaves => {
                    if rule != take.plan.rule {
                        let what = format!("goes on by rule {}", if rule == Rule::Off { "(a)" } else { "(b)" });
                        cx.lines.push(Kind::ZoneTake, None, line(cx, at, core, &what, entry, way_m, take.plan.gait, n, &f));
                        take.plan.rule = rule;
                    }
                }
                Ok(_) => leave(take, "the pools would fall under the give-up reserve", Some(&f)),
                Err(_) => leave(take, "no rule lets the rest of it", Some(&f)),
            }
        }
    }
    match take.phase {
        Phase::Out { why } => {
            // Out at the dry entry (or any dry floor on the way): home with the battery, else the play ends.
            let here = grid.locate(me, 1.5);
            let dry = here.is_some_and(|node| cx.tactics.hazards.hazard_free(node));
            if take.along == 0 || (dry && take.along < way.len() / 2) {
                let f = forecast_out(cx, core, &way, 0, 0.0);
                let what = format!("out ({why}); {}", loss_text(cx, take.start, take.plan.forecast.cost));
                cx.lines.push(Kind::ZoneTake, None, line(cx, at, core, &what, entry, way_m, take.plan.gait, 0, &f));
                return if has_it { Next::Bring } else { Next::Step(Step::Failed(why)) };
            }
            let (_, to) = ahead(grid, &way, take.along, true);
            let pace = if cx.me.carried.sprints() { Pace::Run } else { Pace::Walk };
            Next::Step(Step::Continue(Intent::to(to, pace).within(0.3).straight().zone_ok()))
        }
        Phase::In => {
            if cx.in_use_reach(at) || take.along + 1 >= way.len() {
                take.phase = Phase::Stand { since: cx.now };
                return step(take, target, cx);
            }
            let to_stand = (grid.position(stand_node) - me).length();
            let (_, to) = ahead(grid, &way, take.along, false);
            if to_stand <= LAST_M {
                let intent = Intent::to(to, Pace::Walk).within(0.3).straight().zone_ok().looking(Look::Use(at));
                let intent = if take.pressed.is_none() { intent.pressing_use_on_meet(at) } else { intent.hold_fire() };
                return Next::Step(Step::Continue(intent));
            }
            let pace = match take.plan.gait {
                Gait::Sprint => Pace::Run,
                Gait::Run => Pace::Walk,
            };
            Next::Step(Step::Continue(Intent::to(to, pace).within(0.3).straight().zone_ok()))
        }
        Phase::Stand { .. } => {
            // Pressed: still, the view on it, no fire (a use goes on with no key or look, 0x300830; a firing weapon only
            // delays the holster). Not yet: the press on the tick the view ray meets the box, from within the use's reach.
            let intent = match take.pressed {
                Some(_) => Intent::stay().looking(Look::Use(at)).zone_ok().hold_fire(),
                None if cx.in_use_reach(at) => Intent::stay().looking(Look::Use(at)).zone_ok().pressing_use_on_meet(at),
                None => Intent::to(grid.position(stand_node), Pace::Walk)
                    .within(0.0)
                    .straight()
                    .zone_ok()
                    .looking(Look::Use(at))
                    .pressing_use_on_meet(at),
            };
            Next::Step(Step::Continue(intent))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Collect's `reach_m` (its default): the fetch's reach of a take's entry.
    const REACH_M: f32 = 1.5;

    /// The take's hold is the bot's own holster on the 50 ms tick: with its kit not known, the longest of the game data's
    /// weapons (printed: the PR's table); with skill 104's +15 % its gun's `hide_time / 1.15`, sooner.
    #[test]
    fn the_hold_is_the_bots_holster_on_the_tick() {
        let longest = crate::v026g::bots::guns::guns().iter().max_by_key(|g| g.hide_ms).expect("weapons");
        let unknown = hold_of(HandTimes::default());
        eprintln!("hold {unknown} ms: {} hide_time {} ms", longest.item, longest.hide_ms);
        assert_eq!(unknown % 50, 0);
        assert!(unknown >= longest.hide_ms && unknown < longest.hide_ms + 50);
        let factors = crate::v026g::bots::guns::Factors { swap_speed: 0.15, ..Default::default() };
        let swift = crate::v026g::bots::guns::gun_with(longest.item, &[], factors).expect("the gun");
        let hold = hold_of(HandTimes { holster_ms: swift.hide_ms, ..HandTimes::default() });
        assert_eq!(hold % 50, 0);
        assert!(hold >= swift.hide_ms && hold < swift.hide_ms + 50 && hold <= unknown, "{hold} {unknown}");
    }

    /// [stall] A walk making its pace goes on; under half its pace's way over 1 s, or one floor over 2 s, is a stall.
    #[test]
    fn a_walk_short_of_half_its_pace_or_on_one_floor_stalls() {
        // 3.5 m/s: 1.75 m a second is half.
        let mut w = Watch::from(0, 0, 0.0);
        for (k, t) in (50..=3_000).step_by(50).enumerate() {
            assert_eq!(w.stalled(t, k + 1, t as f32 / 1000.0 * 3.0, 3.5), None, "{t}");
        }
        // Nothing the first half second (the start), then under half the pace over the next second.
        let mut w = Watch::from(0, 0, 0.0);
        let mut why = None;
        for (k, t) in (50..=1_500).step_by(50).enumerate() {
            assert!(t >= 1_500 || why.is_none());
            why = why.or(w.stalled(t, k + 1, t as f32 / 1000.0 * 1.0, 3.5));
        }
        assert_eq!(why, Some("stalled: under half its pace's way over 1 s"));
        // Making way but held on one floor (a long leg the tracking does not leave): stalled 2 s after the start.
        let mut w = Watch::from(0, 4, 0.0);
        let mut why = None;
        for t in (50..=2_600).step_by(50) {
            why = why.or(w.stalled(t, 4, t as f32 / 1000.0 * 3.0, 3.5));
        }
        assert_eq!(why, Some("stalled: on one floor of the way over 2 s"));
    }
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::tactics::Tactics;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// Chemical Plant's batteries under the fruit cloud (level_02, batteries): each one's verdict from both spawns, at the
    /// cloud's energy 0, 500 and 1200, the team even or behind, with its event line.
    #[test]
    #[ignore = "needs the private map files"]
    fn chemical_plant_fruit_batteries_verdicts() {
        let dir = crate::v026g::bots::tests::real_maps::dir().expect("set SRP_MAPDATA_DIR");
        let defaults = crate::v026g::bots::tuning::Tuning::default();
        let map = mapdata::MapData::read(&std::path::Path::new(&dir).join("level_02_day_2.mapdata")).unwrap();
        let world = std::sync::Arc::new(mapdata::World::build(map, mapdata::CELL, defaults.grid_body()));
        let (mut in_cloud, mut taken) = (0, 0);
        for team in [0u8, 1] {
            let spawn = world.map.spawns.iter().find(|p| p.team == i32::from(team)).unwrap().position;
            for energy in [0.0, 500.0, 1200.0] {
                for behind in [false, true] {
                    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
                    s.tuning = defaults.clone();
                    s.tactics = Tactics::new(world.clone(), crate::v026g::bots::hazards::Marking::of(&defaults.hazard));
                    let mut anomalies = crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0);
                    anomalies.advance(1_000);
                    for core in 0..world.map.anomalies.len() {
                        anomalies.set_energy(core, energy);
                    }
                    s.tactics.hazards.attach(anomalies);
                    s.side = Some(i32::from(team));
                    s.view.standing.set_points(if behind { [u32::from(team == 1), u32::from(team == 0)] } else { [0, 0] });
                    s.bot(0, team, spawn);
                    let cx = s.cx(0);
                    for (i, spawner) in world.map.battery_spawners.iter().enumerate() {
                        if !in_core(&cx, spawner.item) {
                            continue;
                        }
                        in_cloud += 1;
                        let verdict = decide(&cx, spawner.item, false);
                        taken += usize::from(verdict.is_ok());
                        eprintln!(
                            "team {team} energy {energy} behind {behind} spawner {i}: {:?}",
                            verdict.as_ref().map(|p| (p.rule, p.gait, p.way.len(), p.forecast.switch_on, p.forecast.cost.most()))
                        );
                        for (_, _, text, _) in cx.lines.take() {
                            eprintln!("    {text}");
                        }
                    }
                }
            }
        }
        eprintln!("fruit batteries asked {in_cloud}, taken {taken}");
        assert!(in_cloud > 0, "batteries under the fruit cloud");
    }

    /// [OB2 pit entry] A take begins from its entry's floor or a floor joined to it by walks within the fetch's reach (1.5 m), not from
    /// a floor beside it across a wall (no Walk link): the 40 x 40 m field walled along x = 20 (`body::tests::walled`), the entry
    /// just east of the wall.
    #[test]
    fn a_take_begins_from_the_entry_floor_not_across_a_wall() {
        let grid = crate::v026g::bots::body::tests::walled();
        // The floors of the row at z 10.1 (the wall's clearance keeps them off it): the nearest east of it is the entry, the
        // nearest west of it the floor across.
        let row: Vec<NodeId> = grid.floors_in([0.0, 10.0, 40.0, 10.2]).collect();
        let x = |n: NodeId| grid.position(n).x;
        let entry = row.iter().copied().filter(|&n| x(n) > 20.0).min_by(|&a, &b| x(a).total_cmp(&x(b))).expect("the entry's floor");
        let across = row.iter().copied().filter(|&n| x(n) < 20.0).max_by(|&a, &b| x(a).total_cmp(&x(b))).expect("a floor across");
        let at = |x: f32| grid.locate(Vec3::new(x, 0.0, grid.position(entry).z), 0.2).expect("a floor");
        // Across the wall, under 1.5 m off: no Walk link to the entry, not begun (old rule: within 1.5 m across, begun).
        assert!(grid.position(across).distance_xz(grid.position(entry)) < 1.5, "{:?} {:?}", grid.position(across), grid.position(entry));
        assert!(!grid.links(across).any(|(b, _)| b == entry), "no link across the wall");
        assert!(fetch_begins(&grid, grid.position(across), &[entry], REACH_M).is_err(), "across the wall");
        // On the entry, and on the next floor east of it (a plain Walk both ways): begun.
        assert!(fetch_begins(&grid, grid.position(entry), &[entry], REACH_M).is_ok(), "on the entry");
        let next = at(x(entry) + grid.cell_size());
        assert!(walked_both_ways(&grid, next, entry));
        assert!(fetch_begins(&grid, grid.position(next), &[entry], REACH_M).is_ok(), "a floor walked to it");
        // Farther on the same side: begun within the fetch's reach, not past it (where the fetch does not ask).
        assert!(fetch_begins(&grid, grid.position(at(x(entry) + 5.0 * grid.cell_size())), &[entry], REACH_M).is_ok(), "five floors off");
        assert!(fetch_begins(&grid, grid.position(at(x(entry) + 7.0 * grid.cell_size())), &[entry], REACH_M).is_err(), "seven floors off: past the reach");
    }

    /// [OB2 pit entry] The take's first step heads for the way's floor [`AHEAD_M`] along it, not for the entry: at a way that
    /// turns round a wall's end (the walled field, `body::tests::walled`: the wall along x = 20 ends at z = 30; the way from the
    /// entry east of the end goes west round it, then south), a body beside the entry on the wall's east side has a walked line
    /// to the entry but not to the first step (through the wall): not begun, and the line that broke is the first step's.
    #[test]
    fn a_take_does_not_begin_where_its_first_step_goes_through_a_wall() {
        let grid = crate::v026g::bots::body::tests::walled();
        let floor = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.2).unwrap_or_else(|| panic!("a floor at ({x}, {z})"));
        let (east, west) = (20.625, 19.375);
        let mut way = vec![floor(east, 30.625)];
        let mut x = east - 0.25;
        while x > west - 0.01 {
            way.push(floor(x, 30.625));
            x -= 0.25;
        }
        let mut z = 30.375;
        while z > 26.0 {
            way.push(floor(west, z));
            z -= 0.25;
        }
        let feet = grid.position(floor(east, 29.375));
        let entry = way[0];
        assert!(walked_line(&grid, floor(east, 29.375), entry).is_ok(), "the line to the entry is walked");
        let got = fetch_begins(&grid, feet, &way, REACH_M);
        assert!(matches!(got, Err(NotBegun::LineBroken { to: LineTo::FirstStep(_), .. })), "{got:?}");
        // On the entry: begun (the take starts on its way).
        assert_eq!(fetch_begins(&grid, grid.position(entry), &way, REACH_M), Ok(Begun::OnEntry));
    }

    /// [OB2] The tactics of the real map `project` as a match has them: the bench's grid (its cache, `SRP_BENCH_GRID_CACHE`),
    /// the default tuning's marking, the map's anomaly cores attached at `energy`.
    fn real_tactics(dir: &std::path::Path, project: &str, energy: f32) -> Tactics {
        let t = crate::v026g::bots::tuning::Tuning::default();
        let bytes = std::fs::read(dir.join(mapdata::format::file_name(project))).unwrap();
        let map_file = {
            let mut digest = mapdata::digest::Digest::new();
            digest.bytes(&bytes);
            digest.finish()
        };
        let map = mapdata::MapData::from_bytes(&bytes).unwrap();
        let extras = mapdata::GridExtras {
            wall_clearance: t.needs_wall_clearance(),
            open_sides: t.needs_open_sides(),
            pull_hold: None,
            pull_walk: true,
            walker_shapes: true,
        };
        let world = Arc::new(crate::v026g::bots::tests::grid_cache::world(map, map_file, mapdata::CELL, t.grid_body(), extras));
        let mut tactics = Tactics::new(world.clone(), crate::v026g::bots::hazards::Marking::of(&t.hazard));
        let mut anomalies = crate::v026g::bots::anomalies::Anomalies::new(&world.map, 0);
        anomalies.advance(1_000);
        for core in 0..world.map.anomalies.len() {
            anomalies.set_energy(core, energy);
        }
        tactics.hazards.attach(anomalies);
        tactics
    }

    /// [OB2 pit entry] The floors within the old begin rule's reach of `entry` (1.5 m across, 1.5 m up or down) and, of them,
    /// the ones joined to it by walks within that reach ([`walked_both_ways`]); the others are cut off (a rail, a ledge, a wall).
    fn old_disc(grid: &mapdata::WalkGrid, entry: NodeId) -> (Vec<NodeId>, std::collections::HashSet<NodeId>) {
        let e = grid.position(entry);
        let old = |f: NodeId| {
            let p = grid.position(f);
            p.distance_xz(e) <= REACH_M && (p.y - e.y).abs() < 1.5
        };
        let disc: Vec<NodeId> = grid.floors_in([e.x - REACH_M, e.z - REACH_M, e.x + REACH_M, e.z + REACH_M]).filter(|&f| old(f)).collect();
        let mut walked = std::collections::HashSet::from([entry]);
        let mut open = vec![entry];
        while let Some(a) = open.pop() {
            for (b, _) in grid.links(a) {
                if old(b) && !walked.contains(&b) && walked_both_ways(grid, a, b) {
                    walked.insert(b);
                    open.push(b);
                }
            }
        }
        (disc, walked)
    }

    /// [OB2 pit entry] level_02's batteries in the fruit cloud's zones that switch (the only offered map with them), each side:
    /// where the planned way's entry ([`decide`]) has a floor within the old rule's reach cut off from it (a rail between), a
    /// body on the nearest such floor is not begun and fetches on by a route to the entry (not the take's straight walk); on
    /// the entry's floor it begins at once. (School's pit stair beside the corridor, (0.45, 16.3, 140.7) by (1.6, 16.7, 140.0),
    /// is such an entry under #3250's way rule; on this base the entries by (4.0, 16.5, 105.7) are.) Prints each case.
    /// `SRP_MAPDATA_DIR=<maps> SRP_GAME_DATA=<db> SRP_BENCH_GRID_CACHE=<cache> SRP_BENCH_GRID_MEMO=use cargo test -p match-server
    /// --release rail_side -- --ignored --nocapture` (the grids of the bench's cache).
    #[test]
    #[ignore = "needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
    fn a_rail_side_body_routes_to_the_entry_before_the_take_begins() {
        use crate::v026g::bots::plays::collect::{State, step as collect_step};
        use crate::v026g::bots::plays::{Go, PlayKind};
        use crate::v026g::bots::rng::Rng;
        use crate::v026g::bots::view::BatteryState;
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        let (mut asked, mut checked) = (0, 0);
        for team in [0u8, 1] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
            s.tuning = crate::v026g::bots::tuning::Tuning::default();
            // The view's battery is where the bot knows it to be (no team knowledge kept here).
            s.tuning.cheats.batteries = true;
            s.tactics = real_tactics(&dir, "level_02/day_2", 0.0);
            s.side = Some(i32::from(team));
            let spawn = s.tactics.world.map.spawns.iter().find(|p| p.team == i32::from(team)).unwrap().position;
            let spawners: Vec<Vec3> = s.tactics.world.map.battery_spawners.iter().map(|b| b.item).collect();
            for &battery in &spawners {
                // The battery alone in the view (the field's own are not this map's): `TargetRef::Battery(0)`.
                s.view.batteries.clear();
                s.battery(BatteryState::Free(battery));
                s.bot(0, team, spawn);
                if !in_core(&s.cx(0), battery) {
                    continue;
                }
                asked += 1;
                let target = TargetRef::Battery(0);
                s.current = Some((PlayKind::Collect, target, s.view.clock));
                let plan = match decide(&s.cx(0), battery, true) {
                    Ok(plan) => plan,
                    Err(why) => {
                        eprintln!("team {team} battery {battery:?}: refused: {why}");
                        continue;
                    }
                };
                let grid = &s.tactics.world.grid;
                let entry_node = plan.way[0];
                let entry = grid.position(entry_node);
                let (disc, walked) = old_disc(grid, entry_node);
                let Some(cut) = disc.iter().copied().filter(|f| !walked.contains(f)).min_by(|&a, &b| {
                    grid.position(a).distance_xz(entry).total_cmp(&grid.position(b).distance_xz(entry))
                }) else {
                    eprintln!("team {team} battery {battery:?}: entry {entry:?}: no floor cut off within reach");
                    continue;
                };
                checked += 1;
                let feet = grid.position(cut);
                eprintln!("team {team} battery {battery:?}: entry {entry:?}, cut-off floor {feet:?} {:.2} m across", feet.distance_xz(entry));
                assert!(fetch_begins(grid, feet, &[entry_node], REACH_M).is_err(), "team {team}: the cut-off floor is not joined to the entry");
                // From the cut-off floor: still fetching, by a route to the entry (not the take's straight walk).
                s.bot(0, team, feet);
                let mut rng = Rng::new(1);
                let mut state = State::fetch();
                {
                    let cx = s.cx(0);
                    let got = collect_step(&mut state, target, &cx, &mut rng);
                    let lines: Vec<String> = cx.lines.take().into_iter().map(|(_, _, t, _)| t).collect();
                    for text in &lines {
                        eprintln!("    {text}");
                    }
                    assert!(matches!(state, State::Fetch { .. }), "team {team}: {state:?}");
                    let Step::Continue(intent) = got else { panic!("team {team}: {got:?}") };
                    assert!(!intent.straight && intent.exact_arrive_m == Some(ENTRY_ARRIVE_M), "team {team}: walked on to the entry: {intent:?}");
                    assert!(matches!(intent.go, Go::To { at, .. } if at.distance_xz(entry) < 0.01), "team {team}: {intent:?}");
                    assert!(lines.iter().any(|t| t.contains("not begun")), "team {team}: {lines:?}");
                    assert!(cx.can_go(entry), "team {team}: a route to the entry");
                }
                // On the entry's floor: begun at once.
                s.bot(0, team, entry);
                let mut state = State::fetch();
                let cx = s.cx(0);
                let got = collect_step(&mut state, target, &cx, &mut rng);
                for (_, _, text, _) in cx.lines.take() {
                    eprintln!("    {text}");
                }
                assert!(matches!(state, State::ZoneTake(_)), "team {team}: {state:?} {got:?}");
            }
        }
        eprintln!("batteries x sides in a switching core's zones {asked}, with a cut-off floor by the entry {checked}");
        assert!(checked > 0, "an entry with a floor cut off within reach");
    }

    /// [OB2 pit entry] The census on the 16 offered maps (each level's day_2 and day_4): every battery spawner whose stand lies
    /// in an energy core's zones that switch, both sides, the way in's entry ([`switch_take::way_in`]); round it the floors the
    /// old begin rule took a take from (within the fetch's 1.5 m across and 1.5 m up or down), of them the ones the new rule
    /// begins from ([`begins_from`]), the ones it routes on from that walk to the entry inside that disc (walked both ways), and
    /// the cut-off ones: no such walk to the entry inside the disc (a rail, a ledge, a wall between). An entry with a cut-off
    /// floor is one reached only across a rail from there. Same command as
    /// [`a_rail_side_body_routes_to_the_entry_before_the_take_begins`] with `entries_across_a_rail`.
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR, SRP_GAME_DATA and the bench's grid cache"]
    fn entries_across_a_rail_on_the_offered_maps() {
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        let (mut all_entries, mut all_cut) = (0, 0);
        for level in 1..=8 {
            for day in [2, 4] {
                let project = format!("level_{level:02}/day_{day}");
                let tactics = real_tactics(&dir, &project, 0.0);
                let grid = &tactics.world.grid;
                let mut entries = std::collections::BTreeSet::new();
                for spawner in &tactics.world.map.battery_spawners {
                    let Some(stand) = tactics.stand_to_take(spawner.item).and_then(|s| grid.locate(s, 3.0)) else {
                        continue;
                    };
                    let Some(core) = switch_take::core_of(&tactics, stand) else {
                        continue;
                    };
                    for side in [0, 1] {
                        if let Some(way) = switch_take::way_in(&tactics, core, side, stand, switch_take::WAY_WITHIN_M) {
                            entries.insert(way[0]);
                        }
                    }
                }
                let (mut cut_entries, mut old_n, mut new_n, mut routed_n, mut cut_n) = (0, 0, 0, 0, 0);
                let (mut lip_n, mut moved_max) = (0, 0.0f32);
                for &entry in &entries {
                    let e = grid.position(entry);
                    // [OB2 pit entry] An entry on or near a lip: a plain walk's goal there is moved inward (`path::off_lip`).
                    if let Some(m) = crate::v026g::bots::path::off_lip(grid, e) {
                        lip_n += 1;
                        moved_max = moved_max.max(m.distance_xz(e));
                        println!("  {project} entry {} on or near a lip: a plain walk's goal moved {:.2} m to {}", nav_log::at(e), m.distance_xz(e), nav_log::at(m));
                    }
                    let (disc, walked) = old_disc(grid, entry);
                    let cut: Vec<NodeId> = disc.iter().copied().filter(|f| !walked.contains(f)).collect();
                    let begins = disc.iter().filter(|&&f| fetch_begins(grid, grid.position(f), &[entry], REACH_M).is_ok()).count();
                    old_n += disc.len();
                    new_n += begins;
                    routed_n += disc.iter().filter(|&&f| walked.contains(&f) && fetch_begins(grid, grid.position(f), &[entry], REACH_M).is_err()).count();
                    cut_n += cut.len();
                    if !cut.is_empty() {
                        cut_entries += 1;
                        let nearest = cut.iter().map(|&f| grid.position(f).distance_xz(e)).fold(f32::INFINITY, f32::min);
                        let cut_begun = cut.iter().filter(|&&f| fetch_begins(grid, grid.position(f), &[entry], REACH_M).is_ok()).count();
                        println!(
                            "  {project} entry {}: {} floors in the old rule's disc, {} cut off (nearest {nearest:.2} m across), of them begun by the new rule {cut_begun}",
                            nav_log::at(e),
                            disc.len(),
                            cut.len()
                        );
                    }
                }
                println!(
                    "MAP {project}: entries {}, reached across a rail (a cut-off floor in the old disc) {cut_entries}; floors in the old disc {old_n}: begun now {new_n}, routed on {routed_n}, cut off {cut_n}; on or near a lip {lip_n} (goal moved up to {moved_max:.2} m)",
                    entries.len()
                );
                all_entries += entries.len();
                all_cut += cut_entries;
            }
        }
        println!("ALL MAPS: entries {all_entries}, reached across a rail {all_cut}");
    }
}
