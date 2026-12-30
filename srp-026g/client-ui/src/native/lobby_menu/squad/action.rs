use super::super::action::Call;
use super::super::ids::AccountId;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Invite(String),
    /// The commander's.
    Remove(AccountId),
    Disband,
    /// A member's.
    Leave,
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Invite(name) => Call::new("invite_to_squad", [name.as_str().into()]),
            Self::Remove(account) => Call::new("remove_from_squad", [account.0.into()]),
            Self::Disband => Call::bare("disband_squad"),
            Self::Leave => Call::bare("leave_squad"),
        }
    }
}
