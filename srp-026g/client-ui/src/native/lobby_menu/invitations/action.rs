use super::super::action::Call;
use super::super::ids::MessageId;
use super::message::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Answer {
        id: MessageId,
        kind: Kind,
        accept: bool,
    },
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Answer { id, kind, accept } => Call::new(
                "important_message_read",
                [id.0.into(), u32::from(!accept).into(), kind.code().into()],
            ),
        }
    }
}
