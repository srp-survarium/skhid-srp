//! What happens to the window of another player's kits.
use super::super::ids::BranchId;
use super::super::rooms::event::Who;
use super::message::Message;

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// A kit's tab, by its place.
    Kit(usize),
    /// The Skills button, or the cross of the skills beside the window.
    Skills,
    /// The tab of a tree there.
    Branch(BranchId),
    /// The window's button, Enter or Esc.
    Close,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// `player_menu::Chosen::Information`, from any menu.
    Ask(Who),
    /// The results opened over the place it was asked from, or closed.
    Results,
    /// The movie's clock moved.
    Clock,
    Input(Input),
}
