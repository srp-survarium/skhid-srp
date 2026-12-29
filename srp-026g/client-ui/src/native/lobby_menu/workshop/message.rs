//! Calls to the workshop and its windows.
use super::super::ids::{DictId, ItemId, Rarity, Silver};
use super::super::inventory::message::Side;
use super::super::item::{self, Modifier};
use super::super::ranking::Row;
use super::super::wire::{Fields, int, list, none, one, rows, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A modification that may be changed for silver.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Changeable {
    pub modifier: Modifier,
    pub available: bool,
    /// Changed before.
    pub changed: bool,
}

/// What came of an upgrade.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Upgrade {
    Failed,
    Made {
        dict: DictId,
        rarity: Rarity,
        /// The modification it gained.
        modifier: Option<Modifier>,
    },
}

/// A gun of the range's desk, by its kinds alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Build {
    pub gun: DictId,
    pub scope: Option<DictId>,
    pub muzzle: Option<DictId>,
    pub grip: Option<DictId>,
    pub second_sight: Option<DictId>,
    pub side: Side,
    /// A bit for each part, in the order of the gun's parts.
    pub parts: u32,
    /// `None` for the gun's usual round.
    pub round: Option<DictId>,
}

/// Where the draws of an item's modifications stand on the server, from
/// which the movie shows the next one before the answer (`S2`, `W2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Roll {
    pub item: ItemId,
    pub seed: u32,
    pub cost: Silver,
    /// Paid for, and one of the offers not chosen yet.
    pub paid: bool,
    /// The next result is this item's.
    pub answers: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// The silver of an upgrade, by the item's level.
    UpgradePrices(Vec<Silver>),
    Upgraded(Upgrade),
    /// The modifications of the item whose window is open, and the silver
    /// a change of one costs.
    Changeable {
        cost: Silver,
        modifiers: Vec<Changeable>,
    },
    /// Those offered in place of one.
    Offers(Vec<Modifier>),
    /// The decal's place was taken or refused in the 3D scene.
    DecalEditDone,
    Rolls(Vec<Roll>),
    /// The range's desk: the lists over a match, on a gun or on none.
    OpenDesk(Option<Build>),
    CloseDesk,
}

impl Build {
    fn read(args: &[Value]) -> Reply<Option<Self>> {
        let [gun, scope, muzzle, grip, second, side, parts, round] = args else {
            return Err(Fault::Argument);
        };
        let build = |gun| {
            Ok(Self {
                gun,
                scope: DictId::or_none(scope)?,
                muzzle: DictId::or_none(muzzle)?,
                grip: DictId::or_none(grip)?,
                second_sight: DictId::or_none(second)?,
                side: Side::read(side)?,
                parts: uint(parts)?,
                round: DictId::or_none(round)?,
            })
        };
        match DictId::or_none(gun)? {
            Some(gun) => build(gun).map(Some),
            None if args.iter().all(|value| uint(value) == Ok(0)) => Ok(None),
            None => Err(Fault::Argument),
        }
    }
}

impl Roll {
    /// `S2` or `W2`, three words of eight hex digits, `0` or `1`.
    fn read(line: &str) -> Reply<Self> {
        let (tag, rest) = line.split_at_checked(2).ok_or(Fault::Argument)?;
        let answers = match tag {
            "S2" => false,
            "W2" => true,
            _ => return Err(Fault::Argument),
        };
        let digits = rest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if rest.len() != 25 || !digits {
            return Err(Fault::Argument);
        }
        let word =
            |at: usize| u32::from_str_radix(&rest[at * 8..][..8], 16).map_err(|_| Fault::Argument);
        Ok(Self {
            item: ItemId(word(0)?.try_into().map_err(|_| Fault::Argument)?),
            seed: word(1)?,
            cost: Silver(word(2)?),
            paid: match &rest[24..] {
                "0" => false,
                "1" => true,
                _ => return Err(Fault::Argument),
            },
            answers,
        })
    }
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "setup_item_craft_prices_general" => {
                list(one(args)?, |cost| uint(cost).map(Silver)).map(Self::UpgradePrices)
            }
            "fill_crafted_item" => {
                let row = Fields::of(one(args)?)?;
                Ok(Self::Upgraded(if row.read("result", int)? == -2 {
                    Upgrade::Failed
                } else {
                    Upgrade::Made {
                        dict: row.read("dict_id", DictId::read)?,
                        rarity: item::rarity(&row)?,
                        modifier: row.optional("new_modifier", |value| {
                            Modifier::read(&Fields::of(value)?)
                        })?,
                    }
                }))
            }
            // No change has a wait or a price in gold any more.
            "fill_item_reroll_data" => {
                let row = Fields::of(one(args)?)?;
                Ok(Self::Changeable {
                    cost: Silver(row.uint("regular_cost")?),
                    modifiers: row.rows("modifiers", |row| {
                        Ok(Changeable {
                            modifier: Modifier::read(row)?,
                            available: row.flag("reroll_available")?,
                            changed: row.flag("was_rerolled_before")?,
                        })
                    })?,
                })
            }
            "fill_item_reroll_options" => rows(one(args)?, Modifier::read).map(Self::Offers),
            "exit_decal_edit" => none(args, Self::DecalEditDone),
            "srp_desk_open" => Build::read(args).map(Self::OpenDesk),
            "srp_desk_close" => none(args, Self::CloseDesk),
            _ => Err(Fault::UnknownMethod),
        }
    }

    /// Every row is one item's, the first as well.
    pub fn rolls(rows: &[Row]) -> Reply<Self> {
        rows.iter()
            .map(|row| Roll::read(&row.line))
            .collect::<Reply<_>>()
            .map(Self::Rolls)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::{dict, item};
    use super::super::super::item::tests::{modifier, modifier_row};
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    #[test]
    fn an_upgrade_fails_or_makes_an_item() {
        let made = object([
            ("result", 0.into()),
            ("dict_id", 363u32.into()),
            ("rarity_level", 2u32.into()),
            ("new_modifier", modifier_row(9)),
        ]);
        let parse = |row: &Value| Message::parse("fill_crafted_item", std::slice::from_ref(row));
        assert_eq!(
            parse(&made),
            Ok(Message::Upgraded(Upgrade::Made {
                dict: dict(363),
                rarity: Rarity(2),
                modifier: Some(modifier(9)),
            }))
        );
        let failed = with(&made, "result", Some((-2).into()));
        assert_eq!(parse(&failed), Ok(Message::Upgraded(Upgrade::Failed)));
        needs_every_member(&with(&made, "new_modifier", None), parse);
    }

    #[test]
    fn a_change_costs_silver_whatever_the_modification() {
        let mut row = modifier_row(9);
        for name in ["reroll_available", "was_rerolled_before"] {
            row = with(&row, name, Some(true.into()));
        }
        let data = object([
            ("reroll_time", 0u32.into()),
            ("regular_cost", 1500u32.into()),
            ("premium_cost", 0u32.into()),
            ("modifiers", Value::List(vec![row])),
        ]);
        assert_eq!(
            Message::parse("fill_item_reroll_data", &[data]),
            Ok(Message::Changeable {
                cost: Silver(1500),
                modifiers: vec![Changeable {
                    modifier: modifier(9),
                    available: true,
                    changed: true,
                }],
            })
        );
        assert_eq!(
            Message::parse(
                "fill_item_reroll_options",
                &[Value::List(vec![modifier_row(9)])]
            ),
            Ok(Message::Offers(vec![modifier(9)]))
        );
    }

    /// `tell_open` of the patch: zeros for the kit's own gun.
    #[test]
    fn the_desk_opens_on_a_gun_or_on_its_lists() {
        let open = |numbers: [u32; 8]| Message::parse("srp_desk_open", &numbers.map(Value::from));
        assert_eq!(open([0; 8]), Ok(Message::OpenDesk(None)));
        let Ok(Message::OpenDesk(Some(build))) = open([363, 69, 0, 0, 2206, 1, 5, 369]) else {
            panic!()
        };
        assert_eq!((build.gun, build.scope), (dict(363), Some(dict(69))));
        assert_eq!((build.muzzle, build.side), (None, Side::Right));
        assert_eq!(build.parts, 5);
        assert_eq!(open([0, 69, 0, 0, 0, 0, 0, 0]), Err(Fault::Argument));
        assert_eq!(open([363, 0, 0, 0, 0, 2, 0, 0]), Err(Fault::Argument));
        assert_eq!(
            Message::parse("srp_desk_open", &[363u32.into()]),
            Err(Fault::Argument)
        );
    }

    /// The server's `item_rolls`.
    #[test]
    fn a_roll_is_three_words_and_a_flag() {
        assert_eq!(
            Roll::read("W20000000ddeadbeef000005dc1"),
            Ok(Roll {
                item: item(13),
                seed: 0xDEAD_BEEF,
                cost: Silver(1500),
                paid: true,
                answers: true,
            })
        );
        for bad in [
            "S20000000ddeadbeef000005dc",
            "S20000000ddeadbeef000005dc2",
            "S20000000dDEADBEEF000005dc0",
            "S200000000deadbeef000005dc0",
            "K10000000ddeadbeef000005dc0",
            "Sж",
        ] {
            assert_eq!(Roll::read(bad), Err(Fault::Argument), "{bad}");
        }
    }
}
