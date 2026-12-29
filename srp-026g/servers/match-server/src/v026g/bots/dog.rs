//! CoP blind-dog hybrid AI (`cop_dog::ai::DogBrain` + `mapdata` corner/doorway steering).
//!
//! When a bot has `dog.brain = Some(...)`, `think::tick_drive` delegates movement and attacks here instead of the
//! human gunplay reflex/motor loop. Non-dog bots keep `brain = None` and pay only a single branch check.

use cop_dog::ai::{DogBrain, DogObservation, Side};
use mapdata::Vec3;

use super::features::{Feature, Life};
use super::path;
use super::rays;
use super::{Bot, Bots, Decision, MatchView, Place, PlaceView, Route, Tactics, Tuning};

/// Replan the `mapdata` route at most this often while sight to the target is blocked, ms.
const REPLAN_MS: u32 = 500;
/// Replan early when the target moves farther than this from the cached route's goal, m.
const GOAL_SHIFT_M: f32 = 1.5;
/// Waypoint look-ahead along a pulled route, m.
const LOOK_AHEAD_M: f32 = 1.10;
/// Lateral half-width for the 3-ray doorway/obstacle clearance check before allowing direct chase, m.
const CLEAR_HALF_WIDTH_M: f32 = 0.35;
/// Cosine threshold (~25 deg half-cone) for treating a target as aiming at this dog.
const AIM_CONE_COS: f32 = 0.90;
/// Maximum range at which a dog can track/aggro a hostile, m.
const AGGRO_RANGE_M: f32 = 60.0;
/// Range at which a dog spots a hostile with clear line of sight in daylight, m.
const SIGHT_RANGE_M: f32 = 35.0;
/// Forward sight cone for a dog, degrees (160 deg total = +-80 deg).
const SIGHT_CONE_DEG: f32 = 160.0;
/// Close proximity (smell/bump) range in the open, m.
const SMELL_RANGE_M: f32 = 2.5;
/// Hearing range for moving hostiles in the open / behind a solid wall, m.
const HEAR_MOVE_RANGE_M: f32 = 12.0;
const HEAR_MOVE_WALLED_M: f32 = 6.0;
/// Hearing range for loud gunshots in the open / behind a solid wall, m.
const HEAR_SHOT_RANGE_M: f32 = 45.0;
const HEAR_SHOT_WALLED_M: f32 = 30.0;
/// How long a dog remembers an aggroed target after losing LOS, ms.
const AGGRO_MEMORY_MS: u32 = 8_000;
/// How recently a loud shot draws the dog, ms.
const SHOT_MEMORY_MS: u32 = 3_000;
/// Speed threshold for audible movement, m/s.
const MOVE_SPEED_MPS: f32 = 1.5;
/// Distance below which a dog switches from nav-grid steering to direct chase when LOS is clear, m.
const DIRECT_CHASE_M: f32 = 4.0;
/// Minimum displacement to count as progress while chasing outside bite range, m.
const PROGRESS_MIN_M: f32 = 0.30;
/// Stall window before firing a short back-off/strafe escape maneuver, ms.
const STUCK_MS: u32 = 700;
/// Duration of the back-off/strafe escape maneuver, ms.
const ESCAPE_MS: u32 = 650;
/// Yaw turn step during forward turn-away escape maneuver (radians per tick).
const ESCAPE_YAW_STEP: f32 = 0.24;
/// Maximum vertical separation (m) for a grounded dog bite to trigger.
const BITE_MAX_DY_M: f32 = 1.5;

/// Per-bot blind-dog AI state (`BotFeatures::dog`).
#[derive(Default)]
pub(super) struct State {
    pub(super) brain: Option<DogBrain>,
    replan_at_ms: u32,
    route_goal: Option<Vec3>,
    route: Option<(Route, Vec3)>,
    progress_pos: Option<Vec3>,
    progress_ms: u32,
    escape_until_ms: u32,
    escape_left: bool,
    /// Optional leash/hold gate: while true (e.g. behind a shut door before release), the dog waits in place.
    pub(super) held: bool,
    aggro_target: Option<Place>,
    aggro_until_ms: u32,
}

impl State {
    pub(super) fn enable(&mut self, place: Place) {
        let side = if place.is_multiple_of(2) { Side::Left } else { Side::Right };
        self.brain = Some(DogBrain::new(side));
        self.replan_at_ms = 0;
        self.route_goal = None;
        self.route = None;
        self.progress_pos = None;
        self.progress_ms = 0;
        self.escape_until_ms = 0;
        self.escape_left = false;
        self.aggro_target = None;
        self.aggro_until_ms = 0;
    }

    pub(super) fn has_aggro(&self) -> bool {
        self.aggro_target.is_some()
    }

    pub(super) fn disable(&mut self) {
        self.brain = None;
        self.route_goal = None;
        self.route = None;
        self.progress_pos = None;
        self.progress_ms = 0;
        self.escape_until_ms = 0;
        self.escape_left = false;
        self.held = false;
        self.aggro_target = None;
        self.aggro_until_ms = 0;
    }
}

impl Feature for State {
    fn new_life(&mut self, _life: &Life) {
        if let Some(brain) = self.brain.as_mut() {
            let side = match brain.state() {
                cop_dog::ai::DogAiState::Flank { side, .. } => side,
                _ => Side::Left,
            };
            *brain = DogBrain::new(side);
        }
        self.replan_at_ms = 0;
        self.route_goal = None;
        self.route = None;
        self.progress_pos = None;
        self.progress_ms = 0;
        self.escape_until_ms = 0;
        self.escape_left = false;
        self.aggro_target = None;
        self.aggro_until_ms = 0;
    }
}

fn is_before(now: u32, until: u32) -> bool {
    (until.wrapping_sub(now) as i32) > 0
}

fn escape_decision(escape_left: bool) -> Decision {
    let yaw_step = if escape_left { ESCAPE_YAW_STEP } else { -ESCAPE_YAW_STEP };
    Decision {
        keys: cop_dog::ai::ACT_FORWARD,
        turn: (yaw_step, 0.0),
    }
}

impl Bots {
    /// Marks or clears `place` as a CoP blind-dog bot driven by `cop_dog::ai::DogBrain`.
    pub(crate) fn set_dog(&mut self, place: Place, is_dog: bool) {
        if let Some(bot) = self.bots.get_mut(place).and_then(Option::as_mut) {
            if is_dog {
                bot.features.dog.enable(place);
            } else {
                bot.features.dog.disable();
            }
        }
    }

    /// Holds or releases a dog bot (e.g. locked behind a shut room door until opened).
    pub(crate) fn hold_dog(&mut self, place: Place, held: bool) {
        if let Some(bot) = self.bots.get_mut(place).and_then(Option::as_mut) {
            bot.features.dog.held = held;
        }
    }
}

/// Nearest sensed living hostile to `me` (for `side mutants`, this includes both players and bandits).
/// Respects `treated.unnoticed`, forward sight cone, night/smoke/leaves attenuation, and walled smell/hearing ranges.
fn pick_target<'a>(
    dog: &mut State,
    me: &PlaceView,
    view: &'a MatchView,
    sight: &mapdata::RayTree,
    leaves: &super::leaves::Leaves,
    tuning: &Tuning,
    time: u32,
) -> Option<&'a PlaceView> {
    let remembered = dog.aggro_target.filter(|_| is_before(time, dog.aggro_until_ms));
    let veil = view.smoke.veil(view.clock, &tuning.smoke);
    let mut best: Option<(&PlaceView, f32, bool)> = None;
    for other in &view.places {
        if !other.present || !other.alive || other.place == me.place || !view.is_foe(me.side, other) {
            continue;
        }
        let is_mem = remembered == Some(other.place);
        if view.relations.treated(other.place).unnoticed && !is_mem {
            continue;
        }
        let dist = (other.feet - me.feet).length();
        if dist > AGGRO_RANGE_M {
            continue;
        }
        let clear = rays::visible(sight, me.eye(), other.eye());
        let loud_shot = dist <= if clear { HEAR_SHOT_RANGE_M } else { HEAR_SHOT_WALLED_M }
            && view.sounds.iter().any(|sound| {
                sound.from == other.place
                    && sound.kind == super::view::SoundKind::Shot
                    && !sound.is_quiet_shot()
                    && time.wrapping_sub(sound.time) <= SHOT_MEMORY_MS
            });
        let move_heard = other.speed() > MOVE_SPEED_MPS
            && dist <= if clear { HEAR_MOVE_RANGE_M } else { HEAR_MOVE_WALLED_M };
        let sight_cap = match other.by_night.lit {
            Some(lit) => {
                let way = if other.crouched() {
                    if other.speed() > 0.2 { night_sight::Way::CrouchedWalk } else { night_sight::Way::CrouchedStill }
                } else if other.speed() > 0.2 {
                    night_sight::Way::Walk
                } else {
                    night_sight::Way::Still
                };
                lit.seen_within_m(night_sight::Eyes::Bare, way, [me.feet.x, me.feet.z], [other.feet.x, other.feet.z])
                    .map_or(SIGHT_RANGE_M, |m| m.min(SIGHT_RANGE_M))
            }
            None => SIGHT_RANGE_M,
        };
        let seen = dist <= sight_cap
            && clear
            && super::sense::in_view(me.feet, me.yaw, other.feet, SIGHT_CONE_DEG)
            && !veil.hides(me.eye(), other.eye())
            && leaves.hidden(me.eye(), other.feet, other.crouched()) < 0.7;
        let smelled = dist <= SMELL_RANGE_M && clear;
        let fresh_sense = smelled || move_heard || loud_shot || seen;
        if !fresh_sense && !is_mem {
            continue;
        }
        if best.is_none_or(|(_, best_d, _)| dist < best_d) {
            best = Some((other, dist, fresh_sense));
        }
    }
    if let Some((target, _, fresh)) = best {
        if fresh {
            dog.aggro_target = Some(target.place);
            dog.aggro_until_ms = time.wrapping_add(AGGRO_MEMORY_MS);
        }
        Some(target)
    } else {
        if remembered.is_some() {
            dog.aggro_target = None;
            dog.aggro_until_ms = 0;
        }
        None
    }
}

fn target_aiming_at(target: &PlaceView, dog_feet: Vec3) -> bool {
    let to_dog = [dog_feet.x - target.feet.x, dog_feet.z - target.feet.z];
    let len = (to_dog[0] * to_dog[0] + to_dog[1] * to_dog[1]).sqrt();
    if len <= 0.1 {
        return false;
    }
    let forward = super::kin::forward(target.yaw);
    (forward[0] * to_dog[0] + forward[1] * to_dog[1]) / len >= AIM_CONE_COS
}

fn direct_clear(sight: &mapdata::RayTree, from_feet: Vec3, to_feet: Vec3) -> bool {
    let dx = to_feet.x - from_feet.x;
    let dz = to_feet.z - from_feet.z;
    let len = (dx * dx + dz * dz).sqrt();
    if len <= 0.1 {
        return true;
    }
    let px = -dz / len * CLEAR_HALF_WIDTH_M;
    let pz = dx / len * CLEAR_HALF_WIDTH_M;
    let y = from_feet.y + 0.6;
    let ty = to_feet.y + 0.6;
    for off in [0.0f32, -1.0, 1.0] {
        let a = Vec3::new(from_feet.x + px * off, y, from_feet.z + pz * off);
        let b = Vec3::new(to_feet.x + px * off, ty, to_feet.z + pz * off);
        if !rays::visible(sight, a, b) {
            return false;
        }
    }
    true
}

fn steer_waypoint(
    bot: &mut Bot,
    me: &PlaceView,
    goal: Vec3,
    tactics: &Tactics,
    time: u32,
) -> Option<[f32; 2]> {
    let goal_moved = bot
        .features
        .dog
        .route_goal
        .is_none_or(|prev| (prev - goal).length() > GOAL_SHIFT_M);
    let need_replan = bot.features.dog.route.is_none() || goal_moved || time.wrapping_sub(bot.features.dog.replan_at_ms) >= REPLAN_MS;
    if need_replan {
        bot.features.dog.replan_at_ms = time;
        bot.features.dog.route_goal = Some(goal);
        if let (Some(from), Some(to)) = (tactics.world.grid.locate(me.feet, 2.0), tactics.world.grid.locate(goal, 2.0)) {
            let shut = tactics.doors.shut_to(bot.place);
            let planned = match shut.filter(|s| !s.shut_walks_none()) {
                Some(shut) => {
                    let mut iters = usize::MAX;
                    path::plan_start(
                        tactics.ground(),
                        from,
                        to,
                        |_| true,
                        |_| true,
                        path::Limits { shut: Some(shut), ..path::Limits::FULL },
                        &mut iters,
                    )
                    .ok()
                    .flatten()
                }
                None => path::plan_where(&tactics.world.grid, from, to, |_| true),
            };
            if let Some(route) = planned {
                bot.features.dog.route = Some((route, goal));
            } else {
                bot.features.dog.route = None;
            }
        }
    }
    let (route, _) = bot.features.dog.route.as_mut()?;
    let points = route.points();
    if points.is_empty() {
        return None;
    }
    let closest = points
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let da = (a.at.x - me.feet.x).hypot(a.at.z - me.feet.z);
            let db = (b.at.x - me.feet.x).hypot(b.at.z - me.feet.z);
            da.total_cmp(&db)
        })
        .map_or(0, |(idx, _)| idx);
    let start = closest.max(route.segment());
    let next = points
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, point)| {
            let dx = point.at.x - me.feet.x;
            let dz = point.at.z - me.feet.z;
            dx * dx + dz * dz >= LOOK_AHEAD_M * LOOK_AHEAD_M
        })
        .map(|(idx, point)| (idx, point.at))
        .or_else(|| points.last().map(|p| (points.len() - 1, p.at)))?;
    let _ = next.0;
    Some([next.1.x - me.feet.x, next.1.z - me.feet.z])
}

/// Computes this tick's `Decision` if `bot` is a blind dog; returns `None` for normal human/bandit bots.
pub(super) fn drive(
    bot: &mut Bot,
    me: &PlaceView,
    view: &MatchView,
    tactics: &Tactics,
    tuning: &Tuning,
    time: u32,
) -> Option<Decision> {
    bot.features.dog.brain?;
    if bot.features.dog.held {
        return Some(Decision { keys: 0, turn: (0.0, 0.0) });
    }
    let target = pick_target(&mut bot.features.dog, me, view, &tactics.world.sight, &tactics.leaves, tuning, time);
    let Some(target) = target else {
        if let Some(brain) = bot.features.dog.brain.as_mut() {
            let cmd = brain.step(DogObservation {
                now_ms: time,
                yaw: me.yaw,
                hp_frac: me.health,
                target_rel_xz: None,
                target_aiming_at_me: false,
            });
            return Some(Decision { keys: cmd.actions_mask, turn: (cmd.yaw_delta, cmd.pitch_delta) });
        }
        return Some(Decision { keys: 0, turn: (0.0, 0.0) });
    };
    if is_before(time, bot.features.dog.escape_until_ms) {
        bot.features.dog.route = None;
        bot.features.dog.replan_at_ms = 0;
        return Some(escape_decision(bot.features.dog.escape_left));
    }
    let dx = target.feet.x - me.feet.x;
    let dz = target.feet.z - me.feet.z;
    let dist = (dx * dx + dz * dz).sqrt();
    match bot.features.dog.progress_pos {
        Some(prev) if (me.feet - prev).length() < PROGRESS_MIN_M => {
            if dist > 1.2 && time.wrapping_sub(bot.features.dog.progress_ms) >= STUCK_MS {
                bot.features.dog.escape_left = !bot.features.dog.escape_left;
                bot.features.dog.escape_until_ms = time.wrapping_add(ESCAPE_MS);
                bot.features.dog.progress_pos = None;
                bot.features.dog.route = None;
                bot.features.dog.replan_at_ms = 0;
                return Some(escape_decision(bot.features.dog.escape_left));
            }
        }
        _ => {
            bot.features.dog.progress_pos = Some(me.feet);
            bot.features.dog.progress_ms = time;
        }
    }
    let dy = (target.feet.y - me.feet.y).abs();
    let has_los = dy <= BITE_MAX_DY_M * 4.0 && rays::visible(&tactics.world.sight, me.eye(), target.eye());
    let aiming = target_aiming_at(target, me.feet);
    let clear = has_los && dist <= DIRECT_CHASE_M && direct_clear(&tactics.world.sight, me.feet, target.feet);
    let steer = if clear {
        None
    } else {
        steer_waypoint(bot, me, target.feet, tactics, time)
    };
    // Aim pitch toward target's chest so bites connect on crouched targets and slopes.
    let target_chest_y = target.feet.y + if target.crouched() { 0.65 } else { 1.15 };
    let desired_pitch = (target_chest_y - me.eye().y).atan2(dist.max(0.2)).clamp(-0.9, 0.9);
    let pitch_delta = (desired_pitch - me.pitch).clamp(-0.25, 0.25);
    let brain = bot.features.dog.brain.as_mut()?;
    let cmd = brain.step_with_nav(
        DogObservation {
            now_ms: time,
            yaw: me.yaw,
            hp_frac: me.health,
            target_rel_xz: Some([dx, dz]),
            target_aiming_at_me: aiming && steer.is_none(),
        },
        steer,
        Some(if dy > BITE_MAX_DY_M { dist.max(BITE_MAX_DY_M + 1.0) } else { dist }),
        has_los,
    );
    Some(Decision { keys: cmd.actions_mask, turn: (cmd.yaw_delta, pitch_delta) })
}

#[cfg(test)]
mod tests {
    use super::super::objective::Mode;
    use super::super::plays::tests::Scenario;
    use super::super::side::{Relations, Side as BotSide};
    use super::*;
    use cop_dog::ai::{ACT_FORWARD, ACT_MELEE, ACT_SPRINT};

    #[test]
    fn dog_targets_both_players_and_bandits_and_ignores_neutral_captives() {
        let mut s = Scenario::field(Mode::Mission);
        let mutants = BotSide::party(2);
        let friends = BotSide::party(0);
        let bandits = BotSide::party(1);
        let captives = BotSide::party(3);
        s.view.relations = Relations::with_peace_between([[mutants, captives]]);
        let dog_p = s.bot(0, 0, Vec3::ZERO);
        dog_p.side = mutants;
        dog_p.yaw = std::f32::consts::PI; // face -Z toward player, bandit, captive
        s.human(1, 0, Vec3::new(0.0, 0.0, -10.0)).side = friends;
        s.bot(2, 0, Vec3::new(0.0, 0.0, -4.0)).side = bandits;
        s.bot(3, 0, Vec3::new(0.0, 0.0, -1.0)).side = captives;
        let me = s.view.place(0).unwrap();
        let mut dog = State::default();
        dog.enable(0);
        let target = pick_target(&mut dog, me, &s.view, &s.tactics.world.sight, &s.tactics.leaves, &s.tuning, 1_000).expect("bandit is nearest hostile");
        assert_eq!(target.place, 2, "must attack bandits and ignore neutral captives");
    }

    #[test]
    fn dog_ignores_far_wall_occluded_enemy_but_remembers_sensed_target() {
        let mut s = Scenario::field(Mode::Mission);
        let mutants = BotSide::party(2);
        let friends = BotSide::party(0);
        s.bot(0, 0, Vec3::ZERO).side = mutants;
        s.human(1, 0, Vec3::new(0.0, 0.0, 20.0)).side = friends;
        let wall = mapdata::RayTree::from_corners([
            [Vec3::new(-5.0, -1.0, 10.0), Vec3::new(5.0, -1.0, 10.0), Vec3::new(5.0, 4.0, 10.0)],
            [Vec3::new(-5.0, -1.0, 10.0), Vec3::new(5.0, 4.0, 10.0), Vec3::new(-5.0, 4.0, 10.0)],
        ]);
        let me = s.view.place(0).unwrap().clone();
        let mut dog = State::default();
        dog.enable(0);
        assert!(pick_target(&mut dog, &me, &s.view, &wall, &s.tactics.leaves, &s.tuning, 1_000).is_none(), "wall-occluded far enemy must be ignored");
        // Sensed in open, then still remembered behind the wall within AGGRO_MEMORY_MS.
        assert_eq!(pick_target(&mut dog, &me, &s.view, &s.tactics.world.sight, &s.tactics.leaves, &s.tuning, 1_000).map(|p| p.place), Some(1));
        assert_eq!(pick_target(&mut dog, &me, &s.view, &wall, &s.tactics.leaves, &s.tuning, 5_000).map(|p| p.place), Some(1));
        assert!(pick_target(&mut dog, &me, &s.view, &wall, &s.tactics.leaves, &s.tuning, 10_000).is_none(), "memory expires after 8 s");
        // Recent loud gunshot draws aggro through the wall.
        s.view.sounds.push(super::super::view::Sound {
            from: 1,
            kind: super::super::view::SoundKind::Shot,
            at: Vec3::new(0.0, 0.0, 20.0),
            time: 10_500,
            reach_m: Some(240.0),
        });
        assert_eq!(pick_target(&mut dog, &me, &s.view, &wall, &s.tactics.leaves, &s.tuning, 11_000).map(|p| p.place), Some(1));
    }

    #[test]
    fn dog_respects_unnoticed_cone_and_walled_smell() {
        let mut s = Scenario::field(Mode::Mission);
        let mutants = BotSide::party(2);
        let friends = BotSide::party(0);
        let dog_p = s.bot(0, 0, Vec3::ZERO);
        dog_p.side = mutants;
        dog_p.yaw = 0.0;
        s.human(1, 0, Vec3::new(0.0, 0.0, -8.0)).side = friends; // directly behind (outside 160 deg cone)
        let me = s.view.place(0).unwrap().clone();
        let mut dog = State::default();
        dog.enable(0);
        assert!(pick_target(&mut dog, &me, &s.view, &s.tactics.world.sight, &s.tactics.leaves, &s.tuning, 1_000).is_none(), "outside 160 deg forward cone");

        // Move target in front, mark unnoticed (like Hawk in stealth).
        s.view.places[1].feet = Vec3::new(0.0, 0.0, 8.0);
        s.view.relations.treat(1, super::super::side::Treated { unnoticed: true, chosen_last: false });
        assert!(pick_target(&mut dog, &me, &s.view, &s.tactics.world.sight, &s.tactics.leaves, &s.tuning, 1_000).is_none(), "unnoticed target ignored while unaggroed");

        // Close smell through a wall is blocked; clear open air smells within 2.5 m.
        s.view.relations.treat(1, super::super::side::Treated::default());
        s.view.places[1].feet = Vec3::new(0.0, 0.0, 2.0);
        let wall = mapdata::RayTree::from_corners([
            [Vec3::new(-4.0, -1.0, 1.0), Vec3::new(4.0, -1.0, 1.0), Vec3::new(4.0, 4.0, 1.0)],
            [Vec3::new(-4.0, -1.0, 1.0), Vec3::new(4.0, 4.0, 1.0), Vec3::new(-4.0, 4.0, 1.0)],
        ]);
        assert!(pick_target(&mut dog, &me, &s.view, &wall, &s.tactics.leaves, &s.tuning, 1_000).is_none(), "walled smell blocked");
        assert_eq!(pick_target(&mut dog, &me, &s.view, &s.tactics.world.sight, &s.tactics.leaves, &s.tuning, 1_000).map(|p| p.place), Some(1));
    }

    #[test]
    fn dog_state_enables_holds_and_steps_into_bite() {
        let mut state = State::default();
        assert!(state.brain.is_none());
        state.enable(0);
        assert!(state.brain.is_some());
        state.held = true;
        assert!(state.held);
        state.held = false;
        let cmd = state.brain.as_mut().unwrap().step_with_nav(
            DogObservation {
                now_ms: 1000,
                yaw: 0.0,
                hp_frac: 1.0,
                target_rel_xz: Some([0.0, 1.5]),
                target_aiming_at_me: false,
            },
            None,
            Some(1.5),
            true,
        );
        assert_ne!(cmd.actions_mask & (ACT_FORWARD | ACT_SPRINT | ACT_MELEE), 0);
        assert_eq!(cmd.actions_mask & ACT_MELEE, ACT_MELEE);
    }

    #[test]
    fn dog_stuck_chase_emits_escape_and_clears_route() {
        let mut s = Scenario::field(Mode::Mission);
        let mutants = BotSide::party(2);
        let friends = BotSide::party(0);
        s.bot(0, 0, Vec3::ZERO).side = mutants;
        s.human(1, 0, Vec3::new(0.0, 0.0, 8.0)).side = friends;
        let me = s.view.place(0).unwrap().clone();
        let mut bot = Bot::new(0, 0, mutants, None, &s.tuning);
        bot.features.dog.enable(0);
        let d0 = drive(&mut bot, &me, &s.view, &s.tactics, &s.tuning, 1000).unwrap();
        assert_eq!(d0.keys & cop_dog::ai::ACT_BACK, 0, "first tick should chase normally");
        bot.features.dog.route_goal = Some(Vec3::new(0.0, 0.0, 8.0));
        let d1 = drive(&mut bot, &me, &s.view, &s.tactics, &s.tuning, 1750).unwrap();
        assert_eq!(d1.keys, cop_dog::ai::ACT_FORWARD, "stalled dog must turn and move forward to escape (no moonwalk)");
        assert_ne!(d1.turn.0, 0.0, "stalled dog must turn away");
        assert!(bot.features.dog.route.is_none(), "escape must clear cached route");
        assert_eq!(bot.features.dog.replan_at_ms, 0);
    }
}
