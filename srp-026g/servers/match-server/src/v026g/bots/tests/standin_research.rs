//! The stand-in's Research (mode 5), as the game runs its rule (`research_rule`, exe patch 53's `rn_rule`;
//! `docs/notes/research_mode.md`, "The exe"): every 50 ms tick the rule's tick with each living body's feet, team and
//! capsule (half its height: 0.9 m standing, 0.55 m crouched), every place entered at the start (the bench's players join
//! with the match: the rule's event 8), and at each kill of an enemy the rule's invader kill. The game counts each award in
//! the statistics: a capture's and a neutralisation's share of the 100 award points in hundredths (events 6 and 18), an
//! invader's kill by ones (event 10); the scores shown are the teams' points.
//!
//! Nothing the bots read comes from here but what the HUD shows ([`UnitsShown::of_state`], as the server makes it from a
//! world's rule).

use mapdata::Vec3;
use research_rule::{self as rr, AwardKind, Awards, Params, State, Team};

use crate::v026g::bots::view::UnitsShown;

/// Half a crouched capsule's height, m (a standing one's is the rule's `half_height`).
pub(crate) const HALF_CROUCHED_M: f32 = 0.55;

/// One place's awards so far, as the statistics count them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaceAwards {
    /// Its share of the captures, hundredths of the award (event 6).
    pub(crate) capture: u32,
    /// Its share of the neutralisations, hundredths (event 18).
    pub(crate) neutralise: u32,
    /// Enemies it killed inside a unit their team did not own (event 10).
    pub(crate) kill_invader: u32,
}

/// One body as the rule's tick reads it: alive, in the world, of a team.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Living {
    pub(crate) team: u8,
    pub(crate) feet: Vec3,
    pub(crate) crouched: bool,
}

/// The match's rule.
#[derive(Clone, Debug)]
pub(crate) struct ResearchRule {
    params: Params,
    state: State,
    awards: Vec<PlaceAwards>,
    /// When a team's points reached the goal, match ms (the match ends 3 s on).
    reached_ms: Option<u32>,
}

impl ResearchRule {
    /// The rule of a match of `places` players with the map's `params`, every place entered.
    pub(crate) fn new(params: &Params, places: usize) -> Self {
        let mut state = State::ZERO;
        rr::reset(&mut state, params);
        for place in 0..places.min(rr::PLAYERS) {
            rr::entered(&mut state, rr::Place::new(place as u8).expect("below PLAYERS"));
        }
        Self { params: *params, state, awards: vec![PlaceAwards::default(); places], reached_ms: None }
    }

    /// One tick at match ms `time`, `dt` ms after the last: `bodies` by place, `None` for one dead.
    pub(crate) fn tick(&mut self, bodies: impl Iterator<Item = Option<Living>>, time: u32, dt: u32) {
        let mut players = [None; rr::PLAYERS];
        for (slot, body) in players.iter_mut().zip(bodies) {
            *slot = body.and_then(|body| {
                Some(rr::Body {
                    team: Team::from_raw(u32::from(body.team))?,
                    feet: body.feet.to_array(),
                    half_height: if body.crouched { HALF_CROUCHED_M } else { self.params.half_height },
                })
            });
        }
        let mut awards = Awards::new();
        rr::tick(&mut self.state, &self.params, &players, dt, time, &mut awards);
        for award in awards.as_slice() {
            self.count(award);
        }
        if self.reached_ms.is_none() && self.state.end.get().is_some() {
            self.reached_ms = Some(time);
        }
    }

    /// `killer` of `killer_team` killed `victim` of `victim_team`: the invader's kill when the victim was inside a unit
    /// his team did not own.
    pub(crate) fn kill(&mut self, killer: usize, victim: usize, killer_team: u8, victim_team: u8) {
        let places = rr::Place::new(killer as u8).zip(rr::Place::new(victim as u8));
        let teams = Team::from_raw(u32::from(killer_team)).zip(Team::from_raw(u32::from(victim_team)));
        if let (Some((killer, victim)), Some((killer_team, victim_team))) = (places, teams)
            && let Some(award) = rr::kill(&self.state, killer, victim, killer_team, victim_team)
        {
            self.count(&award);
        }
    }

    fn count(&mut self, award: &rr::Award) {
        let Some(place) = self.awards.get_mut(award.player.index()) else {
            return;
        };
        match award.kind {
            AwardKind::Capture => place.capture += award.amount,
            AwardKind::Neutralise => place.neutralise += award.amount,
            AwardKind::KillInvader => place.kill_invader += award.amount,
        }
    }

    /// The scores the HUD shows, whole points.
    pub(crate) fn scores(&self) -> [u32; 2] {
        self.state.score.map(u32::from)
    }

    /// What the HUD shows of the units: the bots' world facts.
    pub(crate) fn shown(&self) -> UnitsShown {
        UnitsShown::of_state(&self.state, &self.params)
    }

    /// The awards of `place`.
    pub(crate) fn awards(&self, place: usize) -> PlaceAwards {
        self.awards.get(place).copied().unwrap_or_default()
    }

    /// When a team reached the goal, match ms.
    pub(crate) fn reached_ms(&self) -> Option<u32> {
        self.reached_ms
    }

    /// The rule's state and parameters, for the bench's tallies (which count what the game's statistics and the study
    /// count, not what a player sees).
    pub(crate) fn state(&self) -> &State {
        &self.state
    }

    pub(crate) fn params(&self) -> &Params {
        &self.params
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::view::Shown;
    use crate::v026g::bots::view::research::tests::params;

    fn standing(team: u8, x: f32) -> Option<Living> {
        Some(Living { team, feet: Vec3::new(x, 0.0, 0.0), crouched: false })
    }

    /// The units of [`params`] are 5 m round at the origin (all three on one place): one body of team 0 inside them alone
    /// for 20 s captures them, its place gets the whole award of each, the points then run, and what the HUD shows has
    /// them team 0's.
    #[test]
    fn a_body_alone_inside_captures_and_its_team_earns() {
        let mut rule = ResearchRule::new(&params(), 4);
        let mut time = 0;
        for _ in 0..(20_000 / 50 + 1) {
            time += 50;
            rule.tick([standing(0, 0.0), None, standing(1, 40.0), None].into_iter(), time, 50);
        }
        let shown = rule.shown();
        assert!(shown.units.iter().all(|unit| unit.owner == Some(0)), "{shown:?}");
        assert_eq!(rule.awards(0).capture, 3 * 100);
        assert_eq!(rule.awards(2), PlaceAwards::default());
        for _ in 0..(10_000 / 50) {
            time += 50;
            rule.tick([standing(0, 0.0), None, standing(1, 40.0), None].into_iter(), time, 50);
        }
        // Three units owned: 1750 millionths a 4 ms, 10 s = 4.375 points, shown 4.
        assert_eq!(rule.scores(), [4, 0]);
        assert_eq!(rule.reached_ms(), None);
    }

    /// A crouched body counts by its own capsule, and both teams inside show the swords; a kill of an enemy inside a unit
    /// his team does not own is the invader's kill, one of a body inside its own unit is none.
    #[test]
    fn crouched_bodies_count_and_an_invaders_death_is_awarded() {
        let mut rule = ResearchRule::new(&params(), 2);
        let crouched = Some(Living { team: 1, feet: Vec3::new(1.0, 0.0, 0.0), crouched: true });
        rule.tick([standing(0, 0.0), crouched].into_iter(), 50, 50);
        assert!(rule.shown().units.iter().all(|unit| unit.shown == Shown::Contested));
        rule.kill(0, 1, 0, 1);
        assert_eq!(rule.awards(0).kill_invader, 1);
        rule.kill(1, 1, 1, 1);
        assert_eq!(rule.awards(1).kill_invader, 0, "no award for oneself");
    }
}
