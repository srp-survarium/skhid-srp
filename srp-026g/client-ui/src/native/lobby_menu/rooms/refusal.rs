//! Why the server did not do what was asked, and how long it is said.
use super::fields::{Fields, read};
use std::time::Duration;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refusal {
    NoSuchRoom,
    WrongPin,
    Full,
    InMatch,
    TooManyRooms,
    OutdatedGame,
    /// A room asked for with no map of the pool.
    NoMap,
    Maintenance,
    Kicked,
    InClanTeam,
    GearOverCap,
    /// Taken out of the room at its match's start.
    KitUnfit,
    LoadoutRefused,
    /// Play and Join are grey by the same rule: nothing is said.
    KitCannotPlay,
    PublicCreate,
    NotSquadLeader,
    /// Why a room's match did not start, but for the pause.
    BotsAtLimit {
        running: u32,
        most: u32,
    },
    BotsNotReady,
    /// No room with bots is made for so long yet.
    BotsPause {
        secs: u32,
    },
    MatchNotMade,
    TooFew {
        ready: u32,
        needed: u32,
    },
}

/// `X;<a>;<b>`.
pub(super) fn numbers(row: &str) -> Reply<(u32, u32)> {
    read(row, "X;", |f| Ok((f.number()?, f.number()?)))
}

impl Refusal {
    /// A state's code, with the numbers of the row behind its head. 0 is no
    /// refusal; 1 went with the setting it told of.
    pub(super) fn parse(
        fields: &mut Fields<'_>,
        numbers: Option<(u32, u32)>,
    ) -> Reply<Option<Self>> {
        Ok(Some(match (fields.number::<u8>()?, numbers) {
            (0, None) => return Ok(None),
            (2, None) => Self::NoSuchRoom,
            (3, None) => Self::WrongPin,
            (4, None) => Self::Full,
            (5, None) => Self::InMatch,
            (6, None) => Self::TooManyRooms,
            (7, None) => Self::OutdatedGame,
            (8, None) => Self::NoMap,
            (9, None) => Self::Maintenance,
            (10, None) => Self::Kicked,
            (11, None) => Self::InClanTeam,
            (12, None) => Self::GearOverCap,
            (13, None) => Self::KitUnfit,
            (14, None) => Self::LoadoutRefused,
            (15, None) => Self::KitCannotPlay,
            (16, None) => Self::PublicCreate,
            (17, None) => Self::NotSquadLeader,
            (18, Some((running, most))) => Self::BotsAtLimit { running, most },
            (19, None) => Self::BotsNotReady,
            (20, Some((secs, 0))) => Self::BotsPause { secs },
            (21, None) => Self::MatchNotMade,
            (22, Some((ready, needed))) => Self::TooFew { ready, needed },
            _ => return Err(Fault::Argument),
        }))
    }

    /// Its text. The limit's and the lack of players' take their two
    /// numbers, the pause's its seconds as a clock.
    pub fn key(self) -> Option<&'static str> {
        Some(match self {
            Self::NoSuchRoom => "st_srp_rooms_code_2",
            Self::WrongPin => "st_srp_rooms_code_3",
            Self::Full => "st_srp_rooms_code_4",
            Self::InMatch => "st_srp_rooms_code_5",
            Self::TooManyRooms => "st_srp_rooms_code_6",
            Self::OutdatedGame => "st_srp_rooms_code_7",
            Self::NoMap => "st_srp_rooms_code_8",
            Self::Maintenance => "st_srp_rooms_code_9",
            Self::Kicked => "st_srp_rooms_code_10",
            Self::InClanTeam => "st_srp_rooms_code_11",
            Self::GearOverCap => "st_srp_rooms_code_12",
            Self::KitUnfit => "st_srp_rooms_code_13",
            Self::LoadoutRefused => "st_srp_rooms_code_14",
            Self::KitCannotPlay => return None,
            Self::PublicCreate => "st_srp_rooms_code_16",
            Self::NotSquadLeader => "st_srp_rooms_code_17",
            Self::BotsAtLimit { .. } => "st_srp_pvb_at_limit_count",
            Self::BotsNotReady => "st_srp_rooms_code_19",
            Self::BotsPause { .. } => "st_srp_rooms_code_20",
            Self::MatchNotMade => "st_srp_rooms_code_21",
            Self::TooFew { .. } => "st_srp_rooms_code_22",
        })
    }
}

/// What the window says went wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Said {
    /// The window's own word, until the server has one.
    PinNotFourDigits,
    Refused(Refusal),
}

/// The word said now. A press takes it away.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Word {
    #[default]
    None,
    PinNotFourDigits,
    Refused {
        why: Refusal,
        since: Duration,
    },
}

/// Whether a state tells of the room, or of no room, as the one before did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Told {
    OfTheSame,
    OfAnother,
}

impl Word {
    /// The server says a refusal once. The states that follow leave it this
    /// long.
    const STAYS: Duration = Duration::from_secs(8);

    pub fn after(self, refused: Option<Refusal>, told: Told, now: Duration) -> Self {
        if let Some(why) = refused {
            return Self::Refused { why, since: now };
        }
        match (self, told) {
            (Self::PinNotFourDigits, Told::OfTheSame) => self,
            (Self::Refused { since, .. }, Told::OfTheSame)
                if now.saturating_sub(since) < Self::STAYS =>
            {
                self
            }
            _ => Self::None,
        }
    }

    pub fn said(self) -> Option<Said> {
        match self {
            Self::None => None,
            Self::PinNotFourDigits => Some(Said::PinNotFourDigits),
            Self::Refused { why, .. } => why.key().is_some().then_some(Said::Refused(why)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::{Answer, tests::*};
    use super::super::own::Standing;
    use super::*;

    /// The answer in no room to a request with this code.
    fn outside(rows: &[&str]) -> Reply<Option<Refusal>> {
        match parse(2_060_000_001, rows)? {
            Answer::Standing(Standing::Outside { refused, .. }) => Ok(refused),
            _ => panic!(),
        }
    }

    #[test]
    fn every_code_of_the_server_has_its_refusal() {
        use Refusal::*;
        // `RoomCode::number` and `numbers_row`.
        for (code, refusal) in [
            (2, NoSuchRoom),
            (3, WrongPin),
            (4, Full),
            (5, InMatch),
            (6, TooManyRooms),
            (7, OutdatedGame),
            (8, NoMap),
            (9, Maintenance),
            (10, Kicked),
            (11, InClanTeam),
            (12, GearOverCap),
            (13, KitUnfit),
            (14, LoadoutRefused),
            (15, KitCannotPlay),
            (16, PublicCreate),
            (17, NotSquadLeader),
            (19, BotsNotReady),
            (21, MatchNotMade),
        ] {
            let head = format!("S1;N;{code};0;0");
            assert_eq!(outside(&[&head]), Ok(Some(refusal)));
            // `RoomsText.CODES`: a text by the code's own number, none for 15.
            let key = format!("st_srp_rooms_code_{code}");
            assert_eq!(refusal.key(), (code != 15).then_some(&*key));
            // It has no numbers.
            assert!(outside(&[&head, "X;1;2"]).is_err());
        }
        assert_eq!(outside(&["S1;N;0;0;0"]), Ok(None));
        for none in ["1", "23", "-1", ""] {
            assert!(outside(&[&format!("S1;N;{none};0;0")]).is_err(), "{none}");
        }
    }

    #[test]
    fn the_codes_with_numbers_bring_them_in_a_row_of_their_own() {
        for (case, refusal) in [
            (
                "18",
                Refusal::BotsAtLimit {
                    running: 5,
                    most: 5,
                },
            ),
            ("19", Refusal::BotsNotReady),
            ("20", Refusal::BotsPause { secs: 245 }),
            ("21", Refusal::MatchNotMade),
            (
                "22",
                Refusal::TooFew {
                    ready: 1,
                    needed: 2,
                },
            ),
        ] {
            let Answer::Standing(Standing::Outside { refused, .. }) =
                server_rows(&format!("out.{case}"))
            else {
                panic!()
            };
            assert_eq!(refused, Some(refusal));
            let Answer::Standing(Standing::Member { refused, .. }) =
                server_rows(&format!("in.{case}"))
            else {
                panic!()
            };
            assert_eq!(refused, Some(refusal));
        }
        assert!(outside(&["S1;N;22;0;0"]).is_err());
        assert!(outside(&["S1;N;20;0;0", "X;245;1"]).is_err());
        assert!(outside(&["S1;N;22;0;0", "X;1"]).is_err());
    }

    #[test]
    fn a_refusal_stays_eight_seconds_over_the_states_that_follow() {
        let at = Duration::from_millis;
        let full = Word::None.after(Some(Refusal::Full), Told::OfTheSame, at(1000));
        assert_eq!(full.said(), Some(Said::Refused(Refusal::Full)));
        assert_eq!(full.after(None, Told::OfTheSame, at(8999)), full);
        assert_eq!(full.after(None, Told::OfTheSame, at(9000)), Word::None);
        // Into a room, or out of it: another matter.
        assert_eq!(full.after(None, Told::OfAnother, at(1001)), Word::None);
        // The window's own word waits for one of the server's.
        let pin = Word::PinNotFourDigits;
        assert_eq!(pin.after(None, Told::OfTheSame, at(90_000)), pin);
        assert_eq!(pin.after(None, Told::OfAnother, at(1)), Word::None);
        let wrong = pin.after(Some(Refusal::WrongPin), Told::OfTheSame, at(2));
        assert_eq!(wrong.said(), Some(Said::Refused(Refusal::WrongPin)));
        // A kit that cannot play is not told, and hides what was said.
        let kit = wrong.after(Some(Refusal::KitCannotPlay), Told::OfTheSame, at(3));
        assert_eq!(kit.said(), None);
    }
}
