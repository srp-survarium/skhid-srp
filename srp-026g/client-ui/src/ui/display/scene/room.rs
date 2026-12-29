//! The room a text takes.
use super::*;

impl Scene<'_> {
    /// The field takes the room of its text from now on, from its left
    /// edge.
    pub fn fit_from_left(&self, label: Label) -> Reply<()> {
        self.0.fit_text_from_left(label.0.0)
    }
}
