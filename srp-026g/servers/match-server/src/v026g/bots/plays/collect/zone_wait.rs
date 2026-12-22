//! [zone errand] A battery in zones whose clock is known (`zone_errand.rs`): fetched when the way in from the last dry floor, the
//! take and the way out fit between two pulses, and waited for on that floor until then.

use mapdata::{NodeId, Vec3};

use super::super::{Ctx, Intent, Look, Step};
use super::{State, n};
use crate::v026g::bots::hazards::arrival;
use crate::v026g::bots::nav_log::{self, Kind, PREFIX};
use crate::v026g::bots::zone_errand::Stop;

/// The way out of a stand's zones is looked over in steps of this, m (two floors).
const LEG_STEP_M: f32 = 0.5;

/// The floor waited on lies this far past the zones' margin, m: a body that stops short of it, or is pushed, is still off their
/// floors. (On the first dry floor itself the drive walked it off the margin's band again and again.)
const EDGE_PAST_M: f32 = 1.0;

/// How near that floor the walk to it stops, m: a run's coast of half a metre in it (at 0.3 m the body went to and fro over the
/// point, and the stuck watch stepped it back), and still off the zones' margin.
const EDGE_WITHIN_M: f32 = 0.6;

/// How late a taker may be against the plan when it goes in, ms: on the way out it was 0.7 s by the median and 1.7 s by 9 of 10 of the
/// 27 takes in Vostok's Electra in the bench of 2026-12-21, the worlds' spacing (up to 1 s) in it. Not asked again of a fetch that is in
/// ([`Gate::Begun`]): each tenth of a second lost on the way turned it back (9 of 31 such walks in, against 3 of 21).
const LATE_MS: u32 = 1_500;

/// The fetch's end when its zones did not let it in within [`n::ZONE_WAIT_S`]: the battery set aside for this bot.
pub(super) const ZONE_WAIT_OVER: &str = "its zone stayed shut";

/// Where a fetch is with its battery's zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gate {
    /// Not let in yet, nor waiting.
    Unasked,
    /// On the dry floor before them, waiting since then (match ms).
    Waits(u32),
    /// Let in: what is left of the errand has to fit, no more.
    Begun,
}

/// A fetch that is not yet to go in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ZoneWait {
    /// The last dry floor before the zones, on the way out from the stand ([`EDGE_PAST_M`]).
    pub(super) edge: Vec3,
    /// When to start from it (match ms).
    pub(super) start: u32,
}

impl Ctx<'_> {
    /// The way out from `stand` over the floors its zones mark and [`EDGE_PAST_M`] on past them, each with its metres from the stand:
    /// the start of its carrier's way home. None: the stand is on no floor of zones with a known clock, a zone of another kind lies on
    /// the way out, or the way home is not worked out yet.
    fn zone_leg(&self, stand: Vec3) -> Option<Vec<(NodeId, Vec3, f32)>> {
        let (grid, hazards) = (&self.tactics.world.grid, &self.tactics.hazards);
        let node = grid.locate(stand, 3.0).filter(|&node| hazards.clock_known(node))?;
        let home = self.view.container_of(self.me.side)?.at;
        let way = self.tactics.carrier_static_way(stand, home, self.bot.map_side, false)??;
        let mut leg = vec![(node, stand, 0.0)];
        let mut out_m = 0.0;
        let mut dry_from = None;
        for pair in way.windows(2) {
            let long = (pair[1] - pair[0]).length();
            let steps = (long / LEG_STEP_M).ceil().max(1.0);
            for k in 1..=steps as u32 {
                let at = pair[0] + (pair[1] - pair[0]) * (k as f32 / steps);
                let Some(node) = grid.locate(at, 1.0) else {
                    continue;
                };
                let here_m = out_m + long * k as f32 / steps;
                leg.push((node, at, here_m));
                if !hazards.hazard_free(node) {
                    dry_from = None;
                    if !hazards.clock_known(node) {
                        return None;
                    }
                } else if here_m - *dry_from.get_or_insert(here_m) >= EDGE_PAST_M {
                    return Some(leg);
                }
            }
            out_m += long;
        }
        dry_from.map(|_| leg)
    }

    /// Whether a fetch of a battery taken from `stand` is to wait for its zones, and where and till when: the way in from the last dry
    /// floor (from where the bot is, when it is past that), the take and the way out over floors each open as the bot gets to it.
    /// None: it may go in now, or its zones' clock says nothing of it within [`n::ZONE_WAIT_S`]: the rules without a wait go on.
    /// `begun`: a fetch let in before ([`Gate::Begun`]), which has [`LATE_MS`] to lose once it is in.
    pub(super) fn zone_wait(&self, stand: Vec3, begun: bool) -> Option<ZoneWait> {
        let leg = self.zone_leg(stand)?;
        let &(_, edge, long) = leg.last()?;
        let ms = |metres: f32, mps: f32| (metres / mps.max(0.1) * 1000.0) as u32;
        let (in_mps, out_mps) = (self.tuning.take.zone_take.in_mps, self.tuning.kin.walk[0]);
        let feet = self.me.feet;
        let inside = self.tactics.world.grid.locate(feet, 1.5).is_some_and(|node| self.tactics.hazards.clock_known(node));
        let (from, in_ms) = if inside {
            (self.now, ms((stand - feet).length(), in_mps))
        } else {
            (arrival(self.now, (edge - feet).length()), ms(long, in_mps))
        };
        let late = if inside && begun { 0 } else { LATE_MS };
        let taken = in_ms + super::super::zone_take::hold_ms(self) + late;
        let way_in = leg.iter().filter(|_| !inside).map(|&(node, _, m)| (node, ms(long - m, in_mps)));
        let way_out = leg.iter().map(|&(node, _, m)| (node, taken + ms(m, out_mps)));
        let stops: Vec<Stop> = way_in.chain(way_out).collect();
        let start = self.tactics.hazards.soonest_start(&stops, from, (self.num(n::ZONE_WAIT_S) * 1000.0) as u32)?;
        // The search's own test of the stand from where it is: one that comes to the stand by another side than the edge's may come too
        // soon.
        let open = self.tactics.allowed_on_arrival(leg[0].0, feet, self.now, self.bot.map_side, false);
        (start > from || !open).then_some(ZoneWait { edge, start })
    }

    /// The log's line of a fetch of the battery at `at` that waits (one a pulse).
    fn zone_wait_line(&self, at: Vec3, wait: ZoneWait) {
        let key = nav_log::key(("zone wait", (at.x * 4.0) as i32, (at.z * 4.0) as i32, wait.start / 5_000));
        let line = format!(
            "{PREFIX}zone battery at {} waited for at {} for {:.1} s: its zones shut the way in or out till then",
            nav_log::at(at),
            nav_log::at(wait.edge),
            f64::from(wait.start.saturating_sub(self.now)) / 1000.0
        );
        self.lines.push(Kind::Zone, Some(key), line);
    }
}

/// The walk to the floor a fetch or a look waits on.
fn to_the_edge(cx: &Ctx, wait: ZoneWait) -> Intent {
    Intent::to(wait.edge, cx.pace_toward(wait.edge)).within(EDGE_WITHIN_M)
}

/// What a fetch of the battery at `at` from `stand` does in place of the walk in while its zones are shut for it
/// ([`Ctx::zone_wait`]): it goes to the last dry floor (out of the zones, when it is in them and would not get out in time) and
/// waits there, at most [`n::ZONE_WAIT_S`] ([`Gate::Waits`]). None: it may go in ([`Gate::Begun`]). Within the use's reach from outside
/// the zones no way in is needed.
pub(super) fn before_the_walk_in(cx: &Ctx, state: &mut State, at: Vec3, stand: Vec3) -> Option<Step> {
    let State::Fetch { gate, .. } = state else {
        return None;
    };
    let grid = &cx.tactics.world.grid;
    if !grid.locate(stand, 3.0).is_some_and(|node| cx.tactics.hazards.clock_known(node)) {
        return None;
    }
    let Some(wait) = cx.zone_wait(stand, *gate == Gate::Begun) else {
        *gate = Gate::Begun;
        return None;
    };
    if cx.in_use_reach(at) && grid.locate(cx.me.feet, 1.5).is_some_and(|node| cx.tactics.hazards.hazard_free(node)) {
        return None;
    }
    if cx.me.feet.distance_xz(wait.edge) <= cx.num(n::REACH_M) {
        let since = match *gate {
            Gate::Waits(since) => since,
            Gate::Unasked | Gate::Begun => cx.now,
        };
        *gate = Gate::Waits(since);
        if cx.now.saturating_sub(since) as f32 > cx.num(n::ZONE_WAIT_S) * 1000.0 {
            return Some(Step::Failed(ZONE_WAIT_OVER));
        }
        cx.zone_wait_line(at, wait);
    }
    Some(Step::Continue(to_the_edge(cx, wait)))
}

/// The walk to `stand` to look at the spot `at`: the spot of a zone that is shut for now is looked at from the last dry floor before
/// it, till it opens.
pub(super) fn to_look(cx: &Ctx, at: Vec3, stand: Vec3) -> Step {
    if let Some(wait) = cx.zone_wait(stand, false) {
        return Step::Continue(to_the_edge(cx, wait).looking(Look::Use(at)));
    }
    if !cx.can_go(stand) {
        return Step::Failed("no way to it");
    }
    Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(cx.num(n::REACH_M) * 0.6))
}
