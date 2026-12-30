//! The rooms there are.
use super::super::ids::{AccountId, Grade};
use super::super::ranking::Row;
use super::super::wire::digits;
use super::fields::read;
use super::terms::{Cap, Fill, Kind, MapId, Phase, Seats, TeamSize};
use std::num::NonZeroU8;
use ui_model::rooms::Key;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Room {
    pub key: Key,
    pub grade: Grade,
    pub cap: Cap,
    pub seats: Seats,
    /// Its members, humans alone.
    pub players: u8,
    pub phase: Phase,
    /// The map played, or the one ahead in the vote.
    pub map: Option<MapId>,
    pub kind: Kind,
    /// Its owner's name, a long one cut.
    pub name: String,
    pub bots: u8,
    /// The places a join takes now.
    pub free: u8,
    /// How many would play if they came now.
    pub to_play: u8,
}

/// What one who joins finds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Newcomer {
    /// A seat only: the match takes nobody more.
    WaitsForNextMatch,
    /// This many places to play in.
    Plays(u8),
}

impl Room {
    fn parse(row: &str) -> Reply<Self> {
        read(row, "", |f| {
            let key = f.key()?;
            let grade = f.grade()?;
            let cap = f.cap()?;
            let a_side = f.team_size()?;
            let players = f.number()?;
            let phase = f.phase()?;
            let map = f.map()?;
            let kind = match f.text()? {
                "0" => Kind::of(false, false),
                "1" => Kind::of(true, false),
                "2" => Kind::of(false, true),
                "3" => Kind::of(true, true),
                _ => return Err(Fault::Argument),
            };
            // The server writes no `;` in it.
            let name = f.text()?.to_owned();
            let bots = f.number()?;
            let free = f.number()?;
            let alone = match f.text()? {
                "" => None,
                players => NonZeroU8::new(digits(players)?),
            };
            Ok(Self {
                key,
                grade,
                cap,
                seats: Seats { a_side, alone },
                players,
                phase,
                map,
                kind,
                name,
                bots,
                free,
                to_play: f.number()?,
            })
        })
    }

    /// A join waits in its queue.
    pub fn is_full(&self) -> bool {
        self.free == 0 || self.players >= self.seats.capacity()
    }

    pub fn newcomer(&self) -> Newcomer {
        if self.free > 0 && self.to_play == 0 {
            return Newcomer::WaitsForNextMatch;
        }
        let places = self.seats.places().saturating_sub(self.players);
        Newcomer::Plays(self.to_play.min(places))
    }

    pub fn fill(&self) -> Fill {
        self.seats.fill(self.players, self.bots)
    }
}

/// The rooms, part by part as the table shows them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Listing {
    /// All there are. The server lists 31 at most.
    pub total: u32,
    rooms: Vec<Room>,
}

impl Listing {
    /// `S1;L;<total>;<own room or 0>`, then a row a room.
    pub(super) fn parse(head: &str, rows: &[Row]) -> Reply<Self> {
        let total = read(head, "S1;L;", |f| {
            let total = f.number()?;
            // The state says which room is the player's own.
            f.skip_number()?;
            Ok(total)
        })?;
        let mut rooms: Vec<Room> = rows
            .iter()
            .map(|row| Room::parse(&row.line))
            .collect::<Reply<_>>()?;
        rooms.sort_by_key(|room| room.kind.part());
        Ok(Self { total, rooms })
    }

    pub fn all(&self) -> &[Room] {
        &self.rooms
    }

    pub fn get(&self, key: Key) -> Option<&Room> {
        self.rooms.iter().find(|room| room.key == key)
    }

    /// The row above or below that of `chosen`, the first when it has none.
    /// `None`: there is no other to go to.
    pub(super) fn step(&self, chosen: Option<Key>, step: Step) -> Option<Key> {
        let at = self.rooms.iter().position(|room| Some(room.key) == chosen);
        let next = match (at, step) {
            (None, _) => 0,
            (Some(at), Step::Up) => at.checked_sub(1)?,
            (Some(at), Step::Down) => at + 1,
        };
        self.rooms.get(next).map(|room| room.key)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Up,
    Down,
}

/// A room a friend is a member of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct FriendRoom {
    pub account: AccountId,
    pub key: Key,
    pub players: u8,
    pub a_side: TeamSize,
    pub has_pin: bool,
}

impl FriendRoom {
    /// `S1;Y;<count>`, then a row a friend.
    pub(super) fn parse_all(head: &str, rows: &[Row]) -> Reply<Vec<Self>> {
        if read(head, "S1;Y;", |f| f.number::<usize>())? != rows.len() {
            return Err(Fault::Argument);
        }
        rows.iter()
            .map(|row| {
                read(&row.line, "", |f| {
                    Ok(Self {
                        account: f.account()?,
                        key: f.key()?,
                        players: f.number()?,
                        a_side: f.team_size()?,
                        has_pin: f.flag()?,
                    })
                })
            })
            .collect()
    }

    /// The menu offers its queue.
    pub fn is_full(&self) -> bool {
        self.players >= self.a_side.get().saturating_mul(2)
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::{Answer, tests::*};
    use super::super::terms::{Part, Private};
    use super::*;

    fn one(row: &str) -> Reply<Room> {
        match parse(2_060_000_000, &["S1;L;1;0", row])? {
            Answer::List(rooms) => Ok(rooms.all()[0].clone()),
            _ => panic!(),
        }
    }

    #[test]
    fn a_row_says_what_a_newcomer_finds() {
        // `a_list_row_ends_with_who_would_play_and_never_loses_its_counts`.
        let room = one("1234;3;15;8;3;2;65;61;0;Level 3;7;10;;4").unwrap();
        assert_eq!(room.key.get(), 1234);
        assert_eq!(room.phase, Phase::Match { played: 65 });
        assert_eq!(
            (room.cap.lets_in(Grade::new(15)), room.kind),
            (true, Kind::Public)
        );
        assert_eq!(room.name, "Level 3");
        assert_eq!(room.fill().to_string(), "3 (+7) / 16");
        assert_eq!(room.newcomer(), Newcomer::Plays(4));
        assert!(!room.is_full());
        let own = one("1234;3;15;8;3;2;65;61;0;Level 3;7;10;10;4").unwrap();
        assert_eq!(own.fill().to_string(), "3 (+7) / 10");
        // The bots' rooms of server_rows.tsv: one takes players, in the
        // other they wait.
        let Answer::List(rooms) = server_rows("list") else {
            panic!()
        };
        let newcomers: Vec<_> = rooms.all().iter().map(Room::newcomer).collect();
        assert_eq!(newcomers, [Newcomer::Plays(4), Newcomer::WaitsForNextMatch]);
        assert_eq!(rooms.total, 2);
        assert_eq!(rooms.all()[0].kind, Kind::Private(Private::Bots));
        // `a_room_counts_down_from_two_and_plays_the_card_voted_for`.
        let waiting = one("7;6;0;6;1;0;0;0;0;Alice;0;11;;11").unwrap();
        assert_eq!((waiting.phase, waiting.map), (Phase::Waiting, None));
        assert_eq!(waiting.newcomer(), Newcomer::Plays(11));
    }

    #[test]
    fn a_room_is_full_by_its_free_places_or_its_seats() {
        assert!(one("9;1;0;8;4;0;0;0;0;Open;12;0;;12").unwrap().is_full());
        assert!(one("9;1;0;8;16;0;0;0;0;Open;0;1;;0").unwrap().is_full());
        // Seats still count where each is alone in a match of ten.
        assert!(!one("9;1;0;8;12;0;0;0;2;Open;0;4;10;4").unwrap().is_full());
    }

    #[test]
    fn the_table_goes_part_by_part_and_the_arrows_with_it() {
        // The rooms of `room_pin_press`, each with the fields of today.
        let Ok(Answer::List(rooms)) = parse(
            2_060_000_000,
            &[
                "S1;L;4;0",
                "9;1;0;8;1;0;0;0;0;Open;0;15;;15",
                "13;1;0;8;1;0;0;0;1;Example;0;15;;15",
                "12;1;0;8;1;0;0;0;2;Bots;0;15;;15",
                "11;1;0;8;1;0;0;0;0;Other;0;15;;15",
            ],
        ) else {
            panic!()
        };
        let shown: Vec<_> = rooms
            .all()
            .iter()
            .map(|room| (room.key.get(), room.kind.part()))
            .collect();
        assert_eq!(
            shown,
            [
                (9, Part::Open),
                (11, Part::Open),
                (12, Part::WithBots),
                (13, Part::WithPin)
            ]
        );
        let step = |from, step| rooms.step(Key::new(from), step).map(Key::get);
        assert_eq!(step(9, Step::Down), Some(11));
        assert_eq!(step(12, Step::Up), Some(11));
        assert_eq!((step(9, Step::Up), step(13, Step::Down)), (None, None));
        // The chosen room is gone.
        assert_eq!(step(77, Step::Up), Some(9));
        assert_eq!(Listing::default().step(None, Step::Down), None);
    }

    #[test]
    fn a_row_of_another_shape_is_refused() {
        for row in [
            // The rows of tests/movies.rs, a server's before 2026-12-07.
            "9;1;0;8;1;0;0;0;0;Open;0;15",
            "9;1;0;8;1;0;0;0;0;Open;0;15;",
            "9;1;0;8;1;0;0;0;0;Open;0;15;;15;0",
            "0;1;0;8;1;0;0;0;0;Open;0;15;;15",
            "100000;1;0;8;1;0;0;0;0;Open;0;15;;15",
            "9;1;0;8;1;1;5;0;0;Open;0;15;;15",
            "9;1;0;8;1;0;5;0;0;Open;0;15;;15",
            "9;1;0;8;1;0;0;0;4;Open;0;15;;15",
            "9;1;0;8;-1;0;0;0;0;Open;0;15;;15",
            "9;1;0;8;+1;0;0;0;0;Open;0;15;;15",
            "9;1;0;8;1;0;0;0;0;Open;0;15;;",
        ] {
            assert_eq!(one(row).err(), Some(Fault::Argument), "{row}");
        }
        for head in ["S1;L;3", "S1;L;x;0", "S2;L;3;0"] {
            assert!(parse(2_060_000_000, &[head]).is_err(), "{head}");
        }
    }

    #[test]
    fn a_friends_room_says_how_to_join_it() {
        // `the_friends_rooms_say_how_to_join_each`.
        let rows = ["S1;Y;2", "4000000001;99999;20;10;1", "7;12;1;8;0"];
        let Ok(Answer::Friends(friends)) = parse(2_060_000_040, &rows) else {
            panic!()
        };
        assert_eq!(friends[0].account, AccountId(4_000_000_001));
        assert_eq!((friends[0].is_full(), friends[0].has_pin), (true, true));
        assert_eq!((friends[1].is_full(), friends[1].has_pin), (false, false));
        assert_eq!(friends[1].key.get(), 12);
        assert!(parse(2_060_000_040, &["S1;Y;0"]).is_ok());
        assert!(parse(2_060_000_040, &rows[..2]).is_err());
        assert!(parse(2_060_000_040, &["S1;Y;1", "7;12;1;8;2"]).is_err());
    }
}
