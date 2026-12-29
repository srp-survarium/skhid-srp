//! The pointer among a screen's own targets. The screen says what is under
//! it (`Scene::pick`); this says what that means: which target it left and
//! which it entered, and which one a press and a release clicked.
#![forbid(unsafe_code)]
use crate::ui::Point;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place<T> {
    Outside,
    At(Point, Option<T>),
}

/// The left button, held since it went down on this target or on none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Press<T>(Option<T>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pointer<T> {
    place: Place<T>,
    press: Option<Press<T>>,
    /// The last single click, which another soon after makes double.
    clicked: Option<(T, Duration)>,
}

/// The target the pointer left and the one it entered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Crossing<T> {
    pub left: Option<T>,
    pub entered: Option<T>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Click<T> {
    pub on: T,
    /// The second of two on the same target within half a second.
    pub double: bool,
}

impl<T> Default for Pointer<T> {
    fn default() -> Self {
        Self {
            place: Place::Outside,
            press: None,
            clicked: None,
        }
    }
}

impl<T: Copy + PartialEq> Pointer<T> {
    const DOUBLE: Duration = Duration::from_millis(500);

    /// Where it is, `None` outside the window.
    pub fn at(&self) -> Option<Point> {
        match self.place {
            Place::Outside => None,
            Place::At(at, _) => Some(at),
        }
    }

    pub fn over(&self) -> Option<T> {
        match self.place {
            Place::Outside => None,
            Place::At(_, over) => over,
        }
    }

    pub fn held(&self) -> bool {
        self.press.is_some()
    }

    /// It moved, or the picture did under it.
    pub fn move_to(&mut self, at: Point, over: Option<T>) -> Crossing<T> {
        self.cross(Place::At(at, over))
    }

    pub fn leave(&mut self) -> Crossing<T> {
        self.cross(Place::Outside)
    }

    fn cross(&mut self, place: Place<T>) -> Crossing<T> {
        let left = self.over();
        self.place = place;
        let entered = self.over();
        if left == entered {
            Crossing {
                left: None,
                entered: None,
            }
        } else {
            Crossing { left, entered }
        }
    }

    pub fn press(&mut self) {
        self.press = Some(Press(self.over()));
    }

    /// A click is a press and a release on the same target.
    pub fn release(&mut self, now: Duration) -> Option<Click<T>> {
        let Press(on) = self.press.take()?;
        let on = on.filter(|&on| self.over() == Some(on))?;
        let double = self
            .clicked
            .is_some_and(|(last, at)| last == on && now.saturating_sub(at) < Self::DOUBLE);
        self.clicked = (!double).then_some((on, now));
        Some(Click { on, double })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Point = Point { x: 1., y: 2. };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_crossing_names_both_sides_once() {
        let mut pointer = Pointer::default();
        let entered = pointer.move_to(AT, Some('a'));
        assert_eq!((entered.left, entered.entered), (None, Some('a')));
        let still = pointer.move_to(AT, Some('a'));
        assert_eq!((still.left, still.entered), (None, None));
        let crossed = pointer.move_to(AT, Some('b'));
        assert_eq!((crossed.left, crossed.entered), (Some('a'), Some('b')));
        let gone = pointer.leave();
        assert_eq!((gone.left, gone.entered), (Some('b'), None));
        assert_eq!(pointer.at(), None);
    }

    #[test]
    fn only_a_release_where_it_was_pressed_clicks() {
        let mut pointer = Pointer::default();
        pointer.move_to(AT, Some('a'));
        pointer.press();
        assert!(pointer.held());
        pointer.move_to(AT, Some('b'));
        assert_eq!(pointer.release(ms(0)), None);
        assert!(!pointer.held());
        assert_eq!(pointer.release(ms(0)), None);
        pointer.move_to(AT, None);
        pointer.press();
        assert_eq!(pointer.release(ms(0)), None);
    }

    #[test]
    fn the_second_click_soon_after_is_double_and_the_third_is_not() {
        let mut pointer = Pointer::default();
        pointer.move_to(AT, Some('a'));
        let mut click = |at| {
            pointer.press();
            pointer.release(ms(at)).unwrap().double
        };
        assert_eq!(
            [0, 499, 600, 1100].map(&mut click),
            [false, true, false, false]
        );
    }
}
