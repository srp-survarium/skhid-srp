//! The game owns the window and cursor. Forward the AVM's hit-test result
//! to the same menu callback that normally receives MouseCursorEvent.
//! A script cannot initiate a system clipboard transfer. A text editing
//! event lends this backend a single transfer and takes it back on return.
#![forbid(unsafe_code)]

use crate::{Callbacks, Movie, Value};
use ruffle_core::tag_utils::SwfMovie;
use ruffle_core::{
    backend::ui::{
        DialogResultFuture, FileFilter, FontDefinition, FullscreenError, LanguageIdentifier,
        MouseCursor, US_ENGLISH, UiBackend,
    },
    font::FontQuery,
};
use std::{
    cell::{OnceCell, RefCell},
    rc::Rc,
    sync::Arc,
};

/// The movie's own faces, for fields that name one of its families
/// without asking for embedded fonts (movie/fonts.rs). The movie is
/// known once its player is built.
#[derive(Default)]
pub(crate) struct OwnFonts {
    pub faces: crate::movie::Fonts,
    pub movie: OnceCell<Arc<SwfMovie>>,
}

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

    fn set(&self, value: String) {
        if let Transfer::Copy(text) = &mut *self.0.borrow_mut() {
            *text = Some(value);
        }
    }

    fn text(&self) -> String {
        match &*self.0.borrow() {
            Transfer::Paste(text) => text.clone(),
            _ => String::new(),
        }
    }
}

/// Supplied only by the input owner. The lobby worker has no access to
/// the game's foreground window and requests a single edit by ordinal.
pub(crate) trait TextExchange {
    fn paste(&self) -> crate::Result<Option<String>>;
    fn copy(&self, value: &str) -> crate::Result<()>;
}

pub(crate) struct SystemText;

impl TextExchange for SystemText {
    fn paste(&self) -> crate::Result<Option<String>> {
        #[cfg(windows)]
        return Ok(crate::clipboard::read_text().filter(|value| !value.is_empty()));
        #[cfg(not(windows))]
        Ok(None)
    }

    fn copy(&self, value: &str) -> crate::Result<()> {
        #[cfg(windows)]
        crate::clipboard::write_text(value);
        #[cfg(not(windows))]
        let _ = value;
        Ok(())
    }
}

pub(crate) struct Desktop {
    pub kind: Movie,
    pub callbacks: Rc<dyn Callbacks>,
    pub clipboard: Clipboard,
    pub fonts: Rc<OwnFonts>,
}

impl UiBackend for Desktop {
    fn set_mouse_cursor(&mut self, cursor: MouseCursor) {
        if matches!(self.kind, Movie::LoginMenu | Movie::LobbyMenu) {
            let frame = match cursor {
                MouseCursor::Arrow => 1.,
                MouseCursor::IBeam => 6.,
                MouseCursor::Hand | MouseCursor::Grab => 2.,
            };
            self.callbacks
                .call("set_mouse_cursor", &[Value::Number(frame)]);
        }
    }

    fn mouse_visible(&self) -> bool {
        true
    }
    fn set_mouse_visible(&mut self, _: bool) {}

    fn clipboard_content(&mut self) -> String {
        self.clipboard.text()
    }

    fn set_clipboard_content(&mut self, value: String) {
        self.clipboard.set(value);
    }

    // Window policy and localized strings come from the game. Keep
    // embedded fonts and decline file pickers, downloads and video.
    fn set_fullscreen(&mut self, _: bool) -> Result<(), FullscreenError> {
        Ok(())
    }
    fn display_root_movie_download_failed_message(&self, _: bool, _: String) {}
    fn message(&self, _: &str) {}
    fn open_virtual_keyboard(&self) {}
    fn close_virtual_keyboard(&self) {}
    fn language(&self) -> LanguageIdentifier {
        US_ENGLISH.clone()
    }
    fn display_unsupported_video(&self, _: url::Url) {}
    fn load_device_font(&self, query: &FontQuery, register: &mut dyn FnMut(FontDefinition)) {
        if let Some(movie) = self.fonts.movie.get() {
            self.fonts.faces.offer(
                movie,
                &query.lowercase_name,
                query.is_bold,
                query.is_italic,
                register,
            );
        }
    }
    fn sort_device_fonts(
        &self,
        _: &FontQuery,
        _: &mut dyn FnMut(FontDefinition),
    ) -> Vec<FontQuery> {
        Vec::new()
    }
    fn display_file_open_dialog(&mut self, _: Vec<FileFilter>) -> Option<DialogResultFuture> {
        None
    }
    fn display_file_save_dialog(&mut self, _: String, _: String) -> Option<DialogResultFuture> {
        None
    }
    fn close_file_dialog(&mut self) {}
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
}
