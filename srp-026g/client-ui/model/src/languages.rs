//! Registered languages arrive in display order. Rebinding may change
//! that order, so a pending choice follows its language name.
#![forbid(unsafe_code)]

use crate::choice::{Action, Choice, Event};
use std::cell::RefCell;
use std::rc::Rc;

struct List {
    names: Vec<Rc<str>>,
    running: usize,
    choice: Choice<usize>,
}

#[derive(Default)]
pub struct Languages(RefCell<Option<List>>);

impl Languages {
    /// An incomplete list leaves the last usable binding alone.
    pub fn bind(&self, names: Vec<Rc<str>>, saved: &str, running: &str) -> Option<usize> {
        let position = |name: &str| names.iter().position(|v| v.as_ref() == name);
        let index = position(saved)?;
        let running = position(running)?;
        if names
            .iter()
            .enumerate()
            .any(|(i, name)| name.is_empty() || names[..i].contains(name))
        {
            return None;
        }
        let choice = Choice::default();
        choice.dispatch(Event::Answer(index));
        let mut current = self.0.borrow_mut();
        let mut selected = index;
        if let Some(old) = current.as_ref()
            && let Some((before, draft)) = old.choice.edit()
            && old.names[before].as_ref() == saved
            && let Some(changed) = position(&old.names[draft])
        {
            choice.dispatch(Event::Pick(changed));
            selected = changed;
        }
        *current = Some(List {
            names,
            running,
            choice,
        });
        Some(selected)
    }

    pub fn ready(&self) -> bool {
        self.0.borrow().is_some()
    }
    pub fn pending(&self) -> bool {
        self.0
            .borrow()
            .as_ref()
            .is_some_and(|list| list.choice.pending())
    }
    pub fn restart(&self) -> bool {
        self.0
            .borrow()
            .as_ref()
            .is_some_and(|list| list.choice.saved() != Some(list.running))
    }

    pub fn pick(&self, index: usize) {
        if let Some(list) = self.0.borrow().as_ref()
            && index < list.names.len()
        {
            list.choice.dispatch(Event::Pick(index));
        }
    }

    pub fn save(&self) -> Option<Rc<str>> {
        let current = self.0.borrow();
        let list = current.as_ref()?;
        match list.choice.dispatch(Event::Save) {
            Action::Write(index) => Some(Rc::clone(&list.names[index])),
            _ => None,
        }
    }

    pub fn revert(&self) -> Option<usize> {
        let current = self.0.borrow();
        match current.as_ref()?.choice.dispatch(Event::Revert) {
            Action::Show(index) => Some(index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reordering_the_choices_cannot_save_the_wrong_language() {
        let languages = Languages::default();
        let names = || vec![Rc::from("a"), Rc::from("b"), Rc::from("c")];
        assert!(!languages.ready());
        assert_eq!(languages.bind(names(), "d", "a"), None);
        assert_eq!(languages.bind(names(), "a", "a"), Some(0));
        languages.pick(1);
        assert!(languages.pending());
        assert!(!languages.restart());
        let mut reordered = names();
        reordered.swap(0, 1);
        assert_eq!(languages.bind(reordered, "a", "a"), Some(0));
        assert_eq!(languages.save().as_deref(), Some("b"));
        assert!(languages.restart());
        assert!(!languages.pending());
        assert!(languages.save().is_none());
        assert_eq!(languages.bind(names(), "b", "b"), Some(1));
        assert!(!languages.restart());
        languages.pick(2);
        assert_eq!(languages.revert(), Some(1));
        assert!(languages.save().is_none());
    }
}
