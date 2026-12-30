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

#[cfg(test)]
mod counts;
mod landings;
mod nowhere;
mod walks;

use mapdata::Vec3;

use super::hazards::ZoneSet;
use super::path::Route;
use super::tuning::UnstickTuning;
use crate::v026g::drive::key;
#[cfg(test)]
pub(super) use counts::{blind, drop_shuts, escape_floors, fall_locks, fix_gaps, ladder, progress_watch, self_kills};
#[cfg(test)]
pub(super) use landings::Lasts;
pub(super) use landings::{
    Shut, ShutKind, JUMP_SHUT_MS, LANDING_SHUT_M, LANDING_SHUT_UP_M, drop_links_off, drops_off, spent_covers, take_off_unreached,
};
pub(super) use nowhere::{BodySeen, ByWorlds, GivesUp, Nowhere, Proof, ROUND_M, Shown, way_opens};
pub(super) use walks::{WALK_REACHED_M, WALK_SHUT_MS};
#[cfg(test)]
pub(super) use walks::HeldBy;
use walks::WalkShut;

/// Worlds this far apart in time…
pub(super) const STUCK_AFTER_MS: u32 = 1_500;
/// … that show the body moved less than this while walking: stuck.
pub(super) const STUCK_MOVED_M: f32 = 0.4;
/// … while its keys meant to move it at least this far, metres (a walk
/// of 1.5 s is 5 m, a crouched one 2.5 m).
pub(super) const MEANT_M: f32 = 1.2;
/// The walk keys: a world that shows one held means the body was walked.
pub(super) const HELD_KEYS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
/// Walk keys held in every world this long, ms… GUESS: twice the reckoned
/// watch's time, as no reckoning vouches that the keys meant a walk (a
/// side step in a fight goes and comes back within it); the stuck carrier
/// of 0x4da3b51d was found after one such span instead of never.
const HELD_AFTER_MS: u32 = 3_000;
/// … while every world kept the body this near the first of them: stuck,
/// metres. GUESS: a walk of 3 s is 10 m, a crouched one 5 m; a body
/// nudged by a wall it slides along moves more.
const HELD_MOVED_M: f32 = 0.5;
/// A stuck within this of a window that [`UnstickTuning::unknown_meant_needs_keys`]
/// let go, at the same spot, is counted as one it may have wrongly let go, ms.
const ENDED_THEN_STUCK_MS: u32 = 10_000;
/// The progress watch ([`Stuck::no_progress`]): the distance along its route a walking body must gain within the window, metres.
/// A walk of the window (6 s) is 20 m, a crouched one 15 m; a loop round a post gains none.
const PROGRESS_M: f32 = 1.5;
/// … and the route it is still short of its end by at least this, metres (a body at the end of its route holds keys and gains none).
const PROGRESS_END_M: f32 = 1.5;
/// … and only a body this near its route counts (off it, the motor's own replan acts), metres.
pub(super) const PROGRESS_OFF_M: f32 = 3.0;
/// … the leg kept clear of is the point this far ahead of where the body got to along the route, metres.
pub(super) const PROGRESS_LEG_M: f32 = 1.0;
/// A world this long after the one before it, ms, is noted with the gap: a note after it (a stuck body, a body off
/// its reckoning) may come of the worlds that did not reach the bot, not of the bot. The longest gap between two
/// uploads of the J0 matches' healthy streams was 2.85 s; one missed regular world is 4 s.
pub(super) const FIX_GAP_MS: u32 = 3_000;
/// The keys a bot stands still of when it is blind (`UnstickTuning::blind_stop_ms`).
pub(super) const BLIND_KEYS: u32 = HELD_KEYS | key::SPRINT;
/// A world after a blind stop that shows the body this near its reckoning, metres, shows the stop was needless.
#[cfg(test)]
pub(super) const BLIND_NEEDLESS_M: f32 = 1.0;
/// A stuck spot this near an earlier one is the same spot, metres.
const SPOT_M: f32 = 2.0;
/// … if the earlier one was within this, ms.
const AGAIN_MS: u32 = 20_000;
/// A spot this far over or under a point is on another floor, not near it,
/// metres. GUESS: over a storey's step of the grid's walk (0.6 m) and a
/// ramp's rise within [`SPOT_M`], under a walkway's height over the floor
/// under it (the falls off a route in a bench came down 2.5 m at the
/// median, a third of them less than 1.5 m).
const SPOT_HEIGHT_M: f32 = 2.0;
/// A spot is avoided this long, ms.
const SPOT_KEPT_MS: u32 = 45_000;
/// A spot is avoided once it caught the body this many times.
const AVOID_AFTER: u32 = 2;
/// A route passing this near a kept spot is not taken (its first metres,
/// where the body is now, are not looked at), metres.
#[cfg(test)]
const ROUTE_CLEAR_M: f32 = 1.2;
#[cfg(test)]
const ROUTE_FROM_M: f32 = SPOT_M + 0.5;
/// A team spot is kept clear of once its bots were caught there this many
/// times, whichever bots ([`TeamSpots`]). GUESS: as a bot's own
/// ([`AVOID_AFTER`]).
const TEAM_AVOID_AFTER: u32 = 2;
/// The spots a team keeps at most; the least lately hit go first. GUESS:
/// the Cologne match had 9 spots hit twice or more; a route's check costs
/// a test a spot a floor.
const TEAM_SPOTS_MAX: usize = 64;
/// A team spot this near the goal is not kept clear of: a block at a
/// container's put-in stand or a battery's take stand never shuts the goal,
/// metres. GUESS: past [`SPOT_M`] and a use's 2 m reach.
const GOAL_FREE_M: f32 = 3.0;
/// A way round the spots is taken when it is at most this many times the
/// way through them…
const ROUND_FACTOR: f32 = 1.5;
/// … plus this, metres; else the bot goes through. GUESS: on Cologne's
/// grid the way to team 0's container round its pit's stair edge was 0.1-2.7
/// m longer; a way round a whole building is not worth a spot.
const ROUND_EXTRA_M: f32 = 10.0;
/// A second way out of the same zones within this, toward the same goal,
/// gives that goal up ([`Stuck::zone_escape`]), ms. GUESS: two of
/// level_03's electric pairs' on spans (6 s on, 6 s off) and the walk back.
pub(super) const ZONE_AGAIN_MS: u32 = 30_000;
/// The goals of two ways out are the same within this, metres (a goal that
/// moved less is planned to again, `mod.rs` `REPLAN_MOVED_M`).
const ZONE_GOAL_M: f32 = 2.0;
/// A held route is looked over for the zones ahead at most this often, ms
/// (`Tactics::route_shut_ahead`). GUESS: a tenth of a zone's on or off span;
/// a route dropped there is searched again at once.
pub(super) const ZONE_CHECK_MS: u32 = 500;
/// A way out of a zone a bot with no goal walks is kept this long, ms,
/// before it is looked for again. GUESS: a few metres at a walk.
pub(super) const ZONE_OUT_KEPT_MS: u32 = 2_000;

/// The ladder's catches at one spot that are nothing left to try ([`Stuck::hopeless`]): BackOff and Sidestep, then three
/// GiveUps; [NV1] since the hop, BackOff, Sidestep, Hop and two GiveUps (the hop takes the first GiveUp's place, so the
/// road to hopeless is no longer).
const HOPELESS_TIMES: u32 = 5;
/// [NV1] How far along a hop's way [`hop_lands`] looks for floors, metres: the escapes' reach ([`ESCAPE_REACH`]), the
/// way a back-diagonal unstick jump carried a body (A265).
pub(super) const HOP_REACH_M: f32 = ESCAPE_REACH;
/// [NV1] A floor this near a point of a hop's way, across, metres, stands under it: `Tactics::floor_free_step`'s.
const HOP_FLOOR_NEAR_M: f32 = 0.3;
/// [NV1] The hop faces its way within this, radians, before it jumps: the landing band's half-width ([`HOP_FLOOR_NEAR_M`]) at
/// the hop's reach ([`HOP_REACH_M`]), about 8.6 deg.
pub(super) const HOP_FACE_RAD: f32 = HOP_FLOOR_NEAR_M / HOP_REACH_M;
/// [NV1] The hop's turn is given at most this many ticks (2 s), whatever its angle and the bot's turn limits.
pub(super) const HOP_TURN_CAP_TICKS: u32 = 40;

/// [NV1] The ticks a hop's turn is given: the bot's own turn for its angle from rest (`Motor::turn_ticks`) and half as much again
/// and two ticks (the view may be turning another way at the arm, or the body still in the air), at most [`HOP_TURN_CAP_TICKS`].
pub(super) fn hop_turn_budget(turn_ticks: u32) -> u32 {
    (turn_ticks + turn_ticks / 2 + 2).min(HOP_TURN_CAP_TICKS)
}
/// A fall of this much or more, metres (a landing at 10.8 m/s: the first that hurts a leg), leaves the body unable to
/// move for [`FALL_LOCK_MS`]: in the J0 worlds the bodies that landed from 6.2-6.9 m stood 6.5-8.0 s at speed 0 with
/// the walk keys held and the stuck unsticking keys too (match 2a2e5b76 bots 5 and 11 at the foot of the g2 ledge,
/// 8.0 and 8.5 s; 12939af6 bot 3, 7.6 s), then walked on; the falls of 5.2 m and less stood 0-2 s.
pub(super) const HARD_FALL_M: f32 = 6.0;
/// The lock of a hard fall, ms (a broken leg is 8 s, `motor::Hurt`).
const FALL_LOCK_MS: u32 = 8_500;
/// The heights of the worlds are kept this long to see a fall, ms; the newest one is kept for [`FIX_GAP_MS`] whatever
/// the window (a world a second apart leaves one height, one every 2 s at the live cadence none: the fall is between
/// two worlds, not inside a window).
const FALL_WINDOW_MS: u32 = 2_000;

/// [NV1] A hop that got the body off the spot it was caught at ([`Stuck::seen`]): how long after the hop the world came, and how
/// far off the spot that world showed the body, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HopFreed {
    pub(super) after_ms: u32,
    pub(super) moved_m: f32,
}

/// A bot with nothing left to try (`Stuck::hopeless`): since when, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hopeless {
    pub(super) since: u32,
    pub(super) why: HopelessWhy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum HopelessWhy {
    /// Every exit of its pocket tried (`escape.rs`).
    Pocket,
    /// [shut pocket] In a pocket proven shut, which its escape gave up on at once (`escape::Trapped::shut`): no way out at all.
    ShutPocket(mapdata::PocketId),
    /// Caught again and again at this spot.
    Ladder(Vec3),
    /// A player alone that is stuck beyond doubt ([`Nowhere`]).
    Nowhere,
}

/// What a stuck bot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Recovery {
    BackOff,
    Sidestep,
    /// [NV1] The third catch at a spot: a turn to the first way that lands ([`hop_way`]) and a jump straight forward along it
    /// ([`HOP_KEYS`]), and the route planned again; with none, the escape keys as at [`Self::GiveUp`].
    Hop,
    GiveUp,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Stuck {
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
    pub(super) zone_checked: u32,
    /// The way out of a zone it walks with no goal of its own: where to,
    /// and till when it is kept ([`ZONE_OUT_KEPT_MS`]).
    pub(super) zone_out: Option<(Vec3, u32)>,
    /// Its escape from the pocket it is in (`escape.rs`).
    pub(super) escape: Option<super::escape::Escape>,
    /// The landings it gave up, and till when every search of this body keeps off them: of the jumps the motor gave up
    /// (`motor::JUMP_TRIES`, [`JUMP_SHUT_MS`]) and of the drops it was held at the top of ([`Self::failed_drop`]).
    shut_landings: Vec<Shut>,
    /// [held fail-fast] The spots its walk was held at and failed fast ([`Self::held_walk`]): (where, last time, times).
    held_spots: Vec<(Vec3, u32, u32)>,
    /// [held fail-fast] The walk steps it was held at, shut to its searches one way ([`WalkShut`], [`Self::held_walk`], [`Self::shut_walk_on_give_up`]).
    walk_shuts: Vec<WalkShut>,
    /// The drops that caught it on the way down and those beside them, floor to floor, and till when its searches keep off each
    /// ([`Self::caught_on_drop`]).
    shut_drops: Vec<((mapdata::NodeId, mapdata::NodeId), u32)>,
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
    /// The links it failed last and when, for [`Nowhere`] alone.
    fails: Vec<(u32, super::dead_links::FailedLink)>,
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

#[derive(Clone, Debug)]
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
    /// [slid step] The floors its route went on to at the catches of this run, and at how many ([`Stuck::caught_before`]).
    before: Vec<(mapdata::NodeId, u32)>,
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
        Self { at, first: time, last: time, times, mark, stay: Stay::Still, kept_gap_ms: None, hop: None, before: Vec::new() }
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
pub(super) enum Mark {
    Unmarked,
    Marked(Option<Caught>),
}

/// [ladder after a fall] The stucks that caught a body at a marked spot after its last mark: the first one's time, how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Caught {
    pub(super) first: u32,
    pub(super) times: u32,
}

/// [self-kill facts] A stuck spot as the log tells it ([`Stuck::spot_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpotWord {
    pub(super) first: u32,
    pub(super) times: u32,
    pub(super) mark: Mark,
}

impl Stuck {
    /// A world showed the body at `feet`: if it is [`HARD_FALL_M`] or more under the heights the worlds of the window
    /// showed (or under the newest one before it, up to [`FIX_GAP_MS`] old), it fell that far since: the body is locked
    /// for [`FALL_LOCK_MS`] ([`Self::walking`] says nothing meanwhile). The first world to show the fall locks, in the air
    /// or landed (a body in the air lands within a second, inside the lock). `on`: the switch (`think.fall_lock`); off,
    /// nothing is kept.
    pub(super) fn track_fall(&mut self, time: u32, feet: Vec3, on: bool) {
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
    pub(super) fn forget_heights(&mut self) {
        self.heights.clear();
    }

    /// It stopped walking (a new route, a pause, a death): the next world
    /// starts the watch again.
    pub(super) fn reset(&mut self) {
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
    #[allow(clippy::too_many_arguments, reason = "one world's look at the walk, from one caller")]
    pub(super) fn no_progress(&mut self, time: u32, s: f32, keys: u32, goal: Vec3, length: f32, window_ms: u32, leg: Vec3) -> bool {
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
    fn walking(
        &mut self,
        time: u32,
        feet: Vec3,
        meant: Option<f32>,
        keys: u32,
    ) -> Option<(Recovery, bool)> {
        self.walking_in(time, feet, meant, None, keys, &crate::v026g::bots::tuning::Tuning::all_off().unstick)
    }

    /// [`Self::walking`] under `rule`.
    pub(super) fn walking_in(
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
    pub(super) fn take_give_up(&mut self) -> Option<(u32, Vec3)> {
        self.give_up_untold.take()
    }

    /// [self-kill facts] The stuck spot at `feet` (the one [`Self::hopeless`]'s ladder reads, the latest): when it first caught
    /// the body in this run, how often, and whether a fall or a failed jump or drop marked it, with its catches since the last
    /// mark (a marked spot's ladder counts those only).
    pub(super) fn spot_at(&self, feet: Vec3) -> Option<SpotWord> {
        self.spots
            .iter()
            .filter(|spot| near(spot.at, feet))
            .max_by_key(|spot| spot.last)
            .map(|spot| SpotWord { first: spot.first, times: spot.times, mark: spot.mark })
    }

    /// For a note of a stuck body the reckoned watch told of: how far its keys meant to move it over the window, as
    /// [`UnstickTuning::window`] judges it (none: not known, taken as walking).
    pub(super) fn meant_checked(&self) -> Option<f32> {
        self.meant_checked
    }

    /// The bench's: the first world of the last window the reckoned watch checked (time, feet).
    #[cfg(test)]
    pub(super) fn checked_from(&self) -> Option<(u32, Vec3)> {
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
    #[cfg(test)]
    fn escape(&self, side: u32, other: u32) -> u32 {
        self.escapes(side, other)[0]
    }

    /// [`Self::escape`]'s keys first, then the others in their turn: for a
    /// way that does not step into a zone (`Tactics::zone_free_step`).
    pub(super) fn escapes(&self, side: u32, other: u32) -> [u32; 4] {
        let order = [side, key::BACK | side, key::BACK | other, other];
        std::array::from_fn(|k| order[(self.last_times as usize + k) % 4])
    }

    /// [NV1] A hop made at `time` from the spot at `feet` it was just caught at: the next world that shows the body off the spot
    /// says the hop freed it ([`Self::seen`]), unless a catch there comes first.
    pub(super) fn hopped(&mut self, time: u32, feet: Vec3) {
        if let Some(spot) = self.spots.iter_mut().filter(|spot| near(spot.at, feet)).max_by_key(|spot| spot.last) {
            spot.hop = Some(time);
        }
        #[cfg(test)]
        ladder::count(ladder::HOPS);
    }

    /// [NV2] A world showed the body at `feet` at `time` (every world of the life, a route or none): each spot it is off since
    /// that spot's last catch is left ([`Spot::runs_on`]). [NV1] A spot left with a hop of its own not yet judged is the hop's
    /// work: how long after it, and how far off, once.
    pub(super) fn seen(&mut self, time: u32, feet: Vec3) -> Option<HopFreed> {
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
    pub(super) fn hopeless_note(&self, time: u32, feet: Vec3) -> String {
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
    /// up for a while (`Bot::no_ways`) for the play to choose again. A
    /// zone the body left is not held as on meanwhile: the Cologne anomaly
    /// bench's 15 s memory shut the only way's open windows (run 8: 11
    /// back-outs, 79.5 s to the goal against 41.7 s).
    pub(super) fn zone_escape(&mut self, time: u32, set: ZoneSet, goal: Vec3) -> bool {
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
    pub(super) fn zone_on(&mut self, set: ZoneSet) {
        for escape in self.zone_escapes.iter_mut().filter(|e| e.0 != set) {
            escape.3 = true;
        }
    }

    /// [held link] Whether the catch at `time` at `feet` is the [`HOPELESS_TIMES`]th or a later one at its spot
    /// ([`Self::hopeless_note`]'s count).
    fn hopeless_here(&self, time: u32, feet: Vec3) -> bool {
        self.spots
            .iter()
            .any(|spot| spot.last == time && near(spot.at, feet) && spot.counted().is_some_and(|(_, times)| times >= HOPELESS_TIMES))
    }

    /// A fall off its route from `at` (the route's floor it fell from,
    /// [`Route::fell_from`]): the spot there is avoided from the first
    /// fall (where it is the only way, the bot takes it anyway), and is the
    /// same spot while it is kept (a way back up to it takes a while).
    pub(super) fn fell(&mut self, time: u32, at: Vec3) {
        self.told.push((at, true));
        self.spots.retain(|spot| spot.last + SPOT_KEPT_MS > time);
        match self.spots.iter_mut().find(|spot| near(spot.at, at)) {
            Some(spot) => {
                spot.last = time;
                spot.times += 1;
                // [ladder after a fall] Each genuine route fall starts its catches again: only the stucks after the last fall count.
                spot.mark = Mark::Marked(None);
                spot.before.clear();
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
    pub(super) fn hopeless(&self, now: u32, life_from: u32) -> Option<Hopeless> {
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

    /// Its stucks and falls since the team last heard, for [`TeamSpots::learn`].
    pub(super) fn tell(&mut self) -> Vec<(Vec3, bool)> {
        std::mem::take(&mut self.told)
    }

    /// The team's spots to keep clear of ([`TeamSpots::avoided`]).
    pub(super) fn share(&mut self, team: Vec<Vec3>) {
        self.team = team;
    }

    /// The spots to keep clear of at `time` on the way to `goal`: its own
    /// ([`Self::avoided`]) and the team's, but those within [`GOAL_FREE_M`]
    /// of the goal.
    pub(super) fn avoided_for(&self, time: u32, goal: Vec3) -> impl Iterator<Item = Vec3> + '_ {
        self.avoided(time)
            .chain(self.team.iter().copied().filter(move |spot| {
                !(spot.distance_xz(goal) < GOAL_FREE_M && (spot.y - goal.y).abs() < SPOT_HEIGHT_M)
            }))
    }

    /// The spots to keep clear of at `time`.
    pub(super) fn avoided(&self, time: u32) -> impl Iterator<Item = Vec3> + '_ {
        self.spots
            .iter()
            .filter(move |spot| {
                (spot.fell() || spot.times >= AVOID_AFTER) && spot.last + SPOT_KEPT_MS > time
            })
            .map(|spot| spot.at)
    }

    /// Whether `point` is near a spot to keep clear of.
    #[cfg(test)]
    fn near_spot(&self, time: u32, point: Vec3) -> bool {
        self.avoided(time).any(|spot| near(spot, point))
    }

    /// Whether a route keeps clear of the spots (past its first metres).
    #[cfg(test)]
    fn clear(&self, time: u32, route: &Route) -> bool {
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
pub(super) const ESCAPE_REACH: f32 = 2.0;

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
pub(super) fn unstick_keys(recovery: Recovery, ledge: bool, escape: u32, hop_lands: bool) -> u32 {
    match (recovery, ledge, hop_lands) {
        (Recovery::BackOff | Recovery::Sidestep, true, _) => key::FORWARD | key::JUMP,
        (Recovery::Hop, _, true) => HOP_KEYS | key::JUMP,
        (_, _, true) if escape == 0 => HOP_KEYS | key::JUMP,
        (Recovery::BackOff | Recovery::Sidestep | Recovery::Hop | Recovery::GiveUp, _, _) => escape,
    }
}

/// [NV1] The yaws a hop is tried along from a body facing `yaw`, by the turn each takes: straight on, then 45, 90 and 135 deg
/// to each side, then about. The body turns to the one it takes and jumps forward along it ([`HOP_KEYS`]).
fn hop_yaws(yaw: f32) -> [f32; 8] {
    [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0].map(|k| super::kin::wrap(yaw + k * std::f32::consts::FRAC_PI_4))
}

/// [NV1] The hop's way from `feet` for a body facing `yaw`: the first of [`hop_yaws`] whose forward flight [`hop_lands`] and
/// whose way (flat, unit) `clear` passes (no zone on it).
pub(super) fn hop_way(grid: &mapdata::WalkGrid, feet: Vec3, yaw: f32, clear: impl Fn(Vec3) -> bool) -> Option<f32> {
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
pub(super) const HOP_KEYS: u32 = key::FORWARD;

/// [NV1] Whether a hop from `feet` along the flat direction `way` (a unit vector, [`hop_way`]) lands on floor the grid
/// knows, as [`Tactics::floor_free_step`](super::tactics::Tactics::floor_free_step) tests a walk's way, with the standing jump's
/// reach: every half metre up to [`HOP_REACH_M`] a floor a body stands on within [`HOP_FLOOR_NEAR_M`] across, no more than a lip's
/// drop ([`mapdata::grid::LIP_DROP_M`]) under the feet and no more than the standing jump's top
/// ([`mapdata::grid::STANDING_JUMP_M`]) over them (at the first, half a metre out, no more than the walk's step: the take-off);
/// a point after the first with a floor over that but under a standing body's
/// height over the feet is a face the hop stops at, so the way is not looked at past it. A point with no such floor (only
/// lower ones, or a deck a body stands under) is an edge: no hop (a hop off a lip is a fall the ladder never takes).
pub(super) fn hop_lands(grid: &mapdata::WalkGrid, feet: Vec3, way: Vec3) -> bool {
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

/// Whether `point` is near the spot `spot`: within [`SPOT_M`] across and
/// [`SPOT_HEIGHT_M`] up or down.
pub(super) fn near(spot: Vec3, point: Vec3) -> bool {
    spot.distance_xz(point) < SPOT_M && (spot.y - point.y).abs() < SPOT_HEIGHT_M
}

/// Whether a way round the spots (`round`, of `round_m`) may be longer than
/// [`ROUND_FACTOR`] × the way through plus [`ROUND_EXTRA_M`]: only then is
/// the way through searched to compare ([`worth_round`]); the way through
/// is no shorter than the straight line from `from` to `to`.
pub(super) fn may_be_long(round_m: f32, from: Vec3, to: Vec3) -> bool {
    round_m > (to - from).length() * ROUND_FACTOR + ROUND_EXTRA_M
}

/// Whether the way round the spots (`round_m`) is worth it against the way
/// through them (`through_m`).
pub(super) fn worth_round(round_m: f32, through_m: f32) -> bool {
    round_m <= through_m * ROUND_FACTOR + ROUND_EXTRA_M
}

/// A team's spots ([`Stuck`]'s, told to it at its commander's ticks): kept
/// for the match.
#[derive(Clone, Debug, Default)]
pub(super) struct TeamSpots {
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
    pub(super) fn learn(&mut self, time: u32, told: &[(Vec3, bool)]) {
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
    pub(super) fn avoided(&self) -> Vec<Vec3> {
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
pub(super) enum SelfKill {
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
pub(super) struct Facts {
    pub(super) now: u32,
    /// Nothing left to try since, and what ([`Stuck::hopeless`]).
    pub(super) hopeless: Option<Hopeless>,
    /// Since the bot last sensed an enemy or took a hit, ms (`u32::MAX`:
    /// not in this life).
    pub(super) quiet_ms: u32,
    /// Since it last took a hit, ms (`u32::MAX`: not in this life): [`UnstickTuning::suicide_loud`]'s fight test.
    pub(super) hit_quiet_ms: u32,
    /// The life's and the match's age, ms.
    pub(super) life_ms: u32,
    pub(super) match_ms: u32,
    /// Whether it carries a battery or an artefact (it would drop it where
    /// it dies, in the pocket).
    pub(super) carrying: bool,
    /// Its team's tickets in Team Deathmatch (a suicide costs one).
    pub(super) tickets: Option<u32>,
    /// Whether its side's dead come back now (`ObjectiveMap::may_respawn`): else a self-kill is its last act of the round or the match.
    pub(super) comes_back: bool,
    /// Since its last self-kill (any life), ms.
    pub(super) since_last_ms: Option<u32>,
    /// Self-kills its team made in the last minute.
    pub(super) team_last_minute: u32,
}

/// What the transition asks the bot to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelfKillAct {
    /// Send the suicide bit; `again`: the second time in the life (the
    /// first one's death was not shown).
    Send { again: bool },
}

/// [self-kill facts] The first rule of [`Facts::allowed`] that holds a self-kill back, in the order the rules are read (for the
/// log: `think.rs` `self_kill` writes it at each [`Recovery::GiveUp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelfKillRefusal {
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
    /// Its side's dead do not come back.
    NoReturn,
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
    pub(super) fn refusal(&self, rule: &UnstickTuning, again: bool) -> Option<SelfKillRefusal> {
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
        // A player alone stuck beyond doubt: [`Nowhere`]'s own clock ran, with no fight in it.
        let nowhere = self.hopeless.is_some_and(|h| h.why == HopelessWhy::Nowhere);
        let after = if nowhere { 0 } else { shut.unwrap_or(after) };
        // The quiet rule, or [A302] its waiver for a bot hopeless that much longer that no hit has come to lately.
        let loud = rule
            .suicide_loud
            .is_some_and(|loud| hopeless_ms >= after.saturating_add(loud.after_ms) && self.hit_quiet_ms >= loud.hit_quiet_ms);
        if hopeless_ms < after {
            Some(SelfKillRefusal::HopelessShort)
        } else if shut.is_none() && !nowhere && !(self.quiet_ms >= rule.suicide_quiet_ms || loud) {
            Some(SelfKillRefusal::Fight)
        } else if self.carrying {
            Some(SelfKillRefusal::Carrying)
        } else if self.life_ms < rule.suicide_life_ms {
            Some(SelfKillRefusal::LifeYoung)
        } else if shut.is_none() && self.match_ms < rule.suicide_match_ms {
            Some(SelfKillRefusal::MatchYoung)
        } else if self.tickets.is_some_and(|t| t <= rule.suicide_min_tickets) {
            Some(SelfKillRefusal::Tickets)
        } else if !self.comes_back {
            Some(SelfKillRefusal::NoReturn)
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
pub(super) fn self_kill_step(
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
#[cfg(test)]
pub(super) fn without_evidence(text: &str) -> &str {
    [" [meant ", " [fix gap ", " [beside ", " [route "]
        .iter()
        .filter_map(|tag| text.find(tag))
        .min()
        .map_or(text, |at| &text[..at])
}

/// The note of how far a stuck body's keys meant to move it, when the reckoned watch told (not the held keys alone).
pub(super) fn meant_note(by_keys: bool, meant: Option<f32>) -> String {
    if by_keys {
        return String::new();
    }
    meant.map_or_else(|| " [meant unknown]".to_owned(), |m| format!(" [meant {m:.1} m]"))
}

/// A body this near a stuck one, metres, is beside it: enemy bodies block each other in the game (the J0 matches'
/// enemies head-on on one route line, or at one start); friends pass through each other.
pub(super) const BESIDE_M: f32 = 1.2;

/// The note of the body beside a stuck one, if one is within [`BESIDE_M`].
pub(super) fn beside_note(beside: Option<super::view::Beside>) -> String {
    beside.filter(|b| b.distance_m <= BESIDE_M).map_or_else(String::new, |b| {
        format!(" [beside {} place {}, {:.1} m]", if b.enemy { "enemy" } else { "friend" }, b.place, b.distance_m)
    })
}

/// The note of where a stuck body was steering (A81 item 2: Chemical Plant's back and forth, where the bot
/// let go of its keys by its own decision): the route's leg and its next waypoint, how far the body's heading is
/// from it in degrees (positive to the left), and how many spots the bot keeps clear of. `[route none]` without a
/// route. For the reader of the log; a decision never reads it.
pub(super) fn route_note(route: Option<&Route>, feet: Vec3, yaw: Option<f32>, kept: usize) -> String {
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
pub(super) fn gap_note(gap: Option<u32>) -> String {
    gap.filter(|&gap| gap >= FIX_GAP_MS)
        .map_or_else(String::new, |gap| format!(" [fix gap {gap} ms]"))
}

/// The bench's counts of the windows [`UnstickTuning::unknown_meant_needs_keys`] let go (the activity), and of
/// the stucks at the same spot within [`ENDED_THEN_STUCK_MS`] after one (the harm).
#[cfg(not(test))]
mod unknown_meant {
    pub(super) fn count(_kind: usize) {}
}

#[cfg(test)]
pub(super) mod unknown_meant {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(super) fn count(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// A crew's memory of bad ground (`side_states::CrewState::ground`): the map's flaws its bots found, which no side keeps secret.
#[derive(Default)]
pub(super) struct CrewGround {
    /// Goals a bot of the crew proved no way to, and until when the crew's plays leave them
    /// (`TEAM_NO_WAY_KEEP_MS`).
    pub(super) no_ways: super::unreachable::TeamNoWays,
    /// Where its bots got stuck or fell, for the match ([`TeamSpots`]).
    pub(super) spots: TeamSpots,
    /// When its bots killed themselves in the last minute (`SelfKill`).
    pub(super) self_kills: Vec<u32>,
}

#[cfg(test)]
mod tests;
