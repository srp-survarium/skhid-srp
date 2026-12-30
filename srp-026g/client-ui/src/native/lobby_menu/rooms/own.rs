//! Where the player is: in a room, in a full one's queue, or in none.
use super::super::ids::{Faction, Grade};
use super::super::ranking::Row;
use super::super::wire::digits;
use super::action::Seat;
use super::fields::{Fields, read};
use super::members::{MOST, Member, Place};
use super::refusal::{Refusal, numbers};
use super::terms::{
    Cap, Fit, Kind, MapId, Mode, Phase, Private, Seats, SquadMark, TeamSize, fighter,
};
use std::num::NonZeroU8;
use ui_model::rooms::Key;
use ui_model::{Fault, Reply};

/// The answer to the state's poll and to everything done to a room.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Standing {
    Outside {
        queue: Option<Queue>,
        refused: Option<Refusal>,
    },
    Member {
        room: Box<Room>,
        /// Why another room did not take the player, or no match started.
        refused: Option<Refusal>,
    },
}

/// A full room waited for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Queue {
    pub key: Key,
    /// 1 is the first.
    pub place: u32,
}

/// The player's own room.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Room {
    pub key: Key,
    pub grade: Grade,
    pub cap: Cap,
    pub seats: Seats,
    pub phase: Phase,
    /// The players its vote waits for.
    pub least: u8,
    pub(super) serial: Serial,
    pub door: Door,
    cards: Vec<Card>,
    members: Vec<Member>,
    me: Place,
    /// What its last match played, or plays now.
    pub last: Option<Shown>,
    /// A room of a lower cap that would take the player now.
    pub switch: Option<Switch>,
    pub way_in: Option<WayIn>,
}

/// Changes when a member comes or goes. A request that names a member by
/// its place says of which list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Serial(u32);

impl Serial {
    /// A place in this list, as a kick, a move and a question about the
    /// member name it.
    pub fn of(self, place: Place) -> Seat {
        const CHECKS: u32 = 495;
        Seat(u32::from(place.0) + MOST as u32 * (self.0 % CHECKS))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Door {
    Public(Option<MixedBallot>),
    /// Its owner starts its matches and arranges its teams: one a member.
    Private(Private, Vec<Team>),
}

/// A vote between matches of players alone and matches with bots.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct MixedBallot {
    /// Those of the match the vote leads to, or of the one played.
    pub bots: u8,
    /// This many cards, the first ones, are played with bots.
    pub bot_cards: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Team {
    First,
    Second,
}

/// A map as a room shows it, in the mode its match plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Shown {
    pub map: MapId,
    pub mode: Mode,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Card {
    pub shown: Shown,
    pub votes: u8,
    /// The player voted for it.
    pub mine: bool,
    /// Who meets in Faction Wars, by team.
    pub factions: Option<[Faction; 2]>,
}

/// A card's place in the vote.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct CardPlace(pub(super) u8);

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Switch {
    pub key: Key,
    pub cap: Grade,
    pub players: u8,
    pub a_side: TeamSize,
    pub name: String,
}

/// Of a member who is not in the match its room plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WayIn {
    /// It goes in by itself in this many seconds, or when it asks.
    Opens(u32),
    Held(Hold),
}

/// Why a match takes nobody now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hold {
    AnotherJoins = 1,
    Loading = 2,
    LastSeconds = 3,
    Full = 4,
    Maintenance = 5,
    Ending = 6,
    PlayerLimit = 7,
    NoWorld = 8,
    RaceLate = 9,
}

impl Hold {
    const ALL: [Self; 9] = [
        Self::AnotherJoins,
        Self::Loading,
        Self::LastSeconds,
        Self::Full,
        Self::Maintenance,
        Self::Ending,
        Self::PlayerLimit,
        Self::NoWorld,
        Self::RaceLate,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::AnotherJoins => "st_srp_rooms_join_why_1",
            Self::Loading => "st_srp_rooms_join_why_2",
            Self::LastSeconds => "st_srp_rooms_join_why_3",
            Self::Full => "st_srp_rooms_join_why_4",
            Self::Maintenance => "st_srp_rooms_join_why_5",
            Self::Ending => "st_srp_rooms_join_why_6",
            Self::PlayerLimit => "st_srp_rooms_join_why_7",
            Self::NoWorld => "st_srp_rooms_join_why_8",
            Self::RaceLate => "st_srp_rooms_join_why_9",
        }
    }
}

/// The rows behind a head. Each kind has its turn, and most may be missing.
struct Rest<'a>(&'a [Row]);

impl<'a> Rest<'a> {
    fn next(&mut self, head: &str) -> Option<&'a str> {
        let (row, rest) = self.0.split_first()?;
        row.line.starts_with(head).then(|| {
            self.0 = rest;
            &*row.line
        })
    }

    fn read<T>(
        &mut self,
        head: &str,
        take: impl FnOnce(&mut Fields<'_>) -> Reply<T>,
    ) -> Reply<Option<T>> {
        self.next(head).map(|row| read(row, head, take)).transpose()
    }

    fn all<T>(
        &mut self,
        head: &str,
        most: usize,
        mut take: impl FnMut(usize, &str) -> Reply<T>,
    ) -> Reply<Vec<T>> {
        let mut taken = Vec::new();
        while let Some(row) = self.next(head) {
            taken.push(take(taken.len(), row)?);
        }
        if taken.len() <= most {
            Ok(taken)
        } else {
            Err(Fault::Argument)
        }
    }

    fn end(self) -> Reply<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Fault::Argument)
        }
    }
}

/// The last field of `P` and `W`: a long name is cut, and has no `;`.
fn name(fields: &mut Fields<'_>) -> Reply<String> {
    fields.text().map(str::to_owned)
}

fn card(place: usize, row: &str) -> Reply<Card> {
    read(row, "C;", |f| {
        f.known(place)?;
        let map = f.a_map()?;
        let votes = f.number()?;
        let mine = f.flag()?;
        let mode = f.mode()?;
        let factions = match f.more() {
            None => None,
            Some(first) => {
                let first = fighter(digits(first)?).ok_or(Fault::Argument)?;
                let second = f.one_of(fighter)?;
                if mode != Mode::FactionWars || first == second {
                    return Err(Fault::Argument);
                }
                Some([first, second])
            }
        };
        Ok(Card {
            shown: Shown { map, mode },
            votes,
            mine,
            factions,
        })
    })
}

fn member(place: usize, row: &str) -> Reply<Member> {
    read(row, "P;", |f| {
        let mut member = Member::parse(place, f)?;
        member.name = name(f)?;
        Ok(member)
    })
}

fn team(side: char) -> Reply<Team> {
    match side {
        '0' => Ok(Team::First),
        '1' => Ok(Team::Second),
        _ => Err(Fault::Argument),
    }
}

/// `0`, then `1` to `9` and `a`.
fn squad(mark: char) -> Reply<Option<SquadMark>> {
    let number = match mark {
        'A'..='Z' => None,
        _ => mark.to_digit(36),
    };
    SquadMark::of(number.ok_or(Fault::Argument)? as u8)
}

/// One letter a member, in the list's order.
fn a_member<T>(row: &str, members: usize, of: fn(char) -> Reply<T>) -> Reply<Vec<T>> {
    let marks: Vec<T> = row.chars().map(of).collect::<Reply<_>>()?;
    if marks.len() == members {
        Ok(marks)
    } else {
        Err(Fault::Argument)
    }
}

impl Standing {
    /// `S1;N;<code>;<queue's room>;<place>`, or `S1;R;..` with the room's
    /// rows (`room_state` of the server writes them, in this order).
    pub(super) fn parse(head: &str, rows: &[Row]) -> Reply<Self> {
        let mut rest = Rest(rows);
        let numbers = rest.next("X;").map(numbers).transpose()?;
        if !head.starts_with("S1;N;") {
            return Room::parse(head, numbers, rest);
        }
        rest.end()?;
        read(head, "S1;N;", |f| {
            let refused = Refusal::parse(f, numbers)?;
            let queue = match (f.number()?, f.number()?) {
                (0, 0) => None,
                (_, 0) => return Err(Fault::Argument),
                (key, place) => Some(Queue {
                    key: Key::new(key).ok_or(Fault::Argument)?,
                    place,
                }),
            };
            Ok(Self::Outside { queue, refused })
        })
    }
}

impl Room {
    fn parse(head: &str, numbers: Option<(u32, u32)>, mut rest: Rest<'_>) -> Reply<Standing> {
        const CARDS: usize = 8;
        let cards = rest.all("C;", CARDS, card)?;
        let mut members = rest.all("P;", MOST, member)?;
        let teams = rest.read("A;", |f| a_member(f.text()?, members.len(), team))?;
        let bots = match rest.next("B") {
            None => false,
            Some("B") => true,
            Some(_) => return Err(Fault::Argument),
        };
        if let Some(marks) = rest.read("S;", |f| a_member(f.text()?, members.len(), squad))? {
            for (member, mark) in members.iter_mut().zip(marks) {
                member.squad = mark;
            }
        }
        let way_in = rest.read("J;", |f| match f.text()? {
            "-1" => f
                .one_of(|why| Hold::ALL.into_iter().find(|&hold| hold as u8 == why))
                .map(WayIn::Held),
            secs => digits(secs).map(WayIn::Opens),
        })?;
        let switch = rest.read("W;", |f| {
            Ok(Switch {
                key: f.key()?,
                cap: match f.cap()? {
                    Cap::UpTo(grade) => grade,
                    Cap::Any => return Err(Fault::Argument),
                },
                players: f.number()?,
                a_side: f.team_size()?,
                name: name(f)?,
            })
        })?;
        let last = rest
            .read("L;", |f| {
                Ok(match f.map()? {
                    None => None,
                    Some(map) => Some(Shown {
                        map,
                        mode: f.mode()?,
                    }),
                })
            })?
            .ok_or(Fault::Argument)?;
        let alone = rest.read("Z;", |f| f.number().map(NonZeroU8::new))?;
        rest.end()?;
        let me = members.iter().position(|member| member.me);
        read(head, "S1;R;", |f| {
            let key = f.key()?;
            let grade = f.grade()?;
            let cap = f.cap()?;
            let a_side = f.team_size()?;
            // The room's wait: its clock says what is left of it.
            f.skip_number()?;
            let phase = f.phase()?;
            // Whether the player owns it, as its own row says.
            f.flag()?;
            // The maps of its pool.
            f.skip_number()?;
            f.known(members.len())?;
            let serial = Serial(f.number()?);
            let pin = f.flag()?;
            // The next map: none is fixed before the start.
            f.known(0)?;
            let least = f.number()?;
            let refused = Refusal::parse(f, numbers)?;
            let mixed = match f.more() {
                None => None,
                Some(bots) => Some(MixedBallot {
                    bots: digits(bots)?,
                    bot_cards: f.number()?,
                }),
            };
            let door = match (Private::of(pin, bots), mixed, teams) {
                (None, mixed, None) => Door::Public(mixed),
                (Some(private), None, Some(teams)) => Door::Private(private, teams),
                _ => return Err(Fault::Argument),
            };
            let room = Self {
                key,
                grade,
                cap,
                seats: Seats {
                    a_side,
                    alone: alone.flatten(),
                },
                phase,
                least,
                serial,
                door,
                cards,
                members,
                // At most 20 of them.
                me: Place(me.ok_or(Fault::Argument)? as u8),
                last,
                switch,
                way_in,
            };
            Ok(Standing::Member {
                room: Box::new(room),
                refused,
            })
        })
    }

    pub fn cards(&self) -> impl Iterator<Item = (CardPlace, &Card)> {
        (0..).map(CardPlace).zip(&self.cards)
    }

    pub fn members(&self) -> impl Iterator<Item = (Place, &Member)> {
        (0..).map(Place).zip(&self.members)
    }

    pub fn me(&self) -> &Member {
        &self.members[usize::from(self.me.0)]
    }

    pub(super) fn at(&self, place: Place) -> Option<&Member> {
        self.members.get(usize::from(place.0))
    }

    pub fn kind(&self) -> Kind {
        match self.door {
            Door::Public(_) => Kind::Public,
            Door::Private(private, _) => Kind::Private(private),
        }
    }

    /// The owner of a private room. A public one has none that has a say.
    pub fn is_mine(&self) -> bool {
        matches!(self.door, Door::Private(..)) && self.me().owner
    }

    /// The two teams of a private room, but where each plays alone.
    pub fn teams(&self) -> Option<&[Team]> {
        match &self.door {
            Door::Private(_, teams) if self.seats.alone.is_none() => Some(teams),
            _ => None,
        }
    }

    pub fn may_start(&self) -> bool {
        self.is_mine() && self.phase == Phase::Waiting
    }

    pub fn may_move(&self) -> bool {
        self.teams().is_some() && self.may_start()
    }

    pub fn may_kick(&self, member: &Member) -> bool {
        self.is_mine() && !member.me
    }

    /// The seat its match keeps for the player, whose game was started anew:
    /// Play takes it back.
    pub(super) fn keeps_seat(&self) -> bool {
        self.me().in_match
    }

    /// The match it plays.
    pub fn played(&self) -> Option<Shown> {
        match self.phase {
            Phase::Match { .. } => self.last,
            Phase::Waiting | Phase::Vote { .. } => None,
        }
    }

    pub fn humans(&self) -> u8 {
        self.members.len() as u8
    }

    pub fn bots(&self) -> u8 {
        match self.door {
            Door::Public(Some(mixed)) => mixed.bots,
            Door::Public(None) | Door::Private(..) => 0,
        }
    }

    /// What the banner counts its members towards while it waits.
    pub fn wanted(&self) -> u8 {
        match self.door {
            Door::Public(None) => self.least,
            Door::Public(Some(_)) | Door::Private(..) => self.seats.places(),
        }
    }

    pub(super) fn unfit(&self) -> Option<Fit> {
        Some(self.me().fit).filter(|&fit| fit != Fit::Yes)
    }

    /// A member's whole name: its row of the state cuts a long one.
    pub(super) fn whole_name(&self, place: Place, seen: Option<&str>) -> Option<String> {
        let cut = &self.at(place)?.name;
        let head = cut.strip_suffix('…').unwrap_or(cut);
        let whole = seen.filter(|whole| whole.starts_with(head));
        Some(whole.unwrap_or(cut).to_owned())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::message::{Answer, tests::*};
    use super::*;

    pub fn room(rows: &[&str]) -> Reply<(Room, Option<Refusal>)> {
        match parse(2_060_000_001, rows)? {
            Answer::Standing(Standing::Member { room, refused }) => Ok((*room, refused)),
            _ => Err(Fault::Argument),
        }
    }

    /// A public room of one level: the vote between players and bots.
    pub const PUBLIC: [&str; 8] = [
        "S1;R;1008;2;15;8;30;3;42;0;12;2;1009;0;0;2;0;13;1",
        "C;0;61;1;0;2",
        "C;1;75;1;1;21;4;1",
        "P;0;3;1;0;0;0;0;Alice",
        "P;1;7;0;1;0;2;0;Bob",
        "S;aa",
        "W;9;10;4;8;Level 2",
        "L;46;18",
    ];

    #[test]
    fn a_private_rooms_rows_are_the_servers() {
        let Answer::Standing(Standing::Member { room, refused }) = server_rows("in.0") else {
            panic!()
        };
        assert_eq!((room.key.get(), refused), (1001, None));
        assert_eq!(room.phase, Phase::Waiting);
        assert_eq!(room.kind(), Kind::Private(Private::Bots));
        use Team::{First, Second};
        assert_eq!(room.teams(), Some(&[First, Second, First][..]));
        let modes: Vec<_> = room
            .cards()
            .map(|(_, card)| card.shown.mode.number())
            .collect();
        assert_eq!(modes, [2, 2, 4, 18]);
        assert_eq!(room.me().name, "Alice");
        assert!(room.is_mine() && room.may_start() && room.may_move());
        let kicks: Vec<_> = room.members().map(|(_, m)| room.may_kick(m)).collect();
        assert_eq!(kicks, [false, true, true]);
        assert_eq!((room.last, room.played()), (None, None));
        assert_eq!((room.humans(), room.wanted()), (3, 16));
        assert_eq!(room.serial.of(Place(2)), Seat(22));
    }

    #[test]
    fn a_public_rooms_rows_are_the_servers() {
        let (room, _) = room(&PUBLIC).unwrap();
        assert_eq!(room.phase, Phase::Vote { left: 42 });
        let mixed = MixedBallot {
            bots: 13,
            bot_cards: 1,
        };
        assert_eq!(room.door, Door::Public(Some(mixed)));
        assert_eq!((room.teams(), room.bots(), room.wanted()), (None, 13, 16));
        // Its first member has no say in it.
        assert!(!room.is_mine() && !room.may_start());
        assert_eq!(room.unfit(), Some(Fit::Gear));
        let cards: Vec<_> = room.cards().map(|(_, card)| card).collect();
        assert_eq!(cards[0].factions, None);
        assert_eq!(
            cards[1].factions,
            Some([Faction::Border, Faction::Scavengers])
        );
        assert!(cards[1].mine && !cards[0].mine);
        assert_eq!(room.me().squad.map(SquadMark::get), Some(10));
        let switch = room.switch.as_ref().unwrap();
        assert_eq!((switch.key.get(), &*switch.name), (9, "Level 2"));
        assert_eq!(room.last.unwrap().mode, Mode::Pistols);
        // The check is the serial's rest by 495.
        assert_eq!(room.serial.of(Place(19)), Seat(19 + 20 * 19));
    }

    #[test]
    fn a_match_with_everyone_alone_has_no_teams_to_arrange() {
        // `an_own_sides_match_adds_its_players_as_a_last_row`.
        let rows = [
            "S1;R;7;3;0;8;30;0;0;1;12;1;5;1;0;1;0",
            "C;0;61;0;0;2",
            "P;0;3;1;1;0;0;0;Alice",
            "A;0",
            "B",
            "L;0",
        ];
        let (teams, _) = room(&rows).unwrap();
        assert!(teams.may_move());
        let (alone, _) = room(&[&rows[..], &["Z;10"]].concat()).unwrap();
        assert_eq!((alone.teams(), alone.seats.places()), (None, 10));
        assert!(alone.may_start() && !alone.may_move());
        assert_eq!(alone.kind(), Kind::Private(Private::PinAndBots));
    }

    #[test]
    fn a_member_of_a_room_in_its_match_is_told_how_it_goes_in() {
        let with = |way: &str| {
            let head = "S1;R;13;1;0;8;30;2;65;0;13;1;1;0;0;2;0";
            room(&[head, "P;0;1;1;1;0;0;0;Example", way, "L;61;2"]).map(|told| told.0.way_in)
        };
        assert_eq!(with("J;15"), Ok(Some(WayIn::Opens(15))));
        assert_eq!(with("J;0"), Ok(Some(WayIn::Opens(0))));
        // `rooms_tests.rs`, `made_with_bots.rs`: every reason sent.
        for (why, hold) in (1..).zip(Hold::ALL) {
            assert_eq!(with(&format!("J;-1;{why}")), Ok(Some(WayIn::Held(hold))));
            // `RoomsText.JOIN_WHY`.
            assert_eq!(hold.key(), format!("st_srp_rooms_join_why_{why}"));
        }
        for bad in ["J;-1;0", "J;-1;10", "J;-1", "J;-2", "J;5;1", "J;"] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_name_is_whole_where_the_room_was_asked_for_its_members() {
        let mut rows = PUBLIC;
        let long = format!("P;0;3;1;0;0;0;0;{}…", "x".repeat(29));
        rows[3] = &long;
        let (room, _) = room(&rows).unwrap();
        let whole = "x".repeat(40);
        let name = |place, seen| room.whole_name(Place(place), seen);
        assert_eq!(name(0, Some(&whole)), Some(whole.clone()));
        // The list told is another's by now.
        assert_eq!(name(0, Some("Carol")), Some(format!("{}…", "x".repeat(29))));
        assert_eq!(name(1, None), Some("Bob".to_owned()));
        assert_eq!(name(2, None), None);
    }

    #[test]
    fn a_state_of_another_shape_is_refused() {
        type Change = fn(&mut Vec<String>);
        let changes: [Change; 18] = [
            // tests/movies.rs: no count of cards with bots, and no last map.
            |rows| rows[0] = rows[0].replace(";2;0;13;1", ";2;0;13"),
            |rows| drop(rows.pop()),
            |rows| rows[0] = rows[0].replace(";3;42;", ";1;42;"),
            |rows| rows[0] = rows[0].replace(";0;12;2;", ";0;12;3;"),
            |rows| rows[0] = rows[0].replace(";1009;0;0;", ";1009;0;61;"),
            |rows| rows[0] = rows[0].replace(";1009;0;0;", ";1009;1;0;"),
            |rows| rows[1] = "C;1;61;1;0;2".to_owned(),
            |rows| rows[1] = "C;0;61;1;0;7".to_owned(),
            |rows| rows[1] = "C;0;0;1;0;2".to_owned(),
            |rows| rows[1] = "C;0;61;1;0;2;4;1".to_owned(),
            |rows| rows[2] = "C;1;75;1;1;21;4;4".to_owned(),
            |rows| rows[2] = "C;1;75;1;1;21;4;5".to_owned(),
            |rows| rows[4] = "P;1;7;0;0;0;2;0;Bob".to_owned(),
            |rows| rows[4] = "P;1;7;0;1;0;2;0;Bob;x".to_owned(),
            |rows| rows[5] = "S;a".to_owned(),
            |rows| rows[5] = "S;ab".to_owned(),
            |rows| rows[6] = "W;9;0;4;8;Level 2".to_owned(),
            |rows| rows.swap(5, 6),
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut rows = PUBLIC.map(str::to_owned).to_vec();
            change(&mut rows);
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            assert_eq!(room(&rows).err(), Some(Fault::Argument), "change {index}");
        }
    }

    #[test]
    fn a_queue_has_a_room_and_a_place_in_it() {
        let outside = |head| match parse(2_060_000_001, &[head])? {
            Answer::Standing(Standing::Outside { queue, .. }) => Ok(queue),
            _ => Err(Fault::Argument),
        };
        assert_eq!(outside("S1;N;0;0;0"), Ok(None));
        let queue = outside("S1;N;0;9;2").unwrap().unwrap();
        assert_eq!((queue.key.get(), queue.place), (9, 2));
        for head in ["S1;N;0;9;0", "S1;N;0;0;1", "S1;N;0", "S1;N;0;9;2;1"] {
            assert_eq!(outside(head), Err(Fault::Argument), "{head}");
        }
    }
}
