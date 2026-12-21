//! The team's camper trap jobs: a trap on the way in of a place an enemy holds ([`camper_tick`]).

use mapdata::Vec3;

use super::super::Bot;
use super::super::plays::PlayKind;
use super::super::side::Side;
use super::super::tuning::TrapTuning;
use super::habit::urgent;
#[cfg(test)]
use super::counts::camper;

/// [bot traps] Why a held place gets no way-in point ([`way_in_ask`]): the camper job's note says it, the bench counts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoWayIn {
    /// The place (or his home) on no floor (`path::goal_floor`).
    NoFloor,
    /// No way from his spawn even with every zone off ([`super::tactics::WayTo::Never`]): a shut pocket, a floor no planned link
    /// enters, one past a ledge only dropped from. No search asked.
    Never,
    /// A way only across zones on all match ([`super::tactics::WayTo::CrossingOnly`]): his place on or behind one. No search asked.
    BehindFixedZone,
    /// The regions give a way, the search with the zones that switch off found none.
    NoRoute,
    /// His way of `way_m` metres is shorter than `near_m`.
    TooShort { way_m: f32 },
    /// Every point on his way of `way_m` metres was in a spawn area, or in his sight (`in_spawn` of them in a spawn area).
    AllRefused { way_m: f32, points: usize, in_spawn: usize },
}

impl NoWayIn {
    /// The camper job's note's words.
    pub(super) fn words(&self) -> String {
        match *self {
            Self::NoFloor => "held place on no floor".to_string(),
            Self::Never => "no planned way to his place from his spawn (a pocket, or a floor no link enters)".to_string(),
            Self::BehindFixedZone => "his place is on or behind a zone on all match".to_string(),
            Self::NoRoute => "no way to his place with the zones that switch off".to_string(),
            Self::TooShort { way_m } => format!("way of {way_m:.0} m, shorter than the nearest point"),
            Self::AllRefused { way_m, points, in_spawn } if in_spawn == points => {
                format!("way of {way_m:.0} m, every point in a spawn area")
            }
            Self::AllRefused { way_m, in_spawn: 0, .. } => format!("way of {way_m:.0} m, every point in his sight"),
            Self::AllRefused { way_m, points, in_spawn } => {
                format!("way of {way_m:.0} m, every point in his sight ({} of {points}) or a spawn area ({in_spawn})", points - in_spawn)
            }
        }
    }

    /// [`camper`]'s count of it (test builds).
    #[cfg(test)]
    fn count_kind(&self) -> usize {
        match *self {
            Self::NoFloor => camper::NO_FLOOR,
            Self::Never | Self::BehindFixedZone | Self::NoRoute => camper::NO_ROUTE,
            Self::TooShort { .. } => camper::TOO_SHORT,
            Self::AllRefused { points, in_spawn, .. } if in_spawn == points => camper::IN_SPAWN,
            Self::AllRefused { .. } => camper::ALL_SEEN,
        }
    }
}

/// [A318, fx-gear-2; A324; bot traps] The way back to a held `spot` from `home` (a floor of his side's spawns), as a body walks it
/// at a time not known yet ([`super::tactics::Tactics::route_all_match`]: the zones that switch off, those on all match shut).
/// Asked only where a way may be ([`super::tactics::Tactics::reach`] from home, side none as anyone walks it): a place no way
/// leads to is told at once, with no search. One whole search ([`approach_way_ask`] with no bound on its floors).
pub fn approach_way(
    tactics: &super::super::tactics::Tactics,
    home: Vec3,
    spot: Vec3,
) -> Result<super::super::path::Route, NoWayIn> {
    let mut iters = usize::MAX;
    // An ask with no bound on its floors ends its search.
    approach_way_ask(tactics, home, spot, 0, &mut iters).map_or(Err(NoWayIn::NoRoute), |(way, _)| way)
}

/// [sliced way-in] A camper ask's answer once its search ended: the answer, and the asks and floors the search took (none when
/// the regions answered with no search).
type Answered<T> = (Result<T, NoWayIn>, Option<(u32, usize)>);

/// [sliced way-in] [`approach_way`] with at most `iters` floors of its search popped
/// ([`super::tactics::Tactics::route_all_match_ask`], kept for team `owner`): none while the search goes on (it is kept for the
/// next ask) or waits for a free slot; else the answer.
fn approach_way_ask(
    tactics: &super::super::tactics::Tactics,
    home: Vec3,
    spot: Vec3,
    owner: u8,
    iters: &mut usize,
) -> Option<Answered<super::super::path::Route>> {
    use super::super::tactics::{AllMatchAsk, WayTo};
    let grid = &tactics.world.grid;
    let (Some(from), Some(to)) = (super::super::path::goal_floor(grid, home), super::super::path::goal_floor(grid, spot)) else {
        return Some((Err(NoWayIn::NoFloor), None));
    };
    match tactics.reach(from, None, false).way(to) {
        WayTo::Never => return Some((Err(NoWayIn::Never), None)),
        WayTo::CrossingOnly => return Some((Err(NoWayIn::BehindFixedZone), None)),
        WayTo::Plain => {}
    }
    match tactics.route_all_match_ask(from, to, None, owner, iters) {
        AllMatchAsk::Ended {
            route,
            asks,
            popped,
        } => Some((route.ok_or(NoWayIn::NoRoute), Some((asks, popped)))),
        AllMatchAsk::Pending => None,
        AllMatchAsk::Waiting => {
            #[cfg(test)]
            camper::count(Side::of_byte(owner), camper::WAY_IN_WAITED);
            None
        }
    }
}

/// [sliced way-in] The floors a way-in search from `home` to `spot` runs between ([`approach_way_ask`]'s ends), to say which
/// searches under way a pass still wants ([`super::tactics::Tactics::route_all_match_keep`]).
fn way_in_ends(tactics: &super::super::tactics::Tactics, home: Vec3, spot: Vec3) -> Option<(mapdata::NodeId, mapdata::NodeId)> {
    let grid = &tactics.world.grid;
    Some((super::super::path::goal_floor(grid, home)?, super::super::path::goal_floor(grid, spot)?))
}

/// On `route`, one point every `step_m` from `near_m` to `far_m` before its end, nearest first.
fn points_before_end(route: &super::super::path::Route, j: &super::super::tuning::CamperJob) -> Vec<Vec3> {
    let length = route.length();
    let mut points = Vec::new();
    let mut back = j.near_m;
    while back <= j.far_m && back < length {
        points.push(route.point_at(length - back));
        back += j.step_m;
    }
    points
}

/// [A318, fx-gear-2; A324] The way back to a held `spot` from `home` ([`approach_way`]), and on it one point every `step_m` from
/// `near_m` to `far_m` before the spot, nearest first. None when either end has no floor or no way joins them.
pub fn approach_points(tactics: &super::super::tactics::Tactics, home: Vec3, spot: Vec3, j: &super::super::tuning::CamperJob) -> Vec<Vec3> {
    approach_way(tactics, home, spot).map_or(Vec::new(), |route| points_before_end(&route, j))
}

/// [A324] The way-in point of a place `held`: the first point of his way there from `home`, `near_m`..`far_m` before it, out of
/// his sight both ways for a placer crouched there ([`out_of_his_sight`]: the `TrapSpot` play stays on it crouched), and in no
/// side's spawn area (his side's has no way for the walk, the team's own is no place for a trap). Else why there is none.
/// [sliced way-in] At most `iters` floors of its search popped ([`approach_way_ask`], kept for team `owner`): none while the
/// search goes on; else the answer.
fn way_in_ask(
    tactics: &super::super::tactics::Tactics,
    home: Vec3,
    held: Vec3,
    j: &super::super::tuning::CamperJob,
    owner: u8,
    iters: &mut usize,
) -> Option<Answered<Vec3>> {
    let (way, searched) = approach_way_ask(tactics, home, held, owner, iters)?;
    Some((
        way.and_then(|route| way_in_on(tactics, &route, held, j)),
        searched,
    ))
}

/// [`way_in_ask`]'s point on `route`, the way to the place `held`.
fn way_in_on(
    tactics: &super::super::tactics::Tactics,
    route: &super::super::path::Route,
    held: Vec3,
    j: &super::super::tuning::CamperJob,
) -> Result<Vec3, NoWayIn> {
    let way_m = route.length();
    let points = points_before_end(route, j);
    if points.is_empty() {
        return Err(NoWayIn::TooShort { way_m });
    }
    let mut in_spawn = 0;
    for &p in &points {
        if tactics.in_spawn_area(p, None) {
            in_spawn += 1;
        } else if out_of_his_sight(&tactics.world.sight, held, p) {
            return Ok(p);
        }
    }
    Err(NoWayIn::AllRefused { way_m, points: points.len(), in_spawn })
}

/// The eye over the feet of a body moving crouched (`view::eye_height`: any speed over the still class's).
fn crouched_moving_eye(feet: Vec3) -> Vec3 {
    feet + Vec3::new(0.0, super::super::view::eye_height(true, f32::MAX, 0.0), 0.0)
}

/// [A324] Whether a bot crouched at `feet` and a man standing on `held` cannot see each other, as a bot's sight looks (any of
/// the parts of `aimpoint::Part::SIGHT_ORDER`, `sense.rs`), both ways: no part of the crouched bot shows from his eye
/// (`lane_ahead::camper_eye`, a held spot's), and no part of him shows from the bot's crouched moving eye (`view::eye_height`:
/// 1.14 m, the higher of the crouched eyes; the still one 1.04 m). On the bullet mesh, without smoke.
pub(super) fn out_of_his_sight(sight: &mapdata::RayTree, held: Vec3, feet: Vec3) -> bool {
    let his_eye = super::super::lane_ahead::camper_eye(held);
    !super::super::aimpoint::body_shows(sight, his_eye, feet, true) && !super::super::aimpoint::body_shows(sight, crouched_moving_eye(feet), held, false)
}

/// [A324] Whether crouching hides a bot at `feet` from a man on `held`: standing, some part of it shows from his eye; crouched,
/// they cannot see each other ([`out_of_his_sight`]).
pub fn hidden_by_crouching(sight: &mapdata::RayTree, held: Vec3, feet: Vec3) -> bool {
    super::super::aimpoint::body_shows(sight, super::super::lane_ahead::camper_eye(held), feet, false) && out_of_his_sight(sight, held, feet)
}

/// [#2081] A sent bot runs the job's play from its first thinks: two at `ThinkTuning::think_ms`'s upper 400 ms and one commander
/// tick (`ThinkTuning::commander_ms`, 500 ms), ms.
pub(super) const LEFT_PLAY_GRACE_MS: u32 = 1_300;

/// [A324] The team's camper trap jobs at a commander tick (`TrapTuning::camper_job`): a trap on the way in of a place an enemy
/// holds: of 91 human traps at an enemy's killing hold in the live traps record, the 8 on his way in caught him 3 times, the 83
/// others never (small n; `docs/notes/bear_traps.md`, "Human traps at a holder's place"). The places:
/// - `sources`: the held spots its K2 jobs run on and the men it holds off from at a loose battery (`take.clear_first`), wanted
///   while that lasts;
///
/// The point is the first of his way from his side's nearest spawn, `near_m`..`far_m` before the place, that his eye there does
/// not see ([`way_in_ask`]); the nearest free bot with a trap within `max_walk_m` is sent (`plays::trap_spot`); a bot not done in
/// `give_up_s` is let go. Every decision is a note.
#[allow(clippy::too_many_arguments, reason = "one commander step: the bots, the team's memory, the map and the sources")]
pub(crate) fn camper_tick(
    bots: &[Option<Bot>],
    knowledge: &mut super::super::know::TeamKnowledge,
    view: &super::super::view::MatchView,
    tactics: &super::super::tactics::Tactics,
    t: &TrapTuning,
    side: Side,
    sources: &[super::super::threat::HeldLine],
    now: u32,
    commander_ms: u32,
    notes: &mut Vec<super::super::Note>,
) {
    use super::super::know::{CamperHold, CamperTrap, CamperTrapKind, CamperTrapState, SeenRefusals};
    let Some(j) = t.camper_job else {
        knowledge.trapping.camper_traps.clear();
        knowledge.trapping.camper_no_way.clear();
        return;
    };
    let map_side = bots.iter().flatten().find(|b| b.side == side).and_then(|b| b.map_side);
    // Whose the way-in searches are (`Tactics::route_all_match_ask`).
    let owner = side.byte();
    let mut said = Vec::new();
    let bot_of = |p: super::super::view::Place| bots.iter().flatten().find(|b| b.place == p);
    let alive = |p: super::super::view::Place| view.place(p).is_some_and(|b| b.alive);
    let xyz = |v: Vec3| format!("({:.1}, {:.1}, {:.1})", v.x, v.y, v.z);
    // The sent bots: who is done, who is let go.
    let give_up_ms = (j.give_up_s * 1000.0) as u32;
    knowledge.trapping.camper_traps.retain_mut(|c| {
        let CamperTrapState::Sent { placer, since, placed_before } = c.state else {
            return true;
        };
        if bot_of(placer).is_some_and(|b| b.features.traps.habit.placed_this_life() > placed_before) {
            #[cfg(test)]
            camper::count(side, camper::PLACED);
            #[cfg(test)]
            eprintln!("  camper life: {side} spot {} {:?} placed t {now} placer {placer} walked {:.1}", c.spot, c.kind, now.saturating_sub(since) as f32 / 1000.0);
            said.push(format!(
                "{side}: bot {placer} put its trap on {}'s way in at {} ({:?} of player {}); at the point its gate refused {} thinks for an enemy seen ({}); the place is trapped while its trap stands",
                c.spot,
                xyz(c.at),
                c.kind,
                c.shooter,
                c.seen.total(),
                c.seen.said()
            ));
            c.state = CamperTrapState::Trapped;
            return true;
        }
        let body = view.place(placer).filter(|b| b.alive && b.carrying.is_none());
        #[cfg(test)]
        if body.is_some_and(|b| b.feet.distance_xz(c.at) <= j.within_m + t.reach_m + 1.0) && camper::arrived(side, c.spot, since) {
            eprintln!("  camper life: {side} spot {} {:?} arrived t {now} placer {placer} walked {:.1}", c.spot, c.kind, now.saturating_sub(since) as f32 / 1000.0);
        }
        // [#2081] A bot that left the job's play is let go: the job stayed sent to it while it ran another (12 of 26 sends of the
        // bench's m7: Retreat, Flank, Ambush, Trade, PairUp, none). Past its first thinks ([`LEFT_PLAY_GRACE_MS`]).
        let left_play = now.saturating_sub(since) > LEFT_PLAY_GRACE_MS
            && bot_of(placer).is_some_and(|b| b.playing.assignment.as_ref().is_none_or(|a| a.kind != PlayKind::TrapSpot));
        let why = if body.is_none() {
            Some(if alive(placer) { "carrying" } else { "dead" })
        } else if now.saturating_sub(since) > give_up_ms {
            Some("its time is out")
        } else if left_play {
            Some("it left the job's play")
        } else {
            None
        };
        if let Some(why) = why {
            #[cfg(test)]
            {
                eprintln!(
                    "  camper life: {side} spot {} {:?} let_go t {now} placer {placer} walked {:.1} why {} left {:.1} {}",
                    c.spot,
                    c.kind,
                    now.saturating_sub(since) as f32 / 1000.0,
                    why.replace(' ', "_"),
                    view.place(placer).map_or(-1.0, |b| b.feet.distance_xz(c.at)),
                    camper::walk_state(bot_of(placer), c.at)
                );
                camper::count(side, camper::GAVE_UP);
                let playing = bot_of(placer).and_then(|b| b.playing.assignment.as_ref()).is_some_and(|a| a.kind == PlayKind::TrapSpot);
                let near = view.place(placer).is_some_and(|b| b.feet.distance_xz(c.at) <= j.within_m + t.reach_m + 1.0);
                if why == "dead" {
                    let at = view.deaths.iter().rev().find(|d| d.place == placer).map(|d| d.at);
                    camper::died(side, placer, now, c.kind, at.map(|at| {
                        let seen = super::super::aimpoint::body_shows(&tactics.world.sight, super::super::lane_ahead::camper_eye(c.held), at, false);
                        (at.distance_xz(c.at), at.distance_xz(c.held), seen)
                    }), c.shooter);
                }
                camper::count(
                    side,
                    if why == "dead" {
                        camper::GAVE_UP_DEAD
                    } else if !playing {
                        camper::GAVE_UP_NOT_PLAYING
                    } else if near {
                        camper::GAVE_UP_AT
                    } else {
                        camper::GAVE_UP_FAR
                    },
                );
            }
            said.push(format!(
                "{side}: bot {placer} let go of {}'s way in at {}: {why}; at the point its gate refused {} thinks for an enemy seen ({})",
                c.spot,
                xyz(c.at),
                c.seen.total(),
                c.seen.said()
            ));
            c.state = CamperTrapState::Open;
        }
        true
    });
    // [bot traps T1] A place no longer held keeps its point for the team's memory of a camp place
    // (`threat::CAMP_KILLS_KEPT_MS`): no bot is sent to it, a mate whose walk passes it lays the trap (`think`), and a bot sent
    // while it was held is let go (its play ends at its next think: `camper_point` finds no point sent to it); walked on, those
    // walks cost 15 more deaths of sent bots in 96 bench matches for 6 more traps. What is over: a point that long past its hold.
    // A point with a standing trap of the team on it is trapped (nothing sent, not searched again); when that trap is gone it
    // wants another.
    let standing: Vec<Vec3> = knowledge.trapping.traps.standing().map(|k| k.at).collect();
    knowledge.trapping.camper_traps.retain_mut(|c| {
        let held = sources.iter().any(|l| l.id == c.spot);
        match (c.hold, held) {
            (CamperHold::Over { .. }, true) => c.hold = CamperHold::Held,
            (CamperHold::Held, false) => {
                c.hold = CamperHold::Over { since: now };
                if let CamperTrapState::Sent { placer, .. } = c.state {
                    c.state = CamperTrapState::Open;
                    said.push(format!("{side}: {}'s way in at {}: its place is no longer held; bot {placer} is let go", c.spot, xyz(c.at)));
                }
                #[cfg(test)]
                camper::count(side, camper::KEPT);
                said.push(format!(
                    "{side}: {}'s way in at {}: the place is no longer held; the point is kept {:.0} s for a mate's walk past it",
                    c.spot,
                    xyz(c.at),
                    super::super::threat::CAMP_KILLS_KEPT_MS as f32 / 1000.0
                ));
            }
            _ => {}
        }
        let over = matches!(c.hold, CamperHold::Over { since } if now.saturating_sub(since) > super::super::threat::CAMP_KILLS_KEPT_MS)
            .then_some("its place is not held again since it was kept");
        let trap_on = standing.iter().any(|s| s.distance_xz(c.at) <= j.within_m);
        match c.state {
            CamperTrapState::Open if over.is_none() && trap_on => {
                c.state = CamperTrapState::Trapped;
                said.push(format!("{side}: {}'s way in at {}: a trap of the team stands on it; trapped while it stands", c.spot, xyz(c.at)));
            }
            CamperTrapState::Trapped if over.is_none() && !trap_on => {
                c.state = CamperTrapState::Open;
                #[cfg(test)]
                camper::count(side, camper::TRAP_GONE);
                said.push(format!("{side}: {}'s way in at {}: its trap is gone; it wants another", c.spot, xyz(c.at)));
            }
            _ => {}
        }
        if let Some(why) = over {
            #[cfg(test)]
            camper::count(side, camper::DROPPED);
            #[cfg(test)]
            {
                let sent = match c.state {
                    CamperTrapState::Sent { placer, since, .. } => format!(
                        "sent placer {placer} walked {:.1} left {:.1} {}",
                        now.saturating_sub(since) as f32 / 1000.0,
                        view.place(placer).map_or(-1.0, |b| b.feet.distance_xz(c.at)),
                        camper::walk_state(bots.iter().flatten().find(|b| b.place == placer), c.at)
                    ),
                    CamperTrapState::Open => "open".to_string(),
                    CamperTrapState::Trapped => "trapped".to_string(),
                };
                eprintln!("  camper life: {side} spot {} {:?} dropped t {now} {sent}", c.spot, c.kind);
            }
            said.push(format!("{side}: {}'s way in at {} dropped: {why}", c.spot, xyz(c.at)));
        }
        over.is_none()
    });
    knowledge.trapping.camper_no_way.retain(|spot| sources.iter().any(|l| l.id == *spot));
    // The way in of each held place without a point, searched once while it is held: [sliced way-in] each asking place gets an
    // equal share of `ROUTE_ALL_MATCH_PASS` floors a pass (`way_in_share`: at most `ROUTE_ALL_MATCH_SLICE`); past as many places
    // as the pass has shares, they take turns pass by pass. A place whose search goes on, or waits for a slot or its turn, is
    // asked again next pass.
    let homes: Vec<Vec3> = tactics.world.map.spawns.iter().filter(|s| Some(s.team) != map_side).map(|s| s.position).collect();
    let nearest_home = |at: Vec3| homes.iter().copied().min_by(|a, b| a.distance_xz(at).total_cmp(&b.distance_xz(at)));
    let asks = |line: &super::super::threat::HeldLine| {
        !knowledge.trapping.camper_traps.iter().any(|c| c.spot == line.id) && !knowledge.trapping.camper_no_way.contains(&line.id)
    };
    let asking = sources.iter().filter(|line| asks(line)).count();
    let (share, turns) = super::super::tactics::way_in_share(asking);
    // Whose turn: the asking places in order from one that moves on a place each pass.
    let first = usize::try_from(now / commander_ms.max(1)).unwrap_or(0) % asking.max(1);
    let mut rank = 0;
    let mut wanted = Vec::new();
    for line in sources {
        if knowledge.trapping.camper_traps.iter().any(|c| c.spot == line.id) || knowledge.trapping.camper_no_way.contains(&line.id) {
            continue;
        }
        let in_turn = (rank + asking - first) % asking < turns;
        rank += 1;
        let kind = if line.battery.is_some() { CamperTrapKind::Battery } else { CamperTrapKind::Job };
        let asked = match nearest_home(line.at) {
            Some(home) => {
                // [sliced way-in] This place's share of the pass; out of its turn it asks with nothing to pop, so its search
                // waits for the next pass as it is.
                let given = if in_turn { share } else { 0 };
                let mut slice = given;
                #[cfg(test)]
                let cpu = super::super::cpu_time::thread();
                let asked = way_in_ask(tactics, home, line.at, &j, owner, &mut slice);
                // A pass of a search (floors popped): its cost, for the bench's camper line.
                #[cfg(test)]
                if slice < given {
                    let us = u64::try_from(super::super::cpu_time::thread().saturating_sub(cpu).as_micros()).unwrap_or(u64::MAX);
                    camper::count(side, camper::WAY_IN_ASKS);
                    camper::add(side, camper::WAY_IN_ASK_US, us);
                    camper::max(side, camper::WAY_IN_ASK_MAX_US, us);
                }
                if asked.is_none()
                    && let Some(ends) = way_in_ends(tactics, home, line.at)
                {
                    wanted.push(ends);
                    // [sliced way-in] A pass that left its search not under way (no free slot of the team's: not kept) or
                    // out of its turn: the passes it has waited, at 1, 2, 4, 8, .. of them.
                    let waited = given == 0 || !tactics.route_all_match_under_way(owner, ends);
                    let passes = tactics.route_all_match_waits(owner, ends, waited);
                    if waited && passes.is_power_of_two() {
                        let why = if given == 0 { "its turn for the pass's floors" } else { "a free search slot of the team's" };
                        said.push(format!("{side}: {kind:?} {}'s way in waits for {why}: {passes} passes", line.id));
                    }
                }
                asked
            }
            None => Some((Err(NoWayIn::NoFloor), None)),
        };
        let Some((way_in, searched)) = asked else {
            continue;
        };
        // [sliced way-in] A search that took more than one pass: how many, and its floors.
        if let Some((asks, popped)) = searched.filter(|&(asks, _)| asks > 1) {
            #[cfg(test)]
            {
                camper::count(side, camper::WAY_IN_SLICED);
                camper::add(side, camper::WAY_IN_SLICES, u64::from(asks));
            }
            said.push(format!("{side}: {kind:?} {}'s way in searched over {asks} passes, {popped} floors", line.id));
        }
        match way_in {
            Ok(at) => {
                // [bot traps T1] One point a way in: a kept point within `near_own_m` (its place no longer held, no bot walking
                // to it) gives way to this one; a point of a place still held there, or one a bot walks to, keeps it.
                if let Some(other) = knowledge.trapping.camper_traps.iter().position(|c| c.at.distance_xz(at) <= t.near_own_m) {
                    let o = &knowledge.trapping.camper_traps[other];
                    if matches!(o.hold, CamperHold::Over { .. }) && !matches!(o.state, CamperTrapState::Sent { .. }) {
                        said.push(format!("{side}: {}'s kept way in at {} gives way to {}'s", o.spot, xyz(o.at), line.id));
                        knowledge.trapping.camper_traps.remove(other);
                    } else {
                        said.push(format!(
                            "{side}: {:?} {} held by player {} at {}: its way in at {} is {}'s point",
                            kind,
                            line.id,
                            line.shooter,
                            xyz(line.at),
                            xyz(at),
                            o.spot
                        ));
                        knowledge.trapping.camper_no_way.push(line.id);
                        continue;
                    }
                }
                knowledge.trapping.camper_traps.push(CamperTrap {
                    spot: line.id,
                    shooter: line.shooter,
                    held: line.at,
                    at,
                    kind,
                    state: CamperTrapState::Open,
                    hold: CamperHold::Held,
                    seen: SeenRefusals::default(),
                });
                #[cfg(test)]
                camper::count(side, if kind == CamperTrapKind::Battery { camper::NOTED_BATTERY } else { camper::NOTED_JOB });
                #[cfg(test)]
                eprintln!(
                    "  camper life: {side} spot {} {:?} noted t {now} seen_age {}",
                    line.id,
                    kind,
                    line.seen.map_or("-".to_string(), |s| format!("{:.1}", now.saturating_sub(s) as f32 / 1000.0))
                );
                said.push(format!("{side}: {:?} {} held by player {} at {}: his way in at {} wants a trap", kind, line.id, line.shooter, xyz(line.at), xyz(at)));
            }
            Err(why) => {
                knowledge.trapping.camper_no_way.push(line.id);
                #[cfg(test)]
                {
                    camper::count(side, camper::NO_WAY);
                    camper::count(side, why.count_kind());
                }
                said.push(format!("{side}: {:?} {} held by player {} at {}: no way in: {}", kind, line.id, line.shooter, xyz(line.at), why.words()));
            }
        }
    }
    // [sliced way-in] The team's searches under way for places it no longer asks (no longer held, or answered) are freed.
    let freed = tactics.route_all_match_keep(owner, &wanted);
    #[cfg(test)]
    camper::add(side, camper::WAY_IN_FREED, freed as u64);
    #[cfg(not(test))]
    let _ = freed;
    // Who goes: [bot traps T1] to an open point of a place still held only (a kept point is laid in passing, `think`).
    let mut taken: Vec<super::super::view::Place> = knowledge
        .trapping.camper_traps
        .iter()
        .filter_map(|c| match c.state {
            CamperTrapState::Sent { placer, .. } => Some(placer),
            CamperTrapState::Open | CamperTrapState::Trapped => None,
        })
        .collect();
    for c in knowledge.trapping.camper_traps.iter_mut().filter(|c| c.state == CamperTrapState::Open && c.hold == CamperHold::Held) {
        let pick = bots
            .iter()
            .flatten()
            .filter(|b| b.side == side && !taken.contains(&b.place))
            .filter(|b| b.features.traps.habit.may_plan(t).is_ok())
            .filter(|b| b.playing.assignment.as_ref().is_none_or(|a| !urgent(a.kind) && !matches!(a.kind, PlayKind::Flank | PlayKind::Crossfire | PlayKind::Breach)))
            .filter_map(|b| {
                let body = view.place(b.place).filter(|p| p.alive && p.carrying.is_none())?;
                let d = body.feet.distance_xz(c.at);
                (d <= j.max_walk_m).then_some((b, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((b, d)) = pick else {
            #[cfg(test)]
            camper::count(side, camper::NO_PLACER);
            continue;
        };
        c.state = CamperTrapState::Sent { placer: b.place, since: now, placed_before: b.features.traps.habit.placed_this_life() };
        c.seen = SeenRefusals::default();
        taken.push(b.place);
        #[cfg(test)]
        camper::count(side, camper::SENT);
        #[cfg(test)]
        {
            let seen = sources.iter().find(|l| l.id == c.spot).and_then(|l| l.seen);
            eprintln!(
                "  camper life: {side} spot {} {:?} sent t {now} placer {} d {d:.1} seen_age {}",
                c.spot,
                c.kind,
                b.place,
                seen.map_or("-".to_string(), |s| format!("{:.1}", now.saturating_sub(s) as f32 / 1000.0))
            );
        }
        said.push(format!("{side}: bot {} sent to trap {}'s way in at {} ({:?} of player {}), {d:.1} m off", b.place, c.spot, xyz(c.at), c.kind, c.shooter));
    }
    for text in said {
        notes.push(super::super::Note::decision(usize::MAX, now, text));
    }
}

/// [A324] The camper trap point `place` is sent to, if any (`TrapTuning::camper_job`).
pub fn camper_point(knowledge: &super::super::know::TeamKnowledge, place: super::super::view::Place) -> Option<&super::super::know::CamperTrap> {
    knowledge.trapping.camper_traps.iter().find(|c| matches!(c.state, super::super::know::CamperTrapState::Sent { placer, .. } if placer == place))
}
