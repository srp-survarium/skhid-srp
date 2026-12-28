//! What a patch keeps for one match: what a movie has said or was told. The game's movies are made anew each match,
//! and a new one can stand where the last one stood, so neither its address nor the value tells that the match is
//! another: the match's close forgets all of it.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, GameCell, NoExit, Thread};

/// The matches the game has closed.
static CLOSED: GameCell<u32> = GameCell::new(0);

/// A value kept for one match: once that match has closed, there is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThisMatch<T>(Option<(u32, T)>);

impl<T: Copy> ThisMatch<T> {
    pub const NONE: ThisMatch<T> = ThisMatch(None);

    pub fn now(thread: &Thread, value: T) -> ThisMatch<T> {
        ThisMatch::in_match(CLOSED.get(thread), value)
    }

    /// The value, while its match goes on.
    pub fn of(self, thread: &Thread) -> Option<T> {
        self.read(CLOSED.get(thread))
    }

    fn in_match(closed: u32, value: T) -> ThisMatch<T> {
        ThisMatch(Some((closed, value)))
    }

    fn read(self, closed: u32) -> Option<T> {
        self.0.filter(|&(at, _)| at == closed).map(|(_, value)| value)
    }
}

/// What a movie (by its `id`, where it stands) was told last in this match.
pub type Told<T> = ThisMatch<(usize, T)>;

impl<T: Copy> Told<T> {
    /// What `movie` was told last: nothing, if another movie was told or the match has closed since.
    pub fn to(self, thread: &Thread, movie: usize) -> Option<T> {
        self.of(thread).filter(|&(told, _)| told == movie).map(|(_, value)| value)
    }
}

/// The match closes on the game.
pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    CLOSED.update(ctx.thread(), |closed| closed.wrapping_add(1));
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_kept_for_its_match_alone() {
        let kept = ThisMatch::in_match(3, 'm');
        assert_eq!(kept.read(3), Some('m'));
        assert_eq!(kept.read(4), None);
        assert_eq!(ThisMatch::<char>::NONE.read(0), None);
    }
}
