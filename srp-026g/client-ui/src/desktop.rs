//! Clipboard text is available only within the initiating edit.
#![forbid(unsafe_code)]
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
};

#[derive(Default)]
enum Transfer {
    #[default]
    Idle,
    Paste(String),
    Copy(Option<String>),
}

#[derive(Clone, Default)]
pub(crate) struct Clipboard(Rc<RefCell<Transfer>>);

struct Session<'a>(&'a RefCell<Transfer>);

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.0.replace(Transfer::Idle);
    }
}

impl Clipboard {
    pub fn paste<T>(&self, text: String, edit: impl FnOnce() -> T) -> T {
        self.0.replace(Transfer::Paste(text));
        let _session = Session(&self.0);
        edit()
    }

    pub fn copy<T>(&self, edit: impl FnOnce() -> T) -> (T, Option<String>) {
        self.0.replace(Transfer::Copy(None));
        let _session = Session(&self.0);
        let result = edit();
        let Transfer::Copy(text) = self.0.take() else {
            return (result, None);
        };
        (result, text)
    }

    pub fn set(&self, value: String) {
        if let Transfer::Copy(text) = &mut *self.0.borrow_mut() {
            *text = Some(value);
        }
    }

    pub fn text(&self) -> String {
        match &*self.0.borrow() {
            Transfer::Paste(text) => text.clone(),
            _ => String::new(),
        }
    }
}

/// Supplied by the owner of the input event.
pub(crate) trait TextExchange {
    fn paste(&self) -> crate::Result<Option<String>>;
    fn copy(&self, value: &str) -> crate::Result<()>;
}

/// Text a movie copied, on its way to the system. Writing the clipboard
/// sends its last owner a message. Our last owner is the game's window,
/// whose thread may be waiting for the movie's worker at that moment, so
/// the worker never writes: it leaves the text here for that thread.
/// A later copy replaces one not yet taken.
#[derive(Clone, Default)]
pub(crate) struct Copied(Arc<Mutex<Option<String>>>);

impl Copied {
    fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// Called on the thread that sends the movie its input.
    pub(crate) fn publish(&self) {
        if let Some(text) = self.take() {
            #[cfg(windows)]
            crate::clipboard::write_text(&text);
            #[cfg(not(windows))]
            drop(text);
        }
    }
}

/// The movie worker's side of the system clipboard.
pub(crate) struct SystemText<'a>(pub &'a Copied);

impl TextExchange for SystemText<'_> {
    fn paste(&self) -> crate::Result<Option<String>> {
        #[cfg(windows)]
        return Ok(crate::clipboard::read_text().filter(|value| !value.is_empty()));
        #[cfg(not(windows))]
        Ok(None)
    }

    fn copy(&self, value: &str) -> crate::Result<()> {
        *self.0.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(value.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_scoped_edit_can_transfer_text() {
        let clipboard = Clipboard::default();
        clipboard.set("ignored".into());
        assert_eq!(clipboard.text(), "");
        clipboard.paste("Гравець".into(), || {
            assert_eq!(clipboard.text(), "Гравець");
            clipboard.set("ignored".into());
        });
        assert_eq!(clipboard.text(), "");
        let (_, text) = clipboard.copy(|| {
            assert_eq!(clipboard.text(), "");
            clipboard.set("copied".into());
        });
        assert_eq!(text.as_deref(), Some("copied"));
        assert_eq!(clipboard.text(), "");
    }

    #[test]
    fn a_copy_waits_for_its_taker_and_only_the_last_one_is_kept() {
        let copied = Copied::default();
        let worker = SystemText(&copied);
        worker.copy("first").unwrap();
        worker.copy("second").unwrap();
        assert_eq!(copied.take().as_deref(), Some("second"));
        assert_eq!(copied.take(), None);
    }
}
