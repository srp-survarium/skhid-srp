//! Play 15: Hold the exits (`player_bots_behaviour.md` §3): hold a forward
//! choke on the routes out of the enemy base, as humans do (their best
//! kill spots lie 30-60 m from the enemy base, never in the middle).
//!
//! - One bot per exit (`Tactics::exits` of the enemy side; the slot is the
//!   exit's index).
//! - The spot: 15-30 m from the exit with a sight line to it (the median
//!   kill is at 19 m), higher ground preferred, outside every spawn area
//!   (the owner's rule) and at least `base_min_m` from the enemy's spawns;
//!   one of the best few, drawn, so it is not always the same.
//! - Held crouched, looking at the exit. Team Deathmatch: a long hold
//!   (60-120 s); the battery modes: a brief one on the way (10-20 s), as
//!   holding there brings little there.
//! - Move on after 1-2 kills (its own kills in the view rising) or the
//!   drawn time; never straight back: the play then cools down, and a new
//!   spot is at least `moved_min_m` from where the bot stands.

use super::{
    Candidate, Ctx, Family, Intent, Look, Num, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations, goals,
};
use crate::v026g::bots::curve::{Consideration, Curve, Input, Score};
use crate::v026g::bots::objective::ByMode;
use crate::v026g::bots::tactics::{SpotQuery, Tactics};

super::num::numbers! { HoldExit {
    /// The spot: this far from the exit, metres.
    SPOT_MIN_M = 15.0,
    SPOT_MAX_M = 30.0,
    /// Higher ground: weight per metre above the exit.
    PREFER_HIGH = 0.5,
    /// Spots on the storeys over the anchor are looked at up to this many metres
    /// over it (0: only the floor the grid finds, at most 2 m over it). GUESS: 8 m,
    /// a storey or two (the players' heights span 9-18 m a map); V-S2a.
    UP_M = 8.0,
    /// At least this far from every enemy spawn point, metres.
    BASE_MIN_M = 30.0,
    /// A new spot is at least this far from where the bot stands, metres.
    MOVED_MIN_M = 10.0,
    /// Drawn among this many of the best spots.
    PICK_OF = 3.0,
    REACH_M = 2.0,
    SNEAK_M = 10.0,
    /// Team Deathmatch: held this long, seconds (the long holds there:
    /// enemy third K/D x1.6).
    HOLD_TDM_MIN_S = 60.0,
    HOLD_TDM_MAX_S = 120.0,
    /// The battery modes: held this long, seconds (holding brings little
    /// there; a brief hold on the way).
    HOLD_BATTERIES_MIN_S = 10.0,
    HOLD_BATTERIES_MAX_S = 20.0,
    /// The score times this by mode.
    WEIGHT_TDM = 1.0,
    WEIGHT_BATTERIES = 0.6,
    /// Timed batteries: holding in the enemy third brought nothing there
    /// (0.00 batteries a life, against 0.60 for those who kept moving).
    WEIGHT_TIMED = 0.3,
    /// Research: Team Deathmatch's until a bench says otherwise (a fight for the map around the units).
    WEIGHT_RESEARCH = 1.0,
    /// Artifact Hunt: Team Deathmatch's until a bench says otherwise.
    WEIGHT_HUNT = 1.0,
    /// Moved on after this many kills (drawn between, whole).
    KILLS_MIN = 1.0,
    KILLS_MAX = 2.0,
    /// Not at its spot after this, it gives up, seconds.
    GIVE_UP_S = 60.0,
    SAMPLES = 64.0,
    /// An exit's spots (in sight of it, out of the spawn areas, far from
    /// the enemy's spawns) are looked for once and kept this long for the
    /// whole team, seconds: the play is offered only where one is fine for
    /// the bot, as the commander polls each second. The sight rays cast once
    /// a minute an exit, and a hazard on a spot is still checked at each
    /// poll (`fine_spots`).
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
            considerations::near(250.0),
            // One bot per exit is the slot; fewer friends there is better.
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
            considerations::health_above(0.3),
            considerations::cooldown(25.0),
            considerations::runtime(150.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::HoldExit,
    family: Family::Hold,
    seeks_fight: true,
    holds_angle: true,
    takes_post: true,
    keeps_alive: false,
    attacks_container: false,
    lone: false,
    tuning,
    numbers: NUMBERS,
};

/// Slot key base for own-side `Camp | High` route vantage anchors (distinct from enemy exit indices).
const CAMP_HIGH_SLOT_BASE: u32 = 10_000;
/// Modest score multiplier for `Camp | High` route anchors so 1-2 defenders take elevated overwatch
/// without starving `Roam` or `Crossfire`.
const CAMP_HIGH_SCORE_FACTOR: f32 = 0.78;
/// Minimum `personality.hold` required to emit new `Camp | High` overwatch candidates once the team
/// already has a defender running `HoldExit`.
const CAMP_HIGH_MIN_HOLD: f32 = 0.9;
/// Maximum teammates already running `HoldExit` before non-running bots stop emitting extra
/// `Camp | High` overwatch candidates.
const CAMP_HIGH_MAX_OTHER_HOLDERS: usize = 2;

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    let Some(enemy) = cx.bot.map_side.and_then(|side| cx.enemy_side(side)) else {
        return;
    };
    // A carrier brings the battery home first.
    if !cx.view.objective().free_for_a_job(cx.me) || !cx.bot_can_offer(PlayKind::HoldExit) {
        return;
    }
    if cx.view.objective().by_mode(WEIGHT).is_none_or(|weight| cx.num(weight) <= 0.0) {
        return;
    }
    let running = match cx.bot.current {
        Some((PlayKind::HoldExit, target, _)) => Some(target),
        _ => None,
    };
    for (index, &exit) in cx.tactics.exits(enemy).iter().enumerate() {
        let target = TargetRef::Exit(index);
        if cx.set_aside(PlayKind::HoldExit, target) || cx.lone_into_cued(PlayKind::HoldExit, target) {
            continue;
        }
        // Offered only where a spot is fine for it now: taking it to find
        // none ended it within the second (the audit's churn), and the
        // set-aside that followed let it be taken again 8 s later.
        if running != Some(target) && !super::goals::fine_any::checked(super::goals::fine_any::Play::HoldExit, has_fine_spot(cx, exit), || !fine_spots(cx, exit).is_empty()) {
            continue;
        }
        out.extend(
            cx.candidate(PlayKind::HoldExit, target, Some(index as u32))
                .and_then(|c| weighed(cx, c)),
        );
    }
    let other_holders = cx
        .team
        .running.posts
        .iter()
        .filter(|&&(place, kind)| place != cx.me.place && kind == PlayKind::HoldExit)
        .count();
    let allow_new_camp_high = other_holders < CAMP_HIGH_MAX_OTHER_HOLDERS
        && (cx.bot.personality.hold >= CAMP_HIGH_MIN_HOLD || other_holders == 0);
    if !allow_new_camp_high && !matches!(running, Some(TargetRef::Point(_))) {
        log::trace!(
            "hold_exit: bot {} skipped Camp/High anchors (hold={:.2}, other_holders={other_holders})",
            cx.me.place,
            cx.bot.personality.hold
        );
        return;
    }
    let anchors = super::goals::camp_high_anchors(cx);
    for (idx, &anchor) in anchors.iter().enumerate() {
        let target = TargetRef::Point(anchor);
        if cx.set_aside(PlayKind::HoldExit, target) || cx.lone_into_cued(PlayKind::HoldExit, target) {
            continue;
        }
        if running != Some(target) && (!allow_new_camp_high || !has_fine_spot(cx, anchor)) {
            continue;
        }
        out.extend(
            cx.candidate(PlayKind::HoldExit, target, Some(CAMP_HIGH_SLOT_BASE + idx as u32))
                .and_then(|c| weighed(cx, c))
                .and_then(weigh_camp_high),
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// No spot was found.
    NoSpot,
    Going {
        spot: Vec3,
    },
    Hold {
        until: u32,
        /// The bot's kills when the hold began, and how many more end it.
        kills_at: u32,
        kills: u32,
    },
}

/// The candidate's score times the mode's weight (`weight_tdm`,
/// `weight_batteries`): the players' research favours the play in one mode.
fn weighed(cx: &Ctx, mut c: Candidate) -> Option<Candidate> {
    let weight = cx.num(cx.view.objective().by_mode(WEIGHT)?);
    c.score = Score::new(c.score.get() * weight);
    (!c.score.is_zero()).then_some(c)
}

/// Scales a `Camp | High` route anchor candidate by [`CAMP_HIGH_SCORE_FACTOR`].
fn weigh_camp_high(mut c: Candidate) -> Option<Candidate> {
    c.score = Score::new(c.score.get() * CAMP_HIGH_SCORE_FACTOR);
    (!c.score.is_zero()).then_some(c)
}

/// The spots to hold `exit` from that stay so for a while, best first: in
/// sight of it, outside every spawn area and `base_min_m` from the enemy's
/// spawns; found once for the side and kept `spots_keep_s`.
fn spots_by(cx: &Ctx, exit: Vec3) -> std::sync::Arc<Vec<Vec3>> {
    let num = |number| cx.num(number);
    let key = Tactics::spot_key(PlayKind::HoldExit as u32, cx.bot.map_side, exit);
    let keep = (num(n::SPOTS_KEEP_S) * 1000.0) as u32;
    cx.tactics.spots_kept(key, cx.now, keep, || {
        let enemy = cx.bot.map_side.and_then(|side| cx.enemy_side(side));
        let spawns: Vec<Vec3> = cx.tactics.spawns.of_side(enemy).map(|s| s.position).collect();
        let query = SpotQuery {
            sight_to: Some(exit),
            prefer_high: num(n::PREFER_HIGH),
            up_m: num(n::UP_M),
            side: cx.bot.map_side,
            samples: num(n::SAMPLES) as usize,
            exposure: Some(cx.tuning.cover.hold_exposure),
            ..SpotQuery::ring(exit, num(n::SPOT_MIN_M), num(n::SPOT_MAX_M))
        };
        let mut rng = Rng::new(key ^ u64::from(cx.now));
        cx.tactics
            .spots(&query, cx.now, query.samples, &mut rng)
            .into_iter()
            .map(|s| s.at)
            .filter(|at| {
                !cx.tactics.in_spawn_area(*at, None)
                    && spawns
                        .iter()
                        .all(|s| s.distance_xz(*at) >= num(n::BASE_MIN_M))
            })
            .collect()
    })
}

/// Of [`spots_by`], those this bot may take now, best first: fine goals it
/// has a way to ([`Ctx::reachable`], no search lately proved none),
/// `moved_min_m` from where it stands.
fn fine_spots(cx: &Ctx, exit: Vec3) -> Vec<Vec3> {
    let moved = cx.num(n::MOVED_MIN_M);
    spots_by(cx, exit).iter().copied().filter(|at| fine(cx, *at, exit, moved)).collect()
}

/// Whether a spot round `exit` is one this bot may take now, `moved` metres or more from its feet ([`fine_spots`]' test).
fn fine(cx: &Ctx, at: Vec3, exit: Vec3, moved: f32) -> bool {
    cx.tactics.fine_goal(at, cx.now, cx.bot.map_side)
        && at.distance_xz(cx.me.feet) >= moved
        && !cx.spot_taken(at, super::goals::APART_M)
        && cx.can_go(at)
        && !cx.exposed_climb(at, exit)
}

/// [fine any] Whether [`fine_spots`] has one: scans non-storey spots first (0 pierce raycasts in
/// `exposed_climb`) before storey spots, stopping at the first that passes.
fn has_fine_spot(cx: &Ctx, exit: Vec3) -> bool {
    let moved = cx.num(n::MOVED_MIN_M);
    let spots = spots_by(cx, exit);
    goals::any_fine_spot(&spots, exit, |at| fine(cx, at, exit, moved))
}

/// A spot to hold `exit` from: one of the best `pick_of` fine ones.
fn pick(cx: &Ctx, exit: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let fine = goals::perch_first(cx, exit, rng, goals::apart_from_posts(cx, PlayKind::HoldExit, exit, fine_spots(cx, exit)));
    let n = fine.len().min(cx.num(n::PICK_OF).max(1.0) as usize);
    (n > 0).then(|| fine[rng.below(n)])
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    match cx.point_of(target).and_then(|exit| pick(cx, exit, rng)) {
        Some(spot) => State::Going { spot },
        None => State::NoSpot,
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let Some(exit) = cx.point_of(target) else {
        return Step::Failed("no such exit");
    };
    match state {
        State::NoSpot => Step::Failed("no spot by the exit"),
        State::Going { spot } => {
            // Its spot proved no way to: another of the fine ones (none:
            // kept, and the think leaves the play, `goal_shut`).
            goals::repick_if_shut(cx, spot, || pick(cx, exit, rng));
            let spot = *spot;
            if let Some((_, _, started)) = cx.bot.current
                && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
            {
                return Step::Failed("could not reach its spot");
            }
            let d = cx.me.feet.distance_xz(spot);
            if d <= num(n::REACH_M) {
                let Some((lo, hi)) = cx.view.objective().by_mode(HOLD_S) else {
                    return Step::Failed("a hold of two teams alone");
                };
                let (lo, hi) = (num(lo), num(hi));
                let kills = rng
                    .range(num(n::KILLS_MIN), num(n::KILLS_MAX) + 1.0)
                    .floor()
                    .clamp(num(n::KILLS_MIN), num(n::KILLS_MAX))
                    .max(1.0) as u32;
                *state = State::Hold {
                    until: cx.now + (rng.range(lo, hi) * 1000.0) as u32,
                    kills_at: cx.me.kills,
                    kills,
                };
                return Step::Continue(Intent::stay().crouched().looking(Look::At(exit)));
            }
            let pace = if d < num(n::SNEAK_M) {
                Pace::Sneak
            } else {
                cx.pace_toward(spot)
            };
            Step::Continue(Intent::to(spot, pace).within(num(n::REACH_M) * 0.7))
        }
        State::Hold {
            until,
            kills_at,
            kills,
        } => {
            if cx.me.kills >= *kills_at + *kills {
                return Step::Done("moved on after its kills");
            }
            if cx.now >= *until {
                return Step::Done("held long enough");
            }
            Step::Continue(Intent::stay().crouched().looking(Look::At(exit)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::objective::{Mode, TeamMode};

    fn holds(s: &Scenario) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(0), &mut out);
        out
    }

    #[test]
    fn one_slot_per_exit_and_none_on_cooldown_or_carrying() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let out = holds(&s);
        assert_eq!(out.len(), s.tactics.exits(1).len());
        for (i, c) in out.iter().enumerate() {
            assert_eq!(c.target, TargetRef::Exit(i));
            assert_eq!(c.rank, Rank::Fight);
            assert_eq!(c.slot.map(|k| k.key), Some(i as u32));
        }
        s.last_ran.push((PlayKind::HoldExit, s.view.clock - 10_000));
        assert!(holds(&s).is_empty(), "cooling down");
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0)).carried = Carried::Battery(0);
        assert!(holds(&s).is_empty(), "carrying");
    }

    /// An exit with no spot fine for the bot is not offered (taken, it
    /// ended within the second); the one it already holds stays offered.
    #[test]
    fn an_exit_with_no_spot_is_not_offered_unless_held() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        // Every spot too near the enemy's spawns.
        s.tuning
            .plays
            .entry(PlayKind::HoldExit)
            .or_insert_with(|| crate::v026g::bots::plays::default_tuning(PlayKind::HoldExit))
            .numbers
            .insert(n::BASE_MIN_M.name().into(), 10_000.0);
        assert!(holds(&s).is_empty());
        s.current = Some((PlayKind::HoldExit, TargetRef::Exit(0), s.view.clock));
        let out = holds(&s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].target, TargetRef::Exit(0));
    }

    /// Steps the play by hand from its start; returns the steps and the
    /// state, the bot moved to each goal at once.
    fn walk(s: &mut Scenario, steps: usize, ms: u32) -> (Vec<Step>, State) {
        let mut rng = Rng::new(7);
        s.current = Some((PlayKind::HoldExit, TargetRef::Exit(0), s.view.clock));
        let mut state = start(TargetRef::Exit(0), &s.cx(0), &mut rng);
        let mut out = Vec::new();
        for _ in 0..steps {
            let st = step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng);
            if let Step::Continue(Intent {
                go: Go::To { at, .. },
                ..
            }) = &st
            {
                s.view.places[0].feet = *at;
            }
            let end = !matches!(st, Step::Continue(_));
            out.push(st);
            s.view.clock += ms;
            if end {
                break;
            }
        }
        (out, state)
    }

    #[test]
    fn it_holds_crouched_by_the_exit_out_of_spawn_and_moves_on_after_a_kill() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let exit = s.tactics.exits(1)[0];
        let (steps, state) = walk(&mut s, 10, 500);
        assert!(matches!(state, State::Hold { .. }), "{steps:?}");
        let at = s.view.places[0].feet;
        let d = at.distance_xz(exit);
        assert!((13.0..=32.0).contains(&d), "{at:?} {d}");
        assert!(!s.tactics.in_spawn_area(at, None));
        for spawn in s.tactics.world.map.spawns.iter().filter(|p| p.team == 1) {
            assert!(spawn.position.distance_xz(at) >= 30.0, "{at:?}");
        }
        let held = steps.last().unwrap();
        assert!(
            matches!(held, Step::Continue(i) if i.crouch && i.go == Go::Stay && i.look == Look::At(exit)),
            "{held:?}"
        );
        // A long hold in Team Deathmatch: still there 30 s on...
        let mut rng = Rng::new(1);
        let mut state = state;
        s.view.clock += 30_000;
        assert!(matches!(
            step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng),
            Step::Continue(_)
        ));
        // ...until two kills at most.
        s.view.places[0].kills += 2;
        assert_eq!(
            step(&mut state, TargetRef::Exit(0), &s.cx(0), &mut rng),
            Step::Done("moved on after its kills")
        );
    }

    #[test]
    fn team_deathmatch_scores_a_hold_higher_than_the_battery_modes() {
        let score = |mode| {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
            holds(&s)[0].score.get()
        };
        let (tdm, batteries) = (score(Mode::Teams(TeamMode::TeamDeathmatch)), score(Mode::Teams(TeamMode::Batteries)));
        assert!(batteries < tdm * 0.75, "{tdm} {batteries}");
        assert!(score(Mode::Teams(TeamMode::TimedBatteries)) < tdm);
    }

    #[test]
    fn a_battery_mode_hold_is_brief() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let (steps, state) = walk(&mut s, 10, 500);
        let State::Hold { until, .. } = state else {
            panic!("{steps:?}")
        };
        let left = until - s.view.clock;
        assert!((9_000..=20_000).contains(&left), "{left}");
        // Never straight back: a new spot is away from where it stands.
        let mut rng = Rng::new(9);
        let exit = s.tactics.exits(1)[0];
        let here = s.view.places[0].feet;
        for _ in 0..5 {
            if let Some(spot) = pick(&s.cx(0), exit, &mut rng) {
                assert!(spot.distance_xz(here) >= 10.0);
            }
        }
    }

    /// A spot its bot proved no way to is left for another fine one.
    #[test]
    fn a_spot_proved_no_way_to_is_left_for_another() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let mut rng = Rng::new(3);
        let exit = TargetRef::Exit(0);
        let mut state = start(exit, &s.cx(0), &mut rng);
        let State::Going { spot: first } = state else {
            panic!("{state:?}")
        };
        s.no_way_to = vec![(first, s.view.clock + 5_000)];
        step(&mut state, exit, &s.cx(0), &mut rng);
        let State::Going { spot } = state else {
            panic!("{state:?}")
        };
        assert!(!s.cx(0).no_way_lately(spot), "{first:?} {spot:?}");
    }

    #[test]
    fn hold_exit_offers_own_side_camp_high_route_anchors_apart_from_exits() {
        use crate::v026g::bots::routes::{HumanRoute, RouteRole};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let base_count = holds(&s).len();
        // Pick a vantage point >= 15 m from every enemy exit and outside spawn areas.
        let vantage = Vec3::new(30.0, 0.0, 10.0);
        assert!(s.tactics.exits(1).iter().all(|e| e.distance_xz(vantage) >= 15.0));
        assert!(!s.tactics.in_spawn_area(vantage, None));
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 12,
            reward: 2.0,
            fight: 2.0,
            points: vec![Vec3::new(15.0, 0.0, 10.0), vantage],
            roles: vec![RouteRole::Camp, RouteRole::High],
            ..Default::default()
        }]);
        let out = holds(&s);
        assert_eq!(out.len(), base_count + 1, "{out:#?}");
        assert!(
            out.iter().any(|c| matches!(c.target, TargetRef::Point(p) if p.distance_xz(vantage) < 0.5)),
            "expected Camp/High route vantage anchor in HoldExit candidates: {out:#?}"
        );
    }

    #[test]
    fn hold_exit_camp_high_anchors_respect_multiplier_personality_and_defender_cap() {
        use crate::v026g::bots::routes::{HumanRoute, RouteRole};
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 35.0));
        let vantage = Vec3::new(30.0, 0.0, 10.0);
        s.tactics.set_routes(vec![HumanRoute {
            team: 0,
            lives: 12,
            reward: 2.0,
            fight: 2.0,
            points: vec![Vec3::new(15.0, 0.0, 10.0), vantage],
            roles: vec![RouteRole::High],
            ..Default::default()
        }]);
        let has_point = |s: &Scenario| {
            holds(s)
                .into_iter()
                .find(|c| matches!(c.target, TargetRef::Point(p) if p.distance_xz(vantage) < 0.5))
        };
        // Score multiplier: TargetRef::Point candidate is scaled by CAMP_HIGH_SCORE_FACTOR (0.78).
        let emitted = has_point(&s).expect("emitted with 0 other holders");
        let base_raw = s
            .cx(0)
            .candidate(PlayKind::HoldExit, emitted.target, Some(CAMP_HIGH_SLOT_BASE))
            .and_then(|c| weighed(&s.cx(0), c))
            .expect("raw candidate");
        assert!(
            (emitted.score.get() - base_raw.score.get() * CAMP_HIGH_SCORE_FACTOR).abs() < 1e-4,
            "got {}, expected {}",
            emitted.score.get(),
            base_raw.score.get() * CAMP_HIGH_SCORE_FACTOR
        );
        // With 1 teammate already running HoldExit: flanker (hold=0.8 < 0.9) skips Camp/High,
        // while support (hold=0.9) and camper (hold=1.8) still emit it.
        s.team.running.posts = vec![(2, PlayKind::HoldExit)];
        s.personality = 0; // flanker: hold 0.8
        assert!(has_point(&s).is_none(), "flanker skips Camp/High when a defender already holds");
        s.personality = 1; // support: hold 0.9
        assert!(has_point(&s).is_some(), "support (hold>=0.9) emits Camp/High");
        s.personality = 3; // camper: hold 1.8
        assert!(has_point(&s).is_some(), "camper (hold>=0.9) emits Camp/High");
        // With 2 teammates already running HoldExit: even camper skips new Camp/High...
        s.team.running.posts = vec![(2, PlayKind::HoldExit), (4, PlayKind::HoldExit)];
        assert!(has_point(&s).is_none(), "2+ defenders already holding: skip new Camp/High");
        // ...unless this bot is already running HoldExit on that Point anchor.
        s.current = Some((PlayKind::HoldExit, emitted.target, s.view.clock));
        assert!(has_point(&s).is_some(), "running Camp/High hold stays offered");
    }
}
