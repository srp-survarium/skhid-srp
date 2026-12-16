//! Research's team plan over the units (the Research bots' design, 5.1): which units the team's Captures go for, and
//! how many bots each.
//!
//! The points table is not additive: owning one unit earns 0.094 points a second, two 0.1875, three 0.4375, so a unit is
//! worth more as a second or a third than alone, and taking one of three from the enemy costs them 0.25 a second at its
//! neutralisation. So the commander scores plans, not units: each set of target units the team's bots could go for, in
//! the order they would fall, by the points it is expected to earn,
//!
//!   value(S) = sum over the steps of S of  P(step) x (margin after - margin before) x T(step)
//!
//! and of two plans that earn alike, the one of fewer bot-seconds. (The design divided the sum by the bot-seconds: a
//! plan's points a bot-second. That ratio makes one unit beat every pair and every three: with three bots at home and
//! three neutral units 40 m apart, one unit earns 0.25 points a bot-second, two 0.20, three 0.21, so the bots would never
//! go for two "when level" or the third "when ahead", which the design meant the one value to give.)
//!
//! - **a step:** a neutral unit's capture; an enemy's unit's neutralisation (which pays at once: their rate drops), then its
//!   capture;
//! - **margin:** our points a second minus theirs (`Params::points_rate`, by the units each team owns as the HUD shows);
//! - **P(step):** the chance it succeeds, the study's (revision 37+): a neutral unit 57 % solo, 80 % in a pair; an enemy's
//!   unit 27 % solo, 45 % in a pair, 16 % solo when an enemy is known near it at the start;
//! - **its time:** the ring's: what is left of our capture, or theirs to drain first (`UnitsShown::captures`, by the count
//!   planned inside), after the nearest bot's way there;
//! - **T(step):** how long the gain lasts: the time left after the step, capped by the clock, by either team's reaching
//!   the goal at the rates after it, and by how long humans keep a unit they took (the study's median by its distance
//!   from home: 115 s the nearest, 110 s, 70 s the farthest);
//! - **bot-seconds(S):** each bot sent, its way and the capture, summed: of two plans that earn alike, the cheaper;
//! - **ahead with the win in hand** (our time to the goal at our rate under theirs at their best, every unit not ours
//!   theirs): no plan; the restores of our units go on (`plays::capture`).
//!
//! The plan needs at most as many bots inside as the team has living; a bot left over covers a planned unit from a watch
//! spot. A unit whose stands are all under zones on all match is no target while no living bot of the team bears its
//! zone errand (`plays::capture::priced_stand_of`: its crossing and a capture's time in the zone at Research's spend). "Home first", "two when level", "the third when ahead" and "deny their third" come out of the one value.

use mapdata::Vec3;
use research_rule::{MAX_ZONES, MICRO, Params};

use super::view::UnitsShown;

/// The study's chance a step succeeds (revision 37+): a neutral unit by the count inside at the start (one, two or more).
const P_NEUTRAL: [f32; 2] = [0.57, 0.80];
/// An enemy's unit by the count inside at the start.
const P_ENEMYS: [f32; 2] = [0.27, 0.45];
/// An enemy's unit taken alone with an enemy known near it at the start.
const P_ENEMYS_GUARDED: f32 = 0.16;
/// How long humans keep a unit they took, s: the study's median by its distance from their spawn, nearest first.
const HOLD_S: [f32; 3] = [115.0, 110.0, 70.0];
/// A bot's way to a unit: the straight distance at this pace, m/s (a run, less the way's bends).
const WAY_MPS: f32 = 4.0;

/// A unit's station as the plan reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Station {
    /// The team's bots may go inside: it has a stand not under zones on all match.
    Open(Vec3),
    /// Every stand under zones on all match (`unit_spots::Ground::Priced`, level_03/day_5's C) and no living bot of the
    /// team bears its zone errand now: no target of the plan; its owner still counts.
    Shut(Vec3),
}

impl Station {
    fn at(self) -> Vec3 {
        match self {
            Self::Open(at) | Self::Shut(at) => at,
        }
    }
}

/// What the plan is made of: the match as the team sees it.
pub(crate) struct PlanInput<'a> {
    pub(crate) params: &'a Params,
    pub(crate) shown: &'a UnitsShown,
    pub(crate) team: u8,
    /// The units' stations, in the config's order.
    pub(crate) stations: &'a [Station],
    /// The team's living bots' feet.
    pub(crate) bots: &'a [Vec3],
    /// The enemies the team knows, where it last had them.
    pub(crate) enemies: &'a [Vec3],
    /// The middle of the team's spawns.
    pub(crate) home: Vec3,
    pub(crate) time_left_s: f32,
    /// Enemies known within this of a unit's station are near it, m (`plays::capture`'s `enemy_near_m`).
    pub(crate) near_m: f32,
    /// The bench's "2 inside" switch (`plays.capture.two_inside`): two bots inside every planned unit.
    pub(crate) two_inside: bool,
}

/// The team's plan: how many bots each unit gets (0: not in the plan; 1: one inside; 2: two, inside or one covering).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ResearchPlan {
    slots: [u8; MAX_ZONES],
    /// The points the plan is expected to earn (the log's).
    value: f32,
}

impl ResearchPlan {
    /// The Capture slots unit `unit` gets.
    pub(crate) fn slots(&self, unit: usize) -> u32 {
        self.slots.get(unit).map_or(0, |&n| u32::from(n))
    }

    pub(crate) fn value(&self) -> f32 {
        self.value
    }
}

/// Who owns a unit, from the team's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Ours,
    Theirs,
    Nobody,
}

/// A unit as the plan reads it.
#[derive(Clone, Copy, Debug)]
struct Unit {
    owner: Owner,
    /// The nearest bot's way there, s.
    way_s: f32,
    /// Its rank by distance from home: 0 the nearest.
    rank: usize,
    /// Whether the team's bots may go inside.
    open: bool,
    /// An enemy known near it.
    guarded: bool,
    /// Our progress on it, and theirs (draining first), thousandths.
    ours_permille: u32,
    theirs_permille: u32,
}

/// Points a second for owning `owned` units.
fn rate(params: &Params, owned: usize) -> f32 {
    let owned = owned.min(params.owned_count as usize).min(params.points_rate.len());
    if owned == 0 {
        return 0.0;
    }
    // Millionths of a point each 4 ms (`research_rule::RATE_MS`).
    params.points_rate[owned - 1] as f32 * 250.0 / MICRO as f32
}

/// Seconds for `points` at `rate` a second, unbounded at none.
fn time_to(points: f32, rate: f32) -> f32 {
    if points <= 0.0 { 0.0 } else if rate > 0.0 { points / rate } else { f32::INFINITY }
}

/// The team's plan.
pub(crate) fn plan(input: &PlanInput) -> ResearchPlan {
    let PlanInput { params, shown, team, stations, bots, enemies, home, time_left_s, near_m, two_inside } = *input;
    let count = shown.units.len().min(stations.len()).min(MAX_ZONES);
    if bots.is_empty() || count == 0 {
        return ResearchPlan::default();
    }
    let theirs_team = 1 - (team & 1);
    let goal = (params.target / MICRO) as f32;
    let scores = shown.scores.map(f32::from);
    let (ours_now, theirs_now) = (scores[usize::from(team & 1)], scores[usize::from(theirs_team)]);
    let mut by_home: Vec<usize> = (0..count).collect();
    by_home.sort_by(|&a, &b| stations[a].at().distance_xz(home).total_cmp(&stations[b].at().distance_xz(home)));
    let units: Vec<Unit> = (0..count)
        .map(|u| {
            let unit = &shown.units[u];
            let owner = match unit.owner {
                Some(owner) if owner == team => Owner::Ours,
                Some(_) => Owner::Theirs,
                None => Owner::Nobody,
            };
            let ring = |by: u8| unit.ring.filter(|ring| ring.team == by).map_or(0, |ring| u32::from(ring.permille));
            let theirs_permille = match owner {
                // Their own unit: full but for what someone drained.
                Owner::Theirs => unit.ring.map_or(1000, |ring| u32::from(ring.permille)),
                _ => ring(theirs_team),
            };
            let station = stations[u].at();
            let nearest = bots.iter().map(|&bot| bot.distance_xz(station)).fold(f32::INFINITY, f32::min);
            Unit {
                owner,
                way_s: nearest / WAY_MPS,
                rank: by_home.iter().position(|&h| h == u).unwrap_or(count - 1).min(HOLD_S.len() - 1),
                open: matches!(stations[u], Station::Open(_)),
                guarded: enemies.iter().any(|&enemy| enemy.distance_xz(station) < near_m),
                ours_permille: ring(team),
                theirs_permille,
            }
        })
        .collect();
    let owned_by = |owner: Owner| units.iter().filter(|unit| unit.owner == owner).count();
    let (ours, theirs) = (owned_by(Owner::Ours), owned_by(Owner::Theirs));
    // Ahead with the win in hand: we reach the goal before they could at their best (every unit not ours theirs).
    let our_time = time_to(goal - ours_now, rate(params, ours));
    let their_best = time_to(goal - theirs_now, rate(params, count - ours));
    if our_time < their_best.min(time_left_s) {
        return ResearchPlan::default();
    }
    let targets: Vec<usize> = (0..count).filter(|&u| units[u].owner != Owner::Ours && units[u].open).collect();
    let mut best = ResearchPlan::default();
    let mut best_bot_s = f32::INFINITY;
    for set in 1..(1u32 << targets.len()) {
        let mut chosen: Vec<usize> = targets.iter().enumerate().filter(|&(i, _)| set >> i & 1 != 0).map(|(_, &u)| u).collect();
        let inside = |u: usize| if two_inside || (units[u].owner == Owner::Theirs && units[u].guarded) { 2 } else { 1 };
        if chosen.iter().map(|&u| inside(u)).sum::<usize>() > bots.len() {
            continue;
        }
        // The steps in the order they fall: each unit's own bots work it at once, so by when each is done.
        let capture_s = |u: usize, n: usize| shown.captures.with(n).map_or(f32::INFINITY, |ms| ms as f32 / 1000.0) * {
            let unit = units[u];
            match unit.owner {
                Owner::Theirs => (unit.theirs_permille + 1000) as f32 / 1000.0,
                _ => (unit.theirs_permille + 1000 - unit.ours_permille.min(1000)) as f32 / 1000.0,
            }
        };
        chosen.sort_by(|&a, &b| (units[a].way_s + capture_s(a, inside(a))).total_cmp(&(units[b].way_s + capture_s(b, inside(b)))));
        let (mut ours_k, mut theirs_k) = (ours, theirs);
        let margin = |o: usize, t: usize| rate(params, o) - rate(params, t);
        // How long a gain made at `at` s lasts, with the teams then owning `o` and `t` units.
        let lasts = |at: f32, o: usize, t: usize, rank: usize| {
            let until_goal = time_to(goal - ours_now, rate(params, o)).min(time_to(goal - theirs_now, rate(params, t)));
            (time_left_s - at).min(until_goal).min(HOLD_S[rank]).max(0.0)
        };
        let (mut value, mut bot_s) = (0.0f32, 0.0f32);
        for &u in &chosen {
            let unit = units[u];
            let n = inside(u);
            let p = match unit.owner {
                Owner::Theirs if n == 1 && unit.guarded => P_ENEMYS_GUARDED,
                Owner::Theirs => P_ENEMYS[n.min(2) - 1],
                _ => P_NEUTRAL[n.min(2) - 1],
            };
            let full_s = capture_s(u, n);
            let mut at = unit.way_s;
            if unit.owner == Owner::Theirs {
                // The neutralisation: their rate drops at once.
                at += full_s * unit.theirs_permille as f32 / (unit.theirs_permille + 1000) as f32;
                value += p * (margin(ours_k, theirs_k - 1) - margin(ours_k, theirs_k)) * lasts(at, ours_k, theirs_k - 1, unit.rank);
                theirs_k -= 1;
                at = unit.way_s + full_s;
            } else {
                at += full_s;
            }
            value += p * (margin(ours_k + 1, theirs_k) - margin(ours_k, theirs_k)) * lasts(at, ours_k + 1, theirs_k, unit.rank);
            ours_k += 1;
            bot_s += n as f32 * (unit.way_s + full_s);
        }
        // The most points; of two that earn alike (within a hundredth of a point), the fewer bot-seconds.
        let better = value > best.value + 0.01 || (value > 0.0 && (value - best.value).abs() <= 0.01 && bot_s < best_bot_s);
        if better {
            best_bot_s = bot_s;
            let mut slots = [0u8; MAX_ZONES];
            for &u in &chosen {
                slots[u] = inside(u) as u8;
            }
            // A bot left over covers a planned unit with one inside, the soonest done first.
            let mut spare = bots.len() - chosen.iter().map(|&u| inside(u)).sum::<usize>();
            for &u in &chosen {
                if spare > 0 && slots[u] == 1 {
                    slots[u] = 2;
                    spare -= 1;
                }
            }
            best = ResearchPlan { slots, value };
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::view::research::tests::params;
    use research_rule::{self as rr, Team};

    /// What the HUD shows of the three units owned by `owners` (each full).
    fn shown(owners: [Option<Team>; 3], scores: [u16; 2]) -> UnitsShown {
        let p = params();
        let mut state = rr::State::ZERO;
        rr::reset(&mut state, &p);
        for (zone, owner) in state.zones.iter_mut().zip(owners) {
            zone.owner = owner;
            zone.capturing = owner;
            zone.progress = if owner.is_some() { rr::FULL } else { 0 };
        }
        state.score = scores;
        state.points = scores.map(|s| u32::from(s) * MICRO);
        UnitsShown::of_state(&state, &p)
    }

    /// Three stations in a row, 40 m apart: A at home, then B, then C.
    const STATIONS: [Vec3; 3] = [Vec3::new(20.0, 0.0, 0.0), Vec3::new(60.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)];
    const OPEN: [Station; 3] = [Station::Open(STATIONS[0]), Station::Open(STATIONS[1]), Station::Open(STATIONS[2])];
    const HOME: Vec3 = Vec3::new(0.0, 0.0, 0.0);

    fn plan_with(stations: &[Station], shown: &UnitsShown, bots: &[Vec3], enemies: &[Vec3], time_left_s: f32) -> ResearchPlan {
        let p = params();
        let input =
            PlanInput { params: &p, shown, team: 0, stations, bots, enemies, home: HOME, time_left_s, near_m: 25.0, two_inside: false };
        plan(&input)
    }

    fn plan_of(shown: &UnitsShown, bots: &[Vec3], enemies: &[Vec3], time_left_s: f32) -> ResearchPlan {
        plan_with(&OPEN, shown, bots, enemies, time_left_s)
    }

    fn planned(plan: &ResearchPlan) -> Vec<u32> {
        (0..3).map(|u| plan.slots(u)).collect()
    }

    /// Every unit neutral and the team at home: with one bot, the home unit; with three, every unit, for the pair and the
    /// three are worth more than their parts; with five, the two left over cover.
    #[test]
    fn neutral_units_home_first_and_all_three_with_bots_enough() {
        let neutral = shown([None; 3], [0, 0]);
        assert_eq!(planned(&plan_of(&neutral, &[HOME], &[], 900.0)), [1, 0, 0]);
        let three = [HOME; 3];
        assert_eq!(planned(&plan_of(&neutral, &three, &[], 900.0)), [1, 1, 1]);
        assert_eq!(planned(&plan_of(&neutral, &[HOME; 5], &[], 900.0)), [2, 2, 1]);
    }

    /// The enemy owns two and we one: their units are the plan (their neutralisation pays at once); one with an enemy known
    /// near it gets two bots inside.
    #[test]
    fn their_units_are_denied_and_a_guarded_one_gets_two_inside() {
        let theirs = shown([Some(Team::Zero), Some(Team::One), Some(Team::One)], [10, 30]);
        let plan = plan_of(&theirs, &[HOME; 3], &[], 900.0);
        assert_eq!(plan.slots(0), 0, "ours is no target");
        assert!(plan.slots(1) > 0 && plan.slots(2) > 0, "{plan:?}");
        let plan = plan_of(&theirs, &[HOME; 3], &[STATIONS[1]], 900.0);
        assert_eq!(plan.slots(1), 2, "{plan:?}");
    }

    /// Ahead with the win in hand (two units ours, they cannot reach the goal before us even owning the third): no plan.
    /// With little time left the value is what the steps earn by the end: a unit 40 m off is still worth taking with 60 s
    /// left, none with 5 s.
    #[test]
    fn no_plan_with_the_win_in_hand_nor_without_the_time() {
        let ahead = shown([Some(Team::Zero), Some(Team::Zero), None], [95, 10]);
        assert_eq!(plan_of(&ahead, &[HOME; 3], &[], 900.0), ResearchPlan::default());
        let level = shown([None; 3], [40, 40]);
        assert!(plan_of(&level, &[HOME], &[], 60.0).slots(0) > 0);
        assert_eq!(plan_of(&level, &[HOME], &[], 5.0), ResearchPlan::default());
    }

    /// A unit whose stands are all under zones on all match is no target, though its owner counts: with three bots and
    /// the far unit shut, the two others.
    #[test]
    fn a_shut_unit_is_no_target() {
        let neutral = shown([None; 3], [0, 0]);
        let shut = [OPEN[0], OPEN[1], Station::Shut(STATIONS[2])];
        assert_eq!(planned(&plan_with(&shut, &neutral, &[HOME; 3], &[], 900.0)), [2, 1, 0]);
    }
}
