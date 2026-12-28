//! Crossings: the walk to a battery through zones that are on all match, where no other way leads (`Ctx::needs_crossing`):
//! in a straight line or by a route over the zones' floors, what it costs the bot's pools and whether it bears it. Which
//! zones a crossing goes through is the bots' `crossing.rs`.

use super::super::{Ctx, Pace, Tactics, Vec3, memo};
use super::super::super::side::Side;
use crate::v026g::bots::crossing::{CROSS_STEP_M, START_HEALTH};
use crate::v026g::bots::hazards::HurtTest;
use crate::v026g::bots::objective::GapFull;
use crate::v026g::bots::tactics::{CROSS_MAX_M, CROSS_MPS};
use crate::v026g::bots::tuning::{Spend, ZoneErrand, ZoneSpend, ZoneTake};
use crate::v026g::bots::view;
use crate::v026g::bots::zone_cost::{Budget, Cost, ZoneArmour};

/// A crossing's dry edge is looked for along this many ways ([`CROSS_MAX_M`]).
const CROSS_WAYS: usize = 16;
/// A take's walk in stops this short of a battery on the floor, metres:
/// it stops where the look down is [`TAKE_PITCH_RAD`], about 1.2 m off
/// (`take_flat_m`), and uses from there; a little less, to be safe. GUESS.
const CROSS_STOP_M: f32 = 1.0;
/// A take stands this long at the battery, s: the last metre, the aim, up
/// to two uses `use_every_s` apart. GUESS (the bench's takes, 2-4 s).
pub(super) const CROSS_TAKE_S: f32 = 4.0;

/// A walk in a line across zones on all match to a battery no way leads
/// to (`Ctx::needs_crossing`), from a dry floor a way does lead to; or a
/// carrier's walk back out. The zones' damage is the game data's
/// (`Hazards::hit_per_s`, a zone with none counts as lethal).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crossing {
    /// The dry floor it starts from (or, out, ends at).
    pub(super) edge: Vec3,
    /// Health lost on the walk one way, at [`CROSS_MPS`], in the pools that kill ([`Cost`]).
    pub(crate) leg: Cost,
    /// Health lost on the walk back out (the carrier's way home): the leg for a straight crossing; for a routed one the
    /// same search from the stand to the side's spawn, priced (`HazardTuning::price_way_out`), else the leg.
    pub(super) leg_out: Cost,
    /// Health lost each second standing where the walk in stops (short of
    /// a battery, [`CROSS_STOP_M`]).
    pub(super) at_per_s: Cost,
    /// Walked by the motor's route over the zones' floors, no straight line ([`routed_crossing_to`]): begun only with each
    /// pool it takes from at [`START_HEALTH`] or more (`Reserve::start_refusal`), the motor's own rule for a crossing to a goal.
    pub(super) routed: bool,
    /// The walk in from `edge` to the stand, metres: the line for a straight crossing, the route's
    /// length for a routed one (a take allows time for it).
    pub(super) walk_m: f32,
}

impl Crossing {
    /// Health it costs in and out and a take.
    pub(crate) fn cost(&self) -> Cost {
        self.leg + self.leg_out + self.at_per_s * CROSS_TAKE_S
    }

    /// Whether a bot with `budget` makes it at a walk: at most `spend.share` of each pool it takes from, leaving
    /// `spend.left` (`crossing::CrossBody::bears`).
    #[cfg(test)]
    pub(super) fn fits(&self, budget: &Budget, spend: Spend) -> bool {
        self.fits_by(budget, self.cost(), spend.share, spend.left)
    }

    /// [take.zone_take] Whether a bot with `budget` makes it by `rule`: the way in at a sprint (`ZoneTake::in_mps`, the way out
    /// at the walk's price), at most `spend.share` of each pool, leaving `spend.left` (the battery's class's,
    /// `ZoneSpend::spend`).
    pub(super) fn fits_zone_take(&self, budget: &Budget, rule: &ZoneTake, spend: Spend) -> bool {
        let (cost, share, left) = self.zone_take_terms(rule, spend);
        self.fits_by(budget, cost, share, left)
    }

    /// [`Self::fits_zone_take`] without re-applying the `START_HEALTH` entry gate, for a bot
    /// already committed inside `State::Take`.
    fn fits_zone_take_committed(&self, budget: &Budget, rule: &ZoneTake, spend: Spend) -> bool {
        let (cost, share, left) = self.zone_take_terms(rule, spend);
        budget.reserve.refusal(cost, share, left).is_none()
    }

    /// [take.zone_take] The cost, the share and the reserve [`Self::fits_zone_take`] weighs.
    fn zone_take_terms(&self, rule: &ZoneTake, spend: Spend) -> (Cost, f32, f32) {
        let cost = self.leg * (CROSS_MPS / rule.in_mps) + self.leg_out + self.at_per_s * CROSS_TAKE_S;
        (cost, spend.share, spend.left)
    }

    /// Why a bot with `budget` does not make it with `spend` ([`Self::fits`], or [`Self::fits_zone_take`] with `rule`),
    /// as the log writes it; `None`: it does.
    pub(super) fn refusal(&self, budget: &Budget, spend: Spend, rule: Option<&ZoneTake>) -> Option<String> {
        let (cost, share, left) = match rule {
            Some(rule) => self.zone_take_terms(rule, spend),
            None => (self.cost(), spend.share, spend.left),
        };
        self.refusal_by(budget, cost, share, left)
    }

    /// [`Self::fits_by`]'s tests, the first that fails as the log writes it.
    fn refusal_by(&self, budget: &Budget, cost: Cost, share: f32, left: f32) -> Option<String> {
        // [zone start gate] Begun only with each pool it takes from at `START_HEALTH` or more (the motor's own gate,
        // `crossing::choose`), not the body pool whatever the zone takes.
        if self.routed
            && let Some(gate) = budget.reserve.start_refusal(cost, START_HEALTH)
        {
            return Some(format!("a routed crossing: {gate}"));
        }
        budget.reserve.refusal(cost, share, left)
    }

    /// [Research] The way back out from the stand this crossing reaches.
    pub(crate) fn way_out(&self) -> Cost {
        self.leg_out
    }

    /// [Research] What a capture at the stand this crossing reaches costs: the way in and out and `stay_s` on the stand.
    pub(crate) fn stay_cost(&self, stay_s: f32) -> Cost {
        self.leg + self.leg_out + self.at_per_s * stay_s
    }

    /// [Research] Whether a bot with `budget` makes a capture at the stand this crossing reaches ([`Self::stay_cost`]): at
    /// most `spend.share` of each pool, leaving `spend.left` (`ZoneErrand::Capture`'s).
    pub(crate) fn bears_stay(&self, budget: &Budget, stay_s: f32, spend: Spend) -> bool {
        self.refusal_by(budget, self.stay_cost(stay_s), spend.share, spend.left).is_none()
    }

    fn fits_by(&self, budget: &Budget, cost: Cost, share: f32, left: f32) -> bool {
        let borne = self.refusal_by(budget, cost, share, left).is_none();
        #[cfg(test)]
        {
            if budget.armour.is_some() {
                crate::v026g::bots::zone_cost::asks::count(borne);
            }
            if self.routed {
                routed_asks::count(routed_asks::Ask::Weighed(borne));
            }
        }
        borne
    }
}

/// What became of the crossings by a route over the zones' floors (the bench's tally): weighed, borne,
/// refused, begun (a take that began on one) and aborted (one given up in the zone).
#[cfg(test)]
pub(crate) mod routed_asks {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub(crate) enum Ask {
        Weighed(bool),
        Begun,
        Aborted,
    }

    pub(crate) fn count(ask: Ask) {
        let bump = |k: usize| COUNTS[k].fetch_add(1, Ordering::Relaxed);
        match ask {
            Ask::Weighed(borne) => {
                bump(0);
                bump(if borne { 1 } else { 2 });
            }
            Ask::Begun => {
                bump(3);
            }
            Ask::Aborted => {
                bump(4);
            }
        }
    }

    pub(crate) fn counts() -> [u64; 5] {
        [0, 1, 2, 3, 4].map(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [zone price] The spend rows of `tuning`'s zone walks.
pub(crate) fn zone_spend_rows(tuning: &crate::v026g::bots::tuning::Tuning) -> ZoneSpend {
    tuning.take.zone_take.spend
}

/// [zone price] What `me`'s zone walk is for, from the match view ([`ZoneErrand`]): in Research a capture (the mode's one
/// row); else a carrier's way in, with the time left and its team's points over the other's; else a take, with the
/// batteries outside the bases (any not in a container, as the human data counted them).
pub(crate) fn zone_errand(view: &view::MatchView, me: &view::PlaceView) -> ZoneErrand {
    if view.research.is_some() {
        ZoneErrand::Capture
    } else if view.objective().walk_is_objective(me) {
        // In batteries, as the humans' spend was counted; what a round apart is worth to a carrier nobody has counted, so there is none.
        let score_gap = view.objective().score_gap_full_at(view, me.side, GapFull::default());
        ZoneErrand::Carry { time_left_s: view.time.left_s(), score_gap }
    } else {
        let outside = view.batteries.iter().filter(|b| !matches!(b, view::BatteryState::Home(_))).count();
        ZoneErrand::Take { outside }
    }
}

/// How far short of its stand a take's walk in stops ([`CROSS_STOP_M`]):
/// on the floor by the battery; none for a stand beside a shelf.
pub(crate) fn stop_short(stand: Vec3, at: Vec3) -> f32 {
    if (stand - at).length() < 0.01 {
        CROSS_STOP_M
    } else {
        0.0
    }
}

/// Whether a walk from floor `from` to floor `node` ends in a pocket of
/// its own (not `from`'s) with no way out by a bot's own jump
/// (`escape::standing_exit`): a pit inside a zone on all match, where a
/// crossing would leave the bot to die.
pub(super) fn traps(tactics: &Tactics, from: mapdata::NodeId, node: mapdata::NodeId) -> bool {
    let grid = &tactics.world.grid;
    grid.pocket_of(node).is_some_and(|pocket| {
        Some(pocket) != grid.pocket_of(from)
            && !crate::v026g::bots::escape::standing_exit(grid, &tactics.escapes, pocket)
    })
}

/// Health lost walking from `a` to `b` in a line, at [`CROSS_MPS`], each floor at the margin's price (the zones'
/// intensity there where `hurt` asks, [`Hazards::leg_cost_per_s`]).
fn line_hurt(tactics: &Tactics, a: Vec3, b: Vec3, armour: Option<&ZoneArmour>, hurt: HurtTest) -> Cost {
    let grid = &tactics.world.grid;
    let d = a.distance_xz(b);
    let n = (d / CROSS_STEP_M).ceil().max(1.0) as usize;
    let ds = d / n as f32;
    // [Gap 12] By the client's rule of when a zone hits (`zone_cost::WalkPrice`): an interval zone's whole hits.
    let mut walk = crate::v026g::bots::zone_cost::WalkPrice::default();
    for i in 0..n {
        let p = a + (b - a) * ((i as f32 + 0.5) / n as f32);
        match grid.locate(p, 1.5) {
            Some(node) => tactics.hazards.leg_walk_step(&mut walk, grid, node, armour, hurt, ds / CROSS_MPS),
            None => walk.step(std::iter::empty(), armour, ds / CROSS_MPS, crate::v026g::bots::zone_cost::Cost::ZERO),
        }
    }
    walk.total()
}

/// The cheapest crossing to `to` for a body of map side `side`, its walk
/// in stopping `stop_m` short of it: of the dry floors a way leads to (past
/// zones on all match, out of the zones' marks, not the other side's
/// spawn) nearest `to` along each of [`CROSS_WAYS`] ways within
/// [`CROSS_MAX_M`], in a line walked to it.
pub(crate) fn crossing_to(
    tactics: &Tactics,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    hurt: HurtTest,
) -> Option<Crossing> {
    let grid = &tactics.world.grid;
    let mut best: Option<Crossing> = None;
    for k in 0..CROSS_WAYS {
        let a = k as f32 * std::f32::consts::TAU / CROSS_WAYS as f32;
        let (sin, cos) = a.sin_cos();
        for r in 1..=CROSS_MAX_M as usize {
            let p = Vec3::new(to.x + r as f32 * cos, to.y, to.z + r as f32 * sin);
            let Some(node) = grid.locate(p, 2.0) else {
                continue;
            };
            let edge = grid.position(node);
            if (edge.y - to.y).abs() > 3.0
                || !tactics.hazards.hazard_free(node)
                || !tactics.past_fixed_zones(node)
                || !tactics.spawn_ok(node, side, false)
            {
                continue;
            }
            // The nearest dry floor this way: past it, the line is longer.
            // Not into a pit it cannot jump out of.
            let into_pit = grid
                .locate(to, 1.5)
                .is_some_and(|goal| traps(tactics, node, goal));
            if !into_pit && tactics.clear_line_through_zones(edge, to, side, false) {
                let d = edge.distance_xz(to);
                let stop = if d > stop_m {
                    to + (edge - to) * (stop_m / d)
                } else {
                    edge
                };
                let crossing = Crossing {
                    edge,
                    leg: line_hurt(tactics, edge, stop, armour, hurt),
                    leg_out: line_hurt(tactics, edge, stop, armour, hurt),
                    at_per_s: grid
                        .locate(stop, 1.5)
                        .map_or(Cost::ZERO, |node| tactics.hazards.hurt_cost_per_s(grid, node, armour, hurt)),
                    routed: false,
                    walk_m: d,
                };
                if crossing.cost().is_finite()
                    && best.is_none_or(|b| crossing.cost().most() < b.cost().most())
                {
                    best = Some(crossing);
                }
            }
            break;
        }
    }
    best
}

/// [cheapest entry] How far across of a battery's stand its crossing's entry is looked for, m: the box of
/// [`zone_search::cheapest_entry`](crate::v026g::bots::zone_search::cheapest_entry). The longest cheapest way into a battery's
/// zone among the seven zone batteries probed on the real maps (2026-11-22) is 36 m inside (Rudnya's battery 4, a mild zone);
/// a dry floor farther than this across is no entry.
pub(crate) const ENTRY_WITHIN_M: f32 = 40.0;

/// The crossing to `to` over the zones' floors for a body of map side `side`, for a battery no straight walk crosses to
/// ([`crossing_to`] found none: a wall, a step or a drop between it and every dry floor within [`CROSS_MAX_M`]), entered
/// where it is cheapest ([`zone_search::cheapest_entry`](crate::v026g::bots::zone_search::cheapest_entry): from any dry
/// floor the side reaches within [`ENTRY_WITHIN_M`], the way whose leg costs least, the shortest of those). `edge` is that
/// entry; `leg` the damage of the way from there to `stop_m` short of `to`, in the pools that kill under `armour`, on every
/// floor the zones mark (the margin's price, the motor's own); `leg_out` the same way walked back out to the entry, the
/// whole of it (`price_way_out`; else the leg); `at_per_s` as for [`crossing_to`], where the way meets no zone before its
/// stop the dearer of the stop's floor and the stand's own. The bot walks to the entry, then to the stand with the zones'
/// floors the play's choice, by its own motor's crossing ([`crate::v026g::bots::crossing::choose`]).
///
/// Before, the way was the route from the side's spawn and the entry where it first met a zone: on Chemical Plant's
/// battery 0 one team's crossing was 12.1 m inside against a 4.7 m entry both teams reach, on Vector Laboratory's battery 2
/// 21.6 m against 4.8 m (the owner's local matches of 2026-11-22, the server's code on the real maps).
///
/// Under [`RouteCrossing::Strict`] a way that meets no zone floor before its stop is none ("a plain route, not a
/// crossing"): a battery whose stand the margin alone marks fell between that and `Ctx::needs_crossing`. Under
/// [`RouteCrossing::Total`] the way is the take.
#[cfg(test)]
pub(crate) fn routed_crossing_to(
    tactics: &Tactics,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    routed_crossing_via(tactics, None, to, side, stop_m, armour, rules)
}

/// [entry slices] A crossing's answer, or not yet: its routed crossing's entry search is under way ([`memo::Memo::entry_ask`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CrossingAsk {
    Known(Option<Crossing>),
    Pending,
}

/// What a bot is told of a walk through the zones on all match to a stand and out again ([`Ctx::walk_through`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum WalkThrough {
    Borne,
    /// It takes more than the bot spends on it.
    TooDear,
    /// No way over the zones' floors leads there.
    NoWay,
    /// Its price waits for a later poll ([`memo::Memo::crossing_in_turn`]).
    Unpriced,
}

impl CrossingAsk {
    /// The answer, none while it is not known yet.
    pub(crate) fn answer(self) -> Option<Crossing> {
        match self {
            Self::Known(found) => found,
            Self::Pending => None,
        }
    }
}

/// [`routed_crossing_to`] with its entry search kept in `memo` ([`memo::Memo::entry_ask`]: made at map load for the battery
/// spawners' stands): the same answer, none while the search is under way.
#[cfg(test)]
pub(super) fn routed_crossing_via(
    tactics: &Tactics,
    memo: Option<&memo::Memo>,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    routed_crossing_ask(tactics, memo, to, side, stop_m, armour, rules).answer()
}

/// [entry slices] [`routed_crossing_via`], or not yet ([`CrossingAsk::Pending`]): `memo`'s entry search for it is under way.
pub(crate) fn routed_crossing_ask(
    tactics: &Tactics,
    memo: Option<&memo::Memo>,
    to: Vec3,
    side: Option<i32>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> CrossingAsk {
    let grid = &tactics.world.grid;
    let ends = side.and_then(|side| {
        let spawn = tactics.spawns.of_side(Some(side)).next()?;
        Some((side, grid.locate(spawn.position, 3.0)?, grid.locate(to, 3.0)?))
    });
    let Some((side, from, goal)) = ends else {
        return CrossingAsk::Known(None);
    };
    // The way's floors priced as its leg is (`leg_cost_per_s`, the margin's price included): the entry found is the one
    // whose leg is least, not one cheap by another price.
    let leg_per_s = |node| tactics.hazards.leg_cost_per_s(grid, node, armour, rules.hurt).most();
    let path = match memo {
        Some(memo) => match memo.entry_ask(tactics, from, goal, side, armour, rules.hurt) {
            memo::EntryAsk::Way(way) => way.map(|way| way.to_vec()),
            memo::EntryAsk::Pending => return CrossingAsk::Pending,
        },
        None => crate::v026g::bots::zone_search::cheapest_entry(tactics, from, goal, Some(side), leg_per_s, ENTRY_WITHIN_M),
    };
    CrossingAsk::Known(routed_crossing_on(tactics, path, stop_m, armour, rules))
}

/// [`routed_crossing_via`]'s crossing on the entry way `path` (none: no crossing), priced for `armour`.
fn routed_crossing_on(
    tactics: &Tactics,
    path: Option<Vec<mapdata::NodeId>>,
    stop_m: f32,
    armour: Option<&ZoneArmour>,
    rules: memo::RoutedRule,
) -> Option<Crossing> {
    let grid = &tactics.world.grid;
    #[cfg(test)]
    if path.is_none() {
        crate::v026g::bots::hazards::damage_zone_fixes::count(crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedNoRoute);
    }
    let path = path?;
    let points: Vec<Vec3> = path.iter().map(|&n| grid.position(n)).collect();
    // Metres along the way to each floor of it.
    let along: Vec<f32> = std::iter::once(0.0)
        .chain(points.windows(2).scan(0.0, |d, w| {
            *d += (w[1] - w[0]).length();
            Some(*d)
        }))
        .collect();
    let length = *along.last()?;
    let end = (length - stop_m).max(0.0);
    let point_at = |s: f32| {
        if points.len() < 2 {
            return points[0];
        }
        let k = along.partition_point(|&d| d <= s).clamp(1, points.len() - 1);
        let (a, b) = (points[k - 1], points[k]);
        let span = (along[k] - along[k - 1]).max(1e-6);
        a + (b - a) * ((s - along[k - 1]) / span).clamp(0.0, 1.0)
    };
    // The damage of walking the way from its entry up to `to_m` metres along it: each step priced on the floor stepped
    // onto, at the walk's pace.
    let priced = |to_m: f32| -> Cost {
        (1..path.len())
            .map(|k| {
                let metres = (along[k].min(to_m) - along[k - 1]).max(0.0);
                tactics.hazards.leg_cost_per_s(grid, path[k], armour, rules.hurt) * metres / CROSS_MPS
            })
            .sum()
    };
    let zone_before_stop = (1..path.len()).any(|k| along[k - 1] < end && tactics.hazards.only_fixed_at(path[k]));
    #[cfg(test)]
    crate::v026g::bots::hazards::damage_zone_fixes::count(if zone_before_stop {
        crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedStrict
    } else {
        crate::v026g::bots::hazards::damage_zone_fixes::Ev::RoutedTotalOnly
    });
    let cost_at = |p: Vec3| {
        grid.locate(p, 1.5)
            .map_or(Cost::ZERO, |node| tactics.hazards.hurt_cost_per_s(grid, node, armour, rules.hurt))
    };
    let leg = priced(end);
    let stop = cost_at(point_at(end));
    let at_per_s = if zone_before_stop {
        stop
    } else {
        let stand = cost_at(points[points.len() - 1]);
        if stand.most() > stop.most() { stand } else { stop }
    };
    // The way back out: the same way, the whole of it, to the entry.
    #[cfg(test)]
    crate::v026g::bots::hazards::damage_zone_fixes::count(crate::v026g::bots::hazards::damage_zone_fixes::Ev::OutPriced);
    let leg_out = priced(length);
    let crossing = Crossing {
        edge: points[0],
        leg,
        leg_out,
        at_per_s,
        routed: true,
        walk_m: end,
    };
    crossing.cost().is_finite().then_some(crossing)
}

/// [`Ctx::needs_crossing`] on `tactics`: whether no way leads to the stand at `stand` all match, though a walk gets there with
/// the zones off.
pub(crate) fn needs_crossing_at(tactics: &Tactics, stand: Vec3) -> bool {
    let grid = &tactics.world.grid;
    let Some(goal) = grid.locate(stand, 3.0) else {
        return false;
    };
    let past = |b| tactics.past_fixed_zones(b);
    tactics.walkable(goal) && !(past(goal) || grid.entered_from(goal, past) || tactics.band_way_from(goal, past))
}

/// `ask` with the damage-zone counters of the bench filed under `side`'s team (tests only).
#[cfg(test)]
fn counted_for<R>(side: Side, ask: impl FnOnce() -> R) -> R {
    crate::v026g::bots::hazards::damage_zone_fixes::asked_by(side.byte(), ask)
}

#[cfg(not(test))]
fn counted_for<R>(_side: Side, ask: impl FnOnce() -> R) -> R {
    ask()
}

impl Ctx<'_> {
    /// Whether no way leads to the stand at `stand` all match, though a
    /// walk gets there with the zones off: zones on all match lie on it or
    /// round it (level_01's swamp, level_06's acid). Such a battery is
    /// taken by a crossing ([`crossing_to`]) or not at all.
    pub(super) fn needs_crossing(&self, stand: Vec3) -> bool {
        needs_crossing_at(self.tactics, stand)
    }

    /// The crossing to take a battery lying at `at` by (its stand needs
    /// one, [`Ctx::needs_crossing`]), if one is found.
    pub(super) fn crossing(&self, at: Vec3) -> Option<Crossing> {
        self.crossing_ask(at).answer()
    }

    /// Whether `point` sits on a jump landing currently shut for this bot (its own failed jump
    /// or a match dead link).
    fn on_shut_landing(&self, point: Vec3) -> bool {
        use crate::v026g::bots::stuck::ShutKind;
        self.bot.shut_landings.iter().any(|shut| {
            matches!(shut.kind, ShutKind::Jump | ShutKind::JumpSibling)
                && shut.lasts.at(self.now)
                && point.distance_xz(shut.landing) <= 0.75
                && (point.y - shut.landing.y).abs() <= 0.4
        })
    }

    /// Stand for this bot to take a battery lying at `at`: uses [`Tactics::stand_to_take`], and
    /// when that lands on `at`'s own elevated floor whose access is blocked (`!can_go` or a shut
    /// jump landing), falls back to the single clearest reachable dry floor beside it within client
    /// battery reach ([`Tactics::stand_to_take_alt`]). The fallback does not filter on `can_go` so
    /// an unreachable fallback stops cleanly via `no_way` instead of cycling through sibling cells.
    pub(super) fn stand_to_take(&self, at: Vec3) -> Option<Vec3> {
        let primary = self.tactics.stand_to_take(at)?;
        if (primary - at).length() < 0.01
            && (!self.can_go(primary) || self.on_shut_landing(primary))
            && let Some(alt) = self.tactics.stand_to_take_alt(at, |feet| {
                !self.on_shut_landing(feet)
                    && self.reachable(feet, false)
                    && self
                        .tactics
                        .world
                        .grid
                        .locate(feet, 0.5)
                        .is_some_and(|n| self.tactics.allowed(n, self.now, self.bot.map_side, false))
            })
        {
            return Some(alt);
        }
        Some(primary)
    }

    /// Whether this bot is already committed inside `State::Take` for the battery lying at `at`.
    fn in_take_of(&self, at: Vec3) -> bool {
        self.bot
            .in_take
            .and_then(|target| self.point_of(target))
            .is_some_and(|p| p.distance_xz(at) < 0.5 && (p.y - at.y).abs() < 0.5)
    }

    /// [entry slices] [`Self::crossing`], or not yet: its entry search is under way (`memo::Memo::entry_ask`).
    pub(super) fn crossing_ask(&self, at: Vec3) -> CrossingAsk {
        let Some(stand) = self.stand_to_take(at) else {
            return CrossingAsk::Known(None);
        };
        if !self.needs_crossing(stand) {
            return CrossingAsk::Known(None);
        }
        self.crossing_kept(stand, stop_short(stand, at))
    }

    /// The crossing whose walk in ends `stop_m` short of `stand`, which needs one. Kept for the match (`memo::Memo::crossing_ask`): the
    /// same answer, once it is worked out.
    fn crossing_kept(&self, stand: Vec3, stop_m: f32) -> CrossingAsk {
        counted_for(self.me.side, || {
            self.memo.crossing_ask(self.tactics, stand, self.bot.map_side, stop_m, self.zone_armour(), self.rules())
        })
    }

    /// Whether this bot walks through the zones on all match to `stand`, which needs a crossing, and out again, with no stay there: a
    /// take that is one press. In there already it goes on for as long as the way out leaves it [`Self::zone_give_up_left`].
    pub(in super::super) fn walk_through(&self, stand: Vec3) -> WalkThrough {
        let asked = counted_for(self.me.side, || {
            self.memo.crossing_in_turn(self.tactics, stand, self.bot.map_side, 0.0, self.zone_armour(), self.rules())
        });
        let crossing = match asked {
            CrossingAsk::Known(Some(crossing)) => crossing,
            CrossingAsk::Known(None) => return WalkThrough::NoWay,
            CrossingAsk::Pending => return WalkThrough::Unpriced,
        };
        let budget = self.budget();
        let borne = if self.in_fixed_zone() {
            budget.reserve.leaves(crossing.leg_out, self.zone_give_up_left())
        } else {
            crossing.bears_stay(&budget, 0.0, self.zone_spend())
        };
        if borne { WalkThrough::Borne } else { WalkThrough::TooDear }
    }

    /// Whether this bot stands in a zone that is on all match.
    fn in_fixed_zone(&self) -> bool {
        self.tactics.world.grid.locate(self.me.feet, 1.5).is_some_and(|node| self.tactics.hazards.only_fixed_at(node))
    }

    /// Whether this bot makes `crossing` with `budget` at the battery's class's spend ([`Self::zone_spend`]).
    pub(super) fn crossing_bears(&self, crossing: &Crossing, budget: &Budget) -> bool {
        crossing.fits_zone_take(budget, &self.tuning.take.zone_take, self.zone_spend())
    }

    /// Whether this bot bears `crossing` for `at` right now: outside `State::Take` applies full
    /// entry checks including `START_HEALTH`; once committed inside `State::Take`, skips the
    /// `START_HEALTH` start gate (and once already inside a fixed zone relies on the remaining
    /// take + way-out reserve against `zone_give_up_left` so bots beside the battery are not evicted).
    pub(super) fn crossing_bears_now(&self, crossing: &Crossing, budget: &Budget, at: Vec3) -> bool {
        if !self.in_take_of(at) {
            return self.crossing_bears(crossing, budget);
        }
        if self.in_fixed_zone() {
            budget
                .reserve
                .leaves(crossing.leg_out + crossing.at_per_s * CROSS_TAKE_S, self.zone_give_up_left())
        } else {
            crossing.fits_zone_take_committed(budget, &self.tuning.take.zone_take, self.zone_spend())
        }
    }

    /// Why this bot does not make `crossing` ([`Self::crossing_bears`]'s rule), as the log writes it.
    pub(super) fn crossing_refusal(&self, crossing: &Crossing, budget: &Budget) -> Option<String> {
        crossing.refusal(budget, self.zone_spend(), Some(&self.tuning.take.zone_take))
    }

    /// [zone price] What this bot's zone walk is for ([`ZoneErrand`]): its carry's way in, or a take.
    pub(crate) fn zone_errand(&self) -> ZoneErrand {
        zone_errand(self.view, self.me)
    }

    /// [zone price] The spend rows this bot's zone walks go by: `take.zone_take`'s, else the default rows (players'
    /// spend by class, [`ZoneSpend`]): a zone walk is never weighed by any other rule.
    pub(crate) fn zone_spend_rows(&self) -> ZoneSpend {
        zone_spend_rows(self.tuning)
    }

    /// [zone price] The spend this bot's zone walk has now ([`ZoneSpend::spend`] of its errand).
    pub(crate) fn zone_spend(&self) -> Spend {
        self.zone_spend_rows().spend(self.zone_errand())
    }

    /// [zone price] Where a walk inside gives up ([`ZoneSpend::give_up_left`]).
    pub(crate) fn zone_give_up_left(&self) -> f32 {
        self.zone_spend_rows().give_up_left
    }

    /// [take.zone_take] The pace of a walk to a zone battery or its look spot: a sprint.
    pub(super) fn zone_pace(&self, _pace: Pace) -> Pace {
        Pace::Run
    }

    /// The rule of this team's tuning for crossings: how the motor's route is offered, whether the way out is priced,
    /// what a floor only the margin marks costs. A team's, never the match's (head-to-head runs differ per team).
    pub(crate) fn rules(&self) -> memo::RoutedRule {
        memo::RoutedRule::of(&self.tuning.hazard, self.tactics.world.grid.body().radius)
    }

    /// The bot's way out of zones on all match when no way leads from where
    /// it stands ([`Ctx::needs_crossing`]): its cheapest crossing.
    pub(super) fn way_out(&self) -> Option<Crossing> {
        let me = self.me.feet;
        if !self.needs_crossing(me) {
            return None;
        }
        crossing_to(self.tactics, me, self.bot.map_side, 0.0, self.zone_armour(), self.rules().hurt)
    }

    /// The armour a crossing's cost is worked out with: the bot's worn armour.
    pub(crate) fn zone_armour(&self) -> Option<&ZoneArmour> {
        Some(self.bot.zone_armour)
    }
}

/// Whether the way out from the bot's current feet on a crossing to `edge` (for battery `at`)
/// still leaves [`Ctx::zone_give_up_left`].
pub(super) fn crossing_leaves_give_up(cx: &Ctx, _at: Vec3, edge: Vec3) -> bool {
    let me = cx.me.feet;
    let out_cost = crossing_to(cx.tactics, me, cx.bot.map_side, 0.0, cx.zone_armour(), cx.rules().hurt)
        .map_or_else(|| line_hurt(cx.tactics, me, edge, cx.zone_armour(), cx.rules().hurt), |out| out.leg);
    cx.budget().reserve.leaves(out_cost, cx.zone_give_up_left())
}
