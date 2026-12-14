use super::super::super::search::Grant;
use super::super::ctx::RoutePlan;
use super::super::{
    Bot, Intent, MatchView, NodeId, PlaceView, REPLAN_MOVED_M, RouteFilter, RouteStart, Tactics, Tuning, Vec3, crossing, lane_draw,
    path, threat, traps,
};
#[cfg(test)]
use super::super::{plays, search};

/// A granted search under way: what it was given, and what its stages (`super::SEARCH_STAGES`, in that order) hand on. A field a
/// stage sets holds its neutral value until then; no earlier stage reads it.
pub(super) struct SearchCtx<'a> {
    pub(super) bot: &'a mut Bot,
    pub(super) me: &'a PlaceView,
    pub(super) view: &'a MatchView,
    pub(super) tactics: &'a Tactics,
    pub(super) tuning: &'a Tuning,
    pub(super) time: u32,
    pub(super) lanes: &'a mut lane_draw::TeamLanes,
    /// The floor under its feet.
    pub(super) here: Option<NodeId>,
    pub(super) intent: Intent,
    /// The way out of a zone walked as the goal ([`super::super::zone_exit`]).
    pub(super) zone_out: Option<Vec3>,
    pub(super) grid: &'a mapdata::WalkGrid,
    pub(super) side: Option<i32>,
    pub(super) objective: bool,
    /// The goal, and why the walk is planned again ([`RoutePlan`]).
    pub(super) at: Vec3,
    pub(super) crossing: bool,
    pub(super) aborted: bool,
    pub(super) shut: bool,
    pub(super) threat_ahead: bool,
    pub(super) route_from: RouteStart,
    /// Its own place goes first on the route (`RouteStart::stands`).
    pub(super) needs_stand: bool,
    /// The bench's tag of this search, until the search ends.
    #[cfg(test)]
    _tag: path::tag::Scope,
    /// The floors it may spend, booked when it drops.
    pub(super) grant: Grant<'a>,
    /// [`super::filters`]: what each search keeps out (no soft part); then the filter of the search left under way, if it was
    /// [`super::last_resort`]'s or [`super::trap_fallback`]'s.
    pub(super) hard: RouteFilter,
    /// [`super::filters`]: `hard` with the drops and walks it shut opened again, if it holds any; [`super::leave`] takes it.
    pub(super) unshut: Option<RouteFilter>,
    /// [`super::filters`]: `hard` with the soft part; [`super::lane_room`] keeps it to a lane's room, [`super::plain`] puts it
    /// back.
    pub(super) filter: RouteFilter,
    /// [`super::filters`]: `filter` has a soft part.
    pub(super) avoiding: bool,
    pub(super) start_floor: Option<NodeId>,
    /// [`super::filters`]: the start's and the goal's floors.
    pub(super) ends: Option<(NodeId, NodeId)>,
    /// [`super::filters`]: already on the goal's floor.
    pub(super) there: bool,
    /// [`super::filters`]: on a floor it may not stay on, so out first.
    pub(super) escaping: bool,
    /// [`super::lane_room`]: the room of the drawn or held lane, and the filter without it.
    pub(super) lane_room: Option<lane_draw::Room>,
    pub(super) plain_filter: Option<RouteFilter>,
    /// The route so far: [`super::plain`]'s, then each later stage's in its place.
    pub(super) route: Option<path::Route>,
    /// A search left under way past this poll's floors: whether it ran on `filter` (else on `hard`), and the search.
    pub(super) left: Option<(bool, path::Planning)>,
    /// [`super::plain`]: the lane's room gave no way within its cap, and the plain search ran.
    pub(super) lane_dropped: bool,
    /// [`super::last_resort`]: no way with the drops it shut opened again either; whether that search ran, and was left under way.
    pub(super) unshut_proof: bool,
    pub(super) unshut_ran: bool,
    pub(super) left_was_unshut: bool,
    /// [`super::trap_fallback`]: the route is the narrow fallback's.
    pub(super) fallback: bool,
    /// [`super::cross`]: the route is a crossing.
    pub(super) crossed: bool,
    /// [`super::cross`]: the crossing's search left under way, with the plain search's answer.
    pub(super) second: Option<(path::Planning, crossing::Second)>,
    /// [`super::cross`]: the body its crossings are weighed for.
    pub(super) cross_body: crossing::CrossBody,
    /// Why it has no route, if it has none after this.
    pub(super) no_route: path::NoRoute,
}

impl<'a> SearchCtx<'a> {
    /// A granted search begins: its counts and tag, and the cover its route is planned against.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open(
        bot: &'a mut Bot,
        me: &'a PlaceView,
        view: &'a MatchView,
        tactics: &'a Tactics,
        tuning: &'a Tuning,
        time: u32,
        lanes: &'a mut lane_draw::TeamLanes,
        here: Option<NodeId>,
        intent: Intent,
        zone_out: Option<Vec3>,
        plan: RoutePlan,
        route_from: RouteStart,
        grant: Grant<'a>,
    ) -> Self {
        let RoutePlan { at, crossing, aborted, shut, threat_ahead, .. } = plan;
        #[cfg(test)]
        let ahead = plan.ahead;
        // A search granted (`Searching`, the one owner of the drive's
        // budget): the floors it may spend, booked when it drops.
        #[cfg(test)]
        {
            search::queue::add(bot.team, search::queue::GRANTED, 1);
            if bot.bench.bench_starved_polls > 0 {
                search::queue::add(bot.team, search::queue::WAITED_POLLS, u64::from(bot.bench.bench_starved_polls));
                search::queue::add(bot.team, search::queue::WAITED, 1);
                bot.bench.bench_starved_polls = 0;
            }
        }
        // The bench's tag of this search (and of its resumed part).
        #[cfg(test)]
        let _tag = {
            let job = bot.playing.assignment.as_ref().is_some_and(|a| matches!(a.target, plays::TargetRef::ThreatSpot(_)));
            let tag = if threat_ahead {
                path::tag::REPLAN
            } else if job {
                path::tag::JOB
            } else {
                path::tag::OTHER
            };
            bot.features.threat.search_tag = tag;
            path::tag::Scope::new(tag)
        };
        // A search starts: its route is planned against the cover of
        // now (A3 asks again only when the cover changes after this).
        if threat_ahead {
            threat::count(threat::Count::ReplanAsked);
            #[cfg(test)]
            if let Some((exposed_m, left_m)) = ahead {
                bot.features.threat.asked = Some(threat::Asked { exposed_m, left_m, born: bot.routing.route_born, time });
            }
        }
        bot.features.threat.planned_with = Some(bot.dangers.threat.clone());
        let grid = &tactics.world.grid;
        #[cfg(test)]
        {
            let in_pocket = here.is_some_and(|node| grid.in_pocket(node));
            search::asks::searched(&mut bot.bench.bench_asked, time, in_pocket);
        }
        let side = bot.side;
        let objective = intent.objective;
        Self {
            bot,
            me,
            view,
            tactics,
            tuning,
            time,
            lanes,
            here,
            intent,
            zone_out,
            grid,
            side,
            objective,
            at,
            crossing,
            aborted,
            shut,
            threat_ahead,
            route_from,
            needs_stand: route_from.stands(),
            #[cfg(test)]
            _tag,
            grant,
            hard: RouteFilter::open(),
            unshut: None,
            filter: RouteFilter::open(),
            avoiding: false,
            start_floor: None,
            ends: None,
            there: false,
            escaping: false,
            lane_room: None,
            plain_filter: None,
            route: None,
            left: None,
            lane_dropped: false,
            unshut_proof: false,
            unshut_ran: false,
            left_was_unshut: false,
            fallback: false,
            crossed: false,
            second: None,
            cross_body: crossing::CrossBody::searched(),
            no_route: path::NoRoute::Searched,
        }
    }
}

/// The reach a fallback search's way is held to ([`super::trap_fallback`]: this one's, or one under way for the goal `at`).
pub(super) fn fallback_within(bot: &Bot, fallback: bool, at: Vec3) -> Option<f32> {
    (fallback || bot.features.traps.fallback_pending.is_some_and(|g| g.distance_xz(at) <= REPLAN_MOVED_M)).then_some(traps::FALLBACK_REACH_M)
}
