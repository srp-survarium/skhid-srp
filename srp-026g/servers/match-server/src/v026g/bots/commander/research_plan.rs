//! A stage of the commander pass (`commander.rs`): Research's team plan over the units (`research_plan.rs`), which the
//! team's Captures read (`TeamOrders::research`).

use super::super::research_plan::{self, PlanInput, ResearchPlan, Station};
use super::super::unit_spots::{Ground, UnitSpot};
use super::super::{Vec3, plays};
use super::CommanderPass;

/// A unit's station for the plan: shut where every stand is under zones on all match.
fn station_of(unit: &UnitSpot) -> Station {
    if unit.stands.iter().any(|stand| !matches!(stand.ground, Ground::Priced { .. })) {
        Station::Open(unit.station)
    } else {
        Station::Shut(unit.station)
    }
}

/// The middle of `side`'s spawns on the ground: what every player knows of a map. None with no side or no spawn.
fn home_of(map: &mapdata::project::MapData, side: Option<i32>) -> Option<Vec3> {
    let side = side?;
    let spawns: Vec<Vec3> = map.spawns.iter().filter(|spawn| spawn.team == side).map(|spawn| spawn.position).collect();
    let n = spawns.len() as f32;
    (n > 0.0).then(|| Vec3::new(spawns.iter().map(|at| at.x).sum::<f32>() / n, 0.0, spawns.iter().map(|at| at.z).sum::<f32>() / n))
}

impl CommanderPass<'_> {
    /// Research's team plan over the units; none in another mode, before the units' spots are made, or with Capture's
    /// `plan` off.
    pub(super) fn stage_research_plan(&mut self) {
        let Self { team, view, tactics, tuning, research_units, memo, .. } = *self;
        let (Some(params), Some(shown)) = (research_units, view.research.as_ref()) else {
            return;
        };
        let plan = match (memo.unit_spots(), plays::capture::plan_tuning(tuning)) {
            (Some(spots), Some(capture)) => {
                let stations: Vec<Station> = spots.units().iter().map(station_of).collect();
                // The team's living bots (the bench's stand-in is a human to the plays).
                #[cfg(test)]
                let bench_human = self.bench_human;
                #[cfg(not(test))]
                let bench_human: Option<super::super::Place> = None;
                let team_bots: Vec<&super::super::Bot> = self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && b.life.entered.is_some() && bench_human != Some(b.place))
                    .collect();
                let bots: Vec<Vec3> =
                    team_bots.iter().filter_map(|b| view.place(b.place).filter(|p| p.alive)).map(|p| p.feet).collect();
                let side = team_bots.iter().find_map(|b| b.side);
                match home_of(&tactics.world.map, side) {
                    Some(home) => research_plan::plan(&PlanInput {
                        params,
                        shown,
                        team,
                        stations: &stations,
                        bots: &bots,
                        enemies: &self.known_enemies(team),
                        home,
                        time_left_s: view.time_left_s,
                        near_m: capture.near_m,
                        two_inside: capture.two_inside,
                    }),
                    None => ResearchPlan::default(),
                }
            }
            _ => ResearchPlan::default(),
        };
        let orders = &mut self.teams[usize::from(team)].knowledge.orders;
        if orders.research != plan {
            log::debug!(
                "commander: team {team} research plan {:?} (expected {:.2} points) at {} ms",
                (0..shown.units.len()).map(|unit| plan.slots(unit)).collect::<Vec<_>>(),
                plan.value(),
                view.clock
            );
        }
        orders.research = plan;
    }
}
