//! Calls to the squad's panel. The game tells a squad anew at every change
//! of it, in one go (0x2277C0): its places empty, who leads, the leader,
//! the soldier. With no squad the places stay empty.
use super::super::ids::{AccountId, DictId};
use super::super::wire::{flag, narrow, one, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// Who leads the squad, or the clan's team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lead {
    Mine,
    Anothers,
}

/// A squad is a pair: our server adds no third.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seat {
    Leader,
    Soldier,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Member {
    pub account: AccountId,
    pub name: String,
    /// Comes along with a Play. The leader always is.
    pub ready: bool,
}

/// What a member shows: the level's arrow, and the gun in hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Gear {
    pub arrow: u32,
    pub weapon: Option<DictId>,
}

/// Whose gear it is. The game counts these from the player, not from the
/// leader as the seats.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wearer {
    /// Told only while the player leads (0x2223CC).
    Own,
    Mate,
    /// The mate when their kit was asked for, and no more as it came.
    FormerMate,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    /// Of all three places, one after another, so that of one is that of all.
    Emptied,
    /// `Mine` too when there is no squad.
    Leads(Lead),
    Seated(Seat, Member),
    Gear(Wearer, Gear),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "remove_squad_player" => match narrow::<u8>(one(args)?)? {
                0..=2 => Ok(Self::Emptied),
                _ => Err(Fault::Argument),
            },
            "set_squad_commander_mode" => Ok(Self::Leads(if flag(one(args)?)? {
                Lead::Mine
            } else {
                Lead::Anothers
            })),
            "set_squad_player" => match args {
                [seat, name, account, ready] => Ok(Self::Seated(
                    match uint(seat)? {
                        0 => Seat::Leader,
                        1 => Seat::Soldier,
                        _ => return Err(Fault::Argument),
                    },
                    Member {
                        account: AccountId(uint(account)?),
                        name: text(name)?,
                        ready: flag(ready)?,
                    },
                )),
                _ => Err(Fault::Argument),
            },
            "set_squad_player_type" => match args {
                [wearer, arrow, weapon] => Ok(Self::Gear(
                    match uint(wearer)? {
                        0 => Wearer::Own,
                        1 => Wearer::Mate,
                        2 => Wearer::FormerMate,
                        _ => return Err(Fault::Argument),
                    },
                    Gear {
                        arrow: uint(arrow)?,
                        weapon: DictId::or_none(weapon)?,
                    },
                )),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::*;

    #[test]
    fn a_member_has_a_seat_and_maybe_a_gun() {
        let member = |seat: u32| {
            Message::parse(
                "set_squad_player",
                &[seat.into(), "Stalker".into(), 77u32.into(), true.into()],
            )
        };
        let stalker = Member {
            account: AccountId(77),
            name: "Stalker".into(),
            ready: true,
        };
        assert_eq!(member(1), Ok(Message::Seated(Seat::Soldier, stalker)));
        assert_eq!(member(2), Err(Fault::Argument));
        let gear = |weapon: u32| {
            Message::parse(
                "set_squad_player_type",
                &[1u32.into(), 3u32.into(), weapon.into()],
            )
        };
        let shown = |weapon| Ok(Message::Gear(Wearer::Mate, Gear { arrow: 3, weapon }));
        assert_eq!(gear(363), shown(Some(dict(363))));
        assert_eq!(gear(0), shown(None));
        let emptied = |place: u32| Message::parse("remove_squad_player", &[place.into()]);
        assert_eq!(emptied(2), Ok(Message::Emptied));
        assert_eq!(emptied(3), Err(Fault::Argument));
    }
}
