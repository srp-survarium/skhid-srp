//! The values a control can hold: a choice of a closed set, a place in a
//! list the game sent, a slider's step.
#![forbid(unsafe_code)]
use ui_model::{Fault, Reply};

/// A closed set the game numbers from 0.
pub(super) trait Closed: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn number(self) -> u32;

    fn numbered(number: u32) -> Reply<Self> {
        Self::ALL
            .get(number as usize)
            .copied()
            .ok_or(Fault::Argument)
    }
}

macro_rules! closed {
    ($($(#[$about:meta])* $name:ident { $($(#[$one:meta])* $case:ident),+ $(,)? })+) => {$(
        $(#[$about])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub(in crate::native::main_menu) enum $name { $($(#[$one])* $case),+ }

        impl $crate::native::main_menu::scale::Closed for $name {
            const ALL: &'static [Self] = &[$(Self::$case),+];
            fn number(self) -> u32 {
                self as u32
            }
        }
    )+};
}
pub(super) use closed;

/// A choice's place in a list whose choices the game sends.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Place(pub u32);

impl Place {
    pub fn of(choice: impl Closed) -> Self {
        Self(choice.number())
    }

    pub fn is(self, choice: impl Closed) -> bool {
        self == Self::of(choice)
    }
}

/// A slider's value, counted in the smallest part of its unit that the
/// setting keeps: a hundredth, a tenth, a whole degree.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Steps(pub i32);

/// Where a slider can stand. A drag and an arrow key land on multiples of
/// `drag`, a typed number on multiples of `typed`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Scale {
    least: Steps,
    most: Steps,
    parts: u16,
    drag: u16,
    typed: u16,
}

/// Halves go up, as the movie rounded.
fn round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

impl Scale {
    pub fn new(least: Steps, most: Steps, parts: u16, drag: u16, typed: u16) -> Reply<Self> {
        if least > most || parts == 0 || drag == 0 || typed == 0 {
            return Err(Fault::Argument);
        }
        Ok(Self {
            least,
            most,
            parts,
            drag,
            typed,
        })
    }

    pub fn least(self) -> f64 {
        self.units(self.least)
    }

    pub fn most(self) -> f64 {
        self.units(self.most)
    }

    pub fn units(self, steps: Steps) -> f64 {
        f64::from(steps.0) / f64::from(self.parts)
    }

    pub fn hold(self, steps: Steps) -> Steps {
        steps.clamp(self.least, self.most)
    }

    /// The part nearest to a value that did not come from this slider.
    pub fn nearest(self, units: f64) -> Steps {
        self.hold(Steps(round(units * f64::from(self.parts))))
    }

    pub fn dragged(self, units: f64) -> Steps {
        self.multiple(units, self.drag)
    }

    pub fn typed(self, units: f64) -> Steps {
        self.multiple(units, self.typed)
    }

    fn multiple(self, units: f64, of: u16) -> Steps {
        let held = units.clamp(self.least(), self.most());
        let every = f64::from(of) / f64::from(self.parts);
        self.hold(Steps(round(held / every) * i32::from(of)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_stands_only_inside_its_range() {
        // The mouse sensitivity: 0.01 to 10 in hundredths, dragged by 0.05.
        let mouse = Scale::new(Steps(1), Steps(1000), 100, 5, 1).unwrap();
        assert_eq!(mouse.dragged(1.38), Steps(140));
        assert_eq!(mouse.typed(1.38), Steps(138));
        assert_eq!(mouse.dragged(0.), Steps(1));
        assert_eq!(mouse.dragged(99.), Steps(1000));
        assert_eq!(mouse.typed(f64::INFINITY), Steps(1000));
        assert_eq!(mouse.hold(Steps(-4)), Steps(1));
        assert_eq!((mouse.least(), mouse.most()), (0.01, 10.));
        assert_eq!(mouse.nearest(0.560_000_002), Steps(56));
        // The sight distance has a sign. The movie's rounding takes -0.5 up.
        let sight = Scale::new(Steps(-20), Steps(50), 1, 1, 1).unwrap();
        assert_eq!(sight.dragged(-7.5), Steps(-7));
        assert_eq!(sight.units(Steps(-7)), -7.);
    }

    #[test]
    fn a_scale_without_room_or_steps_is_refused() {
        let scale = |least, most, drag| Scale::new(Steps(least), Steps(most), 100, drag, 1);
        assert!(scale(5, 5, 1).is_ok());
        assert_eq!(scale(6, 5, 1), Err(Fault::Argument));
        assert_eq!(scale(0, 5, 0), Err(Fault::Argument));
    }
}
