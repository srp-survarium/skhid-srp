//! What a native screen does to a text field, each as one operation. The
//! converted movies' properties by name use the same functions below.
use super::*;

/// The letters of a text the art has no field for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Face {
    pub family: &'static str,
    pub size: f64,
    pub rgb: u32,
    pub bold: bool,
}

/// How tall a paragraph's box is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Height {
    Fixed(f64),
    /// As tall as its text.
    Text,
}

/// The lines a field shows, from 0, and the first line it can start at
/// when scrolled to the end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Lines {
    pub first: usize,
    pub last: usize,
    pub end: usize,
}

impl View {
    /// Shows a text that is not the field's own: a hint of what to type,
    /// slanted and in its own colour. The next text is in the field's.
    pub(in crate::ui) fn hint_text(&self, id: Id, text: &str, rgb: u32) -> Reply<()> {
        self.set_plain_text(id, "".into())?;
        self.set_plain_text(id, text.into())?;
        self.format_text(
            id,
            |len| 0..len,
            |style| {
                style.italic = Some(true);
                style.color = Color::from_rgb(rgb, 255);
            },
        )
    }

    /// Makes a field one the player types in.
    pub(in crate::ui) fn open_text(&self, id: Id, max: usize) -> Reply<()> {
        self.limit_text(id, Some(max))?;
        self.edit_field(id, |field| {
            field.editable = true;
            field.selectable = true;
            field.layout.take();
        })
    }

    /// Makes an empty field a centred paragraph nobody can select.
    pub(in crate::ui) fn paragraph_text(
        &self,
        id: Id,
        face: Face,
        width: f64,
        height: Height,
    ) -> Reply<()> {
        self.size_text(id, true, width)?;
        if let Height::Fixed(height) = height {
            self.size_text(id, false, height)?;
        }
        self.edit_field(id, |field| {
            field.wrap = true;
            field.multiline = true;
            field.selectable = false;
            if height == Height::Text {
                field.horizontal = Alignment::Left;
            }
        })?;
        self.style_text(id, |style| {
            style.id = None;
            style.family = Some(face.family.into());
            style.size = face.size;
            style.color = Color::from_rgb(face.rgb, 255);
            style.bold = Some(face.bold);
            style.align = TextAlign::Center;
        })
    }

    /// The width and height of the letters.
    pub(in crate::ui) fn text_extent(&self, id: Id) -> Option<(f64, f64)> {
        self.with_field(id, |field| {
            let lines = field.lines(&self.art.fonts);
            (lines.width, lines.height)
        })
    }

    pub(in crate::ui) fn text_lines(&self, id: Id) -> Option<Lines> {
        self.with_field(id, |field| {
            let lines = field.lines(&self.art.fonts);
            Lines {
                first: lines.first(field),
                last: lines.bottom(field),
                end: lines.max_first,
            }
        })
    }

    /// The letters of the field, in UTF-16 units as the selection counts.
    pub(in crate::ui) fn text_length(&self, id: Id) -> Option<usize> {
        self.with_field(id, |field| field.content.len)
    }
}
