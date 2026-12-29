//! The rooms' answers, `S1;<kind>;...`. The writers are
//! `lobby/rooms.rs` of the server. Rooms have no call of their own: a
//! request is the game's for a page of players, and `ranking.rs` brings its
//! answer here (`docs/notes/lobby.md` 2.16.3).
use super::super::ranking::Row;
use super::action::FRIENDS;
use super::form::LastRoom;
use super::list::{FriendRoom, Listing};
use super::members::Members;
use super::own::Standing;
use super::pool::{PAGES, Page};
use ui_model::rooms::{FIRST, FORM, MEMBERS, Offer, POOL, PinReceipt, STATE};
use ui_model::{Fault, Reply};

const POOL_END: u32 = POOL + PAGES as u32;

/// Everything the server answers the rooms' window. It has one more answer,
/// to the pool bits only older movies sent.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    /// `L`: the open rooms.
    List(Listing),
    /// `R` or `N`: the player's room, or in none and why. Asked for, and the
    /// answer to any request about a room.
    Standing(Standing),
    /// `M`: a page of the maps a room may play.
    Pool(Page),
    /// `F`: the settings of the last room made.
    LastRoom(LastRoom),
    /// `G`: who is in a room. At one address, whichever room was asked.
    Members(Members),
    /// `Y`: the rooms friends are in.
    Friends(Vec<FriendRoom>),
    /// `O`: whether a join or Play offers another loadout or room.
    Offer(Offer),
    /// `K`: the join the PIN was given for may go.
    PinTaken(PinReceipt),
}

impl Answer {
    /// All rows of an answer. Its kind must be the one its address answers.
    pub fn parse(rows: &[Row]) -> Reply<Self> {
        let (first, rest) = rows.split_first().ok_or(Fault::Argument)?;
        let (place, head) = (first.place, &*first.line);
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
            (Some("M"), POOL..POOL_END, _) => Page::parse(place - POOL, head, rest).map(Self::Pool),
            (Some("F"), FORM, _) => LastRoom::parse(head, rest).map(Self::LastRoom),
            (Some("G"), MEMBERS, _) => Members::parse(head, rest).map(Self::Members),
            (Some("Y"), FRIENDS, _) => FriendRoom::parse_all(head, rest).map(Self::Friends),
            (Some("O"), _, []) => Offer::parse(place, head)
                .map(Self::Offer)
                .ok_or(Fault::Argument),
            (Some("K"), _, []) => PinReceipt::parse(place, head)
                .map(Self::PinTaken)
                .ok_or(Fault::Argument),
            _ => Err(Fault::Argument),
        }
    }
}

#[cfg(test)]
pub(in super::super) mod tests {
    use super::*;

    /// An answer's rows, their places counted up from the first.
    pub fn parse(place: u32, lines: &[&str]) -> Reply<Answer> {
        let row = |(place, &line)| Row::line(place, line);
        Answer::parse(&(place..).zip(lines).map(row).collect::<Vec<_>>())
    }

    /// The rows the server writes, held to its writers by a test of the
    /// `survarium` crate.
    const SERVER: &str = include_str!("../../../../../scripts/rooms-start/server_rows.tsv");

    pub fn rows_of(case: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        for line in SERVER.lines().skip(1) {
            let mut cells = line.splitn(3, '\t');
            if cells.next() == Some(case) {
                let place = cells.next().unwrap().parse().unwrap();
                rows.push(Row::line(place, cells.next().unwrap()));
            }
        }
        rows
    }

    /// The names of the answers among them.
    pub fn cases() -> Vec<&'static str> {
        let mut cases: Vec<&str> = SERVER
            .lines()
            .skip(1)
            .map(|line| line.split('\t').next().unwrap())
            .collect();
        cases.dedup();
        // The last goes the other way.
        assert_eq!(cases.pop(), Some("create"));
        assert_eq!(cases.len(), 16);
        cases
    }

    pub fn server_rows(case: &str) -> Answer {
        Answer::parse(&rows_of(case)).unwrap()
    }

    #[test]
    fn every_answer_the_server_is_held_to_is_taken() {
        for case in cases() {
            let answer = server_rows(case);
            let is_its_own = match case.split('.').next().unwrap() {
                "pool" => matches!(answer, Answer::Pool(_)),
                "form" => matches!(answer, Answer::LastRoom(_)),
                "in" => matches!(answer, Answer::Standing(Standing::Member { .. })),
                "out" => matches!(answer, Answer::Standing(Standing::Outside { .. })),
                "list" => matches!(answer, Answer::List(_)),
                other => panic!("{other}"),
            };
            assert!(is_its_own, "{case}: {answer:?}");
            // No row may be missing from its middle.
            let mut torn = rows_of(case);
            if torn.len() > 2 {
                torn.remove(1);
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
            (POOL, "S1;M;0;0;6.8;8;6.8;10"),
            (FIRST + 400_013, "S1;O;13;2;3;7;9;8;0"),
            (FIRST + 10_000, "S1;K;1"),
        ] {
            assert!(parse(place, &[text]).is_ok(), "{text}");
            assert!(parse(place + 1, &[text]).is_err(), "{text}");
            assert!(parse(place, &[text, "x"]).is_err(), "{text}");
        }
        // Neither the room asked about nor the PIN is in the address.
        assert!(parse(MEMBERS + 42, &["S1;G;42;0"]).is_err());
        assert!(parse(FIRST + 14_321, &["S1;K;1"]).is_err());
        let last = |page| format!("S1;M;0;{page};6.8;8;6.8;10");
        assert!(parse(POOL + 19, &[&last(19)]).is_ok());
        assert!(parse(POOL + 20, &[&last(20)]).is_err());
        assert!(Answer::parse(&[]).is_err());
        for bad in ["S1", "M1;0", "S2;L;0;0", "S1;X;0", "S1;L", "S1;L;1;2;3"] {
            assert!(parse(FIRST, &[bad]).is_err(), "{bad}");
        }
        // Nothing here sends a pool's bits.
        assert!(parse(FIRST + 1_000_000, &["S1;B;0;16"]).is_err());
    }

    #[test]
    fn a_trace_of_an_answer_holds_no_pin() {
        let form = server_rows("form.bots");
        assert!(rows_of("form.bots")[0].line.contains("0042"));
        assert!(!format!("{form:?}").contains("42"), "{form:?}");
    }
}
