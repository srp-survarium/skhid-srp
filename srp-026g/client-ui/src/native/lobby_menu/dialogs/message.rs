//! Calls that open a dialog, or answer the one that is open.
use super::super::ids::{MessageId, Silver};
use super::super::wire::{Fields, flag, none, nonzero, one, text, uint};
use crate::Value;
use std::cmp::Ordering;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// Seven days, of which one runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DailyBonus {
    /// From 1.
    pub day: NonZeroU32,
    /// The running day's part is done.
    pub completed: bool,
    /// What was played of each day.
    pub progress: Vec<u32>,
}

/// A day of the seven stands before, at or after the running one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum When {
    Past,
    Running,
    Ahead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Day {
    pub when: When,
    /// Of `VICTORIES`.
    pub progress: u32,
}

impl Day {
    /// That fill a day.
    pub const VICTORIES: u32 = 3;

    /// It has its tick.
    pub fn is_done(self) -> bool {
        match self.when {
            When::Past => true,
            When::Running => self.progress == Self::VICTORIES,
            When::Ahead => false,
        }
    }
}

impl DailyBonus {
    pub fn days(&self) -> impl Iterator<Item = Day> {
        let when = |number: u32| match number.cmp(&self.day.get()) {
            Ordering::Less => When::Past,
            Ordering::Equal => When::Running,
            Ordering::Greater => When::Ahead,
        };
        (1..)
            .zip(&self.progress)
            .map(move |(number, &progress)| Day {
                when: when(number),
                progress,
            })
    }
}

/// The server's word on a name typed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct NameCheck {
    pub name: String,
    pub verdict: Result<(), String>,
}

impl NameCheck {
    /// The three calls of this kind: a flag, the name, why not.
    pub fn read(args: &[Value]) -> Reply<Self> {
        let [accepted, name, why] = args else {
            return Err(Fault::Argument);
        };
        let why = text(why)?;
        Ok(Self {
            name: text(name)?,
            verdict: if flag(accepted)? { Ok(()) } else { Err(why) },
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// A text with OK. Without an id nobody waits for the OK.
    Tell {
        id: Option<MessageId>,
        text: String,
    },
    /// A question with yes and no.
    Ask {
        id: MessageId,
        text: String,
    },
    NameCost(Silver),
    NameChecked(NameCheck),
    /// Kept for `ShowDailyBonus`.
    DailyBonus(DailyBonus),
    ShowDailyBonus,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_change_name_cost" => Ok(Self::NameCost(Silver(uint(one(args)?)?))),
            "handle_nickname_validation" => NameCheck::read(args).map(Self::NameChecked),
            "set_daily_bonus_data" => {
                let bonus = Fields::of(one(args)?)?;
                Ok(Self::DailyBonus(DailyBonus {
                    day: bonus.read("current_day", nonzero)?.ok_or(Fault::Argument)?,
                    completed: bonus.flag("completed")?,
                    progress: bonus.rows("data", |day| day.uint("progress"))?,
                }))
            }
            "show_daily_reward_window" => none(args, Self::ShowDailyBonus),
            _ => Err(Fault::UnknownMethod),
        }
    }

    /// `debug` of `show_system_message`.
    pub fn tell(id: Option<MessageId>, body: &Value) -> Reply<Self> {
        Ok(Self::Tell {
            id,
            text: text(body)?,
        })
    }

    /// `ask_system_message` of it. An answer needs the question's id.
    pub fn ask(id: Option<MessageId>, body: &Value) -> Reply<Self> {
        Ok(Self::Ask {
            id: id.ok_or(Fault::Argument)?,
            text: text(body)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    #[test]
    fn a_name_is_taken_or_refused_for_a_reason() {
        let parse = |accepted: bool, why: &str| {
            Message::parse(
                "handle_nickname_validation",
                &[accepted.into(), "Stalker".into(), why.into()],
            )
        };
        let checked = |verdict| {
            Ok(Message::NameChecked(NameCheck {
                name: "Stalker".into(),
                verdict,
            }))
        };
        assert_eq!(parse(true, ""), checked(Ok(())));
        assert_eq!(parse(false, "Taken"), checked(Err("Taken".into())));
        assert_eq!(
            Message::parse("handle_nickname_validation", &[true.into()]),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn a_day_is_done_when_it_is_past_or_has_its_victories() {
        let done = |day: u32, progress: &[u32]| -> Vec<bool> {
            let bonus = DailyBonus {
                day: NonZeroU32::new(day).unwrap(),
                completed: false,
                progress: progress.to_vec(),
            };
            bonus.days().map(Day::is_done).collect()
        };
        assert_eq!(done(2, &[1, 2, 0]), [true, false, false]);
        assert_eq!(done(3, &[3, 3, 3]), [true, true, true]);
        assert_eq!(done(1, &[3, 3]), [true, false]);
    }

    /// 0x229540. The item beside the days is no longer given.
    #[test]
    fn the_daily_bonus_is_a_list_of_days() {
        let day = |n: u32| object([("progress", n.into())]);
        let row = object([
            ("current_day", 2u32.into()),
            ("completed", false.into()),
            ("data", Value::List(vec![day(3), day(1), day(0)])),
        ]);
        let parse = |row: &Value| Message::parse("set_daily_bonus_data", std::slice::from_ref(row));
        assert_eq!(
            parse(&row),
            Ok(Message::DailyBonus(DailyBonus {
                day: NonZeroU32::new(2).unwrap(),
                completed: false,
                progress: vec![3, 1, 0],
            }))
        );
        needs_every_member(&row, parse);
        assert!(parse(&with(&row, "current_day", Some(0u32.into()))).is_err());
        assert!(parse(&with(&row, "reward_item", Some(object([])))).is_ok());
    }
}
