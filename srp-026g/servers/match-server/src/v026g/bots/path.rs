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

#[cfg(test)]
use mapdata::regions::Stage;
use mapdata::regions::{Regions, RouteSearch};
use mapdata::{LinkKind, NodeId, Search, Vec3, WalkGrid};
use mapdata::grid::controlled::PullWalk;

/// A straight line is not tried farther than this (metres): the check
/// walks every cell of it.
const MAX_STRAIGHT_M: f32 = 40.0;

/// A body whose feet are this far above or below the floor a leg passes
/// over where it is along it is not on that leg, however near it is on the
/// ground plane ([`Route::progress`]), metres. GUESS: over a step (0.6 m) and a jump's
/// rise (1.05 m), under a storey (about 2.5 m); in 0x4da3b51d a carrier
/// fell 2.9 m off a walkway its route went on along, 0.7 m off its spot
/// on the ground plane, and pushed into the wall under it for 273 s
/// (`docs/notes/player_bots_stuck.md` §8).
pub const OFF_ROUTE_HEIGHT_M: f32 = 1.5;

/// A body this far under the floor a walked leg passes over where it is
/// along it is not on that leg, metres: a walk goes up and down no more than
/// a step (0.6 m, [`mapdata::grid`]'s `STEP_UP_M`), so a body further under
/// the leg's floor than a step and its slack has fallen off it, into a hole
/// beside it (Mamayev Kurgan's pit at (96.6, 26.9, 136.2): 1.1 m under the
/// route, kept on it by [`OFF_ROUTE_HEIGHT_M`], pushed 4-5 s at a waypoint
/// 1.1 m up it had no link to). A leg that is a jump keeps
/// [`OFF_ROUTE_HEIGHT_M`]: its floor rises by the jump's height along it.
pub const OFF_WALK_BELOW_M: f32 = 0.9;
/// A door gate ([`Route::gate_within`]) is reached when the body is within this many metres of it along the route.
pub const GATE_REACHED_M: f32 = 0.25;
/// [bot traps] A leg whose ends differ less than this in height counts as flat: [`Route::cut_at`] may end a route inside it.
/// A chosen bound, well under the walker's step-up (`mapdata::grid::STEP_UP_M`), so a point inside such a leg stays near its
/// floors' height; a climb, a drop or a ramp steeper than that is cut only at a waypoint.
pub const CUT_FLAT_M: f32 = 0.3;

/// A body above its route's floor by more than [`OFF_ROUTE_HEIGHT_M`] is
/// still on it if the route was that high within this far back along it
/// (it is falling down the route's own drop), metres. GUESS: a body that
/// walks off a 3 m ledge at a run (3.3 m/s) falls for 0.8 s and comes down
/// about 2.6 m on; the bench's falls off the route went up 0.73 +- 0.16 a
/// match when a planned drop was called off the route in the air.
pub const FALL_BACK_M: f32 = 3.0;

/// A body under its route's floor is taken to have fallen off it there
/// ([`Route::fell_from`]) within this far of it across, metres. GUESS: a
/// body that walks off a 3 m ledge comes down about 2.6 m on
/// ([`FALL_BACK_M`]); farther, it came some other way.
pub const FELL_FROM_M: f32 = 3.0;

/// A route's floor heights ([`Route::progress`]) are kept where they change
/// by this much from the last kept (between, on the line), metres: well
/// under [`OFF_ROUTE_HEIGHT_M`], and a ramp of 30 m keeps a few dozen.
const FLOOR_SAMPLE_M: f32 = 0.1;
/// The most a body's progress along its route moves between two ticks and still is a walk over a drop's edge
/// ([`Route::left_drop_edge`]), metres: 0.2 m a tick at a sprint, with room for a jump in the progress.
const DROP_EDGE_STEP_M: f32 = 1.0;

/// How a route's jump is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leap {
    /// Up a jump link: the motor presses as it walks over the take-off.
    Ledge,
    /// Up a jump link above the grid body's standing jump (`Body::max_jump`): a sprint jump, run up to at a sprint. The
    /// planner labels each jump link once, from the grid it plans on; the motor reads the label.
    SprintLedge,
    /// Across a gap or rim link (`mapdata::grid::gap`, `grid::rim`) by the short jump, pressed as the grid flew it
    /// ([`GapPress`]).
    Gap(GapPress),
    /// Across a gap or rim link by the sprint jump (`mapdata::grid::gap::Takeoff::Sprint`), pressed as the grid flew it
    /// ([`SprintPress`]): with `Feel::sprint_gaps` run straight along the link's way from its run-up at a sprint (A386); off,
    /// a walking gap jump at the sprint's lead.
    SprintGap(SprintPress),
}

/// [A386] How a link's short jump is pressed, as the grid flew it (A385-FORMAT §1): at the walk cap, or `steps` steps into a
/// walk-up from a stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkPress {
    /// From the walk at the body's walk cap (`mapdata::controller::jump::Kind::Walk`).
    Cap,
    /// From a stand, pressed on the walk-up's step `steps` (0: a standing jump; `jump::Kind::Slow`, `gap::Takeoff::Slow`).
    Slow(u8),
}

/// [A386] A gap or rim link's short jump as the grid flew it: where the body is at the press (`lead` before the take-off's
/// centre, along the link's way), how it got there ([`WalkPress`]), and how robust the press is ([`mapdata::Share`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GapPress {
    pub lead: mapdata::PressLead,
    pub walk: WalkPress,
    pub share: mapdata::Share,
    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim`]).
    pub aim: PressAim,
    /// [retarget] The grid way the press was flown along (`mapdata::grid::gap::OffLink::way`); None: the link's own line, from
    /// the take-off to the landing ([`Leap::press_way`]).
    pub way: Option<mapdata::grid::GridWay>,
}

/// [A386 R83/R94] A press aimed off its link's line, as the grid flew it: the builder's [`mapdata::grid::Aim`] (`R83-FORMAT.md`,
/// the off-link record's byte 9): the press point `side_m` to the link's way's right of the straight one, the heading turned
/// `turn_rad` counter-clockwise seen from above (`controller::jump::press_point`, `neighbour_flights`'s heading). Straight for
/// every link of a file before it.
pub type PressAim = mapdata::grid::Aim;

/// [A386] A sprint link's jump as the grid flew it: its lead and share, and the link's best walking press (at the walk cap)
/// onto the same floor for a body the client refuses the sprint (A385-FORMAT §5): None where no walking press lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SprintPress {
    pub lead: mapdata::PressLead,
    pub share: mapdata::Share,
    pub walk: Option<GapPress>,
    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim`]).
    pub aim: PressAim,
    /// [item 10] What the keys do once the jump has landed, as the grid flew it ([`AfterLanding`]).
    pub after: AfterLanding,
    /// [retarget] The grid way the press was flown along, as [`GapPress::way`].
    pub way: Option<mapdata::grid::GridWay>,
}

/// [item 10] The keys after a sprint link's landing, as the grid flew it (`mapdata::controller::jump::Kind::SprintHeld`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterLanding {
    /// Let go at the landing (A385-FORMAT §1 "stays"; `Takeoff::Sprint`).
    LetGo,
    /// The forward key held on this many ground steps after the landing, at the walk cap, then let go (`Takeoff::SprintHeld`,
    /// `jump::HELD_STEPS`).
    Held { steps: u32 },
}

/// [C2 riser] A route's Walk link up a riser ([`Route::riser_ahead`]): its top, its take-off, and [A386] how the grid flew its
/// jump (A385 rule (d), `WalkGrid::riser`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiserUp {
    pub top: Vec3,
    pub take_off: Vec3,
    pub press: RiserPress,
}

/// [A386] How the grid flew a riser's jump (`mapdata::grid::Riser`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RiserPress {
    /// The grid has no flown risers (built without `Body::rim_jumps`): the jump at the face, as before A385.
    Unflown,
    /// The press that gets up it ([`Leap::Gap`] or [`Leap::SprintGap`]).
    Flown(Leap),
    /// No flown press gets up it.
    NoPress,
}

impl RiserPress {
    fn of(riser: Option<mapdata::grid::Riser>) -> Self {
        match riser {
            None => Self::Unflown,
            Some(mapdata::grid::Riser::Pressed { press, share }) => Leap::of_press(press, share, None, PressAim::STRAIGHT, None).map_or(Self::NoPress, Self::Flown),
            Some(mapdata::grid::Riser::NoPress) => Self::NoPress,
        }
    }

    /// [S6] A sprint climb's riser ([`mapdata::grid::gap::Takeoff::Climb`]): its walking press (`OffLink::walk`, #1953), the
    /// press a body that may not sprint plays at it (`drive.rs` `riser_gait`), as a sprint gap link's walking press is played
    /// (A385-FORMAT §5). Only a press on the climb's own line ([`PressAim::STRAIGHT`]): the riser gait presses facing the
    /// riser's way. With none, nothing is pressed (counted), as before.
    fn of_climb(link: &mapdata::grid::gap::OffLink) -> Self {
        match link.walk {
            Some((lead, share)) if link.aim == PressAim::STRAIGHT => {
                Self::Flown(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share, aim: PressAim::STRAIGHT, way: None }))
            }
            _ => Self::NoPress,
        }
    }
}

impl Leap {
    /// [F1b, F3] The take-off window the grid stored for this press (`mapdata::grid::gap::Share::window`: the neighbourhood flights
    /// that land on the link's own top); None for a ledge, an unflown press, or one whose own press does not land.
    pub fn window(self) -> Option<mapdata::grid::gap::TakeoffWindow> {
        use mapdata::grid::gap::Takeoff;
        match self {
            Leap::Gap(GapPress { lead, walk, share, aim, .. }) => {
                let press = match walk {
                    WalkPress::Cap => Takeoff::Press(lead),
                    WalkPress::Slow(steps) => Takeoff::Slow { lead, steps },
                };
                share.window(press, aim)
            }
            Leap::SprintGap(SprintPress { lead, share, aim, after, .. }) => {
                let press = match after {
                    AfterLanding::LetGo => Takeoff::Sprint(lead),
                    AfterLanding::Held { .. } => Takeoff::SprintHeld(lead),
                };
                share.window(press, aim)
            }
            Leap::Ledge | Leap::SprintLedge => None,
        }
    }

    /// [A386 R83/R94] Where the press is aimed off the link's line ([`PressAim::STRAIGHT`] for a ledge).
    pub fn aim(self) -> PressAim {
        match self {
            Leap::Gap(GapPress { aim, .. }) | Leap::SprintGap(SprintPress { aim, .. }) => aim,
            Leap::Ledge | Leap::SprintLedge => PressAim::STRAIGHT,
        }
    }

    /// [A386] Whether the grid flew this press (a gap or rim link with a share, A385-FORMAT §2).
    pub fn flown(self) -> bool {
        match self {
            Leap::Gap(GapPress { share, .. }) | Leap::SprintGap(SprintPress { share, .. }) => share.flown().is_some(),
            Leap::Ledge | Leap::SprintLedge => false,
        }
    }


    /// [retarget] The line this press is lined up and pressed along, flat and unit, for a link from `take_off` to `landing`: the
    /// grid way the builder flew it along ([`GapPress::way`]) where it has one, else the line from the take-off to the landing
    /// (a ledge, a link no grid way flew, a file before). The builder flies every rim and gap press along one of the grid's 8 ways
    /// and keeps the link to the floor the flight rests on, which can lie off that way (Vector Laboratory day_2: 4,327 of 15,045
    /// pressed links 1 deg or more off it, 1,938 of them 15-22.5 deg); the press point and heading are on the way
    /// (`controller::jump::press_point`). None where the take-off and landing are one point across and no way is stored.
    pub fn press_way(self, take_off: Vec3, landing: Vec3) -> Option<[f32; 2]> {
        let stored = match self {
            Leap::Gap(GapPress { way, .. }) | Leap::SprintGap(SprintPress { way, .. }) => way,
            Leap::Ledge | Leap::SprintLedge => None,
        };
        match stored {
            Some(way) => {
                let (x, z) = way.unit();
                Some([x, z])
            }
            None => {
                let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
                let len = dx.hypot(dz);
                (len > 1e-6).then(|| [dx / len, dz / len])
            }
        }
    }

    /// [A386] A gap link's press, from the grid's link (`gap::OffLink`): None for a walk-off (no key).
    pub fn of_link(link: &mapdata::grid::gap::OffLink) -> Option<Self> {
        Self::of_press(link.press, link.share, link.walk, link.aim, link.way)
    }

    /// [A386] A flown press with its share (and a sprint press's walking one): None for a walk-off (no key).
    /// `aim`: the link's press aimed off its line, a sprint link's walking press too (the builder flies every press of an aimed
    /// sweep with the aim, `rim.rs` `best_press_with`: the walking press's lead and share are the aimed flights').
    pub fn of_press(
        press: mapdata::grid::gap::Takeoff,
        share: mapdata::Share,
        walk: Option<(mapdata::PressLead, mapdata::Share)>,
        aim: PressAim,
        way: Option<mapdata::grid::GridWay>,
    ) -> Option<Self> {
        use mapdata::grid::gap::Takeoff;
        match press {
            Takeoff::Press(lead) => Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share, aim, way })),
            Takeoff::Slow { lead, steps } => Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(steps), share, aim, way })),
            Takeoff::Sprint(lead) => Some(Leap::SprintGap(SprintPress {
                lead,
                share,
                walk: walk.map(|(lead, share)| GapPress { lead, walk: WalkPress::Cap, share, aim, way }),
                aim,
                after: AfterLanding::LetGo,
                way,
            })),
            // [item 10] The held sprint: the same jump, the forward key held on after the landing.
            Takeoff::SprintHeld(lead) => Some(Leap::SprintGap(SprintPress {
                lead,
                share,
                walk: walk.map(|(lead, share)| GapPress { lead, walk: WalkPress::Cap, share, aim, way }),
                aim,
                after: AfterLanding::Held { steps: mapdata::controller::jump::HELD_STEPS },
                way,
            })),
            // [S1] A sprint climb presses nothing: its top is a riser of the route (`Route::risers`), sprinted into.
            // [A1b] A walk-off at release presses nothing either: the route keeps it ([`Route::walk_off_at`]).
            Takeoff::Climb | Takeoff::WalkOff | Takeoff::WalkOffCrouched | Takeoff::Release { .. } => None,
        }
    }
}

/// [A1b, F2/F3] A drop link walked off with its let-go (`walk_off.rs`): walked from its take-off along its way, crouched when
/// `crouched`, and the walk key let go where its script says ([`LetGo`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkOffRelease {
    pub take_off: Vec3,
    pub landing: Vec3,
    pub let_go: LetGo,
    pub crouched: bool,
    /// [retarget] The line it is walked and let go along ([`DropLine`]).
    pub line: DropLine,
}

/// [retarget] The line a drop is walked off along, as the builder flew it: the line from the take-off to the landing, or the
/// grid way it was walked along where the builder moved the link to the floor its walk or release rested on
/// (`mapdata::grid::gap::OffLink::way`, #2229: Vector Laboratory day_2, 353 of 1,478 releases 1 deg or more off the line to
/// the landing). A release's `at` ([`LetGo::At`]) is measured along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropLine {
    /// From the take-off to the landing (a `Drop` link, a link no grid way flew, a file before #2229).
    ToLanding,
    /// The grid way it was walked along, flat and unit.
    Flown([f32; 2]),
}

impl DropLine {
    /// The line of an off-link drop from `take_off` to `landing`: its stored grid way, if any.
    pub fn of_link(link: &mapdata::grid::gap::OffLink) -> Self {
        link.way.map_or(Self::ToLanding, |way| {
            let (x, z) = way.unit();
            Self::Flown([x, z])
        })
    }

    /// The line's way, flat and unit (the take-off to the landing for [`Self::ToLanding`]; None where they are one point across).
    pub fn way(self, take_off: Vec3, landing: Vec3) -> Option<[f32; 2]> {
        match self {
            Self::Flown(way) => Some(way),
            Self::ToLanding => {
                let (dx, dz) = (landing.x - take_off.x, landing.z - take_off.z);
                let len = dx.hypot(dz);
                (len > 1e-3).then(|| [dx / len, dz / len])
            }
        }
    }
}

/// [F2/F3] Where a drop's walk key goes, as the grid flew it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LetGo {
    /// [A1b] `mapdata::grid::gap::Takeoff::Release`: once the body's centre is this far along the way past the take-off, m.
    At(f32),
    /// [F2] A drop walked off (a `Drop` link, or a gap drop `Takeoff::WalkOff` / `WalkOffCrouched`): forward held over the edge and through the fall,
    /// let go on the first step the body stands (on the ground) at or under the height it has left the take-off by
    /// (`mapdata::grid::drop_check::left_take_off`), as `drop_check::walk_off_rest` flies the drop's landing (F2, #2180).
    Standing,
}

/// A corner of a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub at: Vec3,
    pub node: NodeId,
    /// Reached by a jump from the waypoint before, and how it is pressed.
    pub jump: Option<Leap>,
    /// The leg to it from the waypoint before goes over a floor a standing
    /// body does not fit under (`WalkGrid::can_stand`): walked crouched.
    pub low: bool,
}

/// The height a point of a route is given ([`Route::at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteHeight {
    /// On the line between the legs' ends ([`Route::point_at`]): over a hump of the floor (a deck the leg crosses
    /// between two lower ends) it is up to the hump's height under the floor.
    Chord,
    /// On the floor the route walks ([`Route::floor_point`]).
    Floor,
}

mod wall_clear;
pub use wall_clear::counts as wall_clear_counts;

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
    /// Which floors behind a body count for where it is ([`PastDrop`]; the motor sets it from `Feel::past_drop`).
    past_drop: PastDrop,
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
}

/// What the planner knows of the drops of a route within a stretch, as to a sprint ([`Route::drop_record`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRecord {
    /// No drop in the stretch.
    None,
    /// Every drop in it is harmless at a sprint.
    Safe,
    /// One is not.
    Unsafe,
    /// One has no record (the route was not made by the planner, or was made from another).
    Unknown,
    /// None is a Drop link: the planner's route goes down by walk links only (a ramp, stairs), however far down its
    /// corners are.
    Walk,
}

/// What a route's drop is: the one rule every reader of the route's drops asks ([`Route::drop_landings`],
/// [`Route::drop_record`], [`Route::next_drop_edge_along`], [`Route::next_drop`], [`Route::left_drop_edge`]; the lip
/// guard's planned landings, the drop aim, the landing watch, the drop walk).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropTruth {
    /// A waypoint a lip's height ([`mapdata::grid::LIP_DROP_M`]) or more under the one before it, reached by no jump,
    /// whatever link leads to it: a stair or a ramp whose far corner is a metre lower counts, a Drop link of 0.8-1.0 m
    /// does not.
    Height,
    /// A Drop link of the planner's path ([`Route::sprint_drops`] holds every one, from the client's step height on);
    /// a route made some other way has no links to read, and keeps the waypoints of the height.
    #[default]
    Links,
}

impl DropTruth {
    /// How far a body is above a drop's landing, metres, while it is still to go over the edge.
    pub fn above_m(self) -> f32 {
        match self {
            Self::Height => mapdata::grid::LIP_DROP_M,
            Self::Links => DROP_LINK_MIN_M,
        }
    }
}

/// The shallowest Drop link, metres: the client's step height (`Body::client().step`, 0.8), from which a grid link is
/// a drop and not a step.
pub const DROP_LINK_MIN_M: f32 = 0.8;

/// Which of the route's floors behind a body count for where it may be along the route ([`Route::progress`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PastDrop {
    /// Every floor [`FALL_BACK_M`] back, the top of a drop as well: a body on a drop's top that is near its landing on the ground
    /// plane is on the legs after it. Mamayev Kurgan's walk-off at (105.4, 29.9, 128.9), 0.7 m across and 3.1 m down: a body
    /// at the edge was put on the leg past the landing, and once braked back it steered at that leg's end, 3.8 m on and 3.2 m
    /// down, into the wall 0.9 m ahead (PROVEN, the route code replayed on the map). Wrong by the map, so the all-off arm keeps
    /// the default (`KEPT_RIGHT`).
    Window,
    /// The floors back to the landing of the last drop behind the body only: a body is on a leg past a drop once it is down.
    /// A falling body is on the drop's own leg, whose floors run from the top down. The default (A93's final sweep: the five A93 candidates on against the defaults, both teams, 576 pairs: stuck -5.2 %, kills +1.5 %, every guard level but A123's gap_failed_above, +45 % at paired z +1.8, in a few Vector Laboratory and Chemical Plant matches).
    #[default]
    Landed,
}

/// The speed a body leaves a drop's edge at when it sprints, m/s: a sprint is 5.0-5.1 m/s in the client (PROVEN: the
/// J0 and item 10 rows, 5.08 m/s in the air with the key held).
pub const SPRINT_FLIGHT_MPS: f32 = 5.1;

/// The searches of this thread so far, for the tests' counts.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Searches {
    pub searches: u64,
    pub failed: u64,
    pub us: f64,
    /// [CPU] The same searches' µs on the thread's CPU (`cpu_time`), beside their wall µs.
    pub cpu_us: f64,
    /// [CPU] The searches' thread CPU as each slice ends, µs (a search over several polls is in `cpu_us` once it ends, here as it
    /// runs): the bench's split of a poll (`bench_cpu`).
    pub spent_cpu_us: f64,
    /// By [`mapdata::regions::Stage`]: how many, and their µs (wall, and the thread's CPU).
    pub stages: [u64; 4],
    pub stage_us: [f64; 4],
    pub stage_cpu_us: [f64; 4],
    pub worst_us: f64,
    /// Floors expanded, in all and by the largest search.
    pub expanded: u64,
    pub worst_expanded: u64,
    /// Searches by floors expanded ([`EXPANDED_BUCKETS`]).
    pub by_expanded: [u64; 8],
    /// Searches that ran over more than one slice, and the slices.
    pub sliced: u64,
    pub slices: u64,
    /// Paths pulled straight ([`pull`]), their µs, the floors in them and
    /// the straight-line checks made.
    pub pulls: u64,
    pub pull_us: f64,
    /// [CPU] The pulls' µs on the thread's CPU.
    pub pull_cpu_us: f64,
    pub pull_floors: u64,
    pub straight_checks: u64,
}

#[cfg(test)]
thread_local! {
    static SEARCHES: std::cell::Cell<Searches> = const {
        std::cell::Cell::new(Searches {
            searches: 0,
            failed: 0,
            us: 0.0,
            cpu_us: 0.0,
            spent_cpu_us: 0.0,
            stages: [0; 4],
            stage_us: [0.0; 4],
            stage_cpu_us: [0.0; 4],
            worst_us: 0.0,
            expanded: 0,
            worst_expanded: 0,
            by_expanded: [0; 8],
            sliced: 0,
            slices: 0,
            pulls: 0,
            pull_us: 0.0,
            pull_cpu_us: 0.0,
            pull_floors: 0,
            straight_checks: 0,
        })
    };
}

#[cfg(test)]
pub fn searches() -> Searches {
    SEARCHES.with(|s| s.get())
}

/// Why a bot with a goal to walk to had no route at a tick (the drive's
/// `drive_tick`), for the tests' counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRoute {
    /// A search lately found no way there.
    NoWay,
    /// Its own search goes on over several polls (no way so far yet).
    Searching,
    /// No search left to the poll, or another bot's goes on.
    Starved,
    /// The search it just made found none (or an end is on no floor).
    Searched,
    /// Its route ended this tick: arrived, or off it.
    Ended,
    /// Given up in its pocket (`think.shut_in_gate`): no search is asked for a goal outside
    /// it, and `NoWay` stays the count of failed searches.
    ShutIn,
}

#[cfg(test)]
thread_local! {
    static NO_ROUTE: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) };
    static NO_ROUTE_BY_TEAM: std::cell::Cell<[[u64; 6]; 2]> = const { std::cell::Cell::new([[0; 6]; 2]) };
    /// The last [`no_route`]'s why, for the bench's measure of a respawn's pause (`life_start`).
    static LAST_NO_ROUTE: std::cell::Cell<Option<NoRoute>> = const { std::cell::Cell::new(None) };
}

/// The why of the last [`no_route`] since the last call, taken.
#[cfg(test)]
pub fn take_last_no_route() -> Option<NoRoute> {
    LAST_NO_ROUTE.with(|c| c.take())
}

/// A tick of a bot with a goal and no route, counted by why.
#[cfg(test)]
pub fn no_route(team: u8, why: NoRoute) {
    LAST_NO_ROUTE.with(|c| c.set(Some(why)));
    NO_ROUTE.with(|c| {
        let mut n = c.get();
        n[why as usize] += 1;
        c.set(n);
    });
    NO_ROUTE_BY_TEAM.with(|c| {
        let mut n = c.get();
        n[usize::from(team & 1)][why as usize] += 1;
        c.set(n);
    });
}

#[cfg(not(test))]
pub fn no_route(_: u8, _: NoRoute) {}

/// The ticks counted by [`no_route`] so far, by team and [`NoRoute`] in order.
#[cfg(test)]
pub fn no_routes_by_team() -> [[u64; 6]; 2] {
    NO_ROUTE_BY_TEAM.with(|c| c.get())
}

/// The ticks counted by [`no_route`] so far, by [`NoRoute`] in order.
#[cfg(test)]
pub fn no_routes() -> [u64; 6] {
    NO_ROUTE.with(|c| c.get())
}

/// How far apart in height a search's start floor and goal floor are, for
/// the tests' counts ([`request_gap`]): a storey or more
/// (`plays::memo::STOREY_GAP_M`) above or below, or one level.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Same,
    Above,
    Below,
}

#[cfg(test)]
impl Gap {
    /// The gap from a start floor to a goal floor `dy` metres above it.
    pub fn of(dy: f32) -> Gap {
        if dy >= super::plays::memo::STOREY_GAP_M {
            Gap::Above
        } else if dy <= -super::plays::memo::STOREY_GAP_M {
            Gap::Below
        } else {
            Gap::Same
        }
    }
}

#[cfg(test)]
thread_local! {
    static REQUEST_GAP: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) };
}

/// A route request that ended in its own poll (a search made and finished
/// there, with both ends on floors and the bot not escaping), counted by
/// whether it found a route and by the [`Gap`] between its floors.
#[cfg(test)]
pub fn request_gap(found: bool, gap: Gap) {
    REQUEST_GAP.with(|c| {
        let mut n = c.get();
        n[usize::from(!found) * 3 + gap as usize] += 1;
        c.set(n);
    });
}

/// The requests counted by [`request_gap`] so far: found (same level,
/// above, below), then failed (same, above, below).
#[cfg(test)]
pub fn request_gaps() -> [u64; 6] {
    REQUEST_GAP.with(|c| c.get())
}

/// How often at most a bot notes that its searches were dropped (its goal
/// moved on before the search over several polls came to an answer). GUESS:
/// a carrier chasing a moving teammate drops one a second or so; one note in
/// 5 s keeps the log readable and still shows it (`player_bots_stuck.md` §8).
pub const DROPPED_NOTE_MS: u32 = 5_000;

/// A bot's searches dropped since its last note of them.
#[derive(Debug, Default)]
pub struct Dropped {
    count: u32,
    noted_at: Option<u32>,
    due: Option<String>,
}

impl Dropped {
    /// Its search under way to `old` was dropped at `time` for a goal at
    /// `new`: a note is due if none was made in the last
    /// [`DROPPED_NOTE_MS`].
    pub fn dropped(&mut self, time: u32, old: Vec3, new: Vec3) {
        self.count += 1;
        if self.noted_at.is_some_and(|at| time < at + DROPPED_NOTE_MS) {
            return;
        }
        self.due = Some(format!(
            "dropped its route search to {old:?}: the goal moved {:.1} m to {new:?} ({} dropped since the last note)",
            old.distance_xz(new),
            self.count
        ));
        self.noted_at = Some(time);
        self.count = 0;
    }

    /// The note due, once.
    pub fn take(&mut self) -> Option<String> {
        self.due.take()
    }
}

/// The worst search's time and floors forgotten: a run's own from here.
#[cfg(test)]
pub fn reset_worst() {
    slowest::reset();
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.worst_us = 0.0;
        c.worst_expanded = 0;
        s.set(c);
    });
}

/// How far across a goal's floor may be from it (the drive's search for a
/// goal), as the drive always had it.
pub const GOAL_REACH_M: f32 = 3.0;

/// How far above or below a goal on no floor its nearest floor may be.
/// GUESS: `WalkGrid::locate` looks from 1 m above a point to 2.5 m below it,
/// and a play's goal computed at another body's height (Buddy's, short of a
/// partner up a ramp) can be under the ramp: in 0x5d506a22 bot 14's goal was
/// 1.8-6 m under the floor its partner walked, and it stood 15 s with no
/// route; 6 m found a floor with a way for every second of it
/// (`player_bots_stuck.md` §8).
pub const GOAL_RISE_M: f32 = 6.0;

/// The floor a bot plans to for a goal at `at`: the nearest at its feet
/// ([`WalkGrid::locate`]), else the nearest within [`GOAL_REACH_M`] across
/// and [`GOAL_RISE_M`] above or below (a goal in the air or under a ramp).
pub fn goal_floor(grid: &WalkGrid, at: Vec3) -> Option<NodeId> {
    grid.locate(at, GOAL_REACH_M).or_else(|| {
        if !at.is_finite() {
            return None;
        }
        let r = GOAL_REACH_M;
        grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r])
            .map(|node| (node, grid.position(node)))
            .filter(|(_, p)| p.distance_xz(at) <= r && (p.y - at.y).abs() <= GOAL_RISE_M)
            .min_by(|a, b| (a.1 - at).length().total_cmp(&(b.1 - at).length()))
            .map(|(node, _)| node)
    })
}

/// How far a rest point is moved at most to leave a lip, metres (walked over the grid's links from its floor).
pub const REST_SHIFT_M: f32 = 1.5;

/// A rest point off the edge (the owner's rule: a body at rest keeps its centre on the floor, 2026-10-26): `at` moved to
/// the nearest floor that is neither a lip (the last floor before a ledge, its centre within a cell of the edge,
/// [`WalkGrid::is_lip`]) nor near one ([`WalkGrid::near_lip`]: within the body's radius and a margin of it), walking the
/// grid's links up to [`REST_SHIFT_M`]. None when `at` is not on such a floor, or there is none near.
pub fn off_lip(grid: &WalkGrid, at: Vec3) -> Option<Vec3> {
    let start = grid.locate(at, 1.0)?;
    let bad = |node: NodeId| grid.is_lip(node) || grid.near_lip(node);
    if !bad(start) {
        return None;
    }
    let mut seen = std::collections::HashSet::from([start]);
    let mut frontier = vec![start];
    let mut best: Option<(f32, NodeId)> = None;
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for node in frontier {
            for (to, kind) in grid.links(node) {
                if kind != LinkKind::Walk || !seen.insert(to) {
                    continue;
                }
                let p = grid.position(to);
                if p.distance_xz(at) > REST_SHIFT_M {
                    continue;
                }
                if !bad(to) {
                    let d = p.distance_xz(at);
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, to));
                    }
                } else {
                    next.push(to);
                }
            }
        }
        frontier = next;
    }
    best.map(|(_, node)| grid.position(node))
}

/// The rest points moved off a lip ([`off_lip`]) so far, for the bench's count.
pub mod rests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// How far below a body's feet a floor may be for it to plan from there when it stands on no floor
/// ([`stranded_floor`]), metres: the client's `harmless_height` (`docs/notes/fall_damage.md`, PROVEN: no damage up to
/// 5 m; the grid's own `Body::max_drop` is the same), so the drop off the top never hurts.
pub const STRANDED_DROP_M: f32 = 5.0;

/// The floor a body plans from when it stands on none ([`WalkGrid::locate`] finds the floors up to 2.5 m
/// under the feet): the nearest floor within [`GOAL_REACH_M`] across and [`STRANDED_DROP_M`] below, that is
/// where it lands when it walks off what it stands on (the top of a crate or a ledge the grid has no cells
/// on). None when there is none, or one only higher up.
pub fn stranded_floor(grid: &WalkGrid, feet: Vec3) -> Option<NodeId> {
    if !feet.is_finite() {
        return None;
    }
    let r = GOAL_REACH_M;
    grid.floors_in([feet.x - r, feet.z - r, feet.x + r, feet.z + r])
        .map(|node| (node, grid.position(node)))
        .filter(|(_, p)| p.distance_xz(feet) <= r && (0.0..=STRANDED_DROP_M).contains(&(feet.y - p.y)))
        .min_by(|a, b| a.1.distance_xz(feet).total_cmp(&b.1.distance_xz(feet)))
        .map(|(node, _)| node)
}

/// The bots' plans from a stand on no floor ([`stranded_floor`]), for the bench's count.
pub mod stranded {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// The goals on no floor near them (`goal_floor` none) learned as no way from a start floor (`think.goal_off_floor_no_way`), for the
/// bench's count.
#[cfg(test)]
pub mod off_floor_goals {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// The route from one floor to another, if there is one.
pub fn plan(grid: &WalkGrid, from: NodeId, to: NodeId) -> Option<Route> {
    plan_where(grid, from, to, |_| true)
}

/// [`plan`] over the floors `allowed` lets through (an anomaly's, a spawn
/// area's are not): the A* keeps off them, and so do the straight legs.
/// The search covers the whole grid; [`plan_in`] goes by regions.
pub fn plan_where(
    grid: &WalkGrid,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> Option<Route> {
    plan_where_reaching(grid, from, to, allowed, mapdata::Reach::FULL)
}

/// [S6] [`plan_where`] for a body that may take less than the grid's own links (`reach`, [`mapdata::Reach`]).
pub fn plan_where_reaching(
    grid: &WalkGrid,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    reach: mapdata::Reach,
) -> Option<Route> {
    #[cfg(test)]
    let started_cpu = super::cpu_time::thread();
    let path = grid.path_where_reaching(from, to, &allowed, reach);
    #[cfg(test)]
    let _ = spent(started_cpu);
    let path = path?;
    Some(pull(grid, path, allowed, None))
}

/// [`plan_where`] by `regions` first ([`Regions::route_search`]): a goal
/// with no way is known at once, and a way is searched in a corridor of
/// the grid, not the whole of it. `region_ok` shuts a region whose floors
/// `allowed` shuts (the tactics' labels make them agree).
pub fn plan_in(
    grid: &WalkGrid,
    regions: &Regions,
    hot: &mapdata::grid::HotIndex,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
) -> Option<Route> {
    let mut iters = usize::MAX;
    match plan_start(grid, regions, hot, from, to, allowed, region_ok, mapdata::Reach::FULL, None, None, &mut iters) {
        Ok(route) => route,
        Err(_) => unreachable!("an unbounded search ends"),
    }
}

/// A [`plan_in`] under way ([`plan_start`]), as Detour's sliced path
/// queries: it goes on in [`Planning::resume`].
pub struct Planning {
    search: RouteSearch,
    /// Its floors are weighed (a cost search, `RouteFilter::weight`): its
    /// route is pulled straight over floors of weight 1 only ([`finish`]).
    /// Set once, at its start: [`Self::resume`] reads the weight it is given
    /// only then.
    weighted: bool,
    /// [CPU] Its floor test's answers so far ([`FloorTests`]).
    tested: FloorTests,
    /// [CPU hot paths] Its open list, a radix heap ([`mapdata::grid::HotOpen`]), kept across slices.
    queue: mapdata::grid::HotOpen,
    /// [bot CPU] Ended over the whole grid with no way, every floor it may walk tried: its floor tests ([`Exhausted`]), for
    /// [`Self::take_exhausted`].
    exhausted: Option<Exhausted>,
    /// [held fail-fast] The walk steps shut to it, one way ([`mapdata::regions::ShutWalks`]): every slice and its pull keep off them.
    shut: Option<std::sync::Arc<mapdata::regions::ShutWalks>>,
    #[cfg(test)]
    us: f64,
    #[cfg(test)]
    cpu_us: f64,
    #[cfg(test)]
    slices: u64,
}

/// [`plan_in`] for a body that may take less than the grid's own links (`reach`, [`mapdata::Reach`]), for at most `iters` floors expanded (taken off it): the
/// route, or none, once the search ends within them; else the search,
/// to go on with the same `allowed`, `region_ok` and `weight`. A search
/// that ends within them gives what [`plan_in`] gives. `weight`: a cost on
/// each floor (at least 1, [`mapdata::SlicedSearch::step`]); none, the
/// plain search.
// The Err is the search under way, which the bot keeps: not an error to box.
#[allow(clippy::result_large_err, clippy::too_many_arguments)]
pub fn plan_start(
    grid: &WalkGrid,
    regions: &Regions,
    hot: &mapdata::grid::HotIndex,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<std::sync::Arc<mapdata::regions::ShutWalks>>,
    iters: &mut usize,
) -> Result<Option<Route>, Planning> {
    plan_start_keeping(grid, regions, hot, from, to, allowed, region_ok, reach, weight, shut, iters).0
}

/// [`plan_start`], with its [`Exhausted`] when the search ended within this slice over the whole grid with no way. `shut`: the
/// walk steps shut to it one way ([`mapdata::regions::ShutWalks`]; none, or an empty set, the search as it was). A search with steps shut keeps no
/// [`Exhausted`]: its floor tests do not say what its shut steps took out.
#[allow(clippy::result_large_err, clippy::too_many_arguments)]
pub fn plan_start_keeping(
    grid: &WalkGrid,
    regions: &Regions,
    hot: &mapdata::grid::HotIndex,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<std::sync::Arc<mapdata::regions::ShutWalks>>,
    iters: &mut usize,
) -> (Result<Option<Route>, Planning>, Option<Exhausted>) {
    let shut = shut.filter(|shut| !shut.shut_walks_none());
    #[cfg(test)]
    let (started, started_cpu) = (std::time::Instant::now(), super::cpu_time::thread());
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => {
            #[cfg(test)]
            {
                let cpu_us = spent(started_cpu);
                count(&found, _stage, started.elapsed().as_secs_f64() * 1e6, cpu_us, 0, 1);
            }
            (Ok(answered_before_search(grid, found, allowed, weight, shut.as_deref())), None)
        }
        Ok(search) => {
            let mut planning = Planning {
                search,
                weighted: weight.is_some(),
                tested: FloorTests::new(grid.len()),
                queue: mapdata::grid::HotOpen::hot_open_empty(),
                exhausted: None,
                shut,
                #[cfg(test)]
                us: started.elapsed().as_secs_f64() * 1e6,
                #[cfg(test)]
                cpu_us: spent(started_cpu),
                #[cfg(test)]
                slices: 0,
            };
            match planning.resume(grid, regions, hot, allowed, region_ok, weight.unwrap_or(&|_| 1.0), iters) {
                Some(route) => {
                    let exhausted = planning.take_exhausted();
                    (Ok(route), exhausted)
                }
                None => (Err(planning), None),
            }
        }
    }
}

/// A search the regions (or the goal's links in) answered before a floor was searched: its route, and the ends as such.
fn answered_before_search(
    grid: &WalkGrid,
    found: Search,
    allowed: impl Fn(NodeId) -> bool,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> Option<Route> {
    let ended = finish(grid, found, allowed, weight, shut);
    // Answered before a floor was searched: the regions (or the goal's links in) rule the way out.
    if ended.is_none() {
        LAST_END.with(|e| e.set(Some(SearchEnd::Regions)));
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Regions)));
    }
    ended
}

/// [bot CPU] A search's start answered by one that ended over the whole grid with no way (`known`, [`Exhausted`]): the
/// regions' checks before a floor is searched run as [`plan_start`] runs them (their answer, as theirs); past them the
/// search would be the one that ended, floor for floor, so it ends the same: no way over the allowed floors, with no floor
/// searched. The caller holds that the floor test gives every floor `known` tested the same answer ([`Exhausted::holds`]).
#[allow(clippy::too_many_arguments)]
pub fn plan_start_known(
    grid: &WalkGrid,
    regions: &Regions,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    known: &Exhausted,
) -> Option<Route> {
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => answered_before_search(grid, found, allowed, None, None),
        Ok(_) => {
            #[cfg(test)]
            noway_memo::count(noway_memo::HITS, 1);
            #[cfg(test)]
            noway_memo::count(noway_memo::FLOORS_SAVED, known.floors as u64);
            let _ = known;
            finish(grid, Search::NoWay, allowed, None, None)
        }
    }
}

/// [bot CPU] A search that ended over the whole grid with no way, every floor it may walk tried (`Search::NoWay` in
/// `Stage::Whole`): its floor test's answers on every floor it tested ([`FloorTests`]) and the floors it expanded. The floors
/// it reached from its start are closed under its links and its test, and the goal is not among them: the same search
/// (start, goal, reach, no weight) whose floor test gives each of these floors the same answer tests the same floors, expands
/// the same ones, and ends the same ([`Self::holds`]).
pub struct Exhausted {
    answers: Box<[(NodeId, bool)]>,
    floors: usize,
}

impl Exhausted {
    /// Whether `allowed` gives every floor this search tested the answer it gave.
    pub fn holds(&self, allowed: impl Fn(NodeId) -> bool) -> bool {
        self.answers.iter().all(|&(node, open)| allowed(node) == open)
    }

    /// The floors the search expanded.
    pub fn floors(&self) -> usize {
        self.floors
    }
}

/// [bot CPU] The bench's counts of [`Exhausted`] searches kept and asked again (test builds; logging only).
#[cfg(test)]
pub mod noway_memo {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    /// Kept; answered again with no floor searched; the floors those would have expanded; refused (a floor's answer changed).
    pub const KEPT: usize = 0;
    pub const HITS: usize = 1;
    pub const FLOORS_SAVED: usize = 2;
    pub const REFUSED: usize = 3;
    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub fn count(what: usize, n: u64) {
        COUNTS[what].fetch_add(n, Relaxed);
    }
    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Relaxed))
    }
}

/// [bot CPU] A search's start whose way is proven not to exist (`Tactics::never_open_no_way`): the regions' checks before a
/// floor is searched run as [`plan_start`] runs them (their answer, as theirs); past them the search would expand floors until
/// none is left and end with no way over the allowed floors, so it ends so here, with no floor searched.
pub fn plan_start_proven_no_way(
    grid: &WalkGrid,
    regions: &Regions,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
) -> Option<Route> {
    match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
        Err((found, _stage)) => answered_before_search(grid, found, allowed, None, None),
        Ok(_) => finish(grid, Search::NoWay, allowed, None, None),
    }
}

/// [bot traps] Whether [`plan_start`]'s search, run to its end, finds a way: the search alone. No route is made of it, so
/// none is pulled straight (a pull spends the thread's walk ticks, `mapdata::set_pull_walk_budget`, which the poll's routes
/// share: a check that pulled its route changed other bots' routes), and no end is left for the log's line ([`last_end`]).
/// The plain search (no weight): a weight changes which way is found, never whether one is. Counted as a search for the
/// bench.
#[allow(clippy::too_many_arguments)]
pub fn way_exists(
    grid: &WalkGrid,
    regions: &Regions,
    hot: &mapdata::grid::HotIndex,
    from: NodeId,
    to: NodeId,
    allowed: impl Fn(NodeId) -> bool,
    region_ok: impl Fn(u32) -> bool,
    reach: mapdata::Reach,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> bool {
    #[cfg(test)]
    let (started, started_cpu) = (std::time::Instant::now(), super::cpu_time::thread());
    let (found, _stage, _expanded) =
        match regions.start_route_search_reaching(grid, from, to, &allowed, &region_ok, usize::MAX, reach) {
            Err((found, stage)) => (found, stage, 0),
            Ok(mut search) => {
                let tested = FloorTests::new(grid.len());
                let allowed = tested.kept(&allowed);
                let mut queue = mapdata::grid::HotOpen::hot_open_empty();
                let mut iters = usize::MAX;
                let (found, stage) = search
                    .step_hot(regions, grid, hot, &mut queue, &allowed, region_ok, |_| 1.0, shut, &mut iters)
                    .expect("an unbounded search ends");
                (found, stage, search.expanded() as u64)
            }
        };
    #[cfg(test)]
    count(&found, _stage, started.elapsed().as_secs_f64() * 1e6, spent(started_cpu), _expanded, 1);
    matches!(found, Search::Found(_))
}

/// Pooled backing buffers for [`FloorTests`]: always all-zero when parked in the thread-local pool.
struct FloorTestsBuf {
    words: Vec<std::cell::Cell<u64>>,
    touched: Vec<u32>,
}

const FLOOR_TESTS_POOL_MAX: usize = 4;

thread_local! {
    static FLOOR_TESTS_POOL: std::cell::RefCell<Vec<FloorTestsBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// [CPU] A search's floor test (`allowed`), asked once a floor for the search's life: two bits a floor (asked, open). The
/// grid's search tests a floor at every link into it until it is closed (`mapdata::SlicedSearch::step`), several times a
/// floor with the same answer, and the bots' tests (`Tactics::route_floor_open`: the hazards, the spawn areas, the
/// filter's shut landings and floors) were a fifth of the searches' CPU (16-26 % on the gate bench's maps of 2026-11-23).
/// The answers are the test's own: a search's `allowed` lets through the same floors at every slice ([`plan_start`]), so
/// a kept answer is the one it would give again.
///
/// Backed by a thread-local pool with touched-word zeroing on drop so each search avoids allocating and zeroing 60-125 KB.
struct FloorTests {
    words: Vec<std::cell::Cell<u64>>,
    /// Active word count for the current grid (`floors.div_ceil(32)`).
    len: usize,
    /// Indices in `0..len` whose word transitioned from `0` to non-zero (unique).
    touched: std::cell::RefCell<Vec<u32>>,
}

impl FloorTests {
    /// None asked yet, for a grid of `floors` floors.
    fn new(floors: usize) -> Self {
        let len = floors.div_ceil(32);
        if len == 0 {
            return Self {
                words: Vec::new(),
                len: 0,
                touched: std::cell::RefCell::new(Vec::new()),
            };
        }
        let pooled = FLOOR_TESTS_POOL
            .try_with(|pool| pool.try_borrow_mut().ok().and_then(|mut p| p.pop()))
            .ok()
            .flatten();
        let (mut words, touched) = match pooled {
            Some(buf) => (buf.words, buf.touched),
            None => (Vec::new(), Vec::new()),
        };
        if words.len() < len {
            words.resize_with(len, || std::cell::Cell::new(0));
        }
        Self {
            words,
            len,
            touched: std::cell::RefCell::new(touched),
        }
    }

    /// The floors asked, with their answers, in floor order.
    fn answers(&self) -> impl Iterator<Item = (NodeId, bool)> {
        let mut touched = self.touched.borrow().clone();
        touched.sort_unstable();
        let mut out = Vec::with_capacity(touched.len() * 4);
        for w in touched {
            let word = self.words[w as usize].get();
            for k in 0..32u32 {
                let bits = word >> (k * 2);
                if bits & 1 != 0 {
                    out.push((w * 32 + k, bits & 2 != 0));
                }
            }
        }
        out.into_iter()
    }

    /// `allowed`, with each floor's answer kept the first time it is asked (a floor past the grid's, asked each time).
    fn kept<'a>(&'a self, allowed: &'a impl Fn(NodeId) -> bool) -> impl Fn(NodeId) -> bool + 'a {
        move |node| {
            let idx = node as usize / 32;
            let Some(word) = self.words[..self.len].get(idx) else {
                return allowed(node);
            };
            let shift = (node % 32) * 2;
            let cur = word.get();
            let bits = cur >> shift;
            if bits & 1 != 0 {
                return bits & 2 != 0;
            }
            let open = allowed(node);
            if cur == 0 {
                self.touched.borrow_mut().push(idx as u32);
            }
            word.set(cur | (1 | u64::from(open) << 1) << shift);
            open
        }
    }
}

impl Drop for FloorTests {
    fn drop(&mut self) {
        if self.words.is_empty() {
            return;
        }
        let mut touched = std::mem::take(self.touched.get_mut());
        for &idx in &touched {
            self.words[idx as usize].set(0);
        }
        touched.clear();
        let words = std::mem::take(&mut self.words);
        let _ = FLOOR_TESTS_POOL.try_with(|pool| {
            if let Ok(mut pool) = pool.try_borrow_mut()
                && pool.len() < FLOOR_TESTS_POOL_MAX
            {
                pool.push(FloorTestsBuf { words, touched });
            }
        });
    }
}

impl Planning {
    /// Goes on for at most `iters` floors expanded (taken off it): the
    /// route, or none, once the search ends; `None` while it goes on.
    /// `weight`: the filter's (`RouteFilter::weight`), read only by a search
    /// that started weighed, so a plain search stays plain whatever it is.
    #[allow(clippy::too_many_arguments)]
    pub fn resume(
        &mut self,
        grid: &WalkGrid,
        regions: &Regions,
        hot: &mapdata::grid::HotIndex,
        allowed: impl Fn(NodeId) -> bool,
        region_ok: impl Fn(u32) -> bool,
        weight: &dyn Fn(NodeId) -> f32,
        iters: &mut usize,
    ) -> Option<Option<Route>> {
        let weight = self.weighted.then_some(weight);
        #[cfg(test)]
        let (started, started_cpu) = (std::time::Instant::now(), super::cpu_time::thread());
        let allowed = self.tested.kept(&allowed);
        // The plain search keeps its own loop (no call through the weight).
        let ended = match weight {
            Some(w) => self.search.step_hot(regions, grid, hot, &mut self.queue, &allowed, region_ok, w, self.shut.as_deref(), iters),
            None => self.search.step_hot(regions, grid, hot, &mut self.queue, &allowed, region_ok, |_| 1.0, self.shut.as_deref(), iters),
        };
        #[cfg(test)]
        {
            self.us += started.elapsed().as_secs_f64() * 1e6;
            self.cpu_us += spent(started_cpu);
            self.slices += 1;
        }
        let (found, stage) = ended?;
        #[cfg(test)]
        count(
            &found,
            stage,
            self.us,
            self.cpu_us,
            self.search.expanded() as u64,
            self.slices,
        );
        let exhaustive = matches!(found, Search::NoWay) && matches!(stage, mapdata::regions::Stage::Whole) && self.shut.is_none();
        let route = finish(grid, found, allowed, weight, self.shut.as_deref());
        if exhaustive {
            let answers: Box<[(NodeId, bool)]> = self.tested.answers().collect();
            self.exhausted = Some(Exhausted { answers, floors: self.search.expanded() });
        }
        Some(route)
    }

    /// [bot CPU] The search's [`Exhausted`], once it ended over the whole grid with no way (taken).
    pub fn take_exhausted(&mut self) -> Option<Exhausted> {
        self.exhausted.take()
    }

    /// Floors expanded so far.
    pub fn expanded(&self) -> usize {
        self.search.expanded()
    }

    /// The way so far toward the goal, pulled straight, as Detour's
    /// partial paths: a body heads that way while the search goes on.
    /// None till a floor past the start was expanded.
    pub fn partial(&self, grid: &WalkGrid, allowed: impl Fn(NodeId) -> bool) -> Option<Route> {
        let path = self.search.partial(grid)?;
        (path.nodes.len() >= 2).then(|| pull(grid, path, allowed, self.shut.as_deref()))
    }
}

/// [owner-5] How the last route search on this thread ended without a way, for the log's "no way" line only
/// (`nav_log::Kind::Route`): read at once by the caller that ran the search ([`last_end`]), never by a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEnd {
    /// A way was found.
    Found,
    /// No way over the floors the filter lets through (the search ran out of floors).
    NoWay,
    /// The search's budget of floors ran out first.
    Budget,
    /// Answered without a floor searched: the regions, or no allowed floor links into the goal.
    Regions,
    /// [bot traps] Out of a floor it may not stand on, no way out: the escape's flood found none and the zones' exit field has none
    /// from the floor (`Tactics::escape_way`), so no goal is reached from there ([`mark_no_exit`]).
    NoExit,
}

impl SearchEnd {
    fn of(found: &Search) -> Self {
        match found {
            Search::Found(_) => Self::Found,
            Search::NoWay => Self::NoWay,
            Search::TooFar => Self::Budget,
        }
    }

    /// [bot traps] Every floor the search's filter lets through from its start was tried, or the regions answered at once: the
    /// same search from there ends the same.
    pub fn exhaustive(self) -> bool {
        matches!(self, Self::NoWay | Self::Regions | Self::NoExit)
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::NoWay => "no way over the allowed floors",
            Self::Budget => "the search's budget ran out",
            Self::Regions => "the regions rule it out",
            Self::NoExit => "no way out of the zones from its floor",
        }
    }
}

thread_local! {
    static LAST_END: std::cell::Cell<Option<SearchEnd>> = const { std::cell::Cell::new(None) };
    /// [bot traps] The same, kept apart from [`LAST_END`] (whose readers take it): [`mark_ends`], [`end_since_mark`].
    static END_SINCE_MARK: std::cell::Cell<Option<SearchEnd>> = const { std::cell::Cell::new(None) };
}

/// [bot traps] Forgets the searches ended so far on this thread: [`end_since_mark`] reads only those that end after.
pub fn mark_ends() {
    END_SINCE_MARK.with(|e| e.set(None));
}

/// [bot traps] How the last route search that ended on this thread since [`mark_ends`] ended (none: none ended).
pub fn end_since_mark() -> Option<SearchEnd> {
    END_SINCE_MARK.with(std::cell::Cell::take)
}

/// [bot traps] The escape found no way out of the floor the bot may not stand on ([`SearchEnd::NoExit`]): the drive's proof for
/// [`end_since_mark`], as a search's end would be.
pub fn mark_no_exit() {
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoExit)));
}

/// [bot traps] How the searches so far on this thread ended ([`last_end`], [`end_since_mark`]), kept by [`ends_kept`] while a
/// crossing's search runs and put back by [`EndsKept::put_back`]: a crossing found and refused is not the plain search's
/// failure, which stays the proof of a no-way (the plain search's own end: exhaustive or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct EndsKept {
    last: Option<SearchEnd>,
    marked: Option<SearchEnd>,
}

/// [bot traps] The ends so far, kept (read, not taken): [`EndsKept`].
pub fn ends_kept() -> EndsKept {
    EndsKept { last: LAST_END.with(std::cell::Cell::get), marked: END_SINCE_MARK.with(std::cell::Cell::get) }
}

impl EndsKept {
    /// Puts the kept ends back: the searches since read as not run.
    pub fn put_back(self) {
        LAST_END.with(|e| e.set(self.last));
        END_SINCE_MARK.with(|e| e.set(self.marked));
    }
}

/// [owner-5] How the last route search on this thread ended ([`SearchEnd`]), taken (the next read is the next search's).
pub fn last_end() -> Option<SearchEnd> {
    LAST_END.with(std::cell::Cell::take)
}

/// The route of a search that ended. A weighed search's path is pulled
/// straight only across floors of weight 1 or its own: a line pulled across
/// a costly floor it went round would undo the way round.
fn finish(
    grid: &WalkGrid,
    found: Search,
    allowed: impl Fn(NodeId) -> bool,
    weight: Option<&dyn Fn(NodeId) -> f32>,
    shut: Option<&mapdata::regions::ShutWalks>,
) -> Option<Route> {
    LAST_END.with(|e| e.set(Some(SearchEnd::of(&found))));
    END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::of(&found))));
    match (found, weight) {
        (Search::Found(path), None) => Some(pull(grid, path, allowed, shut)),
        (Search::Found(path), Some(w)) => {
            let own: std::collections::HashSet<NodeId> = path.nodes.iter().copied().collect();
            Some(pull(grid, path, |n| allowed(n) && (w(n) <= 1.0 || own.contains(&n)), shut))
        }
        (Search::NoWay | Search::TooFar, _) => None,
    }
}

/// [CPU] The thread's CPU since `started` (a [`super::cpu_time::thread`] read), µs.
#[cfg(test)]
fn cpu_us_since(started: std::time::Duration) -> f64 {
    super::cpu_time::thread().saturating_sub(started).as_secs_f64() * 1e6
}

/// [CPU] A search's slice (or its start) ended: its thread CPU since `started`, µs, counted at once as spent
/// ([`Searches::spent_cpu_us`]).
#[cfg(test)]
fn spent(started: std::time::Duration) -> f64 {
    let us = cpu_us_since(started);
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.spent_cpu_us += us;
        s.set(c);
    });
    us
}

/// A search ended, into the thread's counts: its wall µs and its µs on the thread's CPU.
#[cfg(test)]
fn count(found: &Search, stage: Stage, us: f64, cpu_us: f64, expanded: u64, slices: u64) {
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.searches += 1;
        c.failed += u64::from(!matches!(found, Search::Found(_)));
        tag::ended(!matches!(found, Search::Found(_)), expanded);
        c.us += us;
        c.cpu_us += cpu_us;
        c.stages[stage as usize] += 1;
        c.stage_us[stage as usize] += us;
        c.stage_cpu_us[stage as usize] += cpu_us;
        c.worst_us = c.worst_us.max(us);
        slowest::ended(us, cpu_us, expanded, stage as usize, slices);
        c.expanded += expanded;
        super::bench_work::add(super::bench_work::Work::Floors, expanded);
        c.worst_expanded = c.worst_expanded.max(expanded);
        let bucket = EXPANDED_BUCKETS
            .iter()
            .position(|&top| expanded <= top)
            .unwrap_or(EXPANDED_BUCKETS.len());
        c.by_expanded[bucket] += 1;
        c.sliced += u64::from(slices > 1);
        c.slices += slices;
        s.set(c);
    });
}

/// [CPU spikes] The slowest search of a run, and where it came from (TEST ONLY: logging, no decision reads it): its wall and CPU
/// µs, floors expanded, the stage it ended in, its slices, the code that asked for it (the first caller outside `Tactics`'s
/// search entry points, which are `#[track_caller]` in test builds, or a label where a closure asks), and the bench poll's part
/// it ended in ([`slowest::part`]). A poll's worst is a commander's or a bot's whole-grid search: this names which.
#[cfg(test)]
pub mod slowest {
    use std::cell::Cell;
    use std::panic::Location;

    /// Who asked for the search under way.
    #[derive(Clone, Copy, Debug)]
    pub enum Asker {
        /// A search no tagged entry point made.
        Untagged,
        At(&'static Location<'static>),
        Label(&'static str),
    }

    impl std::fmt::Display for Asker {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Asker::Untagged => write!(f, "untagged"),
                Asker::At(at) => write!(f, "{}:{}", at.file(), at.line()),
                Asker::Label(label) => write!(f, "{label}"),
            }
        }
    }

    /// The slowest search so far.
    #[derive(Clone, Copy, Debug)]
    pub struct Worst {
        pub us: f64,
        pub cpu_us: f64,
        pub expanded: u64,
        pub stage: usize,
        pub slices: u64,
        pub asker: Asker,
        pub part: &'static str,
    }

    thread_local! {
        static ASKER: Cell<Asker> = const { Cell::new(Asker::Untagged) };
        static PART: Cell<&'static str> = const { Cell::new("outside a poll") };
        static WORST: Cell<Option<Worst>> = const { Cell::new(None) };
    }

    /// The asker from now until it drops (the one before then again).
    pub struct Scope(Asker);

    impl Scope {
        pub fn at(at: &'static Location<'static>) -> Self {
            Self(ASKER.with(|a| a.replace(Asker::At(at))))
        }

        pub fn label(label: &'static str) -> Self {
            Self(ASKER.with(|a| a.replace(Asker::Label(label))))
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            ASKER.with(|a| a.set(self.0));
        }
    }

    /// The bench poll's part from now on (`view`, `commander`, `bots`, `outside a poll`).
    pub fn part(part: &'static str) {
        PART.with(|p| p.set(part));
    }

    /// A search ended (`count`): kept if it is the slowest by wall time.
    pub(super) fn ended(us: f64, cpu_us: f64, expanded: u64, stage: usize, slices: u64) {
        WORST.with(|w| {
            if w.get().is_none_or(|worst| us > worst.us) {
                w.set(Some(Worst { us, cpu_us, expanded, stage, slices, asker: ASKER.with(Cell::get), part: PART.with(Cell::get) }));
            }
        });
    }

    /// The slowest search since the last [`reset`].
    pub fn worst() -> Option<Worst> {
        WORST.with(Cell::get)
    }

    pub fn reset() {
        WORST.with(|w| w.set(None));
    }

    /// The stages' names ([`mapdata::regions::Stage`] in order, as the bench's by-stage row).
    pub const STAGES: [&str; 4] = ["no way", "corridor", "widened", "whole"];
}

/// The bench's grid searches by why they ran (the threat answer's work,
/// `tests/tallies/owner/threat_answer.rs`): a thread's tag, set by the
/// drive around a bot's search and by the poll around its resumed one;
/// each ended search adds its count, failure and floors to its tag's.
#[cfg(test)]
pub mod tag {
    use std::cell::Cell;

    /// The tags: another search; K1's whole-route search; an A3 replan's
    /// search for the cover alone; a K2 job play's search.
    pub const OTHER: u8 = 0;
    pub const K1: u8 = 1;
    pub const REPLAN: u8 = 2;
    pub const JOB: u8 = 3;
    pub const NAMES: [&str; 4] = ["other", "k1", "replan", "job"];

    thread_local! {
        static TAG: Cell<u8> = const { Cell::new(OTHER) };
        static BY_TAG: Cell<[[u64; 3]; 4]> = const { Cell::new([[0; 3]; 4]) };
    }

    /// The tag from now until it drops (the one before then again).
    pub struct Scope(u8);

    impl Scope {
        pub fn new(tag: u8) -> Self {
            Self(TAG.with(|t| t.replace(tag)))
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            TAG.with(|t| t.set(self.0));
        }
    }

    /// An ended search: failed or not, its floors.
    pub(super) fn ended(failed: bool, expanded: u64) {
        let tag = usize::from(TAG.with(Cell::get));
        BY_TAG.with(|c| {
            let mut all = c.get();
            all[tag][0] += 1;
            all[tag][1] += u64::from(failed);
            all[tag][2] += expanded;
            c.set(all);
        });
    }

    /// Searches, failed, floors by tag so far.
    pub fn counted() -> [[u64; 3]; 4] {
        BY_TAG.with(Cell::get)
    }
}

/// The tops of the counts of searches by floors expanded
/// ([`Searches::by_expanded`]); the last count is those above.
#[cfg(test)]
pub const EXPANDED_BUCKETS: [u64; 7] = [1_000, 5_000, 10_000, 20_000, 50_000, 100_000, 500_000];

/// The bench's count of the ticks a body was off its route only by the
/// walked-leg rule ([`OFF_WALK_BELOW_M`]): under the old rule it was on.
#[cfg(test)]
pub mod below_walk {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// The bench's count of the legs [`PastDrop::Landed`] kept a body off (the window back to the last drop's landing): with
/// [`PastDrop::Window`] it would have been on them, past a drop it had not gone down.
#[cfg(test)]
pub mod past_drop {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    pub fn count() {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> u64 {
        COUNT.load(Ordering::Relaxed)
    }
}

/// A grid path pulled straight: only the real corners left (module
/// documentation).
/// [marked walk] The routes found that take a marked walk ([`WalkGrid::walk_marked`], priced as a link no press makes, so taken
/// only where no other way goes), for the server's log ([`take_marked_walk_routes`]).
static MARKED_WALK_ROUTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [A334] The pulled legs kept straight since the last call though the poll's walk budget left them unwalked
/// ([`PullWalk::Unknown`], [`UnverifiedLeg`]), for the server's log ([`take_pull_walk_unknown`]).
static PULL_WALK_UNKNOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [A334] The pulled legs kept unverified since the last call, the count set back to 0.
pub fn take_pull_walk_unknown() -> u64 {
    PULL_WALK_UNKNOWN.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// [pull unknown] A pulled leg kept straight though its walk test was not run ([`PullWalk::Unknown`]: the poll's walk budget
/// spent): its floors and the waypoint it ends at. The route walks it only once the test says it walks ([`Route::verify_ahead`],
/// before the body is on it or on it); a failing one ends the route and the body plans again from where it is. Pulling such a
/// leg back a floor at a time (#2624) made the routes zigzag over the cells' centres where the budget was spent (the B arm of
/// the combined bench: calm sprint -8.2 %, z -7.4; srp-route-sprint-v2: 24-81 waypoints a route against 8-26, the share a
/// sprint may start on 0.22-0.62 against 0.38-0.77).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnverifiedLeg {
    pub a: NodeId,
    pub b: NodeId,
    /// The waypoint the leg ends at: the leg is the route's segment `to - 1`.
    pub to: usize,
    /// Its floors in the route's [`Route::leg_paths`]: (first, count); (0, 0) for none kept.
    pub floors: (u32, u32),
}

/// [pull unknown] What [`Route::verify_ahead`] found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LegCheck {
    /// No leg it tested fails (some may wait for budget).
    Clear,
    /// A leg ahead of the body the client's walk tick does not walk, from waypoint `start` (its foot, `from`) to `to`: the
    /// route is cut back to `start` ([`Route::cut_before`]) and the body walks on while a plan from it is made.
    FailsAhead { from: Vec3, to: Vec3, start: usize, leg: UnverifiedLeg },
    /// The leg under the body fails (its verdict came late): the route ends and is planned again from where the body is.
    FailsUnderBody { from: Vec3, to: Vec3, leg: UnverifiedLeg },
}

/// [pull unknown] How far ahead [`Route::verify_ahead`] tests the unverified legs: the one the body is on and the next.
pub const VERIFY_LEGS_AHEAD: usize = 2;

/// [pull unknown] A failing leg is laid again from the body's nearest floor of it, not its start, when the body is farther than
/// this along it, m ([`Route::relaid_leg`]): the 'under the body' failures of the v91 bench had the feet 0.10 m along (p50),
/// 0.41 m (p90).
pub const RELAY_FROM_BODY_M: f32 = 0.5;

/// [pull unknown] The unverified legs' outcomes since the last call ([`take_unverified`]): kept (by a pull), walked (tested,
/// the client walks it), failed ahead (tested before the body was on it), failed on it (late), and passed untested (the body
/// got past its end before the budget let it be tested).
pub mod unverified {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static WALKED: AtomicU64 = AtomicU64::new(0);
    static FAILED_AHEAD: AtomicU64 = AtomicU64::new(0);
    static FAILED_ON_LEG: AtomicU64 = AtomicU64::new(0);
    static PASSED: AtomicU64 = AtomicU64::new(0);
    static KEPT: AtomicU64 = AtomicU64::new(0);
    static RELAID_AHEAD: AtomicU64 = AtomicU64::new(0);
    static RELAID_UNDER: AtomicU64 = AtomicU64::new(0);
    static RELAY_NONE: AtomicU64 = AtomicU64::new(0);

    /// A failing leg laid again in place ([`super::Route::relaid_leg`]): ahead of the body or under it; or none could be.
    pub fn relaid(under_body: bool) {
        if under_body { &RELAID_UNDER } else { &RELAID_AHEAD }.fetch_add(1, Relaxed);
    }
    pub fn relay_none() {
        RELAY_NONE.fetch_add(1, Relaxed);
    }
    /// The relays' counts, set back to 0: laid again ahead, laid again under the body, none (the old handling).
    pub fn take_relays() -> [u64; 3] {
        [&RELAID_AHEAD, &RELAID_UNDER, &RELAY_NONE].map(|c| c.swap(0, Relaxed))
    }

    pub(super) fn kept() {
        KEPT.fetch_add(1, Relaxed);
    }
    pub(super) fn walked() {
        WALKED.fetch_add(1, Relaxed);
    }
    pub(super) fn failed(on_leg: bool) {
        if on_leg { &FAILED_ON_LEG } else { &FAILED_AHEAD }.fetch_add(1, Relaxed);
    }
    pub(super) fn passed() {
        PASSED.fetch_add(1, Relaxed);
    }

    /// The counts, set back to 0: kept, walked, failed ahead, failed on the leg, passed untested.
    pub fn take() -> [u64; 5] {
        [&KEPT, &WALKED, &FAILED_AHEAD, &FAILED_ON_LEG, &PASSED].map(|c| c.swap(0, Relaxed))
    }

    static CARRIED_GATES: AtomicU64 = AtomicU64::new(0);
    static CARRIED_SPLICE: AtomicU64 = AtomicU64::new(0);
    static CUT_SPLICE: AtomicU64 = AtomicU64::new(0);
    static CARRIED_JUMP_STAND: AtomicU64 = AtomicU64::new(0);

    /// Legs carried into a route made from another: through its door gates ([`super::Route::door_centred`]), a splice
    /// ([`super::Route::spliced`]: a threat detour or a relay, the route's own legs on both sides and the detour's), a jump or a
    /// stand put on it ([`super::Route::then_jump`], [`super::Route::from_stand`]); and the route's own legs a splice replaced
    /// with its stretch (the detour's legs in their place).
    pub(super) fn carried_gates(n: usize) {
        CARRIED_GATES.fetch_add(n as u64, Relaxed);
    }
    pub(super) fn carried_splice(n: usize) {
        CARRIED_SPLICE.fetch_add(n as u64, Relaxed);
    }
    pub(super) fn cut_splice(n: usize) {
        CUT_SPLICE.fetch_add(n as u64, Relaxed);
    }
    pub(super) fn carried_jump_stand(n: usize) {
        CARRIED_JUMP_STAND.fetch_add(n as u64, Relaxed);
    }
    /// Those counts, set back to 0: carried through door gates, through a splice, through a jump or a stand; cut with a
    /// spliced stretch.
    pub fn take_carried() -> [u64; 4] {
        [&CARRIED_GATES, &CARRIED_SPLICE, &CARRIED_JUMP_STAND, &CUT_SPLICE].map(|c| c.swap(0, Relaxed))
    }
}

/// [marked walk] The routes that took a marked walk since the last call, the count set back to 0.
pub fn take_marked_walk_routes() -> u64 {
    MARKED_WALK_ROUTES.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// [marked walk] Counts (and logs at debug) a route found that takes a marked walk: a link the client's walk tick does not
/// walk, which the search took because no other way goes.
fn note_marked_walks(grid: &WalkGrid, path: &mapdata::Path) {
    if grid.walk_marked_count() == 0 {
        return;
    }
    let mut taken = path
        .nodes
        .windows(2)
        .zip(path.kinds.iter().skip(1))
        .filter(|&(w, &kind)| kind == LinkKind::Walk && grid.walk_marked(w[0], w[1]))
        .map(|(w, _)| (w[0], w[1]))
        .peekable();
    if let Some(&(a, b)) = taken.peek() {
        MARKED_WALK_ROUTES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if log::log_enabled!(log::Level::Debug) {
            let (p, q) = (grid.position(a), grid.position(b));
            log::debug!(
                "bots: a route takes {} marked walk(s), the first ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}): no other way goes",
                taken.count(),
                p.x,
                p.y,
                p.z,
                q.x,
                q.y,
                q.z
            );
        }
    }
}

/// Thread-local pooled bitset of nodes belonging to the current path in [`pull_straight_with`],
/// replacing sorted `Vec<NodeId>` + `binary_search` with O(1) bit lookups and zero per-call allocation.
struct OnPath<'a> {
    words: Vec<u64>,
    nodes: &'a [NodeId],
}

thread_local! {
    static ON_PATH_POOL: std::cell::Cell<Option<Vec<u64>>> = const { std::cell::Cell::new(None) };
}

impl<'a> OnPath<'a> {
    fn new(grid_len: usize, nodes: &'a [NodeId]) -> Self {
        let need = grid_len.div_ceil(64);
        let mut words = ON_PATH_POOL.try_with(|p| p.take()).ok().flatten().unwrap_or_default();
        if words.len() < need {
            words.resize(need, 0);
        }
        for &n in nodes {
            let idx = n as usize >> 6;
            if let Some(w) = words.get_mut(idx) {
                *w |= 1u64 << (n & 63);
            }
        }
        Self { words, nodes }
    }

    #[inline]
    fn contains(&self, n: NodeId) -> bool {
        self.words
            .get(n as usize >> 6)
            .is_some_and(|&w| (w >> (n & 63)) & 1 != 0)
    }
}

impl Drop for OnPath<'_> {
    fn drop(&mut self) {
        for &n in self.nodes {
            if let Some(w) = self.words.get_mut(n as usize >> 6) {
                *w = 0;
            }
        }
        let words = std::mem::take(&mut self.words);
        let _ = ON_PATH_POOL.try_with(|p| {
            let prev = p.take();
            p.set(Some(match prev {
                Some(existing) if existing.capacity() >= words.capacity() => existing,
                _ => words,
            }));
        });
    }
}

/// RAII guard that pauses `pull_walk_verdict` budget spending once [`pull_straight_with`] moves past
/// [`VERIFY_LEGS_AHEAD`] legs, so already-cached verdicts apply immediately while uncached legs return
/// [`PullWalk::Unknown`] for lazy verification by [`Route::verify_ahead`].
struct DeferredPullBudget(std::cell::Cell<Option<u32>>);

impl DeferredPullBudget {
    fn new() -> Self {
        Self(std::cell::Cell::new(None))
    }

    fn pause(&self) {
        if self.0.get().is_none() {
            let left = mapdata::grid::controlled::pull_walk_budget_left();
            if left > 0 {
                mapdata::grid::controlled::set_pull_walk_budget(0);
            }
            self.0.set(Some(left));
        }
    }
}

impl Drop for DeferredPullBudget {
    fn drop(&mut self) {
        if let Some(left) = self.0.get()
            && left > 0
        {
            mapdata::grid::controlled::set_pull_walk_budget(left);
        }
    }
}

/// `shut`: the walk steps a pulled leg may not cross ([`mapdata::regions::ShutWalks`]; the search kept off them, and so does each straight leg).
fn pull(grid: &WalkGrid, path: mapdata::Path, allowed: impl Fn(NodeId) -> bool, shut: Option<&mapdata::regions::ShutWalks>) -> Route {
    note_marked_walks(grid, &path);
    #[cfg(test)]
    let (started, started_cpu, floors) = (std::time::Instant::now(), super::cpu_time::thread(), path.nodes.len() as u64);
    #[cfg(test)]
    let checks = std::cell::Cell::new(0u64);
    let shut_step = |a: NodeId, b: NodeId| shut.is_some_and(|shut| shut.shut_walk_is(a, b));
    let deferred = DeferredPullBudget::new();
    let route = pull_straight_with(
        grid,
        path,
        &allowed,
        &|a, b| grid.walk_crouched(a, b),
        &|leg_idx, a, b| {
            if leg_idx > VERIFY_LEGS_AHEAD {
                deferred.pause();
            }
            grid.pull_walk_verdict(a, b)
        },
        &shut_step,
        &|| {
            #[cfg(test)]
            checks.set(checks.get() + 1);
        },
    );
    drop(deferred);
    #[cfg(test)]
    SEARCHES.with(|s| {
        let mut c = s.get();
        c.pulls += 1;
        c.pull_us += started.elapsed().as_secs_f64() * 1e6;
        c.pull_cpu_us += cpu_us_since(started_cpu);
        c.pull_floors += floors;
        c.straight_checks += checks.get();
        s.set(c);
    });
    route
}

/// `walk_crouched`: whether the Walk link `a` -> `b` is one only a crouching body walks (`WalkGrid::walk_crouched`; a test
/// marks its own). `verdict`: whether the client's walk tick walks a pulled leg (`WalkGrid::pull_walk_verdict`; a test gives its own).
/// `shut_step`: [held fail-fast] whether the step `a` -> `b` is shut to the search (`mapdata::regions::ShutWalks`): a straight leg
/// never crosses one.
#[allow(clippy::too_many_arguments)]
fn pull_straight(
    grid: &WalkGrid,
    path: mapdata::Path,
    allowed: impl Fn(NodeId) -> bool,
    walk_crouched: &dyn Fn(NodeId, NodeId) -> bool,
    verdict: &dyn Fn(NodeId, NodeId) -> PullWalk,
    shut_step: &dyn Fn(NodeId, NodeId) -> bool,
    checked: &dyn Fn(),
) -> Route {
    pull_straight_with(grid, path, allowed, walk_crouched, &|_, a, b| verdict(a, b), shut_step, checked)
}

#[allow(clippy::too_many_arguments)]
fn pull_straight_with(
    grid: &WalkGrid,
    path: mapdata::Path,
    allowed: impl Fn(NodeId) -> bool,
    walk_crouched: &dyn Fn(NodeId, NodeId) -> bool,
    verdict: &dyn Fn(usize, NodeId, NodeId) -> PullWalk,
    shut_step: &dyn Fn(NodeId, NodeId) -> bool,
    checked: &dyn Fn(),
) -> Route {
    // [S6] The kind of the link into each node: the one the search took and priced (`Path::kinds`). One pair of floors may
    // have both a plain Jump and a flown GapJump (#1953); the first link a -> b was taken before, the Jump even where the
    // search priced the flown one.
    let mapdata::Path { nodes, kinds: into, .. } = path;
    debug_assert_eq!(into.len(), nodes.len(), "a path's link kinds, one per floor");
    for k in 1..nodes.len() {
        if let Some((_, first)) = grid.links(nodes[k - 1]).find(|(next, _)| *next == nodes[k])
            && first != into[k]
        {
            log::debug!(
                "nav: route step {} -> {}: searched {:?}, first link {:?}",
                nodes[k - 1],
                nodes[k],
                into[k],
                first
            );
        }
    }
    // O(N) prefix sums over the path's floors and steps: O(1) `low`, `risky`, and fast-path guards for `room` / `crouch_link`.
    let n_nodes = nodes.len();
    let mut low_node_prefix = Vec::with_capacity(n_nodes + 1);
    low_node_prefix.push(0u32);
    let mut tight_wall_prefix = Vec::with_capacity(n_nodes + 1);
    tight_wall_prefix.push(0u32);
    let mut crouch_link_prefix = Vec::with_capacity(n_nodes);
    let mut step_y_prefix = Vec::with_capacity(n_nodes);
    let pull_walk = grid.pull_walk();
    let mut prev_y = 0.0f32;
    for (k, &n) in nodes.iter().enumerate() {
        let low_n = u32::from(!grid.can_stand(n));
        low_node_prefix.push(low_node_prefix[k] + low_n);
        let tight = if pull_walk {
            u32::from(grid.wall_clearance(n).is_none_or(|c| c < crate::v026g::bots::tuning::PULL_HOLD_M))
        } else {
            0
        };
        tight_wall_prefix.push(tight_wall_prefix[k] + tight);
        let y = grid.position(n).y;
        if k == 0 {
            crouch_link_prefix.push(0u32);
            step_y_prefix.push(0u32);
        } else {
            crouch_link_prefix.push(crouch_link_prefix[k - 1] + u32::from(walk_crouched(nodes[k - 1], n)));
            let big_y = if pull_walk { u32::from((y - prev_y).abs() > PULL_WALK_LEVEL_M) } else { 0 };
            step_y_prefix.push(step_y_prefix[k - 1] + big_y);
        }
        prev_y = y;
    }
    // A leg is walked crouched where a floor of its path has no standing room, or a Walk link of its path only a crouching body
    // walks (`WalkGrid::walk_crouched`, [`mapdata::grid::WalkGait::Crouch`]: both floors may have standing room, the client's tick
    // refuses the standing body under a low ceiling between them; nav-team's stalls s5 and s40, #1770).
    let low = |from: usize, to: usize| {
        low_node_prefix[to + 1] > low_node_prefix[from] || crouch_link_prefix[to] > crouch_link_prefix[from]
    };
    // A line pulled straight crosses no lip, and no floor near a fall or
    // a lip ([`WalkGrid::near_fall`], [`WalkGrid::near_lip`]), that the
    // search kept off ([`WalkGrid::is_lip`]): cutting a corner over a
    // ledge's edge is how a bot strays off it (player_bots_stuck.md §8.5).
    // Half the unplanned falls on a route's leg were off such a cut (the
    // fall-class bench, 2026-10-25). A leg to a drop's take-off goes in
    // across the band, as the drop asks.
    // [A333] Likewise a floor nearer a wall than the client's body holds ([`WalkGrid::pull_tight`], the grid's pull hold:
    // `grid.wall_clear_pull`): a leg crosses it only as a floor of the path, so a leg pulled past a wall's corner or along a
    // wall keeps to the cells the search took (the client-tick stand-in stopped at such legs, A333).
    let edge = |n: NodeId| grid.is_lip(n) || grid.near_fall(n) || grid.near_lip(n);
    let on_path = OnPath::new(grid.len(), &nodes);
    let kept_back = |n: NodeId| allowed(n) && (on_path.contains(n) || (!edge(n) && !grid.pull_tight(n)));
    // The edge floors a drop's take-off is walked to over (the take-off,
    // and the edge floors before it to it).
    let mut to_drop = vec![false; nodes.len()];
    for k in (0..nodes.len().saturating_sub(1)).rev() {
        // A gap link's take-off is at an edge too.
        let leaves_edge = matches!(into[k + 1], LinkKind::Drop | LinkKind::GapDrop | LinkKind::GapJump);
        to_drop[k] = edge(nodes[k]) && (leaves_edge || (into[k + 1] == LinkKind::Walk && to_drop[k + 1]));
    }
    let mut unverified_legs: Vec<UnverifiedLeg> = Vec::new();
    let mut leg_paths: Vec<(NodeId, LinkKind)> = Vec::new();
    let mut points = vec![Waypoint {
        at: grid.position(nodes[0]),
        node: nodes[0],
        jump: None,
        low: false,
    }];
    let mut sprint_drops = Vec::new();
    let mut ledge_leads = Vec::new();
    let mut walk_offs = Vec::new();
    let mut ledge_tops = Vec::new();
    // [walk lane] The lane walks the route takes ([`Route::lane_walks`]).
    let mut lanes = Vec::new();
    // The floors of the leg from node `from` to node `to`, by distance
    // along the route (`start` at `from`).
    let mut floors = vec![(0.0, grid.position(nodes[0]).y)];
    let mut start = 0.0;
    // `side_m`: a step across onto a walk lane's line before the leg ([`WalkGrid::walk_lane`]), on the route's distance.
    let mut leg = |from: usize, to: usize, floors: &mut Vec<(f32, f32)>, side_m: f32| {
        start += side_m;
        let (a, b) = (grid.position(nodes[from]), grid.position(nodes[to]));
        let length = a.distance_xz(b);
        let (dx, dz) = if length < 1e-6 {
            (0.0, 0.0)
        } else {
            ((b.x - a.x) / length, (b.z - a.z) / length)
        };
        for k in from + 1..=to {
            let p = grid.position(nodes[k]);
            let along = ((p.x - a.x) * dx + (p.z - a.z) * dz).clamp(0.0, length);
            let last = floors.last().map_or(f32::NAN, |f| f.1);
            if k == to || (p.y - last).abs() >= FLOOR_SAMPLE_M {
                floors.push((start + along, p.y));
            }
        }
        start += length;
    };
    let mut i = 0;
    while i + 1 < nodes.len() {
        // A jump or a drop is taken as it is, corner to corner.
        if into[i + 1] != LinkKind::Walk {
            i += 1;
            points.push(Waypoint {
                at: grid.position(nodes[i]),
                node: nodes[i],
                jump: match into[i] {
                    LinkKind::Jump if grid.position(nodes[i]).y - grid.position(nodes[i - 1]).y > grid.body().max_jump => {
                        Some(Leap::SprintLedge)
                    }
                    LinkKind::Jump => Some(Leap::Ledge),
                    // A gap or rim link: pressed as the grid flew it ([`Leap::of_link`]), or walked off with no key (a plain
                    // leg the body falls along).
                    kind if kind.is_off_mesh() => grid.off_link(nodes[i - 1], nodes[i]).and_then(|l| Leap::of_link(&l)),
                    _ => None,
                },
                low: low(i - 1, i),
            });
            if into[i] == LinkKind::Jump
                && let Some(lead) = grid.press_lead(nodes[i - 1], nodes[i])
            {
                let least = grid.press_least(nodes[i - 1], nodes[i]).unwrap_or(0.0);
                ledge_leads.push((grid.position(nodes[i]), lead, least));
            }
            if into[i] == LinkKind::Jump {
                ledge_tops.push((grid.position(nodes[i]), top_depth(grid, nodes[i - 1], nodes[i])));
            }
            if into[i] == LinkKind::Drop {
                sprint_drops.push((grid.position(nodes[i]), grid.drop_harmless_at(nodes[i - 1], nodes[i], SPRINT_FLIGHT_MPS)));
                // [F2/F3] Its let-go, as the grid proves the drop's landing.
                walk_offs.push(WalkOffRelease {
                    take_off: grid.position(nodes[i - 1]),
                    landing: grid.position(nodes[i]),
                    let_go: LetGo::Standing,
                    crouched: false,
                    line: DropLine::ToLanding,
                });
            } else if grid.body().walk_off_lips
                && into[i] == LinkKind::GapDrop
                && let Some(link) = grid.off_link(nodes[i - 1], nodes[i])
                && link.press.is_walk_off()
            {
                // A drop walked off the edge: made only where the body lands on one level at every walk-off speed, a
                // sprint's included (`gap::WALK_OFF_SPEEDS`), so it is harmless at a sprint. It is the route's own
                // fall: the lip guard (its take-off is a lip) lets the body over the edge. Only with `grid.walk_off_lips`:
                // without it the take-off is no lip and nothing brakes the body there.
                // [taught presses] A crouched walk-off (`Takeoff::WalkOffCrouched`) lands only as the builder flew it, crouched
                // at the crouch speed (`drop_check::walk_off_rest` with the crouch key held from the take-off floor, through the
                // fall and the rest): the crouch held on its leg and through its let-go ([`WalkOffRelease::crouched`]); no sprint.
                let crouched = link.press.walks_off_crouched();
                sprint_drops.push((grid.position(nodes[i]), !crouched));
                // The flight starts crouched on the take-off floor's centre: the drop's leg is low, so both walks crouch (and
                // let the sprint go) from `motor::LOW_AHEAD_M` before the take-off; the client's capsule crouches on the key's
                // tick (`setup_crouch_state` 0x7F1A0, `controller::tick` `set_crouched`).
                if crouched && let Some(point) = points.last_mut() {
                    point.low = true;
                }
                walk_offs.push(WalkOffRelease {
                    take_off: grid.position(nodes[i - 1]),
                    landing: grid.position(nodes[i]),
                    let_go: LetGo::Standing,
                    crouched,
                    line: DropLine::of_link(&link),
                });
            } else if into[i] == LinkKind::GapDrop
                && let Some(link) = grid.off_link(nodes[i - 1], nodes[i])
                && let mapdata::grid::gap::Takeoff::Release { at, crouched } = link.press
            {
                // [A1b] A drop walked off at release: a planned drop the lip guard lets the body over, never sprinted into (the
                // release is the walk's), and its release for the motor.
                let (take_off, landing) = (grid.position(nodes[i - 1]), grid.position(nodes[i]));
                sprint_drops.push((landing, false));
                walk_offs.push(WalkOffRelease { take_off, landing, let_go: LetGo::At(at.metres()), crouched, line: DropLine::of_link(&link) });
            }
            leg(i - 1, i, &mut floors, 0.0);
            continue;
        }
        let mut j = i + 1;
        // A line pulled straight crosses a floor a standing body does not fit under only where the path's own floors of that
        // leg do: the leg is then marked low from them ([`Waypoint::low`]) and walked crouched. A line cut under a low ceiling
        // the search went round was marked standing, and the motor walked it standing into the ceiling (nav-team's stall s5,
        // Cologne: 725 of 164,001 legs not marked low crossed such a floor, the census
        // `pulled_legs_under_low_ceilings_on_a_real_map`).
        let room = |n: NodeId, upto: usize| {
            grid.can_stand(n) || (low_node_prefix[upto + 1] > low_node_prefix[i] && nodes[i..=upto].contains(&n))
        };
        // Likewise a Walk link only a crouching body walks: the line crosses one only where the path's own links of the leg do.
        // `walks_straight` asks for the floors in the line's order, so the floor before is the link's start.
        let crouch_link = |a: NodeId, b: NodeId, upto: usize| {
            walk_crouched(a, b)
                && (crouch_link_prefix[upto] == crouch_link_prefix[i] || !nodes[i..=upto].windows(2).any(|w| w[0] == a && w[1] == b))
        };
        // [A334] O(1) prefix-sum check: whether `nodes[i..=j]` includes a step over `PULL_WALK_LEVEL_M` or a tight-wall floor.
        let risky = |i: usize, j: usize| step_y_prefix[j] > step_y_prefix[i] || tight_wall_prefix[j + 1] > tight_wall_prefix[i];
        // A risky leg longer than [`PULL_WALK_LEG_M`] is first shortened to it (no walk): one walk test is then a bounded
        // number of client ticks, and a failed leg a bounded number of tests (the CPU spikes of long legs).
        let long = |i: usize, j: usize| grid.position(nodes[i]).distance_xz(grid.position(nodes[j])) > PULL_WALK_LEG_M;
        while j + 1 < nodes.len()
            && into[j + 1] == LinkKind::Walk
            && !(pull_walk && risky(i, j + 1) && long(i, j + 1))
            && {
                checked();
                let (before, crouch_end) = (std::cell::Cell::new(nodes[i]), std::cell::Cell::new(false));
                let line = |n: NodeId| {
                    let a = before.replace(n);
                    let crouch = crouch_link(a, n, j + 1);
                    // The walk takes the end floor whatever `allowed` says: a crouch link into it is refused here (`line` is asked first, so
                    // it sees every floor in order).
                    crouch_end.set(crouch_end.get() || (crouch && n == nodes[j + 1]));
                    room(n, j + 1) && !crouch && !shut_step(a, n)
                };
                let walks = if to_drop[j + 1] {
                    straight_where(grid, nodes[i], nodes[j + 1], |n| line(n) && allowed(n))
                } else {
                    straight_where(grid, nodes[i], nodes[j + 1], |n| line(n) && kept_back(n))
                };
                walks && !crouch_end.get()
            }
        {
            j += 1;
        }
        // [A334] A leg the client's walk tick does not walk is pulled back, a floor at a time, to one it walks or to the next
        // floor of the path (a grid link): `grid.pull_walk`, the grid's extra ([`WalkGrid::pull_walk_verdict`]). With the
        // client-tick stand-in 93 % of the routes stuck were on pulled legs over several cells (fx-zones' route-stuck table).
        // [pull unknown] A leg the budget left unwalked ([`PullWalk::Unknown`]) is kept straight and unverified
        // ([`UnverifiedLeg`]): it is tested before the body walks it ([`Route::verify_ahead`]), not pulled back a floor at a time.
        let leg_idx = points.len();
        let mut unknown = false;
        while j > i + 1 && pull_walk && risky(i, j) {
            if long(i, j) {
                j -= 1;
                continue;
            }
            match verdict(leg_idx, nodes[i], nodes[j]) {
                PullWalk::Walks => break,
                PullWalk::Fails => j -= 1,
                PullWalk::Unknown => {
                    unknown = true;
                    break;
                }
            }
        }
        let from = i;
        i = j;
        // [walk lane] A Walk link the client's walk tick makes only from a side line of the walk check
        // ([`WalkGrid::walk_lane`]; a straight line stops at its foot, [`WalkGrid::climbed_not_walked`]) is walked on that
        // line: from its start beside the foot to its end beside the top. batt-m3's floor 421325 up to 421323: bots walking
        // the centre line pushed under the riser at 0 m/s.
        if j == from + 1
            && let Some(lane) = grid.walk_lane(nodes[from], nodes[j])
        {
            let (start_at, end_at) = lane.line(grid.position(nodes[from]), grid.position(nodes[j]));
            let before = points.last().map_or(start_at, |p| p.at);
            points.push(Waypoint { at: start_at, node: nodes[from], jump: None, low: low(from, j) });
            points.push(Waypoint { at: end_at, node: nodes[j], jump: None, low: low(from, j) });
            lanes.push((nodes[from], nodes[j], lane));
            // The side step onto the line: the floors' distances along the route stay those of its points.
            leg(from, i, &mut floors, before.distance_xz(start_at));
            continue;
        }
        points.push(Waypoint {
            at: grid.position(nodes[i]),
            node: nodes[i],
            jump: None,
            low: low(from, i),
        });
        if unknown {
            PULL_WALK_UNKNOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            unverified::kept();
            let first = leg_paths.len() as u32;
            // The first floor's link in is the leg's start: a Walk, as a path's start is.
            leg_paths.extend(nodes[from..=i].iter().zip(&into[from..=i]).enumerate().map(|(k, (&n, &kind))| (n, if k == 0 { LinkKind::Walk } else { kind })));
            unverified_legs.push(UnverifiedLeg { a: nodes[from], b: nodes[i], to: points.len() - 1, floors: (first, (i + 1 - from) as u32) });
        }
        leg(from, i, &mut floors, 0.0);
    }
    let mut route = Route::with_floors(points, floors);
    route.unverified = unverified_legs;
    route.leg_paths = leg_paths;
    route.sprint_drops = sprint_drops;
    route.ledge_leads = ledge_leads;
    route.walk_offs = walk_offs;
    route.ledge_tops = ledge_tops;
    route.lane_walks = lanes;
    // [S1] And the tops of its sprint climbs (`mapdata::grid::gap::Takeoff::Climb`): a sprinting body climbs an edge to 1.15 m
    // with no jump, so the riser's way (sprint into it) is the client's for both.
    let climb = |i: usize| {
        if !into[i].is_off_mesh() {
            return None;
        }
        grid.off_link(nodes[i - 1], nodes[i]).filter(|l| l.press == mapdata::grid::gap::Takeoff::Climb)
    };
    route.risers = (1..nodes.len())
        .filter(|&i| {
            (into[i] == LinkKind::Walk && grid.link_gait(nodes[i - 1], nodes[i]) == Some(mapdata::grid::WalkGait::SprintOrJump))
                || climb(i).is_some()
        })
        .map(|i| RiserUp {
            top: grid.position(nodes[i]),
            take_off: grid.position(nodes[i - 1]),
            // [S1] A sprint climb is sprinted into; [S6] a body that may not sprint plays its walking press
            // ([`RiserPress::of_climb`]), else it is counted as a riser with no press.
            press: match climb(i) {
                Some(link) => RiserPress::of_climb(&link),
                None => RiserPress::of(grid.riser(nodes[i - 1], nodes[i])),
            },
        })
        .collect();
    // [S7] Its crouched climbs, for the log.
    route.crouch_climbs = (1..nodes.len())
        .filter(|&i| {
            into[i] == LinkKind::Walk
                && walk_crouched(nodes[i - 1], nodes[i])
                && grid.position(nodes[i]).y - grid.position(nodes[i - 1]).y > mapdata::grid::controlled::CUT_RISE_M
        })
        .map(|i| (grid.position(nodes[i - 1]), grid.position(nodes[i])))
        .collect();
    route.planned = true;
    route
}

/// How deep the top of the jump link `a` to `b` is past its face, metres, along the jump: the floors walked on past `b`
/// in the jump's direction, each a Walk link (up to [`TOP_DEPTH_MAX_M`]), and the half cell from the face to `b`'s
/// centre. The sprint lift needs a top this deep to carry the body up ([`motor::LIFT_TOP_M`]).
pub(crate) fn top_depth(grid: &WalkGrid, a: NodeId, b: NodeId) -> f32 {
    let (pa, pb) = (grid.position(a), grid.position(b));
    let across = pa.distance_xz(pb);
    if across < 1e-3 {
        return 0.0;
    }
    let (ux, uz) = ((pb.x - pa.x) / across, (pb.z - pa.z) / across);
    let (mut at, mut run) = (b, 0.0f32);
    while run < TOP_DEPTH_MAX_M {
        let here = grid.position(at);
        let next = grid.links(at).find(|&(n, kind)| {
            let p = grid.position(n);
            let len = here.distance_xz(p);
            kind == LinkKind::Walk && len > 1e-3 && ((p.x - here.x) * ux + (p.z - here.z) * uz) / len > 0.99
        });
        let Some((n, _)) = next else { break };
        run += here.distance_xz(grid.position(n));
        at = n;
    }
    run + 0.5 * grid.cell_size()
}

/// [A334] A step between two path floors over this, metres, makes a pulled leg one the client's walk tick checks
/// ([`WalkGrid::pull_walk_verdict`]): under it the floors are level (a cell's own floor reads within a few centimetres).
const PULL_WALK_LEVEL_M: f32 = 0.1;

/// [A334] A risky pulled leg is at most this long, metres: Detour's crowd checks a path's visibility only this near
/// (`pathOptimizationRange`, "often agent radius x 30"; the stand radius 0.38 m x 30).
const PULL_WALK_LEG_M: f32 = 0.38 * 30.0;

/// [A334] The client walk ticks the pulled legs' walk tests may run in one bots' poll, all bots of the match together
/// (`mapdata::grid::controlled::set_pull_walk_budget`, from [`super::Bots::poll_budgets`]): a leg past it is not walked
/// this poll (as with the switch off) and a later pull walks it. A walk starts while any is left, so a poll runs one walk
/// over at most (a leg of [`PULL_WALK_LEG_M`]: 68 ticks). Measured (8v8, 16 matches): the worst poll 126 ms against
/// 140 ms with the switch off, bots +9.8 %; at 120 ticks +21 %; unbounded a single pull ran 346 walks (13 s).
pub(crate) const PULL_WALK_TICKS_A_POLL: u32 = 40;

/// The top of a jump link is measured to this depth at most, metres.
const TOP_DEPTH_MAX_M: f32 = 3.5;

/// Whether a body walks from `a` to `b` in a straight line: every half
/// cell of the line is on a floor walked to from the one before (no jump,
/// no drop), and the line stays within a step's height of the floors.
pub fn straight(grid: &WalkGrid, a: NodeId, b: NodeId) -> bool {
    straight_where(grid, a, b, |_| true)
}

/// [`straight`] over allowed floors only.
pub fn straight_where(
    grid: &WalkGrid,
    a: NodeId,
    b: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> bool {
    grid.walks_straight(a, b, MAX_STRAIGHT_M, allowed)
}

/// [`straight_where`] as it was before [`WalkGrid::walks_straight`]: the
/// floors' places looked up at every step. Kept to prove the new one gives
/// the same answers.
#[cfg(test)]
fn straight_by_places(
    grid: &WalkGrid,
    a: NodeId,
    b: NodeId,
    allowed: impl Fn(NodeId) -> bool,
) -> bool {
    let (from, to) = (grid.position(a), grid.position(b));
    let length = from.distance_xz(to);
    if length > MAX_STRAIGHT_M {
        return false;
    }
    let half = grid.cell_size() * 0.5;
    let steps = ((length / half).ceil() as usize).max(1);
    let mut node = a;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let point = Vec3::new(
            from.x + (to.x - from.x) * t,
            0.0,
            from.z + (to.z - from.z) * t,
        );
        let within = |n: NodeId| {
            let p = grid.position(n);
            (p.x - point.x).abs() <= half + 1e-4 && (p.z - point.z).abs() <= half + 1e-4
        };
        if within(node) {
            continue;
        }
        match grid
            .links(node)
            .filter(|(_, kind)| *kind == LinkKind::Walk)
            .map(|(next, _)| next)
            .find(|&next| within(next))
        {
            Some(next) if allowed(next) || next == b => node = next,
            _ => return false,
        }
    }
    node == b
}

impl Route {
    /// A route by its corners, each leg as high as the line between its
    /// ends.
    pub fn new(points: Vec<Waypoint>) -> Self {
        let mut route = Self::with_floors(points, Vec::new());
        route.floors = route
            .points
            .iter()
            .zip(&route.along)
            .map(|(point, &along)| (along, point.at.y))
            .collect();
        route
    }

    /// The floors' heights of this route with the distance to each of its points now `new_at` (one for each point): the
    /// distances along a leg are scaled to the leg's new length.
    fn rescaled_floors(&self, new_at: &[f32]) -> Vec<(f32, f32)> {
        let n = self.points.len();
        self.floors
            .iter()
            .map(|&(d, y)| {
                let k = self.along.partition_point(|&a| a < d);
                if k == 0 {
                    return (d, y);
                }
                if k >= n {
                    return (new_at[n - 1] + (d - self.along[n - 1]), y);
                }
                let old_len = self.along[k] - self.along[k - 1];
                let new_len = new_at[k] - new_at[k - 1];
                let scale = if old_len > 1e-6 { new_len / old_len } else { 1.0 };
                (new_at[k - 1] + (d - self.along[k - 1]) * scale, y)
            })
            .collect()
    }

    /// This route with the middle of each doorway it crosses as a corner and a gate (`doors::centre_of`, [`Route::gate_within`]):
    /// a walked leg that crosses a doorway gets a corner at its middle, kept where both new legs are straight walks over the
    /// floors. The floors' heights keep their places along the legs. Legs of a jump, a drop or under a low floor are left as
    /// they are.
    pub fn door_centred(self, grid: &WalkGrid) -> Self {
        let n = self.points.len();
        if n < 2 {
            return self;
        }
        let mut points: Vec<Waypoint> = Vec::with_capacity(n + 2);
        // Per old leg (the one into point k): the corner put in it, if any.
        let mut corner: Vec<Option<Vec3>> = vec![None; n];
        for k in 0..n {
            if k > 0 {
                let (a, b) = (self.points[k - 1], self.points[k]);
                // [walk lane] Not on a lane walk's legs (its side step, its line): the line is the walk check's own.
                let lane_leg = self.lane_walks.iter().any(|&(foot, top, _)| a.node == foot && (b.node == top || b.node == foot));
                if b.jump.is_none() && !b.low && b.at.y - a.at.y > -DROP_LINK_MIN_M
                    && !lane_leg
                    && let Some(c) = super::doors::centre_of(grid, a.at, b.at)
                    && let Some(node) = grid.locate(c, 0.3)
                    && straight(grid, a.node, node)
                    && straight(grid, node, b.node)
                {
                    points.push(Waypoint { at: c, node, jump: None, low: false });
                    corner[k] = Some(c);
                }
            }
            points.push(self.points[k]);
        }
        if corner.iter().all(Option::is_none) {
            return self;
        }
        let mut new_at = Vec::with_capacity(n);
        let mut total = 0.0f32;
        for k in 0..n {
            if k > 0 {
                let (a, b) = (self.points[k - 1].at, self.points[k].at);
                total += corner[k].map_or(a.distance_xz(b), |c| a.distance_xz(c) + c.distance_xz(b));
            }
            new_at.push(total);
        }
        let floors = self.rescaled_floors(&new_at);
        let Self {
            sprint_drops, ledge_leads, ledge_tops, mut gates, risers, crouch_climbs, planned, below_walk_m, past_drop, walk_offs, lane_walks, unverified, leg_paths, ..
        } = self;
        gates.extend(corner.iter().flatten());
        // [pull unknown] The unverified legs end at the same waypoints, now after the gates put in before them. A gate put in on
        // such a leg splits it: the leg is still tested by its own floors (`a`, `b`) before the body walks to its end, and laid
        // again from them ([`Route::relaid_leg`] finds its start by its first floor).
        let shift = |to: usize| to + corner[..=to].iter().filter(|c| c.is_some()).count();
        let mut route = Self::with_floors(points, floors);
        route.unverified = unverified.into_iter().map(|leg| UnverifiedLeg { to: shift(leg.to), ..leg }).collect();
        route.leg_paths = leg_paths;
        unverified::carried_gates(route.unverified.len());
        route.walk_offs = walk_offs;
        route.lane_walks = lane_walks;
        route.sprint_drops = sprint_drops;
        route.ledge_leads = ledge_leads;
        route.ledge_tops = ledge_tops;
        route.gates = gates;
        route.risers = risers;
        route.crouch_climbs = crouch_climbs;
        route.planned = planned;
        route.below_walk_m = below_walk_m;
        route.past_drop = past_drop;
        route
    }

    /// This route with a jump from its end onto `to` (on floor `node`): a
    /// way out of a pocket, which no link of the grid makes
    /// (`escape.rs`). The floors along it are kept; the jump's leg is as
    /// high as the line between its ends. A rise over `max_jump` (the grid body's standing jump) is a sprint jump,
    /// labelled as the planner labels a jump link ([`Leap::SprintLedge`]).
    pub fn then_jump(self, to: Vec3, node: NodeId, max_jump: f32) -> Self {
        let Self {
            mut points,
            mut floors,
            along,
            planned,
            sprint_drops,
            ledge_leads,
            ledge_tops,
            gates,
            risers,
            crouch_climbs,
            walk_offs,
            lane_walks,
            unverified,
            leg_paths,
            ..
        } = self;
        // A planned walk has its start at least (an escape's walk to an
        // exit's floor it stands on is that floor alone).
        debug_assert!(!points.is_empty(), "a jump after an empty route");
        let Some(&last) = points.last() else {
            return Self::new(Vec::new());
        };
        let along = along.last().copied().unwrap_or(0.0);
        points.push(Waypoint {
            at: to,
            node,
            jump: Some(if to.y - last.at.y > max_jump { Leap::SprintLedge } else { Leap::Ledge }),
            low: false,
        });
        floors.push((along + last.at.distance_xz(to), to.y));
        let mut route = Self::with_floors(points, floors);
        // [pull unknown] The jump goes after the last point: the unverified legs keep their waypoints.
        unverified::carried_jump_stand(unverified.len());
        route.unverified = unverified;
        route.leg_paths = leg_paths;
        route.walk_offs = walk_offs;
        route.lane_walks = lane_walks;
        route.sprint_drops = sprint_drops;
        route.ledge_leads = ledge_leads;
        route.ledge_tops = ledge_tops;
        route.gates = gates;
        route.risers = risers;
        route.crouch_climbs = crouch_climbs;
        route.planned = planned;
        route
    }

    /// This route with its stretch from `s0` to `s1` metres along it
    /// replaced by `mid`, a route from the point at `s0` to the point at
    /// `s1` (a local detour round a lane, `threat.rs`). The corners before
    /// `s0` and after `s1` and the floors' heights along them are kept.
    pub fn spliced(&self, s0: f32, s1: f32, mid: &Route) -> Self {
        const EPS: f32 = 0.05;
        let (s0, s1) = (s0.max(0.0), s1.max(s0));
        let before = self.along.partition_point(|&a| a < s0 - EPS);
        let after = self.along.partition_point(|&a| a <= s1 + EPS);
        let mut points: Vec<Waypoint> = self.points[..before].to_vec();
        let first_mid = points.len();
        points.extend(mid.points.iter().copied());
        let first_after = points.len();
        points.extend(self.points[after..].iter().copied());
        let mut route = Self::with_floors(points, Vec::new());
        let mut floors: Vec<(f32, f32)> = self
            .floors
            .iter()
            .copied()
            .filter(|&(a, _)| a < s0 - EPS)
            .collect();
        if let Some(&start) = route.along.get(first_mid) {
            floors.extend(mid.floors.iter().map(|&(a, y)| (start + a, y)));
        }
        if let (Some(&now), Some(&was)) = (route.along.get(first_after), self.along.get(after)) {
            floors.extend(
                self.floors
                    .iter()
                    .filter(|&&(a, _)| a >= self.along[after])
                    .map(|&(a, y)| (a - was + now, y)),
            );
        }
        route.floors = floors;
        route.sprint_drops = self.sprint_drops.iter().chain(&mid.sprint_drops).copied().collect();
        route.ledge_leads = self.ledge_leads.iter().chain(&mid.ledge_leads).copied().collect();
        route.ledge_tops = self.ledge_tops.iter().chain(&mid.ledge_tops).copied().collect();
        route.gates = self.gates.iter().chain(&mid.gates).copied().collect();
        route.risers = self.risers.iter().chain(&mid.risers).copied().collect();
        route.crouch_climbs = self.crouch_climbs.iter().chain(&mid.crouch_climbs).copied().collect();
        route.walk_offs = self.walk_offs.iter().chain(&mid.walk_offs).copied().collect();
        route.lane_walks = self.lane_walks.iter().chain(&mid.lane_walks).copied().collect();
        route.planned = self.planned && mid.planned;
        route.leg_paths = self.leg_paths.iter().chain(&mid.leg_paths).copied().collect();
        route.unverified = self.spliced_legs(before, after, first_mid, first_after, mid);
        route
    }

    /// [pull unknown] The unverified legs of [`Self::spliced`]'s route: its points before `before` kept, `mid`'s from `first_mid`,
    /// its points from `after` on from `first_after`. A leg of this route with both ends kept keeps them; one of `mid` is moved
    /// to its place, its floors after this route's in the new `leg_paths`. A leg of which the splice keeps one end (the leg
    /// into `before`, the leg out of `after - 1`) is still walked in part, from its kept end to `mid`'s end there: it is kept,
    /// tested by its own floors (a straight line that walks walks in part), and laid again from them only when `mid` ends on its
    /// floor there; else it keeps no floors (none to lay again from: the old handling, a plan from the body). The legs within
    /// the replaced stretch go with it.
    fn spliced_legs(&self, before: usize, after: usize, first_mid: usize, first_after: usize, mid: &Route) -> Vec<UnverifiedLeg> {
        let offset = self.leg_paths.len() as u32;
        let (mid_first, mid_last) = (mid.points.first().map(|p| p.node), mid.points.last().map(|p| p.node));
        let mut legs = Vec::with_capacity(self.unverified.len() + mid.unverified.len());
        for &leg in &self.unverified {
            if leg.to < before {
                legs.push(leg);
            } else if leg.to == before && before > 0 && first_mid < first_after {
                // Its start kept, its end now `mid`'s first point.
                let floors = if mid_first == Some(self.points[leg.to].node) { leg.floors } else { (0, 0) };
                legs.push(UnverifiedLeg { to: first_mid, floors, ..leg });
            }
        }
        legs.extend(mid.unverified.iter().map(|m| UnverifiedLeg { to: m.to + first_mid, floors: (m.floors.0 + offset, m.floors.1), ..*m }));
        for &leg in &self.unverified {
            if leg.to > after {
                legs.push(UnverifiedLeg { to: leg.to - after + first_after, ..leg });
            } else if leg.to == after && after > 0 && after < self.points.len() && first_mid < first_after {
                // Its end kept, its start now `mid`'s last point.
                let floors = if mid_last == Some(self.points[after - 1].node) { leg.floors } else { (0, 0) };
                if leg.to == before {
                    // The splice is within this one leg (no point of it replaced): both its pieces are walked, each tested.
                    unverified::kept();
                }
                legs.push(UnverifiedLeg { to: first_after, floors, ..leg });
            }
        }
        let own = legs.len() - mid.unverified.len();
        unverified::carried_splice(legs.len());
        unverified::cut_splice(self.unverified.len().saturating_sub(own));
        legs
    }

    /// Whether a corner reached by a jump lies between `s0` and `s1` metres
    /// along the route.
    pub fn jumps_between(&self, s0: f32, s1: f32) -> bool {
        self.points
            .iter()
            .zip(&self.along)
            .any(|(point, &a)| point.jump.is_some() && a >= s0 && a <= s1)
    }

    /// A route by its corners and the floors' heights along it
    /// ([`Route::floors`]).
    fn with_floors(points: Vec<Waypoint>, floors: Vec<(f32, f32)>) -> Self {
        let mut along = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for (k, point) in points.iter().enumerate() {
            if k > 0 {
                total += points[k - 1].at.distance_xz(point.at);
            }
            along.push(total);
        }
        Self {
            points,
            along,
            floors,
            segment: 0,
            below_walk_m: OFF_WALK_BELOW_M,
            past_drop: PastDrop::Window,
            sprint_drops: Vec::new(),
            ledge_leads: Vec::new(),
            ledge_tops: Vec::new(),
            lane_walks: Vec::new(),
            gates: Vec::new(),
            risers: Vec::new(),
            crouch_climbs: Vec::new(),
            planned: false,
            walk_offs: Vec::new(),
            unverified: Vec::new(),
            leg_paths: Vec::new(),
        }
    }

    /// The route of a body that stands where the grid has no floor (on the top of an object): its own place
    /// first, then the route from the floor it lands on. The first leg is a drop at its start, so the body
    /// walking off the edge is on the route (a body may be [`FALL_BACK_M`] along it above the floor).
    pub fn from_stand(self, feet: Vec3) -> Self {
        let Some(first) = self.points.first().copied() else {
            return self;
        };
        let lead = feet.distance_xz(first.at);
        let mut points = vec![Waypoint { at: feet, ..first }];
        points.extend(self.points);
        let mut floors = vec![(0.0, feet.y)];
        floors.push((1e-3, first.at.y));
        floors.extend(self.floors.into_iter().map(|(along, y)| (along + lead + 1e-3, y)));
        let mut route = Self::with_floors(points, floors);
        route.sprint_drops = self.sprint_drops;
        route.ledge_leads = self.ledge_leads;
        route.ledge_tops = self.ledge_tops;
        route.lane_walks = self.lane_walks;
        route.gates = self.gates;
        route.risers = self.risers;
        route.crouch_climbs = self.crouch_climbs;
        route.walk_offs = self.walk_offs;
        route.planned = self.planned;
        // [pull unknown] The body's own place goes first: the unverified legs end one waypoint later.
        route.unverified = self.unverified.into_iter().map(|leg| UnverifiedLeg { to: leg.to + 1, ..leg }).collect();
        route.leg_paths = self.leg_paths;
        unverified::carried_jump_stand(route.unverified.len());
        route
    }

    /// The distance along the route to the first door gate ([`Route::door_centred`]) that the body at `s` metres along it
    /// has not reached and that is within `ahead` metres of it, if there is one: the walk steers at the gate, not past it,
    /// so the body goes through the middle of the doorway.
    pub fn gate_within(&self, s: f32, ahead: f32) -> Option<f32> {
        self.points
            .iter()
            .zip(&self.along)
            .filter(|(point, a)| **a > s + GATE_REACHED_M && **a <= s + ahead && self.gates.contains(&point.at))
            .map(|(_, &a)| a)
            .next()
    }

    /// [C2 riser] The nearest riser top of the route ([`Route::risers`]) within `within` m (flat) of `feet` that is still
    /// over them by half a metre (not yet climbed).
    pub fn riser_ahead(&self, feet: Vec3, within: f32) -> Option<RiserUp> {
        self.risers
            .iter()
            .filter(|r| r.top.y - feet.y > 0.5 && r.top.distance_xz(feet) <= within)
            .min_by(|a, b| a.top.distance_xz(feet).total_cmp(&b.top.distance_xz(feet)))
            .copied()
    }

    /// [S7] The nearest crouched climb of the route ([`Route::crouch_climbs`]) whose take-off is within `within` m (flat) of
    /// `feet` and whose top is still over them by more than [`mapdata::grid::controlled::CUT_RISE_M`], as (take-off, top).
    pub fn crouch_climb_ahead(&self, feet: Vec3, within: f32) -> Option<(Vec3, Vec3)> {
        self.crouch_climbs
            .iter()
            .filter(|(from, top)| top.y - feet.y > mapdata::grid::controlled::CUT_RISE_M && from.distance_xz(feet) <= within)
            .min_by(|a, b| a.0.distance_xz(feet).total_cmp(&b.0.distance_xz(feet)))
            .copied()
    }

    /// The door gates of this route ([`Route::door_centred`]): the corners put at the middle of a doorway.
    pub fn gates(&self) -> &[Vec3] {
        &self.gates
    }

    /// This route with its corner at `at` a door gate (tests of the walk).
    #[cfg(test)]
    pub fn with_gate(mut self, at: Vec3) -> Self {
        self.gates.push(at);
        self
    }

    /// This route with a riser up (tests of the walk).
    #[cfg(test)]
    pub fn with_riser(mut self, riser: RiserUp) -> Self {
        self.risers.push(riser);
        self
    }

    /// This route's rule for a body under a walked leg ([`OFF_WALK_BELOW_M`]).
    pub fn set_below_walk(&mut self, metres: f32) {
        self.below_walk_m = metres;
    }

    /// Which floors behind a body count for where it is ([`PastDrop`]).
    pub fn set_past_drop(&mut self, past_drop: PastDrop) {
        self.past_drop = past_drop;
    }

    /// Where the floors behind the body at `s` on `segment` that count for it start ([`PastDrop`]): [`FALL_BACK_M`] back,
    /// with [`PastDrop::Landed`] not past the landing of the last drop at or before the segment's start (a waypoint a lip's
    /// height or more under the one before it, reached by no jump).
    fn fall_back_from(&self, segment: usize, s: f32) -> f32 {
        let back = s - FALL_BACK_M;
        match self.past_drop {
            PastDrop::Window => back,
            PastDrop::Landed => (1..=segment)
                .rev()
                .find(|&k| self.points[k].jump.is_none() && self.points[k - 1].at.y - self.points[k].at.y >= mapdata::grid::LIP_DROP_M)
                .map_or(back, |k| back.max(self.along[k])),
        }
    }

    /// The highest floor from `s0` to `s1` metres along the route.
    fn highest_floor(&self, s0: f32, s1: f32) -> f32 {
        let k0 = self.floors.partition_point(|&(along, _)| along <= s0);
        let k1 = self.floors.partition_point(|&(along, _)| along < s1);
        self.floors[k0.min(k1)..k1]
            .iter()
            .map(|&(_, y)| y)
            .fold(self.floor_at(s0).max(self.floor_at(s1)), f32::max)
    }

    /// The point `s` metres along the route at the given height.
    pub fn at(&self, s: f32, height: RouteHeight) -> Vec3 {
        match height {
            RouteHeight::Chord => self.point_at(s),
            RouteHeight::Floor => self.floor_point(s),
        }
    }

    /// A route by its corners over the floors' heights `floors` (distance along it, height), as the planner makes
    /// them: the tests' hump.
    #[cfg(test)]
    pub fn over_floors(points: Vec<Waypoint>, floors: Vec<(f32, f32)>) -> Self {
        Self::with_floors(points, floors)
    }

    /// The point `s` metres along the route on its floor.
    pub fn floor_point(&self, s: f32) -> Vec3 {
        let at = self.point_at(s);
        Vec3::new(at.x, self.floor_at(s), at.z)
    }

    /// Where a body at `feet` fell off the route from, if it did: the
    /// route's floor over it on the segment the body was last on or the
    /// next, more than [`OFF_ROUTE_HEIGHT_M`] over the feet and within
    /// [`FELL_FROM_M`] of them across (the nearest such).
    pub fn fell_from(&self, feet: Vec3) -> Option<Vec3> {
        let last = self.points.len().checked_sub(2)?;
        (self.segment..=(self.segment + 1).min(last))
            .filter_map(|segment| {
                let (a, b) = (self.points[segment].at, self.points[segment + 1].at);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let length2 = dx * dx + dz * dz;
                let t = if length2 < 1e-6 {
                    0.0
                } else {
                    (((feet.x - a.x) * dx + (feet.z - a.z) * dz) / length2).clamp(0.0, 1.0)
                };
                let at = self.floor_point(self.along[segment] + t * length2.sqrt());
                (at.y - feet.y > self.below_m(segment) && at.distance_xz(feet) <= FELL_FROM_M)
                    .then_some(at)
            })
            .min_by(|p, q| p.distance_xz(feet).total_cmp(&q.distance_xz(feet)))
    }

    /// The floor's height `s` metres along the route (on the line between
    /// the heights kept).
    fn floor_at(&self, s: f32) -> f32 {
        let k = self.floors.partition_point(|&(along, _)| along <= s);
        match (self.floors.get(k.wrapping_sub(1)), self.floors.get(k)) {
            (Some(&(a, ya)), Some(&(b, yb))) if b - a > 1e-6 => ya + (yb - ya) * (s - a) / (b - a),
            (Some(&(_, y)), _) | (None, Some(&(_, y))) => y,
            (None, None) => 0.0,
        }
    }

    /// How far under the floor of leg `segment` a body is still on it:
    /// [`Self::below_walk_m`] on a walked leg, [`OFF_ROUTE_HEIGHT_M`] on a jump.
    fn below_m(&self, segment: usize) -> f32 {
        if self.points[segment + 1].jump.is_some() {
            OFF_ROUTE_HEIGHT_M
        } else {
            self.below_walk_m
        }
    }

    pub fn points(&self) -> &[Waypoint] {
        &self.points
    }

    /// [route shut] The jump or drop leg whose flight the point `s` metres along lies in (past its take-off, short of its
    /// landing): its landing's index `k` (`points()[k - 1]` the take-off). A jump leg is one its landing is reached by a
    /// [`Leap`]; a drop leg one [`Self::drop_into`] knows by the links. None on a walked leg.
    pub fn flight_leg(&self, s: f32) -> Option<usize> {
        let k = self.along.partition_point(|&a| a <= s);
        if k == 0 || k >= self.points.len() || s <= self.along[k - 1] {
            return None;
        }
        (self.points[k].jump.is_some() || self.drop_into(k, DropTruth::Links).is_some()).then_some(k)
    }

    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    pub fn end(&self) -> Vec3 {
        self.points.last().map_or(Vec3::ZERO, |point| point.at)
    }

    /// How far along the route the body at `feet` is, and how far it is
    /// off the route (both on the ground plane). The body is looked for on
    /// the segment it was last on and the next few, never behind: a route
    /// that passes the same place twice is followed in order. A segment
    /// whose floor where the body is along it is more than
    /// [`OFF_ROUTE_HEIGHT_M`] above the feet is not where the body is (a
    /// walkway over the floor it fell to), nor one that far under the feet
    /// and under every floor of the route [`FALL_BACK_M`] back (a body
    /// falling down the route's own drop is on it); with none left it is
    /// off the route (infinitely far).
    pub fn progress(&mut self, feet: Vec3) -> (f32, f32) {
        let (s, off, segment) = self.progress_at(feet);
        self.segment = segment;
        (s, off)
    }

    /// [`Self::progress`] without advancing the route's segment cursor: avoids cloning the route for
    /// read-only progress checks.
    pub fn progress_readonly(&self, feet: Vec3) -> (f32, f32) {
        let (s, off, _) = self.progress_at(feet);
        (s, off)
    }

    fn progress_at(&self, feet: Vec3) -> (f32, f32, usize) {
        if self.points.len() < 2 {
            return (0.0, self.end().distance_xz(feet), self.segment);
        }
        let last = self.points.len() - 2;
        let mut best = (f32::INFINITY, self.segment, 0.0);
        #[cfg(test)]
        let mut only_new_rule = false;
        for segment in self.segment..=(self.segment + 3).min(last) {
            let (a, b) = (self.points[segment].at, self.points[segment + 1].at);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let length2 = dx * dx + dz * dz;
            let t = if length2 < 1e-6 {
                0.0
            } else {
                (((feet.x - a.x) * dx + (feet.z - a.z) * dz) / length2).clamp(0.0, 1.0)
            };
            let s = self.along[segment] + t * length2.sqrt();
            let above = |from: f32| feet.y > self.highest_floor(from, s) + OFF_ROUTE_HEIGHT_M;
            #[cfg(test)]
            if self.past_drop == PastDrop::Landed
                && feet.y >= self.floor_at(s) - self.below_m(segment)
                && !above(s - FALL_BACK_M)
                && above(self.fall_back_from(segment, s))
            {
                past_drop::count();
            }
            if feet.y < self.floor_at(s) - self.below_m(segment) || above(self.fall_back_from(segment, s)) {
                #[cfg(test)]
                if feet.y >= self.floor_at(s) - OFF_ROUTE_HEIGHT_M
                    && feet.y <= self.highest_floor(s - FALL_BACK_M, s) + OFF_ROUTE_HEIGHT_M
                {
                    only_new_rule = true;
                }
                continue;
            }
            let (px, pz) = (a.x + dx * t, a.z + dz * t);
            let off = ((feet.x - px).powi(2) + (feet.z - pz).powi(2)).sqrt();
            if off < best.0 - 1e-3 {
                best = (off, segment, t * length2.sqrt());
            }
        }
        #[cfg(test)]
        if best.0.is_infinite() && only_new_rule {
            below_walk::count();
        }
        (self.along[best.1] + best.2, best.0, best.1)
    }

    /// How far along the route the body was last found: the start of its segment ([`Self::progress`]), metres.
    pub fn walked(&self) -> f32 {
        self.along.get(self.segment).copied().unwrap_or(0.0)
    }

    /// The point `s` metres along the route (the end past it).
    pub fn point_at(&self, s: f32) -> Vec3 {
        if s <= 0.0 || self.points.len() < 2 {
            return self.points.first().map_or(Vec3::ZERO, |point| point.at);
        }
        let k = self.along.partition_point(|&a| a <= s);
        if k >= self.points.len() {
            return self.end();
        }
        let (a, b) = (self.points[k - 1].at, self.points[k].at);
        let span = self.along[k] - self.along[k - 1];
        let t = if span < 1e-6 {
            1.0
        } else {
            (s - self.along[k - 1]) / span
        };
        a + (b - a) * t
    }

    /// Whether the route's next point is a lip's height ([`mapdata::grid::LIP_DROP_M`]) or more under `feet`: the body
    /// has a drop down ahead of it (the route's own, or one the route was planned past from a reckoning already down).
    pub fn heads_down_from(&self, feet: Vec3) -> bool {
        self.points.get(self.segment + 1).is_some_and(|next| feet.y - next.at.y >= mapdata::grid::LIP_DROP_M)
    }

    /// From `s` on: the distance to the next corner that turns by more than
    /// `angle` radians (or to the end), and that corner's waypoint index.
    pub fn straight_ahead(&self, s: f32, angle: f32) -> (f32, Option<usize>) {
        let first = self.along.partition_point(|&a| a <= s);
        for k in first..self.points.len().saturating_sub(1) {
            if self.points[k + 1].jump.is_some() || self.turn_at(k) > angle {
                return (self.along[k] - s, Some(k));
            }
        }
        ((self.length() - s).max(0.0), None)
    }

    /// From `s` on: the distance to the next corner whose turn through `merge_m` ([`Route::turn_through`]) is more than
    /// `angle` radians, or that leads to a jump (or to the end), and that corner's waypoint index (`Feel::sprint_turns`).
    pub fn sharp_ahead(&self, s: f32, angle: f32, merge_m: f32) -> (f32, Option<usize>) {
        let first = self.along.partition_point(|&a| a <= s);
        for k in first..self.points.len().saturating_sub(1) {
            if self.points[k + 1].jump.is_some() || self.turn_through(k, merge_m) > angle {
                return (self.along[k] - s, Some(k));
            }
        }
        ((self.length() - s).max(0.0), None)
    }

    /// How far the way turns at waypoint `k`, radians: the most any leg starting within `merge_m` metres after it turns
    /// from the leg into it, so corners that close together (a doorway's centre and the corner after it) are one turn.
    /// [`Route::turn_at`] for the corner alone.
    pub fn turn_through(&self, k: usize, merge_m: f32) -> f32 {
        if k == 0 || k + 1 >= self.points.len() {
            return 0.0;
        }
        let (a, b) = (self.points[k - 1].at, self.points[k].at);
        let (ux, uz) = (b.x - a.x, b.z - a.z);
        let nu = (ux * ux + uz * uz).sqrt();
        if nu < 1e-4 {
            return self.turn_at(k);
        }
        let mut most = 0.0f32;
        for j in k..self.points.len() - 1 {
            if j > k && self.along[j] - self.along[k] > merge_m {
                break;
            }
            let (c, d) = (self.points[j].at, self.points[j + 1].at);
            let (vx, vz) = (d.x - c.x, d.z - c.z);
            let nv = (vx * vx + vz * vz).sqrt();
            if nv >= 1e-4 {
                most = most.max(((ux * vx + uz * vz) / (nu * nv)).clamp(-1.0, 1.0).acos());
            }
        }
        most
    }

    /// The body is looked for from segment `segment` again (never later than
    /// it was): a world showed it still under the jump that segment leads
    /// up, which the reckoning had it up ([`Route::progress`] never goes
    /// back by itself).
    pub fn back_to(&mut self, segment: usize) {
        self.segment = self.segment.min(segment);
    }

    /// The segment the body was last found on ([`Route::progress`]).
    pub fn segment(&self) -> usize {
        self.segment
    }

    /// [gave-up fall] Whether `end` is on the route's way ahead: within `line_m` across the route
    /// within `ahead_m` forward of `feet` starting at leg `from` (clamping the final leg at `ahead_m`),
    /// and no more than `drop` under that leg's height there (a floor the route walks to, not one under it).
    pub fn ends_on_way(&self, from: usize, feet: Vec3, end: Vec3, ahead_m: f32, line_m: f32, drop: f32) -> bool {
        let last = self.points.len().saturating_sub(1);
        let mut walked = 0.0f32;
        for k in from..last {
            let (mut a, b) = (self.points[k].at, self.points[k + 1].at);
            if k == from {
                let (dx0, dz0) = (b.x - a.x, b.z - a.z);
                let l2 = dx0 * dx0 + dz0 * dz0;
                if l2 >= 1e-6 {
                    let t0 = (((feet.x - a.x) * dx0 + (feet.z - a.z) * dz0) / l2).clamp(0.0, 1.0);
                    a = Vec3::new(a.x + dx0 * t0, a.y + (b.y - a.y) * t0, a.z + dz0 * t0);
                }
            }
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let len = dx.hypot(dz);
            let rem = ahead_m - walked;
            if k > from && rem <= 0.0 {
                break;
            }
            let max_t = if len < 1e-3 { 1.0 } else { (rem / len).clamp(0.0, 1.0) };
            let length2 = dx * dx + dz * dz;
            let t = if length2 < 1e-6 {
                0.0
            } else {
                (((end.x - a.x) * dx + (end.z - a.z) * dz) / length2).clamp(0.0, max_t)
            };
            let across = (end.x - a.x - dx * t).hypot(end.z - a.z - dz * t);
            if across <= line_m && end.y >= a.y + (b.y - a.y) * t - drop {
                return true;
            }
            walked += len;
        }
        false
    }

    /// [pull unknown] The legs kept straight with no walk test yet ([`UnverifiedLeg`]).
    pub fn unverified(&self) -> &[UnverifiedLeg] {
        &self.unverified
    }

    /// [pull unknown] This route with its failing unverified leg `leg` laid again from the search's own floors between its ends
    /// ([`Self::leg_paths`]), pulled by `verdict` with the leg's own straight line failing, in place of the leg: the points
    /// before the leg's start and after its end are kept, the unverified legs before it as they are, those after it moved by
    /// the points put in, and the relaid stretch's own unverified legs added. From the leg's floor nearest `feet` when the body
    /// is more than [`RELAY_FROM_BODY_M`] along the leg. None when the leg kept no floors or the relaid stretch is no way (fewer
    /// than two points).
    pub fn relaid_leg(&self, leg: UnverifiedLeg, grid: &WalkGrid, feet: Vec3, verdict: &dyn Fn(NodeId, NodeId) -> PullWalk) -> Option<Self> {
        let (first, count) = (leg.floors.0 as usize, leg.floors.1 as usize);
        if count < 2 || first + count > self.leg_paths.len() || leg.to >= self.points.len() {
            return None;
        }
        let floors = &self.leg_paths[first..first + count];
        // The leg's start: the last waypoint before its end on its first floor (a wall-clear corner may split the leg).
        let start = (0..leg.to).rev().find(|&k| self.points[k].node == leg.a).unwrap_or(leg.to - 1);
        let (pa, pb) = (self.points[start].at, self.points[leg.to].at);
        let way = Vec3::new(pb.x - pa.x, 0.0, pb.z - pa.z);
        let length = way.length();
        let along = if length > 1e-4 { ((feet.x - pa.x) * way.x + (feet.z - pa.z) * way.z) / length } else { 0.0 };
        // Past RELAY_FROM_BODY_M along it: from the leg's floor nearest the feet.
        let from = if along > RELAY_FROM_BODY_M {
            (0..count - 1).min_by(|&i, &j| grid.position(floors[i].0).distance_xz(feet).total_cmp(&grid.position(floors[j].0).distance_xz(feet))).unwrap_or(0)
        } else {
            0
        };
        let floors = &floors[from..];
        let path = mapdata::Path { nodes: floors.iter().map(|f| f.0).collect(), kinds: floors.iter().enumerate().map(|(k, f)| if k == 0 { LinkKind::Walk } else { f.1 }).collect(), cost: 0.0 };
        let bad = (leg.a, leg.b);
        let first_bad = (floors[0].0, leg.b);
        // Never splice another UnverifiedLeg back into a stretch that just failed verification:
        // when the poll's walk budget is spent (`PullWalk::Unknown`), treat risky straight pulls
        // as failing so `pull_straight` falls back to cached verified pulls or the proven A* grid
        // corridor links instead of looping 1 cell per poll.
        let mid = pull_straight(
            grid,
            path,
            |_| true,
            &|a, b| grid.walk_crouched(a, b),
            &|a, b| {
                if (a, b) == bad || (a, b) == first_bad {
                    PullWalk::Fails
                } else {
                    match verdict(a, b) {
                        PullWalk::Walks => PullWalk::Walks,
                        PullWalk::Fails | PullWalk::Unknown => PullWalk::Fails,
                    }
                }
            },
            &|_, _| false,
            &|| {},
        );
        if mid.points.len() < 2 {
            return None;
        }
        log::debug!(
            "nav: relaid_leg {:?}->{:?} from={} floors={} -> points={} unverified={}",
            leg.a,
            leg.b,
            from,
            floors.len(),
            mid.points.len(),
            mid.unverified.len()
        );
        let (s0, s1) = (self.along[start], self.along[leg.to]);
        // Spliced: the points before `start`, then mid's, then the ones after `leg.to`; the unverified legs before it kept, those
        // after it moved by the points put in, the relaid stretch's own added ([`Self::spliced_legs`]), the failing one gone.
        let mut route = self.spliced(s0, s1, &mid);
        route.segment = self.segment.min(start);
        Some(route)
    }

    /// [pull unknown] This route cut back to its waypoint `start` (it ends there): a leg after it failed its walk test
    /// ([`LegCheck::FailsAhead`]). The points, their distances and floors past it go, and the unverified legs past it; the body
    /// is on a leg before it (a failure ahead is past the leg it is on).
    pub fn cut_before(&mut self, start: usize) {
        let keep = (start + 1).clamp(1, self.points.len());
        let end_m = self.along[keep - 1];
        self.points.truncate(keep);
        self.along.truncate(keep);
        self.floors.retain(|&(along, _)| along <= end_m + 1e-4);
        self.unverified.retain(|leg| leg.to < keep);
        self.segment = self.segment.min(keep.saturating_sub(1));
    }

    /// [bot traps] This route cut at `s` metres along it. At one of its waypoints it ends there. Inside a leg it ends at its
    /// point there on the floor `node` (none: no floor there), only on a leg between two waypoints within [`CUT_FLAT_M`] in height that no jump
    /// reaches (a climb, a drop or a jump's leg would end in the air). None past its end, at its start or on such a leg. The
    /// corners before `s`, their floors and the leg up to `s` are kept.
    pub fn cut_at(&self, s: f32, node: Option<NodeId>) -> Option<Route> {
        if s <= 0.0 || s >= self.length() {
            return None;
        }
        if let Some(i) = self.along.iter().position(|&a| (a - s).abs() < 1e-4) {
            let mut cut = self.clone();
            cut.cut_before(i);
            return Some(cut);
        }
        let keep = self.along.partition_point(|&a| a < s).max(1);
        let next = *self.points.get(keep)?;
        if next.jump.is_some() || (next.at.y - self.points[keep - 1].at.y).abs() >= CUT_FLAT_M {
            return None;
        }
        let node = node?;
        let at = self.point_at(s);
        let mut cut = self.clone();
        cut.points.truncate(keep);
        cut.along.truncate(keep);
        cut.floors.retain(|&(along, _)| along <= s + 1e-4);
        cut.points.push(Waypoint { at, node, jump: None, low: next.low });
        cut.along.push(s);
        if cut.floors.last().is_none_or(|&(along, _)| along < s) {
            cut.floors.push((s, at.y));
        }
        cut.unverified.retain(|leg| leg.to <= keep);
        cut.segment = cut.segment.min(keep - 1);
        Some(cut)
    }

    /// [pull unknown] Tests the unverified legs the body is on or is to walk next ([`VERIFY_LEGS_AHEAD`]) by `verdict`
    /// (`WalkGrid::pull_walk_verdict`, from the poll's walk budget): one the client walks is dropped from the list, one the
    /// budget does not reach waits for a later poll, one that fails is the answer ([`LegCheck::FailsAhead`]: the route is cut
    /// back to its foot; [`LegCheck::FailsUnderBody`]: the route ends). A leg the body got past untested is dropped and counted.
    pub fn verify_ahead(&mut self, verdict: &mut dyn FnMut(NodeId, NodeId) -> PullWalk) -> LegCheck {
        let segment = self.segment;
        let mut k = 0;
        while k < self.unverified.len() {
            let leg = self.unverified[k];
            if leg.to <= segment {
                self.unverified.remove(k);
                unverified::passed();
                continue;
            }
            if leg.to > segment + VERIFY_LEGS_AHEAD {
                k += 1;
                continue;
            }
            match verdict(leg.a, leg.b) {
                PullWalk::Walks => {
                    self.unverified.remove(k);
                    unverified::walked();
                }
                PullWalk::Unknown => k += 1,
                PullWalk::Fails => {
                    let on_leg = leg.to == segment + 1;
                    unverified::failed(on_leg);
                    let from = self.points[leg.to - 1].at;
                    let to = self.points[leg.to].at;
                    return if on_leg { LegCheck::FailsUnderBody { from, to, leg } } else { LegCheck::FailsAhead { from, to, start: leg.to - 1, leg } };
                }
            }
        }
        LegCheck::Clear
    }

    /// The next waypoint after `s` that is reached by a jump: its index and
    /// the distance to the waypoint before it (where the jump starts).
    pub fn next_jump(&self, s: f32) -> Option<(usize, f32)> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .find(|&k| self.points[k].jump.is_some())
            .map(|k| (k, self.along[k - 1] - s))
    }

    /// How far before the take-off the walking jump into waypoint `k` is pressed, when its ledge's top is short
    /// ([`WalkGrid::press_lead`]): the planner knew the grid; None is the motor's own lead.
    pub fn ledge_lead(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_leads.iter().find(|(at, ..)| *at == landing).map(|&(_, lead, _)| lead)
    }

    /// [A347a] The latest press of the walking jump into waypoint `k`, metres before the take-off ([`WalkGrid::press_least`]):
    /// a press nearer the take-off carries the body off its short top. None where the planner set none.
    pub fn ledge_least(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_leads.iter().find(|(at, ..)| *at == landing).map(|&(.., least)| least).filter(|&least| least > 0.0)
    }

    /// [walk lane] The Walk links this route walks on a side line ([`WalkGrid::walk_lane`]): (foot, top, lane).
    pub fn lane_walks(&self) -> &[(NodeId, NodeId, mapdata::grid::controlled::WalkLane)] {
        &self.lane_walks
    }

    /// [walk lane] The lane walk of the leg the body was last found on ([`Self::progress`]): the line's start and end, and the
    /// lane; None on any other leg.
    pub fn lane_walk_on(&self) -> Option<(Vec3, Vec3, mapdata::grid::controlled::WalkLane)> {
        let lane_leg = |k: usize| {
            let (a, b) = (self.points.get(k)?, self.points.get(k + 1)?);
            let &(.., lane) = self.lane_walks.iter().find(|&&(foot, top, _)| foot == a.node && top == b.node && foot != top)?;
            Some((a.at, b.at, lane))
        };
        // The side step onto the line (from the foot's centre to the line's start, one floor) is the lane walk's too.
        let on_step = self.points.get(self.segment).zip(self.points.get(self.segment + 1)).is_some_and(|(a, b)| a.node == b.node);
        lane_leg(self.segment).or_else(|| if on_step { lane_leg(self.segment + 1) } else { None })
    }

    /// [walk lane] Where a body at `feet` on a lane walk steers ([`Self::lane_walk_on`]): on the line, past the feet's place on
    /// it by the walk check's own aim past its target (`controlled::AIM_PAST_M`), at the line's end's height. None off a lane walk.
    pub fn lane_aim(&self, feet: Vec3) -> Option<Vec3> {
        let (from, to, _) = self.lane_walk_on()?;
        let (dx, dz) = (to.x - from.x, to.z - from.z);
        let length = dx.hypot(dz);
        if length < 1e-4 {
            return None;
        }
        let (ux, uz) = (dx / length, dz / length);
        let along = ((feet.x - from.x) * ux + (feet.z - from.z) * uz).clamp(0.0, length) + mapdata::grid::controlled::AIM_PAST_M;
        Some(Vec3::new(from.x + ux * along, to.y, from.z + uz * along))
    }

    /// How deep the top is past the face of the jump link into waypoint `k`, metres ([`top_depth`]); None where the
    /// planner did not measure it (a jump made some other way).
    pub fn ledge_top(&self, k: usize) -> Option<f32> {
        let landing = self.points[k].at;
        self.ledge_tops.iter().find(|(at, _)| *at == landing).map(|&(_, depth)| depth)
    }

    /// This route with this top under the jump link landing at `landing` (the tests').
    #[cfg(test)]
    pub fn with_ledge_top(mut self, landing: Vec3, depth: f32) -> Self {
        self.ledge_tops.push((landing, depth));
        self
    }

    /// Whether waypoint `k` is reached by a sprint jump (the planner's label, [`Leap::SprintLedge`]).
    pub fn sprint_ledge(&self, k: usize) -> bool {
        self.points[k].jump == Some(Leap::SprintLedge)
    }

    /// The landings of the drops of a lip's height or more the route makes from `s` to `within` metres on (a
    /// planned fall: the body walks off the edge there).
    pub fn drop_landings(&self, s: f32, within: f32, truth: DropTruth) -> Vec<Vec3> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .filter(|&k| self.drop_into(k, truth).is_some())
            .map(|k| self.points[k].at)
            .collect()
    }

    /// [drop give-ups] Whether a drop the route walks off at release ([`Self::walk_off_at`]'s links: its Drop links and its walked-off
    /// gap drops) has its take-off within `within` metres of `s` (on, or [fix-lip] behind: [`Self::walk_off_near`]), or is the leg the
    /// body at `s` is on.
    pub fn walk_off_within(&self, s: f32, within: f32) -> bool {
        self.walk_off_near(s, within).is_some()
    }

    /// [fix-lip] Whether the route's walk-off near `s` ([`Self::walk_off_near`]) has its take-off behind `s`: the body is past it.
    pub fn walk_off_behind(&self, s: f32, within: f32) -> bool {
        self.walk_off_near(s, within).is_some_and(|k| self.along[k - 1] <= s)
    }

    /// [drop give-ups, fix-lip] The waypoint of the route's walk-off ([`Self::walk_off_at`]'s links) whose take-off is within `within`
    /// of `s` along the route, ahead or behind, or whose leg `s` is on: the first such. Behind too: a body just over the edge of its own
    /// drop is measured past the drop's leg as soon as its flat place passes the landing's (a landing under the take-off), and the
    /// drop it is in is still the route's.
    fn walk_off_near(&self, s: f32, within: f32) -> Option<usize> {
        (1..self.points.len())
            .filter(|&k| self.along[k - 1] <= s + within && (self.along[k - 1] >= s - within || s <= self.along[k]))
            .find(|&k| self.walk_offs.iter().any(|w| w.landing == self.points[k].at))
    }

    /// [drop give-ups] Whether the stop forecast `path` (the feet tick by tick from the body at `s`, `body::stop_path`) goes the route's
    /// way to one of its walk-offs within `within` ([`Self::walk_off_within`]): every point of it still up (under a lip's height
    /// below its first, as `body::stays_up` counts a fall) lies within `line_m` (flat) of the route's line from `s` through that drop's
    /// leg (or from the drop's leg through `s`'s, for a body past its take-off). A forecast that leaves the line before it falls (keys toward a side rim) is not the route's drop.
    pub fn walk_off_path_on_line(&self, s: f32, within: f32, path: &[Vec3], line_m: f32) -> bool {
        let Some(top) = path.first().map(|p| p.y) else {
            return false;
        };
        let first = self.along.partition_point(|&a| a <= s).max(1);
        let Some(landing) = self.walk_off_near(s, within) else {
            return false;
        };
        // The legs from the body's to the drop's, whichever comes first (a body just past the take-off is on a leg after it).
        let (from, to) = ((first - 1).min(landing - 1), landing.max(first).min(self.points.len() - 1));
        let near_line = |p: Vec3| {
            (from..to).any(|k| {
                let (a, b) = (self.points[k].at, self.points[k + 1].at);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let length2 = dx * dx + dz * dz;
                let t = if length2 < 1e-6 { 0.0 } else { (((p.x - a.x) * dx + (p.z - a.z) * dz) / length2).clamp(0.0, 1.0) };
                (p.x - a.x - dx * t).hypot(p.z - a.z - dz * t) <= line_m
            })
        };
        path.iter().take_while(|p| top - p.y < mapdata::grid::LIP_DROP_M).all(|&p| near_line(p))
    }

    /// Whether the route drops onto a floor within `within` metres of `feet` (anywhere along it): a drop the planner
    /// recorded ([`DropTruth::Links`]), whatever its height, so a drop link under a lip's height counts, and the
    /// body that lands on a lower floor beside its landing (a shelf at a ledge's foot) is the route's.
    #[cfg(test)]
    pub fn drops_near(&self, feet: Vec3, within: f32) -> bool {
        (1..self.points.len()).any(|k| self.points[k].at.distance_xz(feet) <= within && self.drop_into(k, DropTruth::Links).is_some())
    }

    /// What the planner knows of the drop that waypoint `k` is reached by (`k` at least 1), as to a sprint, if it is
    /// one by `truth`: the one place the rule is read, so every reader sees the same drops.
    fn drop_into(&self, k: usize, truth: DropTruth) -> Option<DropRecord> {
        if self.points[k].jump.is_some() {
            return None;
        }
        let landing = self.points[k].at;
        let known = self.sprint_drops.iter().find(|(at, _)| *at == landing).map(|&(_, safe)| safe);
        let by_height = || self.points[k - 1].at.y - landing.y >= mapdata::grid::LIP_DROP_M;
        match (truth, known) {
            (DropTruth::Links, Some(safe)) => Some(if safe { DropRecord::Safe } else { DropRecord::Unsafe }),
            (DropTruth::Links, None) if self.planned => None,
            (DropTruth::Links, None) => by_height().then_some(DropRecord::Unknown),
            (DropTruth::Height, Some(safe)) => by_height().then_some(if safe { DropRecord::Safe } else { DropRecord::Unsafe }),
            (DropTruth::Height, None) => by_height().then_some(if self.planned { DropRecord::Walk } else { DropRecord::Unknown }),
        }
    }

    /// What the planner knows of the drops of a lip's height or more from `s` to `within` metres on
    /// ([`Self::drop_landings`]), as to a sprint.
    pub fn drop_record(&self, s: f32, within: f32, truth: DropTruth) -> DropRecord {
        let mut record = DropRecord::None;
        let first = self.along.partition_point(|&a| a <= s).max(1);
        for this in (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .filter_map(|k| self.drop_into(k, truth))
        {
            let rank = |r: DropRecord| match r {
                DropRecord::None => 0,
                DropRecord::Walk => 1,
                DropRecord::Safe => 2,
                DropRecord::Unknown => 3,
                DropRecord::Unsafe => 4,
            };
            if rank(this) > rank(record) {
                record = this;
            }
        }
        record
    }

    /// [A1b] The drop link walked off at release whose leg the body at `s` metres along the route is on (the leg into its
    /// landing), and how far the body's `feet` are along the link's own way past its take-off, m: measured from the link's
    /// take-off along its line ([`DropLine`]: the grid way it was flown along, else towards its landing), not from the leg's
    /// start, which a pulled route may have merged into an earlier corner.
    pub fn walk_off_at(&self, s: f32, feet: Vec3) -> Option<(WalkOffRelease, f32)> {
        let k = self.along.partition_point(|&a| a <= s).max(1);
        let landing = self.points.get(k)?.at;
        let release = *self.walk_offs.iter().find(|w| w.landing == landing)?;
        let [wx, wz] = release.line.way(release.take_off, release.landing).unwrap_or([0.0, 0.0]);
        Some((release, (feet.x - release.take_off.x) * wx + (feet.z - release.take_off.z) * wz))
    }

    /// [retarget] Where a body at `s` with its `feet` on the leg of a drop flown along a grid way ([`DropLine::Flown`]) steers,
    /// `ahead` metres on: on that way from the take-off, `ahead` past the body's own point along it, at the take-off's height.
    /// None off such a leg: the route's own points are the line (a drop flown towards its landing walks the route's leg).
    pub fn flown_drop_target(&self, s: f32, feet: Vec3, ahead: f32) -> Option<Vec3> {
        let (release, along) = self.walk_off_at(s, feet)?;
        let DropLine::Flown([wx, wz]) = release.line else {
            return None;
        };
        let t = along.max(0.0) + ahead;
        Some(Vec3::new(release.take_off.x + wx * t, release.take_off.y, release.take_off.z + wz * t))
    }

    /// How far along the route the take-off of the first drop of a lip's height or more from `s` to `within` metres on is
    /// (as [`Self::drop_landings`]); at most `s` where the body is on the drop's leg already.
    pub fn next_drop_edge_along(&self, s: f32, within: f32, truth: DropTruth) -> Option<f32> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .find(|&k| self.drop_into(k, truth).is_some())
            .map(|k| self.along[k - 1])
    }

    /// [fix-lip] How many walk-offs ([`Self::walk_off_at`]) and risers ([`Self::riser_ahead`]) the route carries, for the log.
    pub fn record_counts(&self) -> (usize, usize) {
        (self.walk_offs.len(), self.risers.len())
    }

    /// This route as one the planner made, with no drop recorded (the tests').
    #[cfg(test)]
    pub fn planned_by_walks(mut self) -> Self {
        self.planned = true;
        self
    }

    /// This route with these landings found safe at a sprint (the tests').
    #[cfg(test)]
    pub fn with_ledge_lead(mut self, landing: Vec3, lead: f32) -> Self {
        self.ledge_leads.push((landing, lead, 0.0));
        self
    }

    /// [A347a] This route with a short top's press window at this landing (the tests').
    #[cfg(test)]
    pub fn with_ledge_window(mut self, landing: Vec3, lead: f32, least: f32) -> Self {
        self.ledge_leads.push((landing, lead, least));
        self
    }

    #[cfg(test)]
    pub fn with_sprint_safe(mut self, landings: Vec<Vec3>) -> Self {
        self.sprint_drops = landings.into_iter().map(|at| (at, true)).collect();
        self
    }

    /// Whether a drop of a lip's height or more the route makes from `s` to `within` metres on (as
    /// [`Self::drop_landings`]) is one a sprint carries over the harmless fall: its landing is not among those the
    /// planner found safe at a sprint ([`SPRINT_FLIGHT_MPS`]).
    pub fn sprint_unsafe_drop(&self, s: f32, within: f32, truth: DropTruth) -> bool {
        self.drop_record(s, within, truth) != DropRecord::Safe
    }

    /// The first drop of a lip's height or more the route makes from `s` to `within` metres on (as
    /// [`Self::drop_landings`]): how far along its landing is, and the landing.
    pub fn next_drop(&self, s: f32, within: f32, truth: DropTruth) -> Option<(f32, Vec3)> {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .find(|&k| self.drop_into(k, truth).is_some())
            .map(|k| (self.along[k], self.points[k].at))
    }

    /// Whether the body went over the edge of a drop of a lip's height or more (the take-off of a leg that is a
    /// planned fall) between the progress `before` and `s` of two ticks. A step of more than [`DROP_EDGE_STEP_M`]
    /// is a new route, not a walk.
    pub fn left_drop_edge(&self, before: f32, s: f32, truth: DropTruth) -> bool {
        if !(s > before && s - before <= DROP_EDGE_STEP_M) {
            return false;
        }
        let edge = self.along.partition_point(|&a| a <= before);
        (edge..self.points.len().saturating_sub(1))
            .take_while(|&k| self.along[k] <= s)
            .any(|k| self.drop_into(k + 1, truth).is_some())
    }

    /// Whether the route from `s` to `within` metres on makes a planned link: a jump, or a leg that goes down by `drop_m`
    /// or more (a Drop link: the body leaves the ground there, and no walk in a line goes with it).
    pub fn link_ahead(&self, s: f32, within: f32, drop_m: f32) -> bool {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .any(|k| self.points[k].jump.is_some() || self.points[k - 1].at.y - self.points[k].at.y >= drop_m)
    }

    /// Whether the route from `s` to `within` metres on goes over a floor
    /// a standing body does not fit under ([`Waypoint::low`]), short of the route's next riser ([`Route::risers`]).
    /// [face] A riser is climbed standing: sprinted into, else a walking jump at it (`drive.rs` `riser_gait`; a sprint and a
    /// jump from a crouch are what the crouch key refuses). A low leg past its top is crouched from the top on, not before the
    /// climb. The crouch [`super::motor::LOW_AHEAD_M`] before a low leg reached back over the climb: on level_07 (map 97) the face at
    /// z = -17.4 has a sprint climb of +1.08 m (the grid's `Takeoff::Climb` gap links) and floors of 1.39 m headroom past its
    /// top, so the bot walked into the face crouched with forward held (keys 0x101), the client's capsule crouched, and it never
    /// sprinted nor pressed: 55 stuck lines, 15 bots in 14 local matches (recording 1bbc905a, player 15, 662-684 s); the
    /// spot suite's three starts at that face on 1afba01c2 stuck there 3, 2 and 5 times.
    pub fn low_ahead(&self, s: f32, within: f32) -> bool {
        let first = self.along.partition_point(|&a| a <= s).max(1);
        (first..self.points.len())
            .take_while(|&k| self.along[k - 1] <= s + within)
            .take_while(|&k| !self.risers.iter().any(|riser| riser.top == self.points[k].at))
            .any(|k| self.points[k].low)
    }

    /// How much the route turns at waypoint `k`, radians (0 at the ends).
    pub fn turn_at(&self, k: usize) -> f32 {
        if k == 0 || k + 1 >= self.points.len() {
            return 0.0;
        }
        let (a, b, c) = (
            self.points[k - 1].at,
            self.points[k].at,
            self.points[k + 1].at,
        );
        let (ux, uz, vx, vz) = (b.x - a.x, b.z - a.z, c.x - b.x, c.z - b.z);
        let (nu, nv) = ((ux * ux + uz * uz).sqrt(), (vx * vx + vz * vz).sqrt());
        if nu < 1e-4 || nv < 1e-4 {
            return 0.0;
        }
        ((ux * vx + uz * vz) / (nu * nv)).clamp(-1.0, 1.0).acos()
    }
}

/// [walk lane] A test grid: a ground at 0 for x 0-10 and a deck 0.6 m up for x 10-20 (a step the client's walking body
/// climbs), and, with `lanes`, every Walk link up the step walked on its Plus line ([`WalkGrid::walk_lane`]); the route
/// planned along z 5.125 from x 2.125 to 18.125.
#[cfg(test)]
pub(crate) fn lane_step_route(lanes: bool) -> (WalkGrid, Route) {
    use crate::v026g::bots::body::tests::floor;
    use mapdata::grid::controlled::WalkLane;
    let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.6));
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
    let up: Vec<(NodeId, NodeId, WalkLane)> = (0..grid.len() as NodeId)
        .flat_map(|a| grid.links(a).map(move |(b, kind)| (a, b, kind)))
        .filter(|&(a, b, kind)| kind == LinkKind::Walk && grid.position(a).y < 0.3 && grid.position(b).y > 0.3)
        .map(|(a, b, _)| (a, b, WalkLane::Plus))
        .collect();
    assert!(!up.is_empty(), "Walk links up the step");
    let grid = if lanes { grid.with_walk_lanes(up).expect("Walk links") } else { grid };
    let at = |x: f32, y: f32| grid.locate(Vec3::new(x, y, 5.125), 0.05).expect("a floor");
    let route = plan(&grid, at(2.125, 0.0), at(18.125, 0.6)).expect("a route");
    (grid, route)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [walk lane] A route over a Walk link walked on a side line goes onto that line at the link's foot and walks it to the
    /// top, the link recorded for the trace; without the lane it is one straight leg. The floors' distances stay the points'.
    #[test]
    fn a_route_walks_a_lane_link_on_its_line() {
        use mapdata::grid::controlled::WalkLane;
        let (_, plain) = lane_step_route(false);
        assert_eq!(plain.points().len(), 2, "{:?}", plain.points());
        assert!(plain.lane_walks().is_empty());
        let (grid, laned) = lane_step_route(true);
        assert_eq!(laned.lane_walks().len(), 1, "{:?}", laned.lane_walks());
        let (foot, top, lane) = laned.lane_walks()[0];
        assert_eq!(lane, WalkLane::Plus);
        let (start, end) = lane.line(grid.position(foot), grid.position(top));
        let k = laned.points().iter().position(|p| p.at == start).expect("the line's start");
        assert_eq!(laned.points()[k + 1].at, end, "{:?}", laned.points());
        assert_eq!((laned.points()[k].node, laned.points()[k + 1].node), (foot, top));
        // Its start is 0.1 m across the link from the foot's centre (Plus: +z for a link along +x).
        assert!((start.z - grid.position(foot).z - 0.1).abs() < 1e-4 && start.x == grid.position(foot).x, "{start:?}");
        assert!(laned.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", laned.floors);
        assert!((laned.floors.last().unwrap().0 - laned.length()).abs() < 1e-3, "{:?} {}", laned.floors.last(), laned.length());
    }

    /// [CPU] A search's floor test is asked once a floor and answers as the test does, a floor past the grid each time.
    #[test]
    fn a_kept_floor_test_asks_each_floor_once_and_answers_as_it() {
        let calls = std::cell::Cell::new(0);
        let allowed = |n: NodeId| {
            calls.set(calls.get() + 1);
            !n.is_multiple_of(3)
        };
        let tested = FloorTests::new(100);
        let kept = tested.kept(&allowed);
        for _ in 0..3 {
            for n in 0..140 {
                assert_eq!(kept(n), !n.is_multiple_of(3), "floor {n}");
            }
        }
        // The table holds 128 floors (100 rounded up to whole words): those once each, the 12 past it each time.
        assert_eq!(calls.get(), 128 + 12 * 3);
    }

    /// [CPU] A sliced search with its floor test kept ([`plan_start`], [`Planning::resume`]) gives the route the grid's
    /// search gives with the test asked at every link, and asks each floor at most once.
    #[test]
    fn a_sliced_search_with_its_floor_test_kept_is_the_plain_search() {
        let world = crate::v026g::bots::tactics::tests::field();
        let grid = &world.grid;
        let regions = Regions::build(grid, None);
        // A strip shut across the field's open half, with a gap: the way bends through it.
        let shut = |n: NodeId| {
            let at = grid.position(n);
            (55.0..57.0).contains(&at.x) && at.z > 4.0
        };
        let asked = std::cell::RefCell::new(std::collections::HashMap::<NodeId, u32>::new());
        let allowed = |n: NodeId| {
            *asked.borrow_mut().entry(n).or_default() += 1;
            !shut(n)
        };
        let (from, to) = (grid.locate(Vec3::new(5.0, 0.0, 10.0), 1.0).unwrap(), grid.locate(Vec3::new(75.0, 0.0, 12.0), 1.0).unwrap());
        // Sliced: 200 floors a slice.
        let mut iters = 200;
        let hot = mapdata::grid::HotIndex::for_grid(grid);
        let mut sliced = plan_start(grid, &regions, &hot, from, to, allowed, |_| true, mapdata::Reach::FULL, None, None, &mut iters);
        let mut slices = 1;
        let route = loop {
            match sliced {
                Ok(route) => break route,
                Err(mut planning) => {
                    let mut iters = 200;
                    match planning.resume(grid, &regions, &hot, allowed, |_| true, &|_| 1.0, &mut iters) {
                        Some(route) => break route,
                        None => sliced = Err(planning),
                    }
                    slices += 1;
                }
            }
        }
        .expect("a way through the gap");
        assert!(slices > 2, "{slices} slices");
        // Each floor asked once by the search; the start of the search and the pull ask their own few again.
        let most = asked.borrow().values().copied().max().unwrap();
        assert!(most <= 3, "a floor asked {most} times");
        // The grid's search with the test asked at every link, pulled the same way.
        let plain = |n: NodeId| !shut(n);
        let mut search = regions.start_route_search_reaching(grid, from, to, plain, |_| true, usize::MAX, mapdata::Reach::FULL).ok().unwrap();
        let mut all = usize::MAX;
        let (found, _) = search.step(&regions, grid, plain, |_| true, |_| 1.0, &mut all).unwrap();
        let reference = finish(grid, found, plain, None, None).unwrap();
        assert_eq!(format!("{:?}", route.points), format!("{:?}", reference.points));
    }

    /// [face] A low leg past a riser's top is not crouched for before the climb: the riser is climbed standing; from its top on
    /// the low leg is crouched for as before.
    #[test]
    fn a_low_leg_past_a_riser_is_crouched_for_from_its_top() {
        let wp = |z: f32, y: f32, low: bool| Waypoint { at: Vec3::new(20.8, y, z), node: 0, jump: None, low };
        let points = vec![wp(-20.0, 20.94, false), wp(-17.54, 20.94, false), wp(-17.04, 22.02, false), wp(-16.5, 22.02, true)];
        let plain = Route::new(points.clone());
        assert!(plain.low_ahead(2.0, 1.0), "with no riser the low leg 0.96 m on is crouched for");
        let route = Route::new(points).with_riser(RiserUp {
            top: Vec3::new(20.8, 22.02, -17.04),
            take_off: Vec3::new(20.8, 20.94, -17.54),
            press: RiserPress::NoPress,
        });
        assert!(!route.low_ahead(2.0, 1.0), "before the climb");
        assert!(!route.low_ahead(2.6, 1.0), "on the climb's leg");
        assert!(route.low_ahead(3.0, 1.0), "on its top");
    }

    /// [A386] A gap or rim link's press reaches the route as the grid flew it: the short jump at the cap or slow from a stand,
    /// the sprint with its walking press for a refused sprint, the share kept; a walk-off is no press.
    #[test]
    fn a_links_press_reaches_the_route_as_flown() {
        use mapdata::grid::gap::Takeoff;
        use mapdata::{PressLead, Share};
        let link = |press: Takeoff, walk: Option<(PressLead, Share)>| mapdata::OffLink {
            from: 0,
            to: 1,
            kind: LinkKind::GapJump,
            press,
            share: Share::landed(11),
            walk,
            aim: mapdata::grid::Aim::STRAIGHT,
            way: None,
        };
        let lead = PressLead::from_metres(0.9);
        assert_eq!(
            Leap::of_link(&link(Takeoff::Press(lead), None)),
            Some(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: Share::landed(11), aim: PressAim::STRAIGHT, way: None }))
        );
        assert_eq!(
            Leap::of_link(&link(Takeoff::Slow { lead, steps: 2 }, None)),
            Some(Leap::Gap(GapPress { lead, walk: WalkPress::Slow(2), share: Share::landed(11), aim: PressAim::STRAIGHT, way: None }))
        );
        let walk = PressLead::from_metres(1.2);
        assert_eq!(
            Leap::of_link(&link(Takeoff::Sprint(lead), Some((walk, Share::landed(4))))),
            Some(Leap::SprintGap(SprintPress {
                lead,
                share: Share::landed(11),
                walk: Some(GapPress { lead: walk, walk: WalkPress::Cap, share: Share::landed(4), aim: PressAim::STRAIGHT, way: None }),
                aim: PressAim::STRAIGHT,
                after: AfterLanding::LetGo,
                way: None,
            }))
        );
        // [item 10] A held sprint: the same press, the forward key held on after the landing.
        assert!(matches!(
            Leap::of_link(&link(Takeoff::SprintHeld(lead), None)),
            Some(Leap::SprintGap(SprintPress { after: AfterLanding::Held { steps: mapdata::controller::jump::HELD_STEPS }, .. }))
        ));
        assert_eq!(Leap::of_link(&link(Takeoff::WalkOff, None)), None);
        // [A386 R83/R94] The link's aim is its press's, a sprint link's walking press's too (flown aimed by the builder).
        let aim = mapdata::grid::Aim::new(-6, 4).expect("within the record's steps");
        let aimed = |press: Takeoff, walk| mapdata::OffLink { aim, ..link(press, walk) };
        assert_eq!(Leap::of_link(&aimed(Takeoff::Press(lead), None)).map(Leap::aim), Some(aim));
        let sprint = Leap::of_link(&aimed(Takeoff::Sprint(lead), Some((lead, Share::landed(4)))));
        assert_eq!(sprint.map(Leap::aim), Some(aim));
        assert!(matches!(sprint, Some(Leap::SprintGap(SprintPress { walk: Some(walk), .. })) if walk.aim == aim));
        // A riser's flown press (A385 rule (d)).
        assert_eq!(RiserPress::of(None), RiserPress::Unflown);
        assert_eq!(RiserPress::of(Some(mapdata::grid::Riser::NoPress)), RiserPress::NoPress);
        assert_eq!(
            RiserPress::of(Some(mapdata::grid::Riser::Pressed { press: Takeoff::Press(lead), share: Share::landed(7) })),
            RiserPress::Flown(Leap::Gap(GapPress { lead, walk: WalkPress::Cap, share: Share::landed(7), aim: PressAim::STRAIGHT, way: None }))
        );
    }
    use crate::v026g::bots::body::tests::walled;

    /// [pull unknown] A flat 20 m by 6 m floor with the pulled legs walked (`WalkGrid::with_pull_walk`) and no clearance table, so
    /// every leg is a risky one; a path across it, and the floor at `x`.
    fn unverified_world() -> (WalkGrid, impl Fn(f32) -> NodeId) {
        use crate::v026g::bots::body::tests::floor;
        let triangles = floor(0.0, 0.0, 20.0, 6.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 6.0], 0.25, mapdata::Body::default()).with_pull_walk();
        let nodes: Vec<(f32, NodeId)> = (0..80).map(|i| i as f32 * 0.25 + 0.125).filter_map(|x| grid.locate(Vec3::new(x, 0.0, 3.125), 0.2).map(|n| (x, n))).collect();
        (grid, move |x: f32| nodes.iter().min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).unwrap().1)
    }

    /// [pull unknown] A leg whose walk test the budget did not reach ([`PullWalk::Unknown`]) is kept straight and unverified, not
    /// pulled back a floor at a time as a failing one is; once its test says the client walks it, it is no longer unverified.
    #[test]
    fn an_unknown_leg_is_kept_straight_and_verified_later() {
        let (grid, at) = unverified_world();
        let path = || grid.path(at(1.0), at(19.0)).unwrap();
        let kept = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let failed = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Fails, &|_, _| false, &|| {});
        assert!(kept.points.len() <= 4, "a long leg shortened to its walk length, then straight: {:?}", kept.points);
        assert!(!kept.unverified.is_empty(), "its legs wait for their test");
        assert!(failed.points.len() > 3 * kept.points.len(), "a failing leg is pulled back a floor at a time: {} vs {}", failed.points.len(), kept.points.len());
        assert!(failed.unverified.is_empty());
        let mut route = kept.clone();
        assert_eq!(route.verify_ahead(&mut |_, _| PullWalk::Walks), LegCheck::Clear);
        assert!(route.unverified.iter().all(|leg| leg.to > route.segment() + VERIFY_LEGS_AHEAD), "the legs ahead are verified: {:?}", route.unverified);
        assert_eq!(route.points.len(), kept.points.len(), "a verified leg changes nothing");
        // One the budget still does not reach waits.
        let mut waiting = kept.clone();
        assert_eq!(waiting.verify_ahead(&mut |_, _| PullWalk::Unknown), LegCheck::Clear);
        assert_eq!(waiting.unverified, kept.unverified);
    }

    /// [pull unknown] A leg kept unverified whose test then fails is the check's answer ([`LegCheck::FailsAhead`]); the plan from there,
    /// with the failing verdict known, pulls that leg back as before (level_06 day 4's (62.03, 33.59, 120.24) leg, #2624).
    #[test]
    fn an_unverified_leg_that_fails_is_pulled_back_once_known() {
        let (grid, at) = unverified_world();
        let path = || grid.path(at(1.0), at(19.0)).unwrap();
        let mut route = pull_straight(&grid, path(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let first = route.unverified[0];
        let bad = (first.a, first.b);
        match route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }) {
            LegCheck::FailsUnderBody { from, to, .. } => {
                assert_eq!(first.to, 1, "the body is on the first leg only");
                assert_eq!((from, to), (route.points[0].at, route.points[1].at));
            }
            LegCheck::FailsAhead { from, to, start, .. } => {
                assert!(first.to > 1);
                assert_eq!(start, first.to - 1);
                assert_eq!((from, to), (route.points[first.to - 1].at, route.points[first.to].at));
            }
            LegCheck::Clear => panic!("the failing leg is the answer"),
        }
        // Planned again with the verdict known: that straight leg is not taken.
        let again = pull_straight(&grid, path(), |_| true, &|_, _| false, &|a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }, &|_, _| false, &|| {});
        assert!(again.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "{:?}", again.points);
        assert!(again.unverified.is_empty());
    }

    /// [pull unknown] Every unverified leg of `route` with floors kept ends on its last floor and starts on its first one before
    /// that, and its floors in [`Route::leg_paths`] run from its first floor to its last: what [`Route::verify_ahead`] tests and
    /// [`Route::relaid_leg`] lays again. A leg with none kept (a piece of a leg a splice cut) still ends on a point of the route.
    fn assert_legs_hold(route: &Route) {
        for leg in &route.unverified {
            assert!(leg.to >= 1 && leg.to < route.points.len(), "{leg:?} of {} points", route.points.len());
            if leg.floors.1 == 0 {
                continue;
            }
            assert_eq!(route.points[leg.to].node, leg.b, "{leg:?} ends on its last floor: {:?}", route.points);
            assert!((0..leg.to).any(|k| route.points[k].node == leg.a), "{leg:?} starts on its first floor: {:?}", route.points);
            let (first, count) = (leg.floors.0 as usize, leg.floors.1 as usize);
            let floors = &route.leg_paths[first..first + count];
            assert_eq!((floors[0].0, floors[count - 1].0), (leg.a, leg.b), "{leg:?}");
        }
    }

    /// [pull unknown] The door gates ([`Route::door_centred`], on every found route when `door_centres` is on) keep the route's
    /// unverified legs, each ending on the waypoint it ended on, now after the gates put in before it; a gate on such a leg splits
    /// it, and the leg is still tested before the body walks to its end and laid again from its floors when it fails. Dropping
    /// them walked the legs untested (the round bench of 2026-11-27: 170,687 legs kept, 12,899 walked and 12,432 failed).
    #[test]
    fn door_gates_keep_the_unverified_legs() {
        use crate::v026g::bots::body::tests::floor;
        // Two rooms joined by a 1 m doorway at x 8-9.
        let mut triangles = floor(0.0, 0.0, 8.0, 6.0, 0.0).to_vec();
        triangles.extend(floor(8.0, 2.5, 9.0, 3.5, 0.0));
        triangles.extend(floor(9.0, 0.0, 17.0, 6.0, 0.0));
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 17.0, 6.0], 0.25, mapdata::Body::default()).with_pull_walk();
        let at = |x: f32| grid.locate(Vec3::new(x, 0.0, 3.0), 0.3).unwrap();
        let kept = pull_straight(&grid, grid.path(at(2.0), at(15.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        assert!(!kept.unverified.is_empty(), "its legs wait for their test: {:?}", kept.points);
        let centred = kept.clone().door_centred(&grid);
        assert!(!centred.gates().is_empty() && centred.points.len() > kept.points.len(), "a gate in the doorway: {:?}", centred.points);
        assert_eq!(centred.unverified.len(), kept.unverified.len(), "every unverified leg kept");
        assert_eq!(centred.leg_paths, kept.leg_paths);
        assert_legs_hold(&centred);
        // Tested before the body walks them: one the client walks goes from the list.
        let mut walked = centred.clone();
        assert_eq!(walked.verify_ahead(&mut |_, _| PullWalk::Walks), LegCheck::Clear);
        assert!(walked.unverified.len() < centred.unverified.len());
        // One that fails is the answer, and is laid again from its floors.
        let first = centred.unverified[0];
        let mut failing = centred.clone();
        let check = failing.verify_ahead(&mut |a, b| if (a, b) == (first.a, first.b) { PullWalk::Fails } else { PullWalk::Unknown });
        assert!(matches!(check, LegCheck::FailsAhead { leg, .. } | LegCheck::FailsUnderBody { leg, .. } if leg == first), "{check:?}");
        let feet = centred.points[0].at;
        let relaid = centred.relaid_leg(first, &grid, feet, &|_, _| PullWalk::Walks).expect("laid again from its floors");
        assert!(relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != (first.a, first.b)));
        assert_legs_hold(&relaid);
    }

    /// [pull unknown] A threat detour spliced into a route ([`Route::spliced`], `threat.rs`) keeps the route's unverified legs before
    /// and after the stretch it replaces and adds the detour's own, their floors carried into the new [`Route::leg_paths`], so
    /// each is tested before the body walks it and a failing one is laid again in place. The leg the splice cuts keeps its
    /// walked piece, tested by its own floors.
    #[test]
    fn a_spliced_route_keeps_the_unverified_legs() {
        let (grid, at) = unverified_world();
        let unknown = |from: f32, to: f32| pull_straight(&grid, grid.path(at(from), at(to)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let plain = unknown(1.0, 19.0);
        let x0 = plain.points[0].at.x;
        // A detour of the middle stretch, through a floor off the line (the threat's way round), its legs unverified too.
        let side = grid.locate(Vec3::new(10.125, 0.0, 1.125), 0.2).unwrap();
        let back = pull_straight(&grid, grid.path(side, at(14.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let to_side = pull_straight(&grid, grid.path(at(6.0), side).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let mid = to_side.spliced(to_side.length(), to_side.length(), &back);
        assert!(!mid.unverified.is_empty(), "the detour's legs wait for their test: {:?}", mid.points);
        let (s0, s1) = (grid.position(at(6.0)).x - x0, grid.position(at(14.0)).x - x0);
        let spliced = plain.spliced(s0, s1, &mid);
        assert_legs_hold(&spliced);
        let mids: Vec<_> = spliced.unverified.iter().filter(|leg| mid.unverified.iter().any(|m| (m.a, m.b) == (leg.a, leg.b))).copied().collect();
        assert_eq!(mids.len(), mid.unverified.len(), "the detour's legs: {:?}", spliced.unverified);
        assert!(spliced.unverified.len() > mid.unverified.len(), "the route's own legs kept around it: {:?}", spliced.unverified);
        assert!(spliced.unverified.windows(2).all(|w| w[0].to < w[1].to), "in order: {:?}", spliced.unverified);
        // Walking it: every leg is tested, none passed untested.
        let mut route = spliced.clone();
        let mut tested = 0;
        for k in 0..route.points.len() {
            route.progress(route.points[k].at);
            let before = route.unverified.len();
            assert_eq!(route.verify_ahead(&mut |_, _| { tested += 1; PullWalk::Walks }), LegCheck::Clear);
            assert!(before - route.unverified.len() <= tested);
        }
        assert_eq!(tested, spliced.unverified.len(), "each kept leg tested once before it is walked");
        // A failing leg of the detour is laid again in place from its floors.
        let leg = mids[0];
        let relaid = spliced.relaid_leg(leg, &grid, spliced.points[0].at, &|_, _| PullWalk::Walks).expect("laid again from its floors");
        assert_legs_hold(&relaid);
    }

    /// [pull unknown] A verdict that comes late, with the body already on the leg's risky part: the check says so (`on_leg`), the
    /// route ends (the drive stands the body: no step on toward the leg's end), and the plan from the body's own floor starts
    /// there and never takes the failing leg's straight line.
    #[test]
    fn a_late_failing_verdict_plans_again_from_the_body() {
        let (grid, at) = unverified_world();
        let mut route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let first = route.unverified[0];
        assert_eq!(first.to, 1, "the first leg is unverified");
        let (from, to) = (route.points[0].at, route.points[1].at);
        // The body halfway along it.
        let feet = from + (to - from) * 0.5;
        route.progress(feet);
        assert_eq!(route.segment(), 0);
        let bad = (first.a, first.b);
        let check = route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks });
        assert_eq!(check, LegCheck::FailsUnderBody { from, to, leg: first });
        // From the body's floor, the failing pair's straight leg known: the new route starts under the body, and no leg of it is
        // the failed one (both its floors are behind or under the body now).
        let body = grid.locate(feet, 0.3).unwrap();
        let again = pull_straight(&grid, grid.path(body, at(19.0)).unwrap(), |_| true, &|_, _| false, &|a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks }, &|_, _| false, &|| {});
        assert_eq!(again.points[0].node, body);
        assert!(again.points.windows(2).all(|w| (w[0].node, w[1].node) != bad));
        assert!(again.points[0].at.distance_xz(feet) <= 0.25, "it starts where the body is");
    }

    /// [pull unknown] A leg failing ahead of the body cuts the route back to that leg's foot: the body keeps the verified legs
    /// before it (the route ends at the foot), the unverified legs past it go, and the leg it is on is unchanged.
    #[test]
    fn a_leg_failing_ahead_cuts_the_route_back_to_its_foot() {
        let (grid, at) = unverified_world();
        let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        // A route of three legs at least, its second leg unverified: walked ahead of the body (on the first).
        let mut route = route;
        let Some(second) = route.unverified.iter().copied().find(|leg| leg.to == 2) else {
            // Every leg of this world is unverified: the second one is.
            panic!("no unverified second leg: {:?}", route.unverified);
        };
        let n = route.points.len();
        assert!(n >= 3, "{:?}", route.points);
        let bad = (second.a, second.b);
        let check = route.verify_ahead(&mut |a, b| if (a, b) == bad { PullWalk::Fails } else { PullWalk::Walks });
        let LegCheck::FailsAhead { from, to, start, .. } = check else { panic!("ahead: {check:?}") };
        assert_eq!(start, 1);
        assert_eq!((from, to), (route.points[1].at, route.points[2].at));
        let length = route.length();
        route.cut_before(start);
        assert_eq!(route.points.len(), 2, "it ends at the failing leg's foot");
        assert_eq!(route.points[1].at, from);
        assert!(route.length() < length);
        assert!(route.unverified.iter().all(|leg| leg.to < 2), "{:?}", route.unverified);
        assert_eq!(route.segment(), 0, "the body is still on its first leg");
    }

    /// [pull unknown] A failing unverified leg is laid again in place from the search's own floors of it: the relaid stretch
    /// does not take the failing straight line, starts and ends where the leg did, and the route keeps its points after it
    /// and the unverified legs after it (moved by the points put in). With no floors kept for the leg, there is no relay.
    #[test]
    fn a_failing_leg_is_laid_again_in_place_from_its_own_floors() {
        let (grid, at) = unverified_world();
        let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        assert!(route.unverified.len() >= 2, "{:?}", route.unverified);
        let leg = route.unverified[0];
        assert!(leg.floors.1 >= 2, "the leg keeps its floors: {leg:?}");
        let bad = (leg.a, leg.b);
        let relaid = route.relaid_leg(leg, &grid, route.points[0].at, &|_, _| PullWalk::Walks).expect("laid again");
        assert!(relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "{:?}", relaid.points);
        assert_eq!(relaid.points[0].at, route.points[0].at, "it starts where the leg did");
        assert_eq!(relaid.points.last().unwrap().at, route.points.last().unwrap().at, "the route still ends at its end");
        let put_in = relaid.points.len() - route.points.len();
        assert!(put_in > 0);
        let after: Vec<usize> = route.unverified[1..].iter().map(|l| l.to + put_in).collect();
        let now: Vec<usize> = relaid.unverified.iter().map(|l| l.to).collect();
        assert_eq!(now, after, "the later legs moved by the points put in");
        assert!(relaid.unverified.iter().all(|l| relaid.points[l.to].node == l.b), "each still ends at its floor");
        // No floors kept (a route made before the store, or a leg with none): no relay, the old handling.
        let bare = UnverifiedLeg { floors: (0, 0), ..leg };
        assert!(route.relaid_leg(bare, &grid, route.points[0].at, &|_, _| PullWalk::Walks).is_none());
    }

    /// [pull unknown] A body more than RELAY_FROM_BODY_M along its failing leg has it laid again from the leg's floor nearest
    /// the feet: the relaid stretch starts there, not back at the leg's start.
    #[test]
    fn a_leg_failing_under_a_body_part_way_along_is_laid_again_from_the_body() {
        let (grid, at) = unverified_world();
        let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let leg = route.unverified[0];
        let (from, to) = (route.points[0].at, route.points[leg.to].at);
        let feet = from + (to - from) * 0.5;
        let relaid = route.relaid_leg(leg, &grid, feet, &|_, _| PullWalk::Walks).expect("laid again");
        assert!(relaid.points[0].at.distance_xz(feet) <= 0.3, "from the body's floor: {:?} vs {feet:?}", relaid.points[0].at);
    }

    #[test]
    fn relaid_leg_with_exhausted_budget_falls_back_without_unverified_loop() {
        let (grid, at) = unverified_world();
        let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        assert!(route.unverified.len() >= 2, "{:?}", route.unverified);
        let leg = route.unverified[0];
        let bad = (leg.a, leg.b);
        // Simulate exhausted poll walk budget right after verify_ahead failed `leg`.
        let relaid = route.relaid_leg(leg, &grid, route.points[0].at, &|_, _| PullWalk::Unknown).expect("falls back to grid corridor");
        assert!(relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != bad), "failing straight leg must be gone");
        assert_eq!(relaid.unverified.len(), route.unverified.len() - 1, "relaid stretch must not emit a new UnverifiedLeg");
        assert_legs_hold(&relaid);
    }

    #[test]
    fn relaid_leg_from_mid_leg_does_not_reemit_remainder_unverified() {
        let (grid, at) = unverified_world();
        let route = pull_straight(&grid, grid.path(at(1.0), at(19.0)).unwrap(), |_| true, &|_, _| false, &|_, _| PullWalk::Unknown, &|_, _| false, &|| {});
        let leg = route.unverified[0];
        let (from, to) = (route.points[0].at, route.points[leg.to].at);
        let feet = from + (to - from) * 0.5;
        let relaid = route.relaid_leg(leg, &grid, feet, &|_, _| PullWalk::Unknown).expect("falls back from body");
        assert!(relaid.points[0].at.distance_xz(feet) <= 0.3, "starts near feet: {:?} vs {feet:?}", relaid.points[0].at);
        let first_node = relaid.points[0].node;
        assert!(
            relaid.points.windows(2).all(|w| (w[0].node, w[1].node) != (first_node, leg.b)),
            "must not re-emit (floors[from], leg.b) as a straight leg"
        );
        assert_eq!(relaid.unverified.len(), route.unverified.len() - 1, "no new unverified leg emitted under body");
        assert_legs_hold(&relaid);
    }

    /// A path that goes round a low ceiling (a patch of floors a standing body does not fit under) is pulled straight past it, not
    /// under it: a leg marked standing crosses no floor without standing room (nav-team's stall s5, Cologne).
    #[test]
    fn a_pulled_leg_does_not_cut_under_a_low_ceiling_the_path_went_round() {
        use mapdata::{Body, Triangle};
        use crate::v026g::bots::body::tests::floor;
        let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
        // A slab 1.3 m up over x 8-12, z 0-7: room for a crouched body only; the way round is z 7-10.
        triangles.extend(floor(8.0, 0.0, 12.0, 7.0, 1.3));
        let body = Body { erosion: mapdata::grid::Erosion::Exact, crouch_only_floors: true, ..Body::client() };
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, body);
        let at = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.5).unwrap();
        let under = at(10.0, 3.0);
        assert!(!grid.can_stand(under), "the slab's floor is low: {}", grid.headroom(under));
        // The search kept off the low floors; the pull may take any.
        let path = grid.path_where(at(5.0, 5.0), at(15.0, 5.0), |n| grid.can_stand(n)).unwrap();
        let route = pull(&grid, path, |_| true, None);
        for k in 1..route.points.len() {
            let (from, to) = (route.points[k - 1], route.points[k]);
            let crossed = std::cell::RefCell::new(Vec::new());
            assert!(grid.walks_straight(from.node, to.node, f32::INFINITY, |n| {
                crossed.borrow_mut().push(n);
                true
            }));
            let low = crossed.borrow().iter().any(|&n| !grid.can_stand(n));
            assert!(!low || to.low, "leg {:?} -> {:?} goes under the slab standing", from.at, to.at);
        }
        assert!(route.points.iter().all(|p| !p.low), "the way round has room to stand");
    }

    /// A Walk link only a crouching body walks ([`mapdata::grid::WalkGait::Crouch`]: the walk check's standing body refused under a
    /// low ceiling between two floors that both have standing room, #1770): the route's leg over it is walked crouched
    /// ([`Waypoint::low`]), and a line pulled straight crosses such a link only where the path does (nav-team's stalls s5 and
    /// s40). The links are marked here as the grid's walk check marks them (`WalkGrid::walk_crouched`).
    #[test]
    fn a_link_only_a_crouching_body_walks_is_walked_crouched() {
        use crate::v026g::bots::body::tests::floor;
        let triangles = floor(0.0, 0.0, 10.0, 6.0, 0.0).to_vec();
        let grid = WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 6.0], 0.25, mapdata::Body::default());
        let at = |x: f32, z: f32| grid.locate(Vec3::new(x, 0.0, z), 0.3).unwrap();
        // Every Walk link crossing x = 5 at z under 4 is crouch-only (a beam over z 0-4 at x 5); round it, z 4-6, is free.
        let crouch = |a: NodeId, b: NodeId| {
            let (pa, pb) = (grid.position(a), grid.position(b));
            (pa.x - 5.0) * (pb.x - 5.0) < 0.0 && pa.z.max(pb.z) < 4.0
        };
        // A path straight under the beam: the leg over it is low; the legs before and after it are not walked crouched for it.
        let path = grid.path(at(2.0, 2.0), at(8.0, 2.0)).unwrap();
        let route = pull_straight(&grid, path, |_| true, &crouch, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {});
        let over = |k: usize| route.points[k - 1].at.x < 5.0 && route.points[k].at.x > 5.0;
        assert!((1..route.points.len()).any(over), "{:?}", route.points);
        for k in 1..route.points.len() {
            assert_eq!(route.points[k].low, over(k), "leg {k}: {:?}", route.points);
        }
        // Without the marks the same path is all standing.
        let path = grid.path(at(2.0, 2.0), at(8.0, 2.0)).unwrap();
        assert!(pull_straight(&grid, path, |_| true, &|_, _| false, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {}).points.iter().all(|p| !p.low));
        // A path round the beam (searched over z 4-6) is not pulled straight under it: no leg crosses a crouch link standing.
        let path = grid.path_where(at(2.0, 3.0), at(8.0, 3.0), |n| (grid.position(n).x - 5.0).abs() > 0.3 || grid.position(n).z > 4.0).unwrap();
        let nodes = path.nodes.clone();
        let route = pull_straight(&grid, path, |_| true, &crouch, &|a, b| grid.pull_walk_verdict(a, b), &|_, _| false, &|| {});
        assert!(nodes.windows(2).all(|w| !crouch(w[0], w[1])), "the search went round");
        for k in 1..route.points.len() {
            let (a, b) = (route.points[k - 1].node, route.points[k].node);
            let crossed = std::cell::RefCell::new(vec![a]);
            assert!(grid.walks_straight(a, b, f32::INFINITY, |n| {
                crossed.borrow_mut().push(n);
                true
            }));
            let under = crossed.borrow().windows(2).any(|w| crouch(w[0], w[1]));
            assert!(!under, "leg {:?} -> {:?} cut under the beam standing", route.points[k - 1].at, route.points[k].at);
        }
    }

    /// A census on a real map's grid (nav-team's stall s5, Cologne): of the walked legs of random routes that the route does not
    /// mark low ([`Waypoint::low`]), how many cross a floor a standing body does not fit under on their straight line, which the
    /// motor then walks standing. `SRP_LOWPULL_MAP` (`level_08/day_2`), `SRP_MAPDATA_DIR`, `SRP_A304_BUILT` (the store's built
    /// files), `SRP_LOWPULL_AT=x,y,z` (a point whose floor is reported). Ignored; it prints the counts.
    #[test]
    #[ignore = "needs a map's data (SRP_LOWPULL_MAP, SRP_MAPDATA_DIR)"]
    fn pulled_legs_under_low_ceilings_on_a_real_map() {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let (Some(project), Some(dir)) = (var("SRP_LOWPULL_MAP"), crate::v026g::bots::tests::real_maps::dir()) else {
            eprintln!("skipping: SRP_LOWPULL_MAP and SRP_MAPDATA_DIR are needed");
            return;
        };
        let tuning = crate::v026g::bots::tests::bench_tuning();
        let maps = crate::v026g::bots::maps::Maps::configured_for(
            Some(std::path::PathBuf::from(&dir)),
            1,
            1,
            var("SRP_A304_BUILT").map(std::path::PathBuf::from),
            tuning.grid.clone(),
            tuning.needs_wall_clearance(),
            tuning.needs_open_sides(),
            crate::v026g::bots::maps::AtLoad::Build,
        );
        let world = loop {
            match maps.get(&project) {
                crate::v026g::bots::maps::MapState::Ready(base) => break base.world.clone(),
                crate::v026g::bots::maps::MapState::Absent(why) => panic!("{project}: {why}"),
                _ => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        };
        let grid = &*world.grid;
        if let Some(at) = var("SRP_LOWPULL_AT") {
            let v: Vec<f32> = at.split(',').filter_map(|x| x.parse().ok()).collect();
            let feet = Vec3::new(v[0], v[1], v[2]);
            for node in grid.floors_in([feet.x - 0.5, feet.z - 0.5, feet.x + 0.5, feet.z + 0.5]) {
                let p = grid.position(node);
                if (p.y - feet.y).abs() < 1.0 {
                    eprintln!("floor {node} at {p:?}: can_stand {} headroom {:.2}", grid.can_stand(node), grid.headroom(node));
                }
            }
        }
        let low_floors = (0..grid.len() as NodeId).filter(|&n| !grid.can_stand(n)).count();
        let mut rng = crate::v026g::bots::rng::Rng::new(7);
        let (mut routes, mut legs, mut standing_legs, mut under_low) = (0u64, 0u64, 0u64, 0u64);
        let mut examples = Vec::new();
        while routes < 20_000 {
            let a = rng.below(grid.len()) as NodeId;
            let b = rng.below(grid.len()) as NodeId;
            if grid.position(a).distance_xz(grid.position(b)) > 40.0 {
                continue;
            }
            let Some(route) = plan(grid, a, b) else { continue };
            routes += 1;
            for k in 1..route.points.len() {
                let (from, to) = (route.points[k - 1], route.points[k]);
                if to.jump.is_some() {
                    continue;
                }
                legs += 1;
                if to.low {
                    continue;
                }
                standing_legs += 1;
                let crossed = std::cell::RefCell::new(Vec::new());
                grid.walks_straight(from.node, to.node, f32::INFINITY, |n| {
                    crossed.borrow_mut().push(n);
                    true
                });
                if let Some(&n) = crossed.borrow().iter().find(|&&n| !grid.can_stand(n)) {
                    under_low += 1;
                    if examples.len() < 10 {
                        examples.push((from.at, to.at, grid.position(n)));
                    }
                }
            }
        }
        eprintln!(
            "LOWPULL {project}: {low_floors} of {} floors without standing room; {routes} routes, {legs} walked legs, {standing_legs} not marked low, {under_low} of them crossing a floor without standing room",
            grid.len()
        );
        for (a, b, n) in examples {
            eprintln!("  leg {a:?} -> {b:?} crosses {n:?}");
        }
    }

    /// [`PastDrop::Landed`]: a body still on a drop's top past which the drop's landing lies on the ground plane (a walk-off
    /// 0.7 m across and 3 m down, Mamayev Kurgan's) is on the drop's own leg, heading for the landing; with
    /// [`PastDrop::Window`] it is on the leg after the landing, heading for its end. Once down it is on that leg with either.
    #[test]
    fn a_body_on_a_drops_top_is_not_on_the_legs_past_its_landing() {
        let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let route = Route::new(vec![wp(0.0, 3.0, 0.0), wp(5.0, 3.0, 0.0), wp(4.5, 0.0, 0.5), wp(2.5, 0.0, 3.0)]);
        let on = |past_drop: PastDrop, path: &[Vec3]| {
            let mut route = route.clone();
            route.set_past_drop(past_drop);
            for &feet in path {
                route.progress(feet);
            }
            route.segment()
        };
        // Along the top to the edge, a little past the landing on the ground plane, braked back.
        let top = [Vec3::new(2.0, 3.0, 0.0), Vec3::new(4.6, 3.0, 0.3), Vec3::new(4.4, 3.0, 0.62), Vec3::new(4.9, 3.0, 0.05)];
        assert_eq!(on(PastDrop::Window, &top), 2, "the window puts it on the leg past the landing");
        assert_eq!(on(PastDrop::Landed, &top), 1, "landed: on the drop's leg");
        // Down on the landing and on.
        let down = [Vec3::new(2.0, 3.0, 0.0), Vec3::new(4.6, 3.0, 0.3), Vec3::new(4.4, 0.0, 0.62)];
        assert_eq!(on(PastDrop::Window, &down), 2);
        assert_eq!(on(PastDrop::Landed, &down), 2);
    }

    /// [drop give-ups] The route's own walk-off is within reach from the forecast's reach before its take-off through its leg, and
    /// not before or after; a route with no walk-off has none. The level_02 walk-off of fix-builder's diagnostic match:
    /// (11.20, 19.40, 37.97) to (9.95, 16.18, 39.22).
    #[test]
    fn a_walk_off_is_within_from_its_reach_through_its_leg() {
        let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let (take_off, landing) = (Vec3::new(11.20, 19.40, 37.97), Vec3::new(9.95, 16.18, 39.22));
        let mut route = Route::new(vec![wp(16.20, 19.40, 37.97), wp(take_off.x, take_off.y, take_off.z), wp(landing.x, landing.y, landing.z), wp(6.0, 16.18, 39.22)]);
        route.walk_offs = vec![WalkOffRelease { take_off, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding }];
        // The take-off is 5 m along: from 4 m on (1 m before it) through its leg (to 5 + 1.77 m), not at 3.9 m nor past the landing.
        assert!(!route.walk_off_within(3.9, 1.0));
        assert!(route.walk_off_within(4.05, 1.0));
        assert!(route.walk_off_within(5.0, 1.0));
        assert!(route.walk_off_within(6.5, 1.0));
        assert!(!route.walk_off_within(7.0, 1.0));
        let mut plain = route.clone();
        plain.walk_offs.clear();
        assert!(!plain.walk_off_within(5.0, 1.0));
        // [fix-lip] Past the landing's flat place with the take-off within reach behind (a body just over the edge, measured on the
        // next leg): still the route's drop; not with the take-off out of reach behind.
        assert!(route.walk_off_within(6.9, 2.0));
        assert!(!route.walk_off_within(7.5, 2.0));
        assert!(route.walk_off_behind(6.9, 2.0) && route.walk_off_behind(5.5, 1.0) && !route.walk_off_behind(4.5, 1.0));
    }

    /// [drop give-ups] A stop forecast is the route's walk-off only while it keeps to the route's line until it is down: walked on
    /// along the line over the take-off it is, side-stepped off the line before its fall it is not, and with no walk-off ahead
    /// nothing is. The route: along +x to the take-off (11.20, 19.40, 37.97), down to (9.95, 16.18, 39.22).
    #[test]
    fn a_forecast_is_the_walk_offs_only_on_the_routes_line() {
        let wp = |x: f32, y: f32, z: f32| Waypoint { at: Vec3::new(x, y, z), node: 0, jump: None, low: false };
        let (take_off, landing) = (Vec3::new(11.20, 19.40, 37.97), Vec3::new(9.95, 16.18, 39.22));
        let mut route = Route::new(vec![wp(16.20, 19.40, 37.97), wp(take_off.x, take_off.y, take_off.z), wp(landing.x, landing.y, landing.z), wp(6.0, 16.18, 39.22)]);
        route.walk_offs = vec![WalkOffRelease { take_off, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding }];
        let up = |x: f32, z: f32| Vec3::new(x, 19.40, z);
        // From 1.6 m before the take-off: on along the line, over it and down the leg.
        let on = [up(12.80, 37.97), up(12.30, 37.97), up(11.80, 37.98), up(11.30, 38.00), Vec3::new(10.90, 18.90, 38.25), Vec3::new(10.60, 17.80, 38.55)];
        assert!(route.walk_off_path_on_line(3.4, 2.05, &on, 0.3));
        // The same start, stepped off to the side (+z) before the take-off: 0.45 m off the line while still up.
        let side = [up(12.80, 37.97), up(12.60, 38.17), up(12.40, 38.42), Vec3::new(12.30, 18.20, 38.60)];
        assert!(!route.walk_off_path_on_line(3.4, 2.05, &side, 0.3));
        // Out of reach of the take-off: not the drop's.
        assert!(!route.walk_off_path_on_line(1.0, 2.05, &on, 0.3));
        let mut plain = route.clone();
        plain.walk_offs.clear();
        assert!(!plain.walk_off_path_on_line(3.4, 2.05, &on, 0.3));
    }

    #[test]
    fn a_stretch_of_a_route_is_replaced_by_a_detour_and_the_rest_is_kept() {
        let wp = |x: f32, z: f32| Waypoint { at: Vec3::new(x, 0.0, z), node: 0, jump: None, low: false };
        let plain = Route::new(vec![wp(0.0, 0.0), wp(30.0, 0.0), wp(60.0, 0.0), wp(90.0, 0.0)]);
        // The stretch 20-70 m goes round by z = 10.
        let mid = Route::new(vec![wp(20.0, 0.0), wp(30.0, 10.0), wp(60.0, 10.0), wp(70.0, 0.0)]);
        let round = plain.spliced(20.0, 70.0, &mid);
        let xs: Vec<(f32, f32)> = round.points().iter().map(|p| (p.at.x, p.at.z)).collect();
        assert_eq!(
            xs,
            vec![(0.0, 0.0), (20.0, 0.0), (30.0, 10.0), (60.0, 10.0), (70.0, 0.0), (90.0, 0.0)]
        );
        // 20 m, the detour's own length, 20 m.
        assert!((round.length() - (20.0 + mid.length() + 20.0)).abs() < 0.01, "{}", round.length());
        assert!(round.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", round.floors);
        // No corner at the cut: the first corner after it is kept.
        let whole = plain.spliced(0.0, 90.0, &Route::new(vec![wp(0.0, 0.0), wp(90.0, 5.0)]));
        assert_eq!(whole.points().len(), 2);
    }

    #[test]
    fn a_rest_point_on_a_lip_is_moved_inward_to_a_floor_off_the_edge() {
        use crate::v026g::bots::body::tests::floor;
        use mapdata::Body;
        // A 20 m deck at height 5 over a ground 5 m lower: a drop along x = 10.
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 5.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 0.0));
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
        // On the lip (0.1 m from the edge): moved inward (west), to a floor that is not a lip and not near one.
        let on_edge = Vec3::new(9.9, 5.0, 5.0);
        let moved = off_lip(&grid, on_edge).expect("a lip");
        assert!(moved.x < on_edge.x - 0.4 && moved.x > on_edge.x - REST_SHIFT_M - 0.01, "{moved:?}");
        let node = grid.locate(moved, 0.3).unwrap();
        assert!(!grid.is_lip(node) && !grid.near_lip(node));
        // Well inside the deck, or on the ground below: left as it is.
        assert_eq!(off_lip(&grid, Vec3::new(5.0, 5.0, 5.0)), None);
        assert_eq!(off_lip(&grid, Vec3::new(15.0, 0.0, 5.0)), None);
    }

    /// The planner marks the drops a sprint carries over the harmless fall: a 4 m ledge over a strip 3.8 m wide with a
    /// pit beyond it is unsafe at a sprint (the flight clears the strip), a 3 m ledge is safe, and a route made by
    /// hand (no grid) has every drop unsafe.
    #[test]
    fn a_drop_the_sprint_flies_past_its_landing_is_unsafe_and_a_plain_ledge_is_not() {
        use crate::v026g::bots::body::tests::floor;
        use mapdata::Body;
        let route_over = |deck: f32, strip: Option<f32>| {
            let mut tris = floor(0.0, 0.0, 10.0, 10.0, deck).to_vec();
            match strip {
                Some(pit) => {
                    tris.extend(floor(10.0, 0.0, 13.8, 10.0, 0.0));
                    tris.extend(floor(13.8, 0.0, 24.0, 10.0, pit));
                }
                None => tris.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0)),
            }
            let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::default());
            let from = grid.locate(Vec3::new(5.0, deck, 5.0), 0.3).unwrap();
            let to = grid.locate(Vec3::new(11.5, 0.0, 5.0), 0.3).unwrap();
            plan(&grid, from, to).expect("a way down")
        };
        let strip = route_over(4.0, Some(-3.5));
        let ledge = route_over(3.0, None);
        let truth = DropTruth::Height;
        assert!(!strip.drop_landings(0.0, 10.0, truth).is_empty() && !ledge.drop_landings(0.0, 10.0, truth).is_empty());
        assert!(strip.sprint_unsafe_drop(0.0, 10.0, truth), "the sprint flies past the strip");
        assert!(!ledge.sprint_unsafe_drop(0.0, 10.0, truth), "a 3 m ledge is harmless at a sprint");
        let by_hand = Route::new(ledge.points().to_vec());
        assert!(by_hand.sprint_unsafe_drop(0.0, 10.0, truth), "none known: unsafe");
    }

    /// A descent by walk links (stairs of 0.5 m steps, 2 m down in 16 m) is a descent of a lip's height between the corners
    /// of the planner's route, but no drop: its record says so (`DropRecord::Walk`), so the sprint is not let go of for it
    /// (`Feel::drop_walk`). A 3 m ledge in the same place is a drop with a record. The routes made from another one keep
    /// the record.
    #[test]
    fn a_descent_by_walk_links_is_no_drop_and_a_record_survives_a_splice() {
        use crate::v026g::bots::body::tests::floor;
        use mapdata::Body;
        let stairs = || {
            let mut tris = Vec::new();
            for (k, h) in [2.0, 1.5, 1.0, 0.5].into_iter().enumerate() {
                tris.extend(floor(4.0 * k as f32, 0.0, 4.0 * (k as f32 + 1.0), 10.0, h));
            }
            tris.extend(floor(16.0, 0.0, 24.0, 10.0, 0.0));
            tris
        };
        let route_of = |tris: &[mapdata::Triangle], from: Vec3, to: Vec3| {
            let grid = mapdata::WalkGrid::build(tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::default());
            let a = grid.locate(from, 0.3).unwrap();
            let b = grid.locate(to, 0.3).unwrap();
            plan(&grid, a, b).expect("a way down")
        };
        let walked = route_of(&stairs(), Vec3::new(2.0, 2.0, 5.0), Vec3::new(20.0, 0.0, 5.0));
        let ahead = walked.drop_landings(0.0, 30.0, DropTruth::Height);
        assert_eq!(walked.drop_record(0.0, 30.0, DropTruth::Height), if ahead.is_empty() { DropRecord::None } else { DropRecord::Walk }, "{ahead:?}");
        // By the links the stairs have no drop at all.
        assert!(walked.drop_landings(0.0, 30.0, DropTruth::Links).is_empty());
        assert_eq!(walked.drop_record(0.0, 30.0, DropTruth::Links), DropRecord::None);
        // A ledge: a drop with a record, kept over a splice by a detour.
        let mut ledge = floor(0.0, 0.0, 10.0, 10.0, 3.0).to_vec();
        ledge.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0));
        let drop = route_of(&ledge, Vec3::new(5.0, 3.0, 5.0), Vec3::new(20.0, 0.0, 5.0));
        assert_eq!(drop.drop_record(0.0, 30.0, DropTruth::Height), DropRecord::Safe);
        assert_eq!(drop.drop_record(0.0, 30.0, DropTruth::Links), DropRecord::Safe);
        let detour = Route::new(vec![
            Waypoint { at: Vec3::new(1.0, 3.0, 5.0), node: 0, jump: None, low: false },
            Waypoint { at: Vec3::new(2.0, 3.0, 6.0), node: 0, jump: None, low: false },
            Waypoint { at: Vec3::new(3.0, 3.0, 5.0), node: 0, jump: None, low: false },
        ]);
        let spliced = drop.spliced(1.0, 3.0, &detour);
        assert_eq!(spliced.drop_record(0.0, 30.0, DropTruth::Height), DropRecord::Safe, "the record survives a splice");
        assert_eq!(spliced.drop_record(0.0, 30.0, DropTruth::Links), DropRecord::Safe, "the record survives a splice");
    }

    /// A Drop link of the planner under a lip's height (the client's step is 0.8 m, a lip 1.0) is a drop by the links
    /// and none by the height, so the lip guard's planned landings, the drop aim and the landing watch miss it; a
    /// 2 m stair is the other way round.
    #[test]
    fn a_drop_link_under_a_lips_height_is_a_drop_by_the_links_only() {
        use crate::v026g::bots::body::tests::floor;
        use mapdata::Body;
        let route_over = |deck: f32| {
            let mut tris = floor(0.0, 0.0, 10.0, 10.0, deck).to_vec();
            tris.extend(floor(10.0, 0.0, 24.0, 10.0, 0.0));
            let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 24.0, 10.0], 0.25, Body::client());
            let from = grid.locate(Vec3::new(5.0, deck, 5.0), 0.3).unwrap();
            let to = grid.locate(Vec3::new(20.0, 0.0, 5.0), 0.3).unwrap();
            plan(&grid, from, to).expect("a way down")
        };
        let shallow = route_over(0.9);
        assert!(shallow.drop_landings(0.0, 30.0, DropTruth::Height).is_empty(), "under a lip's height");
        assert_eq!(shallow.drop_landings(0.0, 30.0, DropTruth::Links).len(), 1, "a Drop link");
        assert!(shallow.next_drop(0.0, 30.0, DropTruth::Links).is_some());
        let at = shallow.next_drop_edge_along(0.0, 30.0, DropTruth::Links).expect("its edge");
        assert!(shallow.left_drop_edge(at - 0.1, at + 0.1, DropTruth::Links));
        assert!(!shallow.left_drop_edge(at - 0.1, at + 0.1, DropTruth::Height));
        let deep = route_over(3.0);
        for truth in [DropTruth::Height, DropTruth::Links] {
            assert_eq!(deep.drop_landings(0.0, 30.0, truth).len(), 1, "{truth:?}");
        }
    }

    #[test]
    fn a_body_on_no_floor_plans_from_the_floor_it_drops_to_within_five_metres() {
        let grid = walled();
        let feet = Vec3::new(10.0, 3.0, 10.0);
        // 3 m over the floor: `locate` sees floors 2.5 m under the feet at most.
        assert!(grid.locate(feet, 1.5).is_none());
        let from = stranded_floor(&grid, feet).expect("a floor 3 m under");
        assert!(grid.position(from).y.abs() < 0.2 && grid.position(from).distance_xz(feet) < 0.3);
        // 5.5 m up the drop would hurt (`docs/notes/fall_damage.md`): no start. Nor from under the floor.
        assert!(stranded_floor(&grid, Vec3::new(10.0, 5.5, 10.0)).is_none());
        assert!(stranded_floor(&grid, Vec3::new(10.0, -1.0, 10.0)).is_none());
        let to = grid.locate(Vec3::new(30.0, 0.0, 10.0), 1.0).unwrap();
        let mut route = plan(&grid, from, to).unwrap().from_stand(feet);
        assert_eq!(route.points()[0].at, feet);
        assert!(route.floors.windows(2).all(|w| w[0].0 <= w[1].0), "{:?}", route.floors);
        // The body on its stand is on the route, and so is it on the floor it landed on, half a metre on.
        let (s, off) = route.progress(feet);
        assert!(s < 0.01 && off < 0.01, "{s} {off}");
        let (_, off) = route.progress(Vec3::new(10.5, 0.0, 10.0));
        assert!(off < 1.0, "{off}");
    }

    #[test]
    fn a_path_round_a_wall_is_pulled_to_a_few_corners() {
        let grid = walled();
        let from = grid.locate(Vec3::new(10.0, 0.0, 10.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(30.0, 0.0, 10.0), 1.0).unwrap();
        let path = grid.path(from, to).unwrap();
        let route = plan(&grid, from, to).unwrap();
        // Cell by cell the path has a hundred-odd floors; pulled straight,
        // a few corners at the wall's end.
        assert!(path.nodes.len() > 80, "{}", path.nodes.len());
        assert!(
            (3..=6).contains(&route.points().len()),
            "{:?}",
            route.points()
        );
        // Each leg is walkable straight, and it goes round past z = 30.
        for pair in route.points().windows(2) {
            assert!(straight(&grid, pair[0].node, pair[1].node));
        }
        assert!(route.points().iter().any(|point| point.at.z > 30.0));
        // About as long as the grid path, shorter than its zig-zag.
        assert!(route.length() <= path.cost + 0.01);
        assert!(route.length() > 2.0 * (20.0_f32.hypot(10.0)) - 1.0);
        // A line through the wall is not straight.
        assert!(!straight(&grid, from, to));
        // On open floor the route is one line.
        let near = grid.locate(Vec3::new(12.0, 0.0, 25.0), 1.0).unwrap();
        assert_eq!(plan(&grid, from, near).unwrap().points().len(), 2);
    }

    /// Lines between random floors, over all floors and with round holes
    /// shut: [`WalkGrid::walks_straight`] answers as the check by the
    /// floors' places did, on `grid`; how many were straight, and the
    /// microseconds of each check (the new, the old).
    fn straight_as_before(
        grid: &WalkGrid,
        seed: u64,
        pairs: usize,
        near_m: f32,
    ) -> (usize, f64, f64) {
        let mut rng = crate::v026g::bots::rng::Rng::new(seed);
        let mut lines = Vec::with_capacity(pairs);
        while lines.len() < pairs {
            let a = rng.below(grid.len()) as NodeId;
            let b = rng.below(grid.len()) as NodeId;
            let (pa, pb) = (grid.position(a), grid.position(b));
            if pa.distance_xz(pb) > near_m {
                continue;
            }
            let holes: Vec<Vec3> = (0..lines.len() % 3)
                .map(|_| pa + (pb - pa) * rng.range(0.2, 0.8))
                .collect();
            lines.push((a, b, holes));
        }
        let allowed = |holes: &[Vec3], n: NodeId| {
            let p = grid.position(n);
            holes.iter().all(|h| h.distance_xz(p) > 1.0)
        };
        // Each check over every line, in turns, the best of three: the
        // same lines in the same order, the caches as warm for both.
        let (mut new, mut old) = (Vec::new(), Vec::new());
        let (mut new_us, mut old_us) = (f64::MAX, f64::MAX);
        for _ in 0..3 {
            let started = std::time::Instant::now();
            new = lines
                .iter()
                .map(|(a, b, holes)| straight_where(grid, *a, *b, |n| allowed(holes, n)))
                .collect();
            new_us = new_us.min(started.elapsed().as_secs_f64() * 1e6);
            let started = std::time::Instant::now();
            old = lines
                .iter()
                .map(|(a, b, holes)| straight_by_places(grid, *a, *b, |n| allowed(holes, n)))
                .collect();
            old_us = old_us.min(started.elapsed().as_secs_f64() * 1e6);
        }
        for (k, (a, b, holes)) in lines.iter().enumerate() {
            assert_eq!(new[k], old[k], "floors {a} to {b}, holes {holes:?}");
        }
        let straight_lines = new.iter().filter(|&&straight| straight).count();
        (straight_lines, new_us / pairs as f64, old_us / pairs as f64)
    }

    #[test]
    fn straight_lines_are_checked_as_before() {
        let grid = walled();
        let (straight_lines, _, _) = straight_as_before(&grid, 7, 20_000, 45.0);
        // Both answers are met often.
        assert!(
            (2_000..18_000).contains(&straight_lines),
            "{straight_lines} of 20000 straight"
        );
    }

    /// [`straight_lines_are_checked_as_before`] on the real maps, only
    /// with `SRP_MAPDATA_DIR`, and the time of a check:
    ///
    /// ```text
    /// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_straight_lines -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn real_straight_lines() {
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        for project in [
            "level_06/day_2",
            "level_01/day_4",
            "level_03/day_3",
            "level_02/day_2",
        ] {
            let map =
                mapdata::MapData::read(&dir.join(mapdata::format::file_name(project))).unwrap();
            let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
            let (straight_lines, new_us, old_us) =
                straight_as_before(&world.grid, 11, 100_000, 45.0);
            eprintln!(
                "{project}: {straight_lines} of 100000 straight, the same answers; \
                 {new_us:.2} µs a check, was {old_us:.2}"
            );
        }
    }

    #[test]
    fn progress_and_points_along_a_route() {
        let p = |x, z| Waypoint {
            at: Vec3::new(x, 0.0, z),
            node: 0,
            jump: None,
            low: false,
        };
        let mut route = Route::new(vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
        assert_eq!(route.length(), 20.0);
        let (s, off) = route.progress(Vec3::new(4.0, 0.0, 1.0));
        assert!((s - 4.0).abs() < 1e-4 && (off - 1.0).abs() < 1e-4);
        assert_eq!(route.point_at(15.0), Vec3::new(10.0, 0.0, 5.0));
        assert_eq!(route.point_at(99.0), Vec3::new(10.0, 0.0, 10.0));
        // A right angle at the corner, 6 m ahead.
        let (ahead, corner) = route.straight_ahead(4.0, 0.5);
        assert!((ahead - 6.0).abs() < 1e-4 && corner == Some(1));
        assert!((route.turn_at(1) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        // Progress never goes back to an earlier segment.
        let (s, _) = route.progress(Vec3::new(10.5, 0.0, 6.0));
        assert!((s - 16.0).abs() < 1e-4);
        let (s, _) = route.progress(Vec3::new(5.0, 0.0, 0.0));
        assert!(s >= 10.0, "{s}");
    }

    /// The landings of the route's drops of a metre or more within reach, and no step, jump or short drop.
    #[test]
    fn the_landings_of_a_routes_drops_are_found_within_reach() {
        let p = |x, y, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(Leap::Ledge),
            low: false,
        };
        // Along, down 0.5 m (a curb), along, down 2 m (a drop), along, up 1.2 m by a jump, along.
        let route = Route::new(vec![
            p(0.0, 3.0, false),
            p(4.0, 3.0, false),
            p(4.5, 2.5, false),
            p(8.0, 2.5, false),
            p(9.0, 0.5, false),
            p(14.0, 0.5, false),
            p(15.0, 1.7, true),
        ]);
        let truth = DropTruth::Height;
        assert_eq!(route.drop_landings(0.0, 20.0, truth), vec![Vec3::new(9.0, 0.5, 0.0)]);
        // The drop's leg starts about 8 m along: out of reach from the start, in reach from 3 m.
        assert!(route.drop_landings(0.0, 6.0, truth).is_empty());
        assert_eq!(route.drop_landings(3.0, 6.0, truth).len(), 1);
        // On the drop's leg, and past it, none behind it.
        assert_eq!(route.drop_landings(8.5, 1.0, truth).len(), 1);
        assert!(route.drop_landings(10.0, 20.0, truth).is_empty());
    }

    /// The edge of a route's drop is crossed by the tick whose progress goes over its take-off: not the curb's, not a
    /// jump's, not a tick before it, and not a new route's far-off progress.
    #[test]
    fn the_edge_of_a_routes_drop_is_crossed_once() {
        let p = |x, y, jump: bool| Waypoint {
            at: Vec3::new(x, y, 0.0),
            node: 0,
            jump: jump.then_some(Leap::Ledge),
            low: false,
        };
        let route = Route::new(vec![
            p(0.0, 3.0, false),
            p(4.0, 3.0, false),
            p(4.5, 2.5, false),
            p(8.0, 2.5, false),
            p(9.0, 0.5, false),
            p(14.0, 0.5, false),
            p(15.0, 1.7, true),
        ]);
        let (curb, edge, jump) = (route.along[1], route.along[3], route.along[5]);
        for truth in [DropTruth::Height, DropTruth::Links] {
            assert!(!route.left_drop_edge(curb - 0.1, curb + 0.1, truth));
            assert!(route.left_drop_edge(edge - 0.1, edge + 0.1, truth));
            assert!(!route.left_drop_edge(edge - 0.3, edge - 0.1, truth));
            assert!(!route.left_drop_edge(edge + 0.1, edge + 0.3, truth));
            // Backwards, or a step too long for a walk, is no crossing.
            assert!(!route.left_drop_edge(edge + 0.1, edge - 0.1, truth));
            assert!(!route.left_drop_edge(edge - 2.0, edge + 2.0, truth));
            // The jump's take-off is no drop.
            assert!(!route.left_drop_edge(jump - 0.1, jump + 0.1, truth));
        }
    }

    /// A body that fell off a walkway its route goes on along is off the
    /// route, though the walkway is right over it on the ground plane; one
    /// a step under it or a jump's rise over it is on it.
    #[test]
    fn a_body_on_the_floor_under_its_route_is_off_it() {
        let p = |x, y, z| Waypoint {
            at: Vec3::new(x, y, z),
            node: 0,
            jump: None,
            low: false,
        };
        // Up a ramp from x 20 to x 12, then along a walkway 3 m up to x 0.
        let route = Route::new(vec![p(20.0, 0.0, 0.0), p(12.0, 3.0, 0.0), p(0.0, 3.0, 0.0)]);
        let fell = Vec3::new(8.0, 0.0, 0.7);
        let mut on_walkway = route.clone();
        on_walkway.progress(Vec3::new(10.0, 3.0, 0.0));
        let (_, off) = on_walkway.clone().progress(fell);
        assert!(off.is_infinite(), "{off}");
        for y in [2.4, 3.0, 4.4] {
            let (s, off) = on_walkway.clone().progress(Vec3::new(8.0, y, 0.7));
            assert!(
                (s - 12.0).abs() < 1e-3 && (off - 0.7).abs() < 1e-3,
                "{y}: {s} {off}"
            );
        }
        // 1.4 m under the walked walkway is a fall off it, though a jump's rise is less.
        let (_, off) = on_walkway.clone().progress(Vec3::new(8.0, 1.6, 0.7));
        assert!(off.is_infinite(), "{off}");
        // On the ramp's foot the ramp is the leg it is on.
        let (s, off) = route.clone().progress(Vec3::new(18.0, 0.2, 0.5));
        assert!(
            (s - 2.0).abs() < 1e-3 && (off - 0.5).abs() < 1e-3,
            "{s} {off}"
        );
    }

    /// A body falling down its route's own drop is on the route while in
    /// the air past the drop's foot; one as high over the route further on
    /// (on a walkway over it) is off it.
    #[test]
    fn a_body_falling_down_its_routes_drop_is_on_it() {
        let p = |x, y, z| Waypoint {
            at: Vec3::new(x, y, z),
            node: 0,
            jump: None,
            low: false,
        };
        // Along a walkway 3 m up to x 10, down to the ground at x 10.5, on
        // to x 20.
        let route = Route::new(vec![
            p(0.0, 3.0, 0.0),
            p(10.0, 3.0, 0.0),
            p(10.5, 0.0, 0.0),
            p(20.0, 0.0, 0.0),
        ]);
        let mut falling = route.clone();
        falling.progress(Vec3::new(9.0, 3.0, 0.0));
        for (x, y) in [(10.5, 2.8), (11.5, 2.0), (12.5, 0.5)] {
            let (s, off) = falling.clone().progress(Vec3::new(x, y, 0.2));
            assert!(
                (s - x).abs() < 1e-3 && (off - 0.2).abs() < 1e-3,
                "{x} {y}: {s} {off}"
            );
        }
        let mut further = route.clone();
        further.progress(Vec3::new(15.0, 0.0, 0.0));
        let (_, off) = further.progress(Vec3::new(16.0, 3.0, 0.2));
        assert!(off.is_infinite(), "{off}");
        // Fallen off the walkway at x 6: from there; on the ground past the
        // drop, or under the walkway far across, it fell from nowhere.
        let mut walking = route.clone();
        walking.progress(Vec3::new(5.0, 3.0, 0.0));
        let from = walking.fell_from(Vec3::new(6.0, 0.0, 1.0)).unwrap();
        assert!(
            (from - Vec3::new(6.0, 3.0, 0.0)).length() < 1e-3,
            "{from:?}"
        );
        assert_eq!(walking.fell_from(Vec3::new(6.0, 0.0, 4.0)), None);
        assert_eq!(further.fell_from(Vec3::new(16.0, 0.0, 1.0)), None);
    }

    /// A body 1.1 m under a walked leg's floor (fallen into a hole beside
    /// it) is off the route at once; the same under a jump leg is still on
    /// it (the jump's floor rises along it), and one a step under a walked
    /// leg (on the lower of two stairs) is on it.
    #[test]
    fn a_body_a_step_and_more_under_a_walked_leg_is_off_it() {
        let p = |x, y, z, jump: bool| Waypoint {
            at: Vec3::new(x, y, z),
            node: 0,
            jump: jump.then_some(Leap::Ledge),
            low: false,
        };
        let walked = Route::new(vec![p(0.0, 1.1, 0.0, false), p(10.0, 1.1, 0.0, false)]);
        let (_, off) = walked.clone().progress(Vec3::new(5.0, 0.0, 0.3));
        assert!(off.is_infinite(), "1.1 m under a walked leg: {off}");
        let (_, off) = walked.clone().progress(Vec3::new(5.0, 0.4, 0.3));
        assert!((off - 0.3).abs() < 1e-3, "0.7 m under: {off}");
        assert!(walked.clone().fell_from(Vec3::new(5.0, 0.0, 0.3)).is_some());
        let jumped = Route::new(vec![p(0.0, 0.0, 0.0, false), p(1.0, 1.05, 0.0, true)]);
        let (_, off) = jumped.clone().progress(Vec3::new(0.9, 0.0, 0.0));
        assert!(off.abs() < 1e-3, "short of a jump's landing: {off}");
    }

    /// A pulled leg keeps the heights of the floors it passes over, not
    /// only of its ends: a leg over a rise is not off for a body on top.
    #[test]
    fn a_pulled_leg_has_the_heights_of_its_floors() {
        use crate::v026g::bots::body::tests::floor;
        // A flat floor with a gentle mound (0.4 m over 4 m each way).
        let mut triangles = floor(0.0, 0.0, 30.0, 10.0, 0.0).to_vec();
        let walker = mapdata::WalkerBehaviour::BySlope;
        let tri = |a: Vec3, b: Vec3, c: Vec3| mapdata::Triangle {
            v: [a, b, c],
            walker,
        };
        for (x0, x1, y0, y1) in [(11.0, 15.0, 0.01, 1.8), (15.0, 19.0, 1.8, 0.01)] {
            let (a, b) = (Vec3::new(x0, y0, 0.0), Vec3::new(x1, y1, 0.0));
            let (c, d) = (Vec3::new(x1, y1, 10.0), Vec3::new(x0, y0, 10.0));
            triangles.push(tri(a, b, c));
            triangles.push(tri(a, c, d));
        }
        let grid = WalkGrid::build(
            &triangles,
            [0.0, 0.0, 30.0, 10.0],
            0.25,
            mapdata::Body::default(),
        );
        let from = grid.locate(Vec3::new(5.0, 0.0, 5.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(25.0, 0.0, 5.0), 1.0).unwrap();
        let mut route = plan(&grid, from, to).unwrap();
        let top = grid.locate(Vec3::new(15.0, 1.8, 5.0), 1.0).unwrap();
        let (s, off) = route.progress(grid.position(top));
        assert!(
            off < 1.0 && (8.0..12.0).contains(&s),
            "{s} {off}: {:?}",
            route.points()
        );
    }

    /// A goal under a floor or in the air over one (as a play computes it
    /// at another body's height) still has a floor to plan to, within
    /// [`GOAL_RISE_M`]; one far over any floor has none.
    #[test]
    fn a_goal_off_its_floor_plans_to_the_nearest_floor() {
        use crate::v026g::bots::body::tests::floor;
        let triangles = floor(0.0, 0.0, 10.0, 10.0, 3.0).to_vec();
        let grid = WalkGrid::build(
            &triangles,
            [0.0, 0.0, 10.0, 10.0],
            0.25,
            mapdata::Body::default(),
        );
        // At the feet: as `locate` has it.
        let on = Vec3::new(5.0, 3.0, 5.0);
        assert_eq!(goal_floor(&grid, on), grid.locate(on, GOAL_REACH_M));
        // 2 m under the floor and 5 m over it: `locate` finds none.
        for y in [1.0, 8.0] {
            let at = Vec3::new(5.0, y, 5.0);
            assert_eq!(grid.locate(at, GOAL_REACH_M), None);
            let node = goal_floor(&grid, at).unwrap();
            let p = grid.position(node);
            assert!((p.y - 3.0).abs() < 0.1 && p.distance_xz(at) < 0.3, "{p:?}");
        }
        // 2 m beyond the floor's edge, under it: the edge.
        let p = grid.position(goal_floor(&grid, Vec3::new(12.0, 1.0, 5.0)).unwrap());
        assert!(p.x > 9.0 && p.distance_xz(Vec3::new(12.0, 1.0, 5.0)) <= GOAL_REACH_M);
        // Too far over it.
        assert_eq!(
            goal_floor(&grid, Vec3::new(5.0, 3.0 + GOAL_RISE_M + 1.0, 5.0)),
            None
        );
    }

    /// The search budget a real way needs, only with `SRP_MAPDATA_DIR`:
    /// random pairs of floors 10-150 m apart on each map, the least of a
    /// few budgets that finds the way, and the time of a full search.
    ///
    /// ```text
    /// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_search_budget -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn real_search_budget() {
        use crate::v026g::bots::rng::Rng;
        use mapdata::Search;
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        const BUDGETS: [usize; 7] = [5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 500_000];
        for level in 1..=8 {
            let project = format!("level_{level:02}/day_2");
            let map =
                mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
            let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
            let grid = &world.grid;
            let mut rng = Rng::new(level);
            let (mut needed, mut none, mut over) = ([0usize; BUDGETS.len()], 0, 0);
            let (mut found_us, mut found_n, mut worst_us) = (0.0, 0, 0.0f64);
            let mut tried = 0;
            while tried < 300 {
                let a = rng.below(grid.len()) as NodeId;
                let b = rng.below(grid.len()) as NodeId;
                let d = grid.position(a).distance_xz(grid.position(b));
                if !(10.0..=150.0).contains(&d) || !grid.may_reach(a, b) {
                    continue;
                }
                tried += 1;
                let started = std::time::Instant::now();
                let full = grid.search(a, b, |_| true, usize::MAX);
                let us = started.elapsed().as_secs_f64() * 1e6;
                worst_us = worst_us.max(us);
                if !matches!(full, Search::Found(_)) {
                    none += 1;
                    continue;
                }
                found_us += us;
                found_n += 1;
                match BUDGETS.iter().position(|&budget| {
                    matches!(grid.search(a, b, |_| true, budget), Search::Found(_))
                }) {
                    Some(k) => needed[k] += 1,
                    None => over += 1,
                }
            }
            eprintln!(
                "{project}: {} floors; of {tried} pairs in one piece, {none} with no way; ways found within {:?}: {:?}, more {over}; full search {:.0} µs on average when found, worst {:.0} µs",
                grid.len(),
                BUDGETS,
                needed,
                found_us / found_n.max(1) as f64,
                worst_us
            );
        }
    }

    /// The regions' search ([`mapdata::regions`]) against the search of
    /// the whole grid on the real maps, only with `SRP_MAPDATA_DIR`: random
    /// pairs of floors 10-150 m apart, with no filter and with round
    /// "anomalies" shut (8 of 6 m on the way): the same answer on whether
    /// there is a way, the route's cost, the time.
    ///
    /// ```text
    /// SRP_MAPDATA_DIR=<dir> cargo test -p match-server --release real_route_search -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "a measurement; needs SRP_MAPDATA_DIR"]
    fn real_route_search() {
        use crate::v026g::bots::rng::Rng;
        use mapdata::Search;
        use mapdata::regions::Stage;
        let Some(dir) = crate::v026g::bots::tests::real_maps::dir() else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        for level in 1..=8 {
            let project = format!("level_{level:02}/day_2");
            let map =
                mapdata::MapData::read(&dir.join(mapdata::format::file_name(&project))).unwrap();
            let started = std::time::Instant::now();
            let world = mapdata::World::build(map, mapdata::CELL, mapdata::Body::default());
            let built = started.elapsed().as_secs_f32();
            let grid = &world.grid;
            let regions = mapdata::regions::Regions::build(grid, None);
            let mut rng = Rng::new(level);
            for filtered in [false, true] {
                let (mut tried, mut differ, mut worse) = (0, 0, 0usize);
                let (mut ratio_sum, mut ratio_max, mut found) = (0.0f64, 0.0f64, 0);
                let (mut whole_us, mut regions_us, mut regions_worst) = (0.0, 0.0, 0.0f64);
                let mut stages = [0usize; 4];
                while tried < 300 {
                    let a = rng.below(grid.len()) as NodeId;
                    let b = rng.below(grid.len()) as NodeId;
                    let (pa, pb) = (grid.position(a), grid.position(b));
                    let d = pa.distance_xz(pb);
                    if !(10.0..=150.0).contains(&d) {
                        continue;
                    }
                    tried += 1;
                    let holes: Vec<Vec3> = if filtered {
                        (0..8)
                            .map(|_| {
                                let t = rng.range(0.15, 0.85);
                                let p = pa + (pb - pa) * t;
                                Vec3::new(
                                    p.x + rng.range(-8.0, 8.0),
                                    p.y,
                                    p.z + rng.range(-8.0, 8.0),
                                )
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let allowed = |n: NodeId| {
                        let p = grid.position(n);
                        holes.iter().all(|h| h.distance_xz(p) > 3.0)
                    };
                    let t = std::time::Instant::now();
                    let whole = grid.search(a, b, allowed, usize::MAX);
                    whole_us += t.elapsed().as_secs_f64() * 1e6;
                    let t = std::time::Instant::now();
                    let (by_regions, stage) =
                        regions.route_search(grid, a, b, allowed, |_| true, usize::MAX);
                    let us = t.elapsed().as_secs_f64() * 1e6;
                    regions_us += us;
                    regions_worst = regions_worst.max(us);
                    stages[stage as usize] += 1;
                    match (&whole, &by_regions) {
                        (Search::Found(w), Search::Found(r)) => {
                            let ratio = f64::from(r.cost / w.cost);
                            ratio_sum += ratio;
                            ratio_max = ratio_max.max(ratio);
                            found += 1;
                            if ratio > 1.10 {
                                worse += 1;
                            }
                        }
                        (Search::NoWay, Search::NoWay) => {}
                        _ => differ += 1,
                    }
                }
                eprintln!(
                    "{project} ({} floors, {} regions, built in {built:.2} s){}: {tried} pairs, {differ} answered otherwise; {found} ways, cost x{:.3} on average, worst x{:.2}, {worse} over x1.10; stages {:?} (no way, corridor, widened, whole); µs a search: whole grid {:.0}, by regions {:.0} (worst {:.0})",
                    grid.len(),
                    regions.len(),
                    if filtered { " with anomalies" } else { "" },
                    ratio_sum / found.max(1) as f64,
                    ratio_max,
                    stages,
                    whole_us / tried as f64,
                    regions_us / tried as f64,
                    regions_worst,
                );
                let _ = Stage::Corridor;
            }
        }
    }

    /// [bot traps] A crossing's search after a plain one that failed to the end leaves the plain one's end as the proof
    /// (`EndsKept`), and an escape with no way out is its own exhaustive proof (`mark_no_exit`).
    #[test]
    fn the_plain_search_end_stays_the_proof_across_a_crossing_and_no_exit_is_exhaustive() {
        mark_ends();
        LAST_END.with(|e| e.set(Some(SearchEnd::NoWay)));
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoWay)));
        let plain = ends_kept();
        LAST_END.with(|e| e.set(Some(SearchEnd::Found)));
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Found)));
        plain.put_back();
        assert_eq!(end_since_mark(), Some(SearchEnd::NoWay));
        assert_eq!(last_end(), Some(SearchEnd::NoWay));

        // A plain search that ran out of budget stays not exhaustive, whatever the crossing found.
        mark_ends();
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::Budget)));
        let plain = ends_kept();
        END_SINCE_MARK.with(|e| e.set(Some(SearchEnd::NoWay)));
        plain.put_back();
        assert!(!end_since_mark().is_some_and(SearchEnd::exhaustive));

        mark_ends();
        mark_no_exit();
        let end = end_since_mark();
        assert_eq!(end, Some(SearchEnd::NoExit));
        assert!(end.is_some_and(SearchEnd::exhaustive));
        assert_eq!(last_end(), None, "the escape's proof is not a search's end for the log's line");
    }

    #[test]
    fn progress_readonly_matches_cloned_progress_without_mutating_segment() {
        let p = |x| Waypoint {
            at: Vec3::new(x, 0.0, 0.0),
            node: 0,
            jump: None,
            low: false,
        };
        let route = Route::new(vec![p(0.0), p(5.0), p(10.0), p(15.0)]);
        assert_eq!(route.segment(), 0);
        for probe in [Vec3::new(2.5, 0.0, 0.4), Vec3::new(7.0, 0.0, -0.5), Vec3::new(12.5, 0.0, 0.2)] {
            let expected = route.clone().progress(probe);
            let actual = route.progress_readonly(probe);
            assert_eq!(actual.0.to_bits(), expected.0.to_bits());
            assert_eq!(actual.1.to_bits(), expected.1.to_bits());
            assert_eq!(route.segment(), 0, "readonly progress must not advance segment cursor");
        }
    }

    #[test]
    fn floor_tests_pool_resets_touched_words_and_handles_reentrancy() {
        // First search marks several nodes across different words, then drops (returning a zeroed buffer to pool).
        {
            let first = FloorTests::new(200);
            let allowed = first.kept(&|n| n % 2 == 0);
            assert!(allowed(0) && !allowed(1) && allowed(64) && !allowed(129));
            let answers: Vec<(NodeId, bool)> = first.answers().collect();
            assert_eq!(answers, vec![(0, true), (1, false), (64, true), (129, false)]);
        }
        // Second search reuses pooled buffer: previously-marked nodes must be cleanly reset and re-asked.
        let outer = FloorTests::new(200);
        let outer_calls = std::cell::Cell::new(0u32);
        let outer_fn = |n| {
            outer_calls.set(outer_calls.get() + 1);
            n % 2 == 1
        };
        let outer_allowed = outer.kept(&outer_fn);
        assert!(!outer_allowed(0) && outer_allowed(1) && !outer_allowed(64));
        assert_eq!(outer_calls.get(), 3, "pooled FloorTests must not leak stale bits from previous search");
        // Reentrant / nested allocation while `outer` is alive must not panic and must stay isolated.
        {
            let inner = FloorTests::new(300);
            let inner_fn = |n| n == 250;
            let inner_allowed = inner.kept(&inner_fn);
            assert!(inner_allowed(250) && !inner_allowed(1));
            assert_eq!(inner.answers().collect::<Vec<_>>(), vec![(1, false), (250, true)]);
        }
        // Outer's kept answers stay intact after inner dropped.
        assert!(outer_allowed(1));
        assert_eq!(outer_calls.get(), 3);
    }

    #[test]
    fn pull_straight_prefix_sums_and_on_path_bitset_match_long_and_deferred_legs() {
        use mapdata::grid::controlled::{pull_walk_budget_left, set_pull_walk_budget};
        // 30 m gentle sloped ramp along +z (y rises 0.15 m per metre => 0.075 m per 0.5 m cell > PULL_WALK_LEVEL_M),
        // so every step along the path is `risky = true` and exercises the PULL_WALK_LEG_M break and deferred verification.
        let p00 = Vec3::new(0.0, 0.0, 0.0);
        let p10 = Vec3::new(6.0, 0.0, 0.0);
        let p01 = Vec3::new(0.0, 4.8, 32.0);
        let p11 = Vec3::new(6.0, 4.8, 32.0);
        let tris = vec![
            mapdata::Triangle { v: [p00, p10, p11], walker: mapdata::WalkerBehaviour::Walk },
            mapdata::Triangle { v: [p00, p11, p01], walker: mapdata::WalkerBehaviour::Walk },
        ];
        let grid = WalkGrid::build(&tris, [0.0, 0.0, 6.0, 32.0], 0.5, mapdata::Body::client())
            .with_client_walker(&tris)
            .with_pull_walk();
        let a = grid.locate(Vec3::new(3.0, 0.15, 1.0), 1.0).unwrap();
        let b = grid.locate(Vec3::new(3.0, 4.5, 30.0), 1.0).unwrap();
        let path = grid.path(a, b).unwrap();
        // With budget available, `pull` verifies only the first `VERIFY_LEGS_AHEAD` (2) legs eagerly,
        // breaks each risky leg at `PULL_WALK_LEG_M` (11.4 m), and defers leg 3+ uncached verdicts to
        // `unverified` without draining the rest of the poll's budget.
        set_pull_walk_budget(500);
        let route = pull(&grid, path.clone(), |_| true, None);
        let left_after = pull_walk_budget_left();
        assert!(route.points().len() >= 4, "30 m risky path breaks into >= 3 legs (<= 11.4 m each): {:?}", route.points().len());
        for w in route.points().windows(2) {
            assert!(
                w[0].at.distance_xz(w[1].at) <= PULL_WALK_LEG_M + 0.05,
                "risky leg exceeded PULL_WALK_LEG_M: {:.2} m",
                w[0].at.distance_xz(w[1].at)
            );
        }
        assert!(left_after > 0, "remaining pull_walk budget must be restored after deferred legs");
        assert!(
            route.unverified.iter().all(|leg| leg.to > VERIFY_LEGS_AHEAD),
            "first VERIFY_LEGS_AHEAD legs must be verified eagerly when budget allows: {:?}",
            route.unverified
        );
        // Calling `pull` again after verifying leg 3 via `verify_ahead` must apply the now-cached verdict immediately.
        let mut r2 = route;
        let mut verified_deferred = 0usize;
        for seg in 0..r2.points().len() {
            r2.segment = seg;
            if !r2.unverified.is_empty() {
                let before = r2.unverified.len();
                assert_eq!(r2.verify_ahead(&mut |u, v| grid.pull_walk_verdict(u, v)), LegCheck::Clear);
                verified_deferred += before - r2.unverified.len();
            }
        }
        assert!(verified_deferred > 0, "deferred legs must verify cleanly via verify_ahead");
        let cached_route = pull(&grid, path, |_| true, None);
        assert!(cached_route.unverified.is_empty(), "already-cached verdicts on legs 3+ must apply immediately");
    }
}
