//! Where things stand: a movie's scale in the window, places by anchors,
//! and the parts of a box whose size changes. All of it is data a part
//! holds and applies when the window or a size has changed.
#![forbid(unsafe_code)]
#![allow(dead_code, reason = "the screens in work take their pieces from here")]
use crate::ui::{Item, Scene};
use ui_model::Reply;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Size {
    pub width: f64,
    pub height: f64,
}

impl From<(f64, f64)> for Size {
    fn from((width, height): (f64, f64)) -> Self {
        Self { width, height }
    }
}

/// How large a movie draws itself. They are all made for 1920 x 1080.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fit {
    /// The lobby and the HUD: by the width up to an aspect of 1.85, by the
    /// height above it.
    Screen,
    /// The Esc menu, the replay's controls, the cursor, and the lobby's tips
    /// and dragged icon: as `Screen`, but never below their own size.
    Enlarged,
    /// Sign-in: by the height alone, cut to hundredths.
    Height,
}

impl Fit {
    const MADE_FOR: Size = Size {
        width: 1920.,
        height: 1080.,
    };

    pub fn scale(self, window: Size) -> f64 {
        let Size { width, height } = window;
        let screen = if width / height < 1.85 {
            width / Self::MADE_FOR.width
        } else {
            height / Self::MADE_FOR.height
        };
        match self {
            Self::Screen => screen,
            Self::Enlarged => screen.max(1.),
            Self::Height => (height / Self::MADE_FOR.height / 0.01).trunc() * 0.01,
        }
    }
}

/// The window as a movie sees it: its scale, and the size in the movie's
/// own units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Room {
    pub scale: f64,
    pub size: Size,
}

impl Room {
    pub fn new(fit: Fit, window: Size) -> Self {
        let scale = fit.scale(window);
        Self {
            scale,
            size: Size {
                width: window.width / scale,
                height: window.height / scale,
            },
        }
    }

    /// The scale is not applied: a screen puts it on its root.
    pub fn of(scene: &Scene<'_>, fit: Fit) -> Self {
        let (width, height) = scene.window_size();
        Self::new(
            fit,
            Size {
                width: width.into(),
                height: height.into(),
            },
        )
    }
}

/// Along one axis: from the start, the middle or the end of the room, and
/// so many units further right or down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Align {
    Start(f64),
    Centre(f64),
    End(f64),
}

impl Align {
    pub fn place(self, room: f64, size: f64) -> f64 {
        match self {
            Self::Start(offset) => offset,
            Self::Centre(offset) => room / 2. - size / 2. + offset,
            Self::End(offset) => room - size + offset,
        }
    }
}

/// Where a part of a movie stands in the window or in a box, by what it
/// covers with its hidden children. `None` leaves that axis as it is.
///
/// The old layout kept offsets as whole numbers: one worked out from the
/// window's height is cut before it goes in here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Anchor {
    pub across: Option<Align>,
    pub down: Option<Align>,
}

impl Anchor {
    pub const fn new(across: Align, down: Align) -> Self {
        Self {
            across: Some(across),
            down: Some(down),
        }
    }

    /// Again after a resize, and after the part's own size has changed.
    pub fn apply(self, scene: &Scene<'_>, part: impl Into<Item>, room: Size) -> Reply<()> {
        let part = part.into();
        let size = Size::from(scene.size(part));
        if let Some(align) = self.across {
            scene.place_x(part, align.place(room.width, size.width))?;
        }
        if let Some(align) = self.down {
            scene.place_y(part, align.place(room.height, size.height))?;
        }
        Ok(())
    }
}

/// How a box takes a new size, which says what its parts have to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Resizing {
    /// It is scaled by this much from its art, and its parts are scaled
    /// back: CLIK's `counterScale`.
    Scaled(f64),
    /// It keeps its scale and moves its parts: CLIK's `reflow`.
    Reflowed,
}

/// Along one axis, the art's distances of a part to both edges of its box,
/// in the box's own units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Margins {
    pub start: f64,
    pub end: f64,
}

impl Margins {
    pub fn new(place: f64, size: f64, room: f64) -> Self {
        Self {
            start: place,
            end: room - (place + size),
        }
    }

    /// What they leave of a room.
    pub fn between(self, room: f64) -> f64 {
        room - self.start - self.end
    }
}

/// Along one axis, the edges of a box a part keeps its distance to. A
/// control's label is held by its `Skin`; this is for anything else in a
/// box.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Held {
    Start(f64),
    End(f64),
    /// Stretched between the two.
    Both(Margins),
    Centre,
}

/// What a part of a box has to become along one axis. `None` stays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Fitted {
    pub place: Option<f64>,
    /// In the units outside the box's scale. A text's box takes it as it
    /// is, since its letters are scaled back, and art times `Resizing::back`.
    pub size: Option<f64>,
}

impl Resizing {
    /// The scale a part gets, on top of its own in the art.
    pub fn back(self) -> f64 {
        match self {
            Self::Scaled(scale) => 1. / scale,
            Self::Reflowed => 1.,
        }
    }
}

impl Held {
    pub fn to_end(place: f64, size: f64, room: f64) -> Self {
        Self::End(Margins::new(place, size, room).end)
    }

    pub fn to_both(place: f64, size: f64, room: f64) -> Self {
        Self::Both(Margins::new(place, size, room))
    }

    /// `size` is what the part covers now, after it was scaled back.
    pub fn fit(self, room: f64, size: f64, resizing: Resizing) -> Fitted {
        let back = resizing.back();
        let scaled = matches!(resizing, Resizing::Scaled(_));
        let place = match self {
            Self::Start(start) | Self::Both(Margins { start, .. }) => {
                scaled.then_some(start * back)
            }
            Self::End(end) if scaled => Some((room - end) * back - size),
            Self::End(end) => Some(room - size - end),
            Self::Centre => Some(room * 0.5 * back - size * 0.5),
        };
        let size = match self {
            Self::Both(margins) => Some(margins.between(room)),
            _ => None,
        };
        Fitted { place, size }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    #[test]
    fn each_movie_keeps_its_rule_at_the_aspects_and_sizes_players_have() {
        for (window, screen, enlarged, height) in [
            (size(1920., 1080.), 1., 1., 1.),
            (size(1280., 720.), 2. / 3., 1., 0.66),
            (size(3840., 2160.), 2., 2., 2.),
            (size(2560., 1080.), 1., 1., 1.),
            (size(3440., 1440.), 4. / 3., 4. / 3., 1.33),
            // Taller than 16:9: by the width.
            (size(1280., 1024.), 2. / 3., 1., 0.9400000000000001),
            // At the aspect itself: by the height.
            (size(1998., 1080.), 1., 1., 1.),
            (size(1997., 1080.), 1997. / 1920., 1997. / 1920., 1.),
        ] {
            assert_eq!(Fit::Screen.scale(window), screen, "{window:?}");
            assert_eq!(Fit::Enlarged.scale(window), enlarged, "{window:?}");
            assert_eq!(Fit::Height.scale(window), height, "{window:?}");
        }
        let room = Room::new(Fit::Screen, size(3440., 1440.));
        assert_eq!(room.size, size(3440. / (4. / 3.), 1440. / (4. / 3.)));
    }

    #[test]
    fn anchors_measure_the_part_from_the_edge_they_name() {
        assert_eq!(Align::Start(78.).place(1920., 300.), 78.);
        assert_eq!(Align::Centre(-40.).place(1920., 300.), 770.);
        assert_eq!(Align::End(-56.).place(1920., 300.), 1564.);
    }

    /// A 200 wide button's text, 10 from the left and 20 from the right,
    /// when the button becomes 300 wide.
    #[test]
    fn a_held_part_keeps_its_margins_in_both_kinds_of_box() {
        let text = Held::to_both(10., 170., 200.);
        assert_eq!(
            text,
            Held::Both(Margins {
                start: 10.,
                end: 20.
            })
        );
        let scaled = Resizing::Scaled(1.5);
        assert_eq!(
            text.fit(300., 170., scaled),
            Fitted {
                place: Some(10. * (1. / 1.5)),
                size: Some(270.)
            }
        );
        assert_eq!(
            text.fit(300., 170., Resizing::Reflowed),
            Fitted {
                place: None,
                size: Some(270.)
            }
        );
        let arrow = Held::to_end(170., 20., 200.);
        assert_eq!(arrow, Held::End(10.));
        assert_eq!(arrow.fit(300., 20., Resizing::Reflowed).place, Some(270.));
        assert_eq!(
            arrow.fit(300., 20. / 1.5, scaled).place,
            Some(290. * (1. / 1.5) - 20. / 1.5)
        );
        assert_eq!(
            Held::Centre.fit(300., 20., Resizing::Reflowed),
            Fitted {
                place: Some(140.),
                size: None
            }
        );
    }
}
