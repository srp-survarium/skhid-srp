//! Text of several lines: a column made in code, a size of its own for a
//! text, and what a line takes.
use super::*;

impl View {
    /// Gives a new field these letters in a column this wide, its lines
    /// centred.
    pub(in crate::ui) fn write_column(&self, id: Id, letters: &Letters, width: f64) -> Reply<()> {
        self.write_like(id, letters)?;
        self.edit_field(id, |field| {
            field.style.align = TextAlign::Center;
            field.multiline = true;
            field.wrap = true;
        })?;
        self.set_field_extent(id, true, width)
    }

    /// Another text in the field's own style but for its size, which later
    /// ones keep.
    pub(in crate::ui) fn write_sized(&self, id: Id, size: f64, text: &str) -> Reply<()> {
        self.edit_field(id, |field| {
            field.style.size = size;
            // The same text again would keep its letters as they are.
            field.set_content(Content::default());
        })?;
        self.set_plain_text(id, text.into())
    }

    /// The height of the text over the number of its lines.
    pub(in crate::ui) fn line_height(&self, id: Id) -> Reply<f64> {
        self.with_field(id, |field| {
            let layout = field.lines(&self.art.fonts);
            layout.height / layout.lines.len() as f64
        })
        .ok_or(Fault::Target)
    }
}
