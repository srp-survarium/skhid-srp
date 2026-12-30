//! The rows of the Tab list and their order, without a picture.
#![forbid(unsafe_code)]
use super::super::ids::{Place, Side};
use super::{Player, Score, Scores};
use std::convert::Infallible;
use std::num::NonZeroU8;

/// What a row shows. HM6 adds what the solo modes have in the place of the
/// points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shows {
    Scores,
    /// The names alone, across the whole row.
    Names,
}

/// Who a player is to the one who looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Who {
    Own,
    Squadmate,
    Ally,
    Enemy,
}

/// All a player's row shows, and the place that names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Row {
    pub place: Place,
    pub who: Who,
    pub name: String,
    pub squad: Option<NonZeroU8>,
    pub score: Score,
    /// Someone who left keeps their row.
    pub online: bool,
}

/// What can happen to the rows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Event {
    Players(Vec<Player>),
    /// The own name, by which the own row is known.
    Own(String),
    Shows(Shows),
    Scores(Scores),
    Online {
        name: String,
        online: bool,
    },
}

/// The list of a match. The last match's stands until the next one's comes.
pub(super) struct Roster {
    own: Option<String>,
    pub shows: Shows,
    /// By their side, from the top. HM6 fills both from one ranking.
    columns: [Vec<Row>; 2],
}

impl Roster {
    pub fn new() -> Self {
        Self {
            own: None,
            shows: Shows::Scores,
            columns: Default::default(),
        }
    }

    pub fn column(&self, side: Side) -> &[Row] {
        &self.columns[side as usize]
    }

    /// The one way the rows change. Whether any did: while Tab is held the
    /// game tells every place's score at each of its ticks.
    pub fn step(&mut self, event: Event) -> bool {
        match event {
            Event::Players(players) => {
                self.columns = Default::default();
                for player in players {
                    self.columns[player.side as usize].push(player.into());
                }
                self.recognise();
                self.arrange();
                true
            }
            Event::Own(name) => {
                self.own = Some(name);
                self.recognise();
                true
            }
            Event::Shows(shows) => {
                let changed = std::mem::replace(&mut self.shows, shows) != shows;
                if changed {
                    self.arrange();
                }
                changed
            }
            Event::Scores(Scores { place, score }) => {
                let shows = self.shows;
                let Some((column, at)) = self.find(|row| row.place == place) else {
                    return false;
                };
                if column[at].score == score {
                    return false;
                }
                column[at].score = score;
                sort(column, shows);
                true
            }
            Event::Online { name, online } => match self.find(|row| row.name == name) {
                Some((column, at)) => std::mem::replace(&mut column[at].online, online) != online,
                None => false,
            },
        }
    }

    /// A row by its column and its place there. The game also speaks of
    /// places without a player.
    fn find(&mut self, wanted: impl Fn(&Row) -> bool) -> Option<(&mut Vec<Row>, usize)> {
        self.columns.iter_mut().find_map(|column| {
            let at = column.iter().position(&wanted)?;
            Some((column, at))
        })
    }

    /// Who is who, by the own name and the own squad.
    fn recognise(&mut self) {
        let own = self.own.as_deref();
        let is_own = |row: &Row| own == Some(row.name.as_str());
        let [allies, _] = &mut self.columns;
        let squad = allies
            .iter()
            .find(|row| is_own(row))
            .and_then(|row| row.squad);
        for row in allies {
            row.who = if is_own(row) {
                Who::Own
            } else if squad.is_some() && row.squad == squad {
                Who::Squadmate
            } else {
                Who::Ally
            };
        }
    }

    /// Both columns from the game's own order, which is that of the places.
    fn arrange(&mut self) {
        for column in &mut self.columns {
            column.sort_by_key(|row| row.place);
            sort(column, self.shows);
        }
    }
}

impl From<Player> for Row {
    fn from(player: Player) -> Self {
        Self {
            place: player.place,
            who: match player.side {
                Side::Ally => Who::Ally,
                Side::Enemy => Who::Enemy,
            },
            name: player.name,
            squad: player.squad,
            score: Score::default(),
            online: true,
        }
    }
}

/// The order of a team, from the order its rows had.
///
/// By score, equal rows end where the original's own sort (0x72B4A0) leaves
/// them, which `ui::order` is: up to nine rows keep the order they had, and
/// ten, a full team, change it at each change of any score.
///
/// Names alone say nothing of how anyone plays, and neither does their
/// order: by clan, then those without one, then the bots.
fn sort(rows: &mut [Row], shows: Shows) {
    match shows {
        Shows::Scores => {
            let Ok(()) = crate::ui::order(rows, |left, right| {
                Ok::<_, Infallible>(left.score > right.score)
            });
        }
        Shows::Names => rows.sort_by_cached_key(|row| {
            let clan = Clan::of(&row.name);
            (clan, row.name.to_lowercase(), row.place)
        }),
    }
}

/// The clans in their order, in small letters.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Clan {
    Tagged(String),
    None,
    /// The server gives its bots a clan's tag.
    Bots,
}

impl Clan {
    /// A row's name is `[tag] name` for a player of a clan.
    fn of(name: &str) -> Self {
        let tag = name
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] "))
            .map(|(tag, _)| tag.to_lowercase())
            .filter(|tag| !tag.is_empty());
        match tag {
            Some(tag) if tag == "bot" => Self::Bots,
            Some(tag) => Self::Tagged(tag),
            None => Self::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: u32) -> Place {
        Place::new(id).unwrap()
    }

    fn player(id: u32, side: Side, name: &str, squad: u8) -> Player {
        Player {
            place: place(id),
            side,
            name: name.into(),
            squad: NonZeroU8::new(squad),
        }
    }

    /// Allies at the first places, called by them.
    fn team(size: u32) -> Roster {
        let mut roster = Roster::new();
        let players = (0..size).map(|id| player(id, Side::Ally, &format!("p{id}"), 0));
        assert!(roster.step(Event::Players(players.collect())));
        roster
    }

    fn scores(id: u32, points: i32, kills: i32, deaths: u32) -> Event {
        Event::Scores(Scores {
            place: place(id),
            score: Score {
                points,
                kills,
                deaths,
            },
        })
    }

    fn places(roster: &Roster, side: Side) -> Vec<u8> {
        let rows = roster.column(side).iter();
        rows.map(|row| row.place.get()).collect()
    }

    fn whos(roster: &Roster, side: Side) -> Vec<Who> {
        roster.column(side).iter().map(|row| row.who).collect()
    }

    #[test]
    fn a_team_is_ordered_by_points_then_kills_then_deaths() {
        let mut roster = team(4);
        for (event, order) in [
            (scores(2, 10, 0, 0), [2, 0, 1, 3]),
            (scores(3, 10, 1, 0), [3, 2, 0, 1]),
            // More deaths go first, as they did.
            (scores(1, 10, 1, 2), [1, 3, 2, 0]),
            (scores(3, -5, 1, 0), [1, 2, 0, 3]),
        ] {
            assert!(roster.step(event));
            assert_eq!(places(&roster, Side::Ally), order);
        }
        assert!(!roster.step(scores(3, -5, 1, 0)), "the same again");
        assert!(!roster.step(scores(19, 5, 5, 5)), "nobody's place");
    }

    #[test]
    fn up_to_nine_equal_rows_keep_the_order_they_had() {
        let mut roster = team(9);
        roster.step(scores(5, 1, 0, 0));
        roster.step(scores(0, 1, 0, 0));
        assert_eq!(places(&roster, Side::Ally), [5, 0, 1, 2, 3, 4, 6, 7, 8]);
        // Not by their places: 5 came there first and stays.
        roster.step(scores(8, 1, 0, 0));
        assert_eq!(places(&roster, Side::Ally), [5, 0, 8, 1, 2, 3, 4, 6, 7]);
    }

    /// As the original's sort leaves ten equal rows (`ui/arrays.rs`).
    #[test]
    fn a_full_team_of_equal_rows_changes_its_order_at_each_sort() {
        let mut roster = team(10);
        assert_eq!(places(&roster, Side::Ally), [6, 1, 8, 7, 5, 0, 4, 3, 2, 9]);
        let before = places(&roster, Side::Ally);
        roster.step(scores(9, -1, 0, 0));
        let after = places(&roster, Side::Ally);
        assert_eq!(after[9], 9);
        assert_ne!(after[..9], before[..9]);
        // An unchanged score sorts nothing.
        roster.step(scores(9, -1, 0, 0));
        assert_eq!(places(&roster, Side::Ally), after);
    }

    #[test]
    fn names_alone_go_by_clan_and_back_to_the_scores_from_the_places() {
        let names = [
            "zed",
            "[BOT] Adam",
            "[xy] b",
            "Ann",
            "[XY] a",
            "[ab] z",
            "[] odd",
        ];
        let mut roster = Roster::new();
        let players = (0..).zip(names);
        let players = players.map(|(id, name)| player(id, Side::Enemy, name, 0));
        roster.step(Event::Players(players.collect()));
        roster.step(scores(6, 7, 0, 0));
        assert!(roster.step(Event::Shows(Shows::Names)));
        assert!(!roster.step(Event::Shows(Shows::Names)));
        assert_eq!(places(&roster, Side::Enemy), [5, 4, 2, 6, 3, 0, 1]);
        assert!(roster.step(scores(0, 9, 9, 9)));
        assert_eq!(places(&roster, Side::Enemy), [5, 4, 2, 6, 3, 0, 1]);
        assert!(roster.step(Event::Shows(Shows::Scores)));
        assert_eq!(places(&roster, Side::Enemy), [0, 6, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn the_own_name_finds_the_own_row_and_its_squad() {
        use Who::{Ally, Enemy, Own, Squadmate};
        let players = vec![
            player(0, Side::Ally, "Wolf", 2),
            player(1, Side::Ally, "Lynx", 1),
            player(2, Side::Ally, "[SKH] Hunter", 2),
            player(3, Side::Ally, "Fox", 0),
            player(4, Side::Enemy, "Raven", 2),
        ];
        let known = [Squadmate, Ally, Own, Ally];
        let own = || Event::Own("[SKH] Hunter".into());
        // Before the rows and after them.
        let mut first = Roster::new();
        first.step(own());
        first.step(Event::Players(players.clone()));
        let mut later = Roster::new();
        later.step(Event::Players(players));
        assert_eq!(whos(&later, Side::Ally), [Ally; 4]);
        later.step(own());
        for roster in [&mut first, &mut later] {
            assert_eq!(whos(roster, Side::Ally), known);
            assert_eq!(whos(roster, Side::Enemy), [Enemy]);
        }
        // Without a squad nobody is a squadmate.
        later.step(Event::Own("Fox".into()));
        assert_eq!(whos(&later, Side::Ally), [Ally, Ally, Ally, Own]);
    }

    #[test]
    fn who_leaves_keeps_their_row_until_the_next_list() {
        let gone = |name: &str, online| Event::Online {
            name: name.into(),
            online,
        };
        let mut roster = team(3);
        assert!(!roster.step(gone("p1", true)), "here from the start");
        assert!(roster.step(gone("p1", false)));
        assert!(!roster.step(gone("p1", false)));
        assert!(!roster.step(gone("nobody", false)));
        roster.step(scores(1, 5, 0, 0));
        let here = |roster: &Roster| -> Vec<bool> {
            let rows = roster.column(Side::Ally).iter();
            rows.map(|row| row.online).collect()
        };
        assert_eq!(here(&roster), [false, true, true]);
        assert!(roster.step(gone("p1", true)));
        assert_eq!(here(&roster), [true; 3]);
    }
}
