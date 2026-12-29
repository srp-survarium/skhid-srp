//! A text of several colours.
use super::*;

impl Scene<'_> {
    /// The runs one after the other, each in its colour, in place of the
    /// label's text.
    pub fn write_runs(&self, label: Label, runs: &[(&str, u32)]) -> Reply<()> {
        self.0.set_runs(label.0.0, runs)
    }
}
