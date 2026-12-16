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
//! - **bot-seconds(S):** each bot sent, its way and the capture, summed: of two plans that earn alike, the cheaper.
//!
//! Ahead, the plan goes on: a lead at the rates of now is no win in hand, since owned units fall (a unit the bots took
//! was kept under a minute at the median, and two of them a team owned were lost at about one a minute). A stop that left the
//! third unit and the enemy's to them while our time to the goal was under theirs at their best lost the head-to-head
//! against the nearest unit first: two units owned and the plan stopped, the bots neither took the third nor denied theirs.
//!
//! The plan needs at most as many bots inside as the team has living; a bot left over covers a planned unit from a watch
//! spot.
//!
//! **A human of ours inside a unit not ours** (design 5.6) is our capture, whether or not the plan has it: his unit is in
//! every plan, at no way, with him counted inside (P and the ring's time by the count with him). The bots leave it to him
//! (none inside, a spare one covers him from a watch spot), join him where two are planned inside (an enemy's unit with an
//! enemy known near it), or both; the units left are planned around his. A unit whose stands are all under zones on all match is no target while no living bot of the team bears its
//! zone errand (`plays::capture::priced_stand_of`: its crossing and a capture's time in the zone at Research's spend). "Home first", "two when level", "the third when ahead" and "deny their third" come out of the one value.

use mapdata::Vec3;
use research_rule::{MAX_ZONES, MICRO, Params};

use super::view::{MatchView, UnitsShown};

/// The plan's numbers: Capture's (`plays::capture::plan_numbers`, the study's), so the tuning holds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlanNumbers {
    /// Enemies known within this of a unit's station are near it, m (`enemy_near_m`).
    pub(crate) near_m: f32,
    /// The chance a step succeeds (revision 37+): a neutral unit by the count inside at its start (one, two or more).
    pub(crate) p_neutral: [f32; 2],
    /// An enemy's unit by the count inside at its start.
    pub(crate) p_enemys: [f32; 2],
    /// An enemy's unit taken alone with an enemy known near it at its start.
    pub(crate) p_enemys_guarded: f32,
    /// How long humans keep a unit they took, s, by its distance from their spawn, nearest first.
    pub(crate) hold_s: [f32; 3],
    /// A bot's way to a unit: the straight distance at this pace, m/s.
    pub(crate) way_mps: f32,
}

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
    pub(crate) numbers: PlanNumbers,
    /// Our living humans inside each unit (the HUD's own places inside that are no bot), in the config's order.
    pub(crate) humans_inside: &'a [u8],
}

/// A unit's two Capture slots: the first goes inside, the second covers from a watch spot (or goes inside too).
pub(crate) const SLOTS: usize = 2;

/// The team's plan: which of each unit's Capture slots it offers. None: not in the plan; the first: one inside; both: two,
/// inside or one covering; the second alone: a cover of a human of ours inside.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ResearchPlan {
    offers: [[bool; SLOTS]; MAX_ZONES],
    /// The points the plan is expected to earn (the log's).
    value: f32,
}

impl ResearchPlan {
    /// Whether the plan offers unit `unit`'s slot `slot`.
    pub(crate) fn offers(&self, unit: usize, slot: usize) -> bool {
        self.offers.get(unit).and_then(|slots| slots.get(slot)).is_some_and(|&offered| offered)
    }

    /// How many of unit `unit`'s slots the plan offers: the bots it takes there.
    pub(crate) fn slots(&self, unit: usize) -> u32 {
        self.offers.get(unit).map_or(0, |slots| slots.iter().filter(|&&offered| offered).count() as u32)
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
    /// Our humans inside: his capture is ours, at no way.
    humans: usize,
}

/// Our living humans inside each unit, as the HUD shows the team's own places inside (a bot's place is none), in the
/// config's order; none in another mode.
pub(crate) fn humans_inside(view: &MatchView, team: u8) -> Vec<u8> {
    let Some(shown) = view.research.as_ref() else {
        return Vec::new();
    };
    let humans = view.team(team).filter(|p| p.alive && !p.bot).fold(0u32, |mask, p| mask | 1 << p.place);
    shown.units.iter().map(|unit| (unit.own_inside(team) & humans).count_ones() as u8).collect()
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
    let PlanInput { params, shown, team, stations, bots, enemies, home, time_left_s, numbers, humans_inside } = *input;
    let PlanNumbers { near_m, p_neutral, p_enemys, p_enemys_guarded, hold_s, way_mps } = numbers;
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
                way_s: nearest / way_mps,
                rank: by_home.iter().position(|&h| h == u).unwrap_or(count - 1).min(hold_s.len() - 1),
                open: matches!(stations[u], Station::Open(_)),
                guarded: enemies.iter().any(|&enemy| enemy.distance_xz(station) < near_m),
                ours_permille: ring(team),
                theirs_permille,
                humans: humans_inside.get(u).map_or(0, |&n| usize::from(n)),
            }
        })
        .collect();
    let owned_by = |owner: Owner| units.iter().filter(|unit| unit.owner == owner).count();
    let (ours, theirs) = (owned_by(Owner::Ours), owned_by(Owner::Theirs));
    // A human's units are in every plan; the others are the plan's choice.
    let his: Vec<usize> = (0..count).filter(|&u| units[u].owner != Owner::Ours && units[u].humans > 0).collect();
    let targets: Vec<usize> = (0..count).filter(|&u| units[u].owner != Owner::Ours && units[u].open && units[u].humans == 0).collect();
    // The bots sent inside: as many as the count planned inside wants beside our humans there, none into a unit they may
    // not enter.
    let bots_in = |u: usize| {
        let planned: usize = if units[u].owner == Owner::Theirs && units[u].guarded { 2 } else { 1 };
        if units[u].open { planned.saturating_sub(units[u].humans) } else { 0 }
    };
    // The count inside: his humans with the bots sent.
    let inside = |u: usize| units[u].humans + bots_in(u);
    let mut best = ResearchPlan::default();
    let mut best_bot_s = f32::INFINITY;
    for set in 0..(1u32 << targets.len()) {
        let mut chosen: Vec<usize> = his.clone();
        chosen.extend(targets.iter().enumerate().filter(|&(i, _)| set >> i & 1 != 0).map(|(_, &u)| u));
        if chosen.iter().map(|&u| bots_in(u)).sum::<usize>() > bots.len() {
            continue;
        }
        // His capture runs from where he is: no way.
        let way_s = |u: usize| if units[u].humans > 0 { 0.0 } else { units[u].way_s };
        // The steps in the order they fall: each unit's own bots work it at once, so by when each is done.
        let capture_s = |u: usize, n: usize| shown.captures.with(n).map_or(f32::INFINITY, |ms| ms as f32 / 1000.0) * {
            let unit = units[u];
            match unit.owner {
                Owner::Theirs => (unit.theirs_permille + 1000) as f32 / 1000.0,
                _ => (unit.theirs_permille + 1000 - unit.ours_permille.min(1000)) as f32 / 1000.0,
            }
        };
        chosen.sort_by(|&a, &b| (way_s(a) + capture_s(a, inside(a))).total_cmp(&(way_s(b) + capture_s(b, inside(b)))));
        let (mut ours_k, mut theirs_k) = (ours, theirs);
        let margin = |o: usize, t: usize| rate(params, o) - rate(params, t);
        // How long a gain made at `at` s lasts, with the teams then owning `o` and `t` units.
        let lasts = |at: f32, o: usize, t: usize, rank: usize| {
            let until_goal = time_to(goal - ours_now, rate(params, o)).min(time_to(goal - theirs_now, rate(params, t)));
            (time_left_s - at).min(until_goal).min(hold_s[rank]).max(0.0)
        };
        let (mut value, mut bot_s) = (0.0f32, 0.0f32);
        for &u in &chosen {
            let unit = units[u];
            let n = inside(u);
            let p = match unit.owner {
                Owner::Theirs if n == 1 && unit.guarded => p_enemys_guarded,
                Owner::Theirs => p_enemys[n.min(2) - 1],
                _ => p_neutral[n.min(2) - 1],
            };
            let full_s = capture_s(u, n);
            let mut at = way_s(u);
            if unit.owner == Owner::Theirs {
                // The neutralisation: their rate drops at once.
                at += full_s * unit.theirs_permille as f32 / (unit.theirs_permille + 1000) as f32;
                value += p * (margin(ours_k, theirs_k - 1) - margin(ours_k, theirs_k)) * lasts(at, ours_k, theirs_k - 1, unit.rank);
                theirs_k -= 1;
                at = way_s(u) + full_s;
            } else {
                at += full_s;
            }
            value += p * (margin(ours_k + 1, theirs_k) - margin(ours_k, theirs_k)) * lasts(at, ours_k + 1, theirs_k, unit.rank);
            ours_k += 1;
            bot_s += bots_in(u) as f32 * (unit.way_s + full_s);
        }
        // The most points; of two that earn alike (within a hundredth of a point), the fewer bot-seconds.
        let better = value > best.value + 0.01 || (value > 0.0 && (value - best.value).abs() <= 0.01 && bot_s < best_bot_s);
        if better {
            best_bot_s = bot_s;
            let mut offers = [[false; SLOTS]; MAX_ZONES];
            for &u in &chosen {
                for slot in offers[u].iter_mut().take(bots_in(u)) {
                    *slot = true;
                }
            }
            // A bot left over covers a planned unit with one inside, his or a bot's, the soonest done first.
            let mut spare = bots.len() - chosen.iter().map(|&u| bots_in(u)).sum::<usize>();
            for &u in &chosen {
                if spare > 0 && inside(u) == 1 && !offers[u][1] {
                    offers[u][1] = true;
                    spare -= 1;
                }
            }
            best = ResearchPlan { offers, value };
        }
    }
    best
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A plan that offers every slot of every unit: the plays' tests of what a unit's Capture is, whatever the plan.
    pub(crate) fn every_slot() -> ResearchPlan {
        ResearchPlan { offers: [[true; SLOTS]; MAX_ZONES], value: 0.0 }
    }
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
        plan_with_humans(stations, shown, bots, enemies, time_left_s, &[])
    }

    fn plan_with_humans(
        stations: &[Station],
        shown: &UnitsShown,
        bots: &[Vec3],
        enemies: &[Vec3],
        time_left_s: f32,
        humans_inside: &[u8],
    ) -> ResearchPlan {
        let p = params();
        let input = PlanInput {
            params: &p,
            shown,
            team: 0,
            stations,
            bots,
            enemies,
            home: HOME,
            time_left_s,
            numbers: crate::v026g::bots::plays::capture::plan_numbers(&Default::default()),
            humans_inside,
        };
        plan(&input)
    }

    /// Which slots of each unit the plan offers.
    fn offered(plan: &ResearchPlan) -> Vec<[bool; SLOTS]> {
        (0..3).map(|u| [plan.offers(u, 0), plan.offers(u, 1)]).collect()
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

    /// Ahead with two units, though they could not reach the goal before us even owning the third at the rates of now, the
    /// plan still goes for the third: owned units fall. With little time left the value is what the steps earn by the end:
    /// a unit 40 m off is still worth taking with 60 s left, none with 5 s.
    #[test]
    fn ahead_the_plan_goes_for_the_third_and_nothing_without_the_time() {
        let ahead = shown([Some(Team::Zero), Some(Team::Zero), None], [60, 10]);
        let plan = plan_of(&ahead, &[HOME; 3], &[], 900.0);
        assert!(plan.slots(2) > 0, "{plan:?}");
        assert_eq!((plan.slots(0), plan.slots(1)), (0, 0), "ours are no target: {plan:?}");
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

    /// [design 5.6] A human of ours inside the home unit is our capture: the bots leave it to him and plan the others around
    /// his (one bot: B; two: B and C); a bot left over covers him from a watch spot (his unit's second slot alone).
    #[test]
    fn a_human_inside_is_our_capture_and_the_bots_plan_around_him() {
        let neutral = shown([None; 3], [0, 0]);
        let him = [1, 0, 0];
        let (none, first, second) = ([false, false], [true, false], [false, true]);
        let plan = |bots: &[Vec3]| offered(&plan_with_humans(&OPEN, &neutral, bots, &[], 900.0, &him));
        assert_eq!(plan(&[HOME]), [none, first, none]);
        assert_eq!(plan(&[HOME; 2]), [none, first, first]);
        assert_eq!(plan(&[HOME; 3]), [second, first, first]);
        // Without him the bots take the home unit first.
        assert_eq!(offered(&plan_of(&neutral, &[HOME], &[], 900.0)), [first, none, none]);
    }

    /// [design 5.6] A human of ours inside an enemy's unit with an enemy known near it: two are planned inside, so a bot
    /// joins him; into a unit the bots may not enter (shut) none goes.
    #[test]
    fn a_bot_joins_a_human_where_two_go_inside() {
        let theirs = shown([Some(Team::Zero), Some(Team::One), Some(Team::One)], [10, 30]);
        let plan = plan_with_humans(&OPEN, &theirs, &[HOME], &[STATIONS[1]], 900.0, &[0, 1, 0]);
        assert_eq!(offered(&plan)[1], [true, false], "{plan:?}");
        let shut = [OPEN[0], Station::Shut(STATIONS[1]), OPEN[2]];
        let plan = plan_with_humans(&shut, &theirs, &[HOME], &[STATIONS[1]], 900.0, &[0, 1, 0]);
        assert!(!plan.offers(1, 0), "{plan:?}");
    }
}
