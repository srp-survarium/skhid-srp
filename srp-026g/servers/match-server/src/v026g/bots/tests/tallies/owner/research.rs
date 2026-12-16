//! Research's answer tally (the study's definitions, design N1): on 5 s steps, as the study read the recordings' worlds.
//!
//! - **An attack** on a unit: a team alone inside a unit it does not own, followed until that team owns it ("won") or has
//!   nobody inside. Its kind is the unit's owner at its start (the other team's: an attack on an owned unit; nobody's: on a
//!   neutral one); solo or in a pair by the attackers inside at its start. An attack still running at the match's end is
//!   not counted.
//! - **Owners near:** a living player of the owning team inside the unit or within 10 m of it (the rule's own test with the
//!   capsule 10 m wider round: the study's `unit_dist` under 10 m).
//! - **The rows**, each beside the humans' (the live Research matches of revision 37+, which show the "!" warning): of the attacks on an
//!   owned unit, those with an owner near at its first step; from a not-near start, those an owner came within 10 m of
//!   later and those an owner got inside later, with the median seconds from the start; won solo, in a pair, and all. Of the
//!   attacks on a neutral unit, won solo and in a pair. And the share of owned unit time with an owner near.
//!
//! Read from the stand-in's rule (who is inside, the owners) and its bodies, never fed back; none in a match of another mode.

use research_rule::{self as rr, Params};

use super::*;

/// The study's step, ms.
const STEP_MS: u32 = 5_000;
/// Near: within this of the unit, m.
const NEAR_M: f32 = 10.0;

/// The humans' figures (revision 37+): near at the start, came within 10 m, its median s, got inside, its median s, won solo,
/// in a pair, all; neutral units won solo and in a pair; owned time with an owner near.
const HUMANS: Humans = Humans {
    near_at_start: 27.2,
    came: 54.9,
    came_s: 15.0,
    inside: 21.4,
    inside_s: 23.0,
    won_solo: 27.0,
    won_pair: 45.0,
    won_all: 28.0,
    neutral_solo: 57.0,
    neutral_pair: 80.0,
    owned_near: 47.0,
};

struct Humans {
    near_at_start: f64,
    came: f64,
    came_s: f64,
    inside: f64,
    inside_s: f64,
    won_solo: f64,
    won_pair: f64,
    won_all: f64,
    neutral_solo: f64,
    neutral_pair: f64,
    owned_near: f64,
}

/// One unit at one step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct UnitStep {
    /// Players inside by team.
    pub(super) inside: [u8; 2],
    pub(super) owner: Option<u8>,
    /// By team: a living player inside or within 10 m.
    pub(super) near: [bool; 2],
}

/// An attack running.
#[derive(Clone, Copy, Debug)]
struct Attack {
    team: u8,
    start: u32,
    /// The owner at its start.
    owner: Option<u8>,
    start_n: u8,
    near_at_start: bool,
    /// When an owner came near, and got inside, after the start.
    came: Option<u32>,
    got_in: Option<u32>,
}

/// An attack ended.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ended {
    on_owned: bool,
    won: bool,
    start_n: u8,
    near_at_start: bool,
    came_s: Option<f32>,
    inside_s: Option<f32>,
}

/// The attacks of a match, step by step.
#[derive(Default)]
pub(super) struct Answers {
    running: Vec<Option<Attack>>,
    ended: Vec<Ended>,
    owned_steps: u32,
    owned_near_steps: u32,
}

impl Answers {
    /// The units at a step at match ms `time`.
    pub(super) fn step(&mut self, time: u32, units: &[UnitStep]) {
        self.running.resize(units.len(), None);
        for (now, running) in units.iter().zip(&mut self.running) {
            if let Some(owner) = now.owner {
                self.owned_steps += 1;
                self.owned_near_steps += u32::from(now.near[usize::from(owner)]);
            }
            let Some(attack) = running else {
                *running = (0..2u8)
                    .find(|&team| now.inside[usize::from(team)] > 0 && now.inside[usize::from(1 - team)] == 0 && now.owner != Some(team))
                    .map(|team| Attack {
                        team,
                        start: time,
                        owner: now.owner,
                        start_n: now.inside[usize::from(team)],
                        near_at_start: now.owner.is_some_and(|owner| now.near[usize::from(owner)]),
                        came: None,
                        got_in: None,
                    });
                continue;
            };
            let other = usize::from(1 - attack.team);
            if attack.came.is_none() && now.near[other] {
                attack.came = Some(time);
            }
            if attack.got_in.is_none() && now.inside[other] > 0 {
                attack.got_in = Some(time);
            }
            let won = now.owner == Some(attack.team);
            if won || now.inside[usize::from(attack.team)] == 0 {
                let since = |at: Option<u32>| at.map(|at| (at - attack.start) as f32 / 1000.0);
                self.ended.push(Ended {
                    on_owned: attack.owner == Some(1 - attack.team),
                    won,
                    start_n: attack.start_n,
                    near_at_start: attack.near_at_start,
                    came_s: since(attack.came),
                    inside_s: since(attack.got_in),
                });
                *running = None;
            }
        }
    }

    /// The tally's figures: JSON and its line.
    fn figures(&self) -> (serde_json::Value, String) {
        let owned: Vec<&Ended> = self.ended.iter().filter(|e| e.on_owned).collect();
        let neutral: Vec<&Ended> = self.ended.iter().filter(|e| !e.on_owned).collect();
        let near_at_start = owned.iter().filter(|e| e.near_at_start).count();
        let not_near: Vec<&&Ended> = owned.iter().filter(|e| !e.near_at_start).collect();
        let came: Vec<f32> = not_near.iter().filter_map(|e| e.came_s).collect();
        let inside: Vec<f32> = not_near.iter().filter_map(|e| e.inside_s).collect();
        let won = |of: &[&Ended], n: Option<u8>| {
            let them: Vec<&&Ended> = of.iter().filter(|e| n.is_none_or(|n| e.start_n.min(2) == n)).collect();
            (them.iter().filter(|e| e.won).count(), them.len())
        };
        let (solo, pair, all) = (won(&owned, Some(1)), won(&owned, Some(2)), won(&owned, None));
        let (neutral_solo, neutral_pair) = (won(&neutral, Some(1)), won(&neutral, Some(2)));
        let pc = |a: usize, b: usize| if b > 0 { (1000.0 * a as f64 / b as f64).round() / 10.0 } else { 0.0 };
        let owned_near = pc(self.owned_near_steps as usize, self.owned_steps as usize);
        let json = serde_json::json!({
            "attacks_on_owned": owned.len(),
            "near_at_start": near_at_start,
            "not_near": not_near.len(),
            "came_10m": came.len(),
            "came_10m_median_s": median(&came),
            "came_inside": inside.len(),
            "came_inside_median_s": median(&inside),
            "won_solo": [solo.0, solo.1],
            "won_pair": [pair.0, pair.1],
            "won_all": [all.0, all.1],
            "attacks_on_neutral": neutral.len(),
            "neutral_won_solo": [neutral_solo.0, neutral_solo.1],
            "neutral_won_pair": [neutral_pair.0, neutral_pair.1],
            "owned_steps": self.owned_steps,
            "owned_near_steps": self.owned_near_steps,
        });
        let h = &HUMANS;
        let line = format!(
            "owner-test research answers: attacks on an owned unit {}: owners near at the start {} % (humans {} %); from a not-near start ({}): an owner within 10 m {} %, median {} s (humans {} %, {} s), inside {} %, median {} s (humans {} %, {} s); won solo {} % of {}, in a pair {} % of {}, all {} % (humans {} %, {} %, {} %); attacks on a neutral unit {}: won solo {} % of {}, in a pair {} % of {} (humans {} %, {} %); owned unit time with an owner near {} % (humans {} %)",
            owned.len(),
            pc(near_at_start, owned.len()),
            h.near_at_start,
            not_near.len(),
            pc(came.len(), not_near.len()),
            median(&came).map_or("-".to_owned(), |s| format!("{s:.0}")),
            h.came,
            h.came_s,
            pc(inside.len(), not_near.len()),
            median(&inside).map_or("-".to_owned(), |s| format!("{s:.0}")),
            h.inside,
            h.inside_s,
            pc(solo.0, solo.1),
            solo.1,
            pc(pair.0, pair.1),
            pair.1,
            pc(all.0, all.1),
            h.won_solo,
            h.won_pair,
            h.won_all,
            neutral.len(),
            pc(neutral_solo.0, neutral_solo.1),
            neutral_solo.1,
            pc(neutral_pair.0, neutral_pair.1),
            neutral_pair.1,
            h.neutral_solo,
            h.neutral_pair,
            owned_near,
            h.owned_near,
        );
        (json, line)
    }
}

/// The median of `values`, none of none.
fn median(values: &[f32]) -> Option<f32> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(sorted[n / 2]),
        n => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// The topic: the answers of a Research match, and its end.
#[derive(Default)]
pub(super) struct ResearchCounts {
    answers: Answers,
    /// The units' parameters with the capsule [`NEAR_M`] wider: within 10 m.
    near: Option<Params>,
}

impl ResearchCounts {
    /// The units at this tick, as the rule and the bodies have them.
    fn units(&mut self, game: &Game) -> Option<Vec<UnitStep>> {
        let rule = game.research.as_ref()?;
        let params = rule.params();
        let near = *self.near.get_or_insert(Params { reach: params.reach + NEAR_M, ..*params });
        let state = rule.state();
        let units = (state.zone_count as usize).min(rr::MAX_ZONES);
        Some(
            (0..units)
                .map(|u| {
                    let zone = &state.zones[u];
                    let mut near_by = [false; 2];
                    for body in game.bodies.iter().filter(|body| body.alive) {
                        let half = if body.keys & key::CROUCH != 0 {
                            super::super::super::standin_research::HALF_CROUCHED_M
                        } else {
                            params.half_height
                        };
                        let team = usize::from(body.team & 1);
                        near_by[team] |= rr::inside(&near, u, &body.feet.to_array(), half);
                    }
                    let inside = zone.count;
                    for (team, near) in near_by.iter_mut().enumerate() {
                        *near |= inside[team] > 0;
                    }
                    UnitStep { inside, owner: zone.owner.map(|team| team.index() as u8), near: near_by }
                })
                .collect(),
        )
    }
}

impl Topic for ResearchCounts {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn end(&mut self, _run: &Run, game: &mut Game, _sight: &mapdata::RayTree, _rays: &mut u64) {
        if game.tick.is_multiple_of(STEP_MS)
            && let Some(units) = self.units(game)
        {
            self.answers.step(game.tick, &units);
        }
    }

    fn parts(&mut self, _run: &Run, game: &Game, _scale: &Scale, _shared: &Shared) -> Vec<(&'static str, Part)> {
        let Some(rule) = game.research.as_ref() else {
            return Vec::new();
        };
        let (mut json, line) = self.answers.figures();
        let scores = rule.scores();
        let reached_s = rule.reached_ms().map(|ms| ms as f32 / 1000.0);
        json["scores"] = serde_json::json!(scores);
        json["reached_s"] = serde_json::json!(reached_s);
        let end = format!(
            "owner-test research: scores {scores:?}, the goal {}",
            reached_s.map_or("not reached".to_owned(), |s| format!("reached at {s:.0} s"))
        );
        vec![("research", Part::new(serde_json::json!({ "research": json }), format!("{line}\n  {end}")))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(inside: [u8; 2], owner: Option<u8>, near: [bool; 2]) -> UnitStep {
        UnitStep { inside, owner, near }
    }

    /// One attack on an owned unit from a not-near start: the owner comes within 10 m at 10 s and inside at 15 s, and the
    /// attacker leaves: lost, the owner came and got in. A second one, solo with the owner near at its start, won. One on a
    /// neutral unit, a pair, won. One still running at the end is not counted.
    #[test]
    fn the_attacks_follow_the_studys_definitions() {
        let mut answers = Answers::default();
        let owned = Some(1);
        answers.step(0, &[unit([1, 0], owned, [true, false])]);
        answers.step(5_000, &[unit([1, 0], owned, [true, false])]);
        answers.step(10_000, &[unit([1, 0], owned, [true, true])]);
        answers.step(15_000, &[unit([1, 1], owned, [true, true])]);
        answers.step(20_000, &[unit([0, 1], owned, [false, true])]);
        answers.step(25_000, &[unit([1, 0], owned, [true, true])]);
        answers.step(30_000, &[unit([1, 0], Some(0), [true, false])]);
        answers.step(35_000, &[unit([0, 2], None, [false, true])]);
        answers.step(40_000, &[unit([0, 2], Some(1), [false, true])]);
        answers.step(45_000, &[unit([1, 0], Some(1), [true, false])]);
        let (json, line) = answers.figures();
        assert_eq!(json["attacks_on_owned"], 2, "{line}");
        assert_eq!(json["near_at_start"], 1);
        assert_eq!(json["not_near"], 1);
        assert_eq!(json["came_10m"], 1);
        assert_eq!(json["came_10m_median_s"], 10.0);
        assert_eq!(json["came_inside"], 1);
        assert_eq!(json["came_inside_median_s"], 15.0);
        assert_eq!(json["won_solo"], serde_json::json!([1, 2]));
        assert_eq!(json["won_all"], serde_json::json!([1, 2]));
        assert_eq!(json["attacks_on_neutral"], 1);
        assert_eq!(json["neutral_won_pair"], serde_json::json!([1, 1]));
        // Owned steps: 0-25 s and 30 s (team 0), 40-45 s: nine, the owner near at 10-25 s, 30 s and 40 s.
        assert_eq!(json["owned_steps"], 9);
        assert_eq!(json["owned_near_steps"], 6);
    }

    #[test]
    fn the_median_of_none_is_none() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(&[4.0, 1.0]), Some(2.5));
    }
}
