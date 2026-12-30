//! A field kept to one line, its letters made smaller to fit.
use super::*;

impl View {
    pub(in crate::ui) fn one_line(&self, id: Id) -> Reply<()> {
        self.edit_field(id, |field| {
            field.multiline = false;
            field.wrap = false;
            field.layout.take();
        })
    }

    pub(in crate::ui) fn letter_size(&self, id: Id) -> Reply<f64> {
        self.with_field(id, |field| field.style.size)
            .ok_or(Fault::Target)
    }

    /// The text already shown, not what is written later.
    pub(in crate::ui) fn resize_letters(&self, id: Id, size: f64) -> Reply<()> {
        self.edit_field(id, |field| {
            for span in &mut field.content.spans {
                span.style.size = size;
            }
            field.layout.take();
        })
    }
}
