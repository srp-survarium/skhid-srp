//! The room a text takes.
use super::*;

impl Scene<'_> {
    pub fn set_field_height(&self, label: Label, height: f64) -> Reply<()> {
        self.0.set_field_extent(label.0.0, false, height)
    }

    /// The field takes the room of its text from now on, from its left
    /// edge.
    pub fn fit_from_left(&self, label: Label) -> Reply<()> {
        self.0.fit_text_from_left(label.0.0)
    }

    /// The width of the field one line would take, written as this label
    /// writes but in another size.
    pub fn line_room(&self, label: Label, size: f64, text: &str) -> Reply<f64> {
        self.0.line_room(label.0.0, size, text)
    }

    /// The width and height of the letters.
    pub fn text_size(&self, label: Label) -> Reply<(f64, f64)> {
        self.0.text_extent(label.0.0).ok_or(Fault::Target)
    }
}
