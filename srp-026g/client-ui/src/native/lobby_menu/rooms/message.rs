//! The rooms' answers, `S1;<kind>;...`. The writers are
//! `lobby/rooms.rs` of the server. Rooms have no call of their own.
use super::super::ids::AccountId;
use super::super::ranking::Row;
use super::super::wire::Line;
use std::ops::RangeInclusive;
use ui_model::rooms::{FIRST, FORM, Key, MEMBERS, Offer, POOL, PinReceipt, STATE};
use ui_model::{Fault, Reply};

const FRIENDS: u32 = FIRST + 40;
/// Pages of the pool, an address each.
const POOL_LAST: u32 = POOL + 19;

/// An answer whose fields package `SO1` types: the head's behind the kind,
/// and the rows after it, not split, since a name in one may hold a `;`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Sheet {
    pub head: Vec<String>,
    pub rows: Vec<String>,
}

/// The form holds the PIN of the player's last room.
impl std::fmt::Debug for Sheet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sheet({} + {})", self.head.len(), self.rows.len())
    }
}

/// A room a friend is a member of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct FriendRoom {
    pub account: AccountId,
    pub key: Key,
    pub players: u8,
    pub size: u8,
    pub pin: bool,
}

impl FriendRoom {
    fn read(row: &Row) -> Reply<Self> {
        let mut line = Line::of(&row.line);
        let room = Self {
            account: AccountId(line.number()?),
            key: Key::new(line.number()?).ok_or(Fault::Argument)?,
            players: line.number()?,
            size: line.number()?,
            pin: match line.word()? {
                "0" => false,
                "1" => true,
                _ => return Err(Fault::Argument),
            },
        };
        line.end()?;
        Ok(room)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// `L`: the open rooms.
    List(Sheet),
    /// `R`: the player's room, asked for or after any request.
    Room(Sheet),
    /// `N`: in none, with why and the place in a queue.
    Outside(Sheet),
    /// `M`: a page of the maps a room may play.
    Pool { page: u8, sheet: Sheet },
    /// `F`: the settings of the last room made.
    Form(Sheet),
    /// `G`: who is in a room. The key is the room's that was asked.
    Members { room: Key, sheet: Sheet },
    /// `O`: whether another loadout suits the room better.
    Offer(Offer),
    /// `K`: the PIN is kept for the next join.
    PinTaken(PinReceipt),
    /// `Y`.
    FriendRooms(Vec<FriendRoom>),
}

impl Message {
    /// `rows` are those after the first, `place` and `head` the first's.
    /// The kind must be the one its address answers.
    pub fn answer(place: u32, head: &str, rows: &[Row]) -> Reply<Self> {
        let mut fields = Line::after(head, "S1")?;
        let kind = fields.word()?;
        let fields: Vec<_> = std::iter::from_fn(|| fields.more())
            .map(str::to_owned)
            .collect();
        let sheet = |count: RangeInclusive<usize>| {
            if count.contains(&fields.len()) {
                Ok(Sheet {
                    head: fields.clone(),
                    rows: rows.iter().map(|row| row.line.clone()).collect(),
                })
            } else {
                Err(Fault::Argument)
            }
        };
        match (kind, place) {
            ("L", FIRST) => sheet(1..=2).map(Self::List),
            ("R", STATE) => sheet(15..=17).map(Self::Room),
            ("N", STATE) => sheet(3..=3).map(Self::Outside),
            ("M", POOL..=POOL_LAST) => {
                let sheet = sheet(4..=6)?;
                let page = (place - POOL) as u8;
                if sheet.head[1] == page.to_string() {
                    Ok(Self::Pool { page, sheet })
                } else {
                    Err(Fault::Argument)
                }
            }
            ("F", FORM) => sheet(9..=9).map(Self::Form),
            // At the base address, whichever room was asked.
            ("G", MEMBERS) => {
                let sheet = sheet(2..=2)?;
                let room = sheet.head[0].parse().ok().and_then(Key::new);
                Ok(Self::Members {
                    room: room.ok_or(Fault::Argument)?,
                    sheet,
                })
            }
            ("Y", FRIENDS) => {
                let rooms = rows
                    .iter()
                    .map(FriendRoom::read)
                    .collect::<Reply<Vec<_>>>()?;
                if fields == [rooms.len().to_string()] {
                    Ok(Self::FriendRooms(rooms))
                } else {
                    Err(Fault::Argument)
                }
            }
            ("O", _) => Offer::parse(place, head)
                .map(Self::Offer)
                .ok_or(Fault::Argument),
            ("K", _) => PinReceipt::parse(place, head)
                .map(Self::PinTaken)
                .ok_or(Fault::Argument),
            _ => Err(Fault::Argument),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(rows: &[(u32, &str)]) -> Reply<Message> {
        let (place, head) = rows[0];
        let rows: Vec<_> = rows[1..]
            .iter()
            .map(|&(place, line)| Row::line(place, line))
            .collect();
        Message::answer(place, head, &rows)
    }

    /// Every answer the server's own test writes down, `rooms-start`.
    #[test]
    fn each_of_the_servers_answers_is_taken() {
        const ROWS: &str = include_str!("../../../../../scripts/rooms-start/server_rows.tsv");
        let mut answers: Vec<(&str, Vec<(u32, &str)>)> = Vec::new();
        for line in ROWS.lines().skip(1) {
            let mut fields = line.splitn(3, '\t');
            let (case, place, row) = (
                fields.next().unwrap(),
                fields.next().unwrap().parse().unwrap(),
                fields.next().unwrap(),
            );
            match answers.last_mut() {
                Some((same, rows)) if *same == case => rows.push((place, row)),
                _ => answers.push((case, vec![(place, row)])),
            }
        }
        let mut taken = 0;
        for (case, rows) in answers {
            let message = answer(&rows);
            match case.split('.').next().unwrap() {
                "pool" => assert!(matches!(message, Ok(Message::Pool { page: 0, .. }))),
                "form" => assert!(matches!(message, Ok(Message::Form(_))), "{case}"),
                "in" => assert!(matches!(message, Ok(Message::Room(_))), "{case}"),
                "out" => assert!(matches!(message, Ok(Message::Outside(_))), "{case}"),
                "list" => assert!(matches!(message, Ok(Message::List(_)))),
                // What the movie asks, not an answer.
                "create" => continue,
                other => panic!("{other}"),
            }
            taken += 1;
        }
        assert!(taken > 12, "{taken}");
    }

    /// The lines of `lobby_rooms` and `room_pin_press`.
    #[test]
    fn an_answer_must_stand_at_its_own_address() {
        let ok = |place, line| answer(&[(place, line)]).is_ok();
        assert!(ok(2_060_000_001, "S1;N;0;0;0"));
        assert!(!ok(2_060_000_002, "S1;N;0;0;0"));
        assert!(ok(2_060_000_010, "S1;M;13;0;4.8;8"));
        assert!(!ok(2_060_000_011, "S1;M;13;0;4.8;8"));
        assert!(ok(2_060_400_013, "S1;O;13;2;3;7;9;8;0"));
        assert!(!ok(2_060_400_009, "S1;O;13;2;3;7;9;8;0"));
        assert!(ok(2_060_010_000, "S1;K;1"));
        assert!(!ok(2_060_014_321, "S1;K;1"));
        assert!(ok(2_060_300_000, "S1;G;42;0"));
        assert!(!ok(2_060_300_042, "S1;G;42;0"));
        // Only a movie long gone sent its maps in parts.
        assert!(!ok(2_061_000_000, "S1;B;0;16"));
        for bad in ["S1", "S2;L;0", "S1;X;0", "S1;L", "S1;L;1;2;3"] {
            assert!(!ok(FIRST, bad), "{bad}");
        }
    }

    /// The server's `friend_names`.
    #[test]
    fn friends_rooms_are_as_many_as_said() {
        let rows = [
            (FRIENDS, "S1;Y;2"),
            (FRIENDS + 1, "4000000001;99999;20;10;1"),
            (FRIENDS + 2, "7;12;1;8;0"),
        ];
        let Ok(Message::FriendRooms(rooms)) = answer(&rows) else {
            panic!()
        };
        assert_eq!(rooms[0].account, AccountId(4_000_000_001));
        assert_eq!((rooms[1].key.get(), rooms[1].pin), (12, false));
        assert_eq!(answer(&rows[..2]), Err(Fault::Argument));
    }

    #[test]
    fn a_sheet_keeps_a_pin_out_of_a_trace() {
        let form = answer(&[(FORM, "S1;F;1;8;1;0;30;4;0042;6;18")]).unwrap();
        assert!(!format!("{form:?}").contains("0042"));
    }
}
