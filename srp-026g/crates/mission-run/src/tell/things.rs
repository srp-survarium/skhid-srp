//! Where the things are that the maps and the world tell of: a pin on one whose place is known, a circle where one is
//! to be searched for. A thing that names its task is told of only while that task is open.

use mission::map::Position;
use mission::{Metres, Name, Spot};

use super::Moment;
use super::line::Line;
use crate::carried::ThingAt;
use crate::run::{Sight, Task};

/// A thing that lies where it can be found, and how it is shown.
struct Lying<'a> {
    name: &'a Name,
    at: Position,
    sight: Sight,
}

/// The carried things that lie on the ground, and the stashes, documents and keys that nobody has found.
fn lying(moment: Moment) -> impl Iterator<Item = Lying> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let is_open = move |task: Option<&Name>| task.is_none_or(|task| state.tasks.get(task) == Some(&Task::Open));
    let carried = mission.carried.iter().filter_map(move |(name, thing)| {
        let ThingAt::Ground(at) = moment.things.get(name).copied()? else { return None };
        is_open(thing.task.as_ref()).then_some((name, at))
    });
    let finds = moment.run.finds().filter(move |(_, find, is_found)| {
        !is_found && is_open(find.named().and_then(|named| named.task.as_ref()))
    });
    let finds = finds.map(move |(name, find, _)| (name, mission.map.points[find.place()].position));
    carried.chain(finds).map(move |(name, at)| Lying { name, at, sight: moment.run.sight(name) })
}

/// The places of the things whose place is known, but for those that are among `pinned` already.
pub(super) fn known<'a>(moment: Moment<'a>, pinned: &[&Spot]) -> impl Iterator<Item = Position> {
    let pinned: Vec<Name> = pinned
        .iter()
        .filter_map(|spot| match spot {
            Spot::Thing(name) => Some(name.clone()),
            Spot::Point(_) | Spot::Crate(_) | Spot::Character(_) => None,
        })
        .collect();
    let exact = lying(moment).filter(|thing| thing.sight == Sight::Exact);
    exact.filter(move |thing| !pinned.contains(thing.name)).map(|thing| thing.at)
}

/// The line that shows the circles as they are now.
pub(super) fn circles_line(moment: Moment) -> String {
    let circles = lying(moment).filter_map(|thing| match thing.sight {
        Sight::Area(radius) => Some((moment.run.mission().middle_of_circle(thing.name, thing.at, radius), radius)),
        Sight::Exact | Sight::Hidden | Sight::Unsaid => None,
    });
    Line::Circles(circles.collect::<Vec<(Position, Metres)>>()).to_string()
}

/// What a panel that knows of no circle shows.
pub(super) fn no_circles() -> String {
    Line::Circles(Vec::new()).to_string()
}
