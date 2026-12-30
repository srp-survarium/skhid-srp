//! A line cut to the room it has.
use super::*;

impl Scene<'_> {
    /// Writes the text, or as many of its first letters as fit with two dots
    /// after them. One letter always stays.
    pub fn set_text_within(&self, label: Label, text: &str, room: f64) -> Reply<()> {
        self.set_text(label, text)?;
        for (end, _) in text
            .char_indices()
            .skip(1)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            if self.text_size(label)?.0 <= room {
                break;
            }
            self.set_text(label, &format!("{}..", &text[..end]))?;
        }
        Ok(())
    }
}
