//! Calls about the factions, for every part that names one.
use super::super::ids::{Faction, Reputation};
use super::super::wire::{one, rows, some_text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Seller {
    pub faction: Faction,
    pub name: String,
}

/// A rank with a faction, and what it takes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Rank {
    pub faction: Faction,
    pub rank: u32,
    pub name: String,
    pub reputation: Reputation,
}

/// What the player is worth to a faction.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Standing {
    pub faction: Faction,
    pub rank: u32,
    pub reputation: Reputation,
    /// Why nothing is sold to the player, if so.
    pub refusal: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Sellers(Vec<Seller>),
    Ranks(Vec<Rank>),
    Standing(Standing),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "shop_list.fillSellers" => rows(one(args)?, |row| {
                Ok(Seller {
                    faction: row.read("faction_id", Faction::read)?,
                    name: row.text("name")?,
                })
            })
            .map(Self::Sellers),
            "setup_level_data" => rows(one(args)?, |row| {
                Ok(Rank {
                    faction: row.read("faction_id", Faction::read)?,
                    rank: row.uint("level")?,
                    name: row.text("name")?,
                    reputation: Reputation(row.uint("reputation")?),
                })
            })
            .map(Self::Ranks),
            "setup_player_progress" => match args {
                [faction, rank, reputation, refusal] => Ok(Self::Standing(Standing {
                    faction: Faction::read(faction)?,
                    rank: uint(rank)?,
                    reputation: Reputation(uint(reputation)?),
                    refusal: some_text(refusal)?,
                })),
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

    #[test]
    fn a_rank_belongs_to_a_faction() {
        let row = object([
            ("faction_id", 1u32.into()),
            ("level", 3u32.into()),
            ("name", "Trusted".into()),
            ("reputation", 9000u32.into()),
        ]);
        let parse =
            |row: &Value| Message::parse("setup_level_data", &[Value::List(vec![row.clone()])]);
        assert_eq!(
            parse(&row),
            Ok(Message::Ranks(vec![Rank {
                faction: Faction::Scavengers,
                rank: 3,
                name: "Trusted".into(),
                reputation: Reputation(9000),
            }]))
        );
        needs_every_member(&row, parse);
    }

    /// 0x225CA6 sends all four, the text empty where the faction sells.
    #[test]
    fn a_standing_says_why_nothing_is_sold() {
        let parse = |text: &str| {
            Message::parse(
                "setup_player_progress",
                &[2u32.into(), 1u32.into(), 40u32.into(), text.into()],
            )
        };
        let Ok(Message::Standing(standing)) = parse("") else {
            panic!()
        };
        assert_eq!(standing.refusal, None);
        let Ok(Message::Standing(standing)) = parse("Locked") else {
            panic!()
        };
        assert_eq!(standing.refusal.as_deref(), Some("Locked"));
        assert_eq!(
            Message::parse(
                "setup_player_progress",
                &[2u32.into(), 1u32.into(), 40u32.into()]
            ),
            Err(Fault::Argument)
        );
    }
}
