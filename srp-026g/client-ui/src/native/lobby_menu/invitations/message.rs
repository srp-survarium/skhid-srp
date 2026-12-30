//! What another player asks, by `add_important_message`, and its end.
//! The ids are one space, so the end of one does not say of what.
use super::super::ids::MessageId;
use super::super::wire::{Fields, one, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// What one is asked into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Group {
    Squad,
    Clan,
    ClanTeam,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Friend,
    Group(Group),
}

impl Kind {
    pub fn code(self) -> u32 {
        match self {
            Self::Friend => 0,
            Self::Group(Group::Squad) => 1,
            Self::Group(Group::Clan) => 3,
            Self::Group(Group::ClanTeam) => 4,
        }
    }
}

/// Another wants to be friends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Request {
    pub id: MessageId,
    /// With the clan's tag: `[VG] name`.
    pub sender: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Invite {
    pub id: MessageId,
    pub group: Group,
    /// With the clan's tag: `[VG] name`.
    pub sender: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    Asked(Request),
    Invited(Invite),
    /// It was answered: the first thing the game does with an answer
    /// (0x28C5E0). Nothing else ends one.
    Gone(MessageId),
}

impl Message {
    pub fn asked(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self::Asked(Request {
            id: MessageId(row.uint("id")?),
            sender: row.text("sender_name")?,
            text: row.text("message_body")?,
        }))
    }

    pub fn invited(group: Group, row: &Fields<'_>) -> Reply<Self> {
        Ok(Self::Invited(Invite {
            id: MessageId(row.uint("id")?),
            group,
            sender: row.text("sender_name")?,
            text: row.text("message_body")?,
        }))
    }

    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "remove_important_message" => Ok(Self::Gone(MessageId(uint(one(args)?)?))),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answered_invitation_is_named_by_its_id() {
        assert_eq!(
            Message::parse("remove_important_message", &[41u32.into()]),
            Ok(Message::Gone(MessageId(41)))
        );
        assert_eq!(
            Message::parse("remove_important_message", &[]),
            Err(Fault::Argument)
        );
    }
}
