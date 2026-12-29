//! What another player asks, by `add_important_message`, and its end.
//! The ids are one space, so the end of one names no kind.
use super::super::ids::MessageId;
use super::super::wire::{Fields, one, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Friend,
    Squad,
    Clan,
    ClanTeam,
}

impl Kind {
    pub fn code(self) -> u32 {
        match self {
            Self::Friend => 0,
            Self::Squad => 1,
            Self::Clan => 3,
            Self::ClanTeam => 4,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Invitation {
    pub id: MessageId,
    pub kind: Kind,
    /// With the clan's tag: `[VG] name`.
    pub sender: String,
    pub text: String,
}

impl Invitation {
    pub fn read(kind: Kind, row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: MessageId(row.uint("id")?),
            kind,
            sender: row.text("sender_name")?,
            text: row.text("message_body")?,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Received(Invitation),
    /// It was answered.
    Gone(MessageId),
}

impl Message {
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
