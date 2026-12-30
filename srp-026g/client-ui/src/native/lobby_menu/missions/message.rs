//! Calls to the missions window.
use super::super::ids::{DictId, Faction, Reputation, Silver};
use super::super::wire::{Fields, none, number, one};
use crate::Value;
use std::fmt;
use ui_model::{Fault, Reply};

/// A mission the account was given, one of its kind among several.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct MissionId(pub u32);

/// What a mission has left, whole minutes that the server rounds up. None are
/// left of one that ran out and is not replaced yet: no mission is endless.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Minutes(pub u32);

/// Hours and minutes, as a mission's row has them: `23:59`.
impl fmt::Display for Minutes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// Every mission of today gives silver and reputation with its own faction.
/// The game knows the other kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reward {
    Experience(u32),
    Reputation { with: Faction, points: Reputation },
    Silver(Silver),
    Item { dict: DictId, count: u32 },
    Rating(u32),
    SkillPoints(u32),
}

impl Reward {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let amount = row.uint("amount")?;
        Ok(match row.uint("type")? {
            0 => Self::Experience(amount),
            1 => Self::Reputation {
                with: row.read("param", Faction::read)?,
                points: Reputation(amount),
            },
            2 => Self::Silver(Silver(amount)),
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
    /// What is to be done, each with its number at the end. The game tells
    /// the lobby nothing of how much of it is done.
    pub tasks: Vec<String>,
    /// Before the multipliers.
    pub rewards: Vec<Reward>,
    pub left: Minutes,
}

impl Mission {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: MissionId(row.uint("id")?),
            faction: row.read("faction_id", Faction::read)?,
            title: row.text("quest_label")?,
            text: row.text("text")?,
            icon: row.uint("quest_icon")?,
            tasks: row.rows("tasks", |task| task.text("text"))?,
            rewards: row.rows("reward", Reward::read)?,
            left: Minutes(row.uint("time_limit")?),
        })
    }

    /// One of the player's. The game marks others as proposals, which the
    /// server has none of.
    fn read_taken(row: &Fields<'_>) -> Reply<Self> {
        if row.flag("proposal")? {
            return Err(Fault::Argument);
        }
        Self::read(row)
    }
}

/// What the rewards shown are multiplied by, for the gear the player wears.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Multipliers {
    pub reputation: f64,
    pub silver: f64,
}

impl Multipliers {
    /// Until the game tells them.
    pub const NONE: Self = Self {
        reputation: 1.,
        silver: 1.,
    };

    /// The two kinds that the game multiplies too, in its notice of a
    /// mission done (0x28E7A1).
    pub fn of(self, reward: Reward) -> Reward {
        let times = |amount: u32, k: f64| (f64::from(amount) * k) as u32;
        match reward {
            Reward::Reputation { with, points } => Reward::Reputation {
                with,
                points: Reputation(times(points.0, self.reputation)),
            },
            Reward::Silver(silver) => Reward::Silver(Silver(times(silver.0, self.silver))),
            Reward::Experience(_)
            | Reward::Item { .. }
            | Reward::Rating(_)
            | Reward::SkillPoints(_) => reward,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The missions are told anew, each by an `Add` in the same frame: the
    /// game sorts them by their goal (0x277250).
    Clear,
    Add(Mission),
    /// Whose missions the player does, `None` before a faction is joined.
    Active(Option<Faction>),
    Multipliers(Multipliers),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "add_quest" => Mission::read_taken(&Fields::of(one(args)?)?).map(Self::Add),
            "clear_quests" => none(args, Self::Clear),
            "set_quest_active_faction" => Faction::or_none(one(args)?).map(Self::Active),
            "set_quest_reward_multiplier" => match args {
                [reputation, silver] => Ok(Self::Multipliers(Multipliers {
                    reputation: number(reputation)?,
                    silver: number(silver)?,
                })),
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
                Value::List(vec![reward(2, 0, 500), reward(1, 2, 50), reward(3, 69, 1)]),
            ),
            (
                "tasks",
                Value::List(vec![object([("text", "Win matches: 2".into())])]),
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
        assert_eq!(mission.tasks, ["Win matches: 2"]);
        assert_eq!(
            mission.rewards,
            [
                Reward::Silver(Silver(500)),
                Reward::Reputation {
                    with: Faction::BlackMarket,
                    points: Reputation(50)
                },
                Reward::Item {
                    dict: dict(69),
                    count: 1
                }
            ]
        );
        assert_eq!(mission.left.to_string(), "01:30");
        let proposal = with(&mission_row(), "proposal", Some(true.into()));
        assert_eq!(parse(&proposal), Err(Fault::Argument));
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
            Ok(Message::Multipliers(Multipliers {
                reputation: 1.5,
                silver: 2.
            }))
        );
        assert_eq!(
            Message::parse("clear_quests", &[0u32.into()]),
            Err(Fault::Argument)
        );
    }
}
