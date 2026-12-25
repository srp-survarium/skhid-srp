//! The one small line under the clock about the things with lives. It stands only while something is wrong with one: a man
//! works at it, or a life is missing. The thing of the present goal's task has its count there all the time.

use mission::{Language, Name};

use super::dictionary::game_word;
use super::line::Line;
use super::{Moment, filled_in, whole_seconds};

/// The key of the game's word for a thing that a man works at, with a place for its name and one for the seconds.
pub(super) const LOSES_A_PART: &str = "st_srp_hud_thing_loses";

pub(super) fn thing_line(language: Option<Language>, moment: Moment) -> String {
    let line = if moment.run.state().end.is_some() {
        None
    } else {
        worked_at(language, moment).or_else(|| counted(language, moment))
    };
    line.unwrap_or(Line::NoThing).to_string()
}

/// Of the things at which a man works, the one that loses a life soonest.
fn worked_at(language: Option<Language>, moment: Moment) -> Option<Line<'static>> {
    let is_left = |target: &Name| moment.run.state().lives.get(target).is_some_and(|&lives| lives > 0);
    let at_work = moment.at_work.iter().filter(|(target, _)| is_left(target));
    let (target, left) = at_work.min_by_key(|&(target, left)| (left, target))?;
    let name = filled_in(&moment.run.mission().targets[target].title, language, moment);
    let words = game_word(language, LOSES_A_PART);
    let text = words.replace("%1$s", &name).replace("%2$s", &whole_seconds(*left).to_string());
    Some(Line::Thing { is_worked_at: true, text })
}

/// The count of the present goal's thing, or else of one that misses a life. One that is destroyed has none.
fn counted(language: Option<Language>, moment: Moment) -> Option<Line<'static>> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let goal = mission.goal_in(&state.stage).map(|goal| &goal.objective);
    let left = mission.targets.iter().filter_map(|(name, target)| {
        let lives = *state.lives.get(name).filter(|&&lives| lives > 0)?;
        let is_goals = goal.is_some() && target.task.as_ref() == goal;
        (is_goals || lives < target.lives).then_some((is_goals, lives, target))
    });
    // The goal's comes first, and of the others the first in the mission's order.
    let (_, lives, target) = left.min_by_key(|&(is_goals, ..)| !is_goals)?;
    let name = filled_in(&target.title, language, moment);
    let text = format!("{name}: {lives} / {}", target.lives);
    Some(Line::Thing { is_worked_at: false, text })
}
