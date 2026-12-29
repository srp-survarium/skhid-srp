//! Calls to the squad's panel.
use super::super::ids::{AccountId, DictId};
use super::super::wire::{flag, narrow, one, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A place in the squad beside the player's own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Place(u8);

impl Place {
    /// The game empties these before each refill.
    pub const ALL: [Self; 3] = [Self(0), Self(1), Self(2)];

    fn read(value: &Value) -> Reply<Self> {
        let index: usize = narrow::<u8>(value)?.into();
        Self::ALL.get(index).copied().ok_or(Fault::Argument)
    }

    pub fn index(self) -> usize {
        self.0.into()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The player leads the squad, or is in none.
    Leads(bool),
    Member {
        place: Place,
        name: String,
        account: AccountId,
        ready: bool,
    },
    /// What the member shows: the level's arrow, and the gun in hand.
    Gear {
        place: Place,
        arrow: u32,
        weapon: Option<DictId>,
    },
    Empty(Place),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_squad_commander_mode" => Ok(Self::Leads(flag(one(args)?)?)),
            "set_squad_player" => match args {
                [place, name, account, ready] => Ok(Self::Member {
                    place: Place::read(place)?,
                    name: text(name)?,
                    account: AccountId(uint(account)?),
                    ready: flag(ready)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_squad_player_type" => match args {
                [place, arrow, weapon] => Ok(Self::Gear {
                    place: Place::read(place)?,
                    arrow: uint(arrow)?,
                    weapon: DictId::or_none(weapon)?,
                }),
                _ => Err(Fault::Argument),
            },
            "remove_squad_player" => Place::read(one(args)?).map(Self::Empty),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::*;

    #[test]
    fn a_member_has_a_place_and_maybe_a_gun() {
        assert_eq!(
            Message::parse(
                "set_squad_player",
                &[1u32.into(), "Stalker".into(), 77u32.into(), true.into()]
            ),
            Ok(Message::Member {
                place: Place(1),
                name: "Stalker".into(),
                account: AccountId(77),
                ready: true,
            })
        );
        let gear = |weapon: u32| {
            Message::parse(
                "set_squad_player_type",
                &[0u32.into(), 3u32.into(), weapon.into()],
            )
        };
        let shown = |weapon| {
            Ok(Message::Gear {
                place: Place(0),
                arrow: 3,
                weapon,
            })
        };
        assert_eq!(gear(363), shown(Some(dict(363))));
        assert_eq!(gear(0), shown(None));
        assert_eq!(
            Message::parse("remove_squad_player", &[3u32.into()]),
            Err(Fault::Argument)
        );
    }
}
