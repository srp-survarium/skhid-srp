//! The letters of the art's texts, for one the screen makes itself or writes
//! anew.
use super::*;
use crate::ui::text::Letters;

impl Scene<'_> {
    /// How a label of the art writes. The label itself may go after.
    pub fn letters(&self, like: Label) -> Reply<Letters> {
        self.0.letters(like.0.0)
    }

    /// An empty line that grows to the right with its text.
    pub fn caption(&self, parent: impl Into<Item>, letters: &Letters, name: &str) -> Reply<Label> {
        let caption = self.adopt(parent.into(), self.0.new_visual("TextField", &[])?, name)?;
        self.0.write_like(caption.0, letters)?;
        Ok(Label(caption))
    }

    /// Text written from now on looks as the art's own does, whose style
    /// can differ from the field's.
    pub fn keep_look(&self, label: Label) -> Reply<()> {
        self.0.keep_shown_style(label.0.0)
    }

    /// These letters in place of the label's own: for the text it shows and
    /// for all it is given later.
    pub fn write_in(&self, label: Label, letters: &Letters) -> Reply<()> {
        self.0.write_in(label.0.0, letters)
    }

    /// Whether this is another text than the label had.
    pub fn rewrite(&self, label: Label, text: &str) -> Reply<bool> {
        let same = self
            .0
            .with_field(label.0.0, |field| field.shown_text() == text);
        if same.ok_or(Fault::Target)? {
            return Ok(false);
        }
        self.set_text(label, text).map(|()| true)
    }
}
