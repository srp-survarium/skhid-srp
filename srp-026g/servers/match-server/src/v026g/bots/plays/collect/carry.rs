//! The carry home: the forecast of it asked before a battery is taken (`carry_forecast`), the wait of a carrier whose way
//! home is shut (`Strand`), the stand at our container and how a carry ended. The ways it walks are `ways.rs`.

use mapdata::{UsePose, UseStand};

use std::sync::Arc;

use mapdata::NodeId;

use super::super::memo::{Memo, RoutedRule};
use super::super::{Ctx, Intent, Look, Step, TargetRef, Vec3};
use super::crossing::{CROSS_TAKE_S, zone_spend_rows};
use super::stand::clear_line;
use super::take::ZONE_HURTS_TOO_MUCH;
use crate::v026g::bots::carrier_home::Key;
use crate::v026g::bots::crossing::{CROSS_STEP_M, START_HEALTH};
use crate::v026g::bots::hazards::{Hazard, HurtTest};
use crate::v026g::bots::pools::BODY_MAX;
use crate::v026g::bots::tactics::{CROSS_MPS, HomeCarry, Tactics};
use crate::v026g::bots::tuning::{Tuning, ZoneErrand};
use crate::v026g::bots::view;
use crate::v026g::bots::zone_cost::{Budget, Cost, WalkPrice, ZoneArmour};

/// [`forecast_of_carry`] of a battery.
pub(super) fn carry_forecast(
    cx: &Ctx,
    stand: Vec3,
    search: bool,
    walk_in: &mut WalkIn,
) -> Option<(crate::v026g::bots::carrier_home::Forecast, bool)> {
    forecast_of_carry(cx, stand, CROSS_TAKE_S, search, walk_in)
}

impl Ctx<'_> {
    /// Whether this bot, having taken the mode's artefact at `stand` in zones that are on all match, bears the way home with it: priced as a
    /// battery's carry is ([`forecast_of_carry`]), with no stay at the stand, for the take is one press. True where nothing is brought
    /// home; not yet while the way is still to come from the queue. `walk_in`: as [`WalkIn`] has it, for the bot on its way there.
    pub(in super::super) fn bears_carry_home(&self, stand: Vec3, walk_in: &mut WalkIn) -> bool {
        self.home_of(self.me.side).is_none()
            || forecast_of_carry(self, stand, 0.0, true, walk_in).is_some_and(|(forecast, _)| !forecast.refused())
    }
}

/// The zones that never switch off, as they hurt one body: under its armour, by the client's hit rule. Those that switch shut the way's
/// floors by the schedule instead (the forecast says they are off as the carrier gets there).
struct FixedZones<'a> {
    tactics: &'a Tactics,
    armour: Option<&'a ZoneArmour>,
    hurt: HurtTest,
}

impl FixedZones<'_> {
    /// `seconds` on the floor `node`: each zone at its hit there, as the motor's crossing price (`line_hurt`).
    fn step(&self, walk: &mut WalkPrice, node: NodeId, seconds: f32) {
        let share = |zone: &Hazard| match (zone.switches(), self.hurt.by_intensity) {
            (true, _) => 0.0,
            (false, true) => zone.intensity_at(self.tactics.world.grid.position(node)),
            (false, false) => 1.0,
        };
        self.tactics.hazards.walk_step(walk, node, self.armour, seconds, share);
    }

    /// The whole of `way` at the crossing's walk ([`CROSS_MPS`], in [`CROSS_STEP_M`] steps): one that leaves those zones and enters them again
    /// (a dry gap between two of their floors) pays both.
    fn along(&self, way: &[Vec3]) -> Cost {
        let mut walk = WalkPrice::default();
        for leg in way.windows(2) {
            let (a, b) = (leg[0], leg[1]);
            let steps = ((b - a).length() / CROSS_STEP_M).ceil().max(1.0) as usize;
            let seconds = (b - a).length() / steps as f32 / CROSS_MPS;
            for i in 0..steps {
                let p = a + (b - a) * ((i as f32 + 0.5) / steps as f32);
                if let Some(node) = self.tactics.world.grid.locate(p, 1.5) {
                    self.step(&mut walk, node, seconds);
                }
            }
        }
        walk.total()
    }
}

/// What a carry home costs one body in the zones on all match, in the pools that kill.
struct ZoneCarry {
    at_stand: Cost,
    /// The way home at everyone's walk ...
    along: Cost,
    /// ... of which its carrier has this share ([`Ctx::carrier_pace`]).
    pace: f32,
}

impl ZoneCarry {
    /// From `key`'s stand, after `stay_s` on it, along `way`, the static way of `key`.
    fn of(memo: &Memo, zones: &FixedZones, key: Key, way: &[Vec3], stay_s: f32, pace: f32) -> Self {
        let mut at_stand = WalkPrice::default();
        zones.step(&mut at_stand, key.stand, stay_s);
        let along = memo.price_home(zones.tactics, key, zones.armour, zones.hurt, || zones.along(way));
        Self { at_stand: at_stand.total(), along, pace }
    }

    /// The stay and the way home.
    fn take_out(&self) -> Cost {
        self.at_stand + self.along * (1.0 / self.pace)
    }

    /// Why a body with `budget` does not begin the walk in to it, as the log writes it; none: it does. The walk in goes over the same floors at
    /// `in_mps` (the zone take's sprint, as a crossing's leg in). Each pool the whole takes from must be at [`START_HEALTH`] or more (the
    /// crossings' start gate) and keep `give_up`.
    fn not_begun(&self, budget: &Budget, in_mps: f32, give_up: f32) -> Option<String> {
        let cost = self.along * (CROSS_MPS / in_mps) + self.take_out();
        budget
            .reserve
            .start_refusal(cost, START_HEALTH)
            .map(|gate| format!("its carrier's walk in and out of the zones on all match round its stand: {gate}"))
            .or_else(|| {
                (!budget.reserve.leaves(cost, give_up)).then(|| {
                    format!(
                        "its carrier's walk in and out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                        budget.reserve.taken(cost)
                    )
                })
            })
    }
}

/// A man in full health in `armour`, by the bots' own rules (`tuning`), whom the artefact leaves `pace` of his walk ([`Ctx::carrier_pace`]).
pub(in super::super::super) struct HealthyMan<'a> {
    pub(in super::super::super) armour: &'a Arc<ZoneArmour>,
    pub(in super::super::super) tuning: &'a Tuning,
    pub(in super::super::super) pace: f32,
}

impl HealthyMan<'_> {
    /// Whether he fetches the artefact from `stand` in zones that are on all match and comes `home` with it: what a bot asks before it goes in
    /// ([`Ctx::walk_through`], [`Ctx::bears_carry_home`]).
    pub(in super::super::super) fn fetches(&self, memo: &Memo, tactics: &Tactics, stand: Vec3, home: Vec3, side: Option<i32>) -> bool {
        let budget = Budget::of_bot(BODY_MAX, None, self.armour);
        let (rules, rows) = (RoutedRule::of(&self.tuning.hazard, tactics.world.grid.body().radius), zone_spend_rows(self.tuning));
        let through = memo.crossing_ask(tactics, stand, side, 0.0, Some(self.armour), rules).answer();
        let Some(key) = tactics.carrier_key(stand, home, side) else { return false };
        through.is_some_and(|crossing| crossing.bears_stay(&budget, 0.0, rows.spend(ZoneErrand::Take { outside: 0 })))
            && tactics.carrier_static_way(stand, home, side, true).flatten().is_some_and(|way| {
                let zones = FixedZones { tactics, armour: Some(self.armour), hurt: rules.hurt };
                let carry = ZoneCarry::of(memo, &zones, key, &way, 0.0, self.pace);
                !tactics.pit_stand(key.stand, side) || carry.not_begun(&budget, self.tuning.take.zone_take.in_mps, rows.give_up_left).is_none()
            })
    }
}

/// [bot traps] The forecast of a carry from `stand` home (`Tactics::carrier_forecast`), the battery taken at the soonest the bot
/// gets there (`hazards::arrival`), at the body's forward walk (a carrier walks, `Kinematics::walk`), its waits within the
/// carrier's gate wait (`home_gate_max_ms`; none, no wait); the way searched when `search`. None with no home of ours, or
/// no way searched and `search` false, or [carrier ahead] the search left to the queue ([`way_home_due`]).
///
/// [pit carry] From a stand inside zones that never switch off (its way walks out of them, `Tactics::carrier_pit`), the carry
/// is priced for this bot as a crossing is, under its armour by the client's hit rule
/// ([`crate::v026g::bots::zone_cost::WalkPrice`], the zones' hits from the game data), the zones that never switch off only:
/// `stay_s` at the stand (a battery's take: [`CROSS_TAKE_S`]) and every floor of those zones along the whole way the forecast went over
/// ([`ZoneCarry`]), wherever the way crosses them. At the fetch
/// (`search`) before the walk in, the walk in is priced too and the walk is begun only by [`ZoneCarry::not_begun`]. Once begun (the feet on this stand's own pit; or `walk_in`: this play's fetch stood on that pit with its price
/// passed, kept in `State::Fetch`), the fetch (asked every think on the walk in) prices only what is left: its line from its feet to the
/// stand, the take and the walk out, with no start gate, so a bot that began the walk in is not turned back by what the walk
/// in has cost it, on the pit's floors or on a dry gap between them. At the take, the take and the walk out. Each must leave
/// [`Ctx::zone_give_up_left`] in every pool it takes from. Also whether only the rest was priced (for the forecast's line). A carry it does not bear is refused at the stand for this bot
/// alone (`RefuseWhy::Pools`, [`Forecast::personal`](crate::v026g::bots::carrier_home::Forecast::personal)), with the zone line
/// saying why.
fn forecast_of_carry(
    cx: &Ctx,
    stand: Vec3,
    stay_s: f32,
    search: bool,
    walk_in: &mut WalkIn,
) -> Option<(crate::v026g::bots::carrier_home::Forecast, bool)> {
    use crate::v026g::bots::carrier_home::Forecast;
    if search && way_home_due(cx, stand) {
        return None;
    }
    let home = cx.home_of(cx.me.side)?;
    let taken = crate::v026g::bots::hazards::arrival(cx.now, (stand - cx.me.feet).length());
    let max_hold_ms = cx.tuning.unstick.home_gate_max_ms.unwrap_or(0);
    let (forecast, way) = cx.tactics.carrier_forecast_way(
        &HomeCarry { stand, home, taken, side: cx.bot.map_side, speed: cx.carrier_mps(), max_hold_ms },
        search,
    )?;
    if forecast.refused() {
        return Some((forecast, false));
    }
    let tactics = cx.tactics;
    let pit = tactics
        .carrier_key(stand, home, cx.bot.map_side)
        .filter(|key| tactics.pit_stand(key.stand, key.side))
        .zip(way);
    let Some((key, way)) = pit else {
        return Some((forecast, false));
    };
    let zones = FixedZones { tactics, armour: cx.zone_armour(), hurt: cx.rules().hurt };
    let carry = ZoneCarry::of(cx.memo, &zones, key, &way, stay_s, cx.carrier_pace());
    let (take_out, in_mps) = (carry.take_out(), cx.tuning.take.zone_take.in_mps);
    let budget = cx.budget();
    let give_up = cx.zone_give_up_left();
    // The walk in under way: the feet on this stand's own pit, or this play's fetch stood on it (its price passed there). A dry
    // gap on the walk in after the pit, or another zone's floor, does not start it over; dry floor before the pit is not begun,
    // so the start gate is asked again on every think until the feet reach the pit.
    let on_pit = tactics.world.grid.locate(cx.me.feet, 1.5).is_some_and(|node| tactics.carrier_pit_has(key, node));
    let begun = *walk_in == Some(key.stand) || on_pit;
    let rest = search && begun;
    let refusal = if rest {
        let cost = zones.along(&[cx.me.feet, stand]) * (CROSS_MPS / in_mps) + take_out;
        (!budget.reserve.leaves(cost, give_up)).then(|| {
            format!(
                "its carrier's rest of the walk in and out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                budget.reserve.taken(cost)
            )
        })
    } else if search {
        carry.not_begun(&budget, in_mps, give_up)
    } else {
        (!budget.reserve.leaves(take_out, give_up)).then(|| {
            format!(
                "its carrier's take and walk out of the zones on all match round its stand costs {}, leaving under {give_up:.2}",
                budget.reserve.taken(take_out)
            )
        })
    };
    tactics.count_pit_carry(cx.me.place, key.stand, cx.now, !search, refusal.is_some());
    let Some(term) = refusal else {
        if search && on_pit {
            *walk_in = Some(key.stand);
        }
        return Some((forecast, rest));
    };
    let key = crate::v026g::bots::nav_log::key((
        "zone pit",
        (stand.x * 4.0) as i32,
        (stand.z * 4.0) as i32,
        cx.now / 10_000,
    ));
    cx.lines.push(
        crate::v026g::bots::nav_log::Kind::Zone,
        Some(key),
        crate::v026g::bots::nav_log::zone_line(stand, &term),
    );
    Some((
        Forecast::Refuse {
            at: Some(stand),
            reached: taken,
            opens: None,
            why: crate::v026g::bots::carrier_home::RefuseWhy::Pools,
        },
        rest,
    ))
}

/// [carrier ahead] Whether the way home from `stand` for this bot's carrier is still to come from the queue
/// ([`Memo::carrier_way_due`](super::super::memo::Memo::carrier_way_due)).
fn way_home_due(cx: &Ctx, stand: Vec3) -> bool {
    cx.home_of(cx.me.side).is_some_and(|home| cx.memo.carrier_way_due(cx.tactics, stand, home, cx.bot.map_side))
}

/// Whether a take of the battery at `at` from `stand` may begin before this bot's next think: it is within the use's reach across of
/// either, or comes there in the think's longest.
fn may_take_by_next_think(cx: &Ctx, at: Vec3, stand: Vec3) -> bool {
    let across = cx.me.feet.distance_xz(stand).min(cx.me.feet.distance_xz(at));
    let speed = cx.me.velocity[0].hypot(cx.me.velocity[1]).max(cx.tuning.kin.walk[0]);
    across <= cx.tactics.use_ray_m + speed * (cx.tuning.think.think_ms.1 as f32 / 1000.0)
}

/// What a bot about to take the battery at `at` from `stand` does in place of it, if anything: it leaves the battery when the
/// forecast from now refuses it, and [carrier ahead] stands at it while its way home is still to come from the queue. Not once the
/// drive `pressed` USE: the take reads that press.
pub(super) fn not_taken_yet(cx: &Ctx, at: Vec3, stand: Vec3, pressed: bool) -> Option<Step> {
    if !pressed && may_take_by_next_think(cx, at, stand) && way_home_due(cx, stand) {
        return Some(Step::Continue(Intent::stay().looking(Look::At(at))));
    }
    let (forecast, _) = carry_forecast(cx, stand, false, &mut None)?;
    forecast_line(cx, at, stand, &forecast, "take");
    // [pit carry] Refused by this bot's pools: its own failure, as a crossing it does not bear (the team's memory leaves it
    // out, `personal_failure`); else no way home for the side's carriers.
    let why = if forecast.personal() { ZONE_HURTS_TOO_MUCH } else { NO_WAY_HOME_FROM_IT };
    forecast.refused().then_some(Step::Failed(why))
}

/// [pit carry] A fetch's walk in to a pit stand (`State::Fetch`): the stand's floor whose pit this play's fetch stood on with its
/// price passed (the start gate passed before, [`carry_forecast`]). While it holds, the fetch prices only the rest of the way,
/// with no start gate.
pub(in super::super) type WalkIn = Option<mapdata::NodeId>;

/// [bot traps] The line of a forecast for the battery at `at` taken from `stand`, asked `when` (the fetch, the take): one a
/// battery, verdict and 10 s.
pub(super) fn forecast_line(cx: &Ctx, at: Vec3, stand: Vec3, forecast: &crate::v026g::bots::carrier_home::Forecast, when: &str) {
    use crate::v026g::bots::carrier_home::Forecast;
    let what = if forecast.refused() { format!("left at the {when}") } else { format!("taken at the {when}") };
    let kind = match forecast {
        Forecast::Open { detour: false, .. } => "open",
        Forecast::Open { detour: true, .. } => "round",
        Forecast::Hold { .. } => "hold",
        Forecast::Refuse { .. } => "refuse",
    };
    let key = crate::v026g::bots::nav_log::key(("carrier home", (at.x * 4.0) as i32, (at.z * 4.0) as i32, kind, when, cx.now / 10_000));
    let line = crate::v026g::bots::carrier_home::line(&what, at, stand, forecast, cx.now);
    // [S3] No `nav: ` on this line: the decision digest hashes it.
    cx.lines.push_as(crate::v026g::bots::nav_log::Kind::CarrierHome, Some(key), line, crate::v026g::bots::NoteKind::Decision);
}

/// [bot traps] A battery its carrier would have no way home from (`carrier_home.rs`): left as long as a goal no way leads to.
pub(super) const NO_WAY_HOME_FROM_IT: &str = "no way home from it for its carrier";

/// How long a carrier whose way home is shut waits after the time the schedule gave for its gate to open, ms, before it counts the gate missed: a search
/// at the gate's time still fails (the schedule's margin, the zone floors' pass time, a span that moved).
const GATE_GRACE_MS: u32 = 4_000;

/// Why a stranded carrier waits, and when its wait ends: the wait is the state's own (a time, never a flag beside it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Strand {
    /// No way home, and nothing says one comes: waits to `until`, then lets go of the battery.
    NoWay { until: u32 },
    /// Zones that switch shut the way, and the schedule opens them all at `opens`: waits for it.
    Gate { opens: u32 },
    /// A gate that stayed shut at its time (`GATE_GRACE_MS` on): the bound of a no-way from then, to `until`.
    Missed { until: u32 },
}

/// [bot traps] The forecast of the carry `cx`'s bot is on, from where it stands now, its waits at most `max_hold_ms`.
pub(super) fn forecast_from_here(cx: &Ctx, home: Vec3, max_hold_ms: u32) -> Option<crate::v026g::bots::carrier_home::Forecast> {
    let (stand, taken) = (cx.me.feet, cx.now);
    cx.tactics.carrier_forecast(&HomeCarry { stand, home, taken, side: cx.bot.map_side, speed: cx.carrier_mps(), max_hold_ms }, true)
}

/// Cached diagnostics from [`Strand::of_with_why`] so the `carrier home:` log line does not repeat `gate_walk` or `carrier_forecast`.
type StrandWhy = (Result<u32, crate::v026g::bots::tactics::NoGate>, Option<crate::v026g::bots::carrier_home::Forecast>);

impl Strand {
    /// The wait of a carrier at `now` standing at a way home every search fails: what it waits as next, or `None` to let go. A gate whose time and grace are
    /// past with the searches still failing is missed, and the bound of a no-way runs from then.
    pub(in super::super) fn next(self, now: u32, wait_ms: u32) -> Option<Self> {
        match self {
            Self::NoWay { until } | Self::Missed { until } if now >= until => None,
            Self::Gate { opens } if now >= opens.saturating_add(GATE_GRACE_MS) => Some(Self::Missed { until: now.saturating_add(wait_ms) }),
            wait => Some(wait),
        }
    }

    /// [`Self::of_with_why`]'s wait alone.
    pub(in super::super) fn of(cx: &Ctx, home: Vec3, wait_ms: u32) -> Self {
        Self::of_with_why(cx, home, wait_ms).0
    }

    /// The wait of a carrier that finds every search for the way home failed at `cx.now`: a gate when only zones that switch shut it and the schedule opens
    /// them within `home_gate_max_ms` ([`Tactics::gate_walk`], one search), else the bound. Returns the cached `(gate_walk, carrier_forecast)` results
    /// whenever `home_gate_max_ms` was enabled and no gate was found, avoiding duplicate whole-grid searches when formatting the log line.
    pub(super) fn of_with_why(cx: &Ctx, home: Vec3, wait_ms: u32) -> (Self, Option<StrandWhy>) {
        use crate::v026g::bots::carrier_home::Forecast;
        let Some(max) = cx.tuning.unstick.home_gate_max_ms else {
            return (Self::NoWay { until: cx.now.saturating_add(wait_ms) }, None);
        };
        // [bot traps] The carrier's own forecast from where it stands (its reach, the schedule as it gets to each floor):
        // a zone on its way that the schedule opens within the wait is its gate.
        // A carrier standing at the zone itself holds wherever the drive walks it off the zone's floors (the forecast's
        // dry floor before the shut one is the take's rule, not the carrier's).
        let own = forecast_from_here(cx, home, max);
        if let Some(Forecast::Hold { opens, .. } | Forecast::Refuse { opens: Some(opens), .. }) = own
            && opens.saturating_sub(cx.now) <= max
        {
            return (Self::Gate { opens }, None);
        }
        let walk = cx.tactics.gate_walk(cx.me.feet, home, cx.now, cx.bot.map_side);
        if let Ok(opens) = walk
            && opens > cx.now
            && opens.saturating_sub(cx.now) <= max
        {
            return (Self::Gate { opens }, None);
        }
        (Self::NoWay { until: cx.now.saturating_add(wait_ms) }, Some((walk, own)))
    }
}

/// Whether the searches for the way home fail, for the stranded state. With the gate wait on (`home_gate_max_ms`) a search must have failed within
/// [`super::goals::NO_WAY_FRESH_MS`]: a proof is kept [`crate::v026g::bots::search::NO_WAY_KEEP_MS`] after its last search whether or not a way was found since, and
/// a carrier whose gate has opened would count as stranded for that long and wait for the gate again at once. With it off, the proof as long as it is kept
/// (`Ctx::no_way_lately`), the rule of the bound alone.
pub(in super::super) fn no_way_home(cx: &Ctx, home: Vec3) -> bool {
    if cx.tuning.unstick.home_gate_max_ms.is_some() {
        cx.no_way_failing(home)
    } else {
        cx.no_way_lately(home)
    }
}

/// The nearest stand of our container a carrier at its last jump home walks to in a line: within the farthest a body lines up from
/// for a jump ([`crate::v026g::bots::motor::SPRINT_LINE_UP_FROM_M`]), outside the guard's contact of every own trap, and not one
/// its own search found no way to. For a carrier whose way home fails: the way goes to the floor nearest the container's point,
/// which may be a top beside it up a jump the body does not make (level_08's crate, 0.9 m up), while the container is put into from
/// the ground it stands on.
pub(super) fn stand_in_line(cx: &Ctx) -> Option<UseStand> {
    use crate::v026g::bots::{motor, traps};
    let container = cx.own_container()?.id;
    let discs: Vec<Vec3> = cx.team.trapping.traps.standing().map(|t| t.at).collect();
    let away = |stand: &UseStand| cx.me.feet.distance_xz(stand.feet);
    cx.use_stands(container)
        .iter()
        .filter(|stand| {
            stand.fits(UsePose::Standing)
                && away(stand) <= motor::SPRINT_LINE_UP_FROM_M
                && !traps::near_own_trap(&discs, stand.feet, traps::FALLBACK_REACH_M)
                && !cx.no_way_to_spot(stand.feet)
                && clear_line(cx, cx.me.feet, stand.feet, false)
        })
        .min_by(|a, b| {
            away(a)
                .total_cmp(&away(b))
                .then(a.feet.x.total_cmp(&b.feet.x))
                .then(a.feet.z.total_cmp(&b.feet.z))
        })
        .copied()
}

/// Alternate clear `use_stand` around our container when an own trap sits near `home` and blocks the direct home goal:
/// returns the nearest standing use-stand that stays outside [`crate::v026g::bots::traps::OWN_TRAP_CLEAR_M`] of every own
/// trap, is a valid goal (`fine_goal`, never an active anomaly), and has not failed search or been backed off (`NoWayMemory`).
pub(super) fn clear_home_stand(cx: &Ctx, home: Vec3) -> Option<UseStand> {
    use crate::v026g::bots::traps;
    let discs: Vec<Vec3> = cx.team.trapping.traps.standing().map(|t| t.at).collect();
    if !traps::near_own_trap(&discs, home, traps::OWN_TRAP_CLEAR_M + 0.5) {
        return None;
    }
    let container = cx.own_container()?.id;
    cx.use_stands(container)
        .iter()
        .filter(|stand| {
            stand.fits(UsePose::Standing)
                && !traps::near_own_trap(&discs, stand.feet, traps::OWN_TRAP_CLEAR_M)
                && !cx.no_way_lately(stand.feet)
                && !cx.no_way_failing(stand.feet)
                && !cx.no_way_backing_off(stand.feet)
                && cx.tactics.fine_goal(stand.feet, cx.now, cx.bot.map_side)
        })
        .min_by(|a, b| {
            cx.path_dist(a.feet)
                .total_cmp(&cx.path_dist(b.feet))
                .then(a.feet.x.total_cmp(&b.feet.x))
                .then(a.feet.z.total_cmp(&b.feet.z))
        })
        .copied()
}

/// The damage-zone fixes' tally of a carrier's wait (`n` more of `ev`, under its team).
#[cfg(test)]
pub(super) fn tally(cx: &Ctx, ev: crate::v026g::bots::hazards::damage_zone_fixes::Ev, n: u64) {
    use crate::v026g::bots::hazards::damage_zone_fixes::{asked_by, count_by};
    asked_by(cx.me.side.byte(), || count_by(ev, n));
}

/// Why a carry ended with the bot no longer carrying: `home` if the battery
/// is in a container; else the view believes another carries it (its uses
/// at the container put nothing in, `view::Carry`), or it lies dropped.
pub(super) fn carry_ended(cx: &Ctx, target: TargetRef, home: &'static str) -> &'static str {
    match target {
        TargetRef::Battery(b) => match cx.view.batteries.get(b) {
            Some(view::BatteryState::Carried(_)) => "someone else carries it",
            Some(view::BatteryState::Free(_)) => "dropped it",
            _ => home,
        },
        _ => home,
    }
}
