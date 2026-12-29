//! The rectangle of a canvas.
use super::*;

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
}
