//! The rooms' wire. A request is the game's own for a page of players, at a
//! start in the rooms' range. Its answer comes with the players' pages, told
//! apart by its first row's place (`docs/notes/lobby.md` 2.16.3).
use super::form::LastRoom;
use super::list::{FriendRoom, Listing};
use super::members::{Members, Place};
use super::own::{CardPlace, Serial, Standing};
use super::pool::Page;
use crate::Value;
use std::fmt;
use ui_model::rooms::{FIRST, FORM, Key, LAST, MEMBERS, Offer, POOL, PinReceipt, STATE};
use ui_model::{Fault, Reply};

const CHAT: u32 = FIRST + 30;
const FRIENDS: u32 = FIRST + 40;
const VOTE: u32 = FIRST + 50;
const KICK: u32 = FIRST + 100;
const PIN: u32 = FIRST + 10_000;
const MOVE: u32 = FIRST + 20_000;

/// A row of `ranking_set_data`: its place, and its `nickname`. It has no
/// `Debug`: one row holds a PIN.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Row<'a> {
    pub place: u32,
    pub text: &'a str,
}

impl Row<'_> {
    /// Whether an answer that begins with this row is the rooms'.
    pub fn is_of_rooms(&self) -> bool {
        (FIRST..=LAST).contains(&self.place)
    }
}

/// Everything the server answers the rooms' window. It has one more answer,
/// to the pool bits only older movies sent.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    List(Listing),
    Standing(Standing),
    Pool(Page),
    LastRoom(LastRoom),
    Members(Members),
    Friends(Vec<FriendRoom>),
    /// Whether a join or Play offers another loadout or room.
    Offer(Offer),
    PinTaken(PinTaken),
}

/// The PIN was taken: the join it was given for may go.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PinTaken(pub(super) PinReceipt);

impl fmt::Debug for PinTaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PinTaken")
    }
}

impl Answer {
    pub fn parse(rows: &[Row<'_>]) -> Reply<Self> {
        let (&Row { place, text: head }, rest) = rows.split_first().ok_or(Fault::Argument)?;
        // The server counts the rows up from the start it was asked at.
        if !(place..).zip(rows).all(|(place, row)| row.place == place) {
            return Err(Fault::Argument);
        }
        let kind = head
            .strip_prefix("S1;")
            .and_then(|rest| rest.split(';').next());
        match (kind, place, rest) {
            (Some("L"), FIRST, _) => Listing::parse(head, rest).map(Self::List),
            (Some("N" | "R"), STATE, _) => Standing::parse(head, rest).map(Self::Standing),
            (Some("M"), POOL..CHAT, _) => Page::parse(place - POOL, head, rest).map(Self::Pool),
            (Some("F"), FORM, _) => LastRoom::parse(head, rest).map(Self::LastRoom),
            (Some("G"), MEMBERS, _) => Members::parse(head, rest).map(Self::Members),
            (Some("Y"), FRIENDS, _) => FriendRoom::parse_all(head, rest).map(Self::Friends),
            (Some("O"), _, []) => Offer::parse(place, head)
                .map(Self::Offer)
                .ok_or(Fault::Argument),
            (Some("K"), _, []) => PinReceipt::parse(place, head)
                .map(|receipt| Self::PinTaken(PinTaken(receipt)))
                .ok_or(Fault::Argument),
            _ => Err(Fault::Argument),
        }
    }
}

/// One request: `request_players_range(start, count)`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ask {
    start: u32,
    count: u8,
}

/// A PIN's start is the PIN.
impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if (PIN..MOVE).contains(&self.start) {
            f.write_str("Ask(PIN)")
        } else {
            write!(f, "Ask({}, {})", self.start - FIRST, self.count)
        }
    }
}

impl Ask {
    /// 31 rooms, the most the server lists, and the head.
    pub(super) const LIST: Self = Self {
        start: FIRST,
        count: 32,
    };
    pub(super) const STATE: Self = Self::one(STATE);
    pub(super) const LAST_ROOM: Self = Self::one(FORM);
    /// The room's chat is up: its last lines, and its new ones from now on.
    pub(super) const CHAT: Self = Self::one(CHAT);
    pub(super) const FRIENDS: Self = Self::one(FRIENDS);

    /// The request at an address the request machine worked out.
    pub(super) const fn one(start: u32) -> Self {
        Self { start, count: 1 }
    }

    /// As many rows as an answer holds.
    pub(super) fn pool(page: u8) -> Self {
        Self {
            start: POOL + u32::from(page),
            count: 255,
        }
    }

    pub(super) fn members(key: Key) -> Self {
        Self::one(MEMBERS + key.get())
    }

    pub(super) fn vote(card: CardPlace) -> Self {
        Self::one(VOTE + u32::from(card.0))
    }

    pub(super) fn kick(serial: Serial, place: Place) -> Self {
        Self::one(KICK + serial.of(place))
    }

    pub(super) fn change_team(serial: Serial, place: Place) -> Self {
        Self::one(MOVE + serial.of(place))
    }

    pub(super) fn start(self) -> u32 {
        self.start
    }

    pub fn call(self) -> (&'static str, Vec<Value>) {
        let args = vec![self.start.into(), u32::from(self.count).into()];
        ("request_players_range", args)
    }
}

/// A room made in one request: `find_players`, whose text the server reads
/// (`RoomCreate`).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Create(pub(super) String);

/// It holds the PIN.
impl fmt::Debug for Create {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Create")
    }
}

impl Create {
    pub fn call(&self) -> (&'static str, Vec<Value>) {
        ("find_players", vec![self.0.as_str().into()])
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// An answer as `ranking_set_data` brings it.
    pub fn parse(place: u32, texts: &[&str]) -> Reply<Answer> {
        let row = |(place, &text)| Row { place, text };
        Answer::parse(&(place..).zip(texts).map(row).collect::<Vec<_>>())
    }

    /// The rows the server writes, held to its writers by a test of the
    /// `survarium` crate.
    const SERVER: &str = include_str!("../../../../../scripts/rooms-start/server_rows.tsv");

    fn rows_of(case: &str) -> Vec<Row<'static>> {
        let mut rows = Vec::new();
        for line in SERVER.lines().skip(1) {
            let mut cells = line.splitn(3, '\t');
            if cells.next() == Some(case) {
                rows.push(Row {
                    place: cells.next().unwrap().parse().unwrap(),
                    text: cells.next().unwrap(),
                });
            }
        }
        rows
    }

    pub fn server_rows(case: &str) -> Answer {
        Answer::parse(&rows_of(case)).unwrap()
    }

    #[test]
    fn every_answer_the_server_is_held_to_is_taken() {
        let mut cases: Vec<&str> = SERVER
            .lines()
            .skip(1)
            .map(|line| line.split('\t').next().unwrap())
            .collect();
        cases.dedup();
        // The last goes the other way.
        assert_eq!(cases.pop(), Some("create"));
        assert_eq!(cases.len(), 16);
        for case in cases {
            let rows = rows_of(case);
            assert!(rows[0].is_of_rooms());
            assert!(Answer::parse(&rows).is_ok(), "{case}");
            // No row may be missing from its middle.
            if let [first, _, _, ..] = rows[..] {
                let torn = [&[first], &rows[2..]].concat();
                assert!(Answer::parse(&torn).is_err(), "{case}");
            }
        }
    }

    #[test]
    fn an_answer_belongs_to_the_place_it_was_asked_at() {
        for (place, text) in [
            (STATE, "S1;N;0;0;0"),
            (FIRST, "S1;L;0;0"),
            (MEMBERS, "S1;G;42;0"),
            (FRIENDS, "S1;Y;0"),
            (FIRST + 400_013, "S1;O;13;2;3;7;9;8;0"),
            (PIN, "S1;K;1"),
        ] {
            assert!(parse(place, &[text]).is_ok(), "{text}");
            assert!(parse(place + 1, &[text]).is_err(), "{text}");
            assert!(parse(place, &[text, "x"]).is_err(), "{text}");
        }
        assert!(Answer::parse(&[]).is_err());
        assert!(parse(STATE, &["M1;0"]).is_err());
        // Nothing here sends a pool's bits.
        assert!(parse(FIRST + 1_000_000, &["S1;B;0;16"]).is_err());
        let place = |place| Row { place, text: "" }.is_of_rooms();
        assert_eq!(
            [FIRST - 1, FIRST, LAST, LAST + 1].map(place),
            [false, true, true, false]
        );
    }

    #[test]
    fn a_request_is_a_call_the_host_knows() {
        let (name, args) = Ask::LIST.call();
        assert_eq!(
            (name, &args[..]),
            ("request_players_range", &[FIRST.into(), 32u32.into()][..])
        );
        assert_eq!(Ask::vote(CardPlace(7)).start(), FIRST + 57);
        assert_eq!(format!("{:?}", Ask::one(PIN + 42)), "Ask(PIN)");
        assert_eq!(format!("{:?}", Ask::pool(1)), "Ask(11, 255)");
        assert_eq!(format!("{:?}", Create("S1C;P0042;1".to_owned())), "Create");
    }
}
