//! Input as a native screen takes it. The view turns the player's events
//! into it and keeps what only a history tells: the modifiers held, the
//! keys down, where the pointer rests. What an event means is the
//! screen's: it has no listeners and no focus here.
use super::*;
use crate::events::TextControlCode;
use display::scene::Point;

/// What the player did.
#[derive(Clone, Copy)]
pub(crate) enum Input<'a> {
    Pointer(Touch),
    Key(Stroke),
    /// A letter of the keyboard's layout. Its key came before it.
    Letter(char),
    /// An editing command. The clipboard is open for this one only.
    Edit(TextControlCode, &'a Clipboard),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Touch {
    Move(Point),
    Down(Point, MouseButton),
    Up(Point, MouseButton),
    /// Lines, away from the player counted up. It turns where the
    /// pointer was last.
    Wheel(f64),
    /// The pointer left, or the game took the input for itself.
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Act {
    Down,
    /// Still held, and sent again.
    Repeat,
    Up,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Stroke {
    pub key: PhysicalKey,
    pub act: Act,
    pub shift: bool,
    pub ctrl: bool,
}

/// The keys down, as the last event of each left it.
#[derive(Default)]
pub(super) struct Held(RefCell<Vec<PhysicalKey>>);

impl Held {
    fn act(&self, key: PhysicalKey, down: bool) -> Act {
        let mut held = self.0.borrow_mut();
        let at = held.iter().position(|&other| other == key);
        match (down, at) {
            (true, Some(_)) => Act::Repeat,
            (true, None) => {
                held.push(key);
                Act::Down
            }
            (false, at) => {
                if let Some(at) = at {
                    held.swap_remove(at);
                }
                Act::Up
            }
        }
    }
}

impl State {
    pub(in crate::ui) fn show_caret(&self, field: Option<Id>) {
        self.focus.set(field);
    }

    fn stroke(&self, key: PhysicalKey, down: bool) -> Stroke {
        self.set_key(key as u8, down);
        Stroke {
            key,
            act: self.held.act(key, down),
            shift: self.shift(),
            ctrl: self.ctrl(),
        }
    }

    /// Where the pointer rests now. The view's own hover and cursor are
    /// for the converted movies.
    fn rest(&self, at: Point, stage: Id) {
        self.pointer.set(Some(Pointer {
            x: at.x,
            y: at.y,
            over: stage,
            cursor: LoginCursor::Arrow,
        }));
    }
}

impl View {
    /// `None` for an event no screen has a use for.
    pub(super) fn screen_input<'a>(
        &self,
        event: PlayerEvent,
        clipboard: &'a Clipboard,
    ) -> Option<Input<'a>> {
        use PlayerEvent::*;
        let rest = |x, y| {
            let at = Point { x, y };
            self.input.rest(at, self.stage);
            at
        };
        Some(match event {
            KeyDown { key } => Input::Key(self.input.stroke(key.physical_key, true)),
            KeyUp { key } => Input::Key(self.input.stroke(key.physical_key, false)),
            TextInput { codepoint } => Input::Letter(codepoint),
            TextControl { code } => Input::Edit(code, clipboard),
            MouseMove { x, y } => Input::Pointer(Touch::Move(rest(x, y))),
            MouseDown {
                button: MouseButton::Unknown,
                ..
            }
            | MouseUp {
                button: MouseButton::Unknown,
                ..
            } => return None,
            MouseDown { x, y, button, .. } => Input::Pointer(Touch::Down(rest(x, y), button)),
            MouseUp { x, y, button } => Input::Pointer(Touch::Up(rest(x, y), button)),
            MouseWheel {
                delta: MouseWheelDelta::Lines(lines),
            } => Input::Pointer(Touch::Wheel(lines)),
            MouseLeave => {
                self.input.pointer.set(None);
                Input::Pointer(Touch::Leave)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_sent_again_while_held_is_a_repeat_until_it_goes_up() {
        let input = State::default();
        let act = |key, down| input.stroke(key, down).act;
        assert_eq!(act(PhysicalKey::Tab, true), Act::Down);
        assert_eq!(act(PhysicalKey::Enter, true), Act::Down);
        assert_eq!(act(PhysicalKey::Tab, true), Act::Repeat);
        assert_eq!(act(PhysicalKey::Tab, false), Act::Up);
        assert_eq!(act(PhysicalKey::Tab, true), Act::Down);
        assert_eq!(act(PhysicalKey::Enter, true), Act::Repeat);
        // A key held since before the movie opened is only let go here.
        assert_eq!(act(PhysicalKey::Escape, false), Act::Up);
        input.stroke(PhysicalKey::ShiftRight, true);
        let tab = input.stroke(PhysicalKey::Tab, false);
        assert!(tab.shift && !tab.ctrl);
        assert!(!input.stroke(PhysicalKey::ShiftRight, false).shift);
    }
}
