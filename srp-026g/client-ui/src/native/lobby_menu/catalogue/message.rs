//! The catalogue's lists, each sent whole. `items-catalogue` makes its
//! tables of them: categories, icons, what fits what.
use super::super::ids::{DictId, Level, PropertyId, Rarity, Silver, slot};
use super::super::item::{self, Property};
use super::super::wire::{Fields, flag, int, list, one, rows, some_text, text, uint};
use crate::Value;
use ui_model::{Fault, Reply, slots::Slot};

/// The item dictionary's category, by which slots and filters go.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Category(pub u32);

/// A cell of the category's icon sheet, both from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct IconCell {
    pub row: u32,
    pub column: u32,
}

impl IconCell {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            row: row.uint("icon_row")?,
            column: row.uint("icon_column")?,
        })
    }
}

/// What the game tells of weapons, rounds and vouchers only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sort {
    Weapon { two_handed: bool },
    Round { clip: u32, clips_per_bag: u32 },
    Voucher(u32),
    Other,
}

/// A bonus every item of the kind has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Innate {
    pub name: String,
    pub icon: u32,
    pub properties: Vec<Property>,
}

/// `fill_items_dictionary_impl`, 0x286410.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Entry {
    pub dict: DictId,
    pub name: String,
    pub description: Option<String>,
    pub icon: IconCell,
    pub category: Category,
    pub level: Level,
    /// The level a room and a match count it as.
    pub match_level: Level,
    pub cost: Silver,
    pub sort: Sort,
    pub stack: bool,
    pub fills_pocket: bool,
    /// Kilograms.
    pub weight: f64,
    pub rarity: Rarity,
    pub properties: Vec<Property>,
    pub innate: Vec<Innate>,
    pub camouflage: bool,
    pub decals: bool,
    /// Slots its model has beside the ones of its category.
    pub more_slots: Vec<u32>,
}

impl Entry {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        let sort = match (
            row.optional("double_handed", flag)?,
            row.optional("clip_size", uint)?,
            row.optional("voucher_type", uint)?,
        ) {
            (Some(two_handed), None, None) => Sort::Weapon { two_handed },
            (None, Some(clip), None) => Sort::Round {
                clip,
                clips_per_bag: row.uint("required_bags")?,
            },
            (None, None, Some(voucher)) => Sort::Voucher(voucher),
            (None, None, None) => Sort::Other,
            _ => return Err(Fault::Argument),
        };
        Ok(Self {
            dict: row.read("dictId", DictId::read)?,
            name: row.text("name")?,
            description: row.read("descr", some_text)?,
            icon: IconCell::read(row)?,
            category: Category(row.uint("category")?),
            level: Level(row.uint("level")?),
            match_level: Level(row.uint("match_making_level")?),
            cost: Silver(row.uint("cost")?),
            sort,
            stack: row.flag("is_stack")?,
            fills_pocket: row.optional("fills_whole_pocket", flag)?.unwrap_or(false),
            weight: row.number("weight")?,
            rarity: item::rarity(row)?,
            properties: row.rows("item_properties", Property::read)?,
            innate: row.rows("modifiers", |innate| {
                Ok(Innate {
                    name: innate.text("name")?,
                    icon: innate.uint("icon")?,
                    properties: innate.rows("props", Property::read)?,
                })
            })?,
            camouflage: row.flag("camo_available")?,
            decals: row.read("decal_available", int)? != 0,
            more_slots: row.read("additional_slots", |slots| list(slots, uint))?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Better {
    Lower,
    Higher,
}

/// How a modifier acts on the property.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Acts {
    Adds,
    Multiplies,
}

/// What a property is called and how it is shown. The game writes of it
/// what its description has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct PropertyInfo {
    pub id: PropertyId,
    pub name: Option<String>,
    pub description: Option<String>,
    pub postfix: Option<String>,
    pub icon: Option<u32>,
    /// The bar's ends, as the description's texts of numbers.
    pub least: String,
    pub most: String,
    pub comparable: bool,
    pub better: Option<Better>,
    pub acts: Option<Acts>,
}

impl PropertyInfo {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: PropertyId(row.uint("prop_id")?),
            name: row.optional("prop_name", text)?,
            description: row.optional("description", text)?,
            postfix: row.optional("postfix", text)?,
            icon: row.optional("prop_icon", uint)?,
            least: row.text("min_value")?,
            most: row.text("max_value")?,
            comparable: row.optional("comparable", flag)?.unwrap_or(false),
            better: match row.optional("direction", uint)? {
                None => None,
                Some(0) => Some(Better::Lower),
                Some(1) => Some(Better::Higher),
                Some(_) => return Err(Fault::Argument),
            },
            acts: match row.optional("modifier_type", uint)? {
                None | Some(2) => None,
                Some(0) => Some(Acts::Adds),
                Some(1) => Some(Acts::Multiplies),
                Some(_) => return Err(Fault::Argument),
            },
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Items(Vec<Entry>),
    Properties(Vec<PropertyInfo>),
    /// What goes with what: a round, a sight or a camouflage with a weapon.
    Compatible(Vec<(DictId, DictId)>),
    /// The categories each kit slot takes.
    Slots(Vec<(Slot, Category)>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "_itemDescriptor.setItemsDictionary" => rows(one(args)?, Entry::read).map(Self::Items),
            "set_props_data" => rows(one(args)?, PropertyInfo::read).map(Self::Properties),
            "set_items_compatibility" => rows(one(args)?, |row| {
                Ok((
                    row.read("first_item_dict_id", DictId::read)?,
                    row.read("second_item_dict_id", DictId::read)?,
                ))
            })
            .map(Self::Compatible),
            "set_profile_slots_restrictions" => rows(one(args)?, |row| {
                Ok((
                    row.read("slot_id", slot)?,
                    Category(row.uint("category_id")?),
                ))
            })
            .map(Self::Slots),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::dict;
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    fn property() -> Value {
        object([("prop_id", 3u32.into()), ("prop_value", "42".into())])
    }

    /// Medicine: none of the members only some kinds have.
    fn entry() -> Value {
        object([
            ("dictId", 255.into()),
            ("name", "Bandage".into()),
            ("descr", "".into()),
            ("icon_row", 1u32.into()),
            ("icon_column", 4u32.into()),
            ("category", 10u32.into()),
            ("level", 1u32.into()),
            ("match_making_level", 1u32.into()),
            ("cost", 50u32.into()),
            ("weight", 0.1.into()),
            ("is_stack", true.into()),
            ("rarity_level", 0u32.into()),
            ("item_properties", Value::List(vec![property()])),
            (
                "modifiers",
                Value::List(vec![object([
                    ("icon", 2u32.into()),
                    ("name", "Clean".into()),
                    ("props", Value::List(vec![property()])),
                ])]),
            ),
            ("camo_available", false.into()),
            ("decal_available", 0.into()),
            ("additional_slots", Value::List(vec![])),
        ])
    }

    fn read(row: &Value) -> Reply<Entry> {
        let list = Value::List(vec![row.clone()]);
        match Message::parse("_itemDescriptor.setItemsDictionary", &[list])? {
            Message::Items(items) => Ok(items.into_iter().next().unwrap()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_entry_is_read_whole() {
        needs_every_member(&entry(), read);
        let bandage = read(&entry()).unwrap();
        assert_eq!((bandage.dict, bandage.description), (dict(255), None));
        assert_eq!((bandage.sort, bandage.fills_pocket), (Sort::Other, false));
        assert_eq!(bandage.innate[0].properties[0].value, "42");
    }

    #[test]
    fn a_weapon_a_round_and_a_voucher_have_members_of_their_own() {
        let more = |members: &[(&str, Value)]| {
            let row = members.iter().fold(entry(), |row, (name, value)| {
                with(&row, name, Some(value.clone()))
            });
            read(&row).map(|entry| entry.sort)
        };
        assert_eq!(
            more(&[("double_handed", true.into())]),
            Ok(Sort::Weapon { two_handed: true })
        );
        let (clip, bags) = (("clip_size", 30u32.into()), ("required_bags", 2u32.into()));
        assert_eq!(
            more(&[clip.clone(), bags]),
            Ok(Sort::Round {
                clip: 30,
                clips_per_bag: 2
            })
        );
        assert_eq!(more(&[("voucher_type", 1u32.into())]), Ok(Sort::Voucher(1)));
        assert_eq!(more(std::slice::from_ref(&clip)), Err(Fault::Argument));
        assert_eq!(
            more(&[clip, ("double_handed", true.into())]),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn a_property_has_what_its_description_has() {
        let least = object([
            ("prop_id", 3u32.into()),
            ("min_value", "0".into()),
            ("max_value", "100".into()),
        ]);
        let read = |row: &Value| {
            let list = Value::List(vec![row.clone()]);
            match Message::parse("set_props_data", &[list])? {
                Message::Properties(mut infos) => Ok(infos.remove(0)),
                other => panic!("{other:?}"),
            }
        };
        needs_every_member(&least, read);
        let bare = read(&least).unwrap();
        assert_eq!((bare.name, bare.better, bare.acts), (None, None, None));
        let whole = with(&least, "direction", Some(0u32.into()));
        let whole = with(&whole, "modifier_type", Some(1u32.into()));
        let info = read(&whole).unwrap();
        assert_eq!(
            (info.better, info.acts),
            (Some(Better::Lower), Some(Acts::Multiplies))
        );
        assert!(read(&with(&least, "direction", Some(2u32.into()))).is_err());
    }

    /// The pair and the slots of `shooting_range`.
    #[test]
    fn a_rifle_takes_its_round_and_a_slot_its_category() {
        let pair = object([
            ("first_item_dict_id", 363u32.into()),
            ("second_item_dict_id", 369u32.into()),
        ]);
        assert_eq!(
            Message::parse("set_items_compatibility", &[Value::List(vec![pair])]),
            Ok(Message::Compatible(vec![(dict(363), dict(369))]))
        );
        let slot = |id: u32| object([("slot_id", id.into()), ("category_id", 8u32.into())]);
        let parse = |id| {
            Message::parse(
                "set_profile_slots_restrictions",
                &[Value::List(vec![slot(id)])],
            )
        };
        assert_eq!(
            parse(7),
            Ok(Message::Slots(vec![(Slot::Weapon1, Category(8))]))
        );
        assert_eq!(parse(23), Err(Fault::Argument));
    }
}
