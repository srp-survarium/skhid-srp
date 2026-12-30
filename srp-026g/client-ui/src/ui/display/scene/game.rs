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
    /// Hands on what the game told the movie, in its order. The screen reads
    /// it with the parser of its ordinary calls and applies it itself:
    /// nothing is delivered into a screen that is running.
    pub fn hear(&self, mut hear: impl FnMut(Told<'_>) -> Reply<()>) -> Reply<()> {
        self.replies.iter().try_for_each(|reply| {
            let request = reply.request().map_err(|_| Fault::Target)?;
            Told::hear(&request, &mut hear).unwrap_or(Err(Fault::Target))
        })
    }
}

impl Scene<'_> {
    /// Calls the game and waits for its answer.
    pub fn ask(&self, name: &str, args: &[Value]) -> Answer {
        let (value, replies) = self.0.callbacks.call(name, args);
        Answer { value, replies }
    }
}
