//! Pick up a battery lying about and bring it home: the battery modes'
//! point, and §4's "our carrier killed: the nearest bot goes for the
//! dropped battery" (a dropped battery lies about like any).
//!
//! One bot per battery (its slot). Taking it is a use on the key going
//! down (bit 21, PROVEN instant with a ~0.6 s animation); carrying, the
//! bot cannot shoot (`Intent::hold_fire`) and is slower; at its own
//! container, another use puts it in. The worlds say whether it carries
//! (`PlaceView::carried`, up to two seconds late), so each use is tried a
//! few times at most: twice where it stopped, then at other stands round
//! the battery (`take`), as a player steps round a battery he cannot get.
//!
//! With the battery cheat off (`CheatTuning::batteries`) a bot goes only
//! for batteries its team knows of (`Ctx::battery_lying`), and while some
//! batteries are not accounted for it looks for them at the spawners' spots
//! as a human does (`TargetRef::Spawner`): a spot is checked once a bot of
//! the team sees it (`sense::sense_batteries`), and no more bots look than
//! batteries are missing. A spot weighs the chance a look there finds a
//! battery it can take (spots no way leads to all match count as where the
//! missing ones may lie; the enemy clears his side as the match runs),
//! less where the team keeps dying and deep in the enemy's third. Where an
//! enemy carrier the team knew of died, the team looks first
//! (`LookSpot`, `TargetRef::Point`).

mod carry;
mod crossing;
mod stand;
mod take;
mod take_block;
pub(super) mod ways;
mod zone_wait;

use super::{
    Candidate, Ctx, ENEMIES_NEAR_M, Explain, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng,
    SEEN_NOW_MS, Score, SlotKey, Step, TakeThreat, TargetRef, ThreatBy, Vec3, considerations,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::drive::key;
use mapdata::{UsePose, UseStand};

pub(super) use carry::{Strand, WalkIn, no_way_home};
pub(in super::super) use carry::HealthyMan;
pub(super) use crossing::WalkThrough;
use carry::NO_WAY_HOME_FROM_IT;
#[cfg(test)]
pub(crate) use crossing::routed_asks;
pub(super) use crossing::stop_short;
#[cfg(test)]
pub(crate) use crossing::routed_crossing_to;
pub(crate) use crossing::{
    Crossing, CrossingAsk, ENTRY_WITHIN_M, crossing_to, needs_crossing_at, routed_crossing_ask, zone_errand, zone_spend_rows,
};
pub(super) use stand::aimed_at;
#[cfg(test)]
pub(crate) use stand::{BATTERY_AIM_M, TAKE_PITCH_MAX_RAD, TAKE_PITCH_RAD};
pub(crate) use stand::{BELOW_STAND_M, TakeStand};
pub(crate) use stand::{RayMeets, meet_aim, view_ray_meets_at};
#[cfg(test)]
pub(crate) use take::StandFail;
pub(crate) use take::{FailedStand, NO_STAND_LEFT, TakeEnd, TeamTakes, UsePresses, personal_failure};
pub(crate) use take_block::contract_inputs;
#[cfg(test)]
pub(crate) use take_block::POCKET_BLOCK;
pub(crate) use take_block::{ENTRY_PENDING, TakeBlocks, note_take_blocks, take_blocks};

use carry::{carry_ended, carry_forecast, clear_home_stand, forecast_from_here, forecast_line, not_taken_yet, stand_in_line};
#[cfg(test)]
use carry::tally;
use crossing::crossing_leaves_give_up;
use stand::{AT_STAND_UP_M, SETTLE_MS, coast_m, upright_nearest_m, use_ray_miss};
pub(super) use take::use_seen;
use take::{FROM_M, ZONE_HURTS_TOO_MUCH, meets_from_fetch, presses_at, storey_walk_ms, take, take_threat, taken_line};
use ways::{APPROACH_CLOSE_M, way_home, way_out_approach};

/// No fire this long after a use pressed at a battery: the take may have
/// worked, and `PlaceView::carried` comes with the worlds, up to 2 s
/// after it; a fire press while carrying drops the battery in the game
/// (0x2D8E73..0x2D8EC8, PROVEN). In the bench's traces every fire drop
/// left was 0.45-0.85 s after a take. GUESS: the worlds' 2 s.
const TAKE_HOLD_FIRE_MS: u32 = 2_000;
/// A carrier letting go of its battery presses again (fire, which drops it
/// as the drop key does: 0x2D8E73..0x2D8EC8, PROVEN) if the view still
/// shows it carried this long after: past the worlds' lag. GUESS.
pub(super) const LET_GO_AGAIN_MS: u32 = 2_500;
/// A put-in takes this long before the battery is in, ms: the battery's put
/// state lasts `states[2].put_time`, 0.6 s (`docs/notes/battery_pickup.md`;
/// a take's battery is in hand at once). PROVEN that the state lasts it;
/// LIKELY that the battery goes in at its end: in the owner's Cologne match
/// of 2026-10-24 all 6 put-ins judged failed after [`USE_SEEN_MS`] went in
/// 0.3-3.3 s later, by the same carrier.
const PUT_TIME_MS: u32 = 600;
/// A put-in's use whose ray (the client's, 2 m from the eye) passes the
/// use box's middle farther than this, metres, missed it: no put began, and
/// the next use need not wait for one. GUESS: the box's size is not known
/// (the bench's stand-in takes 0.6 m); 1 m is well outside it.
const PUT_MISS_M: f32 = 1.0;
/// The bot is at a stand within this of its floor, metres.
const STAND_AT_M: f32 = 0.6;
/// At a stand this long with no press possible, it tries the next stand.
const STAND_STILL_MS: u32 = 3_000;

/// The take's counters for the bench (`tests/tallies/take.rs`): presses checked against the world, stands the world put the
/// body off, and the team's memory at work. Nothing counts outside the tests.
pub(crate) mod take_counts {
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Count {
        /// [take.world_stand] A press where the world had the body at the stand.
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        WorldThere,
        /// ... a press after waiting `wait_ms` with no world since the arrival.
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        WorldNone,
        /// ... a stand given up: the world had the body off it.
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        WorldOff,
        /// [take.team_memory] A battery set aside for the team after its failed plays (A394: any but "no way" last).
        TeamAsideNoStand,
        /// ... a battery set aside for the team after "no way to its goal".
        TeamAsideNoWay,
        /// ... a stand a teammate gave up, shared.
        TeamStandShared,
        /// [take.far_stands] A take went for a far stand (over 1.2 m).
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        FarStandUsed,
        /// [take.cross_from_zone] A crossing's search asked from a zone floor after the plain search failed ...
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        ZoneSearchAsked,
        /// ... and it found the way.
        #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
        ZoneSearchFound,
        /// [take.pitch] A use pressed at a stand looking down past 1 rad, the view on the battery ...
        SteepPressAimed,
        /// ... or there only after `SETTLE_MS` (not called aimed).
        SteepPressLate,
        /// [take.drop_impossible] A battery the HUD showed where no floor holds it, dropped from the team's belief ...
        ImpossibleDropped,
        /// ... and a look set where it last lay on a floor.
        ImpossibleLook,
        /// [take.zone_look] A zone spawner offered to the search from a dry look spot ...
        ZoneLookOffered,
        /// ... and a search step walking to it.
        ZoneLookWalk,
        /// [commit.finish_take] A commander pass that kept a take within reach, unseen, before its first press ...
        FinishKept,
        /// ... and one where a heal or a retreat, the bot's best, took it.
        FinishLeftToSurvive,
        /// [take.on_the_move] A take's first press, made on the move (the bot's view ray met the box) ...
        PressOnTheMove,
        /// ... one that started no use (the old take after it) ...
        OnTheMoveMissed,
        /// ... and a walk in that made no press (the old take after it).
        OnTheMoveNoPress,
        /// [phase 2 #11] A tick of a walk in whose eye had the box within the use ray and whose view passed it by.
        OnTheMoveRayMissed,
        /// [phase 2 #11] A tick the view ray met the box while the view was held for a throw: no press.
        OnTheMoveRefused,
        /// [take.known_threats] A take step within reach that waited for a man known by the battery, out of sight ...
        WaitKnown,
        /// ... a commander pass that did not hold a take to finish first for one ...
        FinishRefusedKnown,
        /// ... and a battery's candidate whose enemies weighed more by their distance than by their count.
        ScoreWeighed,
        /// [OB1] A Collect candidates' test that read a carrier's way home the map keeps (`Ctx::collect_block`) ...
        CarryWayRead,
        /// ... and found none: the battery is no candidate.
        NoWayHomeKept,
        /// [take.press_on_meet] A tick of a take whose view ray met the battery's box (`drive::press_on_meet`) ...
        MeetTick,
        /// ... one with the key down from the tick before: let go, so the next press is a down edge ...
        MeetLetGo,
        /// ... a take that ended carrying the battery, and the drive's presses it made (summed) ...
        Taken,
        TakenPresses,
        /// ... and its time from the play's start to the carry seen, ms (summed) ...
        TakenMs,
        /// ... and a stand given up with no press from it in `SETTLE_MS`: the view ray met no box there ...
        StandNoMeet,
        /// ... and a try at a stand begun by the drive's press on the view ray, or by the take's own press with the view settled.
        TryByRay,
        TryByAim,
    }

    #[cfg(test)]
    const ALL: usize = 35;

    /// The names of the counts, in order, for the bench's line.
    #[cfg(test)]
    pub(crate) const NAMES: [&str; ALL] = [
        "world_there",
        "world_none",
        "world_off",
        "team_aside_no_stand",
        "team_aside_no_way",
        "team_stand_shared",
        "far_stand_used",
        "zone_search_asked",
        "zone_search_found",
        "steep_press_aimed",
        "steep_press_late",
        "impossible_dropped",
        "impossible_look",
        "zone_look_offered",
        "zone_look_walk",
        "finish_kept",
        "finish_left_to_survive",
        "press_on_the_move",
        "on_the_move_missed",
        "on_the_move_no_press",
        "on_the_move_ray_missed",
        "on_the_move_refused",
        "wait_known",
        "finish_refused_known",
        "score_weighed",
        "carry_way_read",
        "no_way_home_kept",
        "meet_tick",
        "meet_let_go",
        "taken",
        "taken_presses",
        "taken_ms",
        "stand_no_meet",
        "try_by_ray",
        "try_by_aim",
    ];

    #[cfg(test)]
    static COUNTS: [std::sync::atomic::AtomicU64; ALL] = [const { std::sync::atomic::AtomicU64::new(0) }; ALL];

    #[cfg_attr(not(test), allow(unused_variables))]
    pub(crate) fn count(what: Count) {
        add(what, 1);
    }

    /// `n` more of `what` (a sum: presses, ms).
    #[cfg_attr(not(test), allow(unused_variables))]
    pub(super) fn add(what: Count, n: u64) {
        #[cfg(test)]
        COUNTS[what as usize].fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn counts() -> [u64; ALL] {
        std::array::from_fn(|k| COUNTS[k].load(std::sync::atomic::Ordering::Relaxed))
    }
}

/// [A394 (b), `commit.finish_take`] Whether a Collect play in `state` on `target` is a take to finish before another play
/// takes the bot (the commander's `team::Commit::Finish`; the batteries findings of 2026-11-14, C2: 21 plays replaced
/// within 3 m of their battery, 20 of those bots killed there): it goes for a battery lying within `hold_near_m` across
/// (Fetch or Take), has pressed no use this play (a press either starts a use, which the client carries on with no key or
/// look, or fails: the take's own stands and the commander decide again), does not carry, and no enemy within `exposed_m`
/// sees it ([`Ctx::exposed_to`], the take's own rule for fighting first). What it reads is the bot's own: its play, its
/// feet, the battery the team knows lying there, the enemies it sees.
pub(super) fn finishing(state: &State, target: TargetRef, cx: &Ctx) -> bool {
    // [anomaly batteries] A take inside an energy core's zones is finished by its own walk out: no other play takes the bot
    // inside, where its way out is the take's.
    if matches!(state, State::ZoneTake(_)) {
        return true;
    }
    let num = |number| cx.num(number);
    let unpressed = match state {
        State::Fetch { .. } => true,
        State::Take { tries, tried, first, .. } => match first {
            FirstPress::OnTheMove => true,
            FirstPress::Pressed(_) | FirstPress::Stands { pressed: true } => false,
            FirstPress::Stands { pressed: false } => *tries == 0 && tried.is_empty(),
        },
        _ => false,
    };
    let TargetRef::Battery(battery) = target else {
        return false;
    };
    let Some(at) = cx.battery_lying(battery).filter(|&at| cx.me.feet.distance_xz(at) <= num(n::HOLD_NEAR_M)) else {
        return false;
    };
    if !unpressed || cx.me.carried.battery().is_some() {
        return false;
    }
    match take_threat(cx, at) {
        None => true,
        Some(TakeThreat { by: ThreatBy::Sight, .. }) => false,
        // [take.known_threats] Not held against another play with a man known by the battery.
        Some(TakeThreat { by: ThreatBy::Spot { .. }, .. }) => {
            take_counts::count(take_counts::Count::FinishRefusedKnown);
            false
        }
    }
}

/// Whether the feet are over the floor a walk to `at` ends on
/// (`path::goal_floor`) by more than `motor::ARRIVE_ABOVE_M` (an overhang, a
/// box top), the motor's rule for a route's end (`motor::arrived`). Under
/// it is not asked: Take goes up by the route itself once a stand there
/// failed (`BELOW_STAND_M`), and refusing the take from under it cost the
/// batt bench stuck +9.1 (5.4 SE) and quick ends +17.9 (2.3 SE) at 16 seeds.
/// No floor: false.
fn over_goal(cx: &Ctx, at: Vec3) -> bool {
    use crate::v026g::bots::motor::ARRIVE_ABOVE_M;
    let grid = &cx.tactics.world.grid;
    crate::v026g::bots::path::goal_floor(grid, at)
        .is_some_and(|node| cx.me.feet.y - grid.position(node).y > ARRIVE_ABOVE_M)
}

/// A Take over its battery's floor this near across, metres, for this long,
/// ms, with the route down not taking it there, is a battery out of its
/// reach for now (a drop route of 15 m at a bot's pace is 5 s; GUESS, to
/// bench).
const WRONG_FLOOR_ACROSS_M: f32 = 3.0;
const WRONG_FLOOR_MS: u32 = 8_000;
/// The failure that says so: set aside whenever it comes, not only when
/// the play was quick ([`fails_aside`]).
const WRONG_FLOOR: &str = "no way down to its floor";

/// Whether a play that failed for `why` sets its target aside however long
/// it had run: it proved the target out of reach for now.
pub(crate) fn fails_aside(why: &str) -> bool {
    why == WRONG_FLOOR || why == NO_WAY_HOME_FROM_IT || why == zone_wait::ZONE_WAIT_OVER
}

super::num::numbers! { Collect {
    REACH_M = 1.5,
    /// A bot going for a battery that is over 2 m off its reckoning within
    /// `fall_near_m` of it fell there (a ledge by it); after `falls_aside`
    /// such falls of the team within `falls_window_s`, the battery is not
    /// offered for `falls_aside_s` after the last (0: never).
    FALL_NEAR_M = 8.0,
    FALLS_ASIDE = 3.0,
    FALLS_WINDOW_S = 120.0,
    FALLS_ASIDE_S = 60.0,
    /// Within `hold_near_m` of the battery, a take waits while an enemy
    /// within `exposed_m` sees the bot, not reloading (a reload pressed
    /// within `reload_cover_s`) and kept busy by no teammate with a clear
    /// line to him from within `cover_m` (`Ctx::exposed_to`): it fights
    /// first; within it and unseen, the take is finished before another play
    /// (`commit.finish_take`, [`finishing`]). `hold_near_m` 3 m: the live
    /// recordings had 21 Collect plays replaced within 3 m of their battery,
    /// 20 of those bots killed there (the batteries findings of 2026-11-14,
    /// C2). `exposed_m` 25 m: benched against 0 and 40 m on the battery soak
    /// and the real-map bench (docs/notes/player_bots_behaviour.md §2.3: at
    /// 25 m a third of the flat floor's takers' deaths go and the batteries
    /// brought stay; at 40 m 9 % fewer are brought). `reload_cover_s` and
    /// `cover_m` were not measured (§2.3).
    HOLD_NEAR_M = 3.0,
    EXPOSED_M = 25.0,
    RELOAD_COVER_S = 1.5,
    COVER_M = 40.0,
    /// A take's try is judged this long and a world after its first press, the drive's presses going on meanwhile
    /// ([take.press_on_meet]); a put-in's next press waits this long.
    USE_EVERY_S = 1.2,
    /// Uses pressed at one stand; stands tried a take (the first where it
    /// stopped, then round the battery, `ring_stands`); how long it may
    /// take to reach a stand, seconds.
    TRIES = 2.0,
    STANDS = 4.0,
    STAND_WALK_S = 5.0,
    GIVE_UP_S = 120.0,
    /// [zone errand] The longest a fetch waits on the last dry floor for its battery's zones to open the way in and out. What waiting
    /// replaces: the battery set aside for `take.team_memory.aside_s` (20 s), so no longer than that. The longest need on the
    /// offered maps: Vostok's transformer Electra leaves 14 s of every 21.2 s, and the farthest of its batteries takes about 12 s in
    /// and out, so a bot that comes at the worst moment waits 19 s. A zone on for 40-60 s is waited for in its last 20 s only.
    ZONE_WAIT_S = 20.0,
    /// A spawner's spot weighs this times the chance a missing battery lies
    /// in sight of it (missing batteries x spots worth a look within
    /// `cluster_m` of it / all spots worth a look), at least `search_min`.
    SEARCH_WEIGHT = 0.9,
    SEARCH_MIN = 0.25,
    CLUSTER_M = 30.0,
    /// A spot within this of one a teammate is going to look at is his.
    SPREAD_M = 20.0,
    /// A spot whose chance times its risk (below) is under this is not
    /// looked at: a search that may find nothing takeable stops.
    SEARCH_CUT = 0.1,
    /// The enemy clears his side: a spot's prior falls by up to this share,
    /// the more the nearer his container (from the map's middle on) and
    /// the longer the match has run (fully after `clear_s`).
    CLEAR_SHARE = 0.8,
    CLEAR_S = 120.0,
    /// Each loss of the team within `danger_m` of a spot, or of a bot on
    /// its way to it, takes this share off (fading over `LOSS_KEEP_MS`).
    DANGER_CUT = 0.4,
    DANGER_M = 25.0,
    /// A spot in the enemy's third loses up to this share, the deeper the
    /// more (at his container all of it).
    DEEP_CUT = 0.5,
    /// A look where an enemy carrier died with a battery (`LookSpot`):
    /// this times its score, above any spawner's spot.
    LOOK_WEIGHT = 1.0,
    /// A look round our container after a theft whose thief dropped the
    /// battery alive (`LookSpot::theft`): this times its score.
    THEFT_LOOK_WEIGHT = 1.0,
    /// A carrier's way home (`way_home`): by its side's human route that
    /// passes within `home_route_m` of it, when the straight way has known
    /// danger (an enemy seen, a teammate killed lately) within
    /// `home_danger_m` of it and the route's way has less, at most
    /// `home_detour` times as long. GUESSES; measured on the real-map bench.
    HOME_ROUTE_M = 20.0,
    HOME_DANGER_M = 20.0,
    HOME_DETOUR = 1.4,
}}

/// Spawners' slots come after the batteries'.
const SPAWNER_SLOT: u32 = 0x1_0000;
/// Look spots' slots (by battery) after the spawners'.
const LOOK_SLOT: u32 = 0x2_0000;
/// The one slot of all the team's looks after a theft dropped alive.
const THEFT_LOOK_SLOT: u32 = 0x3_0000;

/// Where `at` lies between the team's container (0) and the enemy's (1),
/// along the line between them; none without both containers.
fn toward_enemy(cx: &Ctx, at: Vec3) -> Option<f32> {
    let ours = cx.own_container()?.at;
    let theirs = cx.view.containers.iter().find(|c| !c.is_of(cx.me.side))?.at;
    let (dx, dz) = (theirs.x - ours.x, theirs.z - ours.z);
    let length = dx * dx + dz * dz;
    if length < 1.0 {
        return None;
    }
    Some((((at.x - ours.x) * dx + (at.z - ours.z) * dz) / length).clamp(0.0, 1.0))
}

/// How likely a spawner's spot not yet seen still holds a missing battery,
/// against the others: a spot no way leads to all match (`shut`) keeps
/// what lies there (1); else the enemy may have taken it, the more likely
/// the nearer his container and the longer the match has run.
fn search_prior(cx: &Ctx, at: Vec3, shut: bool) -> f32 {
    if shut {
        return 1.0;
    }
    let num = |number| cx.num(number);
    let theirs = toward_enemy(cx, at).map_or(0.0, |s| ((s - 0.5) * 2.0).clamp(0.0, 1.0));
    let ran = (cx.now as f32 / 1000.0 / num(n::CLEAR_S).max(1.0)).min(1.0);
    1.0 - num(n::CLEAR_SHARE) * theirs * ran
}

/// A spot's worth for the team's deaths lately: each loss within
/// `danger_m` of it, or of a bot sent to look at it, takes `danger_cut`
/// off, fading over [`LOSS_KEEP_MS`] (the kill feed; what a team sees).
fn search_danger(cx: &Ctx, index: usize, at: Vec3) -> f32 {
    use crate::v026g::bots::know::LOSS_KEEP_MS;
    let num = |number| cx.num(number);
    let (cut, near) = (num(n::DANGER_CUT), num(n::DANGER_M));
    cx.team
        .combat.losses
        .iter()
        .filter(|loss| loss.spawner == Some(index) || loss.at.distance_xz(at) <= near)
        .map(|loss| {
            let fresh = 1.0 - cx.now.saturating_sub(loss.time) as f32 / LOSS_KEEP_MS as f32;
            1.0 - cut * fresh.clamp(0.0, 1.0)
        })
        .product()
}

/// A spot's worth for how deep it lies in the enemy's third.
fn search_depth(cx: &Ctx, at: Vec3) -> f32 {
    let deep = toward_enemy(cx, at).map_or(0.0, |s| ((s - 2.0 / 3.0) * 3.0).clamp(0.0, 1.0));
    1.0 - cx.num(n::DEEP_CUT) * deep
}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.25),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
            Consideration::new(Input::EnemiesNearTarget, 0.0, ENEMIES_OUT, Curve::Linear)
                .inverted(),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Collect,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// The enemies known by a battery (within 25 m, [`Input::EnemiesNearTarget`])
/// at which it scores out of Collect: the consideration's top in [`tuning`].
const ENEMIES_OUT: f32 = 4.0;

/// [take.known_threats] The enemies known by a battery lying at `at`, for its score: a man at the battery holds it. Each
/// whose last spot the team's own senses gave and that still lives (`Track::own`, [`Ctx::spot_lives`], as
/// [`Ctx::take_threat`] reads him), not heard reloading within `reload_cover_s` ([`Ctx::reloading`]), and not kept busy by
/// a teammate (only a man the bot sees now can be: a clear line to him within `cover_m`, no cloud on it, [`Ctx::covers`];
/// a line to a spot nobody sees keeps nobody busy), with that spot within the take's `hold_near_m` of the battery, weighs
/// [`ENEMIES_OUT`] alone and holds it ([`Weighed::held`]): there the take itself waits for him ([`Ctx::take_threat`]).
/// Every other remembered enemy weighs as the count: one within [`ENEMIES_NEAR_M`] by his latest place, as
/// [`Input::EnemiesNearTarget`] counts him. A man reloading or kept busy is one the take goes past, as the take itself
/// reads him.
///
/// [hold near only] Between `hold_near_m` and `exposed_m` a spot weighed by a straight line from [`ENEMIES_OUT`] down to
/// one before, so one or two men heard 4-10 m off weighed a battery out (one at 3.6 m weighed 3.9). Now beyond
/// `hold_near_m` each man counts one, against [`ENEMIES_OUT`] as the count always went: four of them put it out.
///
/// [own battery] With `own` (a battery the HUD showed stolen from our container lately, `TeamKnowledge::thefts`): a man
/// known by his spot alone, not seen now, weighs as the count does (one within [`ENEMIES_NEAR_M`]) and holds nothing. The
/// battery stays a Collect candidate, whose walk in at his spot is `take.clear_first`'s: the look that clears his spot, then
/// the take. Before, the thief's last spot by our own battery, dropped by our container, held it out until a mate looked the
/// spot clear or his track dropped (about 40 s); a lone bot raided instead (the theft-drop test's (12, 0, 33) case: taken
/// at 45 s against 14.4 s). An own flag lying loose is returned first, as the CTF bots' rule has it. A man seen weighs as
/// before.
fn enemies_weighed(cx: &Ctx, at: Vec3, own: bool) -> Weighed {
    let num = |number| cx.num(number);
    let (held_m, exposed_m, cover_m) = (num(n::HOLD_NEAR_M), num(n::EXPOSED_M), num(n::COVER_M));
    let reload_ms = (num(n::RELOAD_COVER_S) * 1000.0) as u32;
    let veil = Some(cx.view.smoke.veil(cx.view.clock, &cx.tuning.smoke));
    let mates = cx.coverers();
    let count = |t: &crate::v026g::bots::know::Track| f32::from(t.at.distance_xz(at) < ENEMIES_NEAR_M);
    let seen_now = |t: &crate::v026g::bots::know::Track| {
        t.source == crate::v026g::bots::know::Source::Seen && cx.now <= t.time + SEEN_NOW_MS
    };
    // [weigh fresh spots] A spot weighs by its distance only while it tells where he is: no fairer sensing of him came since
    // (anything but a cheat's, `Track::time` past the spot's), and it is younger than a sprint out of the take's reach
    // (`exposed_m` at `Kinematics::sprint`, 25 m at 4.96 m/s: 5.0 s). Past either it weighs as the count. In the four local
    // test matches of 2026-11-19, 593 of 3,453 battery refusals for "enemies by it" rested on men more than 25 m off by then.
    let fresh_ms = (exposed_m / cx.tuning.kin.sprint.max(0.1) * 1000.0) as u32;
    let tells = |t: &crate::v026g::bots::know::Track, time: u32| {
        cx.now <= time.saturating_add(fresh_ms)
            && !(t.time > time && !matches!(t.source, crate::v026g::bots::know::Source::Cheat(_)))
    };
    cx.memory.tracks().iter().fold(Weighed { sum: 0.0, held: false }, |w, t| {
        match t.own.filter(|&(_, time)| cx.spot_lives(t.who, time) && tells(t, time)) {
            Some(_) if own && !seen_now(t) => Weighed { sum: w.sum + count(t), ..w },
            Some((spot, _))
                if spot.distance_xz(at) <= held_m
                    && !cx.reloading(t.who, reload_ms)
                    && !(seen_now(t) && mates.iter().any(|mate| cx.covers(mate, Ctx::standing_eye(spot), cover_m, veil))) =>
            {
                Weighed { sum: w.sum + ENEMIES_OUT, held: true }
            }
            _ => Weighed { sum: w.sum + count(t), ..w },
        }
    })
}

/// [take.known_threats] A battery's enemies weighed by their distance ([`enemies_weighed`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Weighed {
    /// The sum of their weights: [`ENEMIES_OUT`] for a man at it, one for any other within [`ENEMIES_NEAR_M`].
    sum: f32,
    /// One of them stands by it: his spot within the take's `hold_near_m` (the take's own threat, [`Ctx::take_threat`]).
    held: bool,
}

/// How many enemies over [`ENEMIES_OUT`] a bot already on a battery's
/// Collect stands before the battery scores out for it: while
/// [`ENEMIES_OUT`] or more are known by it, the bot reads this many fewer. A
/// battery out comes back only below [`ENEMIES_OUT`] (hysteresis). With
/// `take.known_threats` on the sum weighed by distance ([`enemies_weighed`]),
/// and not while a man stands by the battery ([`Weighed::held`]).
///
/// GUESS (2026-10-25): one enemy. Why: the count is of the bot's remembered
/// enemies (`Memory::tracks`), whose spots move with sight, hearing and
/// callouts and which drop when not sensed for a while, so the 4th one's
/// spot crossing 25 m, or his track dropping, flipped the battery in and
/// out. level_02 day 2 10v10, 16 seeds (a182512a): 1,135 times out for
/// "enemies by it", a median 2.5 s out, 47% back within 2 s; the bot left
/// its Collect each time. A bot that is not on the battery yet reads the
/// count as it is.
///
/// Only while the bot has no enemy in sight (noticed): one in sight with the
/// count at the cut-off is a fight by a crowded battery, not a track's spot
/// moving. Held at all times, the deaths on a Collect with 4 or more enemies
/// within 25 m doubled (batt 4-5/9-10/13-15 x 16 seeds: 19 -> 40, 31 -> 48,
/// 23 -> 40); of the deaths the bot was held through (28, 34, 24), 25, 28
/// and 23 had an enemy in sight. A hold only near the battery would have
/// missed the flicker: of 1,267 drop-outs for the enemies, 898 came with the
/// bot over 25 m off it and 70 within 10 m.
const COLLECT_ENEMY_MARGIN: f32 = 1.0;

fn is_push_taker(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            cx.team.orders.push.role(cx.me.place),
            Some(crate::v026g::bots::push::Role::Taker(t)) if t.play() == (PlayKind::Collect, target)
        )
}

fn push_has_live_mate(cx: &Ctx) -> bool {
    cx.team
        .orders.push
        .members()
        .into_iter()
        .any(|m| m != cx.me.place && cx.view.place(m).is_some_and(|p| p.alive))
}

fn push_gathering(cx: &Ctx, target: TargetRef) -> bool {
    cx.tuning.mods.push.is_some()
        && matches!(
            &cx.team.orders.push,
            crate::v026g::bots::push::Push::Gather { target: pt, taker, .. }
                if *taker == cx.me.place && pt.play() == (PlayKind::Collect, target)
        )
}

fn push_stage_m(cx: &Ctx) -> f32 {
    cx.tuning
        .mods
        .raid_regroup
        .map(|r| r.stage_m)
        .or_else(|| cx.tuning.mods.raid_approach.map(|a| a.stage_m))
        .unwrap_or_else(|| cx.num(n::EXPOSED_M))
}

/// Nearest reachable cover spot out of a known defender's sight for a battery Push taker staging
/// during `Push::Gather`, or `None` if already out of sight or no cover exists on the ring.
fn push_gather_cover(cx: &Ctx, at: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let spot = cx
        .memory
        .tracks()
        .iter()
        .filter_map(|t| t.own.filter(|&(_, time)| cx.spot_lives(t.who, time)).map(|(spot, _)| spot))
        .filter(|&spot| spot.distance_xz(at) <= ENEMIES_NEAR_M)
        .find(|&spot| cx.tactics.sees(Ctx::standing_eye(spot), cx.me.eye()))?;
    let me = cx.me.feet;
    let now_m = me.distance_xz(spot);
    let from = now_m.max(cx.num(n::HOLD_NEAR_M));
    let to = push_stage_m(cx).max(from + 6.0);
    let query = crate::v026g::bots::tactics::SpotQuery {
        unseen_by: Some(spot),
        side: cx.bot.map_side,
        ..crate::v026g::bots::tactics::SpotQuery::ring(spot, from, to)
    };
    cx.tactics
        .spots(&query, cx.now, query.samples, rng)
        .into_iter()
        .map(|s| s.at)
        .filter(|&cover| cover.distance_xz(spot) >= now_m && cx.can_go(cover))
        .min_by(|a, b| me.distance_xz(*a).total_cmp(&me.distance_xz(*b)))
}

/// Bot's Collect candidate for lying battery `battery` (`None`: scored out
/// or set aside), with [`COLLECT_ENEMY_MARGIN`] for the one it is on while
/// it has no enemy in sight.
fn battery_candidate(cx: &Ctx, battery: usize) -> Option<Candidate> {
    let target = TargetRef::Battery(battery);
    let slot = Some(battery as u32);
    let on_it = matches!(cx.bot.current, Some((PlayKind::Collect, t, _)) if t == target);
    let counted = cx.input(Input::EnemiesNearTarget, PlayKind::Collect, target);
    let near = match cx.battery_lying(battery) {
        Some(at) => {
            let own = cx.team.stolen.thefts.iter().any(|theft| theft.battery == battery);
            let weighed = enemies_weighed(cx, at, own);
            if weighed.sum > counted {
                take_counts::count(take_counts::Count::ScoreWeighed);
            }
            weighed
        }
        None => Weighed { sum: counted, held: false },
    };
    // [fix-team push `mods.push`] While a battery push has live mates, its taker is not zeroed by
    // `Weighed::held` or defenders while escorts converge from beyond `group_m` (symmetric with
    // `plays/raid.rs`); other push members count the guard net of live mates within `group_m`.
    let push_grouped = is_push_taker(cx, target) && push_has_live_mate(cx);
    let (counted, near) = if push_grouped {
        (0.0, Weighed { sum: 0.0, held: false })
    } else if let Some(mates) = cx.push_mates(target).filter(|&m| m > 0) {
        let m = mates as f32;
        ((counted - m).max(0.0), Weighed { sum: (near.sum - m).max(0.0), held: false })
    } else {
        (counted, near)
    };
    // A crossing's damage weighs against it (`Crossing::cost`): a dry
    // battery as good wins.
    let dry = cx
        .battery_lying(battery)
        .and_then(|at| cx.crossing(at))
        .map_or(1.0, |c| (1.0 - cx.budget().reserve.share(c.cost())).max(0.0));
    battery_candidate_given(cx, target, slot, on_it, push_grouped, counted, near).map(|mut candidate| {
        if dry < 1.0 {
            candidate.score = Score::new(candidate.score.get() * dry);
        }
        candidate
    })
}

/// [`battery_candidate`] before a crossing's cost.
fn battery_candidate_given(
    cx: &Ctx,
    target: TargetRef,
    slot: Option<u32>,
    on_it: bool,
    push_grouped: bool,
    counted: f32,
    near: Weighed,
) -> Option<Candidate> {
    let mut given = [(Input::PathDist, 0.0); 2];
    let mut n = 0;
    let calm_on_it = on_it && cx.memory.all_seen(cx.now, cx.view.clock).is_empty();
    if push_grouped {
        given[n] = (Input::EnemiesNearTarget, 0.0);
        n += 1;
    } else {
        let near = if calm_on_it && !near.held { near.sum - COLLECT_ENEMY_MARGIN } else { near.sum };
        given[n] = (Input::EnemiesNearTarget, near);
        n += 1;
    }
    let _ = counted;
    if n == 0 {
        cx.candidate(PlayKind::Collect, target, slot)
    } else {
        cx.candidate_given(PlayKind::Collect, target, slot, &given[..n])
    }
}

/// [owner-5] A spawner the battery search skipped (`take.zone_look`, `take.zone_take`): one line per bot, spawner and
/// filter in a match (A354, C6: which filter drops a zone's spawners). `shut`: no way to it all match, else its battery
/// cannot be taken where it lies (a zone's).
fn spawner_skipped(cx: &Ctx, index: usize, item: Vec3, shut: bool, filter: &str) {
    let why = format!("{filter} ({})", if shut { "no way to it all match" } else { "not takeable where it lies" });
    let key = crate::v026g::bots::nav_log::key(("spawner", index, filter));
    cx.lines.push(crate::v026g::bots::nav_log::Kind::Spawner, Some(key), crate::v026g::bots::nav_log::spawner_line(index, item, &why));
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().has_items() {
        return;
    }
    // Carrying already: bring it home, at the top of the objective band.
    // Hurt or among enemies too: what scores a battery to fetch does not
    // score one in hand, and a carrier given another play fires, which in
    // the game drops it. In 919 human carries under fire, those who kept
    // carrying did no worse than those who dropped.
    if let Some(battery) = cx.me.carried.battery() {
        // Yield to a running LateDenial play so it keeps Rank::Alarm to drop its stolen battery.
        if matches!(cx.bot.current, Some((PlayKind::LateDenial, _, _))) {
            return;
        }
        // Its escape from a pocket given up, the commander gives it no
        // slotted play (`team::assign_trapped`): no slot, so its Collect
        // stays to let go of the battery (`State::LetGo`). Nobody else can
        // take a battery in its hands anyway.
        // Emit directly at Rank::Alarm without gating on `set_aside` (as `Sneak` does when carrying),
        // so a carrier is never dropped into a fight play that fires and drops the battery.
        let gave_up = cx.trapped().is_some_and(|t| t.gave_up);
        let slot = (!gave_up).then_some(SlotKey {
            kind: PlayKind::Collect,
            key: battery as u32,
        });
        out.push(Candidate {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(battery),
            rank: Rank::Alarm,
            score: Score::ONE,
            why: Explain::default(),
            slot,
        });
        return;
    }
    for battery in 0..cx.view.batteries.len() {
        if cx.battery_lying(battery).is_some_and(|at| cx.collect_block(at).is_none()) {
            out.extend(battery_candidate(cx, battery));
        }
    }
    if cx.tuning.cheats.batteries {
        return;
    }
    // A battery an enemy carrier dropped where he died, which the team
    // cannot see: a look where the team last sensed him, near the top of
    // the band (one bot a spot).
    // A battery of ours a thief dropped alive: the spots round our
    // container and where the team last sensed him, all one bot's (one
    // slot), each spot once.
    for (index, look) in cx.team.loose.looks.iter().enumerate() {
        if cx.team.battery(look.battery).is_some()
            || cx.team.loose.looks[..index].iter().any(|l| l.at == look.at)
            || !cx.can_take(look.at)
        {
            continue;
        }
        let (slot, weight) = if look.theft {
            (THEFT_LOOK_SLOT, n::THEFT_LOOK_WEIGHT)
        } else {
            (LOOK_SLOT + look.battery as u32, n::LOOK_WEIGHT)
        };
        if let Some(mut candidate) =
            cx.candidate(PlayKind::Collect, TargetRef::Point(look.at), Some(slot))
        {
            candidate.score = Score::new(candidate.score.get() * cx.num(weight));
            if !candidate.score.is_zero() {
                out.push(candidate);
            }
        }
    }
    // The batteries the team cannot place are looked for at the spawners'
    // spots, by no more bots than are missing, apart from each other, the
    // spots with more spots in sight of them first (one look checks them
    // all, as a human looks round a yard).
    let missing = cx.batteries_unaccounted();
    let searching = matches!(
        cx.bot.current,
        Some((PlayKind::Collect, TargetRef::Spawner(_), _))
    );
    let others: Vec<usize> = cx
        .team
        .running.searching
        .iter()
        .filter(|(place, _)| *place != cx.me.place)
        .map(|(_, index)| *index)
        .collect();
    if missing == 0 || (!searching && others.len() >= missing) {
        return;
    }
    // Timed batteries: a battery just announced comes by a station in play, and the team's bots in a Station play look for
    // it first (whether it came to their station, Station's `look_s`), as players at the stations do. No new search starts
    // in that glance while one of them is at it: searchers sent at the message would drop the search as soon as one of the
    // waiters sees the battery, a moment later. After it the search goes as ever.
    let glance_ms = (cx.num(super::station::n::LOOK_S) * 1000.0) as u32;
    if !searching
        && cx.view.objective().refills_on_a_clock()
        && cx.team.loose.announced.is_some_and(|announced| cx.now < announced.at.saturating_add(glance_ms))
        && cx.team.running.stationed.iter().any(|&place| place != cx.me.place)
    {
        return;
    }
    let spawners = &cx.tactics.world.map.battery_spawners;
    let worth: Vec<usize> = (0..spawners.len())
        .filter(|&i| cx.spawner_worth_checking(i))
        .collect();
    if worth.is_empty() {
        return;
    }
    let num = |number| cx.num(number);
    let (cluster, spread) = (num(n::CLUSTER_M), num(n::SPREAD_M));
    // How likely each spot not yet seen still holds a missing battery
    // (`search_prior`): a spot no way leads to all match surely keeps
    // what lies there; one far on the enemy's side was likely cleared by
    // the enemy since the start.
    let shut: Vec<bool> = worth
        .iter()
        .map(|&i| cx.shut_all_match(spawners[i].item))
        .collect();
    let prior: Vec<f32> = worth
        .iter()
        .zip(&shut)
        .map(|(&i, &shut)| search_prior(cx, spawners[i].item, shut))
        .collect();
    let total: f32 = prior.iter().sum();
    if total <= 0.0 {
        return;
    }
    for (k, &i) in worth.iter().enumerate() {
        let item = spawners[i].item;
        // Its own spot it keeps (else bots near each other trade spots
        // every tick); a new one is not one near a teammate's.
        let own = matches!(cx.bot.current, Some((_, TargetRef::Spawner(j), _)) if j == i);
        let taken = others.iter().any(|&j| {
            spawners
                .get(j)
                .is_some_and(|s| s.item.distance_xz(item) < spread)
        });
        if taken && !own {
            continue;
        }
        // [take.zone_look] A spot whose battery cannot be taken (no way to it all match, or a zone) is searched from a dry floor in
        // sight of it, if there is one: the way there is the look spot's (no way leads into the zone). Off, such a spot is skipped.
        let look_from = if !shut[k] && cx.can_take(item) {
            None
        } else {
            let Some(spot) = cx.zone_look_at(item) else {
                // [owner-5] The log's line: the spot the search skips, and the filter (A354, C6).
                spawner_skipped(cx, i, item, shut[k], "take.zone_look: no dry look spot in sight of it");
                continue;
            };
            // [take.zone_take] Only where a battery there could be taken (a crossing a team behind bears at the bot's pools now):
            // no look at a fire that kills.
            let rule = cx.tuning.take.zone_take;
            if !cx.crossing(item).is_some_and(|c| c.fits_zone_take(&cx.budget(), &rule, cx.zone_spend())) {
                spawner_skipped(cx, i, item, shut[k], "take.zone_take: its crossing not borne");
                continue;
            }
            take_counts::count(take_counts::Count::ZoneLookOffered);
            // [C6] The log's line where the look spot is a band floor (a margin marks it, no zone lists a body there).
            if cx.tactics.world.grid.locate(spot, 0.5).is_some_and(|n| !cx.tactics.hazards.hazard_free(n)) {
                let key = crate::v026g::bots::nav_log::key(("spawner band", i));
                cx.lines.push(crate::v026g::bots::nav_log::Kind::Spawner, Some(key), crate::v026g::bots::nav_log::spawner_band_line(i, item, spot));
            }
            Some(spot)
        };
        // The missing batteries a look round here may find and take: the
        // reachable spots in sight of it, by their share of all spots
        // not seen yet (the shut ones too, so the missing ones may well be
        // there). [take.zone_look] A spot looked at from its dry look spot counts itself: the look tells whether a battery lies
        // there (the team learns it), though no way leads to it.
        let near: f32 = (0..worth.len())
            .filter(|&m| (!shut[m] || (m == k && look_from.is_some())) && spawners[worth[m]].item.distance_xz(item) <= cluster)
            .map(|m| prior[m])
            .sum();
        let chance = (missing as f32 * near / total).min(1.0);
        // Worth less where the team keeps dying lately, and deep in the
        // enemy's third.
        let risk = search_danger(cx, i, item) * search_depth(cx, item);
        if chance * risk < num(n::SEARCH_CUT) {
            continue;
        }
        let weight = (num(n::SEARCH_WEIGHT) * chance).max(num(n::SEARCH_MIN)) * risk;
        let given: Vec<(Input, f32)> = look_from.map(|spot| (Input::PathDist, cx.path_dist(spot))).into_iter().collect();
        if let Some(mut candidate) = cx.candidate_given(
            PlayKind::Collect,
            TargetRef::Spawner(i),
            Some(SPAWNER_SLOT + i as u32),
            &given,
        ) {
            candidate.score = Score::new(candidate.score.get() * weight);
            if !candidate.score.is_zero() {
                out.push(candidate);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Outgoing route approach to a mid/far or contested battery or spawner via
    /// own-side `Flank | Attack | Steal | Sneak` route waypoints before closing directly.
    Approach {
        via: Vec<Vec3>,
        /// True when closing onto a spawner/look (`State::Search`), false for a battery (`State::Fetch`).
        search: bool,
    },
    /// Going to look at a spawner's spot.
    Search,
    /// Active Push taker staged at the gather/approach ring while `Push::Gather` waits for escorts.
    PushGather {
        /// Optional unseen cover spot to step to while staging; `None` stages in place.
        stand: Option<Vec3>,
    },
    /// Walking to the battery's stand. [pit carry] `walk_in`: the pit stand whose pit this fetch reached, the gate passed ([`WalkIn`]).
    /// [zone errand] `gate`: where it is with the battery's zones that open and shut.
    Fetch {
        walk_in: WalkIn,
        gate: zone_wait::Gate,
    },
    Take {
        /// Uses pressed at this stand.
        tries: u8,
        last_use: u32,
        /// The stand it goes to or uses from; `None` until the first: where
        /// it stopped, if a use reaches from there.
        stand: Option<TakeStand>,
        /// Since when it heads for this stand, and since when it stands
        /// there.
        since: u32,
        arrived: Option<u32>,
        /// The stands tried this play.
        tried: Vec<TakeStand>,
        /// Where it last stood a step off the battery: the way it came.
        from: Option<Vec3>,
        /// Stepping back out of a nook since (no straight line to a stand).
        backing: Option<u32>,
        /// A crossing's dry edge (`Crossing`): the battery lies in zones on
        /// all match, walked into in lines.
        crossing: Option<Vec3>,
        /// Since when it has stood within [`WRONG_FLOOR_ACROSS_M`] across of
        /// the battery's stand over that stand's floor ([`over_goal`]) with
        /// the route down not taking it there.
        over_since: Option<u32>,
        /// [take.on_the_move] Where its first press is.
        first: FirstPress,
        /// Since when the take has been waiting on an out-of-sight `ThreatBy::Spot`, so it aborts cleanly instead of freezing forever.
        wait_since: Option<u32>,
    },
    /// [anomaly batteries] A take inside an energy core's zones that switch, by its own way in and out (`zone_take`).
    ZoneTake(super::zone_take::Take),
    /// Home with the battery; `via`: the points of a safer way home along
    /// a human route (`way_home`), chosen at the first step.
    Bring {
        via: Option<Vec<Vec3>>,
    },
    /// Home with the battery, and every search for the way home fails (`Ctx::no_way_lately`): waits for a way, as `Strand` says and for as long, then
    /// lets go (`UnstickTuning::home_no_way_ms`); a way found in the time puts it back to `Bring`.
    Stranded(Strand),
    /// Trapped in a pocket or stranded with no way home: lets go of the battery (pressed at `pressed`)
    /// so it may fight from where it stands; then the play ends ([`LetGoWhy`]).
    LetGo {
        pressed: u32,
        why: LetGoWhy,
    },
    PutIn {
        tries: u8,
        last_use: u32,
        /// Since when it stands within a use of the box (`None`: walking up).
        arrived: Option<u32>,
        /// Its last use's ray provably passed the box ([`PUT_MISS_M`]): no
        /// put began, so no put is waited for.
        missed: bool,
        /// The stand it walks to: a floor from which the game's use ray
        /// meets the box ([`Ctx::nearest_use_stand`]).
        stand: Option<UseStand>,
        /// Since when it has stood at the stand with no press possible.
        still_since: Option<u32>,
        /// Stands it stood on that long and could not press from, and those its search found no way to.
        passed: Vec<Vec3>,
    },
}

impl State {
    /// A fetch not begun ([`State::Fetch`] with no walk in yet).
    pub(crate) fn fetch() -> Self {
        State::Fetch { walk_in: None, gate: zone_wait::Gate::Unasked }
    }

    /// The put-in begun, at `stand` (none: one chosen there).
    fn put_in(stand: Option<UseStand>) -> Self {
        State::PutIn { tries: 0, last_use: 0, arrived: None, missed: false, stand, still_since: None, passed: Vec::new() }
    }
}

/// Why [`State::LetGo`] was entered: trapped in a pocket (ends as `Step::Done`) or stranded with
/// no way home (ends as `Step::Failed(NO_WAY_HOME_FROM_IT)` so `set_aside` / `TeamTakes` marks it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetGoWhy {
    Trapped,
    Stranded,
}

/// [take.on_the_move] A take's first press (A353; the batteries findings of 2026-11-14, C1). The client starts a use on the
/// use key's down edge when one ray from the eye, 1.80 m long, meets the object's shape: no angle, stance, movement or
/// look-settle test (`apply_new_input` 0x2D86E0, edge 0x2D88B1; `detect_usable_object` 0x2D84C0; `using_the_world.md`,
/// PROVEN); a use started goes on with the eye carried within 1.80 m of the point, no key and no look (0x300830). So the
/// first press is made on the move, upright, on the first tick the bot's view ray meets the box; the crouch, the settle
/// wait and the ring of stands are the bots' own, and come only after a press that started nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FirstPress {
    /// Walking in upright at the route's pace, looking at the battery ([`approach`]); pressing on the first tick the view
    /// ray meets the box ([`view_ray_meets`]).
    OnTheMove,
    /// Pressed on the move at this time, ms: standing, looking at it, until the press is judged by a world
    /// ([`use_seen`]).
    Pressed(u32),
    /// The take's stands (crouch, settle, ring): after a press on the move that started nothing (`pressed`), or with none
    /// (the switch off, no walk in for this battery, or the walk in made no press).
    Stands { pressed: bool },
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    if cx.me.carried.battery().is_some() {
        return State::Bring { via: None };
    }
    let search = matches!(target, TargetRef::Spawner(_) | TargetRef::Point(_));
    if matches!(target, TargetRef::Battery(_) | TargetRef::Spawner(_))
        && let Some(goal) = cx.point_of(target)
    {
        let via = way_out_approach(cx, goal, rng);
        if !via.is_empty() {
            return State::Approach { via, search };
        }
    }
    if search {
        State::Search
    } else {
        State::fetch()
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let every = (num(n::USE_EVERY_S) * 1000.0) as u32;
    let tries = num(n::TRIES) as u8;
    // A carrier (or a bot finishing `LetGo`) is never given up on by `give_up_s`:
    // stranded/trapped carriers have their own clocks (`home_no_way_ms` / `escape::GIVE_UP_MS`).
    let keep_carrying = cx.me.carried.battery().is_some() || matches!(state, State::LetGo { .. });
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
        && !keep_carrying
    {
        return Step::Failed("took too long");
    }
    let home = cx.own_container().map(|c| c.at);
    match state {
        State::Approach { .. } | State::Search | State::PushGather { .. } | State::Fetch { .. } | State::Take { .. } if cx.me.carried.battery().is_some() => {
            if matches!(state, State::Fetch { .. } | State::Take { .. }) {
                taken_line(cx, target);
            }
            *state = State::Bring { via: None };
            step(state, target, cx, rng)
        }
        State::Approach { via, search } => {
            let search = *search;
            let Some(at) = cx.point_of(target) else {
                return Step::Failed(if search { "no spawner" } else { "the battery is gone" });
            };
            if search {
                match target {
                    TargetRef::Spawner(index) => {
                        let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                        if cx.team.spawner_seen(index).is_some_and(|seen| seen >= started) {
                            return Step::Done("looked at the spot");
                        }
                        if !cx.spawner_worth_checking(index) {
                            return Step::Done("the spot needs no look");
                        }
                    }
                    TargetRef::Point(_) => {
                        if !cx.team.loose.looks.iter().any(|look| look.at == at) {
                            return Step::Done("looked where the carrier died");
                        }
                    }
                    _ => return Step::Failed("no spawner"),
                }
            } else {
                if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                    return Step::Failed("someone took it");
                }
                if push_gathering(cx, target) && cx.me.feet.distance_xz(at) <= push_stage_m(cx) {
                    *state = State::fetch();
                    return step(state, target, cx, rng);
                }
            }
            let reach = num(n::REACH_M) * 3.0;
            let near = num(n::HOME_DANGER_M) * 0.5;
            let d_goal = cx.me.feet.distance_xz(at);
            if d_goal <= APPROACH_CLOSE_M {
                via.clear();
            } else {
                while via.first().is_some_and(|&p| {
                    cx.me.feet.distance_xz(p) < reach
                        || cx.no_way_lately(p)
                        || !cx.tactics.fine_goal(p, cx.now, cx.bot.map_side)
                        || d_goal <= p.distance_xz(at) + 3.0
                        || cx
                            .team
                            .danger_within(cx.now, 10_000)
                            .any(|d| d.at.distance_xz(p) < near)
                }) {
                    via.remove(0);
                }
            }
            if let Some(&wp) = via.first() {
                if super::breach::waits_for_breach(cx, wp) {
                    return Step::Continue(Intent::stay());
                }
                return Step::Continue(Intent::to(wp, cx.pace_toward(wp)).within(reach * 0.6));
            }
            *state = if search { State::Search } else { State::fetch() };
            step(state, target, cx, rng)
        }
        State::PushGather { stand } => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("the battery is gone");
            };
            if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                return Step::Failed("someone took it");
            }
            if !push_gathering(cx, target) {
                log::debug!(
                    "collect: bot {} advances from push gather toward {:?} at {} ms",
                    cx.me.place,
                    target,
                    cx.now
                );
                *state = State::fetch();
                return step(state, target, cx, rng);
            }
            if let Some(cover) = *stand {
                if cx.me.feet.distance_xz(cover) <= num(n::REACH_M) {
                    *stand = None;
                } else {
                    return Step::Continue(
                        Intent::to(cover, cx.pace_toward(cover))
                            .within(num(n::REACH_M) * 0.6)
                            .looking(Look::At(at)),
                    );
                }
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(at)))
        }
        State::Search => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("no spawner");
            };
            match target {
                TargetRef::Spawner(index) => {
                    let started = cx.bot.current.map_or(0, |(_, _, since)| since);
                    if cx
                        .team
                        .spawner_seen(index)
                        .is_some_and(|seen| seen >= started)
                    {
                        // Whatever lay there is known now: the commander
                        // picks again.
                        return Step::Done("looked at the spot");
                    }
                    if !cx.spawner_worth_checking(index) {
                        return Step::Done("the spot needs no look");
                    }
                }
                // Where an enemy carrier died: looked at once a bot of the
                // team stood by it, or the battery is known (seen there).
                TargetRef::Point(_) => {
                    if !cx.team.loose.looks.iter().any(|look| look.at == at) {
                        return Step::Done("looked where the carrier died");
                    }
                }
                _ => return Step::Failed("no spawner"),
            }
            // [take.zone_look] A spawner whose battery cannot be taken is looked at from its dry look spot.
            if matches!(target, TargetRef::Spawner(_))
                && !cx.can_take(at)
                && let Some(spot) = cx.zone_look_at(at)
            {
                take_counts::count(take_counts::Count::ZoneLookWalk);
                return Step::Continue(Intent::to(spot, cx.zone_pace(cx.pace_toward(spot))).within(1.0).looking(Look::Use(at)));
            }
            let Some(stand) = cx.stand_to_take(at) else {
                return Step::Failed("no way to it");
            };
            // A stand in zones on all match is looked at from its crossing's dry edge, as the take is (`State::Fetch`):
            // `take_block` admitted the spot by that crossing (`RouteCrossing::Total` offers the motor's route as one), and a
            // walk to the stand itself has no way (the look ended at once, "no way to it", for every bot that took it).
            let stand = if cx.needs_crossing(stand) {
                match cx.crossing(at) {
                    Some(crossing) if cx.crossing_bears(&crossing, &cx.budget()) => crossing.edge,
                    Some(_) => return Step::Failed(ZONE_HURTS_TOO_MUCH),
                    None => return Step::Failed("no way to it"),
                }
            } else {
                stand
            };
            zone_wait::to_look(cx, at, stand)
        }
        State::Fetch { .. } => {
            let Some(at) = cx.point_of(target) else {
                return Step::Failed("the battery is gone");
            };
            if !matches!(target, TargetRef::Battery(b) if cx.battery_lying(b).is_some()) {
                return Step::Failed("someone took it");
            }
            // Active Push taker stages at the gather ring while `Push::Gather` waits for escorts.
            let stage_m = push_stage_m(cx);
            if push_gathering(cx, target) && cx.me.feet.distance_xz(at) <= stage_m {
                let cover = push_gather_cover(cx, at, rng);
                log::debug!(
                    "collect: bot {} stages {:.1} m from {:?} for push gather (cover={:?}) at {} ms",
                    cx.me.place,
                    cx.me.feet.distance_xz(at),
                    target,
                    cover,
                    cx.now
                );
                *state = State::PushGather { stand: cover };
                return step(state, target, cx, rng);
            }
            // A hazard switched on round it (the cloud's energy rose).
            let Some(stand) = cx.stand_to_take(at) else {
                return Step::Failed("no way to it");
            };
            // In zones on all match: to its crossing's dry edge first
            // (`Crossing`), while the bot's health bears it.
            let mut routed = false;
            let crossing = if cx.needs_crossing(stand) {
                match cx.crossing(at) {
                    Some(crossing) if cx.crossing_bears(&crossing, &cx.budget()) => {
                        routed = crossing.routed;
                        Some(crossing.edge)
                    }
                    Some(_) => return Step::Failed(ZONE_HURTS_TOO_MUCH),
                    // [anomaly batteries] In an energy core's zones that switch: to the way's dry entry, then the take's own walk.
                    None if super::zone_take::in_core(cx, at) => {
                        let plan = match super::zone_take::decide(cx, at, true) {
                            Ok(plan) => plan,
                            Err(why) => {
                                super::zone_take::fetch_ended(cx, at, why);
                                return Step::Failed("no way to it");
                            }
                        };
                        let grid = &cx.tactics.world.grid;
                        let entry = grid.position(plan.way[0]);
                        // [OB2 pit entry] Near the entry: begun only where the take's straight first step is walked, or where the
                        // walk to the entry ends (`zone_take::fetch_begins`); else walked on to the entry, and why written.
                        if super::zone_take::fetch_near(grid, cx.me.feet, entry, num(n::REACH_M)) {
                            match super::zone_take::fetch_begins(grid, cx.me.feet, &plan.way, num(n::REACH_M)) {
                                Ok(how) => {
                                    super::zone_take::begun_by(cx, at, plan.way[0], how);
                                    *state = State::ZoneTake(super::zone_take::Take::begin(cx, at, plan));
                                    return step(state, target, cx, rng);
                                }
                                Err(why) => super::zone_take::not_begun(cx, at, plan.way[0], why),
                            }
                        }
                        if !cx.can_go(entry) {
                            super::zone_take::fetch_ended(cx, at, "no way to the entry (Ctx::can_go)");
                            return Step::Failed("no way to it");
                        }
                        // [OB2 pit entry] Beside the entry and not begun: walked on to its own floor (`zone_take::fetch_intent`).
                        return Step::Continue(super::zone_take::fetch_intent(grid, cx.me.feet, entry, cx.pace_toward(entry), num(n::REACH_M)));
                    }
                    None => return Step::Failed("no way to it"),
                }
            } else {
                None
            };
            let _ = routed;
            // [zone errand] Its zones shut for now: waited for on the last dry floor.
            if crossing.is_none() && let Some(wait) = zone_wait::before_the_walk_in(cx, state, at, stand) {
                return wait;
            }
            // [bot traps] Taken from its plain stand (not a crossing's edge, not a zone take's walk in, whose rules weigh the
            // zones): the forecast of its carry home (`carrier_home.rs`), asked before the walk in (a stand the side's floors
            // shut off from home may shut the taker in too). Taken when the way is open or a zone on it opens within the
            // carrier's wait, left when no way home opens; a line for each verdict.
            let mut walk_in = match state {
                State::Fetch { walk_in, .. } => *walk_in,
                _ => None,
            };
            // [carrier ahead] No forecast while its way home is still to come from the queue, a few polls: the walk in goes on
            // meanwhile, as on an open way, and the next think asks again.
            if crossing.is_none()
                && let Some((forecast, rest)) = carry_forecast(cx, stand, true, &mut walk_in)
            {
                if let State::Fetch { walk_in: kept, .. } = state {
                    *kept = walk_in;
                }
                // [pit carry] Its line says when only the rest of the way was priced.
                let when = if rest { "fetch (on the pit's floors: the rest, no gate)" } else { "fetch" };
                forecast_line(cx, at, stand, &forecast, when);
                if forecast.refused() {
                    // [pit carry] Refused by this bot's pools: its own failure, as a crossing it does not bear (the team's
                    // memory leaves it out, `personal_failure`); else no way home for the side's carriers.
                    return Step::Failed(if forecast.personal() { ZONE_HURTS_TOO_MUCH } else { NO_WAY_HOME_FROM_IT });
                }
            }
            let battery_stand = stand;
            let stand = crossing.unwrap_or(battery_stand);
            // Or every way in crosses a hazard (a battery ringed by fire):
            // the search said so, and the bot does something else. [row 9] Not within the use's reach: no way is needed.
            if !cx.in_use_reach(at) && !cx.can_go(stand) {
                return Step::Failed("no way to it");
            }
            // [take.on_the_move, F7] The drive pressed USE on a tick of the walk in ([`meets_from_fetch`]): the take reads it.
            let pressed = presses_at(cx, at).is_some();
            // Within reach across and not over the stand's floor
            // (`over_goal`, the motor's rule for a route's end).
            let near = cx.me.feet.distance_xz(stand) <= num(n::REACH_M);
            // [bot traps] At the take itself (in reach, or the walk in's press due): the forecast again, from now (the take may
            // come seconds after the fetch's: a wait out of a known man's sight, a press missed). Over the way the fetch
            // searched: no search here.
            if crossing.is_none()
                && (pressed || near || meets_from_fetch(cx, at, stand))
                && let Some(step) = not_taken_yet(cx, at, stand, pressed)
            {
                return step;
            }
            if pressed || (near && !over_goal(cx, stand)) {
                #[cfg(test)]
                if routed {
                    routed_asks::count(routed_asks::Ask::Begun);
                }
                // [take.on_the_move] A crossing's take walks its line in: its stands.
                let on_the_move = crossing.is_none();
                *state = State::Take {
                    tries: 0,
                    last_use: 0,
                    stand: None,
                    since: cx.now + storey_walk_ms(cx, battery_stand),
                    arrived: None,
                    tried: Vec::new(),
                    from: (cx.me.feet.distance_xz(at) >= FROM_M).then_some(cx.me.feet),
                    backing: None,
                    crossing,
                    over_since: None,
                    first: if on_the_move { FirstPress::OnTheMove } else { FirstPress::Stands { pressed: false } },
                    wait_since: None,
                };
                // [take.on_the_move] On the move: the take's first step at once, no stop.
                if on_the_move {
                    return step(state, target, cx, rng);
                }
                return Step::Continue(Intent::stay().looking(Look::At(at)));
            }
            // Near across but over its floor (an overhang, a box top): a
            // goal within reach across is no goal, so the walk
            // asks for the stand itself, and the route ends there only at its
            // floor's height (`motor::arrived`). Cologne CG-17.
            let within = if near { 0.0 } else { num(n::REACH_M) * 0.6 };
            // [threat.breach] §13: the objective players do not walk into a held lane alone while the team's Breach on it
            // gathers or goes: wait out of it, on once the crossers hold.
            if super::breach::waits_for_breach(cx, stand) {
                return Step::Continue(Intent::stay());
            }
            // [take.on_the_move, F7] The last stretch of the walk in: the view on the box, the press on the tick it meets; at a
            // walk (the client refuses a use while sprinting, `can_use` 0x300710), its keys let go where the body comes to rest
            // still within an upright look down at a battery on the floor ([`upright_nearest_m`]), not the 0.9 m the body
            // coasted over the battery from (0.13 m across in the full-loop test's trace).
            if crossing.is_none() && meets_from_fetch(cx, at, stand) {
                let within = if (stand - at).length() < 0.01 { upright_nearest_m(cx, stand, at) + coast_m(cx) } else { within };
                return Step::Continue(
                    Intent::to(stand, Pace::Walk).within(within).looking(Look::Use(at)).pressing_use_on_meet(at),
                );
            }
            Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(within))
        }
        State::Take {
            tried,
            crossing,
            over_since,
            ..
        } => {
            // On a crossing, the zone's floor is the play's choice
            // (`Intent::zone_ok`): no way out of it is walked meanwhile.
            let crossing_edge = *crossing;
            let crossing = crossing_edge.is_some();
            // Over the battery's floor (an overhang, a box top, the level
            // above, or a crossing's dry rim above a pit): not a take from
            // there, whatever the believed height was when it began
            // (`over_goal`, as the Fetch's gate), down by the route to the
            // stand at its floor's height. On a crossing, keep `zone_ok` and
            // `zone_pace` so the motor descends into the pit instead of
            // stalling on the upper rim.
            if let TargetRef::Battery(battery) = target
                && let Some(at) = cx.battery_lying(battery)
                && let Some(battery_stand) = cx.stand_to_take(at)
                && over_goal(cx, battery_stand)
            {
                if let Some(edge) = crossing_edge
                    && !crossing_leaves_give_up(cx, at, edge)
                {
                    #[cfg(test)]
                    if cx.crossing(at).is_some_and(|c| c.routed) {
                        routed_asks::count(routed_asks::Ask::Aborted);
                    }
                    return Step::Failed(ZONE_HURTS_TOO_MUCH);
                }
                // Over it, within reach across, for [`WRONG_FLOOR_MS`] with
                // the route down not taking it there: the battery is out of
                // its reach for now (a drop it cannot make), set aside by
                // the think step ([`WRONG_FLOOR`]), for another to take.
                if cx.me.feet.distance_xz(battery_stand) <= WRONG_FLOOR_ACROSS_M {
                    let since = *over_since.get_or_insert(cx.now);
                    if cx.now >= since + WRONG_FLOOR_MS {
                        return Step::Failed(WRONG_FLOOR);
                    }
                } else {
                    *over_since = None;
                }
                let mut intent = Intent::to(battery_stand, cx.pace_toward(battery_stand)).within(0.0);
                if crossing {
                    intent = Intent { pace: cx.zone_pace(intent.pace), ..intent.zone_ok() };
                }
                return Step::Continue(intent);
            }
            *over_since = None;
            // Under its floor (fallen, or under an overhang), a stand there
            // failed: up by the route, however near across (a goal within
            // reach across is no goal); the take goes on once up.
            if !crossing
                && !tried.is_empty()
                && let TargetRef::Battery(battery) = target
                && let Some(stand) = cx
                    .battery_lying(battery)
                    .and_then(|at| cx.stand_to_take(at))
                && cx.me.feet.y < stand.y - BELOW_STAND_M
            {
                return Step::Continue(Intent::to(stand, cx.pace_toward(stand)).within(0.0));
            }
            let step = match take(state, target, cx) {
                Step::Continue(intent) if crossing => Step::Continue(Intent { pace: cx.zone_pace(intent.pace), ..intent.zone_ok() }),
                step => step,
            };
            // A use lately: it may carry already without knowing it.
            // [take.press_on_meet] The last press is the drive's latest.
            let last_press = |last_use: u32| last_use.max(cx.bot.use_pressed.map_or(0, |p| p.last));
            match (step, &*state) {
                (Step::Continue(intent), State::Take { last_use, .. })
                    if last_press(*last_use) > 0 && cx.now < last_press(*last_use) + TAKE_HOLD_FIRE_MS =>
                {
                    Step::Continue(intent.hold_fire())
                }
                (step, _) => step,
            }
        }
        State::ZoneTake(take) => match super::zone_take::step(take, target, cx) {
            super::zone_take::Next::Step(step) => step,
            super::zone_take::Next::Bring => {
                *state = State::Bring { via: None };
                step(state, target, cx, rng)
            }
        },
        State::Bring { via } => {
            if cx.me.carried.battery().is_none() {
                return Step::Done(carry_ended(cx, target, "brought home"));
            }
            let Some(home) = home else {
                return Step::Failed("no container of ours");
            };
            // No way to the floor at the container's point, and a stand of it in a line from here: put in from there.
            if no_way_home(cx, home)
                && let Some(stand) = stand_in_line(cx)
            {
                *state = State::put_in(Some(stand));
                return step(state, target, cx, rng);
            }
            // Every search for the way home fails: if an own trap blocks `home`, try a clear alternate `use_stand`
            // around the container first; otherwise wait for a way for a bound, then let go (`Stranded`).
            if no_way_home(cx, home)
                && cx.me.feet.distance_xz(home) > num(n::REACH_M) + 0.5
                && let Some(stand) = clear_home_stand(cx, home)
            {
                return Step::Continue(Intent::to(stand.feet, Pace::Walk).within(0.4).hold_fire());
            }
            if let Some(wait_ms) = cx.tuning.unstick.home_no_way_ms
                && no_way_home(cx, home)
            {
                let (strand, cached_why) = Strand::of_with_why(cx, home, wait_ms);
                #[cfg(test)]
                {
                    use crate::v026g::bots::hazards::damage_zone_fixes::Ev;
                    tally(cx, Ev::HomeStranded, 1);
                    if let Strand::Gate { opens } = strand {
                        tally(cx, Ev::HomeGate, 1);
                        tally(cx, Ev::HomeGateMs, u64::from(opens - cx.now));
                    }
                }
                // [bot traps] The carrier's line: a hold for the schedule's opening, or a wait to the bound.
                let (key, words) = match strand {
                    Strand::Gate { opens } => (
                        ("gate", opens / 1_000),
                        format!("holds for the schedule: a zone shuts its way home, open in {:.1} s", f64::from(opens - cx.now) / 1_000.0),
                    ),
                    _ => {
                        let (walk, own_forecast) = match cached_why {
                            Some(cached) => cached,
                            None => {
                                let walk = cx.tactics.gate_walk(cx.me.feet, home, cx.now, cx.bot.map_side);
                                let max_hold_ms = cx.tuning.unstick.home_gate_max_ms.unwrap_or(0);
                                let own = forecast_from_here(cx, home, max_hold_ms);
                                (walk, own)
                            }
                        };
                        // Why no gate: the first floor of the way the schedule does not open, and the soonest switch known there.
                        let why = match walk {
                            Err(crate::v026g::bots::tactics::NoGate::At { at, why, next_switch: next }) => format!(
                                " ({why} at {}{})",
                                crate::v026g::bots::nav_log::at(at),
                                next.map_or(String::new(), |n| format!(", next switch in {:.1} s", f64::from(n.saturating_sub(cx.now)) / 1_000.0))
                            ),
                            Err(crate::v026g::bots::tactics::NoGate::NoWay) => " (no way over the side's floors at all)".to_owned(),
                            Ok(opens) if opens > cx.now => format!(" (a gate in {:.1} s, past the wait)", f64::from(opens - cx.now) / 1_000.0),
                            Ok(_) => " (no floor of the way shut now)".to_owned(),
                        };
                        // And the carrier's own way from where it stands (its reach, the floors open all match, the schedule).
                        let own = own_forecast.map_or("no floor under it".to_owned(), |f| f.words(cx.now));
                        let why = format!("{why}; the carrier's forecast from here: {own}");
                        (
                            ("bound", cx.now / 10_000),
                            format!("no gate ahead{why}: waits {:.1} s for a way home, then lets go", f64::from(wait_ms) / 1_000.0),
                        )
                    }
                };
                let line = format!("carrier home: carrier at {} {words} at {:.1} s", crate::v026g::bots::nav_log::at(cx.me.feet), f64::from(cx.now) / 1_000.0);
                // [S3] No `nav: ` on this line: the decision digest hashes it.
                cx.lines.push_as(
                    crate::v026g::bots::nav_log::Kind::CarrierHome,
                    Some(crate::v026g::bots::nav_log::key(("carrier hold", key))),
                    line,
                    crate::v026g::bots::NoteKind::Decision,
                );
                *state = State::Stranded(strand);
                return step(state, target, cx, rng);
            }
            // In zones on all match with no way out (a crossing's take):
            // out first by the cheapest crossing, in a line. Not while its
            // motor walks a crossing or a ring's walk out home (`crossing.rs`):
            // one way at a time. On Mamayev Kurgan's acid the two took turns,
            // a poll each (the line to a floor 0.5 m up it never stepped
            // onto, the route 8 m on toward home), and a carrier stood 60 s
            // in it, from 0.66 health to 0.38.
            if cx.bot.crossing.is_none()
                && let Some(out) = cx.way_out()
            {
                return Step::Continue(Intent::to(out.edge, Pace::Walk).within(0.5).straight());
            }
            // Trapped for good: no way home with it. Let go, and fight
            // from here: a carrier cannot fire. A pocket some player got
            // out of leaves it takeable (`Ctx::take_block`).
            if cx.trapped().is_some_and(|t| t.gave_up) {
                *state = State::LetGo {
                    pressed: cx.now,
                    why: LetGoWhy::Trapped,
                };
                return Step::Continue(Intent::stay().pressing(key::DROP).let_go());
            }
            if cx.me.feet.distance_xz(home) <= num(n::REACH_M) + 0.5 {
                *state = State::put_in(None);
            } else {
                let points = via.get_or_insert_with(|| way_home(cx, home, rng));
                // A point reached, one its search found no way to lately
                // (`Ctx::no_way_lately`: else retried every replan), one inside
                // an active hazard, or one a teammate was killed by since: on
                // to the next (the straight way home when none is left).
                let reach = num(n::REACH_M) * 3.0;
                let near = num(n::HOME_DANGER_M) * 0.5;
                while points.first().is_some_and(|&p| {
                    cx.me.feet.distance_xz(p) < reach
                        || cx.no_way_lately(p)
                        || !cx.tactics.fine_goal(p, cx.now, cx.bot.map_side)
                        || cx
                            .team
                            .danger_within(cx.now, 10_000)
                            .any(|d| d.at.distance_xz(p) < near)
                }) {
                    points.remove(0);
                }
                // [threat.breach] §14: the carrier waits out of a held lane on its way while the team's Breach on it gathers or
                // goes, and crosses last, once the crossers hold.
                if super::breach::waits_for_breach(cx, points.first().copied().unwrap_or(home)) {
                    return Step::Continue(Intent::stay().hold_fire());
                }
                if let Some(&at) = points.first() {
                    return Step::Continue(
                        Intent::to(at, Pace::Walk).within(reach * 0.6).hold_fire(),
                    );
                }
            }
            // A carrier cannot shoot, and does not sprint (PROVEN): the held item is the battery.
            // `base_player::can_sprint` 0x2DBF40 asks the held item's (player +128h) vtable +60h, on the
            // battery's hands vtable 0xA13DBC 0x397C20 (`xor al, al`: never); its hands `update_logic`
            // (+2Ch) 0x301240 ticks only its own state machine and selector, never the weapon's fire (0x2E0BA0).
            Step::Continue(
                Intent::to(home, Pace::Walk)
                    .within(num(n::REACH_M))
                    .hold_fire(),
            )
        }
        State::Stranded(strand) => {
            if cx.me.carried.battery().is_none() {
                return Step::Done(carry_ended(cx, target, "stranded: the battery is gone"));
            }
            let Some(home) = home else {
                return Step::Failed("no container of ours");
            };
            // [bot traps] A gate the schedule opens later: held still on its floor (the drive walks it off a zone's floors) until
            // then, no search for the way home meanwhile; at its time the way is searched again.
            if let Strand::Gate { opens } = *strand
                && cx.now < opens
            {
                return Step::Continue(Intent::stay().hold_fire());
            }
            // A way found (no search fails any more), or no bound set any more: back to the way home.
            let Some(wait_ms) = cx.tuning.unstick.home_no_way_ms.filter(|_| no_way_home(cx, home)) else {
                #[cfg(test)]
                if matches!(strand, Strand::Gate { .. }) {
                    tally(cx, crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeGateOpened, 1);
                }
                *state = State::Bring { via: None };
                return step(state, target, cx, rng);
            };
            match strand.next(cx.now, wait_ms) {
                Some(next) => {
                    #[cfg(test)]
                    if matches!(next, Strand::Missed { .. }) && !matches!(strand, Strand::Missed { .. }) {
                        tally(cx, crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeGateMissed, 1);
                    }
                    *strand = next;
                    Step::Continue(Intent::to(home, Pace::Walk).within(num(n::REACH_M)).hold_fire())
                }
                None => {
                    #[cfg(test)]
                    tally(
                        cx,
                        if matches!(strand, Strand::Missed { .. }) {
                            crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeLetGoMissed
                        } else {
                            crate::v026g::bots::hazards::damage_zone_fixes::Ev::HomeLetGo
                        },
                        1,
                    );
                    *state = State::LetGo {
                        pressed: cx.now,
                        why: LetGoWhy::Stranded,
                    };
                    Step::Continue(Intent::stay().pressing(key::DROP).let_go())
                }
            }
        }
        State::LetGo { pressed, why } => {
            if cx.me.carried.battery().is_none() {
                return match *why {
                    LetGoWhy::Trapped => Step::Done("trapped: let go of it"),
                    LetGoWhy::Stranded => Step::Failed(NO_WAY_HOME_FROM_IT),
                };
            }
            // The view's lag (up to 2 s), or a lost press: again, by fire,
            // which drops it in the game as the drop key does.
            let mut intent = Intent::stay().let_go();
            if cx.now >= *pressed + LET_GO_AGAIN_MS {
                *pressed = cx.now;
                intent = intent.pressing(key::FIRE);
            }
            Step::Continue(intent)
        }
        State::PutIn {
            tries: n,
            last_use,
            arrived,
            missed,
            stand,
            still_since,
            passed,
        } => {
            if cx.me.carried.battery().is_none() {
                return Step::Done(carry_ended(cx, target, "put it in"));
            }
            // The last use not seen yet: it may have put it in; one whose
            // ray passed the box began no put.
            let seen = *missed || use_seen(cx, *last_use, PUT_TIME_MS);
            if *n >= tries && seen {
                return Step::Failed("could not put it in");
            }
            let container = cx.own_container().map(|c| c.id);
            let mut intent = Intent::stay().hold_fire();
            let mut aimed = container.is_none();
            let mut aim = None;
            if let Some(container) = container {
                // The game's rule decides: the use ray from the eye meets
                // the box. Out of it, the bot walks to the nearest stand
                // that meets it; at one with no press possible for
                // `STAND_STILL_MS` (its eye is not where the list put it),
                // or no way to it, the next.
                aim = cx.use_press(cx.me.eye(), container);
                if let Some(aim) = aim {
                    // Pressed once the view is on the box, as a take's
                    // (or after a while there anyway): a use pressed while
                    // still turning to it missed it.
                    *still_since = None;
                    let since = *arrived.get_or_insert(cx.now);
                    aimed = aimed_at(cx, aim) || cx.now >= since + SETTLE_MS;
                    intent = intent.looking(Look::Use(aim));
                } else {
                    *arrived = None;
                    if stand.is_none() {
                        let discs: Vec<Vec3> = cx.team.trapping.traps.standing().map(|t| t.at).collect();
                        *stand = cx
                            .use_stands(container)
                            .iter()
                            .filter(|s| {
                                s.fits(UsePose::Standing)
                                    && !passed.contains(&s.feet)
                                    && !crate::v026g::bots::traps::near_own_trap(
                                        &discs,
                                        s.feet,
                                        crate::v026g::bots::traps::FALLBACK_REACH_M,
                                    )
                            })
                            .min_by(|a, b| {
                                cx.path_dist(a.feet)
                                    .total_cmp(&cx.path_dist(b.feet))
                                    .then(a.feet.x.total_cmp(&b.feet.x))
                                    .then(a.feet.z.total_cmp(&b.feet.z))
                            })
                            .copied()
                            .or_else(|| cx.nearest_use_stand(container, UsePose::Standing, passed));
                    }
                    let Some(at) = *stand else {
                        return Step::Failed("no stand to put it in from");
                    };
                    let at_it = cx.me.feet.distance_xz(at.feet) <= STAND_AT_M && (cx.me.feet.y - at.feet.y).abs() <= AT_STAND_UP_M;
                    let since = if at_it { *still_since.get_or_insert(cx.now) } else { cx.now };
                    if cx.no_way_to_spot(at.feet) || cx.now >= since + STAND_STILL_MS {
                        passed.push(at.feet);
                        *stand = None;
                    }
                    if !at_it || stand.is_none() {
                        *still_since = None;
                    }
                    intent = Intent::to(at.feet, Pace::Walk)
                        .within(0.4)
                        .hold_fire()
                        .looking(Look::Use(at.aim));
                }
            }
            if cx.now >= *last_use + every && seen && *n < tries && aimed {
                *n += 1;
                *last_use = cx.now;
                *missed = aim.is_some_and(|aim| use_ray_miss(cx, aim) > PUT_MISS_M);
                intent = intent.pressing(key::USE);
            }
            Step::Continue(intent)
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
