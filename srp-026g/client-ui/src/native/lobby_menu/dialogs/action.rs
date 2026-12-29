use super::super::action::Call;
use super::super::ids::MessageId;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    CheckName(String),
    ChangeName(String),
    /// The game's question answered.
    Answer {
        id: MessageId,
        yes: bool,
    },
    /// The OK of any box. One that came without an id has the lobby's own
    /// number, which the game does not look for.
    Seen(MessageId),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::CheckName(name) => {
                Call::new("request_nickname_validation", [name.as_str().into()])
            }
            // The second was the currency.
            Self::ChangeName(name) => Call::new(
                "change_player_nickname",
                [name.as_str().into(), 0u32.into()],
            ),
            Self::Answer { id, yes } => {
                Call::new("system_message_clicked", [id.0.into(), (*yes).into()])
            }
            Self::Seen(id) => Call::new("system_message_ok_clicked", [id.0.into()]),
        }
    }
}
