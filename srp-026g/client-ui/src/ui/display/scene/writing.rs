//! A field fitted to its text, and the look of the text it is given.
use super::*;

impl Scene<'_> {
    /// The width of the letters, not of the field's box.
    pub fn text_width(&self, label: Label) -> Reply<f64> {
        self.0.text_width(label.0.0)
    }

    /// From the top of the first line's letters down to the line they stand
    /// on.
    pub fn ascent(&self, label: Label) -> Reply<f64> {
        self.0.ascent(label.0.0)
    }

    /// Widens or cuts the field's box. The letters keep their size.
    pub fn set_field_width(&self, label: Label, width: f64) -> Reply<()> {
        self.0.set_field_extent(label.0.0, true, width)
    }

    /// Text written from now on looks as the art's own does, whose style
    /// can differ from the field's.
    pub fn keep_look(&self, label: Label) -> Reply<()> {
        self.0.keep_shown_style(label.0.0)
    }
}
