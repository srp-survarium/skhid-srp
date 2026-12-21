//! A stage of the commander pass (`commander.rs`): Research's answers to the attacks on the team's units
//! (`unit_answers.rs`), which the team's Contests read (`TeamOrders::answers`). After the plan (`research_plan`): a bot on
//! a unit's stand, the plan's capturer, is no answerer.

use super::super::unit_answers::{self, AnswerInput, Answers};
use super::super::view::team_of;
use super::super::{Vec3, plays};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The team's answers; none in another mode or before the units' spots are made.
    pub(super) fn stage_unit_answers(&mut self) {
        let Self { side, slot, now, view, tuning, memo, .. } = *self;
        let answers = match (view.research.as_ref(), memo.unit_spots()) {
            (Some(_), Some(spots)) => {
                let stations: Vec<Vec3> = spots.units().iter().map(|unit| unit.station).collect();
                let team_bots = self.bots.iter().flatten().filter(|b| b.side == side && b.life.entered.is_some());
                let mut free: Vec<(super::super::Place, Vec3)> = Vec::new();
                let mut answering: Vec<(super::super::Place, u8)> = Vec::new();
                for bot in team_bots {
                    // Living, and a bot to the plays (the bench's stand-in is a human to them: no answer of the team's).
                    let Some(me) = view.place(bot.place).filter(|p| p.alive && p.bot) else { continue };
                    if let Some(a) = bot.playing.assignment.as_ref()
                        && a.kind == plays::PlayKind::Contest
                        && let plays::TargetRef::Unit(unit) = a.target
                    {
                        answering.push((bot.place, unit));
                    }
                    if !bot.playing.running.as_ref().is_some_and(plays::Running::on_stand) {
                        free.push((bot.place, me.feet));
                    }
                }
                unit_answers::answers(&AnswerInput {
                    team: team_of(side),
                    units: self.sides.side(slot).knowledge.units.units(),
                    stations: &stations,
                    free: &free,
                    answering: &answering,
                    now,
                    tuning: plays::contest::answer_tuning(tuning),
                })
            }
            _ => Answers::default(),
        };
        let orders = &mut self.sides.side_mut(slot).knowledge.orders;
        if orders.answers != answers {
            log::debug!("commander: {side} answers {:?} at {now} ms", answers.sent().collect::<Vec<_>>());
        }
        orders.answers = answers;
    }
}
