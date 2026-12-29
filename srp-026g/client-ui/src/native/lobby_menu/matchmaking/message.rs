//! Calls to the match settings and the search panel.
use super::super::ids::Grade;
use super::super::wire::{flag, one, rows, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Waiting {
    pub grade: Grade,
    pub players: u32,
}

/// A text in place of the search.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Status {
    /// The match is found: nothing in the lobby may change any more.
    Found(String),
    /// The squad is not ready.
    Blocked(String),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    SettingsAllowed(bool),
    Searching(bool),
    /// The clock starts again from these seconds.
    Clock(u32),
    /// Who waits, by grade.
    Waiting(Vec<Waiting>),
    /// The grades searched among, both of them in.
    Range {
        from: Grade,
        to: Grade,
    },
    Status(Status),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "allow_match_making_settings" => Ok(Self::SettingsAllowed(flag(one(args)?)?)),
            "show_match_making" => Ok(Self::Searching(flag(one(args)?)?)),
            "set_mm_current_time" => Ok(Self::Clock(uint(one(args)?)?)),
            "set_mm_search_properties" => rows(one(args)?, |row| {
                Ok(Waiting {
                    grade: row.read("level", Grade::read)?,
                    players: row.uint("value")?,
                })
            })
            .map(Self::Waiting),
            "set_mm_search_range" => match args {
                [from, to] => Ok(Self::Range {
                    from: Grade::read(from)?,
                    to: Grade::read(to)?,
                }),
                _ => Err(Fault::Argument),
            },
            // The game's two calls of it differ in their number of arguments.
            "set_mm_sync_state" => match args {
                [found] => Ok(Self::Status(Status::Found(text(found)?))),
                [blocked, leave] if uint(leave)? == 1 => {
                    Ok(Self::Status(Status::Blocked(text(blocked)?)))
                }
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object};
    use super::*;

    /// 0x225345 and 0x22545D.
    #[test]
    fn a_found_match_and_an_unready_squad_are_told_by_the_second_argument() {
        let parse = |args: &[Value]| Message::parse("set_mm_sync_state", args);
        assert_eq!(
            parse(&["Match found".into()]),
            Ok(Message::Status(Status::Found("Match found".into())))
        );
        assert_eq!(
            parse(&["Not ready".into(), 1u32.into()]),
            Ok(Message::Status(Status::Blocked("Not ready".into())))
        );
        for bad in [
            &[] as &[Value],
            &["x".into(), 0u32.into()],
            &["x".into(), true.into()],
            &["x".into(), 1u32.into(), 1u32.into()],
        ] {
            assert_eq!(parse(bad), Err(Fault::Argument), "{bad:?}");
        }
    }

    #[test]
    fn who_waits_is_a_list_by_level() {
        let row = object([("level", 20u32.into()), ("value", 3u32.into())]);
        let parse = |row: &Value| {
            Message::parse(
                "set_mm_search_properties",
                &[Value::List(vec![row.clone()])],
            )
        };
        assert_eq!(
            parse(&row),
            Ok(Message::Waiting(vec![Waiting {
                grade: Grade::new(20),
                players: 3
            }]))
        );
        needs_every_member(&row, parse);
        assert_eq!(
            Message::parse("set_mm_search_properties", &[row]),
            Err(Fault::Argument)
        );
    }
}
