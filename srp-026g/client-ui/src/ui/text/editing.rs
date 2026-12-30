//! Native input and editing. The clipboard capability is scoped to the
//! initiating event. A masked field never yields its selection for copy.
use super::*;
use crate::{desktop::Clipboard, events::TextControlCode as Edit};

fn allows(pattern: &str, c: char) -> bool {
    let mut chars = pattern.chars().peekable();
    let mut allow = pattern.starts_with('^');
    let mut include = true;
    while let Some(mut start) = chars.next() {
        if start == '^' {
            include = !include;
            continue;
        }
        if start == '\\' {
            start = chars.next().unwrap_or('\\');
        }
        let end = if chars.peek() == Some(&'-') {
            chars.next();
            chars.next().unwrap_or(start)
        } else {
            start
        };
        if (start..=end).contains(&c) {
            allow = include;
        }
    }
    allow
}

fn step(text: &str, offset: usize, right: bool, word: bool) -> usize {
    let mut at = 0;
    let byte = text
        .char_indices()
        .find_map(|(i, c)| {
            at += c.len_utf16();
            (at > offset).then_some(i)
        })
        .unwrap_or(text.len());
    let mut cursor = offset;
    let mut advance = |c: char| {
        if right {
            cursor += c.len_utf16();
        } else {
            cursor = cursor.saturating_sub(c.len_utf16());
        }
    };
    if right {
        let mut chars = text[byte..].chars().peekable();
        if word {
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                advance(c);
            }
            while let Some(c) = chars.next_if(|c| c.is_whitespace()) {
                advance(c);
            }
        } else if let Some(c) = chars.next() {
            advance(c);
        }
    } else {
        let mut chars = text[..byte].chars().rev().peekable();
        if word {
            while let Some(c) = chars.next_if(|c| c.is_whitespace()) {
                advance(c);
            }
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                advance(c);
            }
        } else if let Some(c) = chars.next() {
            advance(c);
        }
    }
    cursor
}

/// What a typed character or an editing command did to a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Edited {
    /// The field does not take it.
    Refused,
    /// The text stands: the caret moved, or what was typed was filtered out.
    Kept,
    Changed,
}

impl Field {
    pub(in crate::ui) fn selection(&self) -> Selection {
        self.selection
    }

    fn filter_input(&self, text: &str) -> String {
        let len = self
            .content
            .len
            .saturating_sub(self.selection.range().len());
        let mut remaining = self.max.unwrap_or(MAX_STRING).saturating_sub(len);
        let mut result = String::new();
        for c in text.chars() {
            if c == '\n' || c == '\r' {
                if !self.multiline {
                    continue;
                }
            } else if c.is_control() && c != '\t' {
                continue;
            }
            if self
                .restrict
                .as_deref()
                .is_some_and(|pattern| !allows(pattern, c))
            {
                continue;
            }
            if c.len_utf16() > remaining {
                break;
            }
            remaining -= c.len_utf16();
            result.push(c);
        }
        result
    }

    fn keep_visible(&mut self, fonts: &Fonts) {
        let layout = self.lines(fonts);
        let i = layout.line_for(self.selection.caret);
        let mut first = layout.first(self);
        if i < first {
            first = i;
        }
        if i > layout.bottom(self) {
            let last = &layout.lines[i];
            let top = last.y + last.metrics.height() - (layout.area.height - 4.).max(0.);
            first = layout.lines.partition_point(|line| line.y < top).min(i);
        }
        let x = layout.char_bounds(self, self.selection.caret).x + layout.scroll_x(self);
        let delta = if x - self.scroll_x < layout.area.x + 2. {
            x - layout.area.x - 2.
        } else if x - self.scroll_x > layout.area.right() - 2. {
            x - layout.area.right() + 2.
        } else {
            self.scroll_x
        };
        self.scroll_x = delta.clamp(0., layout.max_x);
        self.first = first;
    }
}

impl View {
    pub(in crate::ui) fn select_text(&self, id: Id, mut selection: Selection) -> Reply<()> {
        self.edit_field(id, |field| {
            selection.clamp(field.content.len);
            field.selection = selection;
            if field.editable {
                field.keep_visible(&self.art.fonts);
            }
        })
    }

    pub(super) fn replace_text(&self, id: Id, range: Range<usize>, replacement: &str) -> Reply<()> {
        self.edit_field(id, |field| {
            let text = &field.content.text;
            let len = field.content.len;
            let start = range.start.min(len);
            let end = range.end.clamp(start, len);
            let mut next = strings::range(text, 0, start);
            next.push_str(replacement);
            next.push_str(&strings::range(text, end, len));
            if next.len() > MAX_STRING {
                return Err(Fault::Limit);
            }
            field.set_content(Content::plain(next.into(), &field.style));
            let offset = (start + strings::len(replacement)).min(field.content.len);
            field.selection = Selection {
                anchor: offset,
                caret: offset,
            };
            if field.editable {
                field.keep_visible(&self.art.fonts);
            }
            Ok(())
        })?
    }

    pub(in crate::ui) fn type_text(&self, id: Id, text: &str) -> Reply<bool> {
        if !self
            .with_field(id, Field::accepts_input)
            .unwrap_or_default()
        {
            return Ok(false);
        }
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        let event = self.event("TextEvent", "textInput", true, true);
        self.write_field(event, "text", self.text(&text))?;
        if !self.emit(id, event)? {
            return Ok(true);
        }
        self.edited(id, self.insert_text(id, &text)?)
    }

    fn edited(&self, id: Id, edited: Edited) -> Reply<bool> {
        if edited == Edited::Changed {
            self.notify(id, "change", true)?;
        }
        Ok(edited != Edited::Refused)
    }

    /// Types over the selection what the field's limits let through.
    pub(in crate::ui) fn insert_text(&self, id: Id, text: &str) -> Reply<Edited> {
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        let Some((range, accepted)) = self
            .with_field(id, |f| {
                f.accepts_input()
                    .then(|| (f.selection.range(), f.filter_input(&text)))
            })
            .flatten()
        else {
            return Ok(Edited::Refused);
        };
        if accepted.is_empty() {
            return Ok(Edited::Kept);
        }
        self.replace_text(id, range, &accepted)?;
        Ok(Edited::Changed)
    }

    pub(in crate::ui) fn edit_text(
        &self,
        id: Id,
        code: Edit,
        clipboard: &Clipboard,
    ) -> Reply<bool> {
        let typed = match code {
            Edit::Paste => clipboard.text(),
            Edit::Enter => "\r".to_owned(),
            _ => {
                let edited = self.command_text(id, code, clipboard)?;
                return self.edited(id, edited);
            }
        };
        self.type_text(id, &typed)
    }

    pub(in crate::ui) fn command_text(
        &self,
        id: Id,
        code: Edit,
        clipboard: &Clipboard,
    ) -> Reply<Edited> {
        use Edit::*;
        let Some((selected, text, editable, masked)) = self.with_field(id, |field| {
            (
                field.selection,
                field.content.text.clone(),
                field.editable,
                field.masked,
            )
        }) else {
            return Ok(Edited::Refused);
        };
        let caret = selected.caret;
        let range = selected.range();
        let move_to = |next, extend| {
            self.select_text(
                id,
                Selection {
                    anchor: if extend { selected.anchor } else { next },
                    caret: next,
                },
            )
        };
        match code {
            SelectAll => self.select_text(
                id,
                Selection {
                    anchor: 0,
                    caret: strings::len(&text),
                },
            )?,
            Copy | Cut => {
                if masked || range.is_empty() {
                    return Ok(Edited::Refused);
                }
                clipboard.set(strings::range(&text, range.start, range.end));
                if code == Cut && editable {
                    self.replace_text(id, range, "")?;
                    return Ok(Edited::Changed);
                }
            }
            Paste => return self.insert_text(id, &clipboard.text()),
            Enter => return self.insert_text(id, "\r"),
            Backspace | BackspaceWord | Delete | DeleteWord if editable => {
                let range = if range.is_empty() {
                    let right = matches!(code, Delete | DeleteWord);
                    let end = step(
                        &text,
                        caret,
                        right,
                        matches!(code, BackspaceWord | DeleteWord),
                    );
                    end.min(caret)..end.max(caret)
                } else {
                    range
                };
                if !range.is_empty() {
                    self.replace_text(id, range, "")?;
                    return Ok(Edited::Changed);
                }
            }
            MoveLeft | MoveRight | SelectLeft | SelectRight | MoveLeftWord | MoveRightWord
            | SelectLeftWord | SelectRightWord => {
                let right = matches!(
                    code,
                    MoveRight | SelectRight | MoveRightWord | SelectRightWord
                );
                let word = matches!(
                    code,
                    MoveLeftWord | MoveRightWord | SelectLeftWord | SelectRightWord
                );
                let extend = matches!(
                    code,
                    SelectLeft | SelectRight | SelectLeftWord | SelectRightWord
                );
                let next = if !extend && !word && !range.is_empty() {
                    if right { range.end } else { range.start }
                } else {
                    step(&text, caret, right, word)
                };
                move_to(next, extend)?;
            }
            MoveLeftDocument | SelectLeftDocument => move_to(0, code == SelectLeftDocument)?,
            MoveRightDocument | SelectRightDocument => {
                move_to(strings::len(&text), code == SelectRightDocument)?
            }
            MoveLeftLine | SelectLeftLine | MoveRightLine | SelectRightLine => {
                let right = matches!(code, MoveRightLine | SelectRightLine);
                let next = self
                    .with_field(id, |f| {
                        let layout = f.lines(&self.art.fonts);
                        let line = &layout.lines[layout.line_for(caret)];
                        if right {
                            line.units.end
                                - usize::from(
                                    layout.letters[line.letters.clone()]
                                        .last()
                                        .is_some_and(|g| g.ch == '\r'),
                                )
                        } else {
                            line.units.start
                        }
                    })
                    .ok_or(Fault::Target)?;
                move_to(next, matches!(code, SelectLeftLine | SelectRightLine))?;
            }
            _ => return Ok(Edited::Refused),
        }
        Ok(Edited::Kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_and_character_steps_stop_at_utf16_boundaries() {
        assert_eq!(step("Мій 🐑", 6, false, false), 4);
        assert_eq!(step("Мій 🐑", 4, false, true), 0);
        assert_eq!(step("Мій 🐑", 0, true, true), 4);
        assert_eq!(step("Мій 🐑", 4, true, false), 6);
        assert!(allows("0-9.,", '7'));
        assert!(!allows("0-9.,", 'q'));
        assert!(allows("^0-9", 'q'));
    }
}
