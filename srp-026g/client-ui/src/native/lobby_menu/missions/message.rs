//! Calls to the missions window.
use super::super::ids::{DictId, Faction};
use super::super::wire::{Fields, none, nonzero, number, one};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// A mission the account was given, one of its kind among several.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct MissionId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reward {
    Experience(u32),
    Reputation(u32),
    Silver(u32),
    Item { dict: DictId, count: u32 },
    Rating(u32),
    SkillPoints(u32),
}

impl Reward {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let amount = row.uint("amount")?;
        Ok(match row.uint("type")? {
            0 => Self::Experience(amount),
            1 => Self::Reputation(amount),
            2 => Self::Silver(amount),
            3 => Self::Item {
                dict: row.read("param", DictId::read)?,
                count: amount,
            },
            4 => Self::Rating(amount),
            5 => Self::SkillPoints(amount),
            _ => return Err(Fault::Argument),
        })
    }
}

/// `create_quest_ui_message`'s object, 0x28DEE0.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Mission {
    pub id: MissionId,
    pub faction: Faction,
    pub title: String,
    pub text: String,
    pub icon: u32,
    /// Offered, not taken.
    pub proposed: bool,
    pub tasks: Vec<String>,
    pub rewards: Vec<Reward>,
    /// Minutes, `None` for one without an end.
    pub left: Option<NonZeroU32>,
}

impl Mission {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: MissionId(row.uint("id")?),
            faction: row.read("faction_id", Faction::read)?,
            title: row.text("quest_label")?,
            text: row.text("text")?,
            icon: row.uint("quest_icon")?,
            proposed: row.flag("proposal")?,
            tasks: row.rows("tasks", |task| task.text("text"))?,
            rewards: row.rows("reward", Reward::read)?,
            left: row.read("time_limit", nonzero)?,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Add(Mission),
    Clear,
    /// Whose missions the player does, `None` before a faction is joined.
    Active(Option<Faction>),
    /// What the rewards shown are multiplied by.
    Multipliers {
        reputation: f64,
        silver: f64,
    },
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "add_quest" => Mission::read(&Fields::of(one(args)?)?).map(Self::Add),
            "clear_quests" => none(args, Self::Clear),
            "set_quest_active_faction" => Faction::or_none(one(args)?).map(Self::Active),
            "set_quest_reward_multiplier" => match args {
                [reputation, silver] => Ok(Self::Multipliers {
                    reputation: number(reputation)?,
                    silver: number(silver)?,
                }),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    /// A mission as 0x28DEE0 builds it.
    pub(crate) fn mission_row() -> Value {
        let reward = |kind: u32, param: u32, amount: u32| {
            object([
                ("type", kind.into()),
                ("param", param.into()),
                ("amount", amount.into()),
            ])
        };
        object([
            ("id", 12u32.into()),
            ("dict_id", 301u32.into()),
            ("text", "Win twice".into()),
            ("quest_label", "Two wins".into()),
            ("faction_id", 2u32.into()),
            ("quest_icon", 4u32.into()),
            ("proposal", false.into()),
            (
                "reward",
                Value::List(vec![reward(2, 0, 500), reward(3, 69, 1)]),
            ),
            (
                "tasks",
                Value::List(vec![object([("text", "Matches won 0/2".into())])]),
            ),
            ("time_limit", 90.into()),
        ])
    }

    #[test]
    fn a_mission_is_read_whole() {
        let parse = |row: &Value| Message::parse("add_quest", std::slice::from_ref(row));
        let Ok(Message::Add(mission)) = parse(&mission_row()) else {
            panic!()
        };
        assert_eq!(mission.faction, Faction::BlackMarket);
        assert_eq!(mission.tasks, ["Matches won 0/2"]);
        assert_eq!(
            mission.rewards,
            [
                Reward::Silver(500),
                Reward::Item {
                    dict: dict(69),
                    count: 1
                }
            ]
        );
        assert_eq!(mission.left, NonZeroU32::new(90));
        let endless = with(&mission_row(), "time_limit", Some(0.into()));
        let Ok(Message::Add(mission)) = parse(&endless) else {
            panic!()
        };
        assert_eq!(mission.left, None);
        // Its kind is the one member nothing here reads.
        assert!(parse(&with(&mission_row(), "dict_id", None)).is_ok());
        needs_every_member(&with(&mission_row(), "dict_id", None), parse);
    }

    #[test]
    fn a_faction_is_joined_or_none() {
        let active = |code: u32| Message::parse("set_quest_active_faction", &[code.into()]);
        assert_eq!(active(0), Ok(Message::Active(None)));
        assert_eq!(active(4), Ok(Message::Active(Some(Faction::Border))));
        assert_eq!(
            Message::parse("set_quest_reward_multiplier", &[1.5.into(), 2.0.into()]),
            Ok(Message::Multipliers {
                reputation: 1.5,
                silver: 2.
            })
        );
        assert_eq!(
            Message::parse("clear_quests", &[0u32.into()]),
            Err(Fault::Argument)
        );
    }
}
