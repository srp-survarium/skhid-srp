//! What a screen asks of the game.
use super::*;
use crate::{Value, ui::Told};

/// The game's answer to one call: its value, and what it told the movie
/// before it returned.
pub(crate) struct Answer {
    #[allow(dead_code, reason = "the login's calls have no answer")]
    pub value: Value,
    replies: Vec<crate::Reply>,
}

impl Answer {
    /// In the order the game made them. The screen reads them with the
    /// parser of its ordinary calls and applies them itself: nothing is
    /// delivered into a screen that is running.
    pub fn told(&self) -> impl Iterator<Item = Reply<Told<'_>>> {
        self.replies
            .iter()
            .map(|reply| Told::of(reply).ok_or(Fault::Target))
    }
}

impl Scene<'_> {
    /// Calls the game and waits for its answer.
    pub fn ask(&self, name: &str, args: &[Value]) -> Answer {
        let (value, replies) = self.0.callbacks.call(name, args);
        Answer { value, replies }
    }
}
