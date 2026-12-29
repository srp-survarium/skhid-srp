//! Calls to the Players window. A page comes by `ranking_set_data`, as
//! much else does: `ranking.rs` tells them apart.
use super::super::ids::DictId;
use super::super::wire::{Fields, int, one, uint};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

/// From 1, the best.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Place(pub NonZeroU32);

/// The weapon most of a player's kills were made with. It travels in the
/// two numbers that were a rating and its change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Favourite {
    pub weapon: DictId,
    pub kills: u32,
}

impl Favourite {
    fn read(row: &Fields<'_>) -> Reply<Option<Self>> {
        let kills = row.uint("ranking")?;
        let weapon = i64::from(kills) - i64::from(row.read("ranking_diff", int)?);
        let weapon = u16::try_from(weapon).map_err(|_| Fault::Argument)?;
        Ok(weapon.try_into().ok().map(|weapon| Self {
            weapon: DictId(weapon),
            kills,
        }))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Player {
    pub place: Place,
    pub name: String,
    pub favourite: Option<Favourite>,
}

impl Player {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            place: Place(NonZeroU32::new(row.uint("place")?).ok_or(Fault::Argument)?),
            name: row.text("nickname")?,
            favourite: Favourite::read(row)?,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// Empty when what was asked lies past the last player.
    Page(Vec<Player>),
    Own(Player),
    Total(u32),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "ranking_set_player" => Player::read(&Fields::of(one(args)?)?).map(Self::Own),
            "ranking_set_players_total_count" => Ok(Self::Total(uint(one(args)?)?)),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::wire::tests::{needs_every_member, object};
    use super::*;

    fn own(ranking: u32, change: i32) -> Value {
        object([
            ("place", 17u32.into()),
            ("nickname", "Stalker".into()),
            ("ranking", ranking.into()),
            ("ranking_diff", change.into()),
        ])
    }

    fn parse(row: &Value) -> Reply<Message> {
        Message::parse("ranking_set_player", std::slice::from_ref(row))
    }

    /// The server's `ranking_numbers`: the kills, then the kills less the
    /// weapon, and two zeros for none.
    #[test]
    fn the_favourite_weapon_is_the_difference_of_two_numbers() {
        let favourite = |ranking, change| match parse(&own(ranking, change)) {
            Ok(Message::Own(player)) => Ok(player.favourite),
            Ok(other) => panic!("{other:?}"),
            Err(fault) => Err(fault),
        };
        let weapon = |id, kills| {
            Ok(Some(Favourite {
                weapon: dict(id),
                kills,
            }))
        };
        assert_eq!(favourite(500, 500 - 363), weapon(363, 500));
        assert_eq!(favourite(3, 3 - 32_767), weapon(32_767, 3));
        assert_eq!(favourite(0, 0), Ok(None));
        assert_eq!(favourite(1, 2), Err(Fault::Argument));
        needs_every_member(&own(1, 1), parse);
    }
}
