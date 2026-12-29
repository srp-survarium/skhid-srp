//! Where things are on a screen of a given size.
#![forbid(unsafe_code)]

/// The screen, and the HUD's own unit on it: a pixel at 1920 x 1080.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::native::hud) struct Metrics {
    /// In pixels.
    pub screen: (f64, f64),
    /// Pixels a HUD unit.
    pub scale: f64,
}

impl Metrics {
    /// Wider screens than this keep the height's scale.
    const WIDEST: f64 = 1.85;

    pub fn of((width, height): (u32, u32)) -> Self {
        let screen = (f64::from(width), f64::from(height));
        let scale = if screen.0 / screen.1 < Self::WIDEST {
            screen.0 / 1920.
        } else {
            screen.1 / 1080.
        };
        Self { screen, scale }
    }

    /// The screen in HUD units.
    pub fn units(self) -> (f64, f64) {
        (self.screen.0 / self.scale, self.screen.1 / self.scale)
    }

    /// The same cut to whole units, as some of the movie's places are.
    pub fn whole_units(self) -> (f64, f64) {
        let (width, height) = self.units();
        (width.trunc(), height.trunc())
    }
}

/// Along one axis: from the start, the middle or the end of the room, and
/// so many units further right or down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::native::hud) enum Align {
    Start(f64),
    Centre(f64),
    End(f64),
}

impl Align {
    fn place(self, room: f64, size: f64) -> f64 {
        match self {
            Self::Start(offset) => offset,
            Self::Centre(offset) => room / 2. - size / 2. + offset,
            Self::End(offset) => room - size + offset,
        }
    }
}

/// How a slot hangs on the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::native::hud) enum Hang {
    /// The whole screen from its top left corner. The part places itself.
    Screen,
    /// By its measured box, hidden children counted. Placed again when the
    /// screen changes and at `Frame::reflow`, not when the box changes.
    Box { across: Align, down: Align },
    /// As `Box`, by a size the part tells: it draws further than the box it
    /// hangs by.
    Sized {
        across: Align,
        down: Align,
        size: (f64, f64),
    },
    /// On the middle of the screen's middle pixel, drawn in screen pixels.
    MiddlePixel,
    /// The row of kits over the bottom edge.
    KitRow,
    /// A picture of 1280 x 720 over the whole screen.
    Painting,
}

/// A slot's place in its layer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pose {
    pub at: (f64, f64),
    pub scale: (f64, f64),
}

impl Hang {
    /// `room` is the screen in the unit of the slot's layer.
    pub(super) fn pose(self, metrics: Metrics, room: (f64, f64), size: (f64, f64)) -> Pose {
        let whole = metrics.whole_units();
        let plain = |at| Pose {
            at,
            scale: (1., 1.),
        };
        match self {
            Self::Screen => plain((0., 0.)),
            Self::Box { across, down } => {
                plain((across.place(room.0, size.0), down.place(room.1, size.1)))
            }
            Self::Sized { across, down, size } => {
                Self::Box { across, down }.pose(metrics, room, size)
            }
            Self::MiddlePixel => {
                let middle = |pixels: f64| ((pixels / 2.).trunc() + 0.5) / metrics.scale;
                Pose {
                    at: (middle(metrics.screen.0), middle(metrics.screen.1)),
                    scale: (1. / metrics.scale, 1. / metrics.scale),
                }
            }
            Self::KitRow => plain(((whole.0 - 594.) / 2., whole.1 - 120.)),
            Self::Painting => Pose {
                at: (0., 0.),
                scale: (
                    whole.0 / 1280. * metrics.scale,
                    whole.1 / 720. * metrics.scale,
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_screen_keeps_the_heights_scale() {
        for (size, scale, units) in [
            ((1920, 1080), 1., (1920., 1080.)),
            ((1280, 720), 2. / 3., (1920., 1080.)),
            ((1024, 768), 1024. / 1920., (1920., 1440.)),
            ((2560, 1080), 1., (2560., 1080.)),
            ((3840, 2160), 2., (1920., 1080.)),
        ] {
            let metrics = Metrics::of(size);
            assert_eq!(metrics.scale, scale, "{size:?}");
            let (width, height) = metrics.units();
            assert!((width - units.0).abs() < 1e-9 && (height - units.1).abs() < 1e-9);
        }
    }

    #[test]
    fn a_box_hangs_from_the_edge_it_names() {
        let metrics = Metrics::of((2560, 1080));
        let at = |hang: Hang| hang.pose(metrics, metrics.units(), (200., 80.)).at;
        let boxed = |across, down| at(Hang::Box { across, down });
        assert_eq!(boxed(Align::Start(78.), Align::Start(36.)), (78., 36.));
        assert_eq!(boxed(Align::Centre(-40.), Align::Centre(0.)), (1140., 500.));
        assert_eq!(boxed(Align::End(-26.), Align::End(-51.)), (2334., 949.));
        assert_eq!(at(Hang::KitRow), (983., 960.));
    }

    #[test]
    fn the_crosshair_stands_on_the_middle_of_a_pixel() {
        for size in [(1920, 1080), (1280, 720), (1366, 768), (3440, 1440)] {
            let metrics = Metrics::of(size);
            let pose = Hang::MiddlePixel.pose(metrics, metrics.units(), (0., 0.));
            let pixel = pose.at.0 * metrics.scale;
            assert!((pixel - (f64::from(size.0 / 2) + 0.5)).abs() < 1e-9);
            assert!((pose.scale.0 * metrics.scale - 1.).abs() < 1e-9);
        }
    }
}
