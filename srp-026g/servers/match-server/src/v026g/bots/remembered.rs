//! What a man of a mission who has left the match alive still knows when he comes back.

use super::alert::Man;
use super::plays::round;

#[derive(Clone, Debug)]
pub(crate) struct Remembered {
    /// His awareness, how watchful it has left him with it.
    pub(super) man: Man,
    /// Where he was on his round.
    pub(super) round: Option<round::Resume>,
}
