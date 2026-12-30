//! Fills of a canvas that are more than one colour, and the rectangle.
use super::*;
use geometry::gradient_box;
use graphics::{Gradient, gradient_stop};

/// A colour of a gradient, at 0 (its start) to 255 (its end).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Stop {
    pub at: f64,
    pub rgb: u32,
    pub alpha: f64,
}

impl From<Area> for Rect {
    fn from(area: Area) -> Self {
        Self {
            x: area.x,
            y: area.y,
            width: area.width,
            height: area.height,
        }
    }
}

impl Pen<'_> {
    pub fn rect(&mut self, area: Area) {
        self.0.rectangle(area.into(), 0., 0.);
    }

    /// Colours from the middle of the box to the ellipse in it. Outside of
    /// that the last one goes on.
    pub fn fill_outward(&mut self, area: Area, stops: &[Stop]) {
        self.gradient(Gradient::Radial, area, 0., stops);
    }

    /// Colours from the top edge of the box to its bottom one.
    pub fn fill_down(&mut self, area: Area, stops: &[Stop]) {
        self.gradient(Gradient::Linear, area, std::f64::consts::PI / 2., stops);
    }

    fn gradient(&mut self, gradient: Gradient, area: Area, turn: f64, stops: &[Stop]) {
        let stops = stops
            .iter()
            .map(|stop| gradient_stop(stop.at, stop.rgb as i32, stop.alpha))
            .collect();
        self.0
            .begin_gradient(gradient, gradient_box(area.into(), turn), stops);
    }
}
