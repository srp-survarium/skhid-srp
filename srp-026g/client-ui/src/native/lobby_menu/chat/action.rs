use super::super::action::Call;
use crate::game::{Channel, TabId};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Answered with whether it was sent: the line typed is kept if not.
    Say {
        text: String,
        channel: Channel,
    },
    /// All keys are the chat's until `Leave`.
    Enter,
    Leave,
    Close(TabId),
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Say { text, channel } => {
                let mut args = vec![text.as_str().into(), channel.code().into()];
                if let Channel::Private(tab) = channel {
                    args.push(tab.get().into());
                }
                Call::new("skhidChat", args)
            }
            Self::Enter => Call::bare("chat_enter_start"),
            Self::Leave => Call::bare("chat_enter_cancel"),
            Self::Close(tab) => Call::new("chat_tab_close", [tab.get().into()]),
        }
    }
}
