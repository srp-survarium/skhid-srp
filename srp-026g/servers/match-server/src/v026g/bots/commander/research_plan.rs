//! A stage of the commander pass (`commander.rs`): Research's team plan over the units (`research_plan.rs`), which the
//! team's Captures read (`TeamOrders::research`).

use super::super::plays::capture::{ErrandMap, Payer, priced_stand_of};
use super::super::research_plan::{self, PlanInput, ResearchPlan, Station};
use super::super::unit_spots::Ground;
use super::super::view::UnitsShown;
use super::super::zone_cost::Budget;
use super::super::{Vec3, plays};
use super::CommanderPass;

/// The units' stations for the plan: a unit whose stands are all under zones on all match is shut unless one of `payers`
/// (the team's living bots) bears its zone errand now (`plays::capture::priced_stand_of`, Capture's own test).
fn stations_of(map: &ErrandMap, shown: &UnitsShown, payers: &[Payer]) -> Vec<Station> {
    let Some(spots) = map.memo.unit_spots() else {
        return Vec::new();
    };
    spots
        .units()
        .iter()
        .enumerate()
        .map(|(index, unit)| {
            let free = unit.stands.iter().any(|stand| !matches!(stand.ground, Ground::Priced { .. }));
            if free || payers.iter().any(|payer| priced_stand_of(map, shown, index, unit, payer, 0).is_some()) {
                Station::Open(unit.station)
            } else {
                Station::Shut(unit.station)
            }
        })
        .collect()
}

/// The middle of `side`'s spawns on the ground: what every player knows of a map. None with no side or no spawn.
pub(super) fn home_of(map: &mapdata::project::MapData, side: Option<i32>) -> Option<Vec3> {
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
            (Some(_), Some(capture)) => {
                // The team's living bots.
                let team_bots: Vec<&super::super::Bot> =
                    self.bots.iter().flatten().filter(|b| b.team == team && b.life.entered.is_some()).collect();
                // The bench's stand-in is a human to the plays: no Capture of the plan's.
                #[cfg(test)]
                let team_bots: Vec<&super::super::Bot> =
                    team_bots.into_iter().filter(|b| self.bench_human != Some(b.place)).collect();
                let living: Vec<_> =
                    team_bots.iter().filter_map(|b| view.place(b.place).filter(|p| p.alive).map(|p| (b, p))).collect();
                let bots: Vec<Vec3> = living.iter().map(|(_, p)| p.feet).collect();
                let payers: Vec<Payer> = living
                    .iter()
                    .map(|(b, p)| Payer {
                        team,
                        side: b.side,
                        budget: Budget::of_bot(p.health, b.features.stock.pools, &b.features.crossing.armour),
                        armour: &b.features.crossing.armour,
                    })
                    .collect();
                let stations = stations_of(&ErrandMap { tactics, memo, tuning }, shown, &payers);
                let humans_inside = if capture.humans { research_plan::humans_inside(view, team) } else { Vec::new() };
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
                        humans_inside: &humans_inside,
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
