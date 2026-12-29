use super::super::action::Call;
use super::super::ids::Faction;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Join(Faction),
    /// Another faction's tab was opened.
    Looked,
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Join(faction) => Call::new("change_quest_faction", [faction.code().into()]),
            Self::Looked => Call::bare("quest_faction_selected"),
        }
    }
}
