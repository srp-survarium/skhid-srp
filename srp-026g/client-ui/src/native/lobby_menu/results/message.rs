//! Calls to the results screen.
use super::super::ids::{DictId, Faction, MatchId, Reputation, Silver};
use super::super::item::Prize;
use super::super::wire::{Fields, int, list, none, one, rows, some_text, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A number for each of the three kits.
pub(crate) type ByKit = [i32; 3];

fn by_kit(value: &Value) -> Reply<ByKit> {
    list(value, int)?.try_into().map_err(|_| Fault::Argument)
}

/// A row of the score: what was done, and what it gave.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Component {
    pub name: String,
    /// `None` for one that is not counted.
    pub amount: Option<ByKit>,
    pub silver: ByKit,
    pub experience: ByKit,
    pub reputation: ByKit,
    /// The kits that were played, and for how long: `4:05`.
    pub kits: Vec<String>,
    pub played: Vec<String>,
}

/// What came on top of the score. The movie adds the premium account's
/// part no longer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Bonus {
    /// Of the gear worn, and that in percent.
    pub gear: ByKit,
    pub gear_percent: ByKit,
    /// Of the day.
    pub daily: ByKit,
    pub daily_percent: ByKit,
}

impl Bonus {
    /// The same members of three objects, told apart by their ending.
    fn read(row: &Fields<'_>, of: &str) -> Reply<Self> {
        let part = |name: &str| row.read(&format!("{name}_{of}"), by_kit);
        Ok(Self {
            gear: part("premium_items")?,
            gear_percent: part("premium_items_bonus")?,
            daily: part("daily")?,
            daily_percent: part("daily_bonus")?,
        })
    }
}

/// One of the four best: the player, shooter, support, explorer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Title {
    pub player: String,
    pub value: u32,
    /// The shooter's and the explorer's second number.
    pub second: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Side {
    pub score: u32,
    /// The mode's own number: players or batteries left.
    pub param: u32,
    pub players: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Team {
    Own,
    Enemy,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Player {
    /// The match's number of the player, by which their kits are asked.
    pub id: u32,
    /// With the clan's tag.
    pub name: String,
    /// Of the player's own row and the squad's.
    pub rgb: Option<u32>,
    pub team: Team,
    pub kills: u32,
    pub deaths: u32,
    pub score: u32,
    pub rank: u32,
}

/// The item that dropped, or the chance that gave none.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Dropped {
    /// Percent.
    pub chance: f64,
    /// Where the chance comes from: a text and its `+5.0%`.
    pub parts: Vec<(String, String)>,
    pub prize: Option<Prize>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Report {
    pub id: MatchId,
    pub map: String,
    /// The mode's number, `game_mode`.
    pub mode: u32,
    pub won: bool,
    /// The player's own side first.
    pub sides: [Side; 2],
    pub titles: [Option<Title>; 4],
    pub components: Vec<Component>,
    pub score: u32,
    pub experience: Bonus,
    pub silver: Bonus,
    pub reputation: Bonus,
    pub mission_silver: Silver,
    pub mission_reputation: Reputation,
    /// Whose reputation it is.
    pub faction: Option<Faction>,
    pub players: Vec<Player>,
    pub dropped: Dropped,
}

impl Component {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let texts = |value: &Value| list(value, text);
        Ok(Self {
            name: row.text("name")?,
            amount: row.optional("amount", by_kit)?,
            silver: row.read("money", by_kit)?,
            experience: row.read("experience", by_kit)?,
            reputation: row.read("reputation", by_kit)?,
            kits: row.read("profile_name", texts)?,
            played: row.read("profile_play_time", texts)?,
        })
    }
}

impl Player {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: row.uint("id")?,
            name: row.text("name")?,
            rgb: row.optional("color", uint)?,
            team: match row.uint("team")? {
                1 => Team::Own,
                2 => Team::Enemy,
                _ => return Err(Fault::Argument),
            },
            kills: row.uint("kills")?,
            deaths: row.uint("deaths")?,
            score: row.uint("score")?,
            rank: row.uint("rank")?,
        })
    }
}

impl Dropped {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            chance: row.number("value")?,
            parts: row.rows("description", |part| {
                Ok((part.text("name")?, part.text("value")?))
            })?,
            // The item's members are left out where none dropped.
            prize: match row.read("dict_id", DictId::or_none)? {
                None => None,
                Some(_) => Some(Prize::read(row)?),
            },
        })
    }
}

impl Report {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let side = |n: u8| {
            Ok::<_, Fault>(Side {
                score: row.uint(&format!("team{n}_score"))?,
                param: row.uint(&format!("team{n}_param"))?,
                players: row.uint(&format!("team_{n}_players_count"))?,
            })
        };
        let title = |n: u8, second: bool| {
            let player = row.read(&format!("title_{n}_player"), some_text)?;
            let value = row.uint(&format!("title_{n}_value_0"))?;
            let second = second
                .then(|| row.uint(&format!("title_{n}_value_1")))
                .transpose()?;
            Ok::<_, Fault>(player.map(|player| Title {
                player,
                value,
                second,
            }))
        };
        let part = |name: &str| row.read(name, Fields::of);
        let (experience, silver, reputation) = (
            part("statistics_exp")?,
            part("statistics_money")?,
            part("statistics_reputation")?,
        );
        Ok(Self {
            id: MatchId(row.uint("match_id")?),
            map: row.text("map_name")?,
            mode: row.uint("game_mode")?,
            // 0 to 2 are kinds of defeat, 5 the victory.
            won: row.uint("match_result")? > 2,
            sides: [side(1)?, side(2)?],
            titles: [
                title(0, false)?,
                title(1, true)?,
                title(2, false)?,
                title(3, true)?,
            ],
            components: row.rows("score_components", Component::read)?,
            score: row.uint("statistics_score")?,
            experience: Bonus::read(&experience, "exp")?,
            silver: Bonus::read(&silver, "money")?,
            reputation: Bonus::read(&reputation, "rep")?,
            mission_silver: Silver(silver.uint("quest_money")?),
            mission_reputation: Reputation(reputation.uint("quest_rep")?),
            faction: reputation.read("faction_id", Faction::or_none)?,
            players: row.rows("players", Player::read)?,
            dropped: Dropped::read(&part("dropped_item")?)?,
        })
    }
}

/// What a kit's rounds or medicine cost.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Spent {
    pub dict: DictId,
    pub silver: i32,
}

impl Spent {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            dict: row.read("dict_id", DictId::read)?,
            silver: row.read("value", int)?,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The match is over: the screen opens and waits for the report.
    Open,
    Report(Box<Report>),
    Spent {
        rounds: Vec<Spent>,
        consumables: Vec<Spent>,
    },
    /// What the card used gave.
    Card(Prize),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "show_victory_screen" => none(args, Self::Open),
            "fill_victory_screen" => {
                Report::read(&Fields::of(one(args)?)?).map(|report| Self::Report(Box::new(report)))
            }
            // The third list is of repairs, and nothing is repaired.
            "fill_victory_screen_spend_money_detailed" => match args {
                [rounds, consumables, Value::List(_)] => Ok(Self::Spent {
                    rounds: rows(rounds, Spent::read)?,
                    consumables: rows(consumables, Spent::read)?,
                }),
                _ => Err(Fault::Argument),
            },
            "fill_victory_screen_drop_item" => {
                Prize::read(&Fields::of(one(args)?)?).map(Self::Card)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::item::tests::modifier_row;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    fn kits(n: i32) -> Value {
        Value::List(vec![n.into(), 0.into(), 0.into()])
    }

    fn bonus<const N: usize>(of: &str, more: [(&str, Value); N]) -> Value {
        let mut row = object(more);
        for name in [
            "premium",
            "premium_items",
            "premium_items_bonus",
            "daily",
            "daily_bonus",
        ] {
            row = with(&row, &format!("{name}_{of}"), Some(kits(3)));
        }
        row
    }

    /// The report as 0x29AB20 to 0x29DAB5 builds it.
    fn report() -> Value {
        let mut row = object([
            ("match_id", 4242u32.into()),
            ("game_mode", 2u32.into()),
            ("map_name", "Rudnya".into()),
            ("match_result", 5u32.into()),
            ("statistics_score", 310u32.into()),
            (
                "score_components",
                Value::List(vec![object([
                    ("name", "Kills".into()),
                    ("amount", kits(7)),
                    ("money", kits(700)),
                    ("experience", kits(70)),
                    ("reputation", kits(-7)),
                    ("profile_name", Value::List(vec!["Kit 1".into()])),
                    ("profile_play_time", Value::List(vec!["4:05".into()])),
                ])]),
            ),
            ("statistics_exp", bonus("exp", [])),
            (
                "statistics_money",
                bonus("money", [("quest_money", 500u32.into())]),
            ),
            (
                "statistics_reputation",
                bonus(
                    "rep",
                    [("faction_id", 1u32.into()), ("quest_rep", 0u32.into())],
                ),
            ),
            (
                "players",
                Value::List(vec![object([
                    ("name", "[VG] Stalker".into()),
                    ("id", 1u32.into()),
                    ("team", 2u32.into()),
                    ("kills", 7u32.into()),
                    ("deaths", 3u32.into()),
                    ("score", 310u32.into()),
                    ("rank", 42u32.into()),
                ])]),
            ),
            (
                "dropped_item",
                object([
                    ("dict_id", 0u32.into()),
                    ("value", 12.5.into()),
                    (
                        "description",
                        Value::List(vec![object([
                            ("name", "Base".into()),
                            ("value", "+12.5%".into()),
                        ])]),
                    ),
                ]),
            ),
        ]);
        for n in 1..=2 {
            for name in [
                format!("team{n}_score"),
                format!("team{n}_param"),
                format!("team_{n}_players_count"),
            ] {
                row = with(&row, &name, Some((n * 4u32).into()));
            }
        }
        for n in 0..=3 {
            row = with(&row, &format!("title_{n}_player"), Some("Stalker".into()));
            row = with(&row, &format!("title_{n}_value_0"), Some(9u32.into()));
        }
        for n in [1, 3] {
            row = with(&row, &format!("title_{n}_value_1"), Some(2u32.into()));
        }
        row
    }

    fn parse(row: &Value) -> Reply<Message> {
        Message::parse("fill_victory_screen", std::slice::from_ref(row))
    }

    fn read(row: &Value) -> Report {
        match parse(row) {
            Ok(Message::Report(report)) => *report,
            other => panic!("{other:?}"),
        }
    }

    /// A won match on Rudnya, 4 to 8, for the Scavengers.
    pub(crate) fn read_report() -> Report {
        read(&report())
    }

    #[test]
    fn a_report_is_read_whole_or_not_at_all() {
        needs_every_member(&report(), parse);
        let read = read(&report());
        assert!(read.won);
        assert_eq!(read.sides[1].players, 8);
        assert_eq!(read.titles[0].as_ref().unwrap().second, None);
        assert_eq!(read.titles[3].as_ref().unwrap().second, Some(2));
        assert_eq!(read.components[0].reputation, [-7, 0, 0]);
        assert_eq!(read.silver.gear_percent, [3, 0, 0]);
        assert_eq!(read.mission_silver, Silver(500));
        assert_eq!(read.players[0].team, Team::Enemy);
        assert_eq!(read.dropped.chance, 12.5);
        assert_eq!(read.dropped.prize, None);
    }

    #[test]
    fn a_defeat_an_empty_title_and_an_uncounted_row() {
        let mut row = report();
        for (name, value) in [("match_result", 2u32.into()), ("title_2_player", "".into())] {
            row = with(&row, name, Some(value));
        }
        let read = read(&row);
        assert!(!read.won);
        assert_eq!(read.titles[2], None);
        let four = Value::List(vec![0.into(); 4]);
        assert!(by_kit(&four).is_err());
    }

    #[test]
    fn a_dropped_item_brings_all_its_members() {
        let Value::Object(fields) = report() else {
            panic!()
        };
        let mut drop = fields["dropped_item"].clone();
        for (name, value) in [
            ("dict_id", 363u32.into()),
            ("condition_or_stack", 1u32.into()),
            ("rarity_level", 1u32.into()),
            ("modifiers", Value::List(vec![modifier_row(3)])),
        ] {
            drop = with(&drop, name, Some(value));
        }
        let whole = with(&report(), "dropped_item", Some(drop.clone()));
        assert_eq!(read(&whole).dropped.prize.unwrap().dict, dict(363));
        let cut = with(&drop, "rarity_level", None);
        assert!(parse(&with(&report(), "dropped_item", Some(cut))).is_err());
    }

    /// 0x229050 makes each row, 0x2293C2 the call.
    #[test]
    fn spending_is_three_lists() {
        let spent = Value::List(vec![object([
            ("dict_id", 369u32.into()),
            ("value", 120.into()),
        ])]);
        let empty = || Value::List(vec![]);
        let parse =
            |args: &[Value]| Message::parse("fill_victory_screen_spend_money_detailed", args);
        assert_eq!(
            parse(&[spent.clone(), empty(), empty()]),
            Ok(Message::Spent {
                rounds: vec![Spent {
                    dict: dict(369),
                    silver: 120
                }],
                consumables: vec![],
            })
        );
        assert_eq!(parse(&[spent, empty()]), Err(Fault::Argument));
    }
}
