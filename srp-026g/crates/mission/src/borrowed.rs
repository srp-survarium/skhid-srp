//! How long a man waits for a body to borrow, and when he may come in one while a short scene holds the players.
//!
//! A man whom the story brings and who has no body of his own ([`crate::bodies`]) comes in the first one that is free. The scene
//! that brings him never waits for him. All times are in milliseconds.

#[cfg(test)]
mod tests;

use crate::cutscene::BLACK_FOR;

/// So long a `bring` waits for a free body, by the story's time, which stands while a short scene holds the players. Then the
/// story goes on without him, as it does without a man of a wave.
pub const BRING_WAITS_MS: u32 = 30_000;

/// What the players see when a man is let into the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The match, each with his own picture.
    Play,
    /// A short scene's picture.
    Picture,
    /// A short scene's black, since this time of the match.
    Black { since: u32 },
}

impl Screen {
    /// Whether a man in a borrowed body may be told to stand in the match at the time `enters` of the match: never where a
    /// scene's picture would show him come.
    pub fn lets_in(self, enters: u32) -> bool {
        match self {
            Screen::Play => true,
            Screen::Picture => false,
            Screen::Black { since } => u128::from(enters.saturating_sub(since)) <= BLACK_FOR.duration().as_millis(),
        }
    }
}
