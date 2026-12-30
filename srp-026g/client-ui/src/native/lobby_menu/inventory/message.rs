//! Calls about what the account owns, and the server's names for it.
use super::super::catalogue::fit::Place;
use super::super::ids::{DictId, Faction, ItemId, Rarity};
use super::super::item::{self, Modifier};
use super::super::ranking::Row;
use super::super::wire::{Fields, Line, bit, int, list, one, rows, text, uint};
use crate::Value;
use std::num::NonZeroU32;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    Left,
    Right,
}

impl Side {
    pub fn read(value: &Value) -> Reply<Self> {
        Ok(if bit(value)? { Self::Right } else { Self::Left })
    }

    pub fn code(self) -> u32 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

/// Something fitted to an item, as the item's record says it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fitted {
    Item {
        item: ItemId,
        /// The record's own slot: a decal's, a camouflage's.
        slot: u32,
    },
    Kit(WeaponKit),
}

/// The one record that holds what a weapon has fitted beside its decals
/// (patch 68). It names one item; of the others it knows only the kind.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct WeaponKit {
    /// The item it names, and that one's place.
    pub own: Option<(ItemId, Place)>,
    pub camouflage: Option<DictId>,
    pub muzzle: Option<DictId>,
    pub grip: Option<DictId>,
    pub second_sight: Option<DictId>,
    /// Of the second sight, also when that is the item it names.
    pub side: Side,
}

impl Fitted {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let Some(own) = row.optional("kit_own", uint)? else {
            return Ok(Self::Item {
                item: row.read("id", ItemId::read)?,
                slot: row.uint("param")?,
            });
        };
        let named = |name| row.read(name, DictId::or_none);
        let own = Place::of_weapon(own).ok_or(Fault::Argument)?;
        Ok(Self::Kit(WeaponKit {
            own: row.read("id", ItemId::or_none)?.map(|item| (item, own)),
            camouflage: named("kit_camo")?,
            muzzle: named("kit_muzzle")?,
            grip: named("kit_grip")?,
            second_sight: named("kit_second")?,
            side: row.read("kit_side", Side::read)?,
        }))
    }
}

/// A sight's mark as it is, and the choices there are (patch 396).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Reticle {
    pub pattern: u32,
    pub size: u32,
    pub colour: u32,
    pub brightness: u32,
    /// The names of the patterns and colours are the ends of text keys.
    pub patterns: Vec<String>,
    pub sizes: u32,
    pub colours: Vec<String>,
}

impl Reticle {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let names = |value: &Value| list(value, text);
        Ok(Self {
            pattern: row.uint("pattern")?,
            size: row.uint("size")?,
            colour: row.uint("colour")?,
            brightness: row.uint("brightness")?,
            patterns: row.read("patterns", names)?,
            sizes: row.uint("sizes")?,
            colours: row.read("colours", names)?,
        })
    }
}

/// `fill_item_ui`, 0x287E30, with the members of patches 68 and 396.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Item {
    pub id: ItemId,
    pub dict: DictId,
    /// Whose goods it is. What the game writes for an item of none was not
    /// established, so any number that names no faction is none.
    pub faction: Option<Faction>,
    /// Units of a stack, or the condition out of a hundred.
    pub amount: u32,
    /// The item it is fitted to.
    pub host: Option<ItemId>,
    pub fitted: Vec<Fitted>,
    pub modifiers: Vec<Modifier>,
    pub rarity: Rarity,
    pub second_sight: Option<ItemId>,
    pub reticle: Option<Reticle>,
    /// The marks of the sights the account does not own. The game gives
    /// them once, with the first item that may have them.
    pub reticle_offers: Vec<(DictId, Reticle)>,
}

impl Item {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: row.read("id", ItemId::read)?,
            dict: row.read("dictId", DictId::read)?,
            faction: row.read("faction_id", |value| {
                int(value)?;
                Ok(Faction::read(value).ok())
            })?,
            amount: row.uint("condition_or_stack")?,
            host: row.read("is_attached_to", ItemId::or_none)?,
            fitted: row.rows("upgrades", Fitted::read)?,
            modifiers: row.read("modifiers", Modifier::list)?,
            rarity: item::rarity(row)?,
            second_sight: row.optional("srp_second_item", ItemId::read)?,
            reticle: row.optional("srp_reticle", |value| Reticle::read(&Fields::of(value)?))?,
            reticle_offers: row
                .optional("srp_reticle_offers", |offers| {
                    rows(offers, |offer| {
                        Ok((offer.read("dictId", DictId::read)?, Reticle::read(offer)?))
                    })
                })?
                .unwrap_or_default(),
        })
    }
}

/// Why the account's names come.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NamesFor {
    /// After a sign-in: no rename sent before it is answered any more.
    SignIn,
    /// The answer to the oldest rename, done or refused.
    Rename,
    /// They changed otherwise: a named item was sold.
    Change,
}

/// A page of the account's own names. The last one ends the list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Names<K> {
    pub why: NamesFor,
    pub page: u8,
    pub pages: u8,
    pub names: Vec<(K, String)>,
}

impl<K> Names<K> {
    /// `<version>;<why>;<page>;<pages>`, then a row a name whose place says
    /// what it names.
    pub fn answer(
        version: &str,
        head: &str,
        rows: &[Row],
        key: impl Fn(u32) -> Option<K>,
    ) -> Reply<Self> {
        let mut line = Line::after(head, version)?;
        let why = match line.number::<u8>()? {
            0 => NamesFor::SignIn,
            1 => NamesFor::Rename,
            2 => NamesFor::Change,
            _ => return Err(Fault::Argument),
        };
        let (page, pages) = (line.number()?, line.number()?);
        line.end()?;
        let names = rows
            .iter()
            .map(|row| Ok((key(row.place).ok_or(Fault::Argument)?, row.line.clone())))
            .collect::<Reply<_>>()?;
        Ok(Self {
            why,
            page,
            pages,
            names,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    All(Vec<Item>),
    /// One item as it is now. It has none of our members: the item keeps
    /// the ones it had.
    One(Box<Item>),
    /// It is gone, and leaves the item it was fitted to.
    Sold(ItemId),
    /// `N1`: the items the player named.
    Names(Names<ItemId>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "setup_inventory_data" => rows(one(args)?, Item::read).map(Self::All),
            "update_inventory_item" => {
                Ok(Self::One(Box::new(Item::read(&Fields::of(one(args)?)?)?)))
            }
            "on_item_sold" => ItemId::read(one(args)?).map(Self::Sold),
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub fn names(head: &str, rows: &[Row]) -> Reply<Self> {
        Names::answer("N1", head, rows, |id| NonZeroU32::new(id).map(ItemId)).map(Self::Names)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::ids::tests::{dict, item};
    use super::super::super::item::tests::modifier_row;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    /// What 0x287E30 writes of every item.
    pub(crate) fn row(id: u32, dict: u16, amount: u32) -> Value {
        object([
            ("id", id.into()),
            ("dictId", u32::from(dict).into()),
            ("faction_id", 0.into()),
            ("condition_or_stack", amount.into()),
            ("modifiers", Value::List(vec![])),
            ("rarity_level", 0u32.into()),
            ("is_attached_to", 0u32.into()),
            ("upgrades", Value::List(vec![])),
        ])
    }

    /// A weapon's kit record as patch 68 writes it, of its own item and of
    /// the kinds it names.
    pub(crate) fn kit(own: (u32, Place), named: &[(&str, u16)], side: Side) -> Value {
        let mut kit = object([
            ("id", own.0.into()),
            ("param", 3u32.into()),
            ("kit_own", own.1.code().into()),
            ("kit_camo", 0u32.into()),
            ("kit_muzzle", 0u32.into()),
            ("kit_grip", 0u32.into()),
            ("kit_second", 0u32.into()),
            ("kit_side", side.code().into()),
        ]);
        for &(name, dict) in named {
            kit = with(&kit, name, Some(u32::from(dict).into()));
        }
        kit
    }

    /// The rifle of `shooting_range`.
    fn rifle() -> Value {
        let bonuses = Value::List(vec![modifier_row(3)]);
        with(&row(13, 363, 100), "modifiers", Some(bonuses))
    }

    pub(crate) fn read(row: &Value) -> Reply<Item> {
        match Message::parse("update_inventory_item", std::slice::from_ref(row))? {
            Message::One(item) => Ok(*item),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_item_is_read_whole() {
        needs_every_member(&rifle(), read);
        let plain = read(&rifle()).unwrap();
        assert_eq!((plain.id, plain.dict), (item(13), dict(363)));
        assert_eq!(plain.host, None);
        assert_eq!((plain.reticle, plain.reticle_offers), (None, vec![]));
        let fitted = with(&rifle(), "is_attached_to", Some(13u32.into()));
        assert_eq!(read(&fitted).unwrap().host, Some(item(13)));
        for (code, faction) in [(3, Some(Faction::Renaissance)), (-1, None), (0, None)] {
            let row = with(&rifle(), "faction_id", Some(code.into()));
            assert_eq!(read(&row).unwrap().faction, faction);
        }
    }

    #[test]
    fn a_weapon_kit_names_one_item_and_the_kinds_of_the_others() {
        let record = object([("id", 70u32.into()), ("param", 1u32.into())]);
        let named = [("kit_camo", 900), ("kit_second", 2206)];
        let kit = kit((71, Place::Muzzle), &named, Side::Right);
        let fitted = |rows: Vec<Value>| {
            read(&with(&rifle(), "upgrades", Some(Value::List(rows)))).map(|item| item.fitted)
        };
        assert_eq!(
            fitted(vec![record, kit.clone()]),
            Ok(vec![
                Fitted::Item {
                    item: item(70),
                    slot: 1
                },
                Fitted::Kit(WeaponKit {
                    own: Some((item(71), Place::Muzzle)),
                    camouflage: Some(dict(900)),
                    muzzle: None,
                    grip: None,
                    second_sight: Some(dict(2206)),
                    side: Side::Right,
                })
            ])
        );
        assert!(fitted(vec![with(&kit, "kit_side", None)]).is_err());
        let nowhere = with(&kit, "kit_own", Some(14u32.into()));
        assert!(fitted(vec![nowhere]).is_err());
    }

    /// `ReticleMember::fill` of the patch.
    #[test]
    fn a_sight_has_its_mark_and_the_first_one_the_offers() {
        let names = |names: &[&str]| Value::List(names.iter().map(|&n| n.into()).collect());
        let mark = object([
            ("pattern", 1u32.into()),
            ("size", 0u32.into()),
            ("colour", 2u32.into()),
            ("brightness", 5u32.into()),
            ("sizes", 3u32.into()),
            ("patterns", names(&["dot", "eotech_ring"])),
            ("colours", names(&["red", "green", "blue"])),
        ]);
        let offer = with(&mark, "dictId", Some(2207u32.into()));
        let row = with(&rifle(), "srp_reticle", Some(mark.clone()));
        let row = with(&row, "srp_reticle_offers", Some(Value::List(vec![offer])));
        let sight = read(&row).unwrap();
        let reticle = sight.reticle.unwrap();
        assert_eq!((reticle.sizes, reticle.patterns.len()), (3, 2));
        assert_eq!(sight.reticle_offers, [(dict(2207), reticle)]);
        needs_every_member(&mark, |mark| {
            read(&with(&rifle(), "srp_reticle", Some(mark.clone())))
        });
    }

    #[test]
    fn an_empty_inventory_and_a_sale() {
        assert_eq!(
            Message::parse("setup_inventory_data", &[Value::List(vec![])]),
            Ok(Message::All(vec![]))
        );
        assert_eq!(
            Message::parse("setup_inventory_data", &[rifle()]),
            Err(Fault::Argument)
        );
        assert_eq!(
            Message::parse("on_item_sold", &[0u32.into()]),
            Err(Fault::Argument)
        );
    }
}
