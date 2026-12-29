//! A change that waits for Apply.
#![forbid(unsafe_code)]

/// The value the game has saved, and the one its control shows. They are
/// the same but for a change the player has not applied.
#[derive(Clone, PartialEq, Debug)]
pub struct Draft<T> {
    saved: T,
    shown: T,
}

impl<T: Clone + PartialEq> Draft<T> {
    pub fn new(saved: T) -> Self {
        Self {
            shown: saved.clone(),
            saved,
        }
    }

    pub fn saved(&self) -> &T {
        &self.saved
    }

    pub fn shown(&self) -> &T {
        &self.shown
    }

    pub fn changed(&self) -> bool {
        self.saved != self.shown
    }

    pub fn pick(&mut self, value: T) {
        self.shown = value;
    }

    /// The game says what is saved, on its own or in answer to anything. A
    /// value it says again leaves a change alone. Another one means the
    /// change was made to something that is no more, and takes its place.
    pub fn told(&mut self, saved: T) {
        if saved != self.saved {
            *self = Self::new(saved);
        }
    }

    /// The change is the saved value from here on, before the game is told
    /// and answers. `None` without a change.
    pub fn apply(&mut self) -> Option<T> {
        self.changed().then(|| {
            self.saved = self.shown.clone();
            self.shown.clone()
        })
    }

    pub fn cancel(&mut self) {
        self.shown = self.saved.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_said_again_leaves_a_change_and_apply_writes_it_once() {
        let mut draft = Draft::new(0);
        draft.pick(1);
        draft.told(0);
        assert_eq!((*draft.shown(), draft.changed()), (1, true));
        assert_eq!(draft.apply(), Some(1));
        assert_eq!((*draft.saved(), draft.changed()), (1, false));
        assert_eq!(draft.apply(), None);
        draft.pick(2);
        draft.told(1);
        assert_eq!(*draft.shown(), 2);
        draft.cancel();
        assert_eq!((*draft.shown(), draft.apply()), (1, None));
        draft.pick(2);
        draft.told(0);
        assert_eq!((*draft.shown(), draft.changed()), (0, false));
    }

    #[test]
    fn a_change_back_to_the_saved_value_is_none() {
        let mut draft = Draft::new(false);
        draft.pick(true);
        draft.pick(false);
        assert!(!draft.changed());
        assert_eq!(draft.apply(), None);
    }
}
