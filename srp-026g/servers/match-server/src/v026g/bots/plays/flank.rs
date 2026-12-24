//! Play 8: Read a held angle (`player_bots_behaviour.md` §3): an enemy
//! crouched (key `CROUCH`), aiming (key `AIM`) and still, seen so a while,
//! is holding an angle. Do not walk into it: flank him from a spot 15-30 m
//! from him well off the way he faces, reached by a way point hidden from
//! him; or, with no such spot, wait out of his line and watch him.
//!
//! Fairness (§2): his keys, speed and facing are read only while he is
//! seen (`Memory::seen`), so the candidate needs a sight; the facing is
//! taken once at the start and kept in the state (the direction he faced
//! when last seen). After that the play goes by his last known place
//! (`Ctx::known_place`). It never aims or shoots: at the spot it looks at
//! him and the reflex does the rest.
//!
//! "A while" is the sight's length (`Track::sight_since`) with the keys and
//! speed of now: the view keeps no history of his keys, and a sight broken
//! starts the count again.

use super::{
    Candidate, Ctx, Explain, Family, Has, Intent, Look, Num, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef,
    Vec3, considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input, Score};
use crate::v026g::bots::objective::ByMode;
use crate::v026g::bots::kin;
use crate::v026g::bots::routes::RouteRole;
use crate::v026g::bots::tactics::SpotQuery;
use crate::v026g::bots::threat::Role;
use crate::v026g::drive::key;

/// Own-side route roles usable for off-axis flank approach waypoints.
const FLANK_ROUTE_ROLES: &[RouteRole] = &[
    RouteRole::Flank,
    RouteRole::Attack,
    RouteRole::Perimeter,
];
/// Vertical storey band (m) for 3D enemy proximity checks along flank route waypoints.
const FLANK_FLOOR_BAND_M: f32 = 2.6;

/// The slot keys of the team job's flanks (K2) start here: one flanker a
/// held spot, apart from the flanks of a seen holder (keyed by his place).
const JOB_KEY: u32 = 1_000_000;
/// A flanker of a job goes above this health: the play's own gate.
const JOB_HEALTH: f32 = 0.4;

super::num::numbers! { Flank {
    /// He counts as still under this, m/s.
    STILL_SPEED = 0.5,
    /// Seen holding at least this long, seconds.
    HELD_S = 1.5,
    /// Only an enemy this near is read, metres.
    MAX_M = 70.0,
    /// The flank spot: this far from him, metres.
    SPOT_MIN_M = 15.0,
    SPOT_MAX_M = 30.0,
    /// The flank spot lies at least this far off his facing, degrees.
    OFF_FACING_DEG = 70.0,
    /// The flanks are looked for this much farther round, degrees.
    FLANK_EXTRA_DEG = 25.0,
    /// The way point: this far from the spot, hidden from him, metres.
    VIA_MIN_M = 6.0,
    VIA_MAX_M = 15.0,
    /// Crouched for the last metres to the spot.
    SNEAK_M = 10.0,
    REACH_M = 2.0,
    /// At the spot: watching him this long, seconds.
    PEEK_MIN_S = 3.0,
    PEEK_MAX_S = 6.0,
    /// No flank spot: waiting this long, seconds.
    WAIT_MIN_S = 4.0,
    WAIT_MAX_S = 8.0,
    GIVE_UP_S = 35.0,
    /// The score times this by mode: Team Deathmatch is a fight for the
    /// map, the battery modes a race for batteries.
    WEIGHT_TDM = 1.0,
    WEIGHT_BATTERIES = 0.8,
    /// Timed batteries: as the plain ones until a bench says otherwise (it was
    /// `weight_batteries` there).
    WEIGHT_TIMED = 0.8,
    /// Research: Team Deathmatch's until a bench says otherwise (a fight for the map around the units).
    WEIGHT_RESEARCH = 1.0,
    /// Artifact Hunt: Team Deathmatch's until a bench says otherwise.
    WEIGHT_HUNT = 1.0,
    /// Spot samples per query.
    SAMPLES = 64.0,
}}

/// Its weight in each mode.
pub(crate) const WEIGHT: ByMode<Num> = ByMode {
    tdm: n::WEIGHT_TDM,
    batteries: n::WEIGHT_BATTERIES,
    timed: n::WEIGHT_TIMED,
    research: n::WEIGHT_RESEARCH,
    hunt: n::WEIGHT_HUNT,
};

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![
            considerations::personality(),
            considerations::pushing(),
            considerations::near(100.0),
            considerations::health_above(0.4),
            // Fewer friends already by him: a flank pays where no one else is.
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
            considerations::cooldown(15.0),
            considerations::runtime(40.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Flank,
    family: Family::Sneak,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    // A mate keeps his eyes while this one goes round.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// The candidate's score times the mode's weight (`weight_tdm`,
/// `weight_batteries`, `weight_timed`): the players' research favours the
/// play in one mode.
fn weighed(cx: &Ctx, mut c: Candidate) -> Option<Candidate> {
    let weight = cx.num(cx.view.objective().by_mode(WEIGHT)?);
    c.score = Score::new(c.score.get() * weight);
    (!c.score.is_zero()).then_some(c)
}

/// Whether the enemy at `who` is seen holding an angle now.
fn holding(cx: &Ctx, who: Place) -> bool {
    let num = |number| cx.num(number);
    let Some(seen) = cx.memory.seen(who, cx.now, cx.view.clock) else {
        return false;
    };
    let Some(p) = cx.view.place(who).filter(|p| p.alive) else {
        return false;
    };
    let held_ms = (num(n::HELD_S) * 1000.0) as u32;
    let long = seen
        .track()
        .sight_since
        .is_some_and(|since| cx.now >= since + held_ms);
    long && p.keys & key::CROUCH != 0
        && p.keys & key::AIM != 0
        && p.speed() < num(n::STILL_SPEED)
        && seen.at().distance_xz(cx.me.feet) <= num(n::MAX_M)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    // [K2] The team's job on a held spot gives this bot the flank: the
    // kills tell where he is and which way he faces, not his keys (a human
    // camper stands and peeks, RC1). The gate below stays a second trigger.
    if let Some((job, Role::Flanker, line)) = cx.team.orders.threat.job_of(cx.me.place) {
        let has_spot = job_spot(cx, line);
        #[cfg(test)]
        if !has_spot {
            let why = JOB_SPOTS_WHY.with(|m| m.borrow().get(&(cx.bot.map_side, line.id)).copied()).unwrap_or("unknown");
            crate::v026g::bots::threat::no_spot_why(cx.me.place, Role::Flanker, why);
            crate::v026g::bots::threat::no_spot_centre(Role::Flanker, &cx.tactics.world.grid, line.at);
        }
        out.extend(cx.job_offer(Role::Flanker, PlayKind::Flank, TargetRef::ThreatSpot(line.id), JOB_KEY + job.spot, JOB_HEALTH, has_spot));
    }
    // Coordinated TDM strike (`tdm.strike`): split-angle flankers (`slot_index >= 1`) during Commit.
    if cx.tuning.tdm.strike.is_some()
        && cx.view.objective().free_for_a_job(cx.me)
        && !cx.bot.dry
        && let Some(crate::v026g::bots::tdm_strike::Role::Commit { target: st, slot_index, .. }) =
            cx.team.orders.tdm_strike.role(cx.me.place)
        && slot_index >= 1
    {
        let target = TargetRef::Place(st.enemy());
        let running = matches!(cx.bot.current, Some((PlayKind::Flank, t, _)) if t == target);
        let alive = cx.view.place(st.enemy()).is_some_and(|p| p.alive);
        if alive && !cx.set_aside(PlayKind::Flank, target) && (running || cx.can_go(st.at())) {
            out.push(Candidate {
                kind: PlayKind::Flank,
                target,
                rank: Rank::Objective,
                score: Score::new(0.85),
                why: Explain::default(),
                slot: None,
            });
        }
    }
    for track in cx.memory.tracks() {
        let target = TargetRef::Place(track.who);
        if out.iter().any(|c| c.kind == PlayKind::Flank && c.target == target) {
            continue;
        }
        let running = matches!(cx.bot.current, Some((PlayKind::Flank, t, _)) if t == target);
        if running || holding(cx, track.who) {
            out.extend(
                cx.candidate(PlayKind::Flank, target, Some(track.who as u32))
                    .and_then(|c| weighed(cx, c)),
            );
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To a way point hidden from him, then to the spot.
    Via {
        via: Vec3,
        spot: Vec3,
    },
    Approach {
        spot: Vec3,
    },
    /// At the spot, watching him.
    Peek {
        until: u32,
    },
    /// No flank spot: out of his line, watching him.
    Wait {
        until: u32,
    },
    /// A job's flank with no flank spot round the held spot: it fails at
    /// once, so the play is set aside and the role goes to another bot
    /// (waiting in place, re-taken at once, was 157 of the job's flank ends
    /// and the bench's idle +41 %, p1-bench 631feece).
    NoSpot,
}

/// The degrees between two ground directions.
fn degrees_between(a: [f32; 2], b: [f32; 2]) -> f32 {
    let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
    if la < 1e-4 || lb < 1e-4 {
        return 0.0;
    }
    ((a[0] * b[0] + a[1] * b[1]) / (la * lb))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

fn wait(cx: &Ctx, rng: &mut Rng) -> State {
    let s = rng.range(
        cx.num(n::WAIT_MIN_S),
        cx.num(n::WAIT_MAX_S),
    );
    State::Wait {
        until: cx.now + (s * 1000.0) as u32,
    }
}

/// The held spot a job's flank is on (K2), by its number.
fn job_line<'a>(cx: &Ctx<'a>, target: TargetRef) -> Option<&'a crate::v026g::bots::threat::HeldLine> {
    let TargetRef::ThreatSpot(id) = target else {
        return None;
    };
    cx.team.orders.threat.line(id)
}

/// Whether this bot has a flank for a job's flanker role on `line`: it runs that flank already, or one of the side's
/// flank spots round it is one this bot can go to
/// ([`Ctx::can_go`]: [bot traps] a spot behind a zone on all match or past the other side's spawn area sent mate after mate to
/// fail at once, tdm-m1-s2: six bots in 7 s on one spot). The role's offer asks it, and [fix-team 1] the staffing asks it of
/// each mate before it gives the role (`threat::JobTeam::spot`).
pub(crate) fn job_spot(cx: &Ctx, line: &crate::v026g::bots::threat::HeldLine) -> bool {
    matches!(cx.bot.current, Some((PlayKind::Flank, TargetRef::ThreatSpot(id), _)) if id == line.id)
        || job_flank_spots(cx, line)
            .iter()
            .any(|&at| cx.tactics.fine_goal(at, cx.now, cx.bot.map_side) && cx.can_go(at))
}

/// The job flank round the held spot `line` (its runtime flank spots), or `NoSpot`.
fn old_job_flank(cx: &Ctx, line: &crate::v026g::bots::threat::HeldLine, rng: &mut Rng) -> State {
    let spots = job_flank_spots(cx, line);
    match round(cx, line.at, line.facing_dir(), &spots, rng) {
        State::Wait { .. } => State::NoSpot,
        state => state,
    }
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    // The team's job (K2): him at the spot, facing down his death lanes.
    if let Some(line) = job_line(cx, target) {
        return old_job_flank(cx, line, rng);
    }
    let TargetRef::Place(who) = target else {
        return wait(cx, rng);
    };
    // Coordinated TDM strike commit: flankers (`slot_index >= 1`) approach on a bearing separated
    // by at least `bearing_min_deg` from the lead striker's bearing around the target.
    if let Some(rule) = cx.tuning.tdm.strike
        && let Some(crate::v026g::bots::tdm_strike::Role::Commit { target: st, slot_index, total, .. }) =
            cx.team.orders.tdm_strike.role(cx.me.place)
        && slot_index >= 1
        && st.enemy() == who
    {
        let him = cx.known_place(who).unwrap_or_else(|| st.at());
        let lead_from = match &cx.team.orders.tdm_strike {
            crate::v026g::bots::tdm_strike::TdmStrike::Commit { members, .. } => members
                .first()
                .and_then(|&p| cx.view.place(p).filter(|pv| pv.alive).map(|pv| pv.feet))
                .unwrap_or(cx.me.feet),
            _ => cx.me.feet,
        };
        let base_dir = [lead_from.x - him.x, lead_from.z - him.z];
        let base_yaw = kin::yaw_of(base_dir);
        let offset = crate::v026g::bots::tdm_strike::split_bearing_offset_deg(
            slot_index,
            total,
            rule.bearing_min_deg,
        );
        let flank_yaw = base_yaw + offset.to_radians();
        let dir = kin::forward(flank_yaw);
        let mid = 16.0_f32;
        let centre = Vec3::new(him.x + dir[0] * mid, him.y, him.z + dir[1] * mid);
        let query = SpotQuery {
            sight_to: Some(him),
            side: cx.bot.map_side,
            samples: 32,
            ..SpotQuery::ring(centre, 0.0, 10.0)
        };
        let spots: Vec<Vec3> = cx
            .tactics
            .spots(&query, cx.now, 10, rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|at| {
                let d = at.distance_xz(him);
                (8.0..=26.0).contains(&d)
                    && degrees_between(base_dir, [at.x - him.x, at.z - him.z]) >= rule.bearing_min_deg
                    && cx.tactics.fine_goal(*at, cx.now, cx.bot.map_side)
                    && !cx.tactics.in_spawn_area(*at, None)
            })
            .collect();
        if !spots.is_empty() {
            return round(cx, him, base_dir, &spots, rng);
        }
        if let Some(anchor) = route_flank_anchor(cx, him, base_dir) {
            return State::Approach { spot: anchor };
        }
        if cx.can_go(him) {
            return State::Approach { spot: him };
        }
        return State::NoSpot;
    }
    // His facing, only while he is seen; else wait and watch.
    let (Some(seen), Some(p)) = (
        cx.memory.seen(who, cx.now, cx.view.clock),
        cx.view.place(who),
    ) else {
        return wait(cx, rng);
    };
    let facing = kin::forward(p.yaw);
    let spots = flank_spots(cx, seen.at(), facing, p.yaw, rng);
    round(cx, seen.at(), facing, &spots, rng)
}

/// The flank spots round him at `him`, facing `facing` (yaw `yaw`): in
/// sight of him, `spot_min_m`-`spot_max_m` from him, at least
/// `off_facing_deg` off his facing, fine goals out of the spawn areas.
fn flank_spots(cx: &Ctx, him: Vec3, facing: [f32; 2], yaw: f32, rng: &mut Rng) -> Vec<Vec3> {
    flank_spots_of(cx, him, facing, yaw, None, rng)
}

/// The query round a flank's centre `centre` on him at `him`, for a job's held spot `job` or a seen holder (none).
fn flank_query(cx: &Ctx, him: Vec3, centre: Vec3, job: Option<&crate::v026g::bots::threat::HeldLine>) -> SpotQuery {
    let num = |number| cx.num(number);
    let (lo, hi) = (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M));
    // [fix-team D5] A job's flank spots on the ground round him, not only at his height.
    let column = if job.is_some() { crate::v026g::bots::threat::JOB_LEVELS_M } else { 0.0 };
    SpotQuery {
        sight_to: Some(him),
        up_m: 0.0,
        down_m: 0.0,
        column_m: column,
        side: cx.bot.map_side,
        samples: num(n::SAMPLES) as usize / 2,
        ..SpotQuery::ring(centre, 0.0, (hi - lo) * 0.5 + 2.0)
    }
}

/// [`flank_spots`] for a job's held spot `job` (its query, [`flank_query`]) or a seen holder (none).
fn flank_spots_of(cx: &Ctx, him: Vec3, facing: [f32; 2], yaw: f32, job: Option<&crate::v026g::bots::threat::HeldLine>, rng: &mut Rng) -> Vec<Vec3> {
    let num = |number| cx.num(number);
    // Looked for on both flanks: round a point off his facing by
    // `off_facing_deg` and a bit more, at the band's middle distance (the
    // spot query samples a full ring; centred on a flank, few samples fall
    // in his face).
    let (lo, hi) = (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M));
    let bearing = (num(n::OFF_FACING_DEG) + num(n::FLANK_EXTRA_DEG)).min(170.0);
    let mut found: Vec<Vec3> = Vec::new();
    for sign in [1.0_f32, -1.0] {
        let yaw = yaw + sign * bearing.to_radians();
        let dir = kin::forward(yaw);
        let mid = (lo + hi) * 0.5;
        let centre = Vec3::new(him.x + dir[0] * mid, him.y, him.z + dir[1] * mid);
        let query = flank_query(cx, him, centre, job);
        found.extend(
            cx.tactics
                .spots(&query, cx.now, 6, rng)
                .into_iter()
                .map(|s| s.at),
        );
    }
    found
        .into_iter()
        .filter(|at| {
            let d = at.distance_xz(him);
            (lo..=hi).contains(&d)
                && degrees_between(facing, [at.x - him.x, at.z - him.z]) >= num(n::OFF_FACING_DEG)
                && cx.tactics.fine_goal(*at, cx.now, cx.bot.map_side)
                && !cx.tactics.in_spawn_area(*at, None)
        })
        .collect()
}

/// A job's flank spots round its held spot (K2), found once for the side and
/// kept `JOB_SPOTS_KEEP_MS` (Crossfire's `spots_by` pattern): the job's
/// flanker is offered the play only where there is one. Offered everywhere,
/// a held spot with none sent every flanker in turn to fail at once (1,244
/// "no flank spot" ends, quick ends +129 %, p1-bench fd89b84f).
fn job_flank_spots(cx: &Ctx, line: &crate::v026g::bots::threat::HeldLine) -> std::sync::Arc<Vec<Vec3>> {
    use crate::v026g::bots::tactics::Tactics;
    let key = Tactics::spot_key(PlayKind::Flank as u32 + 1_000, cx.bot.map_side, line.at);
    cx.tactics.spots_kept(key, cx.now, JOB_SPOTS_KEEP_MS, || {
        let facing = line.facing_dir();
        let mut rng = Rng::new(key ^ u64::from(cx.now));
        // Never in a held line, his own lanes too (as the pinner's,
        // `crossfire.rs`): with victims far apart a flank spot can sit in one.
        let mut spots = flank_spots_of(cx, line.at, facing, kin::yaw_of(facing), Some(line), &mut rng);
        #[cfg(test)]
        let found = spots.len();
        spots.retain(|&at| cx.team.orders.threat.line_at(at).is_none());
        #[cfg(test)]
        if spots.is_empty() {
            // The bench's class of a spot with no flank spot: why flank_spots found none (its tests), or all in a
            // held line. A fresh sample of the query with its own rng: the play's spots are not touched.
            let why = if found > 0 { "in_held_line" } else { why_no_flank_spot(cx, line, key) };
            JOB_SPOTS_WHY.with(|m| m.borrow_mut().insert((cx.bot.map_side, line.id), why));
        }
        spots
    })
}

#[cfg(test)]
thread_local! {
    /// Why a job's held spot had no flank spot at its last look: (side, spot id) -> why.
    static JOB_SPOTS_WHY: std::cell::RefCell<std::collections::HashMap<(Option<i32>, u32), &'static str>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Why [`flank_spots`] found none round `line` (the bench's class): the test that left the most of the query's
/// samples out, in its order, or none sampled. Its own rng (the play's draws are not touched).
#[cfg(test)]
fn why_no_flank_spot(cx: &Ctx, line: &crate::v026g::bots::threat::HeldLine, key: super::super::tactics::SpotKey) -> &'static str {
    let num = |number| cx.num(number);
    let (him, facing) = (line.at, line.facing_dir());
    let yaw = kin::yaw_of(facing);
    let (lo, hi) = (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M));
    let bearing = (num(n::OFF_FACING_DEG) + num(n::FLANK_EXTRA_DEG)).min(170.0);
    let mut rng = Rng::new(key ^ 0x5eed);
    let mut fails: Vec<&'static str> = Vec::new();
    let mut queries = Vec::new();
    for sign in [1.0_f32, -1.0] {
        let dir = kin::forward(yaw + sign * bearing.to_radians());
        let mid = (lo + hi) * 0.5;
        let centre = Vec3::new(him.x + dir[0] * mid, him.y, him.z + dir[1] * mid);
        let query = flank_query(cx, him, centre, Some(line));
        queries.push(query);
        for s in cx.tactics.spots(&query, cx.now, 6, &mut rng) {
            let at = s.at;
            let d = at.distance_xz(him);
            fails.push(if !(lo..=hi).contains(&d) {
                "out_of_band"
            } else if degrees_between(facing, [at.x - him.x, at.z - him.z]) < num(n::OFF_FACING_DEG) {
                "in_his_facing"
            } else if !cx.tactics.fine_goal(at, cx.now, cx.bot.map_side) {
                "not_fine_goal"
            } else {
                "in_spawn_area"
            });
        }
    }
    if fails.is_empty() {
        // None sampled: which stage of the spot query lost them.
        let whys: Vec<&'static str> = queries.iter().map(|q| cx.tactics.spots_why(q, cx.now, &mut rng)).collect();
        return match crate::v026g::bots::threat::most_failed(&whys) {
            "no_floor" => "none_sampled_no_floor",
            "floor_off_height" => "none_sampled_floor_off_height",
            "off_ring" => "none_sampled_off_ring",
            "not_walkable" => "none_sampled_not_walkable",
            "not_allowed" => "none_sampled_not_allowed",
            "storey_no_walk" => "none_sampled_storey_no_walk",
            "no_sight" => "none_sampled_no_sight",
            _ => "none_sampled_other",
        };
    }
    crate::v026g::bots::threat::most_failed(&fails)
}

/// How long a job's flank spots are kept, ms (as Crossfire's `spots_keep_s`).
const JOB_SPOTS_KEEP_MS: u32 = 15_000;

/// Whether `p` is free of other known enemies on the same storey within `clear_m`.
fn route_point_clear(cx: &Ctx, him: Vec3, p: Vec3, clear_m: f32) -> bool {
    !cx.memory.tracks().iter().any(|t| {
        t.at.distance_xz(him) > 3.0
            && t.at.distance_xz(p) < clear_m
            && !(p.y.is_finite()
                && t.at.y.is_finite()
                && (t.at.y - p.y).abs() > FLANK_FLOOR_BAND_M)
    })
}

/// Safe, hidden, off-axis mid/approach waypoint from an own-side `Flank | Attack | Perimeter`
/// route that improves flank bearing toward `spot` around `him` within reasonable detour.
fn route_flank_via(cx: &Ctx, him: Vec3, facing: [f32; 2], spot: Vec3) -> Option<Vec3> {
    let side = cx.bot.map_side?;
    let me = cx.me.feet;
    let direct = me.distance_xz(spot);
    if direct < 10.0 {
        return None;
    }
    let off_min = cx.num(n::OFF_FACING_DEG);
    let my_off = degrees_between(facing, [me.x - him.x, me.z - him.z]);
    let his_eye = crate::v026g::bots::view::still_eye(him, false);
    let max_detour = direct * 1.45 + 10.0;

    cx.tactics
        .routes_of(side)
        .filter(|r| r.has_any_role(FLANK_ROUTE_ROLES))
        .flat_map(|r| r.points.iter().copied())
        .filter(|&p| {
            let d_me = p.distance_xz(me);
            let d_spot = p.distance_xz(spot);
            if d_me < 6.0 || d_spot < 5.0 || d_spot >= direct || d_me + d_spot > max_detour {
                return false;
            }
            let p_off = degrees_between(facing, [p.x - him.x, p.z - him.z]);
            if p_off < off_min * 0.75 || (p_off < off_min && p_off < my_off + 10.0) {
                return false;
            }
            cx.tactics.fine_goal(p, cx.now, Some(side))
                && !cx.tactics.in_spawn_area(p, None)
                && cx.can_go(p)
                && cx.team.orders.threat.line_at(p).is_none()
                && route_point_clear(cx, him, p, 12.0)
                && !cx.tactics.sees(his_eye, crate::v026g::bots::view::still_eye(p, false))
        })
        .min_by(|&a, &b| {
            let score = |p: Vec3| {
                let p_off = degrees_between(facing, [p.x - him.x, p.z - him.z]);
                me.distance_xz(p) + p.distance_xz(spot) - 0.1 * p_off
            };
            score(a).total_cmp(&score(b))
        })
}

/// Fallback off-axis approach anchor from an own-side `Flank | Attack | Perimeter` route when
/// the `SpotQuery` ring around `him` yielded no reachable firing spot.
fn route_flank_anchor(cx: &Ctx, him: Vec3, facing: [f32; 2]) -> Option<Vec3> {
    let side = cx.bot.map_side?;
    let num = |number| cx.num(number);
    let (lo, hi) = (num(n::SPOT_MIN_M) * 0.8, num(n::SPOT_MAX_M) * 1.35);
    let off_min = num(n::OFF_FACING_DEG);
    let me = cx.me.feet;
    let max_walk = me.distance_xz(him) * 1.5 + 15.0;
    let his_eye = crate::v026g::bots::view::still_eye(him, false);

    cx.tactics
        .routes_of(side)
        .filter(|r| r.has_any_role(FLANK_ROUTE_ROLES))
        .flat_map(|r| r.points.iter().copied())
        .filter(|&p| {
            let d_him = p.distance_xz(him);
            let d_me = p.distance_xz(me);
            (lo..=hi).contains(&d_him)
                && d_me >= 6.0
                && d_me <= max_walk
                && degrees_between(facing, [p.x - him.x, p.z - him.z]) >= off_min
                && cx.tactics.fine_goal(p, cx.now, Some(side))
                && !cx.tactics.in_spawn_area(p, None)
                && cx.can_go(p)
                && cx.team.orders.threat.line_at(p).is_none()
                && route_point_clear(cx, him, p, 12.0)
                && !cx.tactics.sees(his_eye, crate::v026g::bots::view::still_eye(p, false))
        })
        .min_by(|&a, &b| a.distance_xz(me).total_cmp(&b.distance_xz(me)))
}

/// The way round him at `him` from the flank spots `spots`: the nearest,
/// reached by a way point hidden from him (preferring an own-side
/// `Flank | Attack | Perimeter` route waypoint when it improves flank
/// bearing within a reasonable detour, falling back to the `SpotQuery`
/// ring); none, a route anchor or a wait.
fn round(cx: &Ctx, him: Vec3, facing: [f32; 2], spots: &[Vec3], rng: &mut Rng) -> State {
    let num = |number| cx.num(number);
    // The nearest of the good ones this bot can go to ([bot traps] the side's kept list is the side's, the test each bot's
    // own): a flank is quick.
    let spot = spots
        .iter()
        .copied()
        .filter(|&at| cx.tactics.fine_goal(at, cx.now, cx.bot.map_side) && cx.can_go(at))
        .min_by(|a, b| a.distance_xz(cx.me.feet).total_cmp(&b.distance_xz(cx.me.feet)));
    let Some(spot) = spot else {
        if let Some(anchor) = route_flank_anchor(cx, him, facing) {
            log::debug!(
                "flank: bot {} using route anchor ({:.1}, {:.1}, {:.1}) round ({:.1}, {:.1}) at {} ms",
                cx.me.place,
                anchor.x,
                anchor.y,
                anchor.z,
                him.x,
                him.z,
                cx.now
            );
            return State::Approach { spot: anchor };
        }
        return wait(cx, rng);
    };
    if let Some(via) = route_flank_via(cx, him, facing, spot) {
        log::debug!(
            "flank: bot {} using route via ({:.1}, {:.1}, {:.1}) toward flank spot ({:.1}, {:.1}) at {} ms",
            cx.me.place,
            via.x,
            via.y,
            via.z,
            spot.x,
            spot.z,
            cx.now
        );
        return State::Via { via, spot };
    }
    // A way point near the spot, out of his sight, so the way there is
    // not across his line.
    let via_query = SpotQuery {
        unseen_by: Some(him),
        column_m: crate::v026g::bots::threat::JOB_LEVELS_M,
        side: cx.bot.map_side,
        samples: num(n::SAMPLES) as usize,
        ..SpotQuery::ring(spot, num(n::VIA_MIN_M), num(n::VIA_MAX_M))
    };
    let via = cx
        .tactics
        .spots(&via_query, cx.now, 6, rng)
        .into_iter()
        .map(|s| s.at)
        .filter(|at| {
            degrees_between(facing, [at.x - him.x, at.z - him.z]) >= num(n::OFF_FACING_DEG)
                && cx.tactics.fine_goal(*at, cx.now, cx.bot.map_side)
        })
        .min_by(|a, b| {
            a.distance_xz(cx.me.feet)
                .total_cmp(&b.distance_xz(cx.me.feet))
        });
    match via {
        Some(via) if via.distance_xz(cx.me.feet) < spot.distance_xz(cx.me.feet) => {
            State::Via { via, spot }
        }
        _ => State::Approach { spot },
    }
}

#[cfg(test)]
thread_local! {
    /// [A320 bench] The job flankers' last step, by place (`SRP_BENCH_CAMPER_FLANK_ONLY`: only they hurt the camper).
    static FLANKING: std::cell::RefCell<std::collections::HashMap<Place, u32>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// [A320 bench] Whether `place` stepped a job's flank within the last 1.5 s of `now` (the bench's isolated flank test).
#[cfg(test)]
pub(crate) fn flanking(place: Place, now: u32) -> bool {
    FLANKING.with(|m| m.borrow().get(&place).is_some_and(|&t| now.saturating_sub(t) <= 1_500))
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    #[cfg(test)]
    if matches!(target, TargetRef::ThreatSpot(_)) {
        FLANKING.with(|m| m.borrow_mut().insert(cx.me.place, cx.now));
    }
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Failed("flanked too long");
    }
    let strike_at = match cx.team.orders.tdm_strike.role(cx.me.place) {
        Some(crate::v026g::bots::tdm_strike::Role::Commit { target: st, .. })
            if target == TargetRef::Place(st.enemy()) =>
        {
            Some(st.at())
        }
        _ => None,
    };
    let Some(him) = cx.point_of(target).or(strike_at) else {
        return Step::Done("he is gone from the memory");
    };
    // The team's job ended: the spot is no longer held.
    if matches!(target, TargetRef::ThreatSpot(_)) && job_line(cx, target).is_none() {
        return Step::Done("the spot is no longer held");
    }
    // Seen up and moving: he no longer holds the angle (exempt during coordinated TDM strike Commit).
    if strike_at.is_none()
        && let TargetRef::Place(who) = target
        && cx.memory.seen(who, cx.now, cx.view.clock).is_some()
        && let Some(p) = cx.view.place(who)
        && (p.speed() >= num(n::STILL_SPEED) * 2.0 || p.keys & key::CROUCH == 0)
    {
        return Step::Done("he left his angle");
    }
    let reach = num(n::REACH_M);
    let rush = cx.vulnerable_near(him) || (strike_at.is_some() && cx.flushed_near(him));
    match state {
        State::NoSpot => Step::Failed("no flank spot round the held spot"),
        State::Via { via, spot } => {
            let (via, spot) = (*via, *spot);
            if !cx.can_go(via) || !cx.tactics.fine_goal(via, cx.now, cx.bot.map_side) {
                *state = State::Approach { spot };
                return step(state, target, cx, rng);
            }
            if cx.me.feet.distance_xz(via) < reach * 1.5 {
                *state = State::Approach { spot };
            }
            let pace = if rush { Pace::Run } else { Pace::Walk };
            Step::Continue(Intent::to(via, pace).within(reach))
        }
        State::Approach { spot } => {
            let spot = *spot;
            let d = cx.me.feet.distance_xz(spot);
            if d <= reach {
                let s = rng.range(num(n::PEEK_MIN_S), num(n::PEEK_MAX_S));
                *state = State::Peek {
                    until: cx.now + (s * 1000.0) as u32,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::At(him)));
            }
            let pace = if rush {
                Pace::Run
            } else if d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                Pace::Walk
            };
            let mut intent = Intent::to(spot, pace).within(reach * 0.7);
            if !rush && d < num(n::SNEAK_M) {
                intent = intent.looking(Look::At(him));
            }
            Step::Continue(intent)
        }
        State::Peek { until } => {
            if cx.now >= *until {
                return Step::Done("flanked and watched him");
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(him)))
        }
        State::Wait { until } => {
            if cx.now >= *until {
                return Step::Done("waited him out");
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(him)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Go, SlotKey};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::{Percept, Source};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    /// The enemy at `who` seen without a break for the last `ms`.
    fn watched(s: &mut Scenario, who: Place, ms: u32) {
        let now = s.view.clock;
        let at = s.view.places[who].feet;
        let mut t = now - ms;
        while t <= now {
            s.memory.update(
                &[Percept {
                    who,
                    at,
                    error_m: 0.0,
                    time: t,
                    source: Source::Seen,
                    busy: false,
                }],
                t,
                |_| 200,
                3_000,
                20_000,
            );
            t += 200;
        }
    }

    /// Bot 0 at (25, 0, 32); enemy 1 at (55, 0, 30) facing -x (at the bot),
    /// crouched, aiming, still, seen 2 s.
    fn holder() -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 30.0), None);
        let p = &mut s.view.places[1];
        p.keys = key::CROUCH | key::AIM;
        p.yaw = kin::yaw_of([-1.0, 0.0]);
        watched(&mut s, 1, 2_000);
        s
    }

    fn flank_of(s: &Scenario) -> Option<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out.into_iter().find(|c| c.kind == PlayKind::Flank)
    }

    #[test]
    fn a_held_angle_is_a_candidate_and_one_flanker_per_holder() {
        let s = holder();
        let c = flank_of(&s).expect("a held angle is flanked");
        assert_eq!(c.target, TargetRef::Place(1));
        assert_eq!(c.rank, Rank::Fight);
        assert_eq!(
            c.slot,
            Some(SlotKey {
                kind: PlayKind::Flank,
                key: 1
            })
        );
    }

    #[test]
    fn standing_moving_not_aiming_or_only_heard_is_no_held_angle() {
        let mut s = holder();
        s.view.places[1].keys = key::AIM;
        assert!(flank_of(&s).is_none(), "standing");
        let mut s = holder();
        s.view.places[1].keys = key::CROUCH;
        assert!(flank_of(&s).is_none(), "not aiming");
        let mut s = holder();
        s.view.places[1].velocity = [2.0, 0.0];
        assert!(flank_of(&s).is_none(), "moving");
        // Seen only a moment: not yet "a while".
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 30.0), Some(Source::Seen));
        s.view.places[1].keys = key::CROUCH | key::AIM;
        assert!(flank_of(&s).is_none(), "seen 0.4 s");
        // Heard: his keys are not his to read.
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 30.0), Some(Source::Heard));
        s.view.places[1].keys = key::CROUCH | key::AIM;
        assert!(flank_of(&s).is_none(), "heard");
    }

    #[test]
    fn team_deathmatch_favours_a_flank() {
        let tdm = flank_of(&holder()).unwrap().score.get();
        let mut s = holder();
        s.view.mode = Mode::Teams(TeamMode::Batteries);
        let batteries = flank_of(&s).unwrap().score.get();
        assert!(batteries < tdm * 0.9, "{tdm} {batteries}");
    }

    #[test]
    fn with_his_facing_unknown_it_waits_watching_him() {
        // Not seen at the start (heard only): his facing is not known.
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 30.0), Some(Source::Heard));
        let mut rng = Rng::new(4);
        s.current = Some((PlayKind::Flank, TargetRef::Place(1), s.view.clock));
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut rng);
        assert!(matches!(state, State::Wait { .. }), "{state:?}");
        let st = step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
        assert!(
            matches!(st, Step::Continue(i) if i.go == Go::Stay && i.look == Look::At(Vec3::new(55.0, 0.0, 30.0))),
            "{st:?}"
        );
        s.view.clock += 9_000;
        assert_eq!(
            step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng),
            Step::Done("waited him out")
        );
    }

    /// [owner-5] A job role's offer writes its outcome to the log (`nav_log::Kind::Role`), once per role, spot, holding
    /// and outcome: asked again, the same outcome writes nothing new to the bot's log.
    #[test]
    fn a_job_offer_writes_its_outcome_to_the_log_once() {
        use crate::v026g::bots::nav_log::{Kind, Lines, NavLog};
        use crate::v026g::bots::threat::{HeldLine, Holder, Job, Picture};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let me = Vec3::new(20.0, 0.0, 35.0);
        let him = Vec3::new(60.0, 0.0, 12.0);
        s.bot(0, 0, me);
        let now = s.view.clock;
        let line = HeldLine::for_test(7, 15, him, &[Vec3::new(45.0, 0.0, 12.0)], Some(now));
        let job = Job::of(7, 15, Some(Holder { place: 0, since: now }), None);
        s.team.orders.threat = std::sync::Arc::new(Picture { held: vec![line], jobs: vec![job], ..Picture::default() });
        let mut log = NavLog::default();
        for _ in 0..3 {
            let cx = s.cx(0);
            let mut out = Vec::new();
            candidates(&cx, &mut out);
            let lines = cx.lines.take();
            let role: Vec<_> = lines.iter().filter(|(kind, _, _, _)| *kind == Kind::Role).collect();
            assert_eq!(role.len(), 1, "{lines:?}");
            let text = &role[0].2;
            assert!(text.starts_with("nav: job role flanker on ThreatSpot(7) (Flank): "), "{text}");
            let outcome = text.trim_start_matches("nav: job role flanker on ThreatSpot(7) (Flank): ");
            assert!(["offered", "no_spot", "set_aside", "dry", "low_health"].iter().any(|o| outcome.starts_with(o)), "{text}");
            Lines::write(lines, &mut log, now);
        }
        assert_eq!(log.take().len(), 1, "three asks, one line");
    }

    /// [A342a `threat.lane_goal_weight`, A342b `threat.no_lone_m`] A cued spot (2 kills, lanes along +x): a Cut whose goal is
    /// in his lanes is weighed down, one out of them is not; a PairUp on him alone is not offered, with a teammate as near
    /// it is; off, neither changes anything.
    #[test]
    fn a_cued_spots_lanes_weigh_goals_in_them_and_hold_a_lone_counter() {
        use crate::v026g::bots::threat::{HeldLine, Picture};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let him = Vec3::new(60.0, 0.0, 20.0);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
        let line = HeldLine::for_test(7, 15, him, &[Vec3::new(30.0, 0.0, 20.0), Vec3::new(30.0, 0.0, 21.0)], Some(s.view.clock));
        s.team.orders.threat = std::sync::Arc::new(Picture { held: vec![line], ..Picture::default() });
        s.enemy(15, 1, him, Some(crate::v026g::bots::know::Source::Seen));
        let (in_lane, out) = (TargetRef::Point(Vec3::new(40.0, 0.0, 20.0)), TargetRef::Point(Vec3::new(60.0, 0.0, 60.0)));
        assert_eq!(s.cx(0).lane_goal_weight(PlayKind::Cut, in_lane), 1.0);
        assert!(!s.cx(0).lone_into_cued(PlayKind::PairUp, TargetRef::Place(15)));
        s.tuning.threat.lane_goal_weight = Some(0.5);
        s.tuning.threat.no_lone_m = Some(10.0);
        assert_eq!(s.cx(0).lane_goal_weight(PlayKind::Cut, in_lane), 0.5);
        assert_eq!(s.cx(0).lane_goal_weight(PlayKind::Cut, out), 1.0);
        assert_eq!(s.cx(0).lane_goal_weight(PlayKind::Roam, in_lane), 1.0, "not one of its plays");
        assert!(s.cx(0).lone_into_cued(PlayKind::PairUp, TargetRef::Place(15)), "alone: held");
        // A teammate as near him: the pair goes.
        s.bot(1, 0, Vec3::new(22.0, 0.0, 24.0));
        assert!(!s.cx(0).lone_into_cued(PlayKind::PairUp, TargetRef::Place(15)));
    }

    #[test]
    fn the_flanker_goes_off_his_facing_and_watches_him() {
        let mut s = holder();
        let him = Vec3::new(55.0, 0.0, 30.0);
        let steps = s.run(0, PlayKind::Flank, TargetRef::Place(1), 80, 300, 3.5);
        assert!(
            steps
                .iter()
                .any(|st| matches!(st, Step::Continue(i) if i.go == Go::Stay && i.crouch && i.look == Look::At(him))),
            "{steps:?}"
        );
        assert!(matches!(steps.last(), Some(Step::Done(_))), "{steps:?}");
        // Where it ended: 15-30 m from him, well off his facing.
        let at = s.view.places[0].feet;
        let d = at.distance_xz(him);
        assert!((13.0..=32.0).contains(&d), "{at:?} {d}");
        let off = degrees_between([-1.0, 0.0], [at.x - him.x, at.z - him.z]);
        assert!(off >= 65.0, "{at:?} {off}");
        assert!(!s.tactics.in_spawn_area(at, None), "{at:?}");
    }

    #[test]
    fn flank_uses_hidden_off_axis_flank_attack_route_waypoint_as_via() {
        use crate::v026g::bots::routes::HumanRoute;
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        // Enemy at (55, 0, 10) facing south ([0, -1]); wall sits at x = 40, z = 0..25.
        let him = Vec3::new(55.0, 0.0, 10.0);
        let facing = [0.0, -1.0];
        let spot = Vec3::new(55.0, 0.0, 30.0);
        let route_wp = Vec3::new(35.0, 0.0, 18.0);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 5.0));
        s.enemy(1, 1, him, Some(Source::Seen));
        // Tagged Flank/Attack route passing through hidden off-axis waypoint behind the wall.
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 16,
            reward: 2.0,
            fight: 2.0,
            points: vec![Vec3::new(22.0, 0.0, 10.0), route_wp, Vec3::new(48.0, 0.0, 32.0)],
            roles: vec![RouteRole::Flank, RouteRole::Attack],
            ..Default::default()
        }]);
        let mut rng = Rng::new(3);
        let state = round(&s.cx(0), him, facing, &[spot], &mut rng);
        match state {
            State::Via { via, spot: s_out } => {
                assert!(
                    via.distance_xz(route_wp) < 1.0,
                    "expected hidden Flank/Attack route waypoint as via: {via:?} vs {route_wp:?}"
                );
                assert_eq!(s_out, spot);
            }
            other => panic!("expected State::Via using route waypoint: {other:?}"),
        }
        // Without any tagged routes, falls back cleanly without panicking.
        s.tactics.set_routes(vec![]);
        let fallback = round(&s.cx(0), him, facing, &[spot], &mut rng);
        assert!(matches!(fallback, State::Via { .. } | State::Approach { .. }), "{fallback:?}");
    }

    #[test]
    fn tdm_strike_commit_flanker_does_not_quick_end_on_standing_moving_enemy() {
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.bot(2, 0, Vec3::new(22.0, 0.0, 30.0));
        let him = Vec3::new(55.0, 0.0, 30.0);
        s.enemy(1, 1, him, Some(Source::Seen));
        // Enemy is standing (no CROUCH) and moving fast (>= 2 * still_speed).
        s.view.places[1].keys = 0;
        s.view.places[1].velocity = [3.5, 0.0];
        s.team.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: him },
            anchor: him,
            members: vec![2, 0], // bot 0 is slot_index = 1 (flanker)
            since: s.view.clock,
            short_since: None,
        };
        let cand = flank_of(&s).expect("commit flanker should be offered Flank");
        assert_eq!(cand.target, TargetRef::Place(1));
        assert_eq!(cand.rank, Rank::Objective);
        let mut rng = Rng::new(7);
        s.current = Some((PlayKind::Flank, TargetRef::Place(1), s.view.clock));
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut rng);
        let st = step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng);
        assert!(
            matches!(st, Step::Continue(_)),
            "strike commit flanker must NOT exit with 'he left his angle' on standing/moving enemy: {st:?}"
        );
    }

    #[test]
    fn tdm_strike_commit_flanker_skips_dead_unreachable_and_set_aside_target() {
        use crate::v026g::bots::tdm_strike::{StrikeTarget, TdmStrike};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.tuning.tdm.strike = Some(crate::v026g::bots::tuning::TdmStrikeTuning::default());
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        s.bot(2, 0, Vec3::new(22.0, 0.0, 30.0));
        let him = Vec3::new(55.0, 0.0, 30.0);
        s.enemy(1, 1, him, Some(Source::Heard));
        s.team.orders.tdm_strike = TdmStrike::Commit {
            target: StrikeTarget::Cluster { enemy: 1, at: him },
            anchor: him,
            members: vec![2, 0],
            since: s.view.clock,
            short_since: None,
        };
        assert!(flank_of(&s).is_some(), "healthy reachable target is offered");

        // Unreachable target is NOT offered.
        s.no_way_to = vec![(him, s.view.clock + 10_000)];
        assert!(flank_of(&s).is_none(), "unreachable strike target must not be offered");
        s.no_way_to.clear();

        // Set-aside target (e.g. after NoSpot failure) is NOT re-pushed.
        let aside = [(PlayKind::Flank, TargetRef::Place(1), s.view.clock + 8_000)];
        let mut cx = s.cx(0);
        cx.bot.set_aside = &aside;
        let mut out = Vec::new();
        candidates(&cx, &mut out);
        assert!(
            !out.iter().any(|c| c.kind == PlayKind::Flank),
            "set-aside strike target must not be re-pushed: {out:#?}"
        );

        // Dead enemy is NOT offered.
        s.view.places[1].alive = false;
        assert!(flank_of(&s).is_none(), "dead strike target must not be offered");
    }

    #[test]
    fn job_flank_spots_rechecks_fine_goal_when_hazard_spawns_after_cache() {
        use crate::v026g::bots::live_zones::{FieldId, FieldKind, FieldPhase, WorldField};
        use crate::v026g::bots::threat::HeldLine;
        use mapdata::{Rotation, Shape, ShapeKind};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 32.0));
        let line = HeldLine::for_test(4, 1, Vec3::new(45.0, 0.0, 30.0), &[Vec3::new(20.0, 0.0, 30.0)], Some(s.view.clock));
        let cached = job_flank_spots(&s.cx(0), &line);
        assert!(!cached.is_empty(), "field must yield at least one flank spot");
        assert!(job_spot(&s.cx(0), &line), "flank spot initially open");
        // Spawn active hazards covering every cached flank spot without waiting for TTL expiry.
        let fields: Vec<WorldField> = cached
            .iter()
            .enumerate()
            .map(|(i, &at)| WorldField {
                id: FieldId(i as u32 + 1),
                kind: FieldKind::Spring,
                shape: Shape {
                    kind: ShapeKind::Cylinder,
                    center: Vec3::new(at.x, 1.0, at.z),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(3.0, 3.0, 3.0),
                },
                phase: FieldPhase::Holding,
                hit: crate::v026g::bots::tests::standin_fields::standin_hit(),
            })
            .collect();
        let grid = s.tactics.world.grid.clone();
        s.tactics.hazards.set_fields(&fields, &grid, s.view.clock);
        assert!(!job_spot(&s.cx(0), &line), "newly-spawned hazard must invalidate cached flank spots");
        let mut rng = Rng::new(7);
        assert!(
            !matches!(round(&s.cx(0), line.at, line.facing_dir(), &cached, &mut rng), State::Via { .. } | State::Approach { .. } if cached.iter().any(|&p| !s.tactics.fine_goal(p, s.view.clock, Some(0)) && p == match round(&s.cx(0), line.at, line.facing_dir(), &cached, &mut rng) { State::Approach { spot } | State::Via { spot, .. } => spot, _ => Vec3::ZERO })),
            "round must not pick hazard-covered cached spot"
        );
    }

    #[test]
    fn flank_upgrades_pace_to_run_when_vulnerable_or_strike_flushed_near() {
        use crate::v026g::bots::know::{VulnerableCue, VulnerableKind};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(28.0, 0.0, 22.0));
        let him = Vec3::new(35.0, 0.0, 32.0); // 12.2 m away (<= 14 m vulnerable rush band)
        s.enemy(1, 1, him, Some(Source::Heard));
        let spot = Vec3::new(35.0, 0.0, 22.0); // 7.0 m from me (< sneak_m = 10.0)
        let via = Vec3::new(20.0, 0.0, 22.0); // 8.0 m from me (> reach_m * 1.5)
        let mut rng = Rng::new(5);

        // Baseline: short approach sneaks; via walks.
        let mut st_approach = State::Approach { spot };
        let Step::Continue(base_approach) = step(&mut st_approach, TargetRef::Place(1), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(base_approach.pace, Pace::Sneak);
        let mut st_via = State::Via { via, spot };
        let Step::Continue(base_via) = step(&mut st_via, TargetRef::Place(1), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(base_via.pace, Pace::Walk);

        // Active fair VulnerableCue near enemy upgrades both Approach and Via to Pace::Run.
        let now = s.view.clock;
        s.team.note_vulnerable(
            VulnerableCue { who: 1, at: him, kind: VulnerableKind::PinPull, ready_at: now, until: now + 1_500 },
            now,
        );
        let mut st_approach_v = State::Approach { spot };
        let Step::Continue(vuln_approach) = step(&mut st_approach_v, TargetRef::Place(1), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(vuln_approach.pace, Pace::Run);
        let mut st_via_v = State::Via { via, spot };
        let Step::Continue(vuln_via) = step(&mut st_via_v, TargetRef::Place(1), &s.cx(0), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(vuln_via.pace, Pace::Run);
    }
}
