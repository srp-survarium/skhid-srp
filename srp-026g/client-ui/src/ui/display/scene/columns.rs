//! Text of several lines.
use super::*;
use crate::ui::text::Letters;

impl Scene<'_> {
    /// An empty column of this width. Its lines are centred, and it grows
    /// down with its text.
    pub fn column(
        &self,
        parent: impl Into<Item>,
        letters: &Letters,
        width: f64,
        name: &str,
    ) -> Reply<Label> {
        let column = self.adopt(parent.into(), self.0.new_visual("TextField", &[])?, name)?;
        self.0.write_column(column.0, letters, width)?;
        Ok(Label(column))
    }

    /// The label's text in letters of another size.
    pub fn write_sized(&self, label: Label, size: f64, text: &str) -> Reply<()> {
        self.0.write_sized(label.0.0, size, text)
    }

    /// What one line of the label's text takes, on average.
    pub fn line_height(&self, label: Label) -> Reply<f64> {
        self.0.line_height(label.0.0)
    }
}
