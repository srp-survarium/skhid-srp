//! Text fields: what they show, how they scroll, and typing in them.
//! Offsets count UTF-16 units, as the fields do.
use super::*;
use crate::{desktop::Clipboard, events::TextControlCode};

impl Scene<'_> {
    pub fn text(&self, label: Label) -> Reply<String> {
        self.field(label, |field| field.shown_text().to_owned())
    }

    fn field<T>(&self, label: Label, read: impl FnOnce(&crate::ui::text::Field) -> T) -> Reply<T> {
        self.0.with_field(label.0.0, read).ok_or(Fault::Target)
    }

    /// A centred paragraph nobody can select, for a text the art has no
    /// field for.
    pub fn paragraph(
        &self,
        parent: Item,
        name: &str,
        face: Face,
        width: f64,
        height: Height,
    ) -> Reply<Label> {
        let label = self.adopt(parent, self.0.new_visual("TextField", &[])?, name)?;
        self.0.paragraph_text(label.0, face, width, height)?;
        Ok(Label(label))
    }

    /// A hint of what the field is for, slanted and in its own colour.
    pub fn set_hint(&self, label: Label, text: &str, rgb: u32) -> Reply<()> {
        self.0.hint_text(label.0.0, text, rgb)
    }

    /// The runs one after the other, each in its colour, in place of the
    /// label's text.
    pub fn write_runs(&self, label: Label, runs: &[(&str, u32)]) -> Reply<()> {
        self.0.set_runs(label.0.0, runs)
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

    /// From the top of the first line's letters down to the line they stand
    /// on.
    pub fn ascent(&self, label: Label) -> Reply<f64> {
        self.0.ascent(label.0.0)
    }

    /// The lines shown.
    pub fn lines(&self, label: Label) -> Reply<Lines> {
        self.0.text_lines(label.0.0).ok_or(Fault::Target)
    }

    /// Shows the text from this line on, or its end.
    pub fn scroll_to(&self, label: Label, first: usize) -> Reply<()> {
        self.0.scroll_text(label.0.0, first).map(drop)
    }

    /// The player may type up to this many letters here.
    pub fn accept_typing(&self, label: Label, max: usize) -> Reply<()> {
        self.0.open_text(label.0.0, max)
    }

    /// Stars in place of the letters. A masked text cannot be copied.
    pub fn mask(&self, label: Label, masked: bool) -> Reply<()> {
        self.0.mask_text(label.0.0, masked)
    }

    /// The label that shows the caret and the selection. Typing goes
    /// where the screen sends it.
    pub fn focus(&self, label: Option<Label>) {
        self.0.input.show_caret(label.map(|label| label.0.0));
    }

    pub fn type_text(&self, label: Label, text: &str) -> Reply<Edited> {
        self.0.insert_text(label.0.0, text)
    }

    pub fn edit(
        &self,
        label: Label,
        command: TextControlCode,
        clipboard: &Clipboard,
    ) -> Reply<Edited> {
        self.0.command_text(label.0.0, command, clipboard)
    }

    pub fn selection(&self, label: Label) -> Reply<Selection> {
        self.field(label, crate::ui::text::Field::selection)
    }

    pub fn select(&self, label: Label, selection: Selection) -> Reply<()> {
        self.0.select_text(label.0.0, selection)
    }

    pub fn length(&self, label: Label) -> Reply<usize> {
        self.0.text_length(label.0.0).ok_or(Fault::Target)
    }

    /// The gap between letters nearest to a point of the window.
    pub fn caret_at(&self, label: Label, at: Point) -> Reply<usize> {
        let (x, y) = self.0.local_point(label.0.0, at.x, at.y);
        self.field(label, |field| field.char_at(&self.0.art.fonts, x, y))
    }
}
