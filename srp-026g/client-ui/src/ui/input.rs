//! One input owner per view. A handler can replace the focused or
//! hovered control synchronously, including while processing an edit.
use super::*;
use crate::{
    desktop::Clipboard,
    events::{
        KeyDescriptor, KeyLocation, LogicalKey, MouseButton, MouseWheelDelta, PhysicalKey,
        PlayerEvent,
    },
};
use geometry::Rect;
use std::time::Duration;
use ui_abi::LoginCursor;

mod focus;
mod pointer;
mod screen;
pub(crate) use screen::{Act, Input, Stroke, Touch};

#[derive(Clone, Copy)]
struct Pointer {
    x: f64,
    y: f64,
    over: Id,
    cursor: LoginCursor,
}

#[derive(Clone, Copy)]
struct Press {
    target: Id,
    selection: Option<usize>,
    index: Option<usize>,
}

#[derive(Clone, Copy)]
struct Drag {
    target: Id,
    offset: (f64, f64),
    limit: Option<Rect>,
}

#[derive(Default)]
pub(super) struct State {
    pointer: Cell<Option<Pointer>>,
    buttons: [Cell<Option<Press>>; 3],
    drag: Cell<Option<Drag>>,
    previous: Cell<Option<(Id, Duration)>>,
    focus: Cell<Option<Id>>,
    modifiers: Cell<u8>,
    held: screen::Held,
}

impl State {
    pub(in crate::ui) fn trace(&self, pending: &mut Vec<V>) {
        pending.extend(self.pointer.get().map(|p| Object(p.over)));
        pending.extend(
            self.buttons
                .iter()
                .filter_map(|b| b.get().map(|p| Object(p.target))),
        );
        pending.extend(self.drag.get().map(|d| Object(d.target)));
        pending.extend(self.previous.get().map(|(id, _)| Object(id)));
        pending.extend(self.focus.get().map(Object));
    }

    fn set_key(&self, code: u8, down: bool) {
        if (160..=165).contains(&code) {
            let bit = 1 << (code - 160);
            let held = self.modifiers.get();
            self.modifiers
                .set(if down { held | bit } else { held & !bit });
        }
    }

    fn shift(&self) -> bool {
        self.modifiers.get() & 3 != 0
    }
    fn ctrl(&self) -> bool {
        self.modifiers.get() & 12 != 0
    }
    fn alt(&self) -> bool {
        self.modifiers.get() & 48 != 0
    }
}

impl View {
    fn modifiers(&self, event: V) -> Reply<()> {
        self.write_field(event, "shiftKey", Flag(self.input.shift()))?;
        self.write_field(event, "ctrlKey", Flag(self.input.ctrl()))?;
        self.write_field(event, "altKey", Flag(self.input.alt()))?;
        Ok(())
    }

    pub fn handle(&self, event: PlayerEvent, clipboard: &Clipboard) -> Reply<bool> {
        use PlayerEvent::*;
        if let Some(taken) = self.screen(|screen, scene| {
            self.screen_input(event, clipboard)
                .map_or(Ok(false), |input| screen.input(scene, input))
        }) {
            return taken;
        }
        match event {
            KeyDown { key } => self.keyboard(key, true),
            KeyUp { key } => self.keyboard(key, false),
            TextInput { codepoint } => match self.focus() {
                Some(id) => self.type_text(id, codepoint.encode_utf8(&mut [0; 4])),
                None => Ok(false),
            },
            TextControl { code } => match self.focus() {
                Some(id) => self.edit_text(id, code, clipboard),
                None => Ok(false),
            },
            MouseMove { x, y } => self.move_pointer(x, y),
            MouseDown {
                x,
                y,
                button,
                index,
            } => self.press(x, y, button, index),
            MouseUp { x, y, button } => self.release(x, y, button),
            MouseWheel {
                delta: MouseWheelDelta::Lines(lines),
            } => self.wheel(lines),
            MouseLeave => self.leave(),
        }
    }
}
