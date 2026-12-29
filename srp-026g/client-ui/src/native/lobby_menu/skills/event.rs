//! What happens to the skills.
use super::super::ids::{BranchId, Level, SkillId};
use super::super::kits::loadouts::{Build, Loadouts};
use super::message::Message;

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// A tree's tab.
    Open(BranchId),
    /// A left click on a skill: a point more.
    Pick(SkillId),
    /// A right click on it: a point back.
    TakeBack(SkillId),
    /// The pointer left the skill it was on.
    Leave,
    Confirm,
    /// Also the window's closing, by any way: nothing stays picked in it.
    Cancel,
    /// Takes the open tree's points back.
    Reset,
    /// A build's button.
    Choose(Build),
    /// A skill's icon pressed in the picker of a build: it names the build
    /// from now on, and pressed again no longer.
    Name(Build, SkillId),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event<'a> {
    Game(Message),
    /// `fill_char_info`: a point for every level, in each build.
    Level(Level),
    Loadouts(&'a Loadouts),
    Input(Input),
}
