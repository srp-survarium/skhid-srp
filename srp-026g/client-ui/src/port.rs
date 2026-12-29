//! Borrow native inputs at the DLL entry and return owned movie updates.
//! No address or C string escapes to a worker thread.
use crate::{
    Argument, Input, Update, Viewport, Write,
    arguments::{Id, MAX_STRING_BYTES},
};
use std::time::Duration;
use ui_abi::{Argument as Arg, Binding, Event, Text};

/// # Safety
/// Every non-null text buffer must be readable for its declared length.
unsafe fn copy_text(text: Text, remaining: &mut usize) -> Option<String> {
    *remaining = remaining.checked_sub(text.len as usize)?;
    if text.data.is_null() {
        return None;
    }
    // SAFETY: the caller holds these bytes readable for this call.
    let bytes = unsafe { std::slice::from_raw_parts(text.data, text.len as usize) };
    Some(std::str::from_utf8(bytes).ok()?.to_owned())
}

/// # Safety
/// A text value borrows its complete input for this call.
unsafe fn copy_value(value: Arg, remaining: &mut usize) -> Option<Argument> {
    Some(match value {
        Arg::Undefined => Argument::Undefined,
        Arg::Null => Argument::Null,
        Arg::Bool(v) => Argument::Bool(v),
        Arg::Int(v) => Argument::Number(v.into()),
        Arg::Uint(v) => Argument::Number(v.into()),
        Arg::Number(v) => Argument::Number(f64::from_le_bytes(v)),
        // SAFETY: this text is held by the native argument.
        Arg::String(s) => Argument::String(unsafe { copy_text(s, remaining)? }),
        Arg::Object(id) => Argument::Object(Id::new(id)?),
        Arg::Array(id) => Argument::Array(Id::new(id)?),
    })
}

/// # Safety
/// The patch holds all non-null buffers, including those nested inside
/// arguments, readable and unchanged for this call. No borrowed return.
pub(crate) unsafe fn copy(event: &Event) -> Option<Update> {
    // One budget covers the path and all arguments in the event.
    let mut remaining = MAX_STRING_BYTES;
    // SAFETY: only called on the text fields of this event.
    let text = |s, remaining: &mut usize| unsafe { copy_text(s, remaining) };
    // SAFETY: the event contract includes every nested text buffer.
    let arg = |v, remaining: &mut usize| unsafe { copy_value(v, remaining) };
    Some(match *event {
        Event::Unsupported(_) => return None,
        Event::ReplayKey(key) => {
            Update::Replay(crate::ReplayRequest::Key(text(key, &mut remaining)?))
        }
        Event::ReplayPlaces(rows) => Update::Replay(crate::ReplayRequest::Places(rows)),
        Event::Bind(Binding::Chat) => Update::Connect(crate::Connection::Chat),
        Event::Bind(Binding::Relocate) => Update::Connect(crate::Connection::Relocate),
        Event::Bind(Binding::Setting { object }) => {
            // Mark exactly the rows on which the game installed a
            // setter. The AS bridge turns the flag back into a Function
            // before the settings movie sees the row.
            Update::Write(Write::Member(
                Id::new(object)?,
                "setter".into(),
                Argument::Bool(true),
            ))
        }
        Event::ElementAction { action, target } => Update::Element(
            action,
            match target {
                ui_abi::ElementTarget::Path { path, enabled } => crate::ElementTarget::Path {
                    path: text(path, &mut remaining)?,
                    enabled,
                },
                ui_abi::ElementTarget::Indexed { method, index } => crate::ElementTarget::Indexed {
                    method: text(method, &mut remaining)?,
                    index,
                },
            },
        ),
        Event::Resize { width, height } => Update::Resize(Viewport::new(width, height)?),
        Event::Advance { seconds } => Update::Advance(Duration::try_from_secs_f32(seconds).ok()?),
        Event::Move { x, y } => Update::Input(Input::moved(x, y)?),
        Event::Wheel { delta } => Update::Input(Input::wheel(delta)?),
        Event::Button { x, y, number, down } => Update::Input(Input::button(x, y, number, down)?),
        Event::Key {
            code,
            modifiers,
            down,
        } => Update::Input(Input::key(code, modifiers, down)),
        Event::Character { unit } => Update::Input(Input::character(unit)),
        Event::NewObject { object } => Update::Write(Write::Object(Id::new(object)?)),
        Event::NewArray { array } => Update::Write(Write::Array(Id::new(array)?)),
        Event::Member {
            object,
            name,
            value,
            ..
        } => Update::Write(Write::Member(
            Id::new(object)?,
            text(name, &mut remaining)?,
            arg(value, &mut remaining)?,
        )),
        Event::Element {
            array,
            index,
            value,
        } => Update::Write(Write::Element(
            Id::new(array)?,
            index as usize,
            arg(value, &mut remaining)?,
        )),
        Event::Append { array, value } => {
            Update::Write(Write::Append(Id::new(array)?, arg(value, &mut remaining)?))
        }
        Event::Set { path, value } => {
            Update::Set(text(path, &mut remaining)?, arg(value, &mut remaining)?)
        }
        Event::Invoke {
            method,
            arguments,
            count,
        } => {
            if count as usize > ui_abi::MAX_ARGUMENTS || (count != 0 && arguments.is_null()) {
                return None;
            }
            let values = if count == 0 {
                &[]
            } else {
                // SAFETY: the patch's aligned argument array contains count
                // initialized entries, borrowed until this method returns.
                unsafe { std::slice::from_raw_parts(arguments, count as usize) }
            };
            Update::Invoke(
                text(method, &mut remaining)?,
                values
                    .iter()
                    .copied()
                    .map(|value| arg(value, &mut remaining))
                    .collect::<Option<_>>()?,
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_native_arguments_share_one_text_allowance() {
        let word = Text::from_bytes(b"abcd").unwrap();
        let mut left = 7;
        // SAFETY: word refers to a static byte string.
        assert!(unsafe { copy_text(word, &mut left) }.is_some());
        // SAFETY: the same static bytes are readable for a second argument.
        assert!(unsafe { copy_value(Arg::String(word), &mut left) }.is_none());
        assert_eq!(left, 3);
    }

    #[test]
    fn native_text_is_owned_before_the_call_returns() {
        let mut bytes = "Гравець".as_bytes().to_vec();
        let args = [Arg::String(Text::from_bytes(&bytes).unwrap())];
        let event = Event::Invoke {
            method: Text::from_bytes(b"root.name").unwrap(),
            arguments: args.as_ptr(),
            count: 1,
        };
        // SAFETY: all the inputs above are still live.
        let update = unsafe { copy(&event) }.unwrap();
        bytes.fill(b'X');
        let Update::Invoke(method, args) = update else {
            panic!()
        };
        assert_eq!(method, "root.name");
        assert!(matches!(&args[..], [Argument::String(s)] if s == "Гравець"));
    }

    #[test]
    fn empty_arguments_need_no_storage_and_missing_values_are_rejected() {
        let call = |count| Event::Invoke {
            method: Text::from_bytes(b"root.call").unwrap(),
            arguments: std::ptr::null(),
            count,
        };
        // SAFETY: static name and null pointers only.
        assert!(unsafe { copy(&call(0)) }.is_some());
        // SAFETY: static name and null pointers only.
        assert!(unsafe { copy(&call(1)) }.is_none());
        // SAFETY: no borrowed fields.
        assert!(unsafe { copy(&Event::Advance { seconds: f32::NAN }) }.is_none());
    }
}
