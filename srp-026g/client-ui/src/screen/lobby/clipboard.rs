//! Only the game can open its foreground window's clipboard. The worker
//! must identify one matching, unspent key-down in the current batch.
//! No AVM callback is routed here.
#![forbid(unsafe_code)]

use super::{
    COPY, PASTE,
    packet::{BAD, read_bytes, read_word, send_bytes},
};
use crate::{Input, Result, desktop::TextExchange, events::TextControlCode as Edit};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
};

// A 1 MiB UTF-16 block, including malformed units, fits in 2 MiB of UTF-8.
const LIMIT: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy)]
#[repr(u8)]
enum Operation {
    Paste = PASTE,
    Copy = COPY,
}

#[derive(Default)]
pub(super) struct Permissions(VecDeque<(usize, Operation)>);

impl Permissions {
    pub fn grant(&mut self, index: usize, input: &Input) {
        let operation = match input.text_control() {
            Some(Edit::Copy | Edit::Cut) => Operation::Copy,
            Some(Edit::Paste) => Operation::Paste,
            _ => return,
        };
        self.0.push_back((index, operation));
    }

    pub fn service(
        &mut self,
        tag: u8,
        from: &mut impl Read,
        to: &mut impl Write,
        text: &impl TextExchange,
    ) -> Result<()> {
        let index = read_word(from)? as usize;
        // An unfocused key, an empty selection or a password copy
        // does not generate a request. Discard its permission as well.
        while self.0.front().is_some_and(|(key, _)| *key < index) {
            self.0.pop_front();
        }
        let (key, operation) = self.0.pop_front().ok_or(BAD)?;
        if key != index || operation as u8 != tag {
            return Err(BAD);
        }
        match operation {
            Operation::Paste => {
                let value = text.paste()?.unwrap_or_default();
                if value.len() > LIMIT || value.contains('\0') {
                    return Err(BAD);
                }
                send_bytes(to, value.as_bytes())
            }
            Operation::Copy => {
                let value = receive(from)?;
                if !value.is_empty() {
                    text.copy(&value)?;
                }
                Ok(())
            }
        }
    }
}

fn receive(from: &mut impl Read) -> Result<String> {
    let value = String::from_utf8(read_bytes(from, LIMIT)?).map_err(|_| BAD)?;
    if value.contains('\0') {
        return Err(BAD);
    }
    Ok(value)
}

pub(super) struct Remote(pub usize);

impl Remote {
    fn request(&self, operation: Operation, out: &mut impl Write) -> Result<()> {
        out.write_all(&[operation as u8])?;
        out.write_all(&u32::try_from(self.0).map_err(|_| BAD)?.to_le_bytes())?;
        Ok(())
    }
}

impl TextExchange for Remote {
    fn paste(&self) -> Result<Option<String>> {
        {
            let mut out = io::stdout().lock();
            self.request(Operation::Paste, &mut out)?;
            out.flush()?;
        }
        let value = receive(&mut io::stdin().lock())?;
        Ok((!value.is_empty()).then_some(value))
    }

    fn copy(&self, value: &str) -> Result<()> {
        // Decline an unsupported selection locally, leaving the movie
        // and any following legitimate edit usable.
        if value.is_empty() || value.len() > LIMIT || value.contains('\0') {
            return Ok(());
        }
        let mut out = io::stdout().lock();
        self.request(Operation::Copy, &mut out)?;
        send_bytes(&mut out, value.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Fake {
        reads: Cell<usize>,
        copied: RefCell<Option<String>>,
    }

    impl TextExchange for Fake {
        fn paste(&self) -> Result<Option<String>> {
            self.reads.set(self.reads.get() + 1);
            Ok(self.copied.borrow().clone())
        }
        fn copy(&self, value: &str) -> Result<()> {
            self.copied.replace(Some(value.to_owned()));
            Ok(())
        }
    }

    fn request(index: usize, op: Operation, value: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        Remote(index).request(op, &mut bytes).unwrap();
        if matches!(op, Operation::Copy) {
            send_bytes(&mut bytes, value).unwrap();
        }
        bytes
    }

    #[test]
    fn only_a_matching_key_in_the_current_batch_can_exchange_text_once() {
        let text = Fake::default();
        let mut grants = Permissions::default();
        grants.grant(1, &Input::key(67, 2, true)); // no selection
        grants.grant(4, &Input::key(88, 2, true)); // cut
        grants.grant(9, &Input::key(45, 1, true)); // shift + insert
        let mut result = Vec::new();
        let bytes = request(4, Operation::Copy, "Żółw 🐢".as_bytes());
        grants
            .service(bytes[0], &mut &bytes[1..], &mut result, &text)
            .unwrap();
        assert!(result.is_empty());
        let bytes = request(9, Operation::Paste, &[]);
        grants
            .service(bytes[0], &mut &bytes[1..], &mut result, &text)
            .unwrap();
        assert_eq!(receive(&mut &result[..]).unwrap(), "Żółw 🐢");
        for index in [9, 1] {
            assert!(
                grants
                    .service(PASTE, &mut &u32::to_le_bytes(index)[..], &mut result, &text)
                    .is_err()
            );
        }
        assert_eq!(text.reads.get(), 1);
    }

    #[test]
    fn ordinary_keys_wrong_operation_and_wrong_ordinal_do_not_read() {
        let text = Fake::default();
        for (code, modifiers, down, index) in [
            (86, 2, false, 1u32),
            (86, 0, true, 1),
            (86, 6, true, 1),
            (67, 2, true, 1),
            (86, 2, true, 0),
            (86, 2, true, 2),
        ] {
            let mut grants = Permissions::default();
            grants.grant(1, &Input::key(code, modifiers, down));
            assert!(
                grants
                    .service(PASTE, &mut &index.to_le_bytes()[..], &mut Vec::new(), &text)
                    .is_err()
            );
        }
        assert_eq!(text.reads.get(), 0);
    }

    #[test]
    fn malformed_and_oversize_selections_never_reach_the_clipboard() {
        let text = Fake::default();
        for bytes in [
            request(3, Operation::Copy, b"a\0b"),
            request(3, Operation::Copy, &[0xff]),
            request(3, Operation::Copy, &[])[..5]
                .iter()
                .copied()
                .chain((LIMIT as u32 + 1).to_le_bytes())
                .collect(),
        ] {
            let mut grants = Permissions::default();
            grants.grant(3, &Input::key(45, 2, true));
            assert!(
                grants
                    .service(bytes[0], &mut &bytes[1..], &mut Vec::new(), &text)
                    .is_err()
            );
        }
        assert!(text.copied.borrow().is_none());
    }
}
