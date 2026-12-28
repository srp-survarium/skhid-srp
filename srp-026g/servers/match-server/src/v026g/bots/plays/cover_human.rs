//! Play 12: Cover a human (`player_bots_behaviour.md` §3): follow a human
//! teammate at 5-10 m and look where he is not looking: behind him or to a
//! side, turned now and then.
//!
//! One bot per human (the slot is his place). It is a quiet default of the
//! roam band, scored so a support personality takes it over roaming and the
//! others seldom do. A bot whose support weight is high (`support_band`)
//! offers it in the fight band instead, as `collect` raises a carrier's: a
//! fight-band play (holding an exit, a crossfire) would else always beat
//! it, and covering the humans is what support bots are for. A human still in a spawn area is not followed (bots do
//! not idle at base); nor is he followed back into one.
//!
//! What the bot reads of him is what a teammate knows: his place, his
//! facing and his stance (the HUD and plain sight of a friend).

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Place, PlaceView, Play, PlayKind, PlayTuning, Rank, Rng, Step,
    TargetRef, Vec3, considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::geom::step_along;
use crate::v026g::bots::kin;

super::num::numbers! { CoverHuman {
    /// Kept this far from him, metres.
    FOLLOW_MIN_M = 5.0,
    FOLLOW_MAX_M = 10.0,
    /// Off his back by this, either side, degrees.
    SIDE_MIN_DEG = 20.0,
    SIDE_MAX_DEG = 70.0,
    /// Farther than this from him it hurries (runs where it may), metres.
    CATCH_UP_M = 20.0,
    /// A human this far is not followed, metres.
    MAX_M = 120.0,
    /// The watched direction off his facing is drawn again this often.
    TURN_MIN_S = 4.0,
    TURN_MAX_S = 9.0,
    /// A point this far out along the watched direction is looked at.
    LOOK_M = 20.0,
    /// Covered this long, then the commander picks again, seconds.
    COVER_MIN_S = 60.0,
    COVER_MAX_S = 120.0,
    /// A support weight this high offers it in the fight band.
    SUPPORT_BAND = 1.3,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Roam,
        considerations: vec![
            // The support weight decides: support (1.6) is full, the rest
            // (1.0 and under) low, so they roam.
            Consideration::new(
                Input::Personality,
                0.0,
                2.0,
                Curve::Piecewise {
                    points: vec![(0.0, 0.0), (0.5, 0.15), (0.7, 0.9), (0.8, 1.0)],
                },
            ),
            // Full within 60 m, nothing past 200.
            Consideration::new(
                Input::PathDist,
                0.0,
                200.0,
                Curve::Piecewise {
                    points: vec![(0.0, 1.0), (0.3, 1.0), (0.75, 0.3), (1.0, 0.0)],
                },
            ),
            considerations::cooldown(15.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::CoverHuman,
    family: Family::Support,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    // A mate to cover.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// The human teammate at `place`, alive and out of every spawn area.
fn human<'a>(cx: &Ctx<'a>, place: Place) -> Option<&'a PlaceView> {
    cx.view.place(place).filter(|p| {
        p.present
            && p.alive
            && !p.bot
            && p.scope() == cx.me.scope()
            && p.place != cx.me.place
            && !cx.tactics.in_spawn_area(p.feet, None)
    })
}

/// [fix-team push `mods.push`] The push's taker this bot escorts (`push::Role::Escort`), a live teammate.
fn push_taker<'a>(cx: &Ctx<'a>, place: Place) -> Option<&'a PlaceView> {
    match cx.team.orders.push.role(cx.me.place) {
        Some(crate::v026g::bots::push::Role::Escort { taker }) if taker == place => {
            cx.view.place(place).filter(|p| p.alive && p.scope() == cx.me.scope() && p.place != cx.me.place)
        }
        _ => None,
    }
}

/// Slot key bit separating per-escort push cover slots from single-bot human cover slots.
const PUSH_ESCORT_SLOT: u32 = 0x1_0000;

/// [fix-team push `mods.push`] The cover of the push's taker for one of its escorts (UT2003's squad formation centre on the
/// taker): this play's following and watching, in the objective band with the taker's take, by its full support weight.
/// Each escort gets its own slot key (`PUSH_ESCORT_SLOT | me.place`) so `team::assign` keeps every escort in the push.
pub(crate) fn push_candidate(cx: &Ctx, taker: Place) -> Option<Candidate> {
    push_taker(cx, taker)?;
    let slot = PUSH_ESCORT_SLOT | cx.me.place as u32;
    let mut candidate = cx.candidate_given(
        PlayKind::CoverHuman,
        TargetRef::Place(taker),
        Some(slot),
        &[
            (Input::Personality, 2.0),
            (Input::PathDist, 0.0),
            (Input::SinceLast, 15.0),
        ],
    )?;
    candidate.rank = candidate.rank.max(Rank::Objective);
    Some(candidate)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let far = cx.num(n::MAX_M);
    let support = cx.bot.personality.support >= cx.num(n::SUPPORT_BAND);
    for p in cx.view.mates_of(cx.me.scope()) {
        if human(cx, p.place).is_some() && p.feet.distance_xz(cx.me.feet) <= far {
            let Some(mut candidate) = cx.candidate(
                PlayKind::CoverHuman,
                TargetRef::Place(p.place),
                Some(p.place as u32),
            ) else {
                continue;
            };
            if support {
                candidate.rank = candidate.rank.max(Rank::Fight);
            }
            out.push(candidate);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Follow {
        /// Kept this far from him.
        keep_m: f32,
        /// Where it stands round him, off his back, degrees (signed).
        side_deg: f32,
        /// What it watches, off his facing, degrees.
        watch_deg: f32,
        turn_at: u32,
        until: u32,
    },
    /// Active clearing position ahead/flanks during `Push::Commit` when taker is within 35 m of target.
    PushClear {
        spot: Vec3,
        focus: Vec3,
        repick_at: u32,
        until: u32,
    },
}

/// Tag separating `PushClear` `spots_kept` pools from other plays.
const PUSH_CLEAR_SPOT_TAG: u32 = PlayKind::CoverHuman as u32 + 2_000;
const PUSH_CLEAR_RANGE_M: f32 = 35.0;
const PUSH_CLEAR_REPICK_MS: u32 = 2_500;
const PUSH_CLEAR_DEFENDER_MS: u32 = 12_000;
const PUSH_CLEAR_DEFENDER_M: f32 = 25.0;
const PUSH_CLEAR_FOCUS_SHIFT_M: f32 = 6.0;

/// A watched direction off his facing: behind, or a side.
fn draw_watch(rng: &mut Rng) -> f32 {
    [180.0, 90.0, -90.0][rng.below(3)]
}

/// Forward and flank watch bearings off the push direction for push escorts (degrees).
fn draw_push_watch(rng: &mut Rng) -> f32 {
    [0.0, 55.0, -55.0][rng.below(3)]
}

/// Formation bearings off the push direction for escorts 0..3+ (forward flanks first, then rear flanks).
const PUSH_ESCORT_ARCS_DEG: [f32; 4] = [45.0, -45.0, 110.0, -110.0];

fn forward_yaw_of(cx: &Ctx, him: &PlaceView, is_push_escort: bool) -> f32 {
    if is_push_escort {
        cx.team
            .orders.push
            .target()
            .map(crate::v026g::bots::push::Target::at)
            .filter(|&at| at.distance_xz(him.feet) > 2.0)
            .map_or(him.yaw, |at| kin::yaw_of([at.x - him.feet.x, at.z - him.feet.z]))
    } else {
        him.yaw
    }
}

fn follow_state(cx: &Ctx, is_push_escort: bool, rng: &mut Rng, until: Option<u32>) -> State {
    let num = |number| cx.num(number);
    let side = rng.range(num(n::SIDE_MIN_DEG), num(n::SIDE_MAX_DEG));
    State::Follow {
        keep_m: rng.range(num(n::FOLLOW_MIN_M), num(n::FOLLOW_MAX_M)),
        side_deg: if rng.unit() < 0.5 { -side } else { side },
        watch_deg: if is_push_escort { draw_push_watch(rng) } else { draw_watch(rng) },
        turn_at: cx.now + (rng.range(num(n::TURN_MIN_S), num(n::TURN_MAX_S)) * 1000.0) as u32,
        until: until.unwrap_or_else(|| cx.now + (rng.range(num(n::COVER_MIN_S), num(n::COVER_MAX_S)) * 1000.0) as u32),
    }
}

fn push_commit_info(cx: &Ctx) -> Option<(Vec3, bool, usize)> {
    if !matches!(cx.team.orders.push, crate::v026g::bots::push::Push::Commit { .. }) {
        return None;
    }
    let target = cx.team.orders.push.target()?;
    let into_base = matches!(target, crate::v026g::bots::push::Target::Container { .. });
    let escort_index = cx.team.orders.push.escort_index(cx.me.place)?;
    Some((target.at(), into_base, escort_index))
}

fn push_clear_focus(cx: &Ctx, target_at: Vec3, escort_index: usize) -> Vec3 {
    let mut defenders: Vec<(Place, Vec3, u32)> = Vec::new();
    for track in cx.memory.tracks() {
        let (at, time) = if let Some(own) = track.own {
            own
        } else if !matches!(track.source, crate::v026g::bots::know::Source::Cheat(_)) {
            (track.at, track.time)
        } else {
            continue;
        };
        if cx.now.saturating_sub(time) > PUSH_CLEAR_DEFENDER_MS
            || at.distance_xz(target_at) > PUSH_CLEAR_DEFENDER_M
            || !cx.view.place(track.who).is_some_and(|p| p.alive)
        {
            continue;
        }
        match defenders.iter_mut().find(|d| d.0 == track.who) {
            Some(d) if d.2 < time => *d = (track.who, at, time),
            Some(_) => {}
            None => defenders.push((track.who, at, time)),
        }
    }
    for line in &cx.team.orders.threat.held {
        if line.at.distance_xz(target_at) > PUSH_CLEAR_DEFENDER_M
            || !cx.view.place(line.shooter).is_some_and(|p| p.alive)
        {
            continue;
        }
        let line_time = line.seen.unwrap_or(0);
        match defenders.iter_mut().find(|d| d.0 == line.shooter) {
            Some(d) if d.2 < line_time => *d = (line.shooter, line.at, line_time),
            Some(_) => {}
            None => defenders.push((line.shooter, line.at, line_time)),
        }
    }
    if defenders.is_empty() {
        return target_at;
    }
    defenders.sort_by(|a, b| {
        a.1.distance_xz(target_at)
            .total_cmp(&b.1.distance_xz(target_at))
            .then(a.0.cmp(&b.0))
    });
    defenders[escort_index % defenders.len()].1
}

fn valid_clear_spot(cx: &Ctx, spot: Vec3, into_base: bool) -> bool {
    if into_base {
        cx.can_go_into_base(spot)
    } else {
        cx.tactics.fine_goal(spot, cx.now, cx.bot.map_side)
            && !cx.tactics.in_spawn_area(spot, None)
            && cx.can_go(spot)
    }
}

#[allow(clippy::too_many_arguments, reason = "one play's ask: the taker, the escort's place in his group, and the clock")]
fn push_clear_spot(
    cx: &Ctx,
    him_feet: Vec3,
    forward_yaw: f32,
    escort_index: usize,
    focus: Vec3,
    into_base: bool,
    group_m: f32,
    now: u32,
) -> Option<Vec3> {
    use crate::v026g::bots::pincer::apart_deg;
    use crate::v026g::bots::tactics::{SpotQuery, Tactics};
    let key_side = if into_base { None } else { cx.bot.map_side };
    let key = Tactics::spot_key(PUSH_CLEAR_SPOT_TAG, key_side, focus);
    let pool = cx.tactics.spots_kept(key, now, 12_000, || {
        let query = SpotQuery {
            sight_to: Some(focus),
            side: key_side,
            samples: 24,
            up_m: 0.0,
            ..SpotQuery::ring(focus, 8.0, 20.0)
        };
        let mut rng = Rng::new(key ^ u64::from(now));
        cx.tactics.spots(&query, now, 24, &mut rng).into_iter().map(|s| s.at).collect()
    });
    let arc_deg = PUSH_ESCORT_ARCS_DEG[escort_index % PUSH_ESCORT_ARCS_DEG.len()];
    let desired_yaw = forward_yaw + arc_deg.to_radians();
    pool.iter()
        .copied()
        .filter(|&spot| {
            spot.distance_xz(him_feet) <= group_m
                && valid_clear_spot(cx, spot, into_base)
                && !cx.spot_taken(spot, super::goals::APART_M)
        })
        .min_by(|&a, &b| {
            let yaw = |p: Vec3| kin::yaw_of([p.x - him_feet.x, p.z - him_feet.z]);
            apart_deg(yaw(a), desired_yaw)
                .total_cmp(&apart_deg(yaw(b), desired_yaw))
                .then(a.distance_xz(focus).total_cmp(&b.distance_xz(focus)))
        })
}

fn try_push_clear(cx: &Ctx, him: &PlaceView, until: u32) -> Option<State> {
    let (target_at, into_base, escort_index) = push_commit_info(cx)?;
    if him.feet.distance_xz(target_at) > PUSH_CLEAR_RANGE_M {
        return None;
    }
    let group_m = cx.tuning.mods.push.map_or(25.0, |r| r.group_m);
    let forward_yaw = forward_yaw_of(cx, him, true);
    let focus = push_clear_focus(cx, target_at, escort_index);
    let spot = push_clear_spot(cx, him.feet, forward_yaw, escort_index, focus, into_base, group_m, cx.now)?;
    Some(State::PushClear {
        spot,
        focus,
        repick_at: cx.now.saturating_add(PUSH_CLEAR_REPICK_MS),
        until,
    })
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let num = |number| cx.num(number);
    let until = cx.now + (rng.range(num(n::COVER_MIN_S), num(n::COVER_MAX_S)) * 1000.0) as u32;
    let is_push_escort = matches!(target, TargetRef::Place(place) if human(cx, place).is_none() && push_taker(cx, place).is_some());
    if is_push_escort
        && let TargetRef::Place(place) = target
        && let Some(him) = push_taker(cx, place)
        && let Some(clear) = try_push_clear(cx, him, until)
    {
        return clear;
    }
    follow_state(cx, is_push_escort, rng, Some(until))
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let TargetRef::Place(place) = target else {
        return Step::Failed("no human to cover");
    };
    let (him, is_push_escort) = match human(cx, place) {
        Some(h) => (h, false),
        None => match push_taker(cx, place) {
            Some(t) => (t, true),
            None => return Step::Done("the human is gone, dead or back at base"),
        },
    };
    if let State::Follow { until, .. } = *state
        && is_push_escort
        && let Some(clear) = try_push_clear(cx, him, until)
    {
        *state = clear;
    }
    if let State::PushClear { spot, focus, repick_at, until } = state {
        if cx.now >= *until {
            return Step::Done("covered him a while");
        }
        if !is_push_escort {
            *state = follow_state(cx, false, rng, Some(*until));
            return step_follow(state, him, false, cx, rng);
        }
        let Some((target_at, into_base, escort_index)) = push_commit_info(cx) else {
            let until = *until;
            *state = follow_state(cx, true, rng, Some(until));
            return step_follow(state, him, true, cx, rng);
        };
        if him.feet.distance_xz(target_at) > PUSH_CLEAR_RANGE_M + 3.0 {
            let until = *until;
            *state = follow_state(cx, true, rng, Some(until));
            return step_follow(state, him, true, cx, rng);
        }
        let group_m = cx.tuning.mods.push.map_or(25.0, |r| r.group_m);
        let live_focus = push_clear_focus(cx, target_at, escort_index);
        if cx.now >= *repick_at
            || live_focus.distance_xz(*focus) > PUSH_CLEAR_FOCUS_SHIFT_M
            || !valid_clear_spot(cx, *spot, into_base)
            || spot.distance_xz(him.feet) > group_m
        {
            let forward_yaw = forward_yaw_of(cx, him, true);
            match push_clear_spot(cx, him.feet, forward_yaw, escort_index, live_focus, into_base, group_m, cx.now) {
                Some(next_spot) => {
                    *spot = next_spot;
                    *focus = live_focus;
                    *repick_at = cx.now.saturating_add(PUSH_CLEAR_REPICK_MS);
                }
                None => {
                    let until = *until;
                    *state = follow_state(cx, true, rng, Some(until));
                    return step_follow(state, him, true, cx, rng);
                }
            }
        }
        let d_spot = cx.me.feet.distance_xz(*spot);
        let look = Look::At(*focus);
        let mut intent = if d_spot <= 1.5 {
            Intent::stay().looking(look)
        } else {
            let rush = cx.vulnerable_near(live_focus) || cx.flushed_near(target_at);
            let pace = if rush {
                Pace::Run
            } else if d_spot <= 14.0 {
                Pace::Walk
            } else {
                cx.pace_toward(*spot)
            };
            Intent::to(*spot, pace).within(1.5).looking(look)
        };
        if into_base {
            intent = intent.into_base();
        }
        return Step::Continue(intent);
    }
    step_follow(state, him, is_push_escort, cx, rng)
}

fn step_follow(state: &mut State, him: &PlaceView, is_push_escort: bool, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let State::Follow {
        keep_m,
        side_deg,
        watch_deg,
        turn_at,
        until,
    } = state
    else {
        unreachable!();
    };
    if cx.now >= *until {
        return Step::Done("covered him a while");
    }
    if cx.now >= *turn_at {
        *watch_deg = if is_push_escort {
            draw_push_watch(rng)
        } else {
            draw_watch(rng)
        };
        *turn_at = cx.now + (rng.range(num(n::TURN_MIN_S), num(n::TURN_MAX_S)) * 1000.0) as u32;
    }
    let forward_yaw = if is_push_escort {
        cx.team
            .orders.push
            .target()
            .map(crate::v026g::bots::push::Target::at)
            .filter(|&at| at.distance_xz(him.feet) > 2.0)
            .map_or(him.yaw, |at| kin::yaw_of([at.x - him.feet.x, at.z - him.feet.z]))
    } else {
        him.yaw
    };
    let into_base = is_push_escort
        && matches!(
            cx.team.orders.push.target(),
            Some(crate::v026g::bots::push::Target::Container { .. })
        );
    let look = Look::At(step_along(
        cx.me.eye(),
        forward_yaw + watch_deg.to_radians(),
        num(n::LOOK_M),
    ));
    let d = cx.me.feet.distance_xz(him.feet);
    // In the band: stay, matching his stance.
    if d >= num(n::FOLLOW_MIN_M) - 0.5 && d <= num(n::FOLLOW_MAX_M) {
        let mut intent = Intent::stay().looking(look);
        if him.crouched() {
            intent = intent.crouched();
        }
        if into_base {
            intent = intent.into_base();
        }
        return Step::Continue(intent);
    }
    // Push escorts screen forward/flanks around the push direction; human cover trails behind off to a side.
    let wanted = if is_push_escort {
        let arc = cx
            .team
            .orders.push
            .escort_index(cx.me.place)
            .map_or(*side_deg, |i| PUSH_ESCORT_ARCS_DEG[i % PUSH_ESCORT_ARCS_DEG.len()]);
        step_along(him.feet, forward_yaw + arc.to_radians(), *keep_m)
    } else {
        step_along(
            him.feet,
            him.yaw + (180.0 + *side_deg).to_radians(),
            *keep_m,
        )
    };
    let goal = if into_base {
        if cx.can_go_into_base(wanted) {
            wanted
        } else {
            him.feet
        }
    } else if cx.tactics.fine_goal(wanted, cx.now, cx.bot.map_side)
        && !cx.tactics.in_spawn_area(wanted, None)
    {
        wanted
    } else {
        him.feet
    };
    let push_rush = is_push_escort
        && (cx.vulnerable_near(goal)
            || cx
                .team
                .orders.push
                .target()
                .is_some_and(|t| cx.flushed_near(t.at())));
    let pace = if push_rush {
        Pace::Run
    } else if d > num(n::CATCH_UP_M) {
        cx.pace_toward(goal)
    } else if him.crouched() {
        Pace::Sneak
    } else {
        Pace::Walk
    };
    let within = if goal == him.feet { *keep_m } else { 1.5 };
    let mut intent = Intent::to(goal, pace).within(within);
    if d <= num(n::CATCH_UP_M) {
        intent = intent.looking(look);
    }
    if into_base {
        intent = intent.into_base();
    }
    Step::Continue(intent)
}

#[cfg(test)]
mod tests {
    use super::super::{Go, SlotKey};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    const SUPPORT: usize = 1;
    const CAMPER: usize = 3;

    /// Bot 0 at (25, 0, 35); human teammate 2 at (40, 0, 33) facing +x.
    fn with_human() -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
        s.human(2, 0, Vec3::new(40.0, 0.0, 33.0)).yaw = kin::yaw_of([1.0, 0.0]);
        s
    }

    #[test]
    fn a_support_bot_prefers_covering_a_human_to_roaming_and_others_do_not() {
        let mut s = with_human();
        s.personality = SUPPORT;
        let best = s.candidates(0);
        assert_eq!(best[0].kind, PlayKind::CoverHuman, "{best:#?}");
        assert_eq!(best[0].rank, Rank::Fight, "a support bot's band");
        assert_eq!(best[0].target, TargetRef::Place(2));
        assert_eq!(
            best[0].slot,
            Some(SlotKey {
                kind: PlayKind::CoverHuman,
                key: 2
            })
        );
        s.personality = CAMPER;
        let best = s.candidates(0);
        let roam = best.iter().find(|c| c.kind == PlayKind::Roam).unwrap();
        let cover = best
            .iter()
            .find(|c| c.kind == PlayKind::CoverHuman)
            .unwrap();
        assert_eq!(cover.rank, Rank::Roam);
        assert!(roam.score.get() > cover.score.get(), "{best:#?}");
    }

    #[test]
    fn no_cover_for_a_bot_a_human_in_spawn_or_an_enemy() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.personality = SUPPORT;
        s.bot(0, 0, Vec3::new(25.0, 0.0, 35.0));
        s.bot(2, 0, Vec3::new(40.0, 0.0, 33.0));
        s.human(3, 0, Vec3::new(6.0, 0.0, 12.0));
        s.enemy(4, 1, Vec3::new(45.0, 0.0, 35.0), None);
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        assert!(out.is_empty(), "{out:#?}");
    }

    #[test]
    fn it_follows_at_five_to_ten_metres_looking_away_from_his_facing() {
        let mut s = with_human();
        s.personality = SUPPORT;
        let human = Vec3::new(40.0, 0.0, 33.0);
        let steps = s.run(0, PlayKind::CoverHuman, TargetRef::Place(2), 40, 300, 3.5);
        let last = match steps.last() {
            Some(Step::Continue(i)) => *i,
            other => panic!("{other:?}"),
        };
        assert_eq!(last.go, Go::Stay, "{steps:?}");
        let me = s.view.places[0].feet;
        let d = me.distance_xz(human);
        assert!((4.5..=10.0).contains(&d), "{me:?} {d}");
        let Look::At(at) = last.look else {
            panic!("{last:?}")
        };
        // Not where he looks (+x): behind or a side.
        let dir = [at.x - me.x, at.z - me.z];
        let len = dir[0].hypot(dir[1]);
        assert!(dir[0] / len < 0.5, "{at:?}");
        // He dies: done.
        s.view.places[2].alive = false;
        let mut rng = Rng::new(3);
        let mut state = start(TargetRef::Place(2), &s.cx(0), &mut rng);
        assert!(matches!(
            step(&mut state, TargetRef::Place(2), &s.cx(0), &mut rng),
            Step::Done(_)
        ));
    }

    #[test]
    fn push_escorts_get_distinct_slot_keys_and_all_are_assigned() {
        use crate::v026g::bots::push::{Push, Target};
        use crate::v026g::bots::team::{Asking, Commit, assign};
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(35.0, 0.0, 30.0));
        s.bot(2, 0, Vec3::new(25.0, 0.0, 26.0));
        s.bot(4, 0, Vec3::new(25.0, 0.0, 30.0));
        s.bot(6, 0, Vec3::new(25.0, 0.0, 34.0));
        let target = Target::Container {
            id: 1,
            at: Vec3::new(68.0, 0.0, 30.0),
            batteries: 2,
        };
        s.team.orders.push = Push::Gather {
            target,
            taker: 0,
            escorts: vec![2, 4, 6],
            since: 0,
        };
        let c2 = push_candidate(&s.cx(2), 0).expect("escort 2");
        let c4 = push_candidate(&s.cx(4), 0).expect("escort 4");
        let c6 = push_candidate(&s.cx(6), 0).expect("escort 6");
        assert_eq!(c2.slot, Some(SlotKey { kind: PlayKind::CoverHuman, key: PUSH_ESCORT_SLOT | 2 }));
        assert_eq!(c4.slot, Some(SlotKey { kind: PlayKind::CoverHuman, key: PUSH_ESCORT_SLOT | 4 }));
        assert_eq!(c6.slot, Some(SlotKey { kind: PlayKind::CoverHuman, key: PUSH_ESCORT_SLOT | 6 }));
        assert_ne!(c2.slot, c4.slot);
        assert_ne!(c4.slot, c6.slot);
        let asking = vec![
            Asking { place: 2, candidates: vec![c2], current: None, commit: Commit::Free },
            Asking { place: 4, candidates: vec![c4], current: None, commit: Commit::Free },
            Asking { place: 6, candidates: vec![c6], current: None, commit: Commit::Free },
        ];
        let assigned = assign(asking, s.view.clock);
        assert_eq!(assigned.len(), 3, "all three push escorts keep their cover assignment: {assigned:#?}");
    }

    #[test]
    fn push_escorts_screen_forward_flanks_and_enter_enemy_base() {
        use crate::v026g::bots::push::{Push, Target};
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(35.0, 0.0, 30.0));
        s.bot(2, 0, Vec3::new(20.0, 0.0, 30.0));
        s.bot(4, 0, Vec3::new(20.0, 0.0, 30.0));
        let target = Target::Container {
            id: 1,
            at: Vec3::new(68.0, 0.0, 30.0),
            batteries: 1,
        };
        s.team.orders.push = Push::Commit {
            target,
            taker: 0,
            escorts: vec![2, 4],
            short_since: None,
            second: None,
        };
        let mut rng2 = Rng::new(7);
        let mut st2 = start(TargetRef::Place(0), &s.cx(2), &mut rng2);
        let Step::Continue(i2) = step(&mut st2, TargetRef::Place(0), &s.cx(2), &mut rng2) else {
            panic!("escort 2 expected Continue");
        };
        let mut rng4 = Rng::new(7);
        let mut st4 = start(TargetRef::Place(0), &s.cx(4), &mut rng4);
        let Step::Continue(i4) = step(&mut st4, TargetRef::Place(0), &s.cx(4), &mut rng4) else {
            panic!("escort 4 expected Continue");
        };
        assert!(i2.objective && i4.objective, "container push escorts allow entering enemy base");
        let (Go::To { at: g2, .. }, Go::To { at: g4, .. }) = (i2.go, i4.go) else {
            panic!("expected Go::To goals: {i2:?} {i4:?}");
        };
        // Both forward flanks are ahead of taker (x > 35) and on opposite sides of z=30.
        assert!(g2.x > 35.0 && g4.x > 35.0, "forward screen ahead of taker: g2={g2:?} g4={g4:?}");
        assert!((g2.z - 30.0) * (g4.z - 30.0) < 0.0, "opposite flanks: g2={g2:?} g4={g4:?}");
        // Watch looks forward/flanks (+x component > 0), not behind the taker.
        let Look::At(look2) = i2.look else { panic!("{i2:?}") };
        assert!(look2.x > s.view.places[2].feet.x, "forward/flank watch: {look2:?}");
    }

    #[test]
    fn push_escort_follow_and_clear_run_when_vulnerable_or_flushed_near() {
        use crate::v026g::bots::push::{Push, Target};
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let battery_at = Vec3::new(80.0, 0.0, 30.0); // > PUSH_CLEAR_RANGE_M (35 m) so st remains Follow
        s.bot(0, 0, Vec3::new(35.0, 0.0, 30.0));
        s.bot(2, 0, Vec3::new(32.0, 0.0, 30.0)); // near taker (Walk baseline in Follow)
        let target = Target::Battery { index: 0, at: battery_at };
        s.team.orders.push = Push::Commit { target, taker: 0, escorts: vec![2], short_since: None, second: None };
        let mut rng = Rng::new(7);
        let mut st = State::Follow {
            keep_m: 6.0,
            side_deg: 25.0,
            watch_deg: 25.0,
            turn_at: s.view.clock + 5_000,
            until: s.view.clock + 10_000,
        };
        let Step::Continue(walk_i) = step(&mut st, TargetRef::Place(0), &s.cx(2), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(walk_i.pace, Pace::Walk);
        let blast = s.view.clock - 400;
        s.team.note_flushed_zone(battery_at, blast);
        let Step::Continue(rush_i) = step(&mut st, TargetRef::Place(0), &s.cx(2), &mut rng) else {
            panic!("expected Continue");
        };
        assert_eq!(rush_i.pace, Pace::Run, "flushed push target upgrades Follow to Pace::Run");
    }

    #[test]
    fn push_clear_splits_live_defenders_walks_slow_inside_14m_excludes_enemy_base_for_batteries_and_repicks() {
        use crate::v026g::bots::push::{Push, Target};
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        let battery_at = Vec3::new(45.0, 0.0, 30.0);
        s.bot(0, 0, Vec3::new(35.0, 0.0, 30.0));
        s.bot(2, 0, Vec3::new(30.0, 0.0, 26.0));
        s.bot(4, 0, Vec3::new(30.0, 0.0, 34.0));
        // Two defenders within 25 m of target_at (`Track::own` <= 12 s and a HeldLine).
        let def_a = Vec3::new(52.0, 0.0, 34.0);
        let def_b = Vec3::new(56.0, 0.0, 26.0);
        s.enemy(5, 1, def_a, Some(crate::v026g::bots::know::Source::Seen));
        std::sync::Arc::make_mut(&mut s.team.orders.threat).held.push(crate::v026g::bots::threat::HeldLine::for_test(
            7,
            7,
            def_b,
            &[def_b + Vec3::new(-10.0, 0.0, 0.0)],
            Some(1),
        ));
        s.enemy(7, 1, def_b, None);
        let target = Target::Battery { index: 0, at: battery_at };
        s.team.orders.push = Push::Commit {
            target,
            taker: 0,
            escorts: vec![2, 4],
            short_since: None,
            second: None,
        };
        let mut rng = Rng::new(11);
        let mut st2 = start(TargetRef::Place(0), &s.cx(2), &mut rng);
        let mut st4 = start(TargetRef::Place(0), &s.cx(4), &mut rng);
        let Step::Continue(i2) = step(&mut st2, TargetRef::Place(0), &s.cx(2), &mut rng) else {
            panic!("escort 2 expected Continue");
        };
        let Step::Continue(i4) = step(&mut st4, TargetRef::Place(0), &s.cx(4), &mut rng) else {
            panic!("escort 4 expected Continue");
        };
        assert!(!i2.objective && !i4.objective, "battery push excludes enemy base");
        assert!(matches!(st2, State::PushClear { focus, .. } if focus == def_a));
        assert!(matches!(st4, State::PushClear { focus, .. } if focus == def_b));
        if let Go::To { at: g2, .. } = i2.go {
            assert!(!s.tactics.in_spawn_area(g2, None), "battery clear spot excludes spawns: {g2:?}");
            assert!(g2.distance_xz(Vec3::new(35.0, 0.0, 30.0)) <= 25.0);
            if s.view.places[2].feet.distance_xz(g2) <= 14.0 {
                assert_eq!(i2.pace, Pace::Walk, "within 14 m clears at Walk pace");
            }
        }
        // Shifting def_a > 6 m (while keeping it closest defender) and advancing clock to repick_at triggers PushClear repick.
        let State::PushClear { repick_at, focus: old_focus, .. } = st2 else { panic!("{st2:?}") };
        assert_eq!(old_focus, def_a);
        let shifted = Vec3::new(49.0, 0.0, 40.0);
        s.view.clock = repick_at;
        s.enemy(5, 1, shifted, Some(crate::v026g::bots::know::Source::Seen));
        let _ = step(&mut st2, TargetRef::Place(0), &s.cx(2), &mut rng);
        assert!(matches!(st2, State::PushClear { focus, .. } if focus == shifted), "repicked moved focus: {st2:?}");
    }
}
