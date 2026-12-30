//! The letters of the art's fields, for a text made in code.
use super::*;

/// How one of the art's fields writes: font, size and colour, not its
/// place or its width.
#[derive(Clone)]
pub(crate) struct Letters {
    style: Style,
    embed: bool,
}

impl Letters {
    pub fn sized(mut self, size: f64) -> Self {
        self.style.size = size;
        self
    }

    pub fn coloured(mut self, rgb: u32) -> Self {
        self.style.color = Color::from_rgb(rgb, 255);
        self
    }

    /// Each line in the middle of the longest.
    pub fn centred(mut self) -> Self {
        self.style.align = TextAlign::Center;
        self
    }

    /// So much room between two lines.
    pub fn spaced(mut self, leading: f64) -> Self {
        self.style.leading = leading;
        self
    }
}

impl View {
    /// A field's first letter, or how it would write one while it is empty.
    pub(in crate::ui) fn letters(&self, id: Id) -> Reply<Letters> {
        self.with_field(id, |field| {
            let first = field.content.spans.iter().find(|s| s.range.contains(&0));
            let style = first.map_or(&field.style, |span| &span.style);
            // By the font's name: the text may need letters the art's own
            // cut of the font does not have.
            let (family, bold, italic) = self.art.fonts.family(style);
            Letters {
                style: Style {
                    id: None,
                    family: Some(family),
                    bold: Some(bold),
                    italic: Some(italic),
                    align: TextAlign::Left,
                    ..style.clone()
                },
                embed: field.embed,
            }
        })
        .ok_or(Fault::Target)
    }

    /// Gives a new field these letters, and as much room as its text takes.
    pub(in crate::ui) fn write_like(&self, id: Id, letters: &Letters) -> Reply<()> {
        self.edit_field(id, |field| {
            field.style = letters.style.clone();
            field.embed = letters.embed;
            field.selectable = false;
            field.horizontal = Alignment::Left;
            field.layout.take();
        })
    }

    /// Changes the letters of a field and leaves it its box.
    pub(in crate::ui) fn write_in(&self, id: Id, letters: &Letters) -> Reply<()> {
        self.edit_field(id, |field| {
            field.style = letters.style.clone();
            field.embed = letters.embed;
            let text = field.content.text.clone();
            field.set_content(Content::plain(text, &letters.style));
        })
    }
}
