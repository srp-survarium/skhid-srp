//! Where the things are that the maps and the world tell of: a pin on one whose place is known, a circle where one is
//! to be searched for. A thing that names its task is told of only while that task is open.

use mission::map::Position;
use mission::{Language, Name, Spot, Text};

use super::line::{Line, SearchCircle};
use super::{Moment, filled_in};
use crate::run::{Sight, Task};

/// A thing that lies where it can be found, and how it is shown.
pub(super) struct Lying<'a> {
    pub name: &'a Name,
    /// The task whose thing it is.
    pub task: Option<&'a Name>,
    title: Option<&'a Text>,
    at: Position,
    pub sight: Sight,
}

/// The carried things that lie on the ground, and the stashes, documents and keys that nobody has found.
pub(super) fn lying(moment: Moment) -> impl Iterator<Item = Lying> {
    let (mission, state) = (moment.run.mission(), moment.run.state());
    let is_open = move |task: Option<&Name>| task.is_none_or(|task| state.tasks.get(task) == Some(&Task::Open));
    let carried = mission.carried.iter().filter_map(move |(name, thing)| {
        let at = moment.things.get(name)?.to_take()?;
        is_open(thing.task.as_ref()).then_some((name, thing.task.as_ref(), thing.title.as_ref(), at))
    });
    let finds = moment.run.finds().filter(move |(_, find, is_found)| {
        !is_found && is_open(find.named().and_then(|named| named.task.as_ref()))
    });
    let finds = finds.map(move |(name, find, _)| {
        let named = find.named();
        let task = named.and_then(|named| named.task.as_ref());
        let title = named.map(|named| &named.title);
        (name, task, title, mission.map.points[find.place()].position)
    });
    carried
        .chain(finds)
        .map(move |(name, task, title, at)| Lying { name, task, title, at, sight: moment.run.sight(name) })
}

/// The places of the things whose place is known, but for those that are among `pinned` already.
pub(super) fn known<'a>(moment: Moment<'a>, pinned: &[&Spot]) -> impl Iterator<Item = Position> {
    let pinned: Vec<Name> = pinned
        .iter()
        .filter_map(|spot| match spot {
            Spot::Thing(name) => Some(name.clone()),
            Spot::Point(_) | Spot::Crate(_) | Spot::Character(_) | Spot::Door(_) => None,
        })
        .collect();
    let exact = lying(moment).filter(|thing| thing.sight == Sight::Exact);
    exact.filter(move |thing| !pinned.contains(thing.name)).map(|thing| thing.at)
}

/// The line that shows the circles as they are now, for a player of this language.
pub(super) fn circles_line(language: Option<Language>, moment: Moment) -> String {
    let circles = lying(moment).filter_map(|thing| match thing.sight {
        Sight::Area(radius) => Some(SearchCircle {
            at: moment.run.mission().middle_of_circle(thing.name, thing.at, radius),
            radius,
            label: thing.title.map(|title| filled_in(title, language, moment)).unwrap_or_default(),
        }),
        Sight::Exact | Sight::Hidden | Sight::Unsaid => None,
    });
    Line::Circles(circles.collect()).to_string()
}

/// What a panel that knows of no circle shows.
pub(super) fn no_circles() -> String {
    Line::Circles(Vec::new()).to_string()
}
