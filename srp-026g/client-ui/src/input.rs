//! Translate the movie events after the game's keyboard layout and mouse
//! mapping. A key and the text it types are two different native events.
#![forbid(unsafe_code)]

use crate::events::{
    KeyDescriptor, KeyLocation, LogicalKey, MouseButton, MouseWheelDelta, NamedKey, PhysicalKey,
    PlayerEvent, TextControlCode,
};

pub struct Input(pub(crate) Device);

pub(crate) enum Device {
    Move {
        x: f32,
        y: f32,
    },
    Button {
        x: f32,
        y: f32,
        button: MouseButton,
        down: bool,
    },
    Wheel(f32),
    Key {
        code: u32,
        modifiers: u8,
        down: bool,
    },
    Character(u16),
}

impl Input {
    pub fn moved(x: f32, y: f32) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self(Device::Move { x, y }))
    }

    pub fn button(x: f32, y: f32, number: u32, down: bool) -> Option<Self> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let button = match number {
            0 => MouseButton::Left,
            1 => MouseButton::Right,
            2 => MouseButton::Middle,
            _ => return None,
        };
        Some(Self(Device::Button { x, y, button, down }))
    }

    pub fn wheel(delta: f32) -> Option<Self> {
        delta.is_finite().then_some(Self(Device::Wheel(delta)))
    }

    pub fn key(code: u32, modifiers: u8, down: bool) -> Self {
        Self(Device::Key {
            code,
            modifiers,
            down,
        })
    }

    pub fn character(unit: u16) -> Self {
        Self(Device::Character(unit))
    }

    pub(crate) fn is_movement(&self) -> bool {
        matches!(self.0, Device::Move { .. })
    }

    pub(crate) fn text_control(&self) -> Option<TextControlCode> {
        match self.0 {
            Device::Key {
                code,
                modifiers,
                down: true,
            } => editing(descriptor(code, modifiers).physical_key, modifiers),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Keyboard {
    high_surrogate: Option<u16>,
}

impl Keyboard {
    pub fn translate(&mut self, input: Input, mut emit: impl FnMut(PlayerEvent)) {
        match input.0 {
            Device::Move { x, y } => emit(PlayerEvent::MouseMove {
                x: x.into(),
                y: y.into(),
            }),
            Device::Button { x, y, button, down } => {
                let (x, y) = (x.into(), y.into());
                emit(if down {
                    PlayerEvent::MouseDown {
                        x,
                        y,
                        button,
                        index: None,
                    }
                } else {
                    PlayerEvent::MouseUp { x, y, button }
                });
            }
            Device::Wheel(delta) => emit(PlayerEvent::MouseWheel {
                delta: MouseWheelDelta::Lines(delta.into()),
            }),
            Device::Character(unit) => {
                if (0xD800..=0xDBFF).contains(&unit) {
                    self.high_surrogate = Some(unit);
                    return;
                }
                let units = self.high_surrogate.take().into_iter().chain([unit]);
                for codepoint in char::decode_utf16(units).flatten() {
                    // Enter, DEL, tab, Ctrl+A, etc. have their own key
                    // events. Never insert their control characters.
                    if !codepoint.is_control() {
                        emit(PlayerEvent::TextInput { codepoint });
                    }
                }
            }
            Device::Key {
                code,
                modifiers,
                down,
            } => {
                let key = descriptor(code, modifiers);
                if down {
                    emit(PlayerEvent::KeyDown { key });
                    if let Some(code) = editing(key.physical_key, modifiers) {
                        emit(PlayerEvent::TextControl { code });
                    }
                } else {
                    emit(PlayerEvent::KeyUp { key });
                }
            }
        }
    }
}

fn editing(key: PhysicalKey, modifiers: u8) -> Option<TextControlCode> {
    use PhysicalKey as Key;
    use TextControlCode as Edit;
    let shift = modifiers & 1 != 0;
    let ctrl = modifiers & 2 != 0;
    if modifiers & 4 != 0 {
        return None;
    }
    Some(match (key, ctrl, shift) {
        (Key::KeyA, true, _) => Edit::SelectAll,
        (Key::KeyX, true, _) => Edit::Cut,
        (Key::KeyC, true, _) | (Key::Insert, true, false) => Edit::Copy,
        (Key::KeyV, true, _) | (Key::Insert, false, true) => Edit::Paste,
        (Key::Backspace, false, _) => Edit::Backspace,
        (Key::Backspace, true, _) => Edit::BackspaceWord,
        (Key::Delete, false, _) => Edit::Delete,
        (Key::Delete, true, _) => Edit::DeleteWord,
        (Key::Enter, _, _) => Edit::Enter,
        (Key::ArrowLeft, false, false) => Edit::MoveLeft,
        (Key::ArrowLeft, false, true) => Edit::SelectLeft,
        (Key::ArrowLeft, true, false) => Edit::MoveLeftWord,
        (Key::ArrowLeft, true, true) => Edit::SelectLeftWord,
        (Key::ArrowRight, false, false) => Edit::MoveRight,
        (Key::ArrowRight, false, true) => Edit::SelectRight,
        (Key::ArrowRight, true, false) => Edit::MoveRightWord,
        (Key::ArrowRight, true, true) => Edit::SelectRightWord,
        (Key::Home, false, false) => Edit::MoveLeftLine,
        (Key::Home, false, true) => Edit::SelectLeftLine,
        (Key::Home, true, false) => Edit::MoveLeftDocument,
        (Key::Home, true, true) => Edit::SelectLeftDocument,
        (Key::End, false, false) => Edit::MoveRightLine,
        (Key::End, false, true) => Edit::SelectRightLine,
        (Key::End, true, false) => Edit::MoveRightDocument,
        (Key::End, true, true) => Edit::SelectRightDocument,
        _ => return None,
    })
}

fn descriptor(code: u32, modifiers: u8) -> KeyDescriptor {
    use LogicalKey::{Character, Named};
    use NamedKey as N;
    use PhysicalKey as P;
    const LETTERS: [P; 26] = [
        P::KeyA,
        P::KeyB,
        P::KeyC,
        P::KeyD,
        P::KeyE,
        P::KeyF,
        P::KeyG,
        P::KeyH,
        P::KeyI,
        P::KeyJ,
        P::KeyK,
        P::KeyL,
        P::KeyM,
        P::KeyN,
        P::KeyO,
        P::KeyP,
        P::KeyQ,
        P::KeyR,
        P::KeyS,
        P::KeyT,
        P::KeyU,
        P::KeyV,
        P::KeyW,
        P::KeyX,
        P::KeyY,
        P::KeyZ,
    ];
    const DIGITS: [P; 10] = [
        P::Digit0,
        P::Digit1,
        P::Digit2,
        P::Digit3,
        P::Digit4,
        P::Digit5,
        P::Digit6,
        P::Digit7,
        P::Digit8,
        P::Digit9,
    ];
    const NUMPAD: [P; 10] = [
        P::Numpad0,
        P::Numpad1,
        P::Numpad2,
        P::Numpad3,
        P::Numpad4,
        P::Numpad5,
        P::Numpad6,
        P::Numpad7,
        P::Numpad8,
        P::Numpad9,
    ];
    const FUNCTION: [(P, N); 12] = [
        (P::F1, N::F1),
        (P::F2, N::F2),
        (P::F3, N::F3),
        (P::F4, N::F4),
        (P::F5, N::F5),
        (P::F6, N::F6),
        (P::F7, N::F7),
        (P::F8, N::F8),
        (P::F9, N::F9),
        (P::F10, N::F10),
        (P::F11, N::F11),
        (P::F12, N::F12),
    ];
    let (physical_key, logical_key) = match code {
        8 => (P::Backspace, Named(N::Backspace)),
        9 => (P::Tab, Named(N::Tab)),
        13 => (P::Enter, Named(N::Enter)),
        // The game names each of the six by its own Windows code
        // (its table at 0x1FDF20), and the movies test for those: the
        // port gives them back to the movie (SkhidMoviePort.sideKey).
        160 => (P::ShiftLeft, Named(N::Shift)),
        161 => (P::ShiftRight, Named(N::Shift)),
        162 => (P::ControlLeft, Named(N::Control)),
        163 => (P::ControlRight, Named(N::Control)),
        164 => (P::AltLeft, Named(N::Alt)),
        165 => (P::AltRight, Named(N::Alt)),
        20 => (P::CapsLock, Named(N::CapsLock)),
        27 => (P::Escape, Named(N::Escape)),
        32 => (P::Space, Character(' ')),
        33 => (P::PageUp, Named(N::PageUp)),
        34 => (P::PageDown, Named(N::PageDown)),
        35 => (P::End, Named(N::End)),
        36 => (P::Home, Named(N::Home)),
        37 => (P::ArrowLeft, Named(N::ArrowLeft)),
        38 => (P::ArrowUp, Named(N::ArrowUp)),
        39 => (P::ArrowRight, Named(N::ArrowRight)),
        40 => (P::ArrowDown, Named(N::ArrowDown)),
        45 => (P::Insert, Named(N::Insert)),
        46 => (P::Delete, Named(N::Delete)),
        48..=57 => (DIGITS[(code - 48) as usize], Character(code as u8 as char)),
        65..=90 => {
            let letter = code as u8 as char;
            let upper = (modifiers & 1 != 0) ^ (modifiers & 8 != 0);
            (
                LETTERS[(code - 65) as usize],
                Character(if upper {
                    letter
                } else {
                    letter.to_ascii_lowercase()
                }),
            )
        }
        96..=105 => (
            NUMPAD[(code - 96) as usize],
            Character((code - 48) as u8 as char),
        ),
        106 => (P::NumpadMultiply, Character('*')),
        107 => (P::NumpadAdd, Character('+')),
        109 => (P::NumpadSubtract, Character('-')),
        110 => (P::NumpadDecimal, Character('.')),
        111 => (P::NumpadDivide, Character('/')),
        112..=123 => {
            let (physical, named) = FUNCTION[(code - 112) as usize];
            (physical, Named(named))
        }
        186 => (P::Semicolon, Character(';')),
        187 => (P::Equal, Character('=')),
        188 => (P::Comma, Character(',')),
        189 => (P::Minus, Character('-')),
        190 => (P::Period, Character('.')),
        191 => (P::Slash, Character('/')),
        192 => (P::Backquote, Character('`')),
        219 => (P::BracketLeft, Character('[')),
        220 => (P::Backslash, Character('\\')),
        221 => (P::BracketRight, Character(']')),
        222 => (P::Quote, Character('\'')),
        _ => (P::Unknown, LogicalKey::Unknown),
    };
    KeyDescriptor {
        physical_key,
        logical_key,
        key_location: match code {
            160 | 162 | 164 => KeyLocation::Left,
            161 | 163 | 165 => KeyLocation::Right,
            96..=111 => KeyLocation::Numpad,
            _ => KeyLocation::Standard,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_comes_only_from_the_layout_and_edits_only_on_key_down() {
        let mut keys = Keyboard::default();
        let mut text = String::new();
        let mut edits = Vec::new();
        let mut emit = |event| match event {
            PlayerEvent::TextInput { codepoint } => text.push(codepoint),
            PlayerEvent::TextControl { code } => edits.push(code),
            _ => (),
        };
        keys.translate(Input::key(65, 0, true), &mut emit);
        keys.translate(Input::key(65, 0, false), &mut emit);
        for unit in "ąґ\u{1f642}\r\u{8}".encode_utf16() {
            keys.translate(Input::character(unit), &mut emit);
        }
        for down in [true, false] {
            keys.translate(Input::key(8, 2, down), &mut emit);
        }
        assert_eq!(text, "ąґ\u{1f642}");
        assert_eq!(edits, [TextControlCode::BackspaceWord]);
        let mut sides = Vec::new();
        for code in 160..=165 {
            keys.translate(Input::key(code, 0, true), |event| {
                if let PlayerEvent::KeyDown { key } = event {
                    sides.push((key.physical_key, key.key_location));
                }
            });
        }
        assert_eq!(
            sides,
            [
                (PhysicalKey::ShiftLeft, KeyLocation::Left),
                (PhysicalKey::ShiftRight, KeyLocation::Right),
                (PhysicalKey::ControlLeft, KeyLocation::Left),
                (PhysicalKey::ControlRight, KeyLocation::Right),
                (PhysicalKey::AltLeft, KeyLocation::Left),
                (PhysicalKey::AltRight, KeyLocation::Right),
            ]
        );
        assert!(Input::button(0., 0., 3, true).is_none());
        assert!(Input::wheel(f32::NAN).is_none());
    }
}
