//! Play 9: Crossfire (`player_bots_behaviour.md` §3): two bots cover one
//! choke from angles at least 60 degrees apart, so whoever comes through
//! is under fire from two sides and cannot face both.
//!
//! A choke is an exit of the enemy base (`Tactics::exits`) or a known
//! enemy's last place. Each choke has two slots (A and B), so two bots at
//! most cover one. The play does not know which slot its bot holds, nor
//! reads the other bot's play: it reads where the teammates stand (a
//! teammate's place is known). A teammate already in the choke's ring is
//! the other half: the spot is chosen at least `apart_deg` round the choke
//! from him. Two bots starting at once may pick close spots; then the one
//! of the higher place picks again (`Hold` and `Going` check it).
//!
//! The spot: 15-30 m from the choke with a sight line to it, higher ground
//! preferred, never in a spawn area. Held crouched, looking at the choke,
//! for a drawn while.

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Num, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations, goals,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input, Score};
use crate::v026g::bots::objective::ByMode;
use crate::v026g::bots::tactics::{SpotQuery, Tactics};
use crate::v026g::bots::fairness::Basis;
use crate::v026g::bots::threat::{HeldLine, Role};

/// The slot keys of the team job's pinners (K2) start here: one pinner a
/// held spot.
const JOB_KEY: u32 = 2_000_000;
/// A pinner of a job holds above this health: the play's own gate.
const JOB_HEALTH: f32 = 0.35;
/// The pinner's spot lies this far inside the held spot's reach at most, m:
/// at the edge of where he kills (his longest kill and 15 m more).
const PIN_DEPTH_M: f32 = 15.0;
/// [A192] The walk to a choke is timed at the client's walk cap, m/s (rev 76:
/// 3.71 m/s times 1 + the movement modifiers, `motor.rs`; a sprint is 5.3).
pub(crate) const WALK_M_S: f32 = mapdata::controller::jump::WALK_CAP_MS;

super::num::numbers! { Crossfire {
    /// The spot: this far from the choke, metres.
    SPOT_MIN_M = 15.0,
    SPOT_MAX_M = 30.0,
    /// Two spots at least this far apart round the choke, degrees.
    APART_DEG = 60.0,
    /// A teammate this near the choke is the other half, metres.
    PARTNER_M = 35.0,
    /// Higher ground: weight per metre above the choke.
    PREFER_HIGH = 0.3,
    /// Spots on the storeys over the anchor are looked at up to this many metres
    /// over it (0: only the floor the grid finds, at most 2 m over it). GUESS: 8 m,
    /// a storey or two (the players' heights span 9-18 m a map); V-S2a.
    UP_M = 8.0,
    /// A known enemy's last place is a choke this near the bot, metres.
    ENEMY_CHOKE_M = 60.0,
    REACH_M = 2.0,
    SNEAK_M = 8.0,
    /// Held this long, seconds: Team Deathmatch (long holds pay there),
    /// the battery modes (brief).
    HOLD_TDM_MIN_S = 20.0,
    HOLD_TDM_MAX_S = 40.0,
    HOLD_BATTERIES_MIN_S = 10.0,
    HOLD_BATTERIES_MAX_S = 20.0,
    /// The score times this by mode.
    WEIGHT_TDM = 1.0,
    WEIGHT_BATTERIES = 0.7,
    /// Timed batteries: as the plain ones until a bench says otherwise (it was
    /// `weight_batteries` there).
    WEIGHT_TIMED = 0.7,
    /// Research: Team Deathmatch's until a bench says otherwise (a fight for the map around the units).
    WEIGHT_RESEARCH = 1.0,
    /// Artifact Hunt: Team Deathmatch's until a bench says otherwise.
    WEIGHT_HUNT = 1.0,
    GIVE_UP_S = 70.0,
    /// A spot too near the other half's is chosen again at most this often.
    REPICK_EVERY_S = 3.0,
    SAMPLES = 64.0,
    /// A choke's static spots (in sight of it, out of the spawn areas) are looked
    /// for once and kept this long for the whole team, seconds: the play is
    /// offered only where one is fine for the bot, as the commander polls
    /// each second. Dynamic chokes stay capped at 15 s in `spots_by`.
    SPOTS_KEEP_S = 60.0,
}}

/// Its weight in each mode.
pub(crate) const WEIGHT: ByMode<Num> = ByMode {
    tdm: n::WEIGHT_TDM,
    batteries: n::WEIGHT_BATTERIES,
    timed: n::WEIGHT_TIMED,
    research: n::WEIGHT_RESEARCH,
    hunt: n::WEIGHT_HUNT,
};
/// Its hold at the spot, the shortest and the longest, in each mode: both battery modes have the batteries', Research
/// and Artifact Hunt Team Deathmatch's.
pub(crate) const HOLD_S: ByMode<(Num, Num)> = ByMode {
    tdm: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
    batteries: (n::HOLD_BATTERIES_MIN_S, n::HOLD_BATTERIES_MAX_S),
    timed: (n::HOLD_BATTERIES_MIN_S, n::HOLD_BATTERIES_MAX_S),
    research: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
    hunt: (n::HOLD_TDM_MIN_S, n::HOLD_TDM_MAX_S),
};

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![
            considerations::personality(),
            considerations::holding(),
            considerations::not_behind_late(),
            considerations::near(200.0),
            considerations::health_above(0.35),
            // Best with one friend there already (the other half); two or
            // more there is crowded.
            Consideration::new(
                Input::FriendsNearTarget,
                0.0,
                3.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.6), (0.34, 1.0), (0.67, 0.3), (1.0, 0.1)],
                },
            ),
            considerations::cooldown(30.0),
            considerations::runtime(60.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Crossfire,
    family: Family::Hold,
    seeks_fight: true,
    holds_angle: true,
    takes_post: true,
    keeps_alive: false,
    attacks_container: false,
    // A mate has the other angle.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// Modest score factor for own-side `Camp | High` route vantage chokes (keeps them below
/// direct enemy exits and active track chokes).
const CAMP_HIGH_SCORE_FACTOR: f32 = 0.82;

/// The candidate's score times the mode's weight (`weight_tdm`,
/// `weight_batteries`, `weight_timed`): the players' research favours the
/// play in one mode.
fn weighed(cx: &Ctx, mut c: Candidate) -> Option<Candidate> {
    let weight = cx.num(cx.view.objective().by_mode(WEIGHT)?);
    let point_factor = if matches!(c.target, TargetRef::Point(_)) {
        CAMP_HIGH_SCORE_FACTOR
    } else {
        1.0
    };
    c.score = Score::new(c.score.get() * weight * point_factor);
    (!c.score.is_zero()).then_some(c)
}

/// Whether this bot has a spot for a job's pinner role on `line`: it runs that pin already, or has a fine spot round
/// him out of the lanes. The role's offer asks it, and [fix-team 1] the
/// staffing asks it of each mate before it gives the role (`threat::JobTeam::spot`).
pub(crate) fn job_spot(cx: &Ctx, line: &HeldLine) -> bool {
    let target = TargetRef::ThreatSpot(line.id);
    let choke = Choke { target, at: line.at, job: job_at(cx, target, line.at) };
    matches!(cx.bot.current, Some((PlayKind::Crossfire, TargetRef::ThreatSpot(id), _)) if id == line.id)
        || has_fine_spot(cx, &choke)
}

/// Deterministic slot key offset for a `TargetRef::Point` choke (e.g. a `Camp | High` route anchor),
/// staying strictly below `JOB_KEY / 2`.
fn point_choke_key(at: Vec3) -> u32 {
    let gx = (at.x.round() as i32 as u32).wrapping_mul(0x9E37_79B1);
    let gz = (at.z.round() as i32 as u32).wrapping_mul(0x85EB_CA77);
    2_000 + ((gx ^ gz) % 400_000)
}

/// The choke's number for its slots.
fn choke_key(target: TargetRef) -> Option<u32> {
    match target {
        TargetRef::Exit(index) => Some(index as u32),
        TargetRef::Place(who) => Some(1_000 + who as u32),
        TargetRef::Point(at) => Some(point_choke_key(at)),
        _ => None,
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    // [K2] The team's job on a held spot gives this bot the pin: hold him
    // from the edge of his reach, out of his lanes, while the flanker goes
    // round (F.E.A.R.'s suppress while others flank).
    // Offered only where a spot is fine for it now, as the plain one
    // (taking it to find none fails at once, then the cooldown).
    if let Some((job, Role::Pinner, line)) = cx.team.orders.threat.job_of(cx.me.place) {
        let has_spot = job_spot(cx, line);
        #[cfg(test)]
        if !has_spot {
            let target = TargetRef::ThreatSpot(line.id);
            let choke = Choke { target, at: line.at, job: job_at(cx, target, line.at) };
            crate::v026g::bots::threat::no_spot_why(cx.me.place, Role::Pinner, why_no_fine_spot(cx, &choke));
            crate::v026g::bots::threat::no_spot_centre(Role::Pinner, &cx.tactics.world.grid, line.at);
        }
        out.extend(cx.job_offer(Role::Pinner, PlayKind::Crossfire, TargetRef::ThreatSpot(line.id), JOB_KEY + job.spot, JOB_HEALTH, has_spot));
    }
    // [threat.breach] A Breach's pinner: the same pin while its crossers go (F.E.A.R.'s suppress while others advance).
    if cx.tuning.threat.breach.is_some()
        && let Some((b, crate::v026g::bots::breach::BreachRole::Pinner)) = crate::v026g::bots::breach::role_in(&cx.team.orders.breaches, cx.me.place)
        && let Some(line) = cx.team.orders.threat.line(b.spot)
    {
        let target = TargetRef::ThreatSpot(line.id);
        let choke = Choke { target, at: line.at, job: job_at(cx, target, line.at) };
        let has_spot = matches!(cx.bot.current, Some((PlayKind::Crossfire, TargetRef::ThreatSpot(id), _)) if id == line.id)
            || has_fine_spot(cx, &choke);
        out.extend(cx.job_offer(Role::Pinner, PlayKind::Crossfire, target, JOB_KEY + b.spot, JOB_HEALTH, has_spot));
    }
    // A crossfire needs two: some teammate alive, and the bot must pass bot-level gates before scanning chokes.
    if cx.view.mates_of(cx.me.scope()).all(|p| p.place == cx.me.place)
        || !cx.bot_can_offer(PlayKind::Crossfire)
        || cx.view.objective().by_mode(WEIGHT).is_none_or(|weight| cx.num(weight) <= 0.0)
    {
        return;
    }
    let mut chokes: Vec<TargetRef> = Vec::new();
    if let Some(enemy) = cx.bot.map_side.and_then(|side| cx.enemy_side(side)) {
        chokes.extend((0..cx.tactics.exits(enemy).len()).map(TargetRef::Exit));
    }
    let far = cx.num(n::ENEMY_CHOKE_M);
    let mut has_track_choke = false;
    for track in cx.memory.tracks() {
        // A last known place, not one seen now: the reflex has those.
        if cx.memory.seen(track.who, cx.now, cx.view.clock).is_none()
            && track.at.distance_xz(cx.me.feet) <= far
            && !cx.tactics.in_spawn_area(track.at, None)
        {
            // [A192] A new crossfire only on a place the team's own senses gave
            // within the owner's 15 s rule (`fairness::Basis::Fresh`); a running one keeps its choke below.
            if Basis::of(track, cx.now) != Basis::Fresh {
                #[cfg(test)]
                bench::refused(cx.me.side);
                continue;
            }
            has_track_choke = true;
            chokes.push(TargetRef::Place(track.who));
        }
    }
    // The running one stays while it has a place.
    let running = match cx.bot.current {
        Some((PlayKind::Crossfire, t, _)) => Some(t),
        _ => None,
    };
    if running.is_none() && !has_track_choke {
        // At most 2 prioritized `Camp | High` anchors from `goals::camp_high_anchors`.
        for &anchor in super::goals::camp_high_anchors(cx).iter() {
            chokes.push(TargetRef::Point(anchor));
        }
    }
    if let Some(t) = running
        && !chokes.contains(&t)
        && choke_key(t).is_some()
        && cx.point_of(t).is_some()
    {
        chokes.push(t);
    }
    // ... and is the only one offered: a crossfire is held on its choke
    // until it ends, not moved to each enemy's newer last place. Moved, the
    // bots chased (bench, one side so: deaths past half way +8 a run and
    // K/D −0.047 ± 0.022; kept: K/D +0.016 ± 0.024; §3.2).
    if let Some(t) = running {
        chokes.retain(|c| *c == t);
    }
    for choke in chokes {
        let Some(key) = choke_key(choke) else {
            continue;
        };
        if cx.set_aside(PlayKind::Crossfire, choke) || cx.lone_into_cued(PlayKind::Crossfire, choke) {
            continue;
        }
        // Offered only where a spot is fine for it now: taking it to find
        // none ended it within the second (the audit's churn: "no spot
        // round the choke", mostly round a known enemy's last place).
        if running != Some(choke)
            && choke_of(cx, choke).is_none_or(|c| !has_fine_spot(cx, &c))
        {
            continue;
        }
        for half in 0..2 {
            out.extend(
                cx.candidate(PlayKind::Crossfire, choke, Some(key * 2 + half))
                    .and_then(|c| weighed(cx, c)),
            );
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// No spot was found.
    NoSpot,
    Going {
        spot: Vec3,
        checked: u32,
    },
    Hold {
        spot: Vec3,
        until: u32,
        checked: u32,
    },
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

/// The degrees round `choke` between `a` and `b`.
fn round(choke: Vec3, a: Vec3, b: Vec3) -> f32 {
    degrees_between(
        [a.x - choke.x, a.z - choke.z],
        [b.x - choke.x, b.z - choke.z],
    )
}

/// The teammates in the choke's ring (the other half): (place, where).
///
/// Off `commit.crossfire_apart_mates`: every teammate within `partner_m` of
/// the choke, where it stands (one passing by counts). On [A192]: the
/// teammates running Crossfire on this choke, at the point each means to be
/// at (its claim, else its feet), within `partner_m` of the choke.
fn halves(cx: &Ctx, choke: &Choke) -> Vec<(Place, Vec3)> {
    let near = cx.num(n::PARTNER_M);
    let mates = cx.view.mates_of(cx.me.scope()).filter(|p| p.place != cx.me.place);
    mates
        .filter(|p| cx.team.running.crossfiring.contains(&(p.place, choke.target)))
        .map(|p| {
            let at = cx
                .team
                .claims_of_others(cx.me.place, cx.now)
                .find(|c| c.who == p.place)
                .map_or(p.feet, |c| c.at);
            (p.place, at)
        })
        .filter(|(_, at)| at.distance_xz(choke.at) <= near)
        .collect()
}

/// The spots to cover `choke` from that stay so for a while, best first:
/// in sight of it, outside every spawn area; found once for the side and
/// kept `spots_keep_s`.
fn spots_by(cx: &Ctx, choke: &Choke) -> std::sync::Arc<Vec<Vec3>> {
    let num = |number| cx.num(number);
    // A job's pin on a held spot (K2): its own ring, at the edge of his reach.
    let static_choke = matches!(choke.target, TargetRef::Exit(_) | TargetRef::Point(_));
    let (job, choke) = (choke.job, choke.at);
    let kind = PlayKind::Crossfire as u32 + if job.is_some() { 1_000 } else { 0 };
    let key = Tactics::spot_key(kind, cx.bot.map_side, choke);
    let base_keep = (num(n::SPOTS_KEEP_S) * 1000.0) as u32;
    let keep = if static_choke { base_keep } else { base_keep.min(15_000) };
    cx.tactics.spots_kept(key, cx.now, keep, || {
        let query = choke_query(cx, job, choke);
        let mut rng = Rng::new(key ^ u64::from(cx.now));
        cx.tactics
            .spots(&query, cx.now, query.samples, &mut rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|at| !cx.tactics.in_spawn_area(*at, None))
            .collect()
    })
}

/// The spot query of [`spots_by`] round `choke` (a job's pin ring with `job`).
fn choke_query(cx: &Ctx, job: Option<&HeldLine>, choke: Vec3) -> SpotQuery {
    let num = |number| cx.num(number);
    let (min_m, max_m) = match job {
        Some(line) => pin_ring(cx, line),
        None => (num(n::SPOT_MIN_M), num(n::SPOT_MAX_M)),
    };
    SpotQuery {
        sight_to: Some(choke),
        prefer_high: num(n::PREFER_HIGH),
        up_m: num(n::UP_M),
        down_m: 0.0,
        // [fix-team D5] A job's pin spots on the ground round him, not only at his height.
        column_m: if job.is_some() { crate::v026g::bots::threat::JOB_LEVELS_M } else { 0.0 },
        side: cx.bot.map_side,
        samples: num(n::SAMPLES) as usize,
        exposure: Some(cx.tuning.cover.hold_exposure),
        ..SpotQuery::ring(choke, min_m, max_m)
    }
}

/// What a crossfire covers: the choke's point, and the held line when it is
/// a job's pin (K2, a `TargetRef::ThreatSpot` with `job` on), found by the
/// spot's id once ([`choke_of`]).
#[derive(Clone, Copy)]
struct Choke<'a> {
    /// What the play covers ([A192] the teammates on the same one are its
    /// other half).
    target: TargetRef,
    at: Vec3,
    job: Option<&'a HeldLine>,
}

/// The choke of `target` now, if it has a place.
fn choke_of<'a>(cx: &Ctx<'a>, target: TargetRef) -> Option<Choke<'a>> {
    let at = cx.point_of(target)?;
    Some(Choke { target, at, job: job_at(cx, target, at) })
}

/// The held line a crossfire on `target` (at `at`) pins as a job (K2): by the spot's id.
fn job_at<'a>(cx: &Ctx<'a>, target: TargetRef, _at: Vec3) -> Option<&'a HeldLine> {
    #[cfg(test)]
    if cx.team.orders.threat.line_by_spot(_at).is_some_and(|l| target != TargetRef::ThreatSpot(l.id)) {
        crate::v026g::bots::threat::count(crate::v026g::bots::threat::Count::CrossfireChokeOnSpot);
    }
    match target {
        TargetRef::ThreatSpot(id) => cx.team.orders.threat.line(id),
        _ => None,
    }
}

/// The pinner's ring round a held spot: from [`PIN_DEPTH_M`] inside his
/// reach to his reach, never nearer than the play's own nearest.
fn pin_ring(cx: &Ctx, line: &HeldLine) -> (f32, f32) {
    let min_m = cx.num(n::SPOT_MIN_M);
    let max_m = line.reach_m.max(min_m + 5.0);
    ((max_m - PIN_DEPTH_M).max(min_m), max_m)
}

/// Of [`spots_by`], those this bot may take now, best first: fine goals it
/// has a way to ([`Ctx::reachable`], no search lately proved none),
/// `apart_deg` round the choke from every teammate in its ring.
fn fine_spots(cx: &Ctx, choke: &Choke) -> Vec<Vec3> {
    let apart = cx.num(n::APART_DEG);
    let others = halves(cx, choke);
    let spots = spots_by(cx, choke);
    // The bench's count: the spots of a pick left out for a held line.
    #[cfg(test)]
    if out_of_lines(cx, choke) {
        let refused = spots.iter().filter(|at| cx.team.orders.threat.line_at(**at).is_some()).count();
        crate::v026g::bots::threat::count_n(crate::v026g::bots::threat::Count::CrossfireSpotRefused, refused as u64);
    }
    spots.iter().copied().filter(|at| is_fine(cx, choke, apart, &others, *at)).collect()
}

/// Whether this choke's spots keep out of the held lines (K3).
fn out_of_lines(_cx: &Ctx, _choke: &Choke) -> bool {
    true
}

/// Whether [`fine_spots`] has one: scans non-storey spots first (0 pierce raycasts in
/// `exposed_climb`) before storey spots, stopping at the first that passes.
fn has_fine_spot(cx: &Ctx, choke: &Choke) -> bool {
    let apart = cx.num(n::APART_DEG);
    let others = halves(cx, choke);
    let spots = spots_by(cx, choke);
    super::goals::any_fine_spot(&spots, choke.at, |at| is_fine(cx, choke, apart, &others, at))
}

/// Why [`has_fine_spot`] found none (the bench's class): the test that left the most of the choke's spots out
/// ([`is_fine`]'s tests, in its order), or none sampled.
#[cfg(test)]
fn why_no_fine_spot(cx: &Ctx, choke: &Choke) -> &'static str {
    let apart = cx.num(n::APART_DEG);
    let others = halves(cx, choke);
    let fails: Vec<&'static str> = spots_by(cx, choke)
        .iter()
        .map(|&at| {
            if !cx.tactics.fine_goal(at, cx.now, cx.bot.map_side) {
                "not_fine_goal"
            } else if !cx.may_wait_at(at) {
                "by_their_base"
            } else if out_of_lines(cx, choke) && cx.team.orders.threat.line_at(at).is_some() {
                "in_held_line"
            } else if !others.iter().all(|(_, o)| round(choke.at, at, *o) >= apart) {
                "near_a_mate_round"
            } else if cx.spot_taken(at, super::goals::APART_M) {
                "taken"
            } else if !cx.can_go(at) {
                "no_way"
            } else {
                "exposed_climb"
            }
        })
        .collect();
    if fails.is_empty() {
        // None sampled: which stage of the spot query lost them (its own rng).
        let mut rng = Rng::new(u64::from(cx.now) ^ 0x5eed);
        return match cx.tactics.spots_why(&choke_query(cx, choke.job, choke.at), cx.now, &mut rng) {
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

/// Whether the bot may take `at` now: a fine goal it has a way to, `apart`
/// degrees round the choke from every teammate in its ring (`others`).
fn is_fine(cx: &Ctx, choke: &Choke, apart: f32, others: &[(Place, Vec3)], at: Vec3) -> bool {
    cx.fine_post(at)
        // Never in a held spot's lanes (K3, and a job's pin): where he
        // killed is where the next one dies.
        && !(out_of_lines(cx, choke) && cx.team.orders.threat.line_at(at).is_some())
        && others.iter().all(|(_, o)| round(choke.at, at, *o) >= apart)
        && cx.can_go(at)
        && !cx.exposed_climb(at, choke.at)
}

/// A spot for the choke, `apart_deg` from every teammate in its ring.
fn pick(cx: &Ctx, choke: &Choke, rng: &mut Rng) -> Option<Vec3> {
    // [posts apart] Apart by bearing from the teammates' HoldExit and Cut posts round the choke too (its halves are its own).
    let fine = super::goals::apart_from_posts(cx, PlayKind::Crossfire, choke.at, fine_spots(cx, choke));
    let fine = super::goals::perch_first(cx, choke.at, rng, fine);
    // Among the best three, any (not always the best: hard to read).
    let n = fine.len().min(3);
    (n > 0).then(|| fine[rng.below(n)])
}

/// Whether a teammate of a lower place stands within `apart_deg` of `spot`
/// round the choke: this bot then picks again.
fn crowded(cx: &Ctx, choke: &Choke, spot: Vec3) -> bool {
    let apart = cx.num(n::APART_DEG);
    halves(cx, choke)
        .iter()
        .any(|(place, o)| *place < cx.me.place && round(choke.at, spot, *o) < apart)
}

/// Whether the bot checks now that its spot is apart from the other half:
/// every `repick_every_s`; [A192] with `commit.crossfire_apart_mates` only
/// within `sneak_m` of the spot (on the way, the halves still move).
fn check_apart(cx: &Ctx, checked: u32, spot: Vec3) -> bool {
    let num = |number| cx.num(number);
    let every = (num(n::REPICK_EVERY_S) * 1000.0) as u32;
    cx.now >= checked + every && cx.me.feet.distance_xz(spot) <= num(n::SNEAK_M)
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let Some(choke) = choke_of(cx, target) else {
        return State::NoSpot;
    };
    match pick(cx, &choke, rng) {
        Some(spot) => State::Going { spot, checked: cx.now },
        None => State::NoSpot,
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Done("covered the choke long enough");
    }
    let Some(choke) = choke_of(cx, target) else {
        return Step::Done("the choke is gone");
    };
    // The team's job ended: the spot is no longer held.
    if matches!(target, TargetRef::ThreatSpot(_)) && choke.job.is_none() {
        return Step::Done("the spot is no longer held");
    }
    let reach = num(n::REACH_M);
    match state {
        // A job's pin has one slot a spot and no other half: a teammate by
        // the spot (its flanker, most often) is no reason to move or end
        // (the bench: pins ended "no spot apart from the other half" 3 s in).
        State::Going { spot, checked } | State::Hold { spot, checked, .. }
            if check_apart(cx, *checked, *spot) && choke.job.is_none() && crowded(cx, &choke, *spot) =>
        {
            *checked = cx.now;
            let Some(new) = pick(cx, &choke, rng) else {
                return Step::Failed("no spot apart from the other half");
            };
            *state = State::Going {
                spot: new,
                checked: cx.now,
            };
            Step::Continue(Intent::to(new, cx.pace_toward(new)).within(reach))
        }
        State::NoSpot => Step::Failed("no spot round the choke"),
        State::Going { spot, checked } => {
            // Its spot proved no way to: another of the fine ones (none:
            // kept, and the think leaves the play, `goal_shut`).
            if goals::repick_if_shut(cx, spot, || pick(cx, &choke, rng)) {
                *checked = cx.now;
            }
            let spot = *spot;
            let d = cx.me.feet.distance_xz(spot);
            if d <= reach {
                let Some((lo, hi)) = cx.view.objective().by_mode(HOLD_S) else {
                    return Step::Failed("a hold of two teams alone");
                };
                let (lo, hi) = (num(lo), num(hi));
                let s = rng.range(lo, hi);
                *state = State::Hold {
                    spot,
                    until: cx.now + (s * 1000.0) as u32,
                    checked: cx.now,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::At(choke.at)));
            }
            let pace = if d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                cx.pace_toward(spot)
            };
            Step::Continue(Intent::to(spot, pace).within(reach * 0.7))
        }
        State::Hold { until, .. } => {
            if cx.now >= *until {
                return Step::Done("held the crossfire");
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(choke.at)))
        }
    }
}

/// [A192] The bench's Crossfire arrivals (test builds): a bot's walk to its spot ended there, kept apart from the bots'
/// notes (which the decisions' digest hashes) and written by the bench's notes dump (`tests/tallies/carry.rs`).
#[cfg(test)]
pub(crate) mod bench {
    use std::cell::RefCell;

    use crate::v026g::bots::side::{Side, column};

    thread_local! {
        static ARRIVED: RefCell<Vec<(usize, u32)>> = const { RefCell::new(Vec::new()) };
        static REFUSED: std::cell::Cell<[u64; 2]> = const { std::cell::Cell::new([0; 2]) };
    }

    /// A last known place a bot of `side` left out as a new crossfire's choke: not sensed within 15 s.
    pub(super) fn refused(side: Side) {
        REFUSED.with(|r| {
            let mut n = r.get();
            n[column(side)] += 1;
            r.set(n);
        });
    }

    /// Those so far on this thread, by team.
    pub(crate) fn refused_counts() -> [u64; 2] {
        REFUSED.with(std::cell::Cell::get)
    }

    /// The bot at `place` reached its spot at `now`.
    pub(crate) fn arrived(place: usize, now: u32) {
        ARRIVED.with(|a| a.borrow_mut().push((place, now)));
    }

    /// The arrivals since the last take.
    pub(crate) fn take() -> Vec<(usize, u32)> {
        ARRIVED.with(|a| std::mem::take(&mut *a.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    fn crossfires(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn each_exit_has_two_slots_and_a_lone_bot_has_none() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        assert!(crossfires(&s, 0).is_empty(), "no teammate: no crossfire");
        s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
        let out = crossfires(&s, 0);
        let exits = s.tactics.exits(1).len();
        assert!(exits > 0);
        assert_eq!(out.len(), exits * 2, "{out:#?}");
        for c in &out {
            assert_eq!(c.rank, Rank::Fight);
            let TargetRef::Exit(i) = c.target else {
                panic!("{c:?}")
            };
            let key = c.slot.unwrap().key;
            assert!(key == i as u32 * 2 || key == i as u32 * 2 + 1, "{c:?}");
        }
        // On cooldown: none.
        s.last_ran.push((PlayKind::Crossfire, s.view.clock - 5_000));
        assert!(crossfires(&s, 0).is_empty());
    }

    #[test]
    fn the_second_bot_covers_the_choke_from_sixty_degrees_off_the_first() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let choke = s.tactics.exits(1)[0];
        // The first half already 20 m from the choke, toward our side.
        let first = Vec3::new(choke.x - 20.0, 0.0, choke.z.min(38.0));
        s.bot(2, 0, first);
        s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
        let steps = s.run(0, PlayKind::Crossfire, TargetRef::Exit(0), 80, 300, 3.5);
        let held = steps
            .iter()
            .any(|st| matches!(st, Step::Continue(i) if i.go == Go::Stay && i.crouch && i.look == Look::At(choke)));
        assert!(held, "{steps:?}");
        let at = s.view.places[0].feet;
        let d = at.distance_xz(choke);
        assert!((13.0..=32.0).contains(&d), "{at:?} {d}");
        let apart = round(choke, at, first);
        assert!(apart >= 59.0, "{at:?} {first:?} {apart}");
        assert!(!s.tactics.in_spawn_area(at, None));
    }

    #[test]
    fn team_deathmatch_favours_a_crossfire_and_holds_it_longer() {
        let score = |mode| {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
            s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
            crossfires(&s, 0)[0].score.get()
        };
        let (tdm, batteries) = (score(Mode::Teams(TeamMode::TeamDeathmatch)), score(Mode::Teams(TeamMode::Batteries)));
        assert!(batteries < tdm * 0.8, "{tdm} {batteries}");
        // The hold: 20-40 s in Team Deathmatch, 10-20 s in the battery modes.
        for (mode, lo, hi) in [
            (Mode::Teams(TeamMode::TeamDeathmatch), 20_000, 40_000),
            (Mode::Teams(TeamMode::Batteries), 10_000, 20_000),
        ] {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
            s.bot(2, 0, Vec3::new(20.0, 0.0, 38.0));
            let mut rng = Rng::new(2);
            s.current = Some((PlayKind::Crossfire, TargetRef::Exit(0), s.view.clock));
            let mut state = start(TargetRef::Exit(0), &s.cx(0), &mut rng);
            let State::Going { spot, .. } = state else {
                panic!("{state:?}")
            };
            s.view.places[0].feet = spot;
            step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng);
            let State::Hold { until, .. } = state else {
                panic!("{state:?}")
            };
            let left = until - s.view.clock;
            assert!((lo..=hi).contains(&left), "{mode:?} {left}");
        }
    }

    #[test]
    fn a_running_crossfire_is_offered_on_its_own_choke_only() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
        // An enemy heard 30 m off: his last place is a choke too.
        s.enemy(5, 1, Vec3::new(60.0, 0.0, 35.0), Some(Source::Heard));
        let all = crossfires(&s, 0);
        let exit = TargetRef::Exit(0);
        assert!(all.iter().any(|c| c.target == TargetRef::Place(5)), "{all:#?}");
        assert!(all.iter().any(|c| c.target == exit), "{all:#?}");
        // Running on the exit, it is not moved to his place.
        s.current = Some((PlayKind::Crossfire, exit, s.view.clock));
        let out = crossfires(&s, 0);
        assert_eq!(out.len(), 2, "{out:#?}");
        assert!(out.iter().all(|c| c.target == exit), "{out:#?}");
    }

    #[test]
    fn a_crossfire_on_a_last_known_place_outlives_the_memory_of_him_only_when_the_switch_is_on() {
        let place = TargetRef::Place(5);
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
        s.enemy(5, 1, Vec3::new(60.0, 0.0, 35.0), Some(Source::Heard));
        let at = s.cx(0).point_of(place).expect("his place is known");
        // Running on it; the memory then forgets him (no track).
        s.current = Some((PlayKind::Crossfire, place, s.view.clock));
        let now = s.view.clock;
        s.memory = Default::default();
        let offered = |s: &Scenario| crossfires(s, 0).iter().any(|c| c.target == place);
        // Without a held choke: no point, no choke, the play is no longer offered.
        assert!(s.cx(0).point_of(place).is_none());
        assert!(!offered(&s));
        // With a held choke: kept where the play began, for crossfire_point_s.
        s.held_choke = Some((5, at, now));
        assert_eq!(s.cx(0).point_of(place), Some(at));
        assert!(offered(&s));
        // Another enemy's place is not that point.
        assert!(s.cx(0).point_of(TargetRef::Place(6)).is_none());
        // Past the cap it is gone again.
        s.view.clock = now + (s.tuning.commit.crossfire_point_s * 1000.0) as u32 + 1;
        assert!(s.cx(0).point_of(place).is_none());
    }

    /// The offer asks whether a fine spot exists; it says what the list does,
    /// for every exit, with teammates near or far and with every spot proved
    /// no way to (the list then empty).
    #[test]
    fn the_offer_finds_a_spot_when_the_list_has_one() {
        for mate in [Vec3::new(20.0, 0.0, 38.0), Vec3::new(70.0, 0.0, 5.0)] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
            s.bot(2, 0, mate);
            let mut any = 0;
            for &choke in &s.tactics.exits(1).to_vec() {
                let at = Choke { target: TargetRef::Exit(0), at: choke, job: None };
                let list = fine_spots(&s.cx(0), &at);
                assert_eq!(has_fine_spot(&s.cx(0), &at), !list.is_empty(), "{choke:?}");
                any += list.len();
                // Every one of them proved no way to: none left, both ways.
                s.no_way_to = list.iter().map(|&at| (at, s.view.clock + 5_000)).collect();
                assert!(fine_spots(&s.cx(0), &at).is_empty(), "{choke:?}");
                assert!(!has_fine_spot(&s.cx(0), &at), "{choke:?}");
                s.no_way_to.clear();
            }
            assert!(any > 0, "the scenario has fine spots");
        }
    }

    #[test]
    fn of_two_bots_too_close_the_higher_place_picks_again() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let choke = s.tactics.exits(1)[0];
        let near = Vec3::new(choke.x - 20.0, 0.0, choke.z.min(38.0));
        s.bot(0, 0, near);
        s.bot(3, 0, near + Vec3::new(0.0, 0.0, -1.0));
        s.team.running.crossfiring = vec![(0, TargetRef::Exit(0)), (3, TargetRef::Exit(0))];
        let choke = Choke { target: TargetRef::Exit(0), at: choke, job: None };
        assert!(crowded(&s.cx(3), &choke, s.view.places[3].feet));
        assert!(!crowded(&s.cx(0), &choke, s.view.places[0].feet));
    }

    /// [A192] A new crossfire goes on a last known place only while the team sensed
    /// him within 15 s; a running one keeps its choke.
    #[test]
    fn a_new_crossfire_needs_a_place_sensed_within_15_s() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
        s.enemy(5, 1, Vec3::new(60.0, 0.0, 35.0), Some(Source::Heard));
        let place = TargetRef::Place(5);
        assert!(crossfires(&s, 0).iter().any(|c| c.target == place), "heard 0.4 s ago: a choke");
        s.view.clock += 16_000;
        if s.cx(0).point_of(place).is_none() {
            return; // the memory let him go: nothing left to gate
        }
        assert!(crossfires(&s, 0).iter().all(|c| c.target != place), "16 s on: no new crossfire there");
        s.current = Some((PlayKind::Crossfire, place, s.view.clock - 2_000));
        assert!(crossfires(&s, 0).iter().any(|c| c.target == place), "a running one keeps its choke");
    }

    /// [A192] A teammate by the choke on another play is no other half; one on a Crossfire of the same
    /// choke is, at the point it means to be at (its claim).
    #[test]
    fn the_other_half_is_a_mate_on_the_same_choke_at_its_claimed_spot() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let at = s.tactics.exits(1)[0];
        let near = Vec3::new(at.x - 20.0, 0.0, at.z.min(38.0));
        s.bot(0, 0, near);
        s.bot(3, 0, near + Vec3::new(0.0, 0.0, -1.0));
        let choke = Choke { target: TargetRef::Exit(0), at, job: None };
        assert!(halves(&s.cx(3), &choke).is_empty(), "a mate on no Crossfire is no half");
        assert!(!crowded(&s.cx(3), &choke, s.view.places[3].feet));
        s.team.running.crossfiring = vec![(0, TargetRef::Exit(1))];
        assert!(halves(&s.cx(3), &choke).is_empty(), "a Crossfire of another choke is no half");
        s.team.running.crossfiring = vec![(0, TargetRef::Exit(0))];
        assert_eq!(halves(&s.cx(3), &choke), vec![(0, s.view.places[0].feet)], "no claim: where it stands");
        assert!(crowded(&s.cx(3), &choke, s.view.places[3].feet));
        // Its claim on the far side of the choke: apart.
        let far = Vec3::new(2.0 * at.x - near.x, 0.0, 2.0 * at.z - near.z);
        s.team.claim(0, far, s.view.clock);
        assert_eq!(halves(&s.cx(3), &choke), vec![(0, far)]);
        assert!(!crowded(&s.cx(3), &choke, s.view.places[3].feet));
    }

    /// [A192] A running crossfire checks it is apart only within `sneak_m` of its spot.
    #[test]
    fn the_apart_check_waits_for_the_spot() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let me = Vec3::new(10.0, 0.0, 10.0);
        s.bot(0, 0, me);
        s.view.clock += 10_000;
        let far = me + Vec3::new(30.0, 0.0, 0.0);
        let close = me + Vec3::new(5.0, 0.0, 0.0);
        let now = s.cx(0).now;
        assert!(!check_apart(&s.cx(0), now - 5_000, far), "not on the way");
        assert!(check_apart(&s.cx(0), now - 5_000, close));
        assert!(!check_apart(&s.cx(0), now - 1_000, close));
    }

    /// A spot its bot proved no way to is left for another fine one; with
    /// none left it is kept, for the think to leave the play (`goal_shut`).
    #[test]
    fn a_spot_proved_no_way_to_is_left_for_another() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 38.0));
        let mut rng = Rng::new(2);
        let exit = TargetRef::Exit(0);
        s.current = Some((PlayKind::Crossfire, exit, s.view.clock));
        let mut state = start(exit, &s.cx(0), &mut rng);
        let State::Going { spot: first, .. } = state else {
            panic!("{state:?}")
        };
        s.no_way_to = vec![(first, s.view.clock + 5_000)];
        let st = step(&mut state, exit, &s.cx(0), &mut rng);
        let State::Going { spot, .. } = state else {
            panic!("{state:?}")
        };
        assert!(!s.cx(0).no_way_lately(spot), "{first:?} {spot:?}");
        assert!(
            matches!(st, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at == spot),
            "{st:?}"
        );
        // Every spot proved no way to: kept.
        let choke = s.tactics.exits(1)[0];
        let until = s.view.clock + 5_000;
        s.no_way_to = spots_by(&s.cx(0), &Choke { target: TargetRef::Exit(0), at: choke, job: None })
            .iter()
            .map(|&at| (at, until))
            .collect();
        step(&mut state, exit, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Going { spot: kept, .. } if kept == spot), "{state:?}");
    }

    #[test]
    fn crossfire_offers_camp_high_route_anchors_when_no_track_choke_exists() {
        use crate::v026g::bots::routes::{HumanRoute, RouteRole};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 35.0));
        let vantage = Vec3::new(30.0, 0.0, 10.0);
        assert!(s.tactics.exits(1).iter().all(|e| e.distance_xz(vantage) >= 15.0));
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 12,
            reward: 2.0,
            fight: 2.0,
            points: vec![Vec3::new(15.0, 0.0, 10.0), vantage],
            roles: vec![RouteRole::High],
            ..Default::default()
        }]);
        let out = crossfires(&s, 0);
        assert!(
            out.iter().any(|c| matches!(c.target, TargetRef::Point(p) if p.distance_xz(vantage) < 0.5)),
            "expected Camp/High anchor in Crossfire without active track: {out:#?}"
        );
        // With an active enemy track choke present, Crossfire focuses on the track rather than route anchors.
        s.enemy(1, 1, Vec3::new(45.0, 0.0, 30.0), Some(Source::Heard));
        let with_track = crossfires(&s, 0);
        assert!(with_track.iter().any(|c| c.target == TargetRef::Place(1)));
        assert!(!with_track.iter().any(|c| matches!(c.target, TargetRef::Point(p) if p.distance_xz(vantage) < 0.5)));
    }

    #[test]
    fn crossfire_camp_high_anchors_apply_score_factor_and_cap_at_two() {
        use crate::v026g::bots::routes::{HumanRoute, RouteRole};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 20.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 20.0));
        let mk = |vantage: Vec3, reward: f32, roles: Vec<RouteRole>| HumanRoute {
            team: 0,
            lives: 12,
            reward,
            fight: reward,
            points: vec![Vec3::new(15.0, 0.0, 15.0), vantage],
            roles,
            ..Default::default()
        };
        let p1 = Vec3::new(26.0, 0.0, 4.0);
        let p2 = Vec3::new(26.0, 0.0, 20.0);
        let p3 = Vec3::new(24.0, 0.0, 36.0);
        let p4 = Vec3::new(46.0, 0.0, 4.0);
        s.tactics.set_routes(vec![
            mk(p1, 1.0, vec![RouteRole::Camp]),
            mk(p2, 2.0, vec![RouteRole::Camp]),
            mk(p3, 3.0, vec![RouteRole::High]),
            mk(p4, 4.0, vec![RouteRole::High]),
        ]);
        let out = crossfires(&s, 0);
        let points: Vec<&Candidate> = out.iter().filter(|c| matches!(c.target, TargetRef::Point(_))).collect();
        // At most 2 anchors x 2 crossfire halves = 4 Point candidates.
        assert!(
            !points.is_empty() && points.len() <= 4,
            "expected at most 2 Camp/High anchors (4 half-slots), got {}: {points:#?}",
            points.len()
        );
        // Verify score factor (0.82) relative to raw candidate before `weighed`.
        let first = points[0];
        let raw = s
            .cx(0)
            .candidate(PlayKind::Crossfire, first.target, first.slot.map(|k| k.key))
            .expect("raw candidate");
        assert!(
            (first.score.get() - raw.score.get() * CAMP_HIGH_SCORE_FACTOR).abs() < 1e-4,
            "got {}, expected {}",
            first.score.get(),
            raw.score.get() * CAMP_HIGH_SCORE_FACTOR
        );
    }
}
