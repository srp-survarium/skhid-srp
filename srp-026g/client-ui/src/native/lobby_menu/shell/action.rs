use super::super::action::Call;
use super::message::Subsystem;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// The player opened a window of the top menu.
    Opened(Subsystem),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Opened(window) => Call::new("subsystem_activated", [window.name().into()]),
        }
    }
}
