use super::super::action::Call;
use super::super::ids::Faction;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Answered by the factions' standings, the active faction among them,
    /// and then by its missions. A refusal says nothing.
    Join(Faction),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Join(faction) => Call::new("change_quest_faction", [faction.code().into()]),
        }
    }
}
