//! Where the circle lies that shows a thing as an area: its middle is drawn aside from the thing, so that the circle's
//! middle is not where to look.

use std::collections::BTreeMap;

use crate::map::Position;
use crate::{Drawn, Metres, Name};

/// From the thing to the middle of its circle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Aside {
    /// Degrees from north, towards east.
    bearing: u16,
    /// Per cent of the circle's radius.
    share: u8,
}

/// No closer to the thing than so many per cent of the radius, and no farther, so that the thing is well inside.
const SHARES: std::ops::RangeInclusive<u8> = 20..=70;

pub(super) fn draw<'a>(
    things: impl Iterator<Item = &'a Name>,
    below: &mut dyn FnMut(i64) -> i64,
) -> BTreeMap<Name, Aside> {
    let aside = |below: &mut dyn FnMut(i64) -> i64| {
        let bearing = u16::try_from(below(360)).expect("a number from 0 up to the one asked with");
        let spread = i64::from(SHARES.end() - SHARES.start());
        let share = u8::try_from(below(spread + 1)).expect("a number from 0 up to the one asked with");
        Aside { bearing, share: SHARES.start() + share }
    };
    things.map(|thing| (thing.clone(), aside(below))).collect()
}

impl Drawn {
    /// The middle of the circle of this radius that shows `thing`, which is at `at`. One that nothing was drawn for has
    /// its middle on it.
    pub fn middle_of_circle(&self, thing: &Name, at: Position, radius: Metres) -> Position {
        let Aside { bearing, share } = self.circles.get(thing).copied().unwrap_or_default();
        let away = radius.0 * f64::from(share) / 100.0;
        let bearing = f64::from(bearing).to_radians();
        Position { x: at.x + away * bearing.sin(), y: at.y, z: at.z + away * bearing.cos() }
    }
}
