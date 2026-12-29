//! The charge of a held key: how much of the hold's time is gone, then a
//! flash when the hold does its work. The game has the time and the key and
//! tells the share, so nothing here counts either.
#![forbid(unsafe_code)]
use super::Charge;
use crate::ui::{Canvas, Item, Scene};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::num::NonZeroU8;
use ui_model::Reply;

/// A charge as one place draws it, on a quick cell or round the crosshair.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(in crate::native::hud) enum Fill {
    #[default]
    None,
    /// Thousandths, 1 to 999.
    Filling(u16),
    /// The movie's frames left of it.
    Flash(NonZeroU8),
}

impl Fill {
    const FLASH: NonZeroU8 = NonZeroU8::new(12).unwrap();
    /// How strong the least charge is, and what is not filled yet.
    pub const DIM: f64 = 0.3;

    /// The game told of a charge here (`Charge::on`). A flash goes on when
    /// it tells of none.
    pub fn told(self, charge: Charge) -> Self {
        match (charge, self) {
            (Charge::Filling { permille, .. }, _) => Self::Filling(permille),
            (Charge::Fired { .. }, _) => Self::Flash(Self::FLASH),
            (Charge::None, Self::Flash(left)) => Self::Flash(left),
            (Charge::None, Self::None | Self::Filling(_)) => Self::None,
        }
    }

    /// A frame of the movie passed.
    pub fn frame(self) -> Self {
        match self {
            Self::Flash(left) => NonZeroU8::new(left.get() - 1).map_or(Self::None, Self::Flash),
            still => still,
        }
    }

    /// `None` when there is nothing to draw.
    pub fn look(self) -> Option<Look> {
        match self {
            Self::None => None,
            Self::Filling(permille) => {
                let part = f64::from(permille) / 1000.;
                Some(Look {
                    part,
                    strength: Self::DIM + (1. - Self::DIM) * part,
                    rest: Self::DIM,
                    rgb: 0x079DD5,
                })
            }
            Self::Flash(left) => {
                let strength = f64::from(left.get()) / f64::from(Self::FLASH.get());
                Some(Look {
                    part: 1.,
                    strength,
                    rest: strength * Self::DIM,
                    rgb: 0x9CD8EE,
                })
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::native::hud) struct Look {
    /// How much is filled, 0 to 1.
    pub part: f64,
    /// The alpha of what is filled.
    pub strength: f64,
    /// The alpha of the whole outline under it.
    pub rest: f64,
    pub rgb: u32,
}

/// The charge round the crosshair: a ring that fills clockwise from its top.
pub(super) struct Ring {
    canvas: Canvas,
    fill: Fill,
}

impl Ring {
    const RADIUS: f64 = 15.;
    /// Lines in a full ring.
    const STEPS: f64 = 48.;

    pub fn new(scene: &Scene<'_>, slot: Item) -> Reply<Self> {
        Ok(Self {
            canvas: scene.canvas(slot, "charge")?,
            fill: Fill::None,
        })
    }

    pub fn tell(&mut self, scene: &Scene<'_>, charge: Charge) -> Reply<()> {
        self.turn(scene, self.fill.told(charge))
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.turn(scene, self.fill.frame())
    }

    fn turn(&mut self, scene: &Scene<'_>, next: Fill) -> Reply<()> {
        if next == self.fill {
            return Ok(());
        }
        self.fill = next;
        scene.draw(self.canvas, |pen| {
            let Some(look) = next.look() else {
                return;
            };
            pen.stroke(2., look.rgb, look.rest);
            pen.circle(0., 0., Self::RADIUS);
            pen.stroke(2., look.rgb, look.strength);
            let steps = (look.part * Self::STEPS).ceil() as u32;
            pen.move_to(0., -Self::RADIUS);
            for step in 1..=steps {
                let gone = TAU * look.part * f64::from(step) / f64::from(steps);
                let angle = -FRAC_PI_2 + gone;
                pen.line_to(Self::RADIUS * angle.cos(), Self::RADIUS * angle.sin());
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Spot;
    use super::*;

    const AT: Spot = Spot::Crosshair;

    #[test]
    fn a_flash_runs_out_alone_and_a_new_press_takes_its_place() {
        let press = |permille| Charge::Filling { at: AT, permille };
        let fired = Charge::Fired { at: AT };
        let filling = Fill::None.told(press(1));
        assert_eq!(filling, Fill::Filling(1));
        assert_eq!(filling.frame(), filling, "the game alone fills it");
        assert_eq!(filling.told(Charge::None), Fill::None);
        let flash = filling.told(press(999)).told(fired);
        let mut fading = flash.told(Charge::None);
        assert_eq!(fading, flash);
        for _ in 0..11 {
            fading = fading.frame();
            assert!(matches!(fading, Fill::Flash(_)));
        }
        assert_eq!(
            fading.told(fired),
            flash,
            "another starts from the full one"
        );
        assert_eq!(fading.frame(), Fill::None);
        assert_eq!(flash.told(press(40)), Fill::Filling(40));
        assert_eq!(Fill::None.frame().told(Charge::None), Fill::None);
    }

    #[test]
    fn it_fills_from_dim_to_full_and_flashes_out() {
        assert_eq!(Fill::None.look(), None);
        let look = |fill: Fill| fill.look().unwrap();
        assert!((look(Fill::Filling(500)).strength - 0.65).abs() < 1e-12);
        let last = look(Fill::Flash(NonZeroU8::MIN));
        assert!((last.strength - 1. / 12.).abs() < 1e-12 && last.part == 1.);
    }
}
