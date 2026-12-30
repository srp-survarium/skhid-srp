//! The black over the screen between two rounds (`round.rs` says how black).
//! It lies under the interface, in screen pixels: the countdown stays over
//! it, and hiding the interface leaves it.
#![forbid(unsafe_code)]
use crate::native::hud::frame::{Frame, Slot};
use crate::ui::{Area, Canvas, Scene};
use ui_model::Reply;

pub(super) struct Black {
    plane: Canvas,
    /// How black the plane is now, 0 to 1.
    drawn: f64,
}

impl Black {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let plane = scene.canvas(frame.slot(Slot::Black), "plane")?;
        scene.show(plane, false)?;
        let black = Self { plane, drawn: 0. };
        black.fill(scene)?;
        Ok(black)
    }

    pub fn draw(&mut self, scene: &Scene<'_>, black: f64) -> Reply<()> {
        if self.drawn == black {
            return Ok(());
        }
        self.drawn = black;
        scene.fade(self.plane, black)?;
        scene.show(self.plane, black > 0.)
    }

    pub fn fill(&self, scene: &Scene<'_>) -> Reply<()> {
        let (width, height) = scene.window_size();
        scene.draw(self.plane, |pen| {
            pen.fill(0, 1.);
            pen.rect(Area {
                x: 0.,
                y: 0.,
                width: width.into(),
                height: height.into(),
            });
        })
    }
}
