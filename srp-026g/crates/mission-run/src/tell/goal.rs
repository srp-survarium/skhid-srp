//! The row of the present goal: its line, its pin, and the clock that is shown with it.

use std::time::Duration;

use mission::{Language, Name, Spot, Whereabouts};

use super::super::run::ClockTime;
use super::line::{Clock, Line, Pin};
use super::{Moment, filled_in, whole_seconds};

/// The goal as a panel shows it. The panel counts its clock down by itself, so what is kept of a clock that runs is when
/// it runs out, and the panel is told anew only when that moment changes.
#[derive(Clone, PartialEq)]
pub(super) struct ShownGoal {
    /// The task's number in the mission.
    task: usize,
    pin: Pin,
    text: String,
    clock: Option<ShownClock>,
}

#[derive(Clone, PartialEq)]
struct ShownClock {
    time: ClockTime,
    /// What is read under it while it stands; nothing where the mission says nothing.
    why: String,
}

impl ShownGoal {
    /// None while the story has no goal.
    pub fn of(language: Option<Language>, moment: Moment) -> Option<ShownGoal> {
        let (mission, state) = (moment.run.mission(), moment.run.state());
        let goal = mission.goal_in(&state.stage)?;
        let objective = &goal.objective;
        // After the end nothing runs down any more.
        let clock = goal.timer.as_ref().filter(|_| state.end.is_none());
        Some(ShownGoal {
            task: mission.objectives.range(..objective).count(),
            pin: pin(goal.marker.as_ref(), moment),
            text: filled_in(&mission.objectives[objective].goal, language, moment),
            clock: clock.and_then(|clock| shown_clock(clock, language, moment)),
        })
    }
}

fn shown_clock(clock: &Name, language: Option<Language>, moment: Moment) -> Option<ShownClock> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let time = state.clock(clock)?;
    let why = mission.clocks.get(clock).and_then(|runs| runs.why.as_ref());
    let why = why.map(|why| filled_in(why, language, moment)).unwrap_or_default();
    Some(ShownClock { time, why })
}

/// The line that shows this goal at `now`, or that there is none.
pub(super) fn goal_line(goal: Option<&ShownGoal>, now: Duration) -> String {
    let line = goal.map_or(Line::NoGoal, |goal| Line::Goal {
        task: goal.task,
        clock: goal.clock.as_ref().map(|clock| match clock.time {
            ClockTime::Runs(ends) => Clock::Runs(whole_seconds(ends.saturating_sub(now))),
            ClockTime::Stands(left) => Clock::Stands { left: whole_seconds(left), why: clock.why.clone() },
        }),
        pin: goal.pin,
        text: goal.text.clone(),
    });
    line.to_string()
}

fn pin(marker: Option<&Whereabouts>, moment: Moment) -> Pin {
    let map = &moment.run.mission().map;
    let point = |point| Pin::At(map.points[point].position);
    match marker {
        Some(Whereabouts::At(Spot::Point(name))) => point(name),
        Some(Whereabouts::At(Spot::Crate(name))) => point(&map.crates[name]),
        Some(Whereabouts::At(Spot::Character(name))) => {
            let place = moment.around.place_of(name);
            place.map_or(Pin::Nowhere, Pin::On)
        }
        Some(Whereabouts::At(Spot::Thing(name))) => {
            let thing = moment.things.get(name).copied().unwrap_or_default();
            let lies = thing.lies().map(Pin::At);
            lies.or_else(|| thing.carrier().map(Pin::On)).unwrap_or(Pin::Nowhere)
        }
        Some(Whereabouts::NearestHuman) | None => Pin::Nowhere,
    }
}
