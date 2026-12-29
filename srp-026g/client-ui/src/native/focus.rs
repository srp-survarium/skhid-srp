//! Which control takes the keys, and how Tab and the arrows move it.
#![forbid(unsafe_code)]
use crate::events::PhysicalKey;
use crate::ui::{Act, Item, Scene, Stroke};

/// Where the keys go, among a screen's places for them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Focus<T> {
    /// Nowhere, after a click beside every control. Tab still enters at the
    /// first one.
    Lost,
    /// The page or the dialog itself, which has keys of its own.
    Page,
    On(T),
}

impl<T: Copy> Focus<T> {
    pub fn on(self) -> Option<T> {
        match self {
            Self::On(place) => Some(place),
            Self::Lost | Self::Page => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Step {
    Next,
    Previous,
    Toward(Arrow),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

impl Arrow {
    /// How far a way across and down the page goes ahead, and aside.
    fn split(self, dx: f64, dy: f64) -> (f64, f64) {
        match self {
            Self::Up => (-dy, dx),
            Self::Down => (dy, dx),
            Self::Left => (-dx, dy),
            Self::Right => (dx, dy),
        }
    }
}

impl Step {
    /// The step a key asks for as it goes down, and again while held.
    pub fn of(stroke: Stroke) -> Option<Self> {
        if stroke.act == Act::Up {
            return None;
        }
        Some(match stroke.key {
            PhysicalKey::Tab if stroke.shift => Self::Previous,
            PhysicalKey::Tab => Self::Next,
            PhysicalKey::ArrowUp => Self::Toward(Arrow::Up),
            PhysicalKey::ArrowDown => Self::Toward(Arrow::Down),
            PhysicalKey::ArrowLeft => Self::Toward(Arrow::Left),
            PhysicalKey::ArrowRight => Self::Toward(Arrow::Right),
            _ => return None,
        })
    }
}

/// A control the keys can go to, by the top left of its box.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Stop<T> {
    place: T,
    x: f64,
    y: f64,
}

/// The place a step leads to, among the controls that take the keys now.
/// Tab goes down the page, then across, and around at the ends. An arrow
/// goes to the nearest one that way, sideways distance counted twice, and
/// nowhere at an edge.
pub(super) fn step<T: Copy + PartialEq>(
    scene: &Scene<'_>,
    places: &[(Item, T)],
    from: Focus<T>,
    step: Step,
) -> Option<T> {
    let stops = places
        .iter()
        .map(|&(item, place)| {
            let area = scene.area_in(item, scene.window());
            Stop {
                place,
                x: area.x,
                y: area.y,
            }
        })
        .collect();
    next(stops, from.on(), step)
}

fn next<T: Copy + PartialEq>(mut stops: Vec<Stop<T>>, from: Option<T>, step: Step) -> Option<T> {
    stops.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let (first, last) = (stops.first()?.place, stops.last()?.place);
    let current = from.and_then(|from| stops.iter().position(|stop| stop.place == from));
    let Some(current) = current else {
        return Some(if step == Step::Previous { last } else { first });
    };
    let arrow = match step {
        Step::Next => return Some(stops.get(current + 1).map_or(first, |stop| stop.place)),
        Step::Previous => {
            return Some(match current.checked_sub(1) {
                Some(before) => stops[before].place,
                None => last,
            });
        }
        Step::Toward(arrow) => arrow,
    };
    let here = stops[current];
    stops
        .iter()
        .filter_map(|stop| {
            let (ahead, aside) = arrow.split(stop.x - here.x, stop.y - here.y);
            (ahead > 0.).then(|| (stop.place, ahead + 2. * aside.abs()))
        })
        // The first of two as near, as they stand on the page.
        .reduce(|best, other| if other.1 < best.1 { other } else { best })
        .map(|(place, _)| place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Vec<Stop<char>> {
        [
            ('b', 224., 730.),
            ('d', 279., 817.),
            ('a', 224., 688.),
            ('c', 276., 776.),
        ]
        .map(|(place, x, y)| Stop { place, x, y })
        .to_vec()
    }

    #[test]
    fn tab_goes_down_the_page_and_around() {
        let tab = |from, step| next(form(), from, step);
        assert_eq!(tab(Some('a'), Step::Next), Some('b'));
        assert_eq!(tab(Some('d'), Step::Next), Some('a'));
        assert_eq!(tab(Some('a'), Step::Previous), Some('d'));
        assert_eq!(tab(None, Step::Next), Some('a'));
        assert_eq!(tab(None, Step::Previous), Some('d'));
        // A control that no longer takes the keys is no place to go from.
        assert_eq!(tab(Some('x'), Step::Next), Some('a'));
        assert_eq!(next(Vec::<Stop<char>>::new(), None, Step::Next), None);
    }

    #[test]
    fn an_arrow_takes_the_nearest_that_way_and_stops_at_an_edge() {
        let arrow = |from, arrow| next(form(), Some(from), Step::Toward(arrow));
        assert_eq!(arrow('a', Arrow::Down), Some('b'));
        assert_eq!(arrow('b', Arrow::Right), Some('c'));
        assert_eq!(arrow('c', Arrow::Left), Some('b'));
        assert_eq!(arrow('a', Arrow::Up), None);
        assert_eq!(arrow('a', Arrow::Left), None);
    }
}
