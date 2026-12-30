//! Calls to the results screen.
use super::super::ids::{DictId, Faction, MatchId, Reputation, Silver};
use super::super::item::Prize;
use super::super::wire::{Fields, int, list, none, one, rows, some_text, text};
use super::listing::Listing;
use super::totals::{ByKit, Columns};
use crate::Value;
use ui_model::{Fault, Reply};

/// A kit that did something in the match. One that did nothing is in no list
/// of the report (the mask of 0x29AB80), so of a match that paid nothing
/// there may be none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Played {
    pub kit: String,
    /// `4:05`.
    pub time: String,
}

/// A row of the score: what was done, and what it gave.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Component {
    pub name: String,
    /// `None` for one that is not counted.
    pub amount: Option<ByKit>,
    pub gave: Columns<ByKit>,
}

/// What came on top of the score.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Bonus {
    pub gave: Columns<ByKit>,
    pub percent: Columns<ByKit>,
}

/// One of the four best: the player, shooter, support, explorer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Title {
    pub player: String,
    pub value: u32,
    /// The shooter's and the explorer's second number.
    pub second: Option<u32>,
}

/// The item that dropped, or the chance that gave none.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Dropped {
    /// Percent, rounded.
    pub chance: u32,
    /// Where the chance comes from: a text and its `+5.0%`.
    pub parts: Vec<(String, String)>,
    pub prize: Option<Prize>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Report {
    pub id: MatchId,
    pub map: String,
    pub won: bool,
    /// The player's own side first. The window shows none over a ranking;
    /// the match's line in History does.
    pub points: [u32; 2],
    pub titles: [Option<Title>; 4],
    /// Three at most.
    pub kits: Vec<Played>,
    /// Kills, help, and the match itself.
    pub components: [Component; 3],
    /// Of the gear worn.
    pub gear: Bonus,
    /// The day's, when it paid.
    pub daily: Option<Bonus>,
    pub mission_silver: Silver,
    pub mission_reputation: Reputation,
    /// Whose reputation it is.
    pub faction: Option<Faction>,
    pub listing: Listing,
    pub dropped: Dropped,
}

/// A number for each of so many kits.
fn by_kit(kits: usize) -> impl Fn(&Value) -> Reply<ByKit> {
    move |value| {
        let numbers = list(value, int)?;
        (numbers.len() == kits)
            .then_some(ByKit(numbers))
            .ok_or(Fault::Argument)
    }
}

impl Played {
    /// Every row of the score has them.
    fn list(row: &Fields<'_>) -> Reply<Vec<Self>> {
        let texts = |value: &Value| list(value, text);
        let names = row.read("profile_name", texts)?;
        let times = row.read("profile_play_time", texts)?;
        if names.len() != times.len() {
            return Err(Fault::Argument);
        }
        let played = names.into_iter().zip(times);
        Ok(played.map(|(kit, time)| Self { kit, time }).collect())
    }
}

impl Component {
    fn read(row: &Fields<'_>, kits: usize) -> Reply<Self> {
        let columns = Columns {
            silver: "money",
            experience: "experience",
            reputation: "reputation",
        };
        Ok(Self {
            name: row.text("name")?,
            amount: row.optional("amount", by_kit(kits))?,
            gave: columns.read(|name| row.read(name, by_kit(kits)))?,
        })
    }
}

impl Bonus {
    /// The game has an object a column, whose members end with its name.
    fn read(columns: &Columns<(Fields<'_>, &str)>, name: &str, kits: usize) -> Reply<Self> {
        let of = |name: &str| {
            columns.read(|(column, of)| column.read(&format!("{name}_{of}"), by_kit(kits)))
        };
        Ok(Self {
            gave: of(name)?,
            percent: of(&format!("{name}_bonus"))?,
        })
    }

    fn paid(&self) -> bool {
        let gave = self.gave.sums();
        gave.silver + gave.experience + gave.reputation > 0
    }
}

impl Title {
    fn read(row: &Fields<'_>, place: u8, second: bool) -> Reply<Option<Self>> {
        let player = row.read(&format!("title_{place}_player"), some_text)?;
        let value = row.uint(&format!("title_{place}_value_0"))?;
        let second = second
            .then(|| row.uint(&format!("title_{place}_value_1")))
            .transpose()?;
        Ok(player.map(|player| Self {
            player,
            value,
            second,
        }))
    }
}

impl Dropped {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            // The game's number is a share of one.
            chance: (row.number("value")? * 100.).round() as u32,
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
        let part = |name: &str| row.read(name, Fields::of);
        let score = row.rows("score_components", |row| {
            let kits = Played::list(row)?;
            Ok((Component::read(row, kits.len())?, kits))
        })?;
        let Ok([(first, kits), (second, same), (third, same_too)]) =
            <[(Component, Vec<Played>); 3]>::try_from(score)
        else {
            return Err(Fault::Argument);
        };
        if same != kits || same_too != kits {
            return Err(Fault::Argument);
        }
        let columns = Columns {
            silver: (part("statistics_money")?, "money"),
            experience: (part("statistics_exp")?, "exp"),
            reputation: (part("statistics_reputation")?, "rep"),
        };
        let bonus = |name| Bonus::read(&columns, name, kits.len());
        let points = [row.uint("team1_score")?, row.uint("team2_score")?];
        Ok(Self {
            id: MatchId(row.uint("match_id")?),
            map: row.text("map_name")?,
            // 0 to 2 are kinds of defeat, 5 the victory.
            won: row.uint("match_result")? > 2,
            points,
            titles: [
                Title::read(row, 0, false)?,
                Title::read(row, 1, true)?,
                Title::read(row, 2, false)?,
                Title::read(row, 3, true)?,
            ],
            components: [first, second, third],
            gear: bonus("premium_items")?,
            daily: Some(bonus("daily")?).filter(Bonus::paid),
            mission_silver: Silver(columns.silver.0.uint("quest_money")?),
            mission_reputation: Reputation(columns.reputation.0.uint("quest_rep")?),
            faction: columns.reputation.0.read("faction_id", Faction::or_none)?,
            listing: Listing::read(row, points)?,
            dropped: Dropped::read(&part("dropped_item")?)?,
            kits,
        })
    }
}

/// What was bought after the match in place of what the kits used up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Spent {
    pub dict: DictId,
    pub cost: Silver,
}

impl Spent {
    /// The game gives the cost below zero (0x229098).
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let cost = 0i32.checked_sub(row.read("value", int)?);
        let cost = cost.and_then(|cost| u32::try_from(cost).ok());
        Ok(Self {
            dict: row.read("dict_id", DictId::read)?,
            cost: Silver(cost.ok_or(Fault::Argument)?),
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The match is over: the screen opens and waits for the report. The
    /// game says so as it leaves the match, and again just before the report.
    Open,
    Report(Box<Report>),
    /// Comes with every inventory.
    Spent(Vec<Spent>),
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
            // The first list is of rounds and the third of repairs: the
            // server takes silver for neither.
            "fill_victory_screen_spend_money_detailed" => match args {
                [Value::List(_), consumables, Value::List(_)] => {
                    rows(consumables, Spent::read).map(Self::Spent)
                }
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
    use super::super::super::ids::Level;
    use super::super::super::ids::tests::dict;
    use super::super::super::item::tests::modifier_row;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::super::listing::*;
    use super::*;
    use std::time::Duration;

    fn numbers(numbers: &[i32]) -> Value {
        Value::List(numbers.iter().map(|&n| n.into()).collect())
    }

    fn texts(texts: &[&str]) -> Value {
        Value::List(texts.iter().map(|&text| text.into()).collect())
    }

    /// 6 for the gear in each column, and a day that paid nothing.
    fn bonus(of: &str, kits: usize) -> Value {
        let mut row = object([]);
        for (name, number) in [
            ("premium", 0),
            ("premium_items", 6),
            ("premium_items_bonus", 5),
            ("daily", 0),
            ("daily_bonus", 0),
        ] {
            let number = Some(numbers(&vec![number; kits]));
            row = with(&row, &format!("{name}_{of}"), number);
        }
        row
    }

    fn component(name: &str, kits: &[(&str, &str)], gave: [i32; 3]) -> Value {
        let [silver, experience, reputation] = gave.map(|number| {
            // The first kit did it all.
            let mut by_kit = vec![0; kits.len()];
            by_kit.iter_mut().take(1).for_each(|first| *first = number);
            numbers(&by_kit)
        });
        let (names, times): (Vec<_>, Vec<_>) = kits.iter().copied().unzip();
        object([
            ("name", name.into()),
            ("money", silver),
            ("experience", experience),
            ("reputation", reputation),
            ("profile_name", texts(&names)),
            ("profile_play_time", texts(&times)),
        ])
    }

    /// A row of `players`: its number and name, the team, then kills,
    /// deaths, score and level.
    pub(crate) fn player(id: u32, name: &str, team: u32, counts: [u32; 4]) -> Value {
        let [kills, deaths, score, rank] = counts;
        object([
            ("name", name.into()),
            ("id", id.into()),
            ("team", team.into()),
            ("kills", kills.into()),
            ("deaths", deaths.into()),
            ("score", score.into()),
            ("rank", rank.into()),
        ])
    }

    /// The report as 0x29AB20 to 0x29DAB5 builds it, of a won match on
    /// Rudnya with one player.
    pub(crate) fn report() -> Value {
        played_with(&[("Kit 1", "4:05")])
    }

    fn played_with(kits: &[(&str, &str)]) -> Value {
        let kills = component("Kills", kits, [700, 70, 7]);
        let mut amount = vec![0; kits.len()];
        amount.iter_mut().take(1).for_each(|first| *first = 7);
        let mut row = object([
            ("match_id", 4242u32.into()),
            ("game_mode", 2u32.into()),
            ("map_name", "Rudnya".into()),
            ("match_result", 5u32.into()),
            (
                "score_components",
                Value::List(vec![
                    with(&kills, "amount", Some(numbers(&amount))),
                    component("Help", kits, [0, 0, 0]),
                    component("Events", kits, [0, 0, -14]),
                ]),
            ),
            ("statistics_exp", bonus("exp", kits.len())),
            (
                "statistics_money",
                with(
                    &bonus("money", kits.len()),
                    "quest_money",
                    Some(500u32.into()),
                ),
            ),
            (
                "statistics_reputation",
                with(
                    &with(&bonus("rep", kits.len()), "faction_id", Some(1u32.into())),
                    "quest_rep",
                    Some(6u32.into()),
                ),
            ),
            (
                "players",
                Value::List(vec![player(1, "[VG] Stalker", 2, [7, 3, 310, 42])]),
            ),
            (
                "dropped_item",
                object([
                    ("dict_id", 0u32.into()),
                    ("value", 0.125.into()),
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
            row = with(&row, &format!("team{n}_score"), Some((n * 4u32).into()));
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

    pub(crate) fn read(row: &Value) -> Report {
        match parse(row) {
            Ok(Message::Report(report)) => *report,
            other => panic!("{other:?}"),
        }
    }

    /// `report`, read.
    pub(crate) fn read_report() -> Report {
        read(&report())
    }

    #[test]
    fn a_report_is_read_whole_or_not_at_all() {
        needs_every_member(&report(), parse);
        let read = read(&report());
        assert!(read.won);
        assert_eq!(read.points, [4, 8]);
        assert_eq!(read.titles[0].as_ref().unwrap().second, None);
        assert_eq!(read.titles[3].as_ref().unwrap().second, Some(2));
        let kit = Played {
            kit: "Kit 1".into(),
            time: "4:05".into(),
        };
        assert_eq!(read.kits, [kit]);
        let amounts = read.components.each_ref().map(|row| row.amount.clone());
        assert_eq!(amounts, [Some(ByKit(vec![7])), None, None]);
        assert_eq!(read.components[2].gave.reputation, ByKit(vec![-14]));
        assert_eq!(read.gear.gave.silver, ByKit(vec![6]));
        assert_eq!(read.gear.percent.silver, ByKit(vec![5]));
        assert_eq!(read.daily, None);
        assert_eq!(read.mission_silver, Silver(500));
        assert_eq!((read.dropped.chance, read.dropped.prize), (13, None));
    }

    /// 0x29EDD0 and the four after it leave out a kit that did nothing, in
    /// every list of the report.
    #[test]
    fn a_report_has_as_many_numbers_as_kits_were_played() {
        assert_eq!(read(&played_with(&[])).kits, []);
        let two = played_with(&[("Kit 1", "4:05"), ("Night", "10:00")]);
        let report = read(&two);
        assert_eq!(report.kits.len(), 2);
        assert_eq!(report.components[0].gave.silver, ByKit(vec![700, 0]));
        assert_eq!(report.gear.gave.sums().silver, 12);

        let of_one = with(&two, "statistics_exp", Some(bonus("exp", 1)));
        assert!(parse(&of_one).is_err());
        let one = component("Help", &[("Kit 1", "4:05")], [0, 0, 0]);
        let Value::Object(fields) = &two else {
            panic!()
        };
        let Value::List(mut rows) = fields["score_components"].clone() else {
            panic!()
        };
        rows[1] = one;
        assert!(
            parse(&with(
                &two,
                "score_components",
                Some(Value::List(rows.clone()))
            ))
            .is_err()
        );
        rows.pop();
        assert!(parse(&with(&two, "score_components", Some(Value::List(rows)))).is_err());
    }

    #[test]
    fn a_defeat_an_empty_title_and_a_day_that_paid() {
        let mut row = report();
        let mut daily = bonus("exp", 1);
        for (name, number) in [("daily_exp", 70), ("daily_bonus_exp", 100)] {
            daily = with(&daily, name, Some(numbers(&[number])));
        }
        for (name, value) in [
            ("match_result", 2u32.into()),
            ("title_2_player", "".into()),
            ("statistics_exp", daily),
        ] {
            row = with(&row, name, Some(value));
        }
        let read = read(&row);
        assert!(!read.won);
        assert_eq!(read.titles[2], None);
        let day = read.daily.unwrap();
        assert_eq!(day.gave.experience, ByKit(vec![70]));
        assert_eq!(day.percent.experience, ByKit(vec![100]));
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

    fn listing(mode: u32, players: Vec<Value>) -> Listing {
        let row = with(&report(), "game_mode", Some(mode.into()));
        read(&with(&row, "players", Some(Value::List(players)))).listing
    }

    fn ids(listing: &Listing) -> Vec<u32> {
        listing.players().iter().map(|player| player.id.0).collect()
    }

    /// The best by score, then level, kills and deaths.
    #[test]
    fn two_teams_are_each_in_order() {
        let own = with(
            &player(3, "[VG] Me", 1, [5, 1, 200, 10]),
            "color",
            Some(0xF1_E545u32.into()),
        );
        let teams = listing(
            4,
            vec![
                player(1, "Low", 1, [9, 0, 100, 50]),
                player(2, "Rival", 2, [1, 1, 10, 1]),
                own,
                player(4, "Veteran", 1, [5, 1, 200, 11]),
                player(5, "Best", 2, [2, 1, 300, 1]),
            ],
        );
        assert_eq!(ids(&teams), [4, 3, 1, 5, 2]);
        let me = teams.own().unwrap();
        assert_eq!((me.id, me.level), (PlayerId(3), Level(10)));
        assert_eq!(teams.player(PlayerId(5)).unwrap().name, "Best");
        assert_eq!(teams.player(PlayerId(6)), None);
        let Listing::Teams(Teams { own, enemy, plate }) = teams else {
            panic!()
        };
        assert_eq!((own.len(), enemy.len(), plate), (3, 2, Plate::Points));
        let odd = with(
            &report(),
            "players",
            Some(Value::List(vec![player(1, "Odd", 0, [0; 4])])),
        );
        assert!(parse(&odd).is_err());
    }

    #[test]
    fn a_team_deathmatch_at_nil_shows_who_was_left() {
        let mut row = with(&report(), "game_mode", Some(4u32.into()));
        for (name, number) in [
            ("team1_score", 0u32),
            ("team2_score", 0),
            ("team1_param", 8),
            ("team2_param", 7),
        ] {
            row = with(&row, name, Some(number.into()));
        }
        let plate = |row: &Value| match read(row).listing {
            Listing::Teams(teams) => teams.plate,
            other => panic!("{other:?}"),
        };
        assert_eq!(plate(&row), Plate::Bars([8, 7]));
        let batteries = with(&row, "game_mode", Some(2u32.into()));
        assert_eq!(plate(&batteries), Plate::Points);
    }

    /// The server ranks them and halves the ranking into two teams
    /// (`rewards::solo_columns`).
    #[test]
    fn three_modes_rank_all_players_by_what_decides_them() {
        let rows = || {
            vec![
                player(2, "First", 1, [3, 1, 125, 9]),
                player(1, "Second", 1, [9, 1, 61, 8]),
                player(3, "Third", 2, [2, 1, 0, 7]),
            ]
        };
        for mode in [8, 19, 20] {
            assert_eq!(ids(&listing(mode, rows())), [2, 1, 3], "{mode}");
        }
        let Listing::Ranking(Ranking::Kills(kills)) = listing(8, rows()) else {
            panic!()
        };
        assert_eq!(kills[0].score, Points(125));
        let Listing::Ranking(Ranking::Held(held)) = listing(19, rows()) else {
            panic!()
        };
        assert_eq!(held[0].score, Held(Duration::from_secs(125)));
        let Listing::Ranking(Ranking::Ladder(ladder)) = listing(20, rows()) else {
            panic!()
        };
        assert_eq!(ladder[1].score, LadderKills(61));
    }

    /// 0x229050 makes each row, 0x2293C2 the call.
    #[test]
    fn spending_is_three_lists_of_which_one_is_paid() {
        let spent = |silver: i32| {
            Value::List(vec![object([
                ("dict_id", 369u32.into()),
                ("value", silver.into()),
            ])])
        };
        let empty = || Value::List(vec![]);
        let parse =
            |args: &[Value]| Message::parse("fill_victory_screen_spend_money_detailed", args);
        assert_eq!(
            parse(&[empty(), spent(-120), empty()]),
            Ok(Message::Spent(vec![Spent {
                dict: dict(369),
                cost: Silver(120)
            }]))
        );
        assert_eq!(
            parse(&[empty(), empty(), empty()]),
            Ok(Message::Spent(vec![]))
        );
        for bad in [&[empty(), spent(120), empty()][..], &[empty(), spent(-120)]] {
            assert_eq!(parse(bad), Err(Fault::Argument));
        }
    }
}
