//! The row of the present goal: its line, its pin, and the clock that is shown with it.

use std::time::Duration;

use mission::{Language, Name, Spot, Whereabouts};

use super::line::{Line, Pin, Search};
use super::thing::alarmed;
use super::{Moment, filled_in, things, whole_seconds};
use crate::run::Sight;

/// The goal as a panel shows it. The panel counts its clock down by itself, so what is kept is when the clock runs out,
/// and the panel is told anew only when that moment changes.
#[derive(Clone, PartialEq)]
pub(super) struct ShownGoal {
    /// The task's number in the mission.
    task: usize,
    pin: Pin,
    search: Option<Search>,
    text: String,
    clock_ends: Option<Duration>,
}

impl ShownGoal {
    /// None while the story has no goal.
    pub fn of(language: Option<Language>, moment: Moment) -> Option<ShownGoal> {
        let (mission, state) = (moment.run.mission(), moment.run.state());
        let goal = mission.goal_in(&state.stage)?;
        let objective = &goal.objective;
        // After the end nothing runs down any more.
        let clock = goal.timer.as_ref().filter(|_| state.end.is_none());
        let pin = alarmed(pin(goal.marker.as_ref(), moment), moment);
        let search = if pin == Pin::Nowhere { search(objective, goal.marker.as_ref(), moment) } else { None };
        Some(ShownGoal {
            task: mission.objectives.range(..objective).count(),
            pin,
            search,
            text: filled_in(&mission.objectives[objective].goal, language, moment),
            clock_ends: clock.and_then(|clock| state.clock_ends(clock)),
        })
    }
}

/// How the goal's thing is looked for: one that is its task's, or that the goal points at. None for one whose place is
/// known or that is in somebody's hands, and for a hidden one of whose place its task tells nothing.
fn search(objective: &Name, marker: Option<&Whereabouts>, moment: Moment) -> Option<Search> {
    let marked = match marker {
        Some(Whereabouts::At(Spot::Thing(name))) => Some(name),
        _ => None,
    };
    let has_hint = moment.run.mission().objectives[objective].text.is_some();
    let sought = things::lying(moment).filter(|thing| thing.task == Some(objective) || Some(thing.name) == marked);
    let ways = sought.filter_map(|thing| match thing.sight {
        Sight::Area(_) => Some(Search::Circle),
        Sight::Hidden if has_hint => Some(Search::Hint),
        Sight::Hidden | Sight::Exact | Sight::Unsaid => None,
    });
    // A circle says more than a hint.
    ways.min_by_key(|&way| way != Search::Circle)
}

/// The line that shows this goal at `now`, or that there is none.
pub(super) fn goal_line(goal: Option<&ShownGoal>, now: Duration) -> String {
    let line = goal.map_or(Line::NoGoal, |goal| Line::Goal {
        task: goal.task,
        left: goal.clock_ends.map(|ends| whole_seconds(ends.saturating_sub(now))),
        pin: goal.pin,
        search: goal.search,
        text: goal.text.clone(),
    });
    line.to_string()
}

fn pin(marker: Option<&Whereabouts>, moment: Moment) -> Pin {
    match marker {
        Some(Whereabouts::At(spot)) => pin_at(spot, moment),
        Some(Whereabouts::NearestHuman) | None => Pin::Nowhere,
    }
}

/// A thing's pin follows whoever carries it. Where it lies it is not pinned while it is hidden or to be searched for.
fn thing_pin(name: &Name, moment: Moment) -> Pin {
    let is_secret = matches!(moment.run.sight(name), Sight::Area(_) | Sight::Hidden);
    if let Some(find) = moment.run.mission().finds.get(name) {
        let is_unfound = moment.run.finds().any(|(found, _, is_found)| found == name && !is_found);
        let at = moment.run.mission().map.points[find.place()].position;
        return if !is_secret && is_unfound { Pin::At(at) } else { Pin::Nowhere };
    }
    let thing = moment.things.get(name).copied().unwrap_or_default();
    let lies = thing.lies().filter(|_| !is_secret).map(Pin::At);
    lies.or_else(|| thing.carrier().map(Pin::On)).unwrap_or(Pin::Nowhere)
}

/// Where the pin of this stands now.
pub(super) fn pin_at(spot: &Spot, moment: Moment) -> Pin {
    let map = &moment.run.mission().map;
    let point = |point| Pin::At(map.points[point].position);
    match spot {
        Spot::Point(name) => point(name),
        Spot::Crate(name) => point(&map.crates[name]),
        Spot::Character(name) => {
            let place = moment.around.place_of(name);
            place.map_or(Pin::Nowhere, Pin::On)
        }
        Spot::Thing(name) => thing_pin(name, moment),
        Spot::Door(name) => point(&moment.run.mission().doors[name].at),
    }
}
