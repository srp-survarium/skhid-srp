use super::super::action::Call;
use super::super::ids::AccountId;
use super::message::{IgnoredId, Muted};

/// What a player says of another, by the server's numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Opinion {
    Cheater,
    Swearing,
    Unsporting,
    SoldAccount,
    /// From the results only, as the next two.
    Friendly,
    Good,
    Leader,
}

impl Opinion {
    fn codes(self) -> (u32, u32) {
        match self {
            Self::Cheater => (1, 1),
            Self::Swearing => (1, 2),
            Self::Unsporting => (1, 3),
            Self::SoldAccount => (1, 4),
            Self::Friendly => (2, 1),
            Self::Good => (2, 2),
            Self::Leader => (2, 3),
        }
    }
}

/// The server's own kind beside the opinions.
const MUTE: u32 = 254;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Three letters at least. The answer is `Message::Found`.
    Search(String),
    Add(AccountId),
    AddNamed(String),
    Remove(AccountId),
    Ignore(AccountId),
    IgnoreNamed(String),
    StopIgnoring(IgnoredId),
    /// Opens a conversation.
    Talk(String),
    Say {
        of: String,
        opinion: Opinion,
    },
    /// `None` to hear them again.
    Mute {
        name: String,
        how: Option<Muted>,
    },
}

impl Action {
    pub fn call(&self) -> Call {
        let by_name = |call, name: &str| Call::new(call, [name.into()]);
        let comment = |name: &str, kind: u32, value: u32| {
            Call::new(
                "comment_about_user",
                [name.into(), kind.into(), value.into()],
            )
        };
        match self {
            Self::Search(name) => by_name("find_players", name),
            Self::Add(account) => Call::new("add_friend", [account.0.into()]),
            Self::AddNamed(name) => by_name("add_friend_name", name),
            Self::Remove(account) => Call::new("remove_friend", [account.0.into()]),
            Self::Ignore(account) => Call::new("add_ignore", [account.0.into()]),
            Self::IgnoreNamed(name) => by_name("add_ignore_name", name),
            Self::StopIgnoring(id) => Call::new("remove_ignored", [id.get().into()]),
            Self::Talk(name) => by_name("start_friend_message", name),
            Self::Say { of, opinion } => {
                let (kind, value) = opinion.codes();
                comment(of, kind, value)
            }
            Self::Mute { name, how } => comment(
                name,
                MUTE,
                match how {
                    None => 0,
                    Some(Muted::Hidden) => 1,
                    Some(Muted::Masked) => 2,
                },
            ),
        }
    }
}
