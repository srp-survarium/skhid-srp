//! A stage of the commander pass (`commander.rs`): Research's guards of the team's units (`unit_guards.rs`), which the
//! team's UnitGuards read (`TeamOrders::guards`). After the plan and the answers: the guards are the bots those leave.

use super::super::unit_guards::{self, GuardInput, Guards, Homes};
use super::super::{Place, Vec3, plays};
use super::CommanderPass;
use super::research_plan::home_of;

impl CommanderPass<'_> {
    /// The team's guards; none in another mode, before the units' spots are made, with no home for either side, or with
    /// UnitGuard's `guard` off.
    pub(super) fn stage_unit_guards(&mut self) {
        let Self { team, now, view, tactics, tuning, memo, .. } = *self;
        let guards = match (view.research.as_ref(), memo.unit_spots(), plays::unit_guard::guard_tuning(tuning)) {
            (Some(shown), Some(spots), Some(guard)) => {
                let stations: Vec<Vec3> = spots.units().iter().map(|unit| unit.station).collect();
                let knowledge = &self.teams[usize::from(team)].knowledge;
                let orders = &knowledge.orders;
                let sent: Vec<Place> = orders.answers.sent().map(|(_, place)| place).collect();
                let mut living: usize = 0;
                let mut side = None;
                let mut free: Vec<(Place, Vec3)> = Vec::new();
                let mut guarding: Vec<(Place, u8)> = Vec::new();
                for bot in self.bots.iter().flatten().filter(|b| b.team == team && b.life.entered.is_some()) {
                    side = side.or(bot.side);
                    // Living, and a bot to the plays (the bench's stand-in is a human to them: no guard of the team's).
                    let Some(me) = view.place(bot.place).filter(|p| p.alive && p.bot) else { continue };
                    living += 1;
                    let playing = bot.playing.assignment.as_ref().map(|a| (a.kind, a.target));
                    match playing {
                        Some((plays::PlayKind::UnitGuard, plays::TargetRef::Unit(unit))) => guarding.push((bot.place, unit)),
                        Some((plays::PlayKind::Contest, _)) => continue,
                        _ => {}
                    }
                    if !sent.contains(&bot.place) && !bot.playing.running.as_ref().is_some_and(plays::Running::on_stand) {
                        free.push((bot.place, me.feet));
                    }
                }
                let planned: usize = (0..shown.units.len()).map(|unit| orders.research.slots(unit) as usize).sum();
                let map = &tactics.world.map;
                let theirs = side.and_then(|ours| map.spawns.iter().map(|spawn| spawn.team).find(|&team| team != ours));
                match (home_of(map, side), home_of(map, theirs)) {
                    (Some(ours), Some(theirs)) => unit_guards::guards(&GuardInput {
                        units: knowledge.units.units(),
                        stations: &stations,
                        homes: Homes { ours, theirs },
                        free: &free,
                        guarding: &guarding,
                        spare: living.saturating_sub(planned + sent.len()),
                        tuning: guard,
                    }),
                    _ => Guards::default(),
                }
            }
            _ => Guards::default(),
        };
        let orders = &mut self.teams[usize::from(team)].knowledge.orders;
        if orders.guards != guards {
            log::debug!("commander: team {team} guards {:?} at {now} ms", guards.posted().collect::<Vec<_>>());
        }
        orders.guards = guards;
    }
}
