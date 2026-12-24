//! Routes a body can walk: the walk grid's A* path, pulled straight.
//!
//! A grid path goes cell to cell in eight directions: followed as it is,
//! a body would zig-zag and turn every few steps, which no player does.
//! So the path is pulled tight: from each corner the route goes straight
//! to the farthest later floor it can walk to in a line, and only real
//! corners are left (a door, the end of a wall). A jump or a drop is
//! always a corner of its own: the line may not cross it.
//!
//! A [`Route`] is followed by looking ahead along it ([`Route::progress`],
//! [`Route::point_at`]): the body steers to a point a few metres on, so it
//! rounds the corners in a curve as a player does, instead of reaching
//! each one and turning on the spot.

mod counts;
mod edit;
mod floors;
mod follow;
mod links;
mod planning;
mod presses;
mod pull;
mod unverified_legs;
mod wall_clear;

use mapdata::{LinkKind, NodeId, Vec3};

pub(super) use counts::{NoRoute, no_route};
#[cfg(test)]
pub(super) use counts::{
    EXPANDED_BUCKETS, Gap, Searches, below_walk, no_routes, no_routes_by_crew, noway_memo, past_drop, region_refusals, request_gap,
    request_gaps, reset_worst, searches, slowest, tag, take_last_no_route,
};
pub use floors::{REST_SHIFT_M, goal_floor, off_lip, stranded_floor};
#[cfg(test)]
pub(super) use floors::{off_floor_goals, rests, stranded};
pub(super) use follow::{OFF_ROUTE_HEIGHT_M, OFF_WALK_BELOW_M, UNDER_LEG_M};
pub(super) use links::{DROP_LINK_MIN_M, DropRecord};
#[cfg(test)]
pub(super) use planning::peek_end_since_mark;
#[cfg(test)]
pub(super) use planning::{DROPPED_NOTE_MS, plan, plan_in};
pub(super) use planning::{
    Dropped, EndsKept, Exhausted, Ground, Limits, Planning, SearchEnd, end_since_mark, ends_kept, last_end, mark_ends,
    mark_no_exit, plan_start, plan_start_keeping, plan_start_known, plan_start_proven_no_way, plan_toward_where, plan_where,
    plan_where_reaching, way_exists,
};
#[cfg(test)]
pub(super) use presses::DropLine;
pub(super) use presses::{
    AfterLanding, GapPress, Leap, LetGo, PressAim, RiserPress, RiserUp, SprintPress, WalkOffRelease, WalkPress, strenuous_links,
};
#[cfg(test)]
pub(super) use pull::{lane_step_route, top_depth};
pub(super) use pull::PULL_WALK_TICKS_A_POLL;
pub(super) use pull::{straight, straight_where, take_marked_walk_routes, take_pull_walk_unknown};
pub(super) use unverified_legs::{CUT_FLAT_M, LegCheck, UnverifiedLeg, unverified};
#[cfg(test)]
pub(super) use wall_clear::counts as wall_clear_counts;

/// A corner of a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub(super) at: Vec3,
    pub(super) node: NodeId,
    /// Reached by a jump from the waypoint before, and how it is pressed.
    pub(super) jump: Option<Leap>,
    /// The leg to it from the waypoint before goes over a floor a standing
    /// body does not fit under (`WalkGrid::can_stand`): walked crouched.
    pub(super) low: bool,
}

/// The height a point of a route is given ([`Route::at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RouteHeight {
    /// On the line between the legs' ends ([`Route::point_at`]): over a hump of the floor (a deck the leg crosses
    /// between two lower ends) it is up to the hump's height under the floor.
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Chord,
    /// On the floor the route walks ([`Route::floor_point`]).
    Floor,
}

#[derive(Clone, Debug)]
pub struct Route {
    points: Vec<Waypoint>,
    /// The distance along the route to each point.
    along: Vec<f32>,
    /// The floors' heights along the route: (distance along it, height),
    /// in order. A straight leg up a ramp and along the walkway on top is
    /// not as high as the line between its ends.
    floors: Vec<(f32, f32)>,
    /// The segment the body was last found on.
    segment: usize,
    /// How far under a walked leg's floor a body is still on it
    /// ([`OFF_WALK_BELOW_M`]; the motor sets it from `Feel::off_walk_below_m`).
    below_walk_m: f32,
    /// The landings of the route's drops whose flight at a sprint ([`SPRINT_FLIGHT_MPS`]) comes down within the
    /// harmless fall ([`WalkGrid::drop_harmless_at`]); the planner sets them. None known (a route made some other
    /// way) means every drop is taken to be unsafe at a sprint.
    sprint_drops: Vec<(Vec3, bool)>,
    /// The landings of the route's walking jumps up a ledge with a short top, and how far before the take-off each is pressed
    /// ([`WalkGrid::press_lead`]), and the latest it may be pressed ([`WalkGrid::press_least`], A347a; 0 for none); the
    /// planner sets them. A landing not in it is pressed as the motor always has.
    ledge_leads: Vec<(Vec3, f32, f32)>,
    /// The landings of the route's jump links, and how deep the top is past the face along the jump
    /// ([`top_depth`]); the planner sets them. A landing not in it has no known top (a lift is not tried up it).
    ledge_tops: Vec<(Vec3, f32)>,
    /// [walk lane] The Walk links the route walks on a side line of the walk check ([`WalkGrid::walk_lane`]), in the route's
    /// order: (foot, top, lane); the planner sets them, for the trace.
    lane_walks: Vec<(NodeId, NodeId, mapdata::grid::controlled::WalkLane)>,
    /// The middles of the doorways the route crosses ([`Route::door_centred`]), each a corner of it: the walk steers at the
    /// first one it has not reached however near the corner after it is ([`Route::gate_within`]).
    gates: Vec<Vec3>,
    /// [C2 riser] The route's Walk links up a riser the client's WALKING body is held by
    /// ([`mapdata::grid::WalkGait::SprintOrJump`]: 0.76-0.80 m): a sprint steps up it, else a jump ([`RiserUp`]); the planner sets them.
    risers: Vec<RiserUp>,
    /// [S7] The route's Walk links only a crouching body walks that rise more than a stalled riser the walk check cuts
    /// ([`mapdata::grid::controlled::CUT_RISE_M`]): crouched climbs, as (take-off, top), for the log only ([`super::nav_log`]).
    crouch_climbs: Vec<(Vec3, Vec3)>,
    /// Made by the planner from a path of floors ([`pull_straight`]), so `sprint_drops` holds every Drop link of it.
    planned: bool,
    /// [A1b] The route's drop links walked off at release, by their landing; the planner sets them ([`Route::walk_off_at`]).
    walk_offs: Vec<WalkOffRelease>,
    /// [pull unknown] Its legs kept straight with no walk test yet ([`UnverifiedLeg`]), in order; the planner sets them and
    /// [`Route::verify_ahead`] tests them.
    unverified: Vec<UnverifiedLeg>,
    /// [pull unknown] The search's floors of each unverified leg, start to end, with the kind of the link into each
    /// ([`UnverifiedLeg::floors`] is its range): what a failing leg is laid again from ([`Route::relaid_leg`]).
    leg_paths: Vec<(NodeId, LinkKind)>,
    /// True when the route starts with a synthetic drop leg from a stranded stand (`Route::starting_at_stand`).
    stranded: bool,
}

#[cfg(test)]
mod tests;
