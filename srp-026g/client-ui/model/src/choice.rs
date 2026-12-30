//! Settings whose value is selected now and committed on Apply.
//! Bindings can answer synchronously, including inside the save callback.
//! An identical delayed reply refreshes labels while preserving a new edit.
#![forbid(unsafe_code)]

use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Markers {
    All,
    Kill,
    Hidden,
}

impl Markers {
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::All),
            1 => Some(Self::Kill),
            2 => Some(Self::Hidden),
            _ => None,
        }
    }

    pub const fn index(self) -> u32 {
        match self {
            Self::All => 0,
            Self::Kill => 1,
            Self::Hidden => 2,
        }
    }
    pub const fn argument(self) -> &'static str {
        match self {
            Self::All => "0",
            Self::Kill => "1",
            Self::Hidden => "2",
        }
    }
    pub fn parse(arg: &str) -> Option<Self> {
        [Self::All, Self::Kill, Self::Hidden]
            .into_iter()
            .find(|m| m.argument() == arg)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum State<T> {
    #[default]
    Waiting,
    Saved(T),
    Editing {
        saved: T,
        pick: T,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Event<T> {
    Answer(T),
    Pick(T),
    Save,
    Revert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<T> {
    None,
    Show(T),
    Write(T),
}

pub struct Choice<T>(Cell<State<T>>);

impl<T: Copy> Default for Choice<T> {
    fn default() -> Self {
        Self(Cell::new(State::Waiting))
    }
}

impl<T: Copy + Eq> Choice<T> {
    pub fn saved(&self) -> Option<T> {
        match self.0.get() {
            State::Waiting => None,
            State::Saved(saved) | State::Editing { saved, .. } => Some(saved),
        }
    }

    pub(crate) fn edit(&self) -> Option<(T, T)> {
        match self.0.get() {
            State::Editing { saved, pick } => Some((saved, pick)),
            _ => None,
        }
    }
    pub fn pending(&self) -> bool {
        self.edit().is_some()
    }

    pub fn dispatch(&self, event: Event<T>) -> Action<T> {
        use Action::{Show, Write};
        use Event::{Answer, Pick, Revert, Save};
        use State::{Editing, Saved, Waiting};
        let (next, action) = match (self.0.get(), event) {
            (state @ Editing { saved, pick }, Answer(value)) if value == saved => {
                (state, Show(pick))
            }
            (_, Answer(value)) => (Saved(value), Show(value)),
            (Waiting, _) => (Waiting, Action::None),
            (Saved(saved) | Editing { saved, .. }, Pick(pick)) => {
                let state = if pick == saved {
                    Saved(saved)
                } else {
                    Editing { saved, pick }
                };
                (state, Action::None)
            }
            (Editing { pick, .. }, Save) => (Saved(pick), Write(pick)),
            (state @ Saved(_), Save) => (state, Action::None),
            (Saved(saved) | Editing { saved, .. }, Revert) => (Saved(saved), Show(saved)),
        };
        // Finish the local transition before a Write can be answered.
        self.0.set(next);
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;
    use Markers::*;

    #[test]
    fn unchanged_answers_leave_a_draft_and_apply_writes_once() {
        let c = Choice::default();
        assert_eq!(c.dispatch(Pick(All)), Action::None);
        assert_eq!(c.dispatch(Save), Action::None);
        assert_eq!(c.saved(), None);
        assert_eq!(c.dispatch(Answer(All)), Action::Show(All));
        c.dispatch(Pick(Kill));
        assert!(c.pending());
        assert_eq!(c.dispatch(Answer(All)), Action::Show(Kill));
        assert!(c.pending());
        assert_eq!(c.dispatch(Save), Action::Write(Kill));
        assert_eq!(c.saved(), Some(Kill));
        assert!(!c.pending());
        assert_eq!(c.dispatch(Save), Action::None);
        c.dispatch(Pick(Hidden));
        assert_eq!(c.dispatch(Answer(Kill)), Action::Show(Hidden));
        assert_eq!(c.dispatch(Revert), Action::Show(Kill));
        assert_eq!(c.dispatch(Save), Action::None);
        c.dispatch(Pick(Hidden));
        assert_eq!(c.dispatch(Answer(All)), Action::Show(All));
        assert!(!c.pending());
    }

    #[test]
    fn toggle_back_cancels_the_edit() {
        let c = Choice::default();
        c.dispatch(Answer(false));
        c.dispatch(Pick(true));
        assert!(c.pending());
        c.dispatch(Pick(false));
        assert!(!c.pending());
        assert_eq!(c.dispatch(Save), Action::None);
    }

    #[test]
    fn only_three_canonical_marker_values_are_accepted() {
        for value in [All, Kill, Hidden] {
            assert_eq!(Markers::parse(value.argument()), Some(value));
            assert_eq!(Markers::from_index(value.index() as i32), Some(value));
        }
        for arg in ["", "3", "-1", "00", "1 ", "1.0"] {
            assert_eq!(Markers::parse(arg), None);
        }
    }
}
