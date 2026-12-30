//! A label kept to one line, its letters made smaller to fit.
use super::*;

impl Scene<'_> {
    /// No line break at a blank or at the edge of the box from now on.
    pub fn one_line(&self, label: Label) -> Reply<()> {
        self.0.one_line(label.0.0)
    }

    /// The size the label writes in.
    pub fn letter_size(&self, label: Label) -> Reply<f64> {
        self.0.letter_size(label.0.0)
    }

    /// Another size for the text it shows. The next text has the label's own.
    pub fn resize_letters(&self, label: Label, size: f64) -> Reply<()> {
        self.0.resize_letters(label.0.0, size)
    }
}
