//! Calls that change the account.
use super::super::ids::{Level, Silver};
use super::super::wire::{Fields, nonzero, one, text, uint};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Character {
    /// Skill points not spent.
    pub free_points: u32,
    pub level: Level,
    pub experience: u32,
    /// `None` at the last level.
    pub next_level: Option<NonZeroU32>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// Also a sign-in: Rooms and "Hide owned" ask for the account's own.
    Name(String),
    /// The server's silver, without what is bought and not answered yet.
    Silver(Silver),
    Character(Character),
    /// The level of the gear worn, as a room's highest level is checked.
    GearLevel(Level),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_account_name" => Ok(Self::Name(text(one(args)?)?)),
            // The gold beside it is no longer anyone's.
            "set_account_money" => {
                let money = Fields::of(one(args)?)?;
                Ok(Self::Silver(Silver(money.uint("generic_money")?)))
            }
            "fill_char_info" => {
                let info = Fields::of(one(args)?)?;
                Ok(Self::Character(Character {
                    free_points: info.uint("points_available")?,
                    level: Level(info.uint("points_unlocked")?),
                    experience: info.uint("experience_current")?,
                    next_level: info.read("experience_next_level", nonzero)?,
                }))
            }
            "set_equipment_level" => Ok(Self::GearLevel(Level(uint(one(args)?)?))),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    #[test]
    fn the_last_level_has_no_next() {
        let info = object([
            ("points_available", 2u32.into()),
            ("points_unlocked", 99u32.into()),
            ("experience_current", 1500u32.into()),
            ("experience_next_level", 2000u32.into()),
        ]);
        let parse = |info: &Value| Message::parse("fill_char_info", std::slice::from_ref(info));
        let Ok(Message::Character(character)) = parse(&info) else {
            panic!()
        };
        assert_eq!(character.level, Level(99));
        assert_eq!(character.next_level, NonZeroU32::new(2000));
        let last = with(&info, "experience_next_level", Some(0u32.into()));
        let Ok(Message::Character(character)) = parse(&last) else {
            panic!()
        };
        assert_eq!(character.next_level, None);
        needs_every_member(&info, parse);
    }

    #[test]
    fn money_is_the_silver_of_the_two() {
        let money = object([
            ("generic_money", 4_000_000_000u32.into()),
            ("premium_money", 0u32.into()),
        ]);
        assert_eq!(
            Message::parse("set_account_money", &[money]),
            Ok(Message::Silver(Silver(4_000_000_000)))
        );
        assert_eq!(
            Message::parse("set_account_name", &[1u32.into()]),
            Err(Fault::Argument)
        );
    }
}
