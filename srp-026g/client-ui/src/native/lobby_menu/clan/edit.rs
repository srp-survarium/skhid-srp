//! A change beside what the clan has.

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Edit<T> {
    /// No change: the clan's own is shown.
    #[default]
    Saved,
    /// Made and not confirmed.
    Open(T),
    /// Confirmed. What the clan has next is the answer.
    Sent(T),
}

impl<T> Edit<T> {
    /// What is shown in place of the clan's own.
    pub fn shown(&self) -> Option<&T> {
        match self {
            Self::Saved => None,
            Self::Open(change) | Self::Sent(change) => Some(change),
        }
    }

    pub fn open(&self) -> Option<&T> {
        match self {
            Self::Open(change) => Some(change),
            Self::Saved | Self::Sent(_) => None,
        }
    }

    /// `keep` takes out of a change what is none any more, and says whether
    /// any is left.
    pub(super) fn retain(&mut self, keep: impl FnOnce(&mut T) -> bool) {
        if let Self::Open(change) | Self::Sent(change) = self
            && !keep(change)
        {
            *self = Self::Saved;
        }
    }

    pub(super) fn cancel(&mut self) {
        if matches!(self, Self::Open(_)) {
            *self = Self::Saved;
        }
    }

    pub(super) fn send(&mut self) {
        *self = match std::mem::take(self) {
            Self::Open(change) => Self::Sent(change),
            other => other,
        };
    }

    /// The server took it or refused it.
    pub(super) fn answered(&mut self) {
        if matches!(self, Self::Sent(_)) {
            *self = Self::Saved;
        }
    }
}

/// The clan's message of the day.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Daily {
    saved: String,
    edit: Edit<String>,
}

impl Daily {
    pub fn shown(&self) -> &str {
        self.edit.shown().unwrap_or(&self.saved)
    }

    /// Typed and not confirmed.
    pub fn is_open(&self) -> bool {
        self.edit.open().is_some()
    }

    /// What Confirm sends. The game sends no empty message (0x2A2537).
    pub(super) fn typed(&self) -> Option<&String> {
        self.edit.open().filter(|text| !text.is_empty())
    }

    /// What the player types stays under another's new message.
    pub(super) fn told(&mut self, text: String) {
        self.saved = text;
        self.edit.answered();
    }

    pub(super) fn change(&mut self, text: String) {
        // One under way is what the clan has soon.
        let back = text == self.saved && !matches!(self.edit, Edit::Sent(_));
        self.edit = if back { Edit::Saved } else { Edit::Open(text) };
    }

    pub(super) fn send(&mut self) {
        match self.typed() {
            Some(_) => self.edit.send(),
            None => self.edit.cancel(),
        }
    }

    pub(super) fn cancel(&mut self) {
        self.edit.cancel();
    }

    pub(super) fn refused(&mut self) {
        self.edit.answered();
    }
}
