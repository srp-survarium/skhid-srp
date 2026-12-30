//! A line the player types in, with a hint of what goes there while it is
//! empty and without the focus. A secret one shows stars and its text
//! cannot be copied; its hint is plain.
//!
//! It is one line of plain text: no markup, no input filter, no buttons
//! inside, unlike the CLIK control.
use super::skin::{Keep, Skin};
use crate::desktop::Clipboard;
use crate::events::{PhysicalKey, TextControlCode};
use crate::ui::{Act, Clip, Edited, Label, Point, Scene, Selection, Stroke};
use ui_model::{Fault, Reply};

const HINT: u32 = 0xAAAAAA;

/// What a key or a letter sounded like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heard {
    Typed,
    Erased,
}

/// The keystrokes heard. A change is silent when the key that made it was
/// heard already, which the caret tells: it stands where that key put it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Keystrokes {
    caret: usize,
}

impl Keystrokes {
    /// A key went down in a field of this length, its caret here.
    fn key(self, key: PhysicalKey, caret: usize, length: usize) -> (Self, Option<Heard>) {
        match key {
            PhysicalKey::Delete if caret < length => (Self { caret }, Some(Heard::Erased)),
            PhysicalKey::Backspace if caret > 0 => (Self { caret: caret - 1 }, Some(Heard::Erased)),
            PhysicalKey::ArrowLeft | PhysicalKey::Home if caret > 0 => (self, Some(Heard::Typed)),
            PhysicalKey::ArrowRight | PhysicalKey::End if caret < length => {
                (self, Some(Heard::Typed))
            }
            _ => (self, None),
        }
    }

    fn changed(self, caret: usize) -> (Self, Option<Heard>) {
        let heard = (caret != self.caret).then_some(Heard::Typed);
        (Self { caret }, heard)
    }
}

pub(crate) struct TextInput {
    skin: Skin,
    idle: usize,
    focused: usize,
    label: Label,
    text: String,
    hint: Option<String>,
    secret: bool,
    focus: bool,
    keystrokes: Keystrokes,
}

impl TextInput {
    pub fn new(scene: &Scene<'_>, clip: Clip, max: usize, secret: bool) -> Reply<Self> {
        let skin = Skin::read(scene, clip, Keep::All)?;
        let idle = skin.frame(scene, "default")?;
        let label = skin.show(scene, idle)?.ok_or(Fault::Artwork)?;
        let input = Self {
            focused: skin.frame(scene, "focused")?,
            idle,
            skin,
            label,
            text: String::new(),
            hint: None,
            secret,
            focus: false,
            keystrokes: Keystrokes::default(),
        };
        scene.accept_typing(label, max)?;
        input.write(scene)?;
        Ok(input)
    }

    pub fn clip(&self) -> Clip {
        self.skin.clip
    }

    /// The part of it a click puts the caret in.
    pub fn label(&self) -> Label {
        self.label
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn write(&self, scene: &Scene<'_>) -> Reply<()> {
        match &self.hint {
            Some(hint) if self.text.is_empty() && !self.focus => {
                scene.mask(self.label, false)?;
                scene.set_hint(self.label, hint, HINT)
            }
            _ => {
                scene.mask(self.label, self.secret)?;
                scene.set_text(self.label, &self.text)
            }
        }
    }

    /// Replaces the text, by the screen and not by the player.
    pub fn set_text(&mut self, scene: &Scene<'_>, text: String) -> Reply<()> {
        // Out of the hint's slanted letters, also when the text is the same.
        if self.text.is_empty() {
            scene.set_text(self.label, "")?;
        }
        self.text = text;
        self.write(scene)
    }

    pub fn set_hint(&mut self, scene: &Scene<'_>, hint: String) -> Reply<()> {
        self.hint = Some(hint);
        self.write(scene)
    }

    /// It takes the keys, all of its text selected.
    pub fn focus(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.focus = true;
        self.show(scene, self.focused)?;
        let caret = scene.length(self.label)?;
        scene.select(self.label, Selection { anchor: 0, caret })
    }

    pub fn blur(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.focus = false;
        self.show(scene, self.idle)
    }

    fn show(&mut self, scene: &Scene<'_>, frame: usize) -> Reply<()> {
        self.label = self.skin.show(scene, frame)?.ok_or(Fault::Artwork)?;
        self.write(scene)
    }

    /// Puts the caret at a point of the window, or with `extend` moves the
    /// selection's end there. The other end is what a drag extends from.
    pub fn point(&self, scene: &Scene<'_>, at: Point, extend: bool) -> Reply<usize> {
        let caret = scene.caret_at(self.label, at)?;
        let anchor = if extend {
            scene.selection(self.label)?.anchor
        } else {
            caret
        };
        scene.select(self.label, Selection { anchor, caret })?;
        Ok(anchor)
    }

    /// The pointer drags the selection's end, from where it was pressed.
    pub fn drag(&self, scene: &Scene<'_>, at: Point, anchor: usize) -> Reply<()> {
        let caret = scene.caret_at(self.label, at)?;
        scene.select(self.label, Selection { anchor, caret })
    }

    pub fn key(&mut self, scene: &Scene<'_>, key: PhysicalKey) -> Reply<Option<Heard>> {
        let caret = scene.selection(self.label)?.caret;
        let (keystrokes, heard) = self.keystrokes.key(key, caret, scene.length(self.label)?);
        self.keystrokes = keystrokes;
        Ok(heard)
    }

    /// Whether an arrow key still has somewhere to go in the text, so the
    /// focus stays.
    pub fn keeps(&self, scene: &Scene<'_>, stroke: Stroke) -> Reply<bool> {
        let selection = scene.selection(self.label)?;
        let word = stroke.ctrl && stroke.act == Act::Down;
        Ok(match stroke.key {
            PhysicalKey::ArrowLeft => word || selection.caret > 0,
            PhysicalKey::ArrowRight => {
                word || selection.caret < scene.length(self.label)? || !selection.range().is_empty()
            }
            _ => false,
        })
    }

    pub fn letter(&mut self, scene: &Scene<'_>, letter: char) -> Reply<Typing> {
        self.keystrokes.caret = scene.selection(self.label)?.caret;
        let edited = scene.type_text(self.label, letter.encode_utf8(&mut [0; 4]))?;
        self.typed(scene, edited)
    }

    pub fn edit(
        &mut self,
        scene: &Scene<'_>,
        command: TextControlCode,
        clipboard: &Clipboard,
    ) -> Reply<Typing> {
        if matches!(command, TextControlCode::Paste | TextControlCode::Enter) {
            self.keystrokes.caret = scene.selection(self.label)?.caret;
        }
        let edited = scene.edit(self.label, command, clipboard)?;
        self.typed(scene, edited)
    }

    fn typed(&mut self, scene: &Scene<'_>, edited: Edited) -> Reply<Typing> {
        match edited {
            Edited::Refused => return Ok(Typing::Refused),
            Edited::Kept => return Ok(Typing::Kept),
            Edited::Changed => (),
        }
        self.text = scene.text(self.label)?;
        let caret = scene.selection(self.label)?.caret;
        let (keystrokes, heard) = self.keystrokes.changed(caret);
        self.keystrokes = keystrokes;
        Ok(Typing::Changed(heard))
    }
}

/// What a letter or an editing command did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Typing {
    Refused,
    Kept,
    Changed(Option<Heard>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_keystroke_is_heard_once() {
        let start = Keystrokes::default();
        // A letter: the caret moved on from where it was typed.
        assert_eq!(start.changed(1).1, Some(Heard::Typed));
        let (erased, heard) = start.key(PhysicalKey::Backspace, 3, 3);
        assert_eq!(heard, Some(Heard::Erased));
        assert_eq!(erased.changed(2).1, None);
        let (erased, heard) = start.key(PhysicalKey::Delete, 1, 3);
        assert_eq!(heard, Some(Heard::Erased));
        assert_eq!(erased.changed(1).1, None);
        // A key with nothing to do is silent.
        for (key, caret) in [
            (PhysicalKey::Backspace, 0),
            (PhysicalKey::Delete, 3),
            (PhysicalKey::ArrowLeft, 0),
            (PhysicalKey::End, 3),
            (PhysicalKey::KeyA, 1),
        ] {
            assert_eq!(start.key(key, caret, 3), (start, None));
        }
        assert_eq!(
            start.key(PhysicalKey::Home, 2, 3),
            (start, Some(Heard::Typed))
        );
    }
}
