//! A bot that is stuck: it walks, and its body does not move.
//!
//! The walk grid is near the game's walking but not the same: a body may
//! catch on a ledge the grid thinks is a step, a door narrower than the
//! grid's, a crate the walker mesh lacks, or another player. The bot
//! cannot feel it: it sees its body only in the worlds it is given (one a
//! second or two while a bot needs one). So it is stuck when two worlds
//! [`STUCK_AFTER_MS`] apart show its body moved less than
//! [`STUCK_MOVED_M`] while its own keys, reckoned on the walk grid
//! ([`super::body::BodyTrack::last_meant`]), would have moved it at least
//! [`MEANT_M`]: 1.5 to 3 s after it caught, about when a player would
//! notice. A bot that stood to aim, crept, or waited for its search with a
//! route in hand meant to go nowhere, and is not stuck (the live logs of
//! 2026-10-17..23 had a third of their stuck lines with nothing within
//! reach of the body: `player_bots_stuck.md`).
//!
//! The reckoning walks the same grid, so where the grid has a wall too (a
//! body fallen to a floor under its route, steering at the route above)
//! it does not move either and means nothing: the second sign needs no
//! grid. The worlds show the walk keys held ([`HELD_KEYS`]) in every one
//! of them over [`HELD_AFTER_MS`] while the body stayed within
//! [`HELD_MOVED_M`] of where they started: stuck too (0x4da3b51d: a
//! carrier held W against a wall 273 s, its reckoning as still as its
//! body, `player_bots_stuck.md` §8).
//!
//! What it does then, more each time at the same spot (within
//! [`SPOT_M`] in [`AGAIN_MS`], or any time later while the body has not
//! left it: [`Stuck::seen`]), as a player would:
//! 1. [`Recovery::BackOff`]: a jump, a short step back and to a side, and
//!    the same route planned again from there;
//! 2. [`Recovery::Sidestep`]: a jump and a longer step to a side, and
//!    another goal;
//! 3. [`Recovery::Hop`]: a turn to the first way that lands ([`hop_way`])
//!    and a jump straight forward along it ([`HOP_KEYS`]), and the
//!    route planned again;
//! 4. [`Recovery::GiveUp`]: a step back and to a side (each time again
//!    there the other way round: [`Stuck::escape`]), it stands and looks
//!    about, then goes anywhere else.
//!
//! [NV1] A step whose escape keys found no floor under their way (every
//! one of them over an edge or into a wall the grid knows) hops instead of
//! pressing nothing (`Bots::fixed`): the live wedges of 2026-12-04 (Fort
//! 70351f98, Cologne 523b7c79) held FORWARD alone through every step of
//! the ladder for 33-137 s.
//!
//! A spot it got stuck at twice is kept for [`SPOT_KEPT_MS`]: a new route
//! that passes near it is not taken ([`Stuck::clear`]), so it does not
//! walk into the same trap again. Once is not enough: the spot may be the
//! only door to the other side, and a body caught there once by another
//! player gets through the next time; and where every route passes a spot,
//! the bot takes one anyway (`Bot::choose`).
//!
//! A fall off its route is such a spot too, from the first fall
//! ([`Stuck::fell`]): a bot that fell off a narrow way goes another way
//! for a while if there is one, as a player would (`player_bots_stuck.md`
//! §8.6). A spot is a place on one
//! floor: a floor [`SPOT_HEIGHT_M`] over or under it is not near it.
//!
//! The team learns them too ([`TeamSpots`]): a spot that caught its bots
//! [`TEAM_AVOID_AFTER`] times, whichever bots, or one a bot fell off its
//! route from, every bot of the team keeps clear of for the match, as
//! players who saw a teammate stick or fall there would (0x60aeff4f,
//! Cologne: 14 blocks by 6 bots at one strip; two carriers 4 s apart off
//! one stair's edge into a pit they never left). Round them only where
//! the way is not much longer ([`worth_round`]), and never at the goal
//! itself ([`GOAL_FREE_M`]).

use mapdata::Vec3;

use super::dead_links::FailedKind;
use super::hazards::ZoneSet;
use super::path::Route;
use super::tuning::UnstickTuning;
use crate::v026g::drive::key;

/// Worlds this far apart in time…
pub const STUCK_AFTER_MS: u32 = 1_500;
/// … that show the body moved less than this while walking: stuck.
pub const STUCK_MOVED_M: f32 = 0.4;
/// … while its keys meant to move it at least this far, metres (a walk
/// of 1.5 s is 5 m, a crouched one 2.5 m).
pub const MEANT_M: f32 = 1.2;
/// The walk keys: a world that shows one held means the body was walked.
pub const HELD_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
/// Walk keys held in every world this long, ms… GUESS: twice the reckoned
/// watch's time, as no reckoning vouches that the keys meant a walk (a
/// side step in a fight goes and comes back within it); the stuck carrier
/// of 0x4da3b51d was found after one such span instead of never.
pub const HELD_AFTER_MS: u32 = 3_000;
/// … while every world kept the body this near the first of them: stuck,
/// metres. GUESS: a walk of 3 s is 10 m, a crouched one 5 m; a body
/// nudged by a wall it slides along moves more.
pub const HELD_MOVED_M: f32 = 0.5;
/// A stuck within this of a window that [`UnstickTuning::unknown_meant_needs_keys`]
/// let go, at the same spot, is counted as one it may have wrongly let go, ms.
pub const ENDED_THEN_STUCK_MS: u32 = 10_000;
/// The progress watch ([`Stuck::no_progress`]): the distance along its route a walking body must gain within the window, metres.
/// A walk of the window (6 s) is 20 m, a crouched one 15 m; a loop round a post gains none.
pub const PROGRESS_M: f32 = 1.5;
/// … and the route it is still short of its end by at least this, metres (a body at the end of its route holds keys and gains none).
pub const PROGRESS_END_M: f32 = 1.5;
/// … and only a body this near its route counts (off it, the motor's own replan acts), metres.
pub const PROGRESS_OFF_M: f32 = 3.0;
/// … the leg kept clear of is the point this far ahead of where the body got to along the route, metres.
pub const PROGRESS_LEG_M: f32 = 1.0;
/// A world this long after the one before it, ms, is noted with the gap: a note after it (a stuck body, a body off
/// its reckoning) may come of the worlds that did not reach the bot, not of the bot. The longest gap between two
/// uploads of the J0 matches' healthy streams was 2.85 s; one missed regular world is 4 s.
pub const FIX_GAP_MS: u32 = 3_000;
/// The keys a bot stands still of when it is blind (`UnstickTuning::blind_stop_ms`).
pub const BLIND_KEYS: u32 = HELD_KEYS | key::SPRINT;
/// A world after a blind stop that shows the body this near its reckoning, metres, shows the stop was needless.
pub const BLIND_NEEDLESS_M: f32 = 1.0;
/// A stuck spot this near an earlier one is the same spot, metres.
pub const SPOT_M: f32 = 2.0;
/// … if the earlier one was within this, ms.
pub const AGAIN_MS: u32 = 20_000;
/// A spot this far over or under a point is on another floor, not near it,
/// metres. GUESS: over a storey's step of the grid's walk (0.6 m) and a
/// ramp's rise within [`SPOT_M`], under a walkway's height over the floor
/// under it (the falls off a route in a bench came down 2.5 m at the
/// median, a third of them less than 1.5 m).
pub const SPOT_HEIGHT_M: f32 = 2.0;
/// A spot is avoided this long, ms.
pub const SPOT_KEPT_MS: u32 = 45_000;
/// [held fail-fast] The fast failures of a held walk at one spot ([`Stuck::held_walk`]) before the world's watch and its ladder take
/// it (back off, side step, give up), unchanged: a spot the fast tries do not get the body out of gets the old ladder.
pub const HELD_FAST_TRIES: u32 = 2;
/// [held fail-fast] A body's way between two worlds passed a shut walk step within this of its middle, flat, m
/// ([`Stuck::walk_passed`]). [held link] Half the lattice's 0.25 m cell and a little: a way along the parallel line one cell over is
/// another step's. At a step's length (0.35 m) the held link's small world (`tests/held_link_walk.rs`) made the doorway's shut step
/// (9.4, 5.4) -> (9.6, 5.4) by a way along the line a cell beside it, 0.29 m from its middle, 7 s after the match shut it.
pub const WALK_PASSED_M: f32 = 0.15;

/// [held link] A step is crossed only by a way that reaches its landing within this, m: a body held a cell short of a post
/// reached the middle of the step into it (the small world's doorway: feet at x 9.52, the step 9.4 -> 9.6) and opened it again
/// each time it backed off, 14 times in 160 s.
pub const WALK_REACHED_M: f32 = 0.03;

/// [held link] ... and that passes its landing within this, flat, m, unless it ends [`WALK_BEYOND_M`] past it along the step: a body
/// walking along the doorway's face passed the middle of the diagonal step into the post and ended past its landing along it,
/// 0.12 m to the landing's side (feet at x 9.48, the landing at 9.6).
pub const WALK_LANDING_M: f32 = 0.1;

/// [held link] ... a way that ends this far past the landing along the step crossed it however near it passed, m (worlds a second
/// apart give the chord of a curved way).
pub const WALK_BEYOND_M: f32 = 0.25;

/// [held fail-fast] ... with the feet at its floors' heights within this, m: a held step's floors are 0.2-0.6 m apart in height
/// (the f3 table of dead walk links).
pub const WALK_PASSED_UP_M: f32 = 0.15;

/// [held fail-fast] Whether a body seen at `before`, then at `feet` (two worlds of one life) crossed the walk step `p` -> `q`:
/// forward motion along it ([held link] the way's part along the step, not its length) of at least `(step_len * 0.5).max(0.25)`,
/// from at most its middle to its landing ([held link] within [`WALK_REACHED_M`], passing it within [`WALK_LANDING_M`] or ending
/// [`WALK_BEYOND_M`] past it), passing within [`WALK_PASSED_M`] of its middle (flat), `before`
/// at `p`'s height and `feet` at `q`'s (within [`WALK_PASSED_UP_M`]). For a bot's own steps ([`Stuck::walk_passed`]); [held link] a
/// human's way has its own, looser test (`dead_links::human_crossed`).
///
/// [held link] With the way's length, a walk along a wall made the steps across it: on the held link's small world
/// (`tests/held_link_walk.rs`) a way of 0.9 m along the doorway's wall that drifted 4 cm toward it passed within 0.33 m of a shut
/// step's middle and made it, and the doorway's walk shut for the match was open a second later.
pub fn walk_crossed(p: Vec3, q: Vec3, before: Vec3, feet: Vec3) -> bool {
    let (sx, sz) = (q.x - p.x, q.z - p.z);
    let step_len = sx.hypot(sz);
    let (mx, mz) = (feet.x - before.x, feet.z - before.z);
    let along = if step_len > 1e-3 { (mx * sx + mz * sz) / step_len } else { 0.0 };
    let middle = Vec3::new((p.x + q.x) * 0.5, 0.0, (p.z + q.z) * 0.5);
    step_len > 1e-3
        && along >= (step_len * 0.5).max(0.25)
        && {
            let (ux, uz) = (sx / step_len, sz / step_len);
            let proj_before = (before.x - p.x) * ux + (before.z - p.z) * uz;
            let proj_feet = (feet.x - p.x) * ux + (feet.z - p.z) * uz;
            proj_before <= step_len * 0.5
                && proj_feet >= step_len - WALK_REACHED_M
                && (proj_feet >= step_len + WALK_BEYOND_M || flat_to_segment(q, before, feet) <= WALK_LANDING_M)
        }
        && (before.y - p.y).abs() < WALK_PASSED_UP_M
        && (feet.y - q.y).abs() < WALK_PASSED_UP_M
        && flat_to_segment(middle, before, feet) < WALK_PASSED_M
}

/// The flat distance from `point` to the segment `a` -> `b`, m.
fn flat_to_segment(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 { (((point.x - a.x) * dx + (point.z - a.z) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    ((a.x + dx * t - point.x).powi(2) + (a.z + dz * t - point.z).powi(2)).sqrt()
}

/// [held fail-fast] A walk step the body was held at is shut to its searches this long, ms: a jump's landing's time
/// ([`JUMP_SHUT_MS`]); the match's dead walks stay shut for the match.
pub const WALK_SHUT_MS: u32 = JUMP_SHUT_MS;
/// The landing of a jump the motor gave up shuts to the body's searches for
/// this long, ms (`motor::TRY_KEPT_S`): a route over it would end on its first
/// tick, every tick (the Rudnya probe: 146 times in 8 s). The motor refuses the
/// jump for longer: its tries at the link are kept for the match
/// (`motor::LinkTries`, A387), so the last resort keeps the match's dead link over
/// it shut ([`Stuck::last_resort`]).
pub const JUMP_SHUT_MS: u32 = (super::motor::TRY_KEPT_S * 1000.0) as u32;
/// A floor within this of a shut landing is shut too (across), metres: the
/// motor takes a jump 0.3 m from the one it gave up as the same one.
pub const LANDING_SHUT_M: f32 = 0.35;
/// … and within this up or down, metres.
pub const LANDING_SHUT_UP_M: f32 = 0.3;
/// [unreached take-off] Where a body stands against a route jump's take-off when the jump is given up, from the grid alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    /// The grid floor under the feet is the take-off's.
    OnTakeOff,
    /// A floor the take-off is walked to from in a straight line ([`mapdata::WalkGrid::walks_straight`]) over no marked walk
    /// ([`mapdata::WalkGrid::walk_marked`]): the take-off's floor, as a body lining up a press's lead behind it stands.
    WalksOn,
    /// Any other floor: the take-off is no straight walk from it, or only over a walk the walk check found the client does not
    /// walk.
    Off,
}

impl Footing {
    /// The footing of a body on floor `on` against take-off `to`: `walks`, whether the take-off is a straight walk from `on` over
    /// no marked walk.
    pub fn of(on: mapdata::NodeId, to: mapdata::NodeId, walks: bool) -> Self {
        match (on == to, walks) {
            (true, _) => Self::OnTakeOff,
            (false, true) => Self::WalksOn,
            (false, false) => Self::Off,
        }
    }
}

/// [unreached take-off] Whether a body whose feet are at `feet` when its route's jump from `take_off` is given up never got onto
/// the take-off's floor ([`Stuck::unreached_take_off`]): the grid floor under its feet ([`mapdata::WalkGrid::locate`]) is not
/// the take-off's, nor one it walks to the take-off from in a straight line over no marked walk ([`Footing::Off`]). No floor
/// under the feet, or none at the take-off, says nothing. v70's census of the one-link test before it: 256 of its 380 firings
/// had the feet within 0.3 m of the take-off's height, 0.5-1 m back on its floor.
pub fn take_off_unreached(grid: &mapdata::WalkGrid, feet: Vec3, take_off: Vec3) -> bool {
    let (Some(on), Some(to)) = (grid.locate(feet, 1.5), grid.locate(take_off, 1.5)) else {
        return false;
    };
    // The line's floors in order, each against the one before; the take-off itself is let through by `walks_straight`
    // unasked, so its link in is looked at after.
    let before = std::cell::Cell::new(on);
    let straight = on != to && grid.walks_straight(on, to, f32::INFINITY, |n| !grid.walk_marked(before.replace(n), n));
    let walks = straight && !grid.walk_marked(before.get(), to);
    Footing::of(on, to, walks) == Footing::Off
}
/// A spot is avoided once it caught the body this many times.
const AVOID_AFTER: u32 = 2;
/// A route passing this near a kept spot is not taken (its first metres,
/// where the body is now, are not looked at), metres.
const ROUTE_CLEAR_M: f32 = 1.2;
const ROUTE_FROM_M: f32 = SPOT_M + 0.5;
/// A team spot is kept clear of once its bots were caught there this many
/// times, whichever bots ([`TeamSpots`]). GUESS: as a bot's own
/// ([`AVOID_AFTER`]).
pub const TEAM_AVOID_AFTER: u32 = 2;
/// The spots a team keeps at most; the least lately hit go first. GUESS:
/// the Cologne match had 9 spots hit twice or more; a route's check costs
/// a test a spot a floor.
pub const TEAM_SPOTS_MAX: usize = 64;
/// A team spot this near the goal is not kept clear of: a block at a
/// container's put-in stand or a battery's take stand never shuts the goal,
/// metres. GUESS: past [`SPOT_M`] and a use's 2 m reach.
pub const GOAL_FREE_M: f32 = 3.0;
/// A way round the spots is taken when it is at most this many times the
/// way through them…
pub const ROUND_FACTOR: f32 = 1.5;
/// … plus this, metres; else the bot goes through. GUESS: on Cologne's
/// grid the way to team 0's container round its pit's stair edge was 0.1-2.7
/// m longer; a way round a whole building is not worth a spot.
pub const ROUND_EXTRA_M: f32 = 10.0;
/// A second way out of the same zones within this, toward the same goal,
/// gives that goal up ([`Stuck::zone_escape`]), ms. GUESS: two of
/// level_03's electric pairs' on spans (6 s on, 6 s off) and the walk back.
pub const ZONE_AGAIN_MS: u32 = 30_000;
/// The goals of two ways out are the same within this, metres (a goal that
/// moved less is planned to again, `mod.rs` `REPLAN_MOVED_M`).
const ZONE_GOAL_M: f32 = 2.0;
/// A held route is looked over for the zones ahead at most this often, ms
/// (`Tactics::route_shut_ahead`). GUESS: a tenth of a zone's on or off span;
/// a route dropped there is searched again at once.
pub const ZONE_CHECK_MS: u32 = 500;
/// A way out of a zone a bot with no goal walks is kept this long, ms,
/// before it is looked for again. GUESS: a few metres at a walk.
pub const ZONE_OUT_KEPT_MS: u32 = 2_000;

/// The ladder's catches at one spot that are nothing left to try ([`Stuck::hopeless`]): BackOff and Sidestep, then three
/// GiveUps; [NV1] since the hop, BackOff, Sidestep, Hop and two GiveUps (the hop takes the first GiveUp's place, so the
/// road to hopeless is no longer).
pub const HOPELESS_TIMES: u32 = 5;
/// [NV1] How far along a hop's way [`hop_lands`] looks for floors, metres: the escapes' reach ([`ESCAPE_REACH`]), the
/// way a back-diagonal unstick jump carried a body (A265).
pub const HOP_REACH_M: f32 = ESCAPE_REACH;
/// [NV1] A floor this near a point of a hop's way, across, metres, stands under it: `Tactics::floor_free_step`'s.
const HOP_FLOOR_NEAR_M: f32 = 0.3;
/// [NV1] The hop faces its way within this, radians, before it jumps: the landing band's half-width ([`HOP_FLOOR_NEAR_M`]) at
/// the hop's reach ([`HOP_REACH_M`]), about 8.6 deg.
pub const HOP_FACE_RAD: f32 = HOP_FLOOR_NEAR_M / HOP_REACH_M;
/// [NV1] The hop's turn is given at most this many ticks (2 s), whatever its angle and the bot's turn limits.
pub const HOP_TURN_CAP_TICKS: u32 = 40;

/// [NV1] The ticks a hop's turn is given: the bot's own turn for its angle from rest (`Motor::turn_ticks`) and half as much again
/// and two ticks (the view may be turning another way at the arm, or the body still in the air), at most [`HOP_TURN_CAP_TICKS`].
pub fn hop_turn_budget(turn_ticks: u32) -> u32 {
    (turn_ticks + turn_ticks / 2 + 2).min(HOP_TURN_CAP_TICKS)
}
/// A fall of this much or more, metres (a landing at 10.8 m/s: the first that hurts a leg), leaves the body unable to
/// move for [`FALL_LOCK_MS`]: in the J0 worlds the bodies that landed from 6.2-6.9 m stood 6.5-8.0 s at speed 0 with
/// the walk keys held and the stuck unsticking keys too (match 2a2e5b76 bots 5 and 11 at the foot of the g2 ledge,
/// 8.0 and 8.5 s; 12939af6 bot 3, 7.6 s), then walked on; the falls of 5.2 m and less stood 0-2 s.
pub const HARD_FALL_M: f32 = 6.0;
/// The lock of a hard fall, ms (a broken leg is 8 s, `motor::Hurt`).
pub const FALL_LOCK_MS: u32 = 8_500;
/// The heights of the worlds are kept this long to see a fall, ms; the newest one is kept for [`FIX_GAP_MS`] whatever
/// the window (a world a second apart leaves one height, one every 2 s at the live cadence none: the fall is between
/// two worlds, not inside a window).
const FALL_WINDOW_MS: u32 = 2_000;

/// [NV1] A hop that got the body off the spot it was caught at ([`Stuck::seen`]): how long after the hop the world came, and how
/// far off the spot that world showed the body, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HopFreed {
    pub after_ms: u32,
    pub moved_m: f32,
}

/// A bot with nothing left to try (`Stuck::hopeless`): since when, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hopeless {
    pub since: u32,
    pub why: HopelessWhy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HopelessWhy {
    /// Every exit of its pocket tried (`escape.rs`).
    Pocket,
    /// [shut pocket] In a pocket proven shut, which its escape gave up on at once (`escape::Trapped::shut`): no way out at all.
    ShutPocket(mapdata::PocketId),
    /// Caught again and again at this spot.
    Ladder(Vec3),
}

/// What a stuck bot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    BackOff,
    Sidestep,
    /// [NV1] The third catch at a spot: a turn to the first way that lands ([`hop_way`]) and a jump straight forward along it
    /// ([`HOP_KEYS`]), and the route planned again; with none, the escape keys as at [`Self::GiveUp`].
    Hop,
    GiveUp,
}

#[derive(Clone, Debug, Default)]
pub struct Stuck {
    /// The reckoned watch's window ([`Self::reckoned`]).
    walked_from: Option<WalkWindow>,
    /// How far its keys meant to move it over the last window the reckoned watch checked (none: not known).
    meant_checked: Option<f32>,
    /// The bench's: the first world of the last window the reckoned watch checked (time, feet).
    #[cfg(test)]
    checked_from: Option<(u32, Vec3)>,
    /// The first of the worlds since that showed the walk keys held and
    /// the body near where it was then: time and feet ([`HELD_AFTER_MS`]).
    held_from: Option<(u32, Vec3)>,
    /// A world of the reckoned watch's window had no reckoning of the bot's
    /// keys ([`UnstickTuning::unknown_meant_needs_keys`]).
    unknown_in_window: bool,
    /// The last window that the rule ended where the old one would have said
    /// stuck: when and where (to see whether a stuck follows it).
    ended_at: Option<(u32, Vec3)>,
    /// Where it got stuck, the last time, and how often there.
    spots: Vec<Spot>,
    /// How often at the spot of the last time.
    last_times: u32,
    /// [self-kill facts] The last [`Recovery::GiveUp`] not yet written to the log (time, feet): taken by
    /// [`Self::take_give_up`].
    give_up_untold: Option<(u32, Vec3)>,
    /// Its stucks and falls since the team last heard ([`Self::tell`]):
    /// where, and whether a fall.
    told: Vec<(Vec3, bool)>,
    /// The team's spots to keep clear of, as last shared ([`Self::share`]).
    team: Vec<Vec3>,
    /// Its ways out of zones lately: the zones' set, the goal, the time,
    /// and whether it was off those zones' floors since
    /// ([`Self::zone_escape`], [`Self::zone_on`]).
    zone_escapes: Vec<(ZoneSet, Vec3, u32, bool)>,
    /// When its held route was last looked over for zones
    /// ([`ZONE_CHECK_MS`]).
    pub zone_checked: u32,
    /// The way out of a zone it walks with no goal of its own: where to,
    /// and till when it is kept ([`ZONE_OUT_KEPT_MS`]).
    pub zone_out: Option<(Vec3, u32)>,
    /// Its escape from the pocket it is in (`escape.rs`).
    pub escape: Option<super::escape::Escape>,
    /// The landings it gave up, and till when every search of this body keeps off them: of the jumps the motor gave up
    /// (`motor::JUMP_TRIES`, [`JUMP_SHUT_MS`]) and of the drops it was held at the top of ([`Self::failed_drop`]).
    shut_landings: Vec<Shut>,
    /// [held fail-fast] The spots its walk was held at and failed fast ([`Self::held_walk`]): (where, last time, times).
    held_spots: Vec<(Vec3, u32, u32)>,
    /// [held fail-fast] The walk steps it was held at, shut to its searches one way ([`WalkShut`], [`Self::held_walk`], [`Self::shut_walk_on_give_up`]).
    walk_shuts: Vec<WalkShut>,
    /// [held fail-fast] The match's dead walks' steps, as last shared ([`Self::share_dead_walks`]), each with [held link] the time it
    /// was first shared shut.
    dead_walks: Vec<(mapdata::NodeId, mapdata::NodeId, u32)>,
    /// [held link] The walk steps this body gave up at, alone and by its keys ([`Self::shut_walk_on_give_up`]), how often (at most
    /// [`OWN_FAILS`], within [`OWN_FAILS_KEPT_MS`] of each other) and when last.
    walk_fails: Vec<(mapdata::NodeId, mapdata::NodeId, u8, u32)>,
    /// [held link] The walk steps the match knows a body walked (`DeadLinks::made_walks`, a bot's or a human's): never shut to this
    /// body by its own give-ups ([`Self::share_made_walks`]).
    made_walks: Vec<(mapdata::NodeId, mapdata::NodeId)>,
    /// [held link] The steps shut to it for the match by its own give-ups since the log last heard ([`Self::take_own_failed`]).
    own_failed: Vec<(mapdata::NodeId, mapdata::NodeId)>,
    /// [bench, team hits] When its walk was last failed fast ([`Self::held_walk`]): the bench's team-hit lines only.
    #[cfg(test)]
    last_fast: Option<u32>,
    /// The links it failed since the match last heard ([`Self::tell_failed_links`], `dead_links.rs`).
    failed_links: Vec<super::dead_links::FailedLink>,
    /// [unstick.link_made] The route jumps a world showed it up since the match last heard ([`Self::link_made`]).
    made_links: Vec<super::dead_links::FailedLink>,
    /// The match's dead links, as last shared ([`Self::share_dead`]): shut to every search of this body, with its own.
    dead: Vec<Shut>,
    /// The match's once-failed (`LinkState::Failing`) landings, as last shared ([`Self::share_failing_landings`]):
    /// soft-penalised via runtime `LinkBias` so bots take clean detours before a second failure shuts the link.
    failing_landings: Option<std::sync::Arc<[(f32, f32, f32)]>>,
    /// [jump loop] The landings of the jumps its motor gave up ([`Self::failed_jump`]), for the match: the motor keeps its
    /// tries at a link for the match (`motor::LinkTries`, A387) and begins them again only when a world shows this body up
    /// it ([`Self::link_made`]), so a route over one ends at once. The last resort keeps their dead links shut
    /// ([`Self::last_resort`]).
    spent: Vec<Vec3>,
    /// The drops it shut last, watched for what followed (the bench's counts, [`drop_shuts`]): when, and where it was held.
    #[cfg(test)]
    drop_watch: Option<(u32, Vec3)>,
    /// The worlds' heights of the last [`FALL_WINDOW_MS`] (time, y), for [`Self::track_fall`].
    heights: Vec<(u32, f32)>,
    /// A hard fall locks the body till this time ([`HARD_FALL_M`]): it is not stuck while it cannot move.
    fall_lock_until: u32,
    /// The progress watch's window ([`Self::no_progress`]).
    progress: Option<ProgressWindow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalkShutKind {
    /// Failed fast by `held_walk`: reopened by `unshut` if it is the only way.
    HeldFast,
    /// Blocked on geometry at `Recovery::GiveUp`: stays closed for its TTL (`WALK_SHUT_MS`).
    GiveUp,
    /// [held link] Given up at twice by this body, alone and by its keys ([`Stuck::shut_walk_on_give_up`], [`OWN_FAILS`]): shut to
    /// its searches for the match until a world shows it across the step ([`Stuck::walk_passed`]); reopened by `unshut` if it is
    /// the only way.
    Failed,
}

/// [held link] A body's own give-ups at a walk step that shut it to its own searches for the match ([`WalkShutKind::Failed`]).
/// The match's list counts a walk once a bot (`DeadLinks::learn`): one bot's failures shut a walk for that bot alone.
pub const OWN_FAILS: u8 = 2;

/// [held link] A body's give-ups at a walk step count together only this near in time, ms: a give-up after a longer quiet starts
/// the count again ([`Stuck::shut_walk_on_give_up`]), so two give-ups minutes apart do not shut a step.
pub const OWN_FAILS_KEPT_MS: u32 = 60_000;

/// [held link] A leg with no grid link between its points is pulled (its next point floors on) past this many lattice cells
/// ([`Stuck::shut_walk_on_give_up`]); a leg to its own floor or a neighbour is not (the bench's trap stand 0.2 m off).
pub const PULLED_LEG_CELLS: f32 = 1.5;

/// [held link] A give-up counts only with the body facing its leg's next point within 90 degrees, its keys pushing toward it
/// ([`Stuck::shut_walk_on_give_up`]). Within 60 degrees left out the give-ups of a body pushing into the small world's doorway
/// at 56-72 degrees off its next point, and the route took 177 s to go round instead of 125 s.
pub const GIVE_UP_FACING_COS: f32 = 0.0;

#[derive(Clone, Copy, Debug)]
struct WalkShut {
    from: mapdata::NodeId,
    to: mapdata::NodeId,
    /// [held link] Shut since then, unbroken ([`Stuck::walk_passed`] counts only a way seen after it).
    since: u32,
    until: u32,
    kind: WalkShutKind,
}

/// The window of the reckoned watch: its first world's time and feet, how far the bot's keys meant to move the body since, the
/// way's length and its net (none: not known), and the farthest the worlds between its first and the one that checks it showed
/// the body from its first, metres (none: no world between).
#[derive(Clone, Copy, Debug)]
struct WalkWindow {
    at: u32,
    from: Vec3,
    way: Option<f32>,
    net: Option<Vec3>,
    strayed: Option<f32>,
}

/// The window of the progress watch: since when, how far along the route the body was then, and which route (its goal and length).
#[derive(Clone, Copy, Debug)]
struct ProgressWindow {
    /// The world before this one, ms.
    last: u32,
    /// [loops] The time a walk key was held since the window began, ms: a world with no walk key adds nothing and restarts
    /// nothing.
    held_ms: u32,
    from_s: f32,
    goal: Vec3,
    length: f32,
}

#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec3,
    /// The first time the body was caught here in this run of stucks
    /// ([`Stuck::hopeless`]).
    first: u32,
    last: u32,
    times: u32,
    /// Whether a body fell off its route from here, or gave a jump or a drop up here ([`Stuck::fell`]), and its catches since.
    mark: Mark,
    /// [NV2] Whether a world showed the body off the spot since its last catch ([`Stuck::seen`]).
    stay: Stay,
    /// [NV2] Whether this run went on past a gap of [`AGAIN_MS`] between two catches because the body never left (the trace's
    /// word, [`Stuck::hopeless_note`]): the longest such gap, ms.
    kept_gap_ms: Option<u32>,
    /// [NV1] When the last hop was made here, while no world has judged it yet ([`Stuck::seen`]) and no catch here came
    /// after it.
    hop: Option<u32>,
}

/// [NV2] Where the body is against a stuck spot since the spot's last catch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stay {
    /// Every world since showed it at the spot ([`near`]).
    Still,
    /// A world showed it off the spot.
    Left,
}

impl Spot {
    /// A spot caught at `time` for the first time, `times` catches counted, marked by `mark`.
    fn new(at: Vec3, time: u32, times: u32, mark: Mark) -> Self {
        Self { at, first: time, last: time, times, mark, stay: Stay::Still, kept_gap_ms: None, hop: None }
    }

    fn fell(&self) -> bool {
        matches!(self.mark, Mark::Marked(_))
    }

    /// [NV2] Whether a catch at `time` at this spot goes on its run: the last catch within [`AGAIN_MS`], or the body never left
    /// the spot since it.
    fn runs_on(&self, time: u32) -> bool {
        self.last + AGAIN_MS > time || self.stay == Stay::Still
    }

    /// The catches its ladder counts ([`Stuck::hopeless`]): the first one's time and how many. [ladder after a fall] A spot a fall
    /// or a failed jump or drop marked counts the stucks after its last mark only; none when none came since.
    fn counted(&self) -> Option<(u32, u32)> {
        match self.mark {
            Mark::Unmarked => Some((self.first, self.times)),
            Mark::Marked(caught) => caught.map(|c| (c.first, c.times)),
        }
    }
}

/// [ladder after a fall] A spot's mark by a fall or a failed jump or drop ([`Stuck::fell`]): none, or the stucks that caught
/// the body there after the last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Unmarked,
    Marked(Option<Caught>),
}

/// [ladder after a fall] The stucks that caught a body at a marked spot after its last mark: the first one's time, how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caught {
    pub first: u32,
    pub times: u32,
}

/// [self-kill facts] A stuck spot as the log tells it ([`Stuck::spot_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpotWord {
    pub first: u32,
    pub times: u32,
    pub mark: Mark,
}

impl Stuck {
    /// A world showed the body at `feet`: if it is [`HARD_FALL_M`] or more under the heights the worlds of the window
    /// showed (or under the newest one before it, up to [`FIX_GAP_MS`] old), it fell that far since: the body is locked
    /// for [`FALL_LOCK_MS`] ([`Self::walking`] says nothing meanwhile). The first world to show the fall locks, in the air
    /// or landed (a body in the air lands within a second, inside the lock). `on`: the switch (`think.fall_lock`); off,
    /// nothing is kept.
    pub fn track_fall(&mut self, time: u32, feet: Vec3, on: bool) {
        if !on {
            return;
        }
        let newest = self.heights.last().copied();
        self.heights.retain(|&(at, _)| at + FALL_WINDOW_MS > time);
        if let Some((at, y)) = newest.filter(|&(at, _)| self.heights.is_empty() && at + FIX_GAP_MS > time) {
            self.heights.push((at, y));
        }
        let dropped = self.heights.iter().map(|&(_, y)| y).fold(f32::MIN, f32::max) - feet.y;
        if dropped >= HARD_FALL_M {
            self.fall_lock_until = time + FALL_LOCK_MS;
            self.heights.clear();
            #[cfg(test)]
            fall_locks::locked();
        }
        self.heights.push((time, feet.y));
    }

    /// A new life: the heights of the last one show no fall.
    pub fn forget_heights(&mut self) {
        self.heights.clear();
    }

    /// It stopped walking (a new route, a pause, a death): the next world
    /// starts the watch again.
    pub fn reset(&mut self) {
        self.walked_from = None;
        self.held_from = None;
        self.progress = None;
    }

    /// The progress watch: a world showed the body `s` metres along its route (to `goal`, `length` long) with `keys` held. True when
    /// it held a walk key for `window_ms` in all without gaining [`PROGRESS_M`] and is not at the route's end; then the leg ahead
    /// (`leg`, the route's point [`PROGRESS_LEG_M`] on) is kept clear of ([`Self::avoided`]) and the watch starts again. A new route
    /// (another goal or length) or a gain of [`PROGRESS_M`] starts the window again. [loops] Keys let go pause it: the time since
    /// the world before counts only when this world shows a walk key held. It restarted on every let-go, so a body that let go
    /// every few ticks at a press point it never reached (the owner's 3 matches on the final build, LOOPS.md cause 1) was never
    /// caught: the watch fired 10 times in 3 matches while bots circled one take-off for minutes.
    #[allow(clippy::too_many_arguments)]
    pub fn no_progress(&mut self, time: u32, s: f32, keys: u32, goal: Vec3, length: f32, window_ms: u32, leg: Vec3) -> bool {
        let fresh = ProgressWindow { last: time, held_ms: 0, from_s: s, goal, length };
        let Some(mut window) = self.progress.filter(|w| w.goal == goal && (w.length - length).abs() < 0.05) else {
            self.progress = Some(fresh);
            return false;
        };
        if s >= window.from_s + PROGRESS_M {
            self.progress = Some(fresh);
            return false;
        }
        if keys & HELD_KEYS != 0 {
            window.held_ms = window.held_ms.saturating_add(time.saturating_sub(window.last));
        }
        window.last = time;
        if window.held_ms < window_ms {
            self.progress = Some(window);
            return false;
        }
        self.progress = Some(fresh);
        if length - window.from_s < PROGRESS_END_M {
            return false;
        }
        #[cfg(test)]
        {
            let again = self.spots.iter().any(|spot| spot.last + AGAIN_MS > time && near(spot.at, leg));
            progress_watch::count(usize::from(again));
        }
        match self.spots.iter_mut().find(|spot| spot.last + SPOT_KEPT_MS > time && near(spot.at, leg)) {
            Some(spot) => {
                spot.last = time;
                spot.times = spot.times.max(AVOID_AFTER);
            }
            // [NV2] The leg ahead, where the body was never caught: no run goes on there for a body that never left it.
            None => self.spots.push(Spot { stay: Stay::Left, ..Spot::new(leg, time, AVOID_AFTER, Mark::Unmarked) }),
        }
        self.told.push((leg, false));
        true
    }

    /// A world showed the body at `feet` while it had a route since the
    /// last one, and its keys meant to move it `meant` metres between the
    /// two worlds (none: not known, as at a life's first world; then it is
    /// taken as walking), `net` of that way's ends; `keys`: the keys the world shows held. `Some`
    /// when it is stuck: what to do about it, and whether the held keys
    /// alone told ([`HELD_AFTER_MS`]; the reckoning meant no walk).
    ///
    /// For the tests of the watch as it was: under the rule with the owner's options off
    /// ([`crate::v026g::bots::tuning::Tuning::all_off`]).
    #[cfg(test)]
    pub fn walking(
        &mut self,
        time: u32,
        feet: Vec3,
        meant: Option<f32>,
        keys: u32,
    ) -> Option<(Recovery, bool)> {
        self.walking_in(time, feet, meant, None, keys, &crate::v026g::bots::tuning::Tuning::all_off().unstick)
    }

    /// [`Self::walking`] under `rule`.
    pub fn walking_in(
        &mut self,
        time: u32,
        feet: Vec3,
        meant: Option<f32>,
        net: Option<Vec3>,
        keys: u32,
        rule: &UnstickTuning,
    ) -> Option<(Recovery, bool)> {
        if time < self.fall_lock_until {
            // Landed hard: the body cannot move yet, whatever the keys; not stuck, nothing to back off from.
            #[cfg(test)]
            fall_locks::paused();
            self.reset();
            return None;
        }
        let by_keys = self.held(time, feet, keys);
        let by_reckoning = self.reckoned(time, feet, meant, net, keys, rule);
        if !(by_keys || by_reckoning) {
            return None;
        }
        if let Some((ended, spot)) = self.ended_at.take()
            && time < ended + ENDED_THEN_STUCK_MS
            && near(spot, feet)
        {
            unknown_meant::count(1);
        }
        self.spots.retain(|spot| spot.last + SPOT_KEPT_MS > time);
        self.walked_from = None;
        self.held_from = None;
        // [NV2] The run goes on while the body has not left the spot, whatever the gap between its catches: Cologne 523b7c79 bot
        // 12 stood within 0.6 m from 135.85 s, its run lapsed on a gap of 21.05 s and began again, and it was hopeless only at
        // 182 s.
        let times = match self.spots.iter_mut().find(|spot| spot.runs_on(time) && near(spot.at, feet)) {
            Some(spot) => {
                if spot.last + AGAIN_MS <= time {
                    let gap = time - spot.last;
                    spot.kept_gap_ms = Some(spot.kept_gap_ms.map_or(gap, |kept| kept.max(gap)));
                    #[cfg(test)]
                    ladder::count(ladder::KEPT_STILL);
                }
                spot.last = time;
                spot.times += 1;
                spot.stay = Stay::Still;
                // [NV1] Caught here again: a hop made here did not free the body (a later world off the spot is not its work).
                spot.hop = None;
                // [ladder after a fall] A catch after the spot's last mark counts toward its ladder from there.
                if let Mark::Marked(caught) = spot.mark {
                    spot.mark = Mark::Marked(Some(caught.map_or(Caught { first: time, times: 1 }, |c| Caught { times: c.times + 1, ..c })));
                }
                spot.times
            }
            None => {
                self.spots.push(Spot::new(feet, time, 1, Mark::Unmarked));
                1
            }
        };
        self.last_times = times;
        self.told.push((feet, false));
        let recovery = match times {
            1 => Recovery::BackOff,
            2 => Recovery::Sidestep,
            3 => Recovery::Hop,
            _ => Recovery::GiveUp,
        };
        if recovery == Recovery::GiveUp {
            self.give_up_untold = Some((time, feet));
        }
        Some((recovery, by_keys && !by_reckoning))
    }

    /// [self-kill facts] The last [`Recovery::GiveUp`] since this was last asked (time, feet), once.
    pub fn take_give_up(&mut self) -> Option<(u32, Vec3)> {
        self.give_up_untold.take()
    }

    /// [self-kill facts] The stuck spot at `feet` (the one [`Self::hopeless`]'s ladder reads, the latest): when it first caught
    /// the body in this run, how often, and whether a fall or a failed jump or drop marked it, with its catches since the last
    /// mark (a marked spot's ladder counts those only).
    pub fn spot_at(&self, feet: Vec3) -> Option<SpotWord> {
        self.spots
            .iter()
            .filter(|spot| near(spot.at, feet))
            .max_by_key(|spot| spot.last)
            .map(|spot| SpotWord { first: spot.first, times: spot.times, mark: spot.mark })
    }

    /// For a note of a stuck body the reckoned watch told of: how far its keys meant to move it over the window, as
    /// [`UnstickTuning::window`] judges it (none: not known, taken as walking).
    pub fn meant_checked(&self) -> Option<f32> {
        self.meant_checked
    }

    /// The bench's: the first world of the last window the reckoned watch checked (time, feet).
    #[cfg(test)]
    pub fn checked_from(&self) -> Option<(u32, Vec3)> {
        self.checked_from
    }

    /// The reckoned watch: worlds [`STUCK_AFTER_MS`] apart, the body moved
    /// under [`STUCK_MOVED_M`] while the keys meant [`MEANT_M`]: the way's length, or under
    /// [`StuckWindow::Walked`] its net (`net`: this world's; none: not known, then the way's length), unless a world between
    /// showed the body as near (it stayed while the keys turned on the spot: the way's length).
    fn reckoned(
        &mut self,
        time: u32,
        feet: Vec3,
        meant: Option<f32>,
        net: Option<Vec3>,
        keys: u32,
        rule: &UnstickTuning,
    ) -> bool {
        let unknown = meant.is_none();
        // A way the tracker has no reckoning of: by the keys the world shows
        // (a walk key held is a walk, none is a stand).
        let _ = rule;
        let meant = match meant {
            None => Some(if keys & HELD_KEYS != 0 { MEANT_M } else { 0.0 }),
            known => known,
        };
        let fresh = WalkWindow { at: time, from: feet, way: Some(0.0), net: Some(Vec3::ZERO), strayed: None };
        let Some(window) = self.walked_from else {
            self.walked_from = Some(fresh);
            self.unknown_in_window = false;
            return false;
        };
        self.unknown_in_window |= unknown;
        let way = window.way.zip(meant).map(|(a, b)| a + b);
        let net = window.net.zip(net).map(|(a, b)| a + b);
        let (at, from) = (window.at, window.from);
        if time < at + STUCK_AFTER_MS {
            let strayed = Some(window.strayed.unwrap_or(0.0).max(from.distance_xz(feet)));
            self.walked_from = Some(WalkWindow { way, net, strayed, ..window });
            return false;
        }
        self.walked_from = Some(fresh);
        let _ = net;
        let meant_since = way;
        self.meant_checked = meant_since;
        #[cfg(test)]
        {
            self.checked_from = Some((at, from));
        }
        let still = from.distance_xz(feet) < STUCK_MOVED_M;
        let stuck = still && meant_since.is_none_or(|m| m >= MEANT_M);
        // The window the old rule would have called stuck for a way it did not
        // know, and this one let go.
        if still && !stuck && self.unknown_in_window {
            unknown_meant::count(0);
            self.ended_at = Some((time, feet));
        }
        self.unknown_in_window = false;
        stuck
    }

    /// The held-keys watch: every world for [`HELD_AFTER_MS`] with a walk
    /// key held, the body within [`HELD_MOVED_M`] of the first (in all
    /// three axes: a fall is a move).
    fn held(&mut self, time: u32, feet: Vec3, keys: u32) -> bool {
        if keys & HELD_KEYS == 0 {
            self.held_from = None;
            return false;
        }
        match self.held_from {
            Some((at, from)) if (feet - from).length() < HELD_MOVED_M => time >= at + HELD_AFTER_MS,
            _ => {
                self.held_from = Some((time, feet));
                false
            }
        }
    }

    /// The keys that take it off the spot it is stuck at the `times`th
    /// time ([`Self::walking`] just said so): back and to `side` first,
    /// then the other side, then straight to each side (a body caught in a
    /// corner between two props gets out the way it did not try).
    pub fn escape(&self, side: u32, other: u32) -> u32 {
        self.escapes(side, other)[0]
    }

    /// [`Self::escape`]'s keys first, then the others in their turn: for a
    /// way that does not step into a zone (`Tactics::zone_free_step`).
    pub fn escapes(&self, side: u32, other: u32) -> [u32; 4] {
        let order = [side, key::BACK | side, key::BACK | other, other];
        std::array::from_fn(|k| order[(self.last_times as usize + k) % 4])
    }

    /// [NV1] A hop made at `time` from the spot at `feet` it was just caught at: the next world that shows the body off the spot
    /// says the hop freed it ([`Self::seen`]), unless a catch there comes first.
    pub fn hopped(&mut self, time: u32, feet: Vec3) {
        if let Some(spot) = self.spots.iter_mut().filter(|spot| near(spot.at, feet)).max_by_key(|spot| spot.last) {
            spot.hop = Some(time);
        }
        #[cfg(test)]
        ladder::count(ladder::HOPS);
    }

    /// [NV2] A world showed the body at `feet` at `time` (every world of the life, a route or none): each spot it is off since
    /// that spot's last catch is left ([`Spot::runs_on`]). [NV1] A spot left with a hop of its own not yet judged is the hop's
    /// work: how long after it, and how far off, once.
    pub fn seen(&mut self, time: u32, feet: Vec3) -> Option<HopFreed> {
        let mut freed = None;
        for spot in self.spots.iter_mut().filter(|spot| spot.stay == Stay::Still && !near(spot.at, feet)) {
            spot.stay = Stay::Left;
            if let Some(at) = spot.hop.take() {
                freed = Some(HopFreed { after_ms: time.saturating_sub(at), moved_m: spot.at.distance_xz(feet) });
            }
        }
        #[cfg(test)]
        if freed.is_some() {
            ladder::count(ladder::FREED);
        }
        freed
    }

    /// [NV2] For the stuck note of the catch at `feet` at `time` that makes the bot hopeless by its ladder ([`Self::hopeless`]):
    /// the run's catches and span, and the longest gap a body that never left the spot kept it over; empty at any other catch.
    pub fn hopeless_note(&self, time: u32, feet: Vec3) -> String {
        let Some(spot) = self.spots.iter().find(|spot| spot.last == time && near(spot.at, feet)) else {
            return String::new();
        };
        match spot.counted() {
            Some((first, times)) if times == HOPELESS_TIMES => format!(
                "; hopeless (Ladder): {times} catches over {:.1} s at one spot{}",
                f64::from(time.saturating_sub(first)) / 1_000.0,
                spot.kept_gap_ms.map_or(String::new(), |gap| format!(
                    ", kept over a gap of {:.1} s by a body that never left it",
                    f64::from(gap) / 1_000.0
                ))
            ),
            _ => String::new(),
        }
    }

    /// A way out of the zones of set `set` (`Hazards::set_of`) toward
    /// `goal`, at `time`: whether it is the second out of those zones
    /// toward that goal within [`ZONE_AGAIN_MS`], with the body off their
    /// floors in between (another way out in one stay is not counted).
    /// Then the way there goes in and out again (a zone between it and its
    /// goal that keeps coming on as it gets there), and the goal is given
    /// up for a while (`Bot::no_way_to`) for the play to choose again. A
    /// zone the body left is not held as on meanwhile: the Cologne anomaly
    /// bench's 15 s memory shut the only way's open windows (run 8: 11
    /// back-outs, 79.5 s to the goal against 41.7 s).
    pub fn zone_escape(&mut self, time: u32, set: ZoneSet, goal: Vec3) -> bool {
        self.zone_escapes
            .retain(|&(_, _, at, _)| time < at.saturating_add(ZONE_AGAIN_MS));
        let same =
            |&(s, g, _, _): &(ZoneSet, Vec3, u32, bool)| s == set && g.distance_xz(goal) <= ZONE_GOAL_M;
        let again = self.zone_escapes.iter().any(|e| same(e) && e.3);
        match self.zone_escapes.iter_mut().find(|e| same(e) && !e.3) {
            Some(stay) => stay.2 = time,
            None => self.zone_escapes.push((set, goal, time, false)),
        }
        again
    }

    /// The body is on a floor of the zones of set `set` (0: none): the
    /// ways out of other zones' floors are left ([`Self::zone_escape`]).
    pub fn zone_on(&mut self, set: ZoneSet) {
        for escape in self.zone_escapes.iter_mut().filter(|e| e.0 != set) {
            escape.3 = true;
        }
    }

    /// [held fail-fast] Its walk held at `feet` (its reckoning held by the walk grid with a walk key down, `drive::held_watch`), the
    /// grid's walk `steps` there crossing the face that holds it: the leg failed at once. Gives the fast try's number at this spot,
    /// or none past [`HELD_FAST_TRIES`] at one spot ([`near`]) within [`AGAIN_MS`] of the last: the world's watch and its ladder
    /// ([`Self::walking_in`]: back off, side step, give up) take it then, as before. Taken: each step is shut to this body's searches
    /// one way for [`WALK_SHUT_MS`] (its way back stays open, and no floor is kept out).
    ///
    /// [held link] Nothing is told to the match from here: a fast fail has no guard against a body beside or a hit, and about a
    /// quarter of the holds it takes move on by themselves; its two tries at one spot told the same steps twice, which shut them
    /// for the match by one bot. The match hears a walk from the ladder's give-ups ([`Self::shut_walk_on_give_up`]).
    pub fn held_walk(&mut self, time: u32, feet: Vec3, steps: &[(mapdata::NodeId, mapdata::NodeId)]) -> Option<u32> {
        self.held_spots.retain(|&(_, last, _)| last + AGAIN_MS > time);
        let times = match self.held_spots.iter_mut().find(|(at, _, _)| near(*at, feet)) {
            Some((_, last, times)) => {
                *last = time;
                *times += 1;
                *times
            }
            None => {
                self.held_spots.push((feet, time, 1));
                1
            }
        };
        if times > HELD_FAST_TRIES {
            return None;
        }
        self.walk_shuts.retain(|shut| shut.until > time);
        for &(from, to) in steps {
            match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (from, to)) {
                Some(shut) => shut.until = shut.until.max(time + WALK_SHUT_MS),
                None => self.walk_shuts.push(WalkShut { from, to, since: time, until: time + WALK_SHUT_MS, kind: WalkShutKind::HeldFast }),
            }
        }
        #[cfg(test)]
        {
            self.last_fast = Some(time);
        }
        Some(times)
    }

    /// [bench, team hits] When its walk was last failed fast ([`Self::held_walk`]; none: never), its own walk steps shut at
    /// `time`, and the match's dead walks shared to it: the bench's team-hit lines only.
    #[cfg(test)]
    pub(crate) fn walk_fail_state(&self, time: u32) -> (Option<u32>, usize, usize) {
        let own = self.walk_shuts.iter().filter(|s| s.until > time).count();
        (self.last_fast, own, self.dead_walks.len())
    }

    /// [held fail-fast] The match's dead walks' steps (`DeadLinks::shut_walks`; none while its team's `unstick.dead_links` is off):
    /// every search of this body keeps off them, one way, as off its own ([`Self::shut_walks`]). [held link] `now`: the time they
    /// are shared, kept for a step from the time it was first shared.
    pub fn share_dead_walks(&mut self, steps: Vec<(mapdata::NodeId, mapdata::NodeId)>, now: u32) {
        let since = |a, b| self.dead_walks.iter().find(|&&(x, y, _)| (x, y) == (a, b)).map_or(now, |&(_, _, since)| since);
        self.dead_walks = steps.into_iter().map(|(a, b)| (a, b, since(a, b))).collect();
    }

    /// [held fail-fast] The walk steps every search of this body keeps off at `time`, one way: its own ([`Self::held_walk`],
    /// [`Self::shut_walk_on_give_up`]) and the match's dead walks ([`Self::share_dead_walks`]). None when none is: the search as it was.
    pub fn shut_walks(&self, time: u32) -> Option<std::sync::Arc<mapdata::regions::ShutWalks>> {
        let own = self.walk_shuts.iter().filter(|s| s.until > time).map(|s| (s.from, s.to));
        let all: Vec<_> = own.chain(self.dead_walks.iter().map(|&(a, b, _)| (a, b))).collect();
        (!all.is_empty()).then(|| std::sync::Arc::new(mapdata::regions::ShutWalks::shut_walks_of(all)))
    }

    /// Active walk steps shut by [`Self::shut_walk_on_give_up`] at `time`: kept shut even in `unshut` fallback searches.
    pub fn give_up_shut_walks(&self, time: u32) -> Option<std::sync::Arc<mapdata::regions::ShutWalks>> {
        let give_up: Vec<_> = self
            .walk_shuts
            .iter()
            .filter(|s| s.until > time && s.kind == WalkShutKind::GiveUp)
            .map(|s| (s.from, s.to))
            .collect();
        (!give_up.is_empty()).then(|| std::sync::Arc::new(mapdata::regions::ShutWalks::shut_walks_of(give_up)))
    }

    /// Whether any active walk shut at `time` is reopenable in a last-resort `unshut` search (`HeldFast`, [held link] `Failed`, or
    /// team `dead_walks` not superseded by an active `GiveUp` shut).
    pub fn has_reopenable_walks(&self, time: u32) -> bool {
        let is_give_up = |a: mapdata::NodeId, b: mapdata::NodeId| {
            self.walk_shuts
                .iter()
                .any(|s| s.until > time && s.kind == WalkShutKind::GiveUp && (s.from, s.to) == (a, b))
        };
        self.walk_shuts
            .iter()
            .any(|s| s.until > time && matches!(s.kind, WalkShutKind::HeldFast | WalkShutKind::Failed))
            || self.dead_walks.iter().any(|&(a, b, _)| !is_give_up(a, b))
    }

    /// Shut an active Walk leg locally on `Recovery::GiveUp` when genuinely held by geometry (`by_keys`, no close enemy
    /// capsule within [`BESIDE_M`], no combat hit within 2 s, and feet near the leg's start floor), on `self.walk_shuts` for
    /// [`WALK_SHUT_MS`]. Returns true when the step was shut.
    ///
    /// [held link] With no body at all within [`BESIDE_M`] (an enemy's capsule holds a body; friends pass through each other, but
    /// a give-up next to any body is left out of what is counted, so only a bot alone at the face counts), and the body facing its
    /// leg's next point within [`GIVE_UP_FACING_COS`] (`yaw`, the world's; none: not counted), the give-up counts:
    /// - its steps: the leg's own step when the leg is a grid walk; on a pulled leg (no grid link of any kind between its points,
    ///   its next point more than [`PULLED_LEG_CELLS`] cells on) the walk steps the held body pushes across toward it
    ///   (`drive::crossing_steps`), shut to nothing here. With none, or a leg to its own floor or a neighbour, nothing counts;
    /// - each is told to the match as a walk it failed (`FailedKind::Walk`). The match counts a walk once a bot, so two bots must
    ///   give it up for the match to shut it (`DeadLinks::learn`); a world showing a body across it makes it again;
    /// - each counts one of this body's own give-ups there, two ([`OWN_FAILS`]) shutting it to this body's searches for the match
    ///   ([`WalkShutKind::Failed`], [`Self::take_own_failed`]). A give-up at a spot the ladder holds hopeless (its fifth catch
    ///   there or later, the note's "hopeless (Ladder)") counts both: the body was held there by its keys, alone and unhit, five
    ///   times. The held link's small world: at 5 s a give-up and one count each, a doorway five rows wide took 160 s to go round.
    ///
    /// A body facing away from its next point pushes its keys into whatever is in front of it, not across the steps toward the
    /// point: on the held link's small world a bot whose route had turned back from the doorway gave up facing 114-124 degrees off
    /// it, and the steps toward its next point (open floor) were shut to it and opened again by its next walk, 5 at a time.
    ///
    /// Before, a give-up shut the leg for its own body alone, 10 s at a time: on level_03 day_2's gap of the 0.25 m lattice shift
    /// (the throwaway gap walk of 2026-12-07) a bot gave its leg (-22.1, -2.1) -> (-21.9, -2.1) up 15 times in 180 s.
    #[allow(clippy::too_many_arguments)]
    pub fn shut_walk_on_give_up(
        &mut self,
        time: u32,
        grid: &mapdata::WalkGrid,
        feet: Vec3,
        from: super::path::Waypoint,
        next: super::path::Waypoint,
        by_keys: bool,
        beside: Option<super::view::Beside>,
        last_hit_ms: Option<u32>,
        yaw: Option<f32>,
    ) -> bool {
        const GIVE_UP_HIT_QUIET_MS: u32 = 2_000;
        const LEG_NEAR_FLAT_M: f32 = 1.0;
        const LEG_NEAR_UP_M: f32 = 0.8;
        if !by_keys
            || beside.is_some_and(|b| b.enemy && b.distance_m <= BESIDE_M)
            || last_hit_ms.is_some_and(|at| time.saturating_sub(at) < GIVE_UP_HIT_QUIET_MS)
            || next.jump.is_some()
            || next.at.y <= feet.y - mapdata::grid::LIP_DROP_M
            || feet.distance_xz(from.at) > LEG_NEAR_FLAT_M
            || (feet.y - from.at.y).abs() > LEG_NEAR_UP_M
        {
            return false;
        }
        let alone = beside.is_none_or(|b| b.distance_m > BESIDE_M);
        let facing = yaw.is_some_and(|yaw| {
            let want = super::kin::yaw_of([next.at.x - feet.x, next.at.z - feet.z]);
            super::kin::wrap(want - yaw).cos() >= GIVE_UP_FACING_COS
        });
        let link = grid.links(from.node).find(|&(to, _)| to == next.node).map(|(_, kind)| kind);
        let (steps, shut_here) = match link {
            Some(mapdata::LinkKind::Walk) => (vec![(from.node, next.node)], true),
            // A leg over a link of another kind is not a walk's.
            Some(_) => return false,
            // [held link] A pulled leg: its next point floors on. A leg to its own floor or the next one (a play's goal a step off,
            // a trap's stand) has no step of its own to count.
            None if from.at.distance_xz(next.at) > grid.cell_size() * PULLED_LEG_CELLS => {
                (super::drive::crossing_steps(grid, feet, next.at), false)
            }
            None => return false,
        };
        if shut_here {
            self.walk_shuts.retain(|s| s.until > time);
            match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (from.node, next.node)) {
                Some(shut) if shut.kind == WalkShutKind::Failed => {}
                Some(shut) => {
                    shut.until = time + WALK_SHUT_MS;
                    shut.kind = WalkShutKind::GiveUp;
                }
                None => self.walk_shuts.push(WalkShut {
                    from: from.node,
                    to: next.node,
                    since: time,
                    until: time + WALK_SHUT_MS,
                    kind: WalkShutKind::GiveUp,
                }),
            }
        }
        if alone && facing {
            let counts = if self.hopeless_here(time, feet) { OWN_FAILS } else { 1 };
            for &(a, b) in &steps {
                self.failed_links.push(super::dead_links::FailedLink {
                    kind: super::dead_links::FailedKind::Walk,
                    take_off: grid.position(a),
                    landing: grid.position(b),
                });
                self.count_own_fail(time, a, b, counts);
            }
        }
        shut_here
    }

    /// [held link] `counts` more of this body's own give-ups at the walk step `a` -> `b`; at [`OWN_FAILS`] the step is shut to its
    /// searches for the match ([`WalkShutKind::Failed`]).
    fn count_own_fail(&mut self, time: u32, a: mapdata::NodeId, b: mapdata::NodeId, counts: u8) {
        if self.made_walks.contains(&(a, b)) {
            return;
        }
        let n = match self.walk_fails.iter_mut().find(|f| (f.0, f.1) == (a, b)) {
            Some(f) => {
                let kept = if time.saturating_sub(f.3) <= OWN_FAILS_KEPT_MS { f.2 } else { 0 };
                f.2 = kept.saturating_add(counts).min(OWN_FAILS);
                f.3 = time;
                f.2
            }
            None => {
                self.walk_fails.push((a, b, counts.min(OWN_FAILS), time));
                counts.min(OWN_FAILS)
            }
        };
        if n < OWN_FAILS {
            return;
        }
        match self.walk_shuts.iter_mut().find(|s| (s.from, s.to) == (a, b)) {
            Some(shut) if shut.kind == WalkShutKind::Failed => return,
            Some(shut) => {
                shut.kind = WalkShutKind::Failed;
                shut.until = u32::MAX;
            }
            None => self.walk_shuts.push(WalkShut { from: a, to: b, since: time, until: u32::MAX, kind: WalkShutKind::Failed }),
        }
        self.own_failed.push((a, b));
    }

    /// [held link] The walk steps the match knows a body walked (`DeadLinks::made_walks`): a step this body shut for itself by its
    /// own give-ups ([`WalkShutKind::Failed`]) is opened, and its give-ups there are not counted again. A human or a mate across
    /// a step it gave up at is the client making it.
    pub fn share_made_walks(&mut self, steps: Vec<(mapdata::NodeId, mapdata::NodeId)>) {
        self.walk_shuts.retain(|s| !(s.kind == WalkShutKind::Failed && steps.contains(&(s.from, s.to))));
        self.walk_fails.retain(|f| !steps.contains(&(f.0, f.1)));
        self.made_walks = steps;
    }

    /// [held link] The walk steps shut to this body for the match by its own give-ups since the last call, for the log.
    pub fn take_own_failed(&mut self) -> Vec<(mapdata::NodeId, mapdata::NodeId)> {
        std::mem::take(&mut self.own_failed)
    }

    /// [held link] Whether the catch at `time` at `feet` is the [`HOPELESS_TIMES`]th or a later one at its spot
    /// ([`Self::hopeless_note`]'s count).
    fn hopeless_here(&self, time: u32, feet: Vec3) -> bool {
        self.spots
            .iter()
            .any(|spot| spot.last == time && near(spot.at, feet) && spot.counted().is_some_and(|(_, times)| times >= HOPELESS_TIMES))
    }

    /// [held fail-fast] Two worlds of one life showed this body at `before`, then at `feet`: a walk step shut to it (its own or the
    /// match's) that the way between them crossed is a walk the client makes. Crossed: forward motion along `p -> q` of at least
    /// `(step_len * 0.5).max(0.25)` from at most the step's middle to its landing ([held link] within [`WALK_REACHED_M`]), passing within
    /// [`WALK_PASSED_M`] of the step's middle (flat), `before` at its start floor's height and `feet` at its end's (within
    /// [`WALK_PASSED_UP_M`]). Its own shut of each is lifted, and each is told to the match as made ([`Self::tell_made_links`],
    /// `DeadLinks::made`: a dead walk opened, its siblings with it). Gives how many were.
    ///
    /// [held link] Of the steps this body failed itself (its own shuts and give-ups), only one shut at or before `before_time` (the
    /// earlier world's) counts; a match's dead walk it never failed counts on any way across it. The way from a world before the
    /// shut is the walk up to the hold, and it crosses the steps shut ahead of the reckoned feet, which the world's feet are past by a
    /// few tenths. The held link's small world (`tests/held_link_walk.rs`): every step the held body shut, told and given up was
    /// made so within a world, and the doorway was never shut for the match.
    pub fn walk_passed(&mut self, grid: &mapdata::WalkGrid, before_time: u32, before: Vec3, feet: Vec3) -> usize {
        if self.walk_shuts.is_empty() && self.dead_walks.is_empty() {
            return 0;
        }
        let crossed = |(a, b): (mapdata::NodeId, mapdata::NodeId)| walk_crossed(grid.position(a), grid.position(b), before, feet);
        // [held link] A step this body failed itself counts only on a way from a world after its shut (the walk up to its own hold
        // crosses the steps shut ahead of its reckoned feet); a match's dead walk it never failed counts on any way across.
        // For a dead walk it failed too, the later of the sharing and its own failure.
        let own_since = |a: mapdata::NodeId, b: mapdata::NodeId| {
            let fails = self.walk_fails.iter().filter(|f| (f.0, f.1) == (a, b)).map(|f| f.3);
            fails.chain(self.walk_shuts.iter().filter(|w| (w.from, w.to) == (a, b)).map(|w| w.since)).max()
        };
        let mut passed: Vec<(mapdata::NodeId, mapdata::NodeId)> = self
            .walk_shuts
            .iter()
            .filter(|w| w.since <= before_time)
            .map(|w| (w.from, w.to))
            .chain(
                self.dead_walks
                    .iter()
                    .filter(|&&(a, b, since)| own_since(a, b).is_none_or(|own| since.max(own) <= before_time))
                    .map(|&(a, b, _)| (a, b)),
            )
            .filter(|&step| crossed(step))
            .collect();
        passed.sort_unstable();
        passed.dedup();
        for &(a, b) in &passed {
            self.walk_shuts.retain(|w| (w.from, w.to) != (a, b));
            self.walk_fails.retain(|f| (f.0, f.1) != (a, b));
            let link = super::dead_links::FailedLink { kind: super::dead_links::FailedKind::Walk, take_off: grid.position(a), landing: grid.position(b) };
            if !self.made_links.iter().any(|made| made.same(&link)) {
                self.made_links.push(link);
            }
        }
        passed.len()
    }

    /// A fall off its route from `at` (the route's floor it fell from,
    /// [`Route::fell_from`]): the spot there is avoided from the first
    /// fall (where it is the only way, the bot takes it anyway), and is the
    /// same spot while it is kept (a way back up to it takes a while).
    pub fn fell(&mut self, time: u32, at: Vec3) {
        self.told.push((at, true));
        self.spots.retain(|spot| spot.last + SPOT_KEPT_MS > time);
        match self.spots.iter_mut().find(|spot| near(spot.at, at)) {
            Some(spot) => {
                spot.last = time;
                spot.times += 1;
                // [ladder after a fall] Each genuine route fall starts its catches again: only the stucks after the last fall count.
                spot.mark = Mark::Marked(None);
                // [NV2] The body fell off it.
                spot.stay = Stay::Left;
            }
            // The body fell off it: it is off the spot from the fall ([NV2] no run goes on there for a body that never left).
            None => self.spots.push(Spot { stay: Stay::Left, ..Spot::new(at, time, 1, Mark::Marked(None)) }),
        }
    }

    /// Marks `at` for a failed jump or drop link ([`Self::failed_jump`], [`Self::failed_drop`]): avoided as a fall spot
    /// without inflating [`Spot::times`]. Never erases pre-existing `Mark::Unmarked` catches (`first`, `times`) into
    /// `Mark::Marked(None)` — preserves them in `Mark::Marked(Some(Caught))` so earlier ladder catches still count
    /// toward [`Self::hopeless`] — while transitioning same-tick first-catch `failed_drop`s to `Mark::Marked(None)`
    /// so link failures alone never trigger [`Self::hopeless`].
    fn mark_failed_link(&mut self, time: u32, at: Vec3, same_tick_first_drop: bool) {
        self.told.push((at, true));
        self.spots.retain(|spot| spot.last + SPOT_KEPT_MS > time);
        match self.spots.iter_mut().find(|spot| near(spot.at, at)) {
            Some(spot) => {
                spot.last = time;
                match spot.mark {
                    Mark::Unmarked if same_tick_first_drop && spot.times == 1 && spot.first == time => {
                        spot.mark = Mark::Marked(None);
                    }
                    Mark::Unmarked => {
                        spot.mark = Mark::Marked(Some(Caught { first: spot.first, times: spot.times }));
                        log::trace!(
                            "stuck: failed link at ({:.2}, {:.2}, {:.2}) preserving {} unmarked catches since {}",
                            at.x, at.y, at.z, spot.times, spot.first
                        );
                    }
                    Mark::Marked(Some(caught)) => {
                        log::trace!(
                            "stuck: failed link at ({:.2}, {:.2}, {:.2}) preserving {} caught ticks since {}",
                            at.x, at.y, at.z, caught.times, caught.first
                        );
                    }
                    Mark::Marked(None) => {}
                }
            }
            None => self.spots.push(Spot::new(at, time, 0, Mark::Marked(None))),
        }
    }

    /// Whether it has nothing left to try, and since when: in a pocket
    /// whose every exit it tried ([`super::escape::Trapped::gave_up`]), or
    /// caught at one spot [`HOPELESS_TIMES`] times in a run (every step of
    /// the ladder tried, then its last step again; each catch within
    /// [`AGAIN_MS`] of the one before, or [NV2] the body never off the spot
    /// between them, and the run still on: [`Spot::runs_on`]). `since` is
    /// the first stuck of the run, or when it found itself in the pocket; a
    /// pocket of an earlier life (before `life_from`) is not this one's.
    pub fn hopeless(&self, now: u32, life_from: u32) -> Option<Hopeless> {
        let pocket = self
            .escape
            .as_ref()
            .map(super::escape::Escape::trapped)
            .filter(|trapped| trapped.gave_up && trapped.since >= life_from)
            .map(|trapped| Hopeless {
                since: trapped.since,
                why: trapped.shut.map_or(HopelessWhy::Pocket, HopelessWhy::ShutPocket),
            });
        let ladder = self
            .spots
            .iter()
            .filter_map(|spot| {
                // [ladder after a fall] A spot a fall or a failed jump or drop marked counts the stucks after its last mark only:
                // the fall in is no try of the way out (batt-m1's pit, (-9.5, 14.6, 35.5): fallen in, three jumps out failed, then
                // a GiveUp every 7 s for 80 s, never hopeless).
                // [NV2] The run lasts while the body has not left the spot, as its catches do (`Spot::runs_on`).
                let (first, times) = spot.counted()?;
                (first >= life_from && times >= HOPELESS_TIMES && spot.runs_on(now))
                    .then_some(Hopeless { since: first, why: HopelessWhy::Ladder(spot.at) })
            })
            .min_by_key(|hopeless| hopeless.since);
        [pocket, ladder].into_iter().flatten().min_by_key(|h| h.since)
    }

    /// A jump of its route from `at` (the take-off) that did not get the
    /// body up in its tries (`motor::JUMP_TRIES`): the spot is avoided from
    /// the first time, as a fall's ([`Self::fell`]; where it is the only
    /// way, the bot takes it anyway). The grid's jumps of 0.9-1.05 m are at
    /// the client's reach: some it never makes (`player_bots_stuck.md`
    /// §8.9).
    ///
    /// Its `landing` (when the route says) is also shut to every search of
    /// this body for [`JUMP_SHUT_MS`] ([`Self::shut_landings`]): the motor
    /// will not make that jump again before then, and a search that found
    /// no other way was handed the same route every tick.
    pub fn failed_jump(&mut self, time: u32, at: Vec3, landing: Option<Vec3>) {
        self.mark_failed_link(time, at, false);
        if let Some(landing) = landing {
            self.shut(Shut { kind: ShutKind::Jump, landing, lasts: Lasts::Until(time + JUMP_SHUT_MS) }, time);
            self.failed_links.push(super::dead_links::FailedLink { kind: FailedKind::Jump, take_off: at, landing });
            if !self.spent.iter().any(|&old| on_landing(old, landing)) {
                self.spent.push(landing);
            }
        }
    }

    /// Shuts the ledge siblings of a jump this bot just failed (`dead_links::ledge_siblings`) for [`JUMP_SHUT_MS`] on this
    /// bot alone, without marking them spent or reporting them to the match: prevents bouncing 0.7 m sideways onto a parallel
    /// jump on the same ledge while keeping [`Self::last_resort`] safety if no walk detour exists.
    pub fn shut_jump_siblings(&mut self, time: u32, siblings: &[super::dead_links::FailedLink]) {
        for sibling in siblings {
            if !self.spent.iter().any(|&old| on_landing(old, sibling.landing)) {
                self.shut(
                    Shut { kind: ShutKind::JumpSibling, landing: sibling.landing, lasts: Lasts::Until(time + JUMP_SHUT_MS) },
                    time,
                );
            }
        }
    }

    /// [unreached take-off] A jump of its route given up ([`Self::failed_jump`]) while the body stands under its take-off's floor
    /// ([`take_off_unreached`]): the walk onto the take-off failed with it, so the take-off's floor is shut to this body's
    /// searches for [`JUMP_SHUT_MS`] too, as the jump's landing is. This body's try only: nothing is told to the match's dead links
    /// and nothing is spent, so another body (and this one, once the shut ends) may walk onto it and jump. Level 5 day 2's
    /// take-off (6.63, 6.58, 11.16), v65 C batt-m5-s4 place 7: the body slid off that narrow top onto the slope north of it
    /// ((6.6, 6.09, 11.6)), lined up from there up a slope no client walks, gave the jump up, and the next search handed back the
    /// same take-off (72 s there).
    pub fn unreached_take_off(&mut self, time: u32, take_off: Vec3) {
        self.shut(Shut { kind: ShutKind::Jump, landing: take_off, lasts: Lasts::Until(time + JUMP_SHUT_MS) }, time);
    }

    /// [A386] A sprint link the client refuses this body now (`motor::Walked::JumpRefused`): its `landing` is shut to this body's
    /// searches for `ms` (its longest think: the refusal is asked again at least that often), as a jump given up is, but the spot
    /// is no fall and the link is no failed one: the link is the client's when the sprint is.
    pub fn refused_jump(&mut self, time: u32, landing: Vec3, ms: u32) {
        self.shut(Shut { kind: ShutKind::Refused, landing, lasts: Lasts::Until(time + ms) }, time);
    }

    /// A body held at the top of its route's drop down (the stuck ladder fired there while the route goes on below):
    /// the drops off where it stands (`landings`, [`drops_off`]) are shut to every search of this body for `kept_ms`, as
    /// a jump it gave up ([`Self::failed_jump`]), and the spot is a fall's for it and its team ([`Self::fell`]). The
    /// grid's drop takes the landing's ceiling at the cell's centre only, so a drop whose body does not fit over its
    /// landing at the top's height is a link the client never takes (Chemical Plant's spawn ledge, A199: a slot of
    /// 0.2-0.3 m under the platform's edge, 9 live bots held 1-9 minutes, each search handing back the same drop).
    ///
    /// `taken`: the drop its route went down (its take-off and landing waypoints), told to the match as a link it failed
    /// (`dead_links.rs`); the others beside it are shut for this body only.
    pub fn failed_drop(&mut self, time: u32, at: Vec3, landings: &[Vec3], kept_ms: u32, taken: Option<(Vec3, Vec3)>) {
        self.mark_failed_link(time, at, true);
        for &landing in landings {
            self.shut(Shut { kind: ShutKind::Drop, landing, lasts: Lasts::Until(time + kept_ms) }, time);
        }
        if let Some((take_off, landing)) = taken {
            self.failed_links.push(super::dead_links::FailedLink { kind: FailedKind::Drop, take_off, landing });
        }
        #[cfg(test)]
        {
            drop_shuts::count(drop_shuts::FIRES);
            drop_shuts::add(drop_shuts::LANDINGS, landings.len() as u64);
            self.drop_watch = Some((time, at));
        }
    }

    /// Keeps `shut` (a landing within an earlier one of its kind lengthens that one) and lets the ended ones go.
    fn shut(&mut self, shut: Shut, time: u32) {
        self.shut_landings.retain(|old| old.lasts.at(time));
        match self.shut_landings.iter_mut().find(|old| old.kind == shut.kind && old.covers(shut.landing)) {
            Some(old) => old.lasts = old.lasts.longer(shut.lasts),
            None => self.shut_landings.push(shut),
        }
    }

    /// The links it failed since the match last heard, for `DeadLinks::learn`.
    pub fn tell_failed_links(&mut self) -> Vec<super::dead_links::FailedLink> {
        std::mem::take(&mut self.failed_links)
    }

    /// [unstick.link_made] A world showed this body up its route jump from `take_off` to `landing` (`motor::on_top`, A387's
    /// judge): a failure of it the motor declared on the model's word ([`Self::failed_jump`]) is taken back: the landing's
    /// jump shut to this body's searches is lifted, and the failure not yet told to the match is dropped. The link is told to
    /// the match as made ([`Self::tell_made_links`], `DeadLinks::made`). Gives whether a shut or a failure was taken back.
    /// The fall spot [`Self::failed_jump`] set stays (a cost, not a shut).
    pub fn link_made(&mut self, take_off: Vec3, landing: Vec3) -> bool {
        let link = super::dead_links::FailedLink { kind: FailedKind::Jump, take_off, landing };
        let before = (self.shut_landings.len(), self.failed_links.len());
        self.shut_landings
            .retain(|shut| !(matches!(shut.kind, ShutKind::Jump | ShutKind::JumpSibling) && shut.covers(landing)));
        self.spent.retain(|&old| !on_landing(old, landing));
        self.failed_links.retain(|failed| !failed.same(&link));
        if !self.made_links.iter().any(|made| made.same(&link)) {
            self.made_links.push(link);
        }
        before != (self.shut_landings.len(), self.failed_links.len())
    }

    /// The route jumps a world showed it up since the match last heard, for `DeadLinks::made`.
    pub fn tell_made_links(&mut self) -> Vec<super::dead_links::FailedLink> {
        std::mem::take(&mut self.made_links)
    }

    /// The match's dead links (`DeadLinks::shut`; none while its team's `unstick.dead_links` is off): every search of this
    /// body keeps off them as off its own shut landings, for the match.
    pub fn share_dead(&mut self, dead: Vec<Shut>) {
        self.dead = dead;
    }

    /// The match's once-failed landings (`DeadLinks::failing_landings`): soft-penalised via runtime `LinkBias`.
    pub fn share_failing_landings(&mut self, landings: std::sync::Arc<[(f32, f32, f32)]>) {
        self.failing_landings = (!landings.is_empty()).then_some(landings);
    }

    /// Shared once-failed landings for this body's route filters.
    pub fn failing_landings(&self) -> Option<std::sync::Arc<[(f32, f32, f32)]>> {
        self.failing_landings.clone()
    }

    /// Whether a search of this body that finds no way at `time` proves the goal has none (`Bot::no_way_to`, which its
    /// team learns for [`super::search::TEAM_NO_WAY_KEEP_MS`]): not while it holds a drop it shut ([`Self::failed_drop`]),
    /// as the search failed for this body's own landings, not for the goal (A199: 47 of the ON side's 95 Collect "no way
    /// to it" ends came within 45 s after that bot's own shut, 1.2 m from its spot at the median). A jump's shut keeps
    /// today's rule.
    ///
    /// Nor while the match's dead links are shut to it (`dead_links.rs`): the search failed for links that may be its only
    /// way, and the search without them (`unstick.drop_shut_last_resort`, [`Self::last_resort`]) is what proves it, as for its
    /// own drops. The first bench of the switch counted them as proof: "no way" 1,738 -> 3,062 over 8 cells (z +1.3), as
    /// a search whose last resort went on to the next polls was taken for proof meanwhile.
    ///
    /// [jump loop v2] A dead link over a jump this body's motor gave up ([`Self::is_spent`]) is no such link: the last resort keeps
    /// it shut for this body, so it is no way for this body as its own jump's shut is, and the search is the proof. #2501 kept
    /// them shut with no proof: the body's last resort gave none, its no-way proved nothing, and it searched the same goal every
    /// think (the confirm bench of 2026-11-23, its leave-one-out: no way 2,524 against 258 without it in batt-m3-s2, 3,242
    /// against 1,620 in tdm-m6-s2).
    pub fn no_way_is_proof(&self, time: u32) -> bool {
        let proof = !self
            .shut_landings(time)
            .any(|shut| matches!(shut.kind, ShutKind::Drop | ShutKind::JumpSibling) || (shut.lasts == Lasts::Match && !self.is_spent(&shut)));
        #[cfg(test)]
        if proof && self.shut_landings(time).any(|shut| shut.lasts == Lasts::Match && self.is_spent(&shut)) {
            super::dead_links::tally::count(super::dead_links::tally::PROOF_SPENT);
        }
        // [held fail-fast] Nor while walk steps are shut to it: the search failed for steps that may be its only way, and the last
        // resort without them proves it.
        proof && self.shut_walks(time).is_none()
    }

    /// [jump loop] Whether `shut` is a jump's landing this body's motor gave up ([`Self::spent`]): a route over it ends at once.
    pub fn is_spent(&self, shut: &Shut) -> bool {
        shut.kind == ShutKind::Jump && self.spent.iter().any(|&at| on_landing(at, shut.landing))
    }

    /// [jump loop v2] The landings of the jumps this body's motor gave up ([`Self::spent`]), for a filter made apart from it
    /// (a zone's way out, `RouteFilter::landings_opened`).
    pub fn spent_landings(&self) -> Vec<Vec3> {
        self.spent.clone()
    }

    /// The landings given up that every search keeps off at `time`: its own, then the match's dead links.
    pub fn shut_landings(&self, time: u32) -> impl Iterator<Item = Shut> + '_ {
        self.shut_landings.iter().chain(&self.dead).copied().filter(move |shut| shut.lasts.at(time))
    }

    /// The shut `landings` a search keeps off with the drops' and the match's dead links taken out
    /// (`unstick.drop_shut_last_resort`): the search that found no way with them all is made again with these, so a dead link
    /// that is the only way is taken again (`dead_links.rs`'s safety). `None` when none is either: that search would be the
    /// same one.
    ///
    /// [jump loop] A dead link over a jump this body's motor gave up ([`Self::spent`]) stays shut: the motor fails a route
    /// over it at once, with no press, and the route was handed to it again each time its own shut ended
    /// ([`JUMP_SHUT_MS`]). The combined checks of 2026-11-23 (level_06 TDM, seed 3, traced): two bots in one pit, every
    /// search "no way", 80 routes ended "jump failed" within 500 ms of being given, one bot every 10-13 s for 120 s.
    pub fn last_resort(&self, landings: &[Shut]) -> Option<Vec<Shut>> {
        let lifted = |shut: &Shut| {
            matches!(shut.kind, ShutKind::Drop | ShutKind::JumpSibling) || (shut.lasts == Lasts::Match && !self.is_spent(shut))
        };
        #[cfg(test)]
        if landings.iter().any(|shut| shut.lasts == Lasts::Match && self.is_spent(shut)) {
            super::dead_links::tally::count(super::dead_links::tally::KEPT_SPENT);
        }
        landings.iter().any(lifted).then(|| landings.iter().copied().filter(|shut| !lifted(shut)).collect())
    }

    /// [`Self::shut_landings`] for a search from `feet`; with `from_top` (`unstick.drop_shut_from_top`) a drop's
    /// landing only while the body stands over it by more than [`DROP_SHUT_BELOW_M`]: the drop was shut at its top, and a
    /// body that got down to its landing's height anyway walks on those floors (A251: Vector Laboratory, a body at 11.6 with
    /// the landings of the drops it had shut at 11.59, each new shut lengthening them, had no way for 63 s).
    ///
    /// [dead drops kept] The lift is for this body's own drop shuts. A drop the match shut as dead (`Lasts::Match`,
    /// `dead_links.rs`) stays shut for a body below or level with its landing ([`lifted_from`]): its failures are at its top,
    /// whichever way a body comes, and a body planning from lower ground reaches the top by the way up (rev-75 owner test,
    /// Vector Laboratory, the drop (31.4, 22.0, -14.1) -> (32.0, 21.0, -14.5) shut for the match at 118,808 ms: a mate at
    /// feet 20.8 had it lifted, went up and onto it again, 50 s stuck in two episodes, and another bot 9 s). Only a body on the
    /// landing's own floor ([`Shut::covers`]) has it lifted, as A251's body stood on its own landings; where the dead drop is
    /// the only way, the last resort ([`Self::last_resort`]) takes it again.
    pub fn shut_landings_from(&self, time: u32, feet: Vec3, from_top: bool) -> impl Iterator<Item = Shut> + '_ {
        self.shut_landings(time).filter(move |shut| {
            let lifted = from_top && lifted_from(shut, feet);
            #[cfg(test)]
            if lifted {
                drop_shuts::count(drop_shuts::LIFTED);
            }
            !lifted
        })
    }

    /// [dead drops kept] The match's dead drops [`Self::shut_landings_from`] keeps shut for a search from `feet` that A251's
    /// lift took out before (a body at or under the landing's height, off the landing), for the bot's line (`drive.rs`).
    pub fn dead_drops_kept_from(&self, time: u32, feet: Vec3, from_top: bool) -> impl Iterator<Item = Shut> + '_ {
        self.dead
            .iter()
            .copied()
            .filter(move |shut| from_top && shut.lasts.at(time) && below_landing(shut, feet) && !lifted_from(shut, feet))
    }

    /// The bench's watch of a drop shut ([`drop_shuts`]): a world at `time` showed the body at `feet`, `stuck` if the
    /// ladder fired on it. Stuck again at the spot within [`drop_shuts::AGAIN_MS`], or off it (gone down, or
    /// [`SPOT_M`] away), or neither within [`drop_shuts::WATCH_MS`].
    #[cfg(test)]
    pub fn watch_drop(&mut self, time: u32, feet: Vec3, stuck: bool) {
        let Some((since, at)) = self.drop_watch else {
            return;
        };
        let outcome = if stuck && near(at, feet) && time <= since + drop_shuts::AGAIN_MS && time > since {
            drop_shuts::AGAIN
        } else if feet.distance_xz(at) > SPOT_M || feet.y < at.y - mapdata::grid::LIP_DROP_M {
            drop_shuts::LEFT
        } else if time > since + drop_shuts::WATCH_MS {
            drop_shuts::STILL
        } else {
            return;
        };
        drop_shuts::count(outcome);
        self.drop_watch = None;
    }

    /// The bench's watch of a drop shut: the bot killed itself first.
    #[cfg(test)]
    pub fn drop_watch_self_kill(&mut self) {
        if self.drop_watch.take().is_some() {
            drop_shuts::count(drop_shuts::SELF_KILL);
        }
    }

    /// Its stucks and falls since the team last heard, for [`TeamSpots::learn`].
    pub fn tell(&mut self) -> Vec<(Vec3, bool)> {
        std::mem::take(&mut self.told)
    }

    /// The team's spots to keep clear of ([`TeamSpots::avoided`]).
    pub fn share(&mut self, team: Vec<Vec3>) {
        self.team = team;
    }

    /// The spots to keep clear of at `time` on the way to `goal`: its own
    /// ([`Self::avoided`]) and the team's, but those within [`GOAL_FREE_M`]
    /// of the goal.
    pub fn avoided_for(&self, time: u32, goal: Vec3) -> impl Iterator<Item = Vec3> + '_ {
        self.avoided(time)
            .chain(self.team.iter().copied().filter(move |spot| {
                !(spot.distance_xz(goal) < GOAL_FREE_M && (spot.y - goal.y).abs() < SPOT_HEIGHT_M)
            }))
    }

    /// The spots to keep clear of at `time`.
    pub fn avoided(&self, time: u32) -> impl Iterator<Item = Vec3> + '_ {
        self.spots
            .iter()
            .filter(move |spot| {
                (spot.fell() || spot.times >= AVOID_AFTER) && spot.last + SPOT_KEPT_MS > time
            })
            .map(|spot| spot.at)
    }

    /// Whether `point` is near a spot to keep clear of.
    pub fn near_spot(&self, time: u32, point: Vec3) -> bool {
        self.avoided(time).any(|spot| near(spot, point))
    }

    /// Whether a route keeps clear of the spots (past its first metres).
    pub fn clear(&self, time: u32, route: &Route) -> bool {
        let spots: Vec<Vec3> = self.avoided(time).collect();
        if spots.is_empty() {
            return true;
        }
        let mut s = ROUTE_FROM_M;
        while s < route.length() {
            let point = route.floor_point(s);
            if spots.iter().any(|spot| {
                spot.distance_xz(point) < ROUTE_CLEAR_M && (spot.y - point.y).abs() < SPOT_HEIGHT_M
            }) {
                return false;
            }
            s += 0.5;
        }
        true
    }
}

/// How far a stuck recovery's escape keys are tested for a floor under their way (`UnstickTuning::escape_floor`), in
/// [`STRAFE_CLEAR_M`](super::drive)'s steps: held 0.5-1.3 s at a walk, a sidestep's back-diagonal jump carried a body
/// 3.3 m (A265, Station 705). GUESS: twice the step, 3 m.
pub const ESCAPE_REACH: f32 = 2.0;

/// The keys of one stuck recovery: a forward jump up the ledge the body is
/// held by (`Tactics::ledge_ahead`, asked only of a body that may jump), else
/// the escape keys, with no jump. [NV1] At [`Recovery::Hop`], the hop ([`HOP_KEYS`] and the jump) where `hop_lands` (its way
/// [`hop_lands`] and steps into no zone, and the body may jump) before the escape keys; at any step whose escape keys are none
/// (no way of them had a floor under it), the hop rather than no key at all.
///
/// [fix-move, owner-16 row 30] The second stop at a spot kept a back-diagonal jump with no ledge ahead: in 16 local matches at
/// 9694ea576, 399 of the 468 unstick jumps left the body at the same level 1.2-2.7 s later (owner-16 report 10, "an unstick
/// jump"). A jump with nothing to jump up is no way out; the escape keys and the replan (`Recovery::BackOff` drops the route,
/// `Sidestep` ends the play) are.
pub fn unstick_keys(recovery: Recovery, ledge: bool, escape: u32, hop_lands: bool) -> u32 {
    match (recovery, ledge, hop_lands) {
        (Recovery::BackOff | Recovery::Sidestep, true, _) => key::FORWARD | key::JUMP,
        (Recovery::Hop, _, true) => HOP_KEYS | key::JUMP,
        (_, _, true) if escape == 0 => HOP_KEYS | key::JUMP,
        (Recovery::BackOff | Recovery::Sidestep | Recovery::Hop | Recovery::GiveUp, _, _) => escape,
    }
}

/// [NV1] The yaws a hop is tried along from a body facing `yaw`, by the turn each takes: straight on, then 45, 90 and 135 deg
/// to each side, then about. The body turns to the one it takes and jumps forward along it ([`HOP_KEYS`]).
pub fn hop_yaws(yaw: f32) -> [f32; 8] {
    [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0].map(|k| super::kin::wrap(yaw + k * std::f32::consts::FRAC_PI_4))
}

/// [NV1] The hop's way from `feet` for a body facing `yaw`: the first of [`hop_yaws`] whose forward flight [`hop_lands`] and
/// whose way (flat, unit) `clear` passes (no zone on it).
pub fn hop_way(grid: &mapdata::WalkGrid, feet: Vec3, yaw: f32, clear: impl Fn(Vec3) -> bool) -> Option<f32> {
    hop_yaws(yaw).into_iter().find(|&along| {
        let [x, z] = super::kin::forward(along);
        let way = Vec3::new(x, 0.0, z);
        hop_lands(grid, feet, way) && clear(way)
    })
}

/// [NV1] The move keys of the ladder's hop ([`Recovery::Hop`], and a step whose escape keys found no floor): straight forward,
/// a human's jump out of a wedge. A hop with a side key fell: on the nav bench of 2026-12-05 (rev84, 96 matches), the hops
/// forward and to a side came down 1 m+ under the feet 5 times of 22 (fall damage twice), only to a side 5 of 24 (twice),
/// back 1 of 6; the unstick jumps straight forward (the hops and the ladder's ledge jumps) none of 68 (and none of 59), and
/// freed as often (84 %, against 82 % and 83 %).
pub const HOP_KEYS: u32 = key::FORWARD;

/// [NV1] Whether a hop from `feet` along the flat direction `way` (a unit vector, [`hop_way`]) lands on floor the grid
/// knows, as [`Tactics::floor_free_step`](super::tactics::Tactics::floor_free_step) tests a walk's way, with the standing jump's
/// reach: every half metre up to [`HOP_REACH_M`] a floor a body stands on within [`HOP_FLOOR_NEAR_M`] across, no more than a lip's
/// drop ([`mapdata::grid::LIP_DROP_M`]) under the feet and no more than the standing jump's top
/// ([`mapdata::grid::STANDING_JUMP_M`]) over them (at the first, half a metre out, no more than the walk's step: the take-off);
/// a point after the first with a floor over that but under a standing body's
/// height over the feet is a face the hop stops at, so the way is not looked at past it. A point with no such floor (only
/// lower ones, or a deck a body stands under) is an edge: no hop (a hop off a lip is a fall the ladder never takes).
pub fn hop_lands(grid: &mapdata::WalkGrid, feet: Vec3, way: Vec3) -> bool {
    let (low, high) = (feet.y - mapdata::grid::LIP_DROP_M, feet.y + mapdata::grid::STANDING_JUMP_M);
    let steps = (HOP_REACH_M / 0.5).ceil() as u32;
    for k in 1..=steps {
        let point = feet + way * (HOP_REACH_M * k as f32 / steps as f32);
        let near = HOP_FLOOR_NEAR_M;
        let floors = grid
            .floors_in([point.x - near, point.z - near, point.x + near, point.z + near])
            .filter(|&node| grid.position(node).distance_xz(point) <= near && grid.can_stand(node))
            .map(|node| grid.position(node).y);
        // The first half metre is the take-off: a floor within the walk's step of the feet (or down to a lip's drop). A ledge up
        // there with no such floor (batt-m6-s3 of 2026-12-05: 0.81 m up beside the feet over a 3.9 m gap) is not got up from rest.
        let top = if k == 1 { feet.y + grid.body().step } else { high };
        let (mut reached, mut face) = (false, false);
        for y in floors {
            reached |= (low..=top).contains(&y);
            // Over the jump's top and under a standing body's height over the feet: a face the hop stops at. A floor higher
            // still is a deck (or a bridge) the body passes under, no face: with no floor in reach, that point is an edge.
            face |= y > high && y < feet.y + grid.body().stand_height;
        }
        match (reached, face) {
            (true, _) => {}
            (false, true) if k > 1 => return true,
            (false, _) => return false,
        }
    }
    true
}

/// What a landing was shut for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShutKind {
    /// A jump the motor gave up ([`Stuck::failed_jump`]).
    Jump,
    /// A ledge sibling of a jump the motor just gave up ([`Stuck::shut_jump_siblings`]): shut for this bot's search
    /// and lifted on [`Stuck::last_resort`] if no detour exists.
    JumpSibling,
    /// A drop the body was held at the top of ([`Stuck::failed_drop`]).
    Drop,
    /// [A386] A sprint link the client refuses this body now ([`Stuck::refused_jump`]): shut as a jump given up, but not a
    /// given-up landing ([A390] a zone's way out by any way keeps it shut, `RouteFilter::landings_opened`).
    Refused,
}

/// A landing every search of a body keeps off, and for how long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shut {
    pub kind: ShutKind,
    pub landing: Vec3,
    pub lasts: Lasts,
}

/// How long a landing is shut ([`Shut`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lasts {
    /// The body's own, till this time, ms ([`Stuck::failed_jump`], [`Stuck::failed_drop`]).
    Until(u32),
    /// The match's dead link (`dead_links.rs`): for the rest of the match.
    Match,
}

impl Lasts {
    /// Whether it is shut at `time`.
    pub fn at(self, time: u32) -> bool {
        match self {
            Self::Until(until) => until > time,
            Self::Match => true,
        }
    }

    /// The longer of the two.
    fn longer(self, other: Self) -> Self {
        match (self, other) {
            (Self::Until(a), Self::Until(b)) => Self::Until(a.max(b)),
            _ => Self::Match,
        }
    }
}

impl Shut {
    /// A jump's landing shut for good, for the tests.
    #[cfg(test)]
    pub fn jump(landing: Vec3) -> Self {
        Self { kind: ShutKind::Jump, landing, lasts: Lasts::Match }
    }

    /// The match's dead link's landing (`DeadLinks::shut`).
    pub fn for_match(kind: ShutKind, landing: Vec3) -> Self {
        Self { kind, landing, lasts: Lasts::Match }
    }

    /// Whether floor `point` is on the landing ([`on_landing`]).
    pub fn covers(&self, point: Vec3) -> bool {
        on_landing(self.landing, point)
    }
}

/// Whether feet at `feet` stand less than [`DROP_SHUT_BELOW_M`] over a drop shut's landing: A251's height test.
fn below_landing(shut: &Shut, feet: Vec3) -> bool {
    shut.kind == ShutKind::Drop && feet.y - shut.landing.y < DROP_SHUT_BELOW_M
}

/// Whether [`Stuck::shut_landings_from`]'s lift takes `shut` out for a search from `feet`: a drop's landing the body stands at
/// or under ([`below_landing`]); a match's dead drop ([`Lasts::Match`]) only while the feet are on the landing itself.
fn lifted_from(shut: &Shut, feet: Vec3) -> bool {
    below_landing(shut, feet) && (shut.lasts != Lasts::Match || shut.covers(feet))
}

/// [jump loop v2] Whether `shut` is a jump's landing among `spent` (`Stuck::spent_landings`): [`Stuck::is_spent`] for a filter
/// made apart from the body.
pub fn spent_covers(spent: &[Vec3], shut: &Shut) -> bool {
    shut.kind == ShutKind::Jump && spent.iter().any(|&at| on_landing(at, shut.landing))
}

/// Whether floor `point` is on `landing`: within [`LANDING_SHUT_M`] across (the motor takes a jump or a drop 0.3 m from the
/// one it gave up as the same one) and [`LANDING_SHUT_UP_M`] up or down.
fn on_landing(landing: Vec3, point: Vec3) -> bool {
    landing.distance_xz(point) < LANDING_SHUT_M && (landing.y - point.y).abs() < LANDING_SHUT_UP_M
}

/// The landings of the drops off where a body stands (`feet`): every Drop and GapDrop link of the floors within
/// `near_m` across and [`DROP_TOP_M`] up or down of the feet that goes [`mapdata::grid::LIP_DROP_M`] or more down.
/// The drop the route took is among them, and those beside it that end on the same ground (a ledge's drops land
/// side by side, a cell apart).
pub fn drops_off(grid: &mapdata::grid::WalkGrid, feet: Vec3, near_m: f32) -> Vec<Vec3> {
    let mut landings: Vec<Vec3> = Vec::new();
    for node in grid.floors_in([feet.x - near_m, feet.z - near_m, feet.x + near_m, feet.z + near_m]) {
        let top = grid.position(node);
        if top.distance_xz(feet) > near_m || (top.y - feet.y).abs() > DROP_TOP_M {
            continue;
        }
        for (to, kind) in grid.links(node) {
            let landing = grid.position(to);
            if matches!(kind, mapdata::grid::LinkKind::Drop | mapdata::grid::LinkKind::GapDrop)
                && top.y - landing.y >= mapdata::grid::LIP_DROP_M
                && !landings.contains(&landing)
            {
                landings.push(landing);
            }
        }
    }
    landings
}

/// A floor this far up or down of the feet is the one they stand on, for [`drops_off`], metres: a step.
pub const DROP_TOP_M: f32 = 0.8;

/// A drop shut off a top ([`drops_off`]) lands a lip's drop under its top, and the top is within [`DROP_TOP_M`] of the feet: a
/// body at that top stands at least this high over the landing, metres ([`Stuck::shut_landings_from`]).
pub const DROP_SHUT_BELOW_M: f32 = mapdata::grid::LIP_DROP_M - DROP_TOP_M;

/// The bench's counts of the drops shut ([`Stuck::failed_drop`]) and what followed in the watch: stuck again at the
/// spot within [`AGAIN_MS`], off the spot (down, or [`SPOT_M`] away), still there after [`WATCH_MS`], or killed
/// itself first. Fires less the four are the watches a new life or a new shut ended.
#[cfg(test)]
pub mod drop_shuts {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const FIRES: usize = 0;
    pub const LANDINGS: usize = 1;
    pub const AGAIN: usize = 2;
    pub const LEFT: usize = 3;
    pub const STILL: usize = 4;
    pub const SELF_KILL: usize = 5;
    /// A drop's landing a search was not kept off: the body stands at its height or under it ([`super::Stuck::shut_landings_from`]).
    pub const LIFTED: usize = 6;
    /// A search that found no way with the drops it shut, searched again without them (`unstick.drop_shut_last_resort`): a
    /// way found, no way (proof for the plays), past the poll's floors.
    pub const UNSHUT_FOUND: usize = 7;
    pub const UNSHUT_NONE: usize = 8;
    pub const UNSHUT_LEFT: usize = 9;
    /// Stuck again at the spot this soon, ms: the coordinator's 10 s.
    pub const AGAIN_MS: u32 = 10_000;
    /// Neither within this, ms: still there.
    pub const WATCH_MS: u32 = 30_000;

    static COUNTS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];

    pub fn count(kind: usize) {
        add(kind, 1);
    }

    pub fn add(kind: usize, n: u64) {
        COUNTS[kind].fetch_add(n, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 10] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// Whether `point` is near the spot `spot`: within [`SPOT_M`] across and
/// [`SPOT_HEIGHT_M`] up or down.
pub fn near(spot: Vec3, point: Vec3) -> bool {
    spot.distance_xz(point) < SPOT_M && (spot.y - point.y).abs() < SPOT_HEIGHT_M
}

/// Whether a way round the spots (`round`, of `round_m`) may be longer than
/// [`ROUND_FACTOR`] × the way through plus [`ROUND_EXTRA_M`]: only then is
/// the way through searched to compare ([`worth_round`]); the way through
/// is no shorter than the straight line from `from` to `to`.
pub fn may_be_long(round_m: f32, from: Vec3, to: Vec3) -> bool {
    round_m > (to - from).length() * ROUND_FACTOR + ROUND_EXTRA_M
}

/// Whether the way round the spots (`round_m`) is worth it against the way
/// through them (`through_m`).
pub fn worth_round(round_m: f32, through_m: f32) -> bool {
    round_m <= through_m * ROUND_FACTOR + ROUND_EXTRA_M
}

/// A team's spots ([`Stuck`]'s, told to it at its commander's ticks): kept
/// for the match.
#[derive(Clone, Debug, Default)]
pub struct TeamSpots {
    spots: Vec<TeamSpot>,
}

#[derive(Clone, Copy, Debug)]
struct TeamSpot {
    at: Vec3,
    last: u32,
    /// Its bots' stucks there, and whether one fell off its route from it.
    caught: u32,
    fell: bool,
}

impl TeamSpot {
    fn avoided(&self) -> bool {
        self.fell || self.caught >= TEAM_AVOID_AFTER
    }
}

impl TeamSpots {
    /// A bot's stucks and falls ([`Stuck::tell`]) at `time`.
    pub fn learn(&mut self, time: u32, told: &[(Vec3, bool)]) {
        for &(at, fell) in told {
            match self.spots.iter_mut().find(|spot| near(spot.at, at)) {
                Some(spot) => {
                    spot.last = time;
                    spot.caught += u32::from(!fell);
                    spot.fell |= fell;
                }
                None => {
                    if self.spots.len() >= TEAM_SPOTS_MAX
                        && let Some(oldest) = self
                            .spots
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, spot)| (spot.avoided(), spot.last))
                            .map(|(i, _)| i)
                    {
                        self.spots.swap_remove(oldest);
                    }
                    self.spots.push(TeamSpot {
                        at,
                        last: time,
                        caught: u32::from(!fell),
                        fell,
                    });
                }
            }
        }
    }

    /// The spots its bots keep clear of.
    pub fn avoided(&self) -> Vec<Vec3> {
        self.spots
            .iter()
            .filter(|spot| spot.avoided())
            .map(|spot| spot.at)
            .collect()
    }
}

/// The last resort: a bot with nothing left to try ([`Stuck::hopeless`])
/// kills itself with the game's own suicide input (bit 24, the hit on one's
/// own head every game applies from the relayed input, PROVEN by 8 deaths of
/// 8 in the jump test's run), so it respawns instead of standing in its
/// pocket until the match ends. The owner's rule (2026-10-24, 26): only after
/// every fix and every try, 60 s, never in a fight, never carrying.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelfKill {
    /// Nothing sent in this life.
    #[default]
    Ready,
    /// The bit was sent at `at` (the `tries`th time, 1 or 2): the world must
    /// show the body dead by `at` + [`UnstickTuning::suicide_wait_ms`].
    Sent { at: u32, tries: u8 },
    /// Sent twice and the body lived: no more in this life.
    Barred,
}

/// What a bot's think knows, read once from the match (`think.rs`
/// `self_kill_facts`): nothing in the transition looks at anything else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub now: u32,
    /// Nothing left to try since, and what ([`Stuck::hopeless`]).
    pub hopeless: Option<Hopeless>,
    /// Since the bot last sensed an enemy or took a hit, ms (`u32::MAX`:
    /// not in this life).
    pub quiet_ms: u32,
    /// Since it last took a hit, ms (`u32::MAX`: not in this life): [`UnstickTuning::suicide_loud`]'s fight test.
    pub hit_quiet_ms: u32,
    /// The life's and the match's age, ms.
    pub life_ms: u32,
    pub match_ms: u32,
    /// Whether it carries a battery or an artefact (it would drop it where
    /// it dies, in the pocket).
    pub carrying: bool,
    /// Its team's tickets in Team Deathmatch (a suicide costs one).
    pub tickets: Option<u32>,
    /// Since its last self-kill (any life), ms.
    pub since_last_ms: Option<u32>,
    /// Self-kills its team made in the last minute.
    pub team_last_minute: u32,
}

/// What the transition asks the bot to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfKillAct {
    /// Send the suicide bit; `again`: the second time in the life (the
    /// first one's death was not shown).
    Send { again: bool },
}

/// [self-kill facts] The first rule of [`Facts::allowed`] that holds a self-kill back, in the order the rules are read (for the
/// log: `think.rs` `self_kill` writes it at each [`Recovery::GiveUp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfKillRefusal {
    /// `suicide_after_ms` is off.
    Off,
    /// [`Stuck::hopeless`] says it still has something to try.
    NotHopeless,
    /// Hopeless, but for less than `suicide_after_ms`.
    HopelessShort,
    /// An enemy sensed or a hit within `suicide_quiet_ms`, and the loud waiver ([A302]) does not hold.
    Fight,
    Carrying,
    LifeYoung,
    MatchYoung,
    Tickets,
    /// Its own last self-kill within `suicide_bot_gap_ms`.
    BotGap,
    /// Its team's self-kills of the last minute at `suicide_team_per_min`.
    TeamCap,
}

impl Facts {
    /// Whether every rule lets it, [`UnstickTuning`]'s numbers. `again`
    /// (a second try in the life) is not counted against the bot's and the
    /// team's caps a second time.
    fn allowed(&self, rule: &UnstickTuning, again: bool) -> bool {
        self.refusal(rule, again).is_none()
    }

    /// The first rule that holds it back ([`SelfKillRefusal`]); none: every rule lets it ([`Self::allowed`]).
    pub fn refusal(&self, rule: &UnstickTuning, again: bool) -> Option<SelfKillRefusal> {
        let Some(after) = rule.suicide_after_ms else {
            return Some(SelfKillRefusal::Off);
        };
        let Some(hopeless_ms) = self.hopeless.map(|h| self.now.saturating_sub(h.since)) else {
            return Some(SelfKillRefusal::NotHopeless);
        };
        // [shut pocket] A bot in a pocket with no way out (proven shut or every exit tried and given up) goes after
        // `shut_pocket_kill_ms`: no fight and no time of the match makes a way out of it (the owner, 2026-11-24). The rest
        // of the rules hold as for any hopeless bot.
        let shut = rule.shut_pocket_kill_ms.filter(|_| {
            self.hopeless
                .is_some_and(|h| matches!(h.why, HopelessWhy::ShutPocket(_) | HopelessWhy::Pocket))
        });
        let after = shut.unwrap_or(after);
        // The quiet rule, or [A302] its waiver for a bot hopeless that much longer that no hit has come to lately.
        let loud = rule
            .suicide_loud
            .is_some_and(|loud| hopeless_ms >= after.saturating_add(loud.after_ms) && self.hit_quiet_ms >= loud.hit_quiet_ms);
        if hopeless_ms < after {
            Some(SelfKillRefusal::HopelessShort)
        } else if shut.is_none() && !(self.quiet_ms >= rule.suicide_quiet_ms || loud) {
            Some(SelfKillRefusal::Fight)
        } else if self.carrying {
            Some(SelfKillRefusal::Carrying)
        } else if self.life_ms < rule.suicide_life_ms {
            Some(SelfKillRefusal::LifeYoung)
        } else if shut.is_none() && self.match_ms < rule.suicide_match_ms {
            Some(SelfKillRefusal::MatchYoung)
        } else if self.tickets.is_some_and(|t| t <= rule.suicide_min_tickets) {
            Some(SelfKillRefusal::Tickets)
        } else if again {
            None
        } else if self.since_last_ms.is_some_and(|s| s < rule.suicide_bot_gap_ms) {
            Some(SelfKillRefusal::BotGap)
        } else if self.team_last_minute >= rule.suicide_team_per_min {
            Some(SelfKillRefusal::TeamCap)
        } else {
            None
        }
    }
}

/// One tick of a bot's self-kill: from the state and the facts to the new
/// state and what to do. Total over both.
pub fn self_kill_step(
    state: SelfKill,
    facts: &Facts,
    rule: &UnstickTuning,
) -> (SelfKill, Option<SelfKillAct>) {
    match state {
        SelfKill::Ready if facts.allowed(rule, false) => (
            SelfKill::Sent { at: facts.now, tries: 1 },
            Some(SelfKillAct::Send { again: false }),
        ),
        SelfKill::Ready | SelfKill::Barred => (state, None),
        SelfKill::Sent { at, .. } if facts.now < at.saturating_add(rule.suicide_wait_ms) => (state, None),
        SelfKill::Sent { tries: 1, .. } if facts.allowed(rule, true) => (
            SelfKill::Sent { at: facts.now, tries: 2 },
            Some(SelfKillAct::Send { again: true }),
        ),
        // The first did not show, and a fight or a carried battery has come
        // since: it may be asked again later.
        SelfKill::Sent { tries: 1, .. } => (SelfKill::Ready, None),
        SelfKill::Sent { .. } => (SelfKill::Barred, None),
    }
}

/// What a note's text says without the evidence tags the notes above end with (they are for the reader of the log,
/// not decisions: the bench's decision digest leaves them out).
pub fn without_evidence(text: &str) -> &str {
    [" [meant ", " [fix gap ", " [beside ", " [route "]
        .iter()
        .filter_map(|tag| text.find(tag))
        .min()
        .map_or(text, |at| &text[..at])
}

/// The note of how far a stuck body's keys meant to move it, when the reckoned watch told (not the held keys alone).
pub fn meant_note(by_keys: bool, meant: Option<f32>) -> String {
    if by_keys {
        return String::new();
    }
    meant.map_or_else(|| " [meant unknown]".to_owned(), |m| format!(" [meant {m:.1} m]"))
}

/// A body this near a stuck one, metres, is beside it: enemy bodies block each other in the game (the J0 matches'
/// enemies head-on on one route line, or at one start); friends pass through each other.
pub const BESIDE_M: f32 = 1.2;

/// The note of the body beside a stuck one, if one is within [`BESIDE_M`].
pub fn beside_note(beside: Option<super::view::Beside>) -> String {
    beside.filter(|b| b.distance_m <= BESIDE_M).map_or_else(String::new, |b| {
        format!(" [beside {} place {}, {:.1} m]", if b.enemy { "enemy" } else { "friend" }, b.place, b.distance_m)
    })
}

/// The note of where a stuck body was steering (A81 item 2: Chemical Plant's back and forth, where the bot
/// let go of its keys by its own decision): the route's leg and its next waypoint, how far the body's heading is
/// from it in degrees (positive to the left), and how many spots the bot keeps clear of. `[route none]` without a
/// route. For the reader of the log; a decision never reads it.
pub fn route_note(route: Option<&Route>, feet: Vec3, yaw: Option<f32>, kept: usize) -> String {
    let Some(route) = route else {
        return " [route none]".to_owned();
    };
    let leg = route.segment();
    let Some(next) = route.points().get(leg + 1).map(|point| point.at) else {
        return format!(" [route leg {leg}/{} at the end, {kept} kept]", route.points().len());
    };
    let off = yaw.map_or_else(
        || "?".to_owned(),
        |yaw| {
            let want = super::kin::yaw_of([next.x - feet.x, next.z - feet.z]);
            format!("{:+.0}", super::kin::wrap(want - yaw).to_degrees())
        },
    );
    format!(
        " [route leg {leg}/{} next {:.1},{:.1},{:.1} {:.1} m, heading off {off} deg, {kept} kept]",
        route.points().len(),
        next.x,
        next.y,
        next.z,
        feet.distance_xz(next)
    )
}

/// The note for a world that came `gap` ms after the one before it (none when the gap is not one).
pub fn gap_note(gap: Option<u32>) -> String {
    gap.filter(|&gap| gap >= FIX_GAP_MS)
        .map_or_else(String::new, |gap| format!(" [fix gap {gap} ms]"))
}

/// The bench's counts of the worlds that came [`FIX_GAP_MS`] or more after the one before: all, the stuck notes
/// after one, the off-reckoning notes after one, the stuck checks a tuned gap ended, and the stuck notes with an enemy, and with a friend, beside.
#[cfg(test)]
pub mod fix_gaps {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 6] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the stuck recovery's floor test (`UnstickTuning::escape_floor`): recoveries it was on for, escapes
/// it refused for no floor under their way, recoveries it left with no walk key, and [ledge-drop escape] escapes it took down
/// off a ledge (`Tactics::drop_free_step`).
#[cfg(test)]
pub mod escape_floors {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [NV1, NV2] The bench's counts of the ladder's new steps: hops made ([`Stuck::hopped`]), hops a world showed got the body off
/// its spot ([`Stuck::seen`]), steps that had no key to press (no escape had a floor under its way and no hop landed:
/// `Bots::fixed`), and runs kept on over a gap of [`AGAIN_MS`] by a body that never left the spot ([`Stuck::walking_in`]).
#[cfg(test)]
pub mod ladder {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub const HOPS: usize = 0;
    pub const FREED: usize = 1;
    pub const NO_KEYS: usize = 2;
    pub const KEPT_STILL: usize = 3;

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the hard falls ([`Stuck::track_fall`]): bodies locked, and worlds the stuck watch kept quiet
/// for them.
#[cfg(test)]
pub mod fall_locks {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn locked() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    pub fn paused() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the windows [`UnstickTuning::unknown_meant_needs_keys`] let go (the activity), and of
/// the stucks at the same spot within [`ENDED_THEN_STUCK_MS`] after one (the harm).
#[cfg(not(test))]
pub mod unknown_meant {
    pub fn count(_kind: usize) {}
}

#[cfg(test)]
pub mod unknown_meant {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the progress watch: bodies it stopped (activity), and those that came to the same leg again within
/// [`AGAIN_MS`] (harm: the watch did not take them off it).
#[cfg(test)]
pub mod progress_watch {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// `0`: stopped one; `1`: stopped one that was at the same leg lately (also counted as stopped).
    pub fn count(again: usize) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        if again == 1 {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the blind stops: ticks a bot stood for want of a world, stops a world ended, and those worlds
/// that showed the body within [`BLIND_NEEDLESS_M`] of its reckoning (the stop was needless).
#[cfg(test)]
pub mod blind {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts of the self-kills ([`SelfKillAct`]): sent, sent again,
/// barred after two.
#[cfg(test)]
pub mod self_kills {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    pub fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// A team's stuck state, by feature ([`super::features`]).
#[derive(Default)]
pub struct TeamStuck {
    /// Goals a bot of the team proved no way to, and until when the team's plays leave them
    /// (`TEAM_NO_WAY_KEEP_MS`).
    pub no_way_to: Vec<(mapdata::Vec3, u32)>,
    /// Where its bots got stuck or fell, for the match ([`TeamSpots`]).
    pub spots: TeamSpots,
    /// When its bots killed themselves in the last minute (`SelfKill`).
    pub self_kills: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::path::Waypoint;

    /// A body that landed from a fall of 6 m or more cannot move for about 8 s (the J0 worlds): with `think.fall_lock`
    /// the walk-keys-held watch keeps quiet that long and says stuck only after it; off, it says so 3 s after the
    /// landing, as it did. A fall of 3 m locks nothing.
    #[test]
    fn a_body_that_landed_hard_is_not_stuck_while_it_cannot_move() {
        let first_stuck = |on: bool, from: f32| {
            let mut stuck = Stuck::default();
            for i in 0..100u32 {
                let time = 1_000 + i * 150;
                let y = match i {
                    0 => from,
                    1 => from - 2.5,
                    2 => from - 5.0,
                    _ => 3.0,
                };
                let feet = Vec3::new(0.0, y.max(3.0), 0.0);
                stuck.track_fall(time, feet, on);
                if stuck.walking(time, feet, Some(0.0), key::FORWARD).is_some() {
                    return Some(time - 1_000);
                }
            }
            None
        };
        let off = first_stuck(false, 9.5).expect("stuck after the landing");
        let on = first_stuck(true, 9.5).expect("stuck once the lock ends");
        assert!(off < 4_500 && on >= off + 5_000, "{off} {on}");
        let short = first_stuck(true, 6.0).expect("a 3 m fall locks nothing");
        assert!(short < 4_500, "{short}");
    }

    /// The lock needs only two worlds, the last before the fall and the first to show it: at the bench's one world a second
    /// and the live one every 2 s, where the old rule (a height still dropping and the body landed, in a window of 2 s)
    /// never fired. Off, nothing; a fall of 5 m, a stream with a gap past [`FIX_GAP_MS`], and a new life lock nothing.
    #[test]
    fn a_hard_fall_between_two_worlds_locks_at_any_cadence() {
        let locked = |every: u32, from: f32, to: f32, on: bool| {
            let mut stuck = Stuck::default();
            stuck.track_fall(10_000, Vec3::new(0.0, from, 0.0), on);
            stuck.track_fall(10_000 + every, Vec3::new(0.0, to, 0.0), on);
            stuck.fall_lock_until > 0
        };
        for every in [150, 1_000, 2_000, 2_900] {
            assert!(locked(every, 9.5, 3.0, true), "{every} ms apart");
            assert!(!locked(every, 9.5, 3.0, false), "{every} ms apart, off");
            assert!(!locked(every, 9.5, 4.5, true), "{every} ms apart: 5 m");
        }
        assert!(!locked(4_000, 9.5, 3.0, true), "4 s apart: not known to be a fall");
        // The lock runs from the world that showed the fall; the watch is quiet through it and speaks after.
        let mut stuck = Stuck::default();
        stuck.track_fall(10_000, Vec3::new(0.0, 9.5, 0.0), true);
        let feet = Vec3::new(0.0, 3.0, 0.0);
        stuck.track_fall(11_000, feet, true);
        assert_eq!(stuck.fall_lock_until, 11_000 + FALL_LOCK_MS);
        for t in (11_000..11_000 + FALL_LOCK_MS).step_by(1_000) {
            stuck.track_fall(t + 1_000, feet, true);
            assert!(stuck.walking(t, feet, Some(0.0), key::FORWARD).is_none(), "{t}");
        }
        // A new life forgets the last one's heights (a spawn lower than the death is no fall).
        let mut stuck = Stuck::default();
        stuck.track_fall(10_000, Vec3::new(0.0, 9.5, 0.0), true);
        stuck.forget_heights();
        stuck.track_fall(11_000, Vec3::new(0.0, 3.0, 0.0), true);
        assert_eq!(stuck.fall_lock_until, 0);
    }

    /// (iii): the landing of a jump the motor gave up is shut to the body's
    /// searches for as long as the motor refuses the jump, and a floor within
    /// the motor's "same jump" of it is shut with it; no other floor, nor
    /// after the lockout.
    /// A body that walks without gaining on its route is stopped after the window and the leg is kept clear of; a gain, the route's
    /// end and a new route start the window again; keys let go pause it ([loops]).
    #[test]
    fn a_body_that_walks_without_gaining_on_its_route_is_stopped() {
        let goal = Vec3::new(40.0, 0.0, 0.0);
        let leg = Vec3::new(11.0, 0.0, 0.0);
        let walk = |stuck: &mut Stuck, time: u32, s: f32, keys: u32, length: f32| stuck.no_progress(time, s, keys, goal, length, 6_000, leg);
        let mut stuck = Stuck::default();
        // Round a post: 10 to 10.6 m along, back and forth, keys held.
        let mut fired = None;
        for k in 0..20u32 {
            let s = 10.0 + 0.6 * (k % 2) as f32;
            if walk(&mut stuck, 1_000 + k * 500, s, key::FORWARD, 40.0) {
                fired = Some(1_000 + k * 500);
                break;
            }
        }
        assert_eq!(fired, Some(7_000), "six seconds after the window began");
        assert!(stuck.near_spot(7_000, leg), "the leg is kept clear of");
        // The window began again: nothing for six seconds more.
        assert!(!walk(&mut stuck, 7_500, 10.0, key::FORWARD, 40.0));
        // A gain of PROGRESS_M starts it again.
        let mut stuck = Stuck::default();
        assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
        assert!(!walk(&mut stuck, 5_000, 11.6, key::FORWARD, 40.0));
        assert!(!walk(&mut stuck, 7_000, 11.7, key::FORWARD, 40.0), "the window is 2 s old");
        assert!(walk(&mut stuck, 11_000, 11.8, key::FORWARD, 40.0));
        // [loops] Keys let go pause it: only the held time counts.
        let mut stuck = Stuck::default();
        assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
        assert!(!walk(&mut stuck, 5_000, 10.0, 0, 40.0), "4 s let go: not counted");
        assert!(!walk(&mut stuck, 7_500, 10.0, key::FORWARD, 40.0), "2.5 s held");
        assert!(walk(&mut stuck, 11_000, 10.0, key::FORWARD, 40.0), "6 s held in all");
        // [loops] A body that lets go every other world at a point it never leaves: caught once its held worlds add up to the
        // window (they restarted it before, so it never was).
        let mut stuck = Stuck::default();
        let mut fired = None;
        for k in 0..60u32 {
            let keys = if k % 2 == 0 { key::FORWARD } else { 0 };
            if walk(&mut stuck, 1_000 + k * 500, 10.2, keys, 40.0) {
                fired = Some(1_000 + k * 500);
                break;
            }
        }
        assert_eq!(fired, Some(13_000), "12 held half-seconds of 24");
        // Standing on purpose (no key at all) is never a stall.
        let mut stuck = Stuck::default();
        for k in 0..60u32 {
            assert!(!walk(&mut stuck, 1_000 + k * 500, 10.0, 0, 40.0));
        }
        // At the route's end holding keys is no stall.
        let mut stuck = Stuck::default();
        assert!(!walk(&mut stuck, 1_000, 39.0, key::FORWARD, 40.0));
        assert!(!walk(&mut stuck, 8_000, 39.0, key::FORWARD, 40.0));
        // Another route (its length) starts it again.
        let mut stuck = Stuck::default();
        assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
        assert!(!walk(&mut stuck, 8_000, 10.0, key::FORWARD, 52.0));
    }

    #[test]
    fn the_evidence_tags_of_a_note_are_cut_off() {
        let plain = "is stuck at [1.0, 0.0, 2.0]: BackOff";
        assert_eq!(without_evidence(plain), plain);
        let tagged = format!("{plain} [meant 3.2 m] [fix gap 7000 ms] [beside enemy place 1, 0.8 m] [route none]");
        assert_eq!(without_evidence(&tagged), plain);
        let off = "was 13.9 m off its reckoning; plans again to [2.2, 16.3, 105.7] [fix gap 4000 ms]";
        assert_eq!(without_evidence(off), "was 13.9 m off its reckoning; plans again to [2.2, 16.3, 105.7]");
    }

    /// [unreached take-off] v65 C batt-m5-s4 place 7: its route's jump from level 5 day 2's take-off (6.625, 6.577, 11.164) to
    /// (6.625, 7.782, 11.914) given up with the feet at (6.6, 6.09, 11.6), on the slope under that narrow top. The take-off's floor
    /// is shut to this body's searches for the jump's time, beside the landing, and only for it: the match is told the jump alone.
    /// A body that gave the jump up standing on the take-off's floor shuts the landing only.
    #[test]
    fn a_take_off_is_reached_from_its_own_floor_not_from_under_its_ledge() {
        use crate::v026g::bots::body::tests::floor;
        // A ground at 0 for x 0-10 and a deck 1.0 m up for x 10-20: the deck is no walk from the ground (a Jump link).
        let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
        tris.extend(floor(10.0, 0.0, 20.0, 10.0, 1.0));
        let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
        let take_off = Vec3::new(14.125, 1.0, 5.125);
        assert!(!take_off_unreached(&grid, take_off, take_off), "on the take-off");
        // Lining up a press's lead back on its floor, level or a step aside: reached.
        for feet in [Vec3::new(13.375, 1.0, 5.125), Vec3::new(12.125, 1.0, 4.375)] {
            assert!(!take_off_unreached(&grid, feet, take_off), "{feet:?}");
        }
        // On the ground under the deck's edge: the take-off is no walk from there.
        assert!(take_off_unreached(&grid, Vec3::new(9.625, 0.0, 5.125), take_off));
    }

    #[test]
    fn a_jump_given_up_from_under_its_take_off_shuts_the_take_off_for_this_body() {
        let (take_off, landing) = (Vec3::new(6.625, 6.577, 11.164), Vec3::new(6.625, 7.782, 11.914));
        let feet = Vec3::new(6.6, 6.09, 11.6);
        // level_05 day_2's take-off 143074: the feet on 143681, north of it, whose walk-in the walk check marked (the port and
        // the exe alike: the client's walk does not reach the take-off from there); 143075's walk-in reaches it, unmarked.
        assert_eq!(Footing::of(143_681, 143_074, false), Footing::Off, "on the slope's floor, its walk-in marked");
        assert_eq!(Footing::of(143_074, 143_074, false), Footing::OnTakeOff, "on the take-off's own floor");
        assert_eq!(Footing::of(143_075, 143_074, true), Footing::WalksOn, "a straight walk the client walks");
        let mut stuck = Stuck::default();
        stuck.failed_jump(54_900, take_off, Some(landing));
        stuck.unreached_take_off(54_900, take_off);
        let shut: Vec<Shut> = stuck.shut_landings_from(55_000, feet, true).collect();
        assert!(shut.iter().any(|s| s.covers(take_off)), "the take-off's floor: {shut:?}");
        assert!(shut.iter().any(|s| s.covers(landing)), "the landing, as before");
        assert!(!shut.iter().any(|s| s.covers(Vec3::new(6.875, 6.235, 11.164))), "the floor below it, east, stays open");
        assert!(stuck.shut_landings_from(54_900 + JUMP_SHUT_MS + 1, feet, true).next().is_none(), "for the jump's time only");
        let told = stuck.tell_failed_links();
        assert_eq!(told.len(), 1, "the match is told the jump alone: {told:?}");
        assert_eq!(told[0].landing, landing);
    }

    /// [unstick.link_made] A jump the motor gave up that a world then showed the body up: its shut lifted, its failure not
    /// told, the link told as made once; another landing's shut stays.
    #[test]
    fn a_jump_a_world_showed_made_is_not_failed() {
        let mut stuck = Stuck::default();
        let (take_off, landing) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.2, 0.0));
        let other = Vec3::new(20.0, 1.0, 0.0);
        stuck.failed_jump(1_000, take_off, Some(landing));
        stuck.failed_jump(1_000, Vec3::new(19.0, 0.0, 0.0), Some(other));
        assert!(stuck.link_made(take_off + Vec3::new(0.2, 0.0, 0.0), landing));
        let told = stuck.tell_failed_links();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0].landing, other);
        assert!(!stuck.shut_landings.iter().any(|s| s.covers(landing)), "its shut lifted");
        assert!(stuck.shut_landings.iter().any(|s| s.covers(other)), "the other's stays");
        assert!(!stuck.link_made(take_off, landing), "nothing more to take back");
        assert_eq!(stuck.tell_made_links().len(), 1, "told once");
        assert!(stuck.tell_made_links().is_empty());
    }

    /// [unstick.dead_links] A failed jump and a failed drop are told to the match once (the drop as its route's own link,
    /// not the drops beside it); the match's dead links shared to a body are shut to its searches for the match, with its
    /// own, make its no-way no proof until the search without them fails too, and are lifted with its drops for the last
    /// resort.
    #[test]
    fn failed_links_go_to_the_match_and_its_dead_links_come_back() {
        use super::super::dead_links::FailedLink;
        let mut stuck = Stuck::default();
        let (take_off, up) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.5));
        stuck.failed_jump(1_000, take_off, Some(up));
        let (top, ground, beside) = (Vec3::new(5.0, 6.0, 5.0), Vec3::new(6.0, 2.0, 5.0), Vec3::new(6.0, 2.0, 6.0));
        stuck.failed_drop(2_000, top, &[ground, beside], 45_000, Some((top, ground)));
        assert_eq!(
            stuck.tell_failed_links(),
            [
                FailedLink { kind: FailedKind::Jump, take_off, landing: up },
                FailedLink { kind: FailedKind::Drop, take_off: top, landing: ground },
            ]
        );
        assert!(stuck.tell_failed_links().is_empty(), "told once");

        let mut mate = Stuck::default();
        let far = Vec3::new(40.0, 1.0, 40.0);
        mate.share_dead(vec![Shut::for_match(ShutKind::Drop, ground), Shut::for_match(ShutKind::Jump, far)]);
        let late = 10_000_000;
        assert_eq!(mate.shut_landings(late).count(), 2, "for the match");
        assert!(!mate.no_way_is_proof(late), "the search without them proves it");
        let landings: Vec<Shut> = mate.shut_landings(late).collect();
        assert_eq!(mate.last_resort(&landings), Some(Vec::new()), "the last resort lifts them");
        // A body's own jump shut stays shut in the last resort, as before.
        mate.failed_jump(late, take_off, Some(up));
        let landings: Vec<Shut> = mate.shut_landings(late).collect();
        assert_eq!(mate.last_resort(&landings).map(|l| l.len()), Some(1));
        // Off (nothing shared): only its own.
        mate.share_dead(Vec::new());
        assert_eq!(mate.shut_landings(late).count(), 1);
        assert!(mate.no_way_is_proof(late), "a jump's shut keeps today's rule");
    }

    #[test]
    fn a_failed_jumps_landing_is_shut_for_the_motors_lockout() {
        let (take_off, landing) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.5));
        let mut stuck = Stuck::default();
        assert_eq!(stuck.shut_landings(1_000).count(), 0);
        stuck.failed_jump(1_000, take_off, Some(landing));
        let shut: Vec<Shut> = stuck.shut_landings(1_000 + JUMP_SHUT_MS - 1).collect();
        assert_eq!(shut, [Shut { kind: ShutKind::Jump, landing, lasts: Lasts::Until(1_000 + JUMP_SHUT_MS) }]);
        let on = shut[0];
        assert!(on.covers(landing));
        assert!(on.covers(landing + Vec3::new(0.25, 0.1, 0.0)));
        assert!(!on.covers(landing + Vec3::new(0.5, 0.0, 0.0)), "another cell");
        assert!(!on.covers(landing + Vec3::new(0.0, 1.0, 0.0)), "another floor");
        assert_eq!(stuck.shut_landings(1_000 + JUMP_SHUT_MS).count(), 0, "the lockout ends");
        // The motor's lockout is the same number of seconds.
        assert_eq!(JUMP_SHUT_MS as f32 / 1000.0, super::super::motor::TRY_KEPT_S);
        // The spot is avoided as before; a jump with no landing on the route
        // shuts nothing.
        let mut other = Stuck::default();
        other.failed_jump(1_000, take_off, None);
        assert_eq!(other.shut_landings(1_000).count(), 0);
        assert_eq!(other.tell(), [(take_off, true)]);
    }

    /// `unstick.drop_shut_from_top` (A251): a drop's landing is kept off a search from the top it was shut at, and not from
    /// its own height or under it (the body got down anyway and walks there); a jump's landing stays shut wherever the body is.
    #[test]
    fn a_shut_drops_landing_is_kept_off_only_from_above_it_with_drop_shut_from_top() {
        let top = Vec3::new(12.5, 12.6, -29.0);
        let landing = Vec3::new(12.5, 11.59, -30.5);
        let mut stuck = Stuck::default();
        stuck.failed_drop(1_000, top, &[landing], 45_000, None);
        stuck.failed_jump(1_000, top, Some(Vec3::new(14.0, 11.59, -30.5)));
        let shut = |feet: Vec3, from_top: bool| stuck.shut_landings_from(2_000, feet, from_top).count();
        assert_eq!(shut(top, true), 2, "at the top: both");
        let down = Vec3::new(12.5, 11.6, -29.0);
        assert_eq!(shut(down, false), 2, "off: both, wherever the body is");
        assert_eq!(shut(down, true), 1, "at the landing's height: the jump's only");
        assert_eq!(shut(Vec3::new(12.5, 11.0, -29.0), true), 1, "under it too");
    }

    /// [held fail-fast] The rev-75 generator spot (the f3 table's walk links 185159 -> 183624 / 185156 / 186672, the grid's own
    /// walker failing each): the first two held walks there fail fast, each shutting the steps one way for `WALK_SHUT_MS` (the way
    /// back open, no spot kept clear) and [held link] telling the match nothing; the third within `AGAIN_MS` is left to the world's
    /// watch; after `AGAIN_MS` the count starts again.
    #[test]
    fn a_held_walk_shuts_its_steps_one_way_twice_then_the_ladder_takes_it() {
        let feet = Vec3::new(-65.93, 19.73, -0.35);
        let steps = [(185_159, 183_624), (185_159, 185_156), (185_159, 186_672)];
        let mut stuck = Stuck::default();
        assert!(stuck.shut_walks(608_000).is_none(), "none shut: the search as it was");
        assert_eq!(stuck.held_walk(608_000, feet, &steps), Some(1));
        let shut = stuck.shut_walks(608_100).expect("shut");
        assert!(steps.iter().all(|&(a, b)| shut.shut_walk_is(a, b) && !shut.shut_walk_is(b, a)), "one way: {shut:?}");
        assert_eq!(stuck.avoided(608_100).count(), 0, "no spot kept clear");
        assert!(stuck.tell_failed_links().is_empty(), "a fast fail tells the match nothing");
        assert!(stuck.shut_walks(608_000 + WALK_SHUT_MS).is_none(), "for the shut's time");
        assert_eq!(stuck.held_walk(612_000, feet + Vec3::new(0.1, 0.0, 0.1), &steps), Some(2));
        assert_eq!(stuck.held_walk(615_000, feet, &steps), None, "past the fast tries: the ladder's");
        assert_eq!(stuck.held_walk(615_000 + AGAIN_MS + 1, feet, &steps), Some(1), "a new run of tries");
        assert!(stuck.tell_failed_links().is_empty(), "a fast fail tells the match nothing");
        // The match's dead walks are shut with its own; a step it shares is told once.
        stuck.share_dead_walks(vec![(161_582, 160_036)], 0);
        let shut = stuck.shut_walks(615_000 + AGAIN_MS + 2).expect("shut");
        assert!(shut.shut_walk_is(161_582, 160_036) && shut.shut_walk_is(185_159, 183_624));
    }

    /// [dead drops kept] The rev-75 owner test's Vector Laboratory drop (31.4, 22.0, -14.1) -> (32.0, 21.0, -14.5), shut for the
    /// match: a body planning from the floor under it (feet 20.8, off the landing) keeps off it, where its own drop shut of the
    /// same landing is lifted (A251); on the landing's own floor the match's is lifted too. The kept one is told for the line.
    #[test]
    fn a_match_dead_drop_stays_shut_from_below() {
        let landing = Vec3::new(32.0, 21.0, -14.5);
        let mut stuck = Stuck::default();
        stuck.share_dead(vec![Shut::for_match(ShutKind::Drop, landing)]);
        let under = Vec3::new(31.0, 20.8, -15.5);
        let shut: Vec<Shut> = stuck.shut_landings_from(130_250, under, true).collect();
        assert_eq!(shut, vec![Shut::for_match(ShutKind::Drop, landing)], "kept from below");
        assert_eq!(stuck.dead_drops_kept_from(130_250, under, true).count(), 1, "told");
        assert_eq!(stuck.dead_drops_kept_from(130_250, under, false).count(), 0, "with the switch off nothing was lifted");
        let on_it = landing + Vec3::new(0.1, 0.0, 0.1);
        assert_eq!(stuck.shut_landings_from(130_250, on_it, true).count(), 0, "on its landing: lifted");
        assert_eq!(stuck.dead_drops_kept_from(130_250, on_it, true).count(), 0);
        let top = Vec3::new(31.4, 22.0, -14.1);
        assert_eq!(stuck.shut_landings_from(130_250, top, true).count(), 1, "from the top, as before");
        assert_eq!(stuck.dead_drops_kept_from(130_250, top, true).count(), 0, "not a lift's");
        // The body's own shut of the same landing is lifted from below; the match's stays.
        stuck.failed_drop(120_000, top, &[landing], 45_000, None);
        let shut: Vec<Shut> = stuck.shut_landings_from(130_250, under, true).collect();
        assert_eq!(shut, vec![Shut::for_match(ShutKind::Drop, landing)]);
    }

    /// A drop the body was held at the top of: its landings shut for the tuned time, beside a jump's of the same place
    /// (a kind of its own: one does not lengthen the other), the top a fall's spot for the team; the watch counts what
    /// followed.
    #[test]
    fn a_held_drops_landings_are_shut_for_their_time_and_the_top_is_a_fall() {
        let top = Vec3::new(108.6, 11.5, 73.8);
        let landings = [Vec3::new(108.4, 6.6, 73.4), Vec3::new(108.4, 6.6, 73.9)];
        let mut stuck = Stuck::default();
        stuck.failed_jump(1_000, top, Some(landings[0]));
        stuck.failed_drop(2_000, top, &landings, 45_000, None);
        let shut: Vec<Shut> = stuck.shut_landings(2_000).collect();
        assert_eq!(shut.len(), 3, "the jump's landing and the two drops'");
        assert_eq!(shut.iter().filter(|s| s.kind == ShutKind::Drop).count(), 2);
        assert_eq!(stuck.shut_landings(1_000 + JUMP_SHUT_MS).count(), 2, "the jump's ends first");
        assert_eq!(stuck.shut_landings(47_000).count(), 0, "the drops' after their time");
        // Shut again: the time is lengthened, not a second entry.
        stuck.failed_drop(30_000, top, &landings[..1], 45_000, None);
        assert_eq!(stuck.shut_landings(74_999).count(), 1);
        assert!(stuck.tell().iter().all(|&(at, fell)| at == top && fell));
        // The watch: stuck again at the spot within 10 s.
        let before = drop_shuts::counts();
        stuck.watch_drop(31_000, top, true);
        assert_eq!(drop_shuts::counts()[drop_shuts::AGAIN] - before[drop_shuts::AGAIN], 1);
        // Down off the top: left.
        stuck.failed_drop(40_000, top, &landings, 45_000, None);
        stuck.watch_drop(41_000, top + Vec3::new(0.0, -5.0, 0.0), false);
        assert!(drop_shuts::counts()[drop_shuts::LEFT] > before[drop_shuts::LEFT]);
    }

    /// A body that holds a drop it shut proves no goal has no way (its search failed for its own landings); one with only a
    /// jump's shut, or none, does, as before.
    #[test]
    fn a_held_drops_shut_makes_no_no_way_proof() {
        let top = Vec3::new(108.6, 11.5, 73.8);
        let mut stuck = Stuck::default();
        assert!(stuck.no_way_is_proof(1_000));
        stuck.failed_jump(1_000, top, Some(Vec3::new(108.6, 12.7, 73.0)));
        assert!(stuck.no_way_is_proof(1_000), "a jump's shut keeps today's rule");
        stuck.failed_drop(2_000, top, &[Vec3::new(108.4, 6.6, 73.6)], 45_000, None);
        assert!(!stuck.no_way_is_proof(2_000));
        assert!(!stuck.no_way_is_proof(46_999));
        assert!(stuck.no_way_is_proof(47_000), "the drop's shut has ended");
    }

    /// With `unstick.drop_shut_last_resort` a search that found no way while the body holds drops it shut is made again with
    /// its jumps' shut landings only; with no drop's shut there is no second search (it would be the same one).
    #[test]
    fn the_last_resort_search_keeps_the_jumps_shut_and_opens_the_drops() {
        let top = Vec3::new(65.4, 6.5, 62.9);
        let jump = Vec3::new(65.0, 7.6, 61.0);
        let mut stuck = Stuck::default();
        stuck.failed_jump(1_000, top, Some(jump));
        let landings: Vec<Shut> = stuck.shut_landings(1_000).collect();
        assert_eq!(stuck.last_resort(&landings), None, "a jump's shut only: no second search");
        stuck.failed_drop(2_000, top, &[Vec3::new(66.0, 3.9, 61.8), Vec3::new(66.5, 3.9, 61.8)], 45_000, None);
        let landings: Vec<Shut> = stuck.shut_landings(2_000).collect();
        assert_eq!(landings.len(), 3);
        let open = stuck.last_resort(&landings).expect("drops shut: a second search");
        assert_eq!(open.len(), 1);
        assert!(open.iter().all(|shut| shut.kind == ShutKind::Jump && shut.landing == jump));
        assert_eq!(stuck.last_resort(&[]), None);
    }

    /// [jump loop] The combined checks' level_06 TDM pit (seed 3, bot 14): the jump (47.3, 29.9, 106.6) -> (48.1, 30.9, 105.4)
    /// given up by this body is the match's dead link. After its own shut ends, the last resort keeps that dead link shut for
    /// it (its motor fails a route over it at once), lifts it for a mate whose motor never gave it up, and lifts it for this
    /// body again once a world shows it up the jump (its motor's tries begun again).
    #[test]
    fn the_last_resort_keeps_a_dead_link_over_a_jump_this_body_gave_up() {
        let (take_off, landing) = (Vec3::new(47.3, 29.9, 106.6), Vec3::new(48.1, 30.9, 105.4));
        let dead = vec![Shut::for_match(ShutKind::Jump, Vec3::new(48.15, 30.95, 105.45))];
        let mut stuck = Stuck::default();
        stuck.failed_jump(46_700, take_off, Some(landing));
        stuck.share_dead(dead.clone());
        let later = 46_700 + JUMP_SHUT_MS + 1;
        let landings: Vec<Shut> = stuck.shut_landings(later).collect();
        assert_eq!(landings, dead, "its own shut has ended: the dead link alone");
        let before = super::super::dead_links::tally::counts()[super::super::dead_links::tally::KEPT_SPENT];
        assert_eq!(stuck.last_resort(&landings), None, "kept shut: no second search");
        assert!(super::super::dead_links::tally::counts()[super::super::dead_links::tally::KEPT_SPENT] > before, "counted");
        let mut mate = Stuck::default();
        mate.share_dead(dead.clone());
        assert_eq!(mate.last_resort(&landings), Some(Vec::new()), "a mate's last resort lifts it");
        stuck.link_made(take_off, landing);
        assert_eq!(stuck.last_resort(&landings), Some(Vec::new()), "up it: its tries begin again");
    }

    /// [jump loop v2] A body whose only shut is a dead link over a jump its motor gave up: its no-way is proof (the last resort
    /// would keep that link shut: the same search), so the play gives the goal up; a mate holding the same dead link has no proof
    /// (its last resort lifts it), nor the body once a world shows it up the jump; and a zone's way out made apart from the body
    /// (`spent_covers` over `spent_landings`) keeps that landing shut for it alone.
    #[test]
    fn a_dead_link_over_a_jump_this_body_gave_up_is_a_no_way_proof() {
        let (take_off, landing) = (Vec3::new(6.8, 13.8, -1.3), Vec3::new(5.3, 13.9, 0.2));
        let dead = vec![Shut::for_match(ShutKind::Jump, landing)];
        let mut stuck = Stuck::default();
        stuck.failed_jump(131_950, take_off, Some(landing));
        stuck.share_dead(dead.clone());
        let later = 131_950 + JUMP_SHUT_MS + 1;
        assert!(stuck.no_way_is_proof(later), "its own spent link: proof");
        assert!(spent_covers(&stuck.spent_landings(), &dead[0]), "a way out keeps it shut");
        let mut mate = Stuck::default();
        mate.share_dead(dead.clone());
        assert!(!mate.no_way_is_proof(later), "a mate's dead link: its last resort proves it");
        assert!(!spent_covers(&mate.spent_landings(), &dead[0]), "a mate's way out lifts it");
        stuck.link_made(take_off, landing);
        assert!(!stuck.no_way_is_proof(later), "up it: no longer spent");
    }

    /// F4: a forward jump up the ledge a stuck body is held by, else the
    /// escape keys; [fix-move, owner-16 row 30] no jump without a ledge ahead, at any stop.
    #[test]
    fn a_stop_at_a_ledge_jumps_forward_and_any_other_backs_off() {
        let escape = key::BACK | key::LEFT;
        let forward_jump = key::FORWARD | key::JUMP;
        for recovery in [Recovery::BackOff, Recovery::Sidestep] {
            assert_eq!(unstick_keys(recovery, true, escape, false), forward_jump);
        }
        assert_eq!(unstick_keys(Recovery::GiveUp, true, escape, false), escape);
        for recovery in [Recovery::BackOff, Recovery::Sidestep, Recovery::GiveUp] {
            assert_eq!(unstick_keys(recovery, false, escape, false), escape, "{recovery:?}: no jump with nothing to jump up");
        }
    }

    /// [NV1] The hop's step jumps the hop's way before its escape keys; any other step keeps its escape keys while it has any,
    /// and hops only where it has none (before, it pressed nothing: the live wedges held FORWARD alone through the ladder). With
    /// no hop that lands, the keys are the escape's, none included.
    #[test]
    fn the_hops_step_jumps_and_a_step_with_no_escape_hops_rather_than_press_nothing() {
        let escape = key::BACK | key::LEFT;
        assert_eq!(unstick_keys(Recovery::Hop, false, escape, true), key::FORWARD | key::JUMP);
        assert_eq!(unstick_keys(Recovery::Hop, false, escape, false), escape);
        for recovery in [Recovery::BackOff, Recovery::Sidestep, Recovery::GiveUp] {
            assert_eq!(unstick_keys(recovery, false, escape, true), escape, "{recovery:?}: its escape keys first");
            assert_eq!(unstick_keys(recovery, false, 0, true), key::FORWARD | key::JUMP, "{recovery:?}");
            assert_eq!(unstick_keys(recovery, false, 0, false), 0, "{recovery:?}: nothing lands, nothing to press");
        }
        // The ledge's jump stays the back-off's and the side step's.
        assert_eq!(unstick_keys(Recovery::BackOff, true, 0, true), key::FORWARD | key::JUMP);
    }

    /// [NV1] A hop's turn budget: the bot's own turn and half again and two ticks, at most the cap.
    #[test]
    fn a_hops_turn_budget_is_its_turn_and_half_again_within_the_cap() {
        assert_eq!(hop_turn_budget(0), 2);
        assert_eq!(hop_turn_budget(12), 20);
        assert_eq!(hop_turn_budget(30), HOP_TURN_CAP_TICKS);
    }

    /// [NV1] The hop goes straight forward: no back key and no side key; it is tried straight on first, then turned 45, 90 and
    /// 135 deg to each side, then about.
    #[test]
    fn the_hop_goes_straight_forward() {
        assert_eq!(HOP_KEYS, key::FORWARD);
        assert_eq!(HOP_KEYS & (key::BACK | key::LEFT | key::RIGHT), 0);
        let turns = hop_yaws(0.3).map(|y| super::super::kin::wrap(y - 0.3).to_degrees().round() as i32);
        assert_eq!(turns, [0, 45, -45, 90, -90, 135, -135, 180]);
    }

    /// [NV1] batt-m1-s1's spot shape: a body on a strip's end facing 135 deg off the only way that lands (along the strip,
    /// its back-left) turns to that way; on a pillar's top no way lands and there is no hop.
    #[test]
    fn a_hop_turns_to_the_one_way_that_lands_and_none_on_a_pillar() {
        use crate::v026g::bots::body::tests::floor;
        use crate::v026g::bots::tactics::tests::field_with_solids;
        let strip = floor(29.7, 26.0, 30.3, 31.2, 3.0);
        let world = field_with_solids(&strip, |_| {});
        let feet = Vec3::new(30.0, 3.0, 30.9);
        let yaw = std::f32::consts::FRAC_PI_4; // forward (-x, +z): off the strip's end and side
        let along = hop_way(&world.grid, feet, yaw, |_| true).expect("the way along the strip");
        assert!((super::super::kin::wrap(along - std::f32::consts::PI)).abs() < 1e-4, "along the strip (-z): {along}");
        assert!((super::super::kin::wrap(along - yaw).to_degrees().abs() - 135.0).abs() < 1e-3, "its back-left");
        assert_eq!(hop_way(&world.grid, feet, yaw, |_| false), None, "a zone on every way");
        let pillar = floor(30.0, 30.0, 30.6, 30.6, 3.0);
        let world = field_with_solids(&pillar, |_| {});
        assert_eq!(hop_way(&world.grid, Vec3::new(30.3, 3.0, 30.3), yaw, |_| true), None, "a pillar's top");
    }

    /// [NV1] The third catch at a spot is the hop's step and the road to hopeless is as long as before (five catches: BackOff,
    /// Sidestep, Hop, GiveUp, GiveUp; before, BackOff, Sidestep and three GiveUps). A body the back-off freed is not caught
    /// there again, and never reaches the hop.
    #[test]
    fn the_third_catch_hops_and_hopeless_comes_at_the_fifth_as_before() {
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let rule = UnstickTuning::default();
        let mut stuck = Stuck::default();
        let mut steps = Vec::new();
        for k in 0..HOPELESS_TIMES {
            let at = 10_000 + k * 3_000;
            assert_eq!(walk_in(&mut stuck, at, spot, &rule), None);
            steps.push(walk_in(&mut stuck, at + 1_600, spot, &rule).expect("caught"));
            let hopeless = stuck.hopeless(at + 1_600, 0);
            assert_eq!(hopeless.is_some(), k + 1 == HOPELESS_TIMES, "catch {}", k + 1);
        }
        use Recovery::{BackOff, GiveUp, Hop, Sidestep};
        assert_eq!(steps, [BackOff, Sidestep, Hop, GiveUp, GiveUp]);
        // Freed by the back-off: the next world shows it off the spot, and a catch there 25 s on begins a new run.
        let mut stuck = Stuck::default();
        assert_eq!(walk_in(&mut stuck, 10_000, spot, &rule), None);
        assert_eq!(walk_in(&mut stuck, 11_600, spot, &rule), Some(BackOff));
        assert_eq!(stuck.seen(12_600, Vec3::new(14.0, 0.0, 10.0)), None, "no hop made");
        stuck.reset();
        assert_eq!(walk_in(&mut stuck, 35_000, spot, &rule), None);
        assert_eq!(walk_in(&mut stuck, 36_600, spot, &rule), Some(BackOff));
    }

    /// [NV2] Cologne 523b7c79 bot 12: a body that stands within the spot through the gaps between its catches keeps its run
    /// whatever the gaps (there 21.05 s lapsed it, and hopeless came 46 s later), and stays hopeless while it stands there; a
    /// body that left the spot and came back after the gap begins a new run, as before. The note of the catch that makes it
    /// hopeless says so.
    #[test]
    fn a_body_that_never_left_its_spot_keeps_its_run_over_long_gaps() {
        let rule = UnstickTuning::default();
        let spot = Vec3::new(40.0, 33.67, 27.5);
        let catch = |stuck: &mut Stuck, at: u32| {
            assert_eq!(walk_in(stuck, at, spot, &rule), None);
            let caught = walk_in(stuck, at + 1_600, spot, &rule);
            assert!(caught.is_some(), "caught at {at}");
            stuck.reset();
            caught
        };
        let mut still = Stuck::default();
        let mut left = Stuck::default();
        let mut time = 100_000;
        for k in 0..HOPELESS_TIMES {
            for stuck in [&mut still, &mut left] {
                catch(stuck, time);
            }
            // Worlds between the catches: one body stands within 0.6 m, the other walks 5 m off and back.
            for w in 1..=20 {
                still.seen(time + 1_600 + w * 1_000, spot + Vec3::new(0.3, 0.0, 0.3));
                left.seen(time + 1_600 + w * 1_000, if w == 5 { spot + Vec3::new(5.0, 0.0, 0.0) } else { spot });
            }
            let caught = time + 1_600;
            let note = still.hopeless_note(caught, spot);
            if k + 1 < HOPELESS_TIMES {
                assert_eq!(still.hopeless(caught, 0), None, "catch {}", k + 1);
                assert_eq!(note, "");
            } else {
                assert_eq!(still.hopeless(caught, 0), Some(Hopeless { since: 101_600, why: HopelessWhy::Ladder(spot) }));
                assert_eq!(note, "; hopeless (Ladder): 5 catches over 84.0 s at one spot, kept over a gap of 21.0 s by a body that never left it");
            }
            assert_eq!(left.spot_at(spot).map(|s| s.times), Some(1), "a new run at each catch 21 s apart");
            assert_eq!(left.hopeless(caught, 0), None);
            time += 21_000;
        }
        // Still there 60 s on: still hopeless; off the spot, the run ends AGAIN_MS after its last catch, as before.
        let last = time - 21_000 + 1_600;
        assert!(still.hopeless(last + 60_000, 0).is_some());
        still.seen(last + 60_000, spot + Vec3::new(0.0, 0.0, 3.0));
        assert_eq!(still.hopeless(last + 60_000, 0), None);
    }

    /// [NV1] A hop at a spot that a later world shows the body off is told once, how long after it; a hop that left the body at the
    /// spot is told by no world.
    #[test]
    fn a_hop_that_got_the_body_off_its_spot_is_told_once() {
        let rule = UnstickTuning::default();
        let spot = Vec3::new(6.23, 5.44, 11.79);
        let mut stuck = Stuck::default();
        assert_eq!(walk_in(&mut stuck, 10_000, spot, &rule), None);
        assert!(walk_in(&mut stuck, 11_600, spot, &rule).is_some());
        stuck.hopped(11_600, spot);
        assert_eq!(stuck.seen(12_800, spot + Vec3::new(0.2, 0.0, 0.0)), None, "still at the spot");
        let freed = stuck.seen(14_000, spot + Vec3::new(-2.5, 0.0, 0.0)).expect("off the spot");
        assert_eq!(freed.after_ms, 2_400);
        assert!((freed.moved_m - 2.5).abs() < 1e-3);
        assert_eq!(stuck.seen(15_000, spot + Vec3::new(-4.0, 0.0, 0.0)), None, "told once");
        // A hop the body stayed at the spot after, caught there again, then off it: the catch's escape freed it, not the hop.
        let mut again = Stuck::default();
        assert_eq!(walk_in(&mut again, 10_000, spot, &rule), None);
        assert!(walk_in(&mut again, 11_600, spot, &rule).is_some());
        again.hopped(11_600, spot);
        again.reset();
        assert_eq!(walk_in(&mut again, 13_000, spot, &rule), None);
        assert!(walk_in(&mut again, 14_600, spot, &rule).is_some());
        assert_eq!(again.seen(16_000, spot + Vec3::new(-2.5, 0.0, 0.0)), None, "a catch after the hop");
    }

    /// [NV1] A hop lands on floor the grid knows: along a top and up onto a ledge a standing jump gets up; not off the top's
    /// edge (a 3 m drop, with a deck over it or not) nor off a 0.5 m rail's side; a ledge over the jump's top past its first half
    /// metre is a face that ends the hop's way there.
    #[test]
    fn a_hop_lands_on_floor_and_never_off_an_edge() {
        use crate::v026g::bots::body::tests::floor;
        use crate::v026g::bots::tactics::tests::field_with_solids;
        let (east, west, north) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
        let top = floor(30.0, 0.0, 40.0, 40.0, 3.0);
        let world = field_with_solids(&top, |_| {});
        let feet = Vec3::new(31.0, 3.0, 10.0);
        assert!(hop_lands(&world.grid, feet, east), "along the top");
        assert!(hop_lands(&world.grid, feet, north), "across it");
        assert!(!hop_lands(&world.grid, feet, west), "over its edge");
        // Off the same edge with a deck 3 m over the feet past it and the ground 3 m under them: an edge, not a face.
        let mut solids = top.to_vec();
        solids.extend(floor(20.0, 0.0, 30.0, 40.0, 0.0));
        solids.extend(floor(26.0, 0.0, 29.8, 40.0, 6.0));
        let world = field_with_solids(&solids, |_| {});
        assert!(!hop_lands(&world.grid, feet, west), "off the edge under a deck");
        // A ledge 0.8 m up right beside the feet over a 3 m gap (batt-m6-s3): not got up from rest.
        let mut solids = floor(30.0, 0.0, 31.2, 40.0, 3.0).to_vec();
        solids.extend(floor(31.35, 0.0, 40.0, 40.0, 3.8));
        solids.extend(floor(20.0, 0.0, 40.0, 40.0, 0.0));
        let world = field_with_solids(&solids, |_| {});
        assert!(!hop_lands(&world.grid, feet, east), "a ledge up over a gap beside the feet");
        // A ledge 1.1 m ahead, 0.9 m up: the hop lands on it; 1.14 m up (the Fort take-off): its face ends the way short of it.
        for rise in [0.9, 1.14] {
            let mut solids = top.to_vec();
            solids.extend(floor(32.1, 0.0, 40.0, 40.0, 3.0 + rise));
            let world = field_with_solids(&solids, |_| {});
            assert!(hop_lands(&world.grid, feet, east), "a ledge of {rise} m");
            assert!(!hop_lands(&world.grid, feet, west), "the top's edge behind it");
        }
        // A 0.5 m rail 3 m up: along it, not off its side.
        let rail = floor(50.0, 9.75, 60.0, 10.25, 3.0);
        let world = field_with_solids(&rail, |_| {});
        let feet = Vec3::new(52.0, 3.0, 10.0);
        assert!(hop_lands(&world.grid, feet, east), "along the rail");
        assert!(!hop_lands(&world.grid, feet, north), "off its side");
        assert!(!hop_lands(&world.grid, feet, Vec3::new(-std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2)), "back-diagonal off it");
    }

    /// [`Stuck::walking_in`] under `rule`, the way [`walk`] asks [`Stuck::walking`].
    fn walk_in(stuck: &mut Stuck, time: u32, feet: Vec3, rule: &UnstickTuning) -> Option<Recovery> {
        stuck.walking_in(time, feet, None, None, key::FORWARD, rule).map(|(recovery, _)| recovery)
    }

    /// [`Stuck::walking`]: with `meant == None`, passes a walk key so `unknown_meant_needs_keys` fires.
    fn walk(stuck: &mut Stuck, time: u32, feet: Vec3, meant: Option<f32>) -> Option<Recovery> {
        let keys = if meant.is_none() { key::FORWARD } else { 0 };
        stuck
            .walking(time, feet, meant, keys)
            .map(|(recovery, _)| recovery)
    }

    /// A body whose walk keys the worlds show held, and that stays put,
    /// is stuck after [`HELD_AFTER_MS`] though its reckoning meant no
    /// walk (it walked into the same wall on the grid); not if a world
    /// shows it moved, or one shows no walk key.
    #[test]
    fn walk_keys_held_and_no_move_is_stuck_without_the_reckoning() {
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let walking =
            |stuck: &mut Stuck, time, feet, keys| stuck.walking(time, feet, Some(0.0), keys);
        let mut stuck = Stuck::default();
        assert_eq!(walking(&mut stuck, 0, spot, key::FORWARD), None);
        assert_eq!(walking(&mut stuck, 1_000, spot, key::FORWARD), None);
        assert_eq!(walking(&mut stuck, 2_000, spot, key::FORWARD), None);
        assert_eq!(
            walking(
                &mut stuck,
                3_000,
                spot + Vec3::new(0.3, 0.0, 0.0),
                key::FORWARD | key::SPRINT
            ),
            Some((Recovery::BackOff, true))
        );
        // A world with no walk key starts it again.
        let mut stuck = Stuck::default();
        walking(&mut stuck, 0, spot, key::FORWARD);
        walking(&mut stuck, 1_000, spot, key::FIRE);
        assert_eq!(walking(&mut stuck, 3_000, spot, key::LEFT), None);
        assert_eq!(walking(&mut stuck, 4_000, spot, key::LEFT), None);
        assert!(walking(&mut stuck, 6_000, spot, key::LEFT).is_some());
        // A side step out and back between the worlds' ends is a move.
        let mut stuck = Stuck::default();
        walking(&mut stuck, 0, spot, key::LEFT);
        walking(
            &mut stuck,
            1_500,
            spot + Vec3::new(1.0, 0.0, 0.0),
            key::RIGHT,
        );
        assert_eq!(walking(&mut stuck, 3_000, spot, key::LEFT), None);
        // So is a fall.
        let mut stuck = Stuck::default();
        walking(&mut stuck, 0, spot + Vec3::new(0.0, 3.0, 0.0), key::FORWARD);
        assert_eq!(walking(&mut stuck, 3_000, spot, key::FORWARD), None);
        // 0x6da44bbb bot 4, 285.8-288.8 s: in a 1 m trench, forward held
        // (sprint in some worlds) and a jump up its side every second that
        // never got it up, the feet 0.08 m off at most; it stood 88 s with
        // no stuck note (`player_bots_stuck.md` §8.8).
        let mut stuck = Stuck::default();
        let worlds = [
            (285_800, Vec3::new(-48.95, 21.44, -82.03), key::FORWARD),
            (
                286_800,
                Vec3::new(-48.97, 21.44, -82.02),
                key::FORWARD | key::SPRINT,
            ),
            (287_800, Vec3::new(-48.97, 21.51, -82.02), key::FORWARD),
            (
                288_800,
                Vec3::new(-48.97, 21.44, -82.03),
                key::FORWARD | key::SPRINT,
            ),
        ];
        let told: Vec<_> = worlds
            .iter()
            .map(|&(time, feet, keys)| walking(&mut stuck, time, feet, keys))
            .collect();
        assert_eq!(told[..3], [None, None, None]);
        assert_eq!(told[3], Some((Recovery::BackOff, true)));
    }

    /// A resting body whose reckoning is unknown at some world of the window
    /// (a burst of worlds newer than every tick it decided) is flagged stuck by
    /// the old rule (School 12a83438 2:38.2); with `unknown_meant_needs_keys` it
    /// is not, while one that shows a walk key held still is, and a window
    /// whose ways are known is judged as ever.
    #[test]
    fn an_unknown_way_at_rest_is_not_stuck_when_the_rule_asks_for_the_keys() {
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let rule = UnstickTuning::default();
        let run = |keys: u32, meant: Option<f32>| {
            let mut stuck = Stuck::default();
            // The first world starts the watch; the second has no reckoning.
            let first = stuck.walking_in(0, spot, Some(0.0), None, keys, &rule);
            let second = stuck.walking_in(1_000, spot, meant, None, keys, &rule);
            let third = stuck.walking_in(1_600, spot, Some(0.0), None, keys, &rule);
            assert_eq!((first, second), (None, None));
            third.map(|(recovery, _)| recovery)
        };
        // No key held in the world, no walk.
        assert_eq!(run(0, None), None);
        // A key held in the worlds is a walk.
        assert_eq!(run(key::FORWARD, None), Some(Recovery::BackOff));
        // Known ways are judged as ever.
        assert_eq!(run(0, Some(0.0)), None);
        assert_eq!(run(key::FORWARD, Some(2.0)), Some(Recovery::BackOff));
    }

    /// The window that was let go is counted, and a stuck at the same spot
    /// soon after it is the harm.
    #[test]
    fn a_window_let_go_is_counted_and_a_stuck_after_it_at_the_spot_is_harm() {
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let rule = UnstickTuning::default();
        let before = unknown_meant::counts();
        let mut stuck = Stuck::default();
        stuck.walking_in(0, spot, Some(0.0), None, 0, &rule);
        stuck.walking_in(1_000, spot, None, None, 0, &rule);
        assert_eq!(stuck.walking_in(1_600, spot, Some(0.0), None, 0, &rule), None);
        assert!(stuck.ended_at.is_some());
        // Walk keys held at the spot for 3 s: stuck by the keys.
        for time in [2_000, 3_000, 4_000] {
            assert_eq!(stuck.walking_in(time, spot, Some(0.0), None, key::FORWARD, &rule), None);
        }
        assert!(stuck.walking_in(5_000, spot, Some(0.0), None, key::FORWARD, &rule).is_some());
        let after = unknown_meant::counts();
        // Other tests run at once and count too: at least ours.
        assert!(after[0] > before[0] && after[1] > before[1], "{before:?} {after:?}");
    }

    #[test]
    fn a_body_that_does_not_move_is_stuck_and_each_time_more_is_done() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 10.0);
        // Walking along: not stuck.
        assert_eq!(
            walk(&mut stuck, 1_000, Vec3::new(0.0, 0.0, 0.0), None),
            None
        );
        assert_eq!(
            walk(&mut stuck, 2_000, Vec3::new(3.0, 0.0, 0.0), None),
            None,
            "too soon to tell"
        );
        assert_eq!(
            walk(&mut stuck, 2_600, Vec3::new(5.0, 0.0, 0.0), None),
            None
        );
        // Caught: two worlds 1.5 s apart, 0.2 m between them.
        stuck.reset();
        assert_eq!(walk(&mut stuck, 10_000, spot, None), None);
        assert_eq!(
            walk(&mut stuck, 11_600, Vec3::new(10.2, 0.0, 10.0), None),
            Some(Recovery::BackOff)
        );
        // Again there: more each time.
        assert_eq!(walk(&mut stuck, 14_000, spot, None), None);
        assert_eq!(
            walk(&mut stuck, 15_500, spot, None),
            Some(Recovery::Sidestep)
        );
        assert_eq!(walk(&mut stuck, 17_000, spot, None), None);
        // [NV1] The third time there, the hop's step.
        assert_eq!(walk(&mut stuck, 18_500, spot, None), Some(Recovery::Hop));
        // Elsewhere, or long after: a first time again.
        assert_eq!(walk(&mut stuck, 19_000, Vec3::ZERO, None), None);
        assert_eq!(
            walk(&mut stuck, 20_500, Vec3::ZERO, None),
            Some(Recovery::BackOff)
        );
        assert!(stuck.near_spot(30_000, spot), "caught there three times");
        assert!(!stuck.near_spot(30_000, Vec3::ZERO), "caught there once");
        assert!(!stuck.near_spot(18_500 + SPOT_KEPT_MS, spot));
    }

    /// The stuck note says where the body was steering: the leg, the next
    /// waypoint, how far the heading is from it, and how many spots are kept.
    #[test]
    fn the_route_tail_of_a_stuck_note_says_where_the_body_steered() {
        let route = Route::new(
            [(0.0, 0.0), (20.0, 0.0)]
                .iter()
                .map(|&(x, z)| Waypoint {
                    at: Vec3::new(x, 0.0, z),
                    node: 0,
                    jump: None,
                    low: false,
                })
                .collect(),
        );
        let feet = Vec3::ZERO;
        let towards = crate::v026g::bots::kin::yaw_of([1.0, 0.0]);
        assert_eq!(
            route_note(Some(&route), feet, Some(towards), 2),
            " [route leg 0/2 next 20.0,0.0,0.0 20.0 m, heading off +0 deg, 2 kept]"
        );
        assert!(route_note(Some(&route), feet, Some(0.0), 0).contains("heading off -90 deg"));
        assert!(route_note(Some(&route), feet, None, 0).contains("heading off ? deg"));
        assert_eq!(route_note(None, feet, None, 0), " [route none]");
        assert_eq!(without_evidence("is stuck at [1.0]: BackOff [route none]"), "is stuck at [1.0]: BackOff");
    }

    #[test]
    fn a_route_through_a_spot_is_not_clear() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 0.3);
        for time in [0, 1_500, 3_000, 4_500] {
            walk(&mut stuck, time, spot, None);
        }
        let route = |to: (f32, f32)| {
            Route::new(
                [(0.0, 0.0), to]
                    .iter()
                    .map(|&(x, z)| Waypoint {
                        at: Vec3::new(x, 0.0, z),
                        node: 0,
                        jump: None,
                        low: false,
                    })
                    .collect(),
            )
        };
        assert!(!stuck.clear(5_000, &route((20.0, 0.0))));
        assert!(stuck.clear(5_000, &route((0.0, 20.0))));
        assert!(stuck.clear(4_500 + SPOT_KEPT_MS, &route((20.0, 0.0))));
    }

    /// A fall from a spot of a walkway: it is avoided there, not on the
    /// floor under it, and a route along the walkway is not clear; a
    /// second fall there keeps it longer.
    #[test]
    fn a_spot_fallen_from_is_avoided_on_its_floor() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 3.0, 0.3);
        stuck.fell(0, spot);
        assert!(stuck.near_spot(1_000, spot));
        stuck.fell(30_000, spot + Vec3::new(0.5, 0.0, 0.0));
        assert!(stuck.near_spot(SPOT_KEPT_MS + 1_000, spot));
        assert!(
            !stuck.near_spot(31_000, Vec3::new(10.0, 0.0, 0.3)),
            "the floor under"
        );
        let route = |y: f32| {
            Route::new(
                [0.0, 20.0]
                    .iter()
                    .map(|&x| Waypoint {
                        at: Vec3::new(x, y, 0.0),
                        node: 0,
                        jump: None,
                        low: false,
                    })
                    .collect(),
            )
        };
        assert!(!stuck.clear(31_000, &route(3.0)));
        assert!(stuck.clear(31_000, &route(0.0)));
        assert!(!stuck.near_spot(30_000 + SPOT_KEPT_MS, spot));
    }

    /// A body that did not move while its keys meant to move it nowhere
    /// (standing to aim, waiting with a route in hand) is not stuck; one
    /// whose keys meant a walk is.
    #[test]
    fn only_a_body_that_meant_to_walk_is_stuck() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 10.0);
        assert_eq!(walk(&mut stuck, 0, spot, None), None);
        assert_eq!(walk(&mut stuck, 800, spot, Some(0.2)), None);
        assert_eq!(
            walk(&mut stuck, 1_600, spot, Some(0.3)),
            None,
            "meant 0.5 m"
        );
        assert_eq!(walk(&mut stuck, 2_400, spot, Some(1.5)), None, "too soon");
        assert_eq!(
            walk(&mut stuck, 3_200, spot, Some(1.5)),
            Some(Recovery::BackOff),
            "meant 3 m"
        );
    }

    /// Each time again at the spot it backs off another way.
    #[test]
    fn each_time_at_a_spot_it_gets_off_another_way() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let mut ways = Vec::new();
        let mut time = 0;
        for _ in 0..4 {
            walk(&mut stuck, time, spot, None);
            time += STUCK_AFTER_MS;
            assert!(walk(&mut stuck, time, spot, None).is_some());
            ways.push(stuck.escape(key::LEFT, key::RIGHT));
            time += 100;
        }
        assert_eq!(
            ways,
            [
                key::BACK | key::LEFT,
                key::BACK | key::RIGHT,
                key::RIGHT,
                key::LEFT
            ]
        );
    }

    /// Spot B of 0x60aeff4f (Cologne, (-15.0, 35.1, 37.5)): bots 1, 5, 11,
    /// 12, 13 and 14 caught there 14 times, each learning it alone. Two
    /// bots' stucks there make every bot of the team keep clear of it for
    /// the match; one does not.
    #[test]
    fn a_spot_two_bots_stuck_at_is_kept_clear_of_by_the_team() {
        let spot_b = Vec3::new(-15.0, 35.1, 37.5);
        let goal = Vec3::new(40.0, 33.0, 30.0);
        let mut team = TeamSpots::default();
        let mut first = Stuck::default();
        first.told.push((spot_b, false));
        team.learn(724_000, &first.tell());
        assert!(first.tell().is_empty(), "told once");
        let mut third = Stuck::default();
        third.share(team.avoided());
        assert_eq!(third.avoided_for(730_000, goal).count(), 0, "caught once");
        let mut second = Stuck::default();
        second
            .told
            .push((spot_b + Vec3::new(0.6, 0.0, -0.4), false));
        team.learn(740_000, &second.tell());
        third.share(team.avoided());
        let spots: Vec<Vec3> = third.avoided_for(860_000, goal).collect();
        assert_eq!(spots, [spot_b]);
        // Kept for the match, past a bot's own keep.
        assert!(third.avoided(860_000 + SPOT_KEPT_MS).next().is_none());
        assert_eq!(third.avoided_for(860_000 + SPOT_KEPT_MS, goal).count(), 1);
        // On another floor, or as the goal itself: not kept clear of.
        assert!(!near(spot_b, spot_b + Vec3::new(0.0, -4.0, 0.0)));
        assert_eq!(
            third
                .avoided_for(860_000, spot_b + Vec3::new(1.5, 0.0, 1.0))
                .count(),
            0
        );
    }

    /// 0x60aeff4f: bots 9 and 5 (team 0) walked off pit A's stair 4 s
    /// apart, at (-53.0, 34.9, 16.2): one fall makes the spot the team's.
    #[test]
    fn a_fall_is_kept_clear_of_by_the_team_at_once() {
        let edge = Vec3::new(-53.0, 34.9, 16.2);
        let mut team = TeamSpots::default();
        let mut nine = Stuck::default();
        nine.fell(116_400, edge);
        team.learn(116_500, &nine.tell());
        let mut five = Stuck::default();
        five.share(team.avoided());
        assert_eq!(
            five.avoided_for(117_000, Vec3::new(-53.0, 37.1, 25.8))
                .collect::<Vec<_>>(),
            [edge]
        );
        // A failed jump is a fall's spot too.
        let mut team = TeamSpots::default();
        let mut jumper = Stuck::default();
        jumper.failed_jump(1_000, edge, None);
        team.learn(1_000, &jumper.tell());
        assert_eq!(team.avoided(), [edge]);
    }

    /// The team keeps [`TEAM_SPOTS_MAX`] spots; a new one pushes out the
    /// least lately hit that is not kept clear of first.
    #[test]
    fn the_team_keeps_its_spots_to_a_bound() {
        let mut team = TeamSpots::default();
        let kept = Vec3::new(500.0, 0.0, 0.0);
        team.learn(0, &[(kept, true)]);
        for i in 0..TEAM_SPOTS_MAX as u32 {
            team.learn(1 + i, &[(Vec3::new(10.0 * i as f32, 0.0, 50.0), false)]);
        }
        assert_eq!(team.spots.len(), TEAM_SPOTS_MAX);
        assert_eq!(team.avoided(), [kept]);
    }

    /// A way round is taken when at most 1.5 times the way through plus
    /// 10 m; the way through is searched only when the way round may be
    /// longer than that against the straight line.
    #[test]
    fn a_way_round_is_taken_when_not_much_longer() {
        assert!(worth_round(13.7, 13.6));
        assert!(worth_round(28.4, 25.7));
        assert!(!worth_round(60.0, 30.0));
        let (from, to) = (Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0));
        assert!(!may_be_long(40.0, from, to));
        assert!(may_be_long(41.0, from, to));
    }

    /// Nothing left to try on the ladder: [`HOPELESS_TIMES`] catches at one
    /// spot (BackOff, Sidestep, the hop's step and [`Recovery::GiveUp`] twice;
    /// the old rules' ladder), each within [`AGAIN_MS`] of the one before; since the first
    /// stuck there. Not at
    /// another spot, not after a break in the run, not before the life.
    #[test]
    fn five_catches_at_one_spot_are_nothing_left_to_try() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let t0 = 10_000;
        assert_eq!(stuck.hopeless(t0, 0), None);
        for k in 0..5 {
            let at = t0 + k * 3_000;
            assert_eq!(walk(&mut stuck, at, spot, None), None);
            assert!(walk(&mut stuck, at + 1_600, spot, None).is_some());
            let hopeless = stuck.hopeless(at + 1_600, 0);
            if k < 4 {
                assert_eq!(hopeless, None, "stuck {} times: BackOff, Sidestep, Hop, GiveUp", k + 1);
            } else {
                assert_eq!(
                    hopeless,
                    Some(Hopeless { since: t0 + 1_600, why: HopelessWhy::Ladder(spot) })
                );
            }
        }
        let last = t0 + 4 * 3_000 + 1_600;
        // [NV2] A body still at the spot stays hopeless; one a world showed off it, the run ends when it is not caught again
        // within AGAIN_MS.
        assert!(stuck.hopeless(last + AGAIN_MS, 0).is_some());
        assert_eq!(stuck.seen(last + 1_000, Vec3::new(14.0, 0.0, 10.0)), None);
        assert!(stuck.hopeless(last + AGAIN_MS - 1, 0).is_some());
        assert_eq!(stuck.hopeless(last + AGAIN_MS, 0), None);
        // A run of an earlier life is not this one's.
        assert_eq!(stuck.hopeless(last, last), None);
        // A spot a fall marked is no ladder.
        let mut fallen = Stuck::default();
        for k in 0..5 {
            fallen.fell(t0 + k * 3_000, spot);
        }
        assert_eq!(fallen.hopeless(t0 + 12_000, 0), None);
    }

    /// [ladder after a fall] batt-m1's pit (-9.5, 14.6, 35.5): fallen in, jumps out failed (each a mark at the spot), the ladder's
    /// catches before the last mark do not count; [`HOPELESS_TIMES`] catches after it are nothing left to try, since the first
    /// of them. A mark among them starts the count again.
    #[test]
    fn a_marked_spot_counts_its_catches_after_the_last_mark() {
        let spot = Vec3::new(-9.5, 14.6, 35.5);
        let catch = |stuck: &mut Stuck, at: u32| {
            assert_eq!(walk(stuck, at, spot, None), None);
            assert!(walk(stuck, at + 1_600, spot, None).is_some(), "caught at {at}");
        };
        let mut stuck = Stuck::default();
        stuck.fell(65_400, spot);
        stuck.failed_jump(79_100, spot, None);
        for k in 0..4 {
            catch(&mut stuck, 80_000 + k * 3_000);
        }
        // Four catches after the mark at 79.1 s, then a genuine route fall: a fresh fall resets the catches.
        assert_eq!(stuck.hopeless(91_600, 0), None);
        stuck.fell(91_600, spot);
        assert_eq!(stuck.spot_at(spot).map(|s| s.mark), Some(Mark::Marked(None)));
        for k in 0..HOPELESS_TIMES {
            let at = 92_000 + k * 3_000;
            catch(&mut stuck, at);
            let hopeless = stuck.hopeless(at + 1_600, 0);
            if k + 1 < HOPELESS_TIMES {
                assert_eq!(hopeless, None, "{} catches after the mark", k + 1);
            } else {
                assert_eq!(hopeless, Some(Hopeless { since: 93_600, why: HopelessWhy::Ladder(spot) }));
            }
        }
        assert_eq!(
            stuck.spot_at(spot).map(|s| s.mark),
            Some(Mark::Marked(Some(Caught { first: 93_600, times: HOPELESS_TIMES })))
        );
    }

    #[test]
    fn failed_jump_and_failed_drop_preserve_caught_catches() {
        let spot = Vec3::new(-9.5, 14.6, 35.5);
        let landing = Vec3::new(-9.5, 12.0, 36.5);
        let catch = |stuck: &mut Stuck, at: u32| {
            assert_eq!(walk(stuck, at, spot, None), None);
            assert!(walk(stuck, at + 1_600, spot, None).is_some(), "caught at {at}");
        };

        // Failed jumps interleaved with catches preserve Mark::Marked(Some(Caught)) and still reach Hopeless.
        let mut stuck = Stuck::default();
        stuck.fell(65_400, spot);
        for k in 0..HOPELESS_TIMES {
            let at = 70_000 + k * 3_000;
            catch(&mut stuck, at);
            stuck.failed_jump(at + 1_600, spot, Some(landing));
            let hopeless = stuck.hopeless(at + 1_600, 0);
            if k + 1 < HOPELESS_TIMES {
                assert_eq!(hopeless, None);
            } else {
                assert_eq!(hopeless, Some(Hopeless { since: 71_600, why: HopelessWhy::Ladder(spot) }));
            }
        }
        assert_eq!(
            stuck.spot_at(spot).map(|s| s.mark),
            Some(Mark::Marked(Some(Caught { first: 71_600, times: HOPELESS_TIMES })))
        );

        // Same-tick walking_in() + failed_drop() (as in bots/mod.rs) transitions Unmarked -> Marked(None) on the
        // first catch, then preserves Caught across subsequent catches until Hopeless is reached.
        let mut drop_stuck = Stuck::default();
        for k in 0..=HOPELESS_TIMES {
            let at = 10_000 + k * 3_000;
            catch(&mut drop_stuck, at);
            drop_stuck.failed_drop(at + 1_600, spot, &[landing], 45_000, Some((spot, landing)));
            let hopeless = drop_stuck.hopeless(at + 1_600, 0);
            if k < HOPELESS_TIMES {
                assert_eq!(hopeless, None, "catch {k}");
            } else {
                assert_eq!(hopeless, Some(Hopeless { since: 14_600, why: HopelessWhy::Ladder(spot) }));
            }
        }

        // Link failures alone without walking_in() catches never trigger Hopeless.
        let mut jumps_only = Stuck::default();
        for k in 0..HOPELESS_TIMES + 2 {
            jumps_only.failed_jump(10_000 + k * 1_000, spot, Some(landing));
        }
        assert_eq!(jumps_only.hopeless(20_000, 0), None);
    }

    /// The owner's rule: the defaults with the 60 s on.
    fn rule() -> UnstickTuning {
        UnstickTuning { suicide_after_ms: Some(crate::v026g::bots::tuning::SUICIDE_AFTER_OWNER_MS), ..UnstickTuning::default() }
    }

    fn facts() -> Facts {
        Facts {
            now: 100_000,
            hopeless: Some(Hopeless { since: 30_000, why: HopelessWhy::Ladder(Vec3::ZERO) }),
            quiet_ms: u32::MAX,
            hit_quiet_ms: u32::MAX,
            life_ms: 90_000,
            match_ms: 200_000,
            carrying: false,
            tickets: None,
            since_last_ms: None,
            team_last_minute: 0,
        }
    }

    fn sends(state: SelfKill, facts: &Facts) -> bool {
        matches!(
            self_kill_step(state, facts, &rule()),
            (SelfKill::Sent { tries: 1, .. }, Some(SelfKillAct::Send { again: false }))
        )
    }

    /// [shut pocket] The owner's rule of 2026-11-24: a bot in a pocket with no way out (proven shut or gave up after
    /// trying every exit) goes 10 s after its escape gave up, with an enemy sensed or hit just now and the match young
    /// (Vector Laboratory batteries' pit: 77 s and 90 s before); the rest of the rules hold; a non-pocket ladder spot
    /// still waits its 60 s and the quiet; off (`shut_pocket_kill_ms` none), pockets wait too.
    #[test]
    fn a_bot_in_a_proven_shut_pocket_kills_itself_after_10_s_in_a_fight_too() {
        let shut = |since| Facts {
            now: 60_000,
            hopeless: Some(Hopeless { since, why: HopelessWhy::ShutPocket(176_493) }),
            quiet_ms: 0,
            hit_quiet_ms: 0,
            match_ms: 60_000,
            life_ms: 58_000,
            ..facts()
        };
        assert!(sends(SelfKill::Ready, &shut(50_000)), "10 s in a shut pocket, an enemy near, the match 60 s old");
        assert_eq!(shut(50_001).refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "9.999 s");
        assert_eq!(Facts { carrying: true, ..shut(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::Carrying));
        assert_eq!(Facts { life_ms: 19_999, ..shut(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::LifeYoung));
        let ladder = Facts { hopeless: Some(Hopeless { since: 50_000, why: HopelessWhy::Ladder(Vec3::ZERO) }), ..shut(50_000) };
        assert_eq!(ladder.refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "a ladder spot waits its 60 s");
        let off = UnstickTuning { shut_pocket_kill_ms: None, ..rule() };
        assert_eq!(shut(50_000).refusal(&off, false), Some(SelfKillRefusal::HopelessShort), "off: waits suicide_after_ms");
    }

    /// A bot in a pocket where `Escape` already tried every exit and gave up (`HopelessWhy::Pocket`) uses
    /// `shut_pocket_kill_ms` (bypassing `Fight` and `MatchYoung`) instead of standing motionless for 90 s.
    #[test]
    fn a_bot_in_a_gave_up_pocket_kills_itself_after_shut_pocket_kill_ms() {
        let pocket = |since| Facts {
            now: 60_000,
            hopeless: Some(Hopeless { since, why: HopelessWhy::Pocket }),
            quiet_ms: 0,
            hit_quiet_ms: 0,
            match_ms: 60_000,
            life_ms: 58_000,
            ..facts()
        };
        assert!(sends(SelfKill::Ready, &pocket(50_000)), "10 s in a gave-up pocket, enemy near, match young");
        assert_eq!(pocket(50_001).refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "9.999 s");
        assert_eq!(Facts { carrying: true, ..pocket(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::Carrying));
        assert_eq!(Facts { life_ms: 19_999, ..pocket(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::LifeYoung));
        let off = UnstickTuning { shut_pocket_kill_ms: None, ..rule() };
        assert_eq!(pocket(50_000).refusal(&off, false), Some(SelfKillRefusal::HopelessShort));
    }

    /// The owner's rule: 60 s of nothing left to try, no enemy or hit in
    /// 15 s, nothing carried, the life 20 s and the match 120 s old, in
    /// Team Deathmatch above 5 tickets, one a bot in 3 minutes, two a team a
    /// minute: each one alone stops it, and all of them together let it.
    #[test]
    fn a_bot_kills_itself_only_when_every_rule_lets_it() {
        let ok = facts();
        assert_eq!(
            self_kill_step(SelfKill::Ready, &ok, &rule()),
            (SelfKill::Sent { at: 100_000, tries: 1 }, Some(SelfKillAct::Send { again: false }))
        );
        let hopeless = |since| Facts { hopeless: Some(Hopeless { since, why: HopelessWhy::Ladder(Vec3::ZERO) }), ..ok };
        let stops: Vec<(&str, Facts)> = vec![
            ("no run", Facts { hopeless: None, ..ok }),
            ("59.9 s", hopeless(40_001)),
            ("a hit or an enemy 14.9 s ago", Facts { quiet_ms: 14_999, ..ok }),
            ("carrying", Facts { carrying: true, ..ok }),
            ("a life of 19.9 s", Facts { life_ms: 19_999, ..ok }),
            ("a match of 119.9 s", Facts { match_ms: 119_999, ..ok }),
            ("5 tickets", Facts { tickets: Some(5), ..ok }),
            ("the last one 179.9 s ago", Facts { since_last_ms: Some(179_999), ..ok }),
            ("two a minute already", Facts { team_last_minute: 2, ..ok }),
        ];
        for (what, facts) in &stops {
            assert!(!sends(SelfKill::Ready, facts), "{what}");
        }
        for (what, facts) in [
            ("60 s", hopeless(40_000)),
            ("an enemy 15 s ago", Facts { quiet_ms: 15_000, ..ok }),
            ("a life of 20 s", Facts { life_ms: 20_000, ..ok }),
            ("a match of 120 s", Facts { match_ms: 120_000, ..ok }),
            ("6 tickets", Facts { tickets: Some(6), ..ok }),
            ("the last one 180 s ago", Facts { since_last_ms: Some(180_000), ..ok }),
            ("one a minute", Facts { team_last_minute: 1, ..ok }),
        ] {
            assert!(sends(SelfKill::Ready, &facts), "{what}");
        }
        // The setting at 0 is never.
        let off = UnstickTuning { suicide_after_ms: None, ..rule() };
        assert_eq!(self_kill_step(SelfKill::Ready, &ok, &off), (SelfKill::Ready, None));
        // [self-kill facts] The log names the rule that stopped each one, and none where all let it.
        let named = [
            SelfKillRefusal::NotHopeless,
            SelfKillRefusal::HopelessShort,
            SelfKillRefusal::Fight,
            SelfKillRefusal::Carrying,
            SelfKillRefusal::LifeYoung,
            SelfKillRefusal::MatchYoung,
            SelfKillRefusal::Tickets,
            SelfKillRefusal::BotGap,
            SelfKillRefusal::TeamCap,
        ];
        for ((what, facts), refusal) in stops.iter().zip(named) {
            assert_eq!(facts.refusal(&rule(), false), Some(refusal), "{what}");
        }
        assert_eq!(ok.refusal(&rule(), false), None);
        assert_eq!(ok.refusal(&off, false), Some(SelfKillRefusal::Off));
        // A second try is not held back by the caps.
        assert_eq!(Facts { team_last_minute: 2, ..ok }.refusal(&rule(), true), None);
    }

    /// [self-kill facts] Each GiveUp is told once, with the spot the ladder reads there: its first catch, its count, and the
    /// mark a fall or a failed jump or drop leaves (a marked spot's ladder counts its catches after the last mark only). [NV1]
    /// The first GiveUp is the fourth catch (BackOff, Sidestep, Hop before it).
    #[test]
    fn each_give_up_is_told_once_with_its_spot() {
        let mut stuck = Stuck::default();
        let spot = Vec3::new(10.0, 0.0, 10.0);
        let t0 = 10_000;
        for k in 0..4 {
            let at = t0 + k * 3_000;
            assert_eq!(walk(&mut stuck, at, spot, None), None);
            assert!(walk(&mut stuck, at + 1_600, spot, None).is_some());
            assert_eq!(stuck.take_give_up(), (k == 3).then_some((at + 1_600, spot)), "stuck {} times", k + 1);
            assert_eq!(stuck.take_give_up(), None, "told once");
        }
        assert_eq!(stuck.spot_at(spot), Some(SpotWord { first: t0 + 1_600, times: 4, mark: Mark::Unmarked }));
        stuck.fell(t0 + 12_000, spot);
        assert_eq!(stuck.spot_at(spot).map(|s| s.mark), Some(Mark::Marked(None)));
        assert_eq!(stuck.spot_at(Vec3::new(30.0, 0.0, 10.0)), None);
    }

    /// [A302] Enemies sensed all round keep a hopeless bot alive only so long: hopeless 60 + 30 s, with no hit to it in 5 s, the
    /// quiet rule is waived (Cologne 0x151faf3d, player 6: pinned 135 s, a heard or told enemy every few seconds). A hit
    /// lately still stops it, and every other rule holds; off, the quiet rule always does.
    #[test]
    fn a_long_hopeless_bot_is_not_kept_alive_by_the_noise_around_it() {
        // Sensed 2 s ago, hit never; hopeless since `since`, now 100 s.
        let loud = |since, hit_quiet_ms| Facts {
            hopeless: Some(Hopeless { since, why: HopelessWhy::Ladder(Vec3::new(38.4, 33.7, 28.2)) }),
            quiet_ms: 2_000,
            hit_quiet_ms,
            ..facts()
        };
        assert!(!sends(SelfKill::Ready, &loud(10_001, u32::MAX)), "89.9 s hopeless: the quiet rule holds");
        assert!(sends(SelfKill::Ready, &loud(10_000, u32::MAX)), "90 s hopeless, no hit: waived");
        assert!(!sends(SelfKill::Ready, &loud(10_000, 4_999)), "a hit 4.9 s ago: a fight");
        assert!(sends(SelfKill::Ready, &loud(10_000, 5_000)), "a hit 5 s ago");
        assert!(!sends(SelfKill::Ready, &Facts { carrying: true, ..loud(10_000, u32::MAX) }), "the other rules hold");
        let off = UnstickTuning { suicide_loud: None, ..rule() };
        assert_eq!(self_kill_step(SelfKill::Ready, &loud(0, u32::MAX), &off), (SelfKill::Ready, None), "off: never while loud");
    }

    /// After the bit the world has 4 s to show the body dead; if it does not,
    /// the bit goes once more (the caps are not counted twice), and then the
    /// bot is barred for the life. A fight or a battery since the first try
    /// gives the second up: it may ask again later.
    #[test]
    fn the_bit_is_sent_again_once_and_then_the_bot_is_barred() {
        let rule = rule();
        let sent = SelfKill::Sent { at: 100_000, tries: 1 };
        let at = |now| Facts { now, since_last_ms: Some(now - 100_000), team_last_minute: 2, ..facts() };
        assert_eq!(self_kill_step(sent, &at(103_999), &rule), (sent, None), "the world is not due");
        assert_eq!(
            self_kill_step(sent, &at(104_000), &rule),
            (SelfKill::Sent { at: 104_000, tries: 2 }, Some(SelfKillAct::Send { again: true }))
        );
        let second = SelfKill::Sent { at: 104_000, tries: 2 };
        assert_eq!(self_kill_step(second, &at(107_999), &rule), (second, None));
        assert_eq!(self_kill_step(second, &at(108_000), &rule), (SelfKill::Barred, None));
        assert_eq!(self_kill_step(SelfKill::Barred, &at(900_000), &rule), (SelfKill::Barred, None));
        // An enemy came in view meanwhile: no second try.
        let fight = Facts { quiet_ms: 1_000, ..at(104_000) };
        assert_eq!(self_kill_step(sent, &fight, &rule), (SelfKill::Ready, None));
        let carrying = Facts { carrying: true, ..at(104_000) };
        assert_eq!(self_kill_step(sent, &carrying, &rule), (SelfKill::Ready, None));
    }

    #[test]
    fn walk_passed_rejects_stationary_jitter_backward_and_accepts_real_crossings() {
        let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
        let triangles = [
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
        ];
        let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
        let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
        let (b, _) = grid
            .links(a)
            .find(|&(to, k)| k == mapdata::LinkKind::Walk && grid.position(to).x > grid.position(a).x + 0.1)
            .expect("east walk link");
        let (p, q) = (grid.position(a), grid.position(b));
        let make_stuck = || {
            let mut st = Stuck::default();
            st.share_dead_walks(vec![(a, b)], 0);
            st
        };

        // 1. 0.000 m stationary at `p`: must NOT reopen.
        let mut st = make_stuck();
        assert_eq!(st.walk_passed(&grid, u32::MAX, p, p), 0, "stationary must not reopen");
        assert!(st.tell_made_links().is_empty());

        // 2. < 0.25 m jitter around `p`: must NOT reopen.
        let mut st = make_stuck();
        assert_eq!(st.walk_passed(&grid, u32::MAX, p, p + Vec3::new(0.20, 0.0, 0.0)), 0, "< 0.25 m jitter must not reopen");

        // 3. Backward motion `q -> p`: must NOT reopen.
        let mut st = make_stuck();
        assert_eq!(st.walk_passed(&grid, u32::MAX, q + Vec3::new(0.5, 0.0, 0.0), p - Vec3::new(0.5, 0.0, 0.0)), 0, "backward motion must not reopen");

        // 4. Normal 4.0 m 1-second crossing across the 0.5 m walk step: MUST reopen!
        let mut st = make_stuck();
        assert_eq!(
            st.walk_passed(&grid, u32::MAX, p - Vec3::new(1.0, 0.0, 0.0), p + Vec3::new(3.0, 0.0, 0.0)),
            1,
            "4.0 m 1 s crossing must reopen"
        );
        assert_eq!(st.tell_made_links().len(), 1);

        // 5. Slow 0.5 m crossing ending right at `q`: MUST reopen!
        let mut st = make_stuck();
        assert_eq!(st.walk_passed(&grid, u32::MAX, p, q), 1, "slow p -> q crossing must reopen");

        // [held link] A match's dead walk shared at 5,000 ms (and again at 6,000 ms: the first time stays) that this body failed
        // itself at 5,500 ms (a fast fail): only a way from a world after the later of the two reopens it. One it never failed (a
        // mate's crossing straddling the sharing) is reopened by any way across.
        let mut st = Stuck::default();
        st.share_dead_walks(vec![(a, b)], 5_000);
        st.held_walk(5_500, p, &[(a, b)]);
        st.share_dead_walks(vec![(a, b)], 6_000);
        assert_eq!(st.walk_passed(&grid, 4_900, p, q), 0, "seen before it was shared");
        assert_eq!(st.walk_passed(&grid, 5_200, p, q), 0, "seen after the sharing, before its own failure");
        assert_eq!(st.walk_passed(&grid, 5_500, p, q), 1, "seen since both: its own shut and the match's, one step");
        let mut mate = Stuck::default();
        mate.share_dead_walks(vec![(a, b)], 5_000);
        assert_eq!(mate.walk_passed(&grid, 4_900, p, q), 1, "never failed by this body: any way across");

        // [held link] A way along the step's face (across its line, a few cm toward it) passing near its middle does not cross it.
        let mut st = make_stuck();
        let mid = (p + q) * 0.5;
        let (side_a, side_b) = (mid + Vec3::new(-0.02, 0.0, 0.33), mid + Vec3::new(0.02, 0.0, 1.2));
        assert_eq!(st.walk_passed(&grid, u32::MAX, side_a, side_b), 0, "a walk along the face");

        // [held link] A body held short of the landing (a post a cell on) crossed the step's middle, not the step.
        let mut st = make_stuck();
        let short = p + (q - p) * 0.8;
        assert_eq!(st.walk_passed(&grid, u32::MAX, p - Vec3::new(1.0, 0.0, 0.0), short), 0, "held short of the landing");
        // [held link] Nor a way that ends just past the landing along the step but 0.12 m to its side.
        let mut st = make_stuck();
        let side = Vec3::new(0.0, 0.0, 0.12);
        assert_eq!(st.walk_passed(&grid, u32::MAX, p - Vec3::new(0.3, 0.0, 0.0) + side, q + Vec3::new(0.05, 0.0, 0.0) + side), 0, "beside the landing");
    }

    #[test]
    fn give_up_shuts_walk_leg_only_for_genuine_geometry_never_for_enemy_capsule() {
        let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
        let triangles = [
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
            tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
        ];
        let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
        let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
        let (b, _) = grid
            .links(a)
            .find(|&(_, k)| k == mapdata::LinkKind::Walk)
            .expect("walk link");
        let from = crate::v026g::bots::path::Waypoint { at: grid.position(a), node: a, jump: None, low: false };
        let next = crate::v026g::bots::path::Waypoint { at: grid.position(b), node: b, jump: None, low: false };
        let feet = from.at;
        let toward = |to: Vec3| Some(super::super::kin::yaw_of([to.x - feet.x, to.z - feet.z]));
        let enemy_beside = Some(crate::v026g::bots::view::Beside { place: 2, distance_m: 0.85, enemy: true });

        // Enemy capsule blocking: MUST NOT shut the walk leg.
        let mut st = Stuck::default();
        assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, true, enemy_beside, None, toward(next.at)));
        assert!(st.shut_walks(10_000).is_none());
        assert!(st.tell_failed_links().is_empty());

        // Recent combat hit (< 2 s): MUST NOT shut the walk leg.
        assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, true, None, Some(8_500), toward(next.at)));

        // Not `by_keys`: MUST NOT shut.
        assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, false, None, None, toward(next.at)));

        // [held link] A mate's capsule beside: shut for this body for the give-up's time, nothing counted.
        let mate_beside = Some(crate::v026g::bots::view::Beside { place: 3, distance_m: 0.85, enemy: false });
        let mut mate = Stuck::default();
        assert!(mate.shut_walk_on_give_up(10_000, &grid, feet, from, next, true, mate_beside, None, toward(next.at)));
        assert!(mate.shut_walk_on_give_up(20_000, &grid, feet, from, next, true, mate_beside, None, toward(next.at)));
        assert!(mate.tell_failed_links().is_empty(), "a give-up next to a body is not counted");
        assert!(mate.take_own_failed().is_empty());

        // [held link] Facing away from its next point (120 degrees off), or with no yaw: nothing counted.
        let mut away = Stuck::default();
        let off = toward(next.at).map(|yaw| yaw + 2.1);
        assert!(away.shut_walk_on_give_up(10_000, &grid, feet, from, next, true, None, None, off));
        assert!(away.shut_walk_on_give_up(15_000, &grid, feet, from, next, true, None, None, None));
        assert!(away.tell_failed_links().is_empty() && away.take_own_failed().is_empty(), "facing away: not counted");

        // Genuine geometry `by_keys` give-up with no body beside and hit quiet >= 2 s: shut locally and [held link] told to the
        // match as the leg's walk failed.
        assert!(st.shut_walk_on_give_up(10_000, &grid, feet, from, next, true, None, Some(7_000), toward(next.at)));
        assert!(st.shut_walks(10_000).is_some());
        assert!(st.give_up_shut_walks(10_000).is_some());
        assert!(!st.has_reopenable_walks(10_000), "give-up walk shuts must not be marked reopenable");
        let told = st.tell_failed_links();
        assert_eq!(told.len(), 1);
        assert_eq!((told[0].kind, told[0].take_off, told[0].landing), (super::super::dead_links::FailedKind::Walk, from.at, next.at));

        // A subsequent `held_walk` on the same GiveUp step does NOT downgrade GiveUp to HeldFast.
        assert!(st.held_walk(10_500, feet, &[(a, b)]).is_some());
        assert!(st.give_up_shut_walks(10_500).is_some());
        assert!(!st.has_reopenable_walks(10_500));

        // A `held_walk` on another step makes `has_reopenable_walks` true while keeping `(a, b)` in `give_up_shut_walks`.
        let other = (b, a);
        assert!(st.held_walk(10_500, feet, &[other]).is_some());
        assert!(st.has_reopenable_walks(10_500));
        assert!(st.give_up_shut_walks(10_500).is_some());

        // [held link] A second give-up alone at the step: shut to this body for the match, reopenable as a last resort; told to the
        // match again (the match counts it once a bot).
        assert!(st.shut_walk_on_give_up(30_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert_eq!(st.take_own_failed(), vec![(a, b)]);
        assert!(st.shut_walks(30_000 + 3_600_000).is_some_and(|w| w.shut_walk_is(a, b)), "for the match");
        assert!(st.has_reopenable_walks(30_000 + 3_600_000), "reopenable as a last resort");
        assert_eq!(st.tell_failed_links().len(), 1);
        // A way across it after its shut opens it, and its count starts again.
        let (p, q) = (grid.position(a), grid.position(b));
        let way = |d: f32| (p - (q - p) * d, q + (q - p) * d);
        let (w0, w1) = way(1.0);
        assert_eq!(st.walk_passed(&grid, 31_000, w0, w1), 1);
        assert!(st.shut_walks(32_000).is_none());
        assert!(st.shut_walk_on_give_up(40_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(st.take_own_failed().is_empty(), "one give-up since: not shut for the match");

        // [held link] A step the match knows a body walked (a human or a mate, `DeadLinks::made_walks`): its own match-long shut is
        // lifted, and its give-ups there are not counted. Give-ups more than `OWN_FAILS_KEPT_MS` apart do not add up.
        let mut taught = Stuck::default();
        assert!(taught.shut_walk_on_give_up(50_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(taught.shut_walk_on_give_up(55_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert_eq!(taught.take_own_failed(), vec![(a, b)]);
        taught.share_made_walks(vec![(a, b)]);
        assert!(taught.shut_walks(70_000).is_none(), "lifted");
        assert!(taught.shut_walk_on_give_up(80_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(taught.shut_walk_on_give_up(85_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(taught.take_own_failed().is_empty(), "made: not counted");
        let mut slow = Stuck::default();
        assert!(slow.shut_walk_on_give_up(100_000, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(slow.shut_walk_on_give_up(100_000 + OWN_FAILS_KEPT_MS + 1, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert!(slow.take_own_failed().is_empty(), "two give-ups a minute apart: not shut");

        // [held link] A pulled leg (its next point 2 m on, no grid link of its own): nothing shut for this body, the step it pushes
        // across toward the next point told to the match.
        let far_node = grid.locate(from.at + Vec3::new(2.0, 0.0, 0.0), 0.3).expect("a floor 2 m east");
        let far = crate::v026g::bots::path::Waypoint { at: grid.position(far_node), node: far_node, jump: None, low: false };
        let mut pulled = Stuck::default();
        assert!(!pulled.shut_walk_on_give_up(20_000, &grid, feet, from, far, true, None, None, toward(far.at)), "no step of its own to shut");
        assert!(pulled.shut_walks(20_000).is_none());
        let told = pulled.tell_failed_links();
        assert!(!told.is_empty());
        assert!(told.iter().all(|t| t.landing.x > feet.x && (t.take_off - feet).length() <= grid.body().radius + 1e-3), "{told:?}");
        // [held link] A leg to its own floor (a trap's stand a step off): nothing counted, nothing shut.
        let mut own_floor = Stuck::default();
        assert!(!own_floor.shut_walk_on_give_up(20_000, &grid, feet, from, from, true, None, None, toward(next.at)));
        assert!(own_floor.tell_failed_links().is_empty() && own_floor.shut_walks(20_000).is_none());

        // [held link] A give-up at a spot the ladder holds hopeless (its fifth catch there) counts as both of this body's give-ups:
        // shut to it for the match at once; told to the match once.
        let rule = UnstickTuning::default();
        let mut hopeless = Stuck::default();
        let mut time = 100_000;
        for _ in 0..HOPELESS_TIMES {
            assert_eq!(walk_in(&mut hopeless, time, feet, &rule), None);
            time += 1_600;
            assert!(walk_in(&mut hopeless, time, feet, &rule).is_some(), "caught at {time}");
            hopeless.reset();
            time += 3_000;
        }
        let caught = time - 3_000;
        assert!(hopeless.hopeless_note(caught, feet).contains("hopeless (Ladder)"), "the fifth catch");
        assert!(hopeless.shut_walk_on_give_up(caught, &grid, feet, from, next, true, None, None, toward(next.at)));
        assert_eq!(hopeless.take_own_failed(), vec![(a, b)], "shut to it at once");
        let told = hopeless.tell_failed_links();
        assert_eq!(told.len(), 1, "told once: {told:?}");
        let mut links = super::super::dead_links::DeadLinks::default();
        let dead_tuning = super::super::tuning::DeadLinksTuning::default();
        assert!(links.learn(caught, 0, &told, &dead_tuning).is_empty(), "one bot does not shut a walk for the match");
        assert!(links.learn(caught + 5_000, 0, &told, &dead_tuning).is_empty(), "not by telling it again");
        assert_eq!(links.learn(caught + 9_000, 1, &told, &dead_tuning).len(), 1, "a second bot does");
    }

    /// Vector Laboratory b5 (`608bc6fb`): an earlier `Unmarked` stuck catch (`873400`) followed later by a
    /// nearby `failed_jump` (`910600`) must preserve the catch count/start time without inflating `Spot::times`
    /// or erasing the spot back to `Mark::Marked(None)`.
    #[test]
    fn failed_jump_after_unmarked_catch_preserves_catch_and_reaches_hopeless() {
        let spot = Vec3::new(61.6, 20.7, -22.3);
        let take_off = Vec3::new(60.8, 20.8, -20.8);
        let landing = Vec3::new(61.5, 21.8, -18.8);
        let catch = |stuck: &mut Stuck, at: u32| {
            assert_eq!(walk(stuck, at, spot, None), None);
            walk(stuck, at + 1_600, spot, None).expect("caught")
        };

        let mut stuck = Stuck::default();
        assert_eq!(catch(&mut stuck, 871_800), Recovery::BackOff);
        stuck.failed_jump(910_600, take_off, Some(landing));

        let word = stuck.spot_at(spot).expect("spot exists");
        assert_eq!(word.times, 1, "failed_jump must not inflate Spot::times");
        assert_eq!(word.mark, Mark::Marked(Some(Caught { first: 873_400, times: 1 })));

        // Catch 2 gives Sidestep (not premature GiveUp) and increments Caught to 2.
        assert_eq!(catch(&mut stuck, 913_050), Recovery::Sidestep);
        for k in 2..HOPELESS_TIMES {
            let at = 913_050 + (k - 1) * 3_000;
            // [NV1] The third catch is the hop's step, the rest GiveUps.
            assert_eq!(catch(&mut stuck, at), if k == 2 { Recovery::Hop } else { Recovery::GiveUp });
            if k + 1 < HOPELESS_TIMES {
                assert_eq!(stuck.hopeless(at + 1_600, 0), None);
            } else {
                assert_eq!(
                    stuck.hopeless(at + 1_600, 0),
                    Some(Hopeless { since: 873_400, why: HopelessWhy::Ladder(spot) })
                );
            }
        }
    }

    /// Shutting ledge siblings immediately on `failed_jump` shuts parallel jumps on the same ledge for this bot
    /// for `JUMP_SHUT_MS` (without poisoning `failed_links` or `spent`), while `last_resort` lifts `JumpSibling`
    /// if no walk detour exists (keeping the spent jump itself shut).
    #[test]
    fn failed_jump_shuts_ledge_siblings_locally_with_last_resort_safety() {
        let mut stuck = Stuck::default();
        let take_off = Vec3::new(9.9, 0.0, 5.0);
        let landing = Vec3::new(10.4, 1.0, 5.0);
        let sib_a = super::super::dead_links::FailedLink {
            kind: FailedKind::Jump,
            take_off: Vec3::new(9.9, 0.0, 5.7),
            landing: Vec3::new(10.4, 1.0, 5.7),
        };
        let sib_b = super::super::dead_links::FailedLink {
            kind: FailedKind::Jump,
            take_off: Vec3::new(9.9, 0.0, 4.3),
            landing: Vec3::new(10.4, 1.0, 4.3),
        };
        stuck.failed_jump(10_000, take_off, Some(landing));
        stuck.shut_jump_siblings(10_000, &[sib_a, sib_b]);

        // Only the failed jump itself is reported to the match's DeadLinks (siblings are local to this bot).
        assert_eq!(stuck.tell_failed_links().len(), 1);
        let active: Vec<Shut> = stuck.shut_landings(10_500).collect();
        assert_eq!(active.len(), 3);
        assert!(active.iter().any(|s| s.kind == ShutKind::Jump && s.covers(landing)));
        assert!(active.iter().any(|s| s.kind == ShutKind::JumpSibling && s.covers(sib_a.landing)));
        assert!(active.iter().any(|s| s.kind == ShutKind::JumpSibling && s.covers(sib_b.landing)));

        // Last resort lifts `JumpSibling` so the bot is never trapped when no detour exists, while keeping spent `Jump` shut.
        assert!(!stuck.no_way_is_proof(10_500), "must run last_resort before proving no_way");
        let open = stuck.last_resort(&active).expect("last_resort must lift JumpSibling shuts");
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].kind, ShutKind::Jump);
        assert!(open[0].covers(landing));

        // Expires after JUMP_SHUT_MS.
        assert!(stuck.shut_landings(10_000 + JUMP_SHUT_MS).next().is_none());
    }
}
