//! The catalogue's lists, each sent whole.
use super::super::ids::{DictId, PropertyId, slot};
use super::super::wire::{Fields, decimal, flag, one, rows, text, uint};
use super::category::Category;
use super::entry::Entry;
use crate::Value;
use ui_model::{Fault, Reply, slots::Slot};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Better {
    Lower,
    Higher,
}

/// How a bonus acts on the property.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Acts {
    Adds,
    Multiplies,
}

/// What a property is called and how it is shown. The game writes of it
/// what its description has.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PropertyInfo {
    pub id: PropertyId,
    pub name: Option<String>,
    pub description: Option<String>,
    pub postfix: Option<String>,
    pub icon: Option<u32>,
    /// The bar's ends.
    pub least: f64,
    pub most: f64,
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
            least: row.read("min_value", decimal)?,
            most: row.read("max_value", decimal)?,
            comparable: row.optional("comparable", flag)?.unwrap_or(false),
            better: match row.optional("direction", uint)? {
                None => None,
                Some(0) => Some(Better::Lower),
                Some(1) => Some(Better::Higher),
                Some(_) => return Err(Fault::Argument),
            },
            acts: match row.optional("modifier_type", uint)? {
                None => None,
                Some(0) => Some(Acts::Adds),
                Some(1) => Some(Acts::Multiplies),
                Some(_) => return Err(Fault::Argument),
            },
        })
    }

    /// What stands behind an item's own value of it.
    pub fn unit(&self) -> &str {
        self.postfix.as_deref().unwrap_or_default()
    }

    /// A bonus's value with its unit: `+5%`, `-0.25 s`. One that does not add
    /// is a share of what the item has (`ModificationRolls.format`).
    pub fn bonus(&self, value: f64) -> String {
        let (value, unit) = match self.acts {
            Some(Acts::Adds) => (value, self.unit()),
            Some(Acts::Multiplies) | None => (value * 100., "%"),
        };
        let sign = if value >= 0. { "+" } else { "" };
        format!("{sign}{}{unit}", hundredths(value))
    }
}

/// At most two decimals, none of them a last zero, and no `-0` (`Util.fixed`).
fn hundredths(value: f64) -> String {
    let rounded = (value.abs() * 100.).round() / 100.;
    let sign = if value < 0. && rounded != 0. { "-" } else { "" };
    format!("{sign}{rounded}")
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
                    row.read("category_id", Category::read)?,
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
    use super::super::category::Gun;
    use super::*;

    fn info(row: &Value) -> Reply<PropertyInfo> {
        PropertyInfo::read(&Fields::of(row)?)
    }

    #[test]
    fn a_property_has_what_its_description_has() {
        let least = object([
            ("prop_id", 3u32.into()),
            ("min_value", "0".into()),
            ("max_value", "100".into()),
        ]);
        needs_every_member(&least, info);
        let bare = info(&least).unwrap();
        assert_eq!((&bare.name, bare.better, bare.acts), (&None, None, None));
        assert_eq!((bare.least, bare.most, bare.unit()), (0., 100., ""));
        let whole = with(&least, "direction", Some(0u32.into()));
        let whole = info(&with(&whole, "modifier_type", Some(1u32.into()))).unwrap();
        assert_eq!(
            (whole.better, whole.acts),
            (Some(Better::Lower), Some(Acts::Multiplies))
        );
        for name in ["direction", "modifier_type"] {
            let bad = with(&least, name, Some(2u32.into()));
            assert_eq!(info(&bad), Err(Fault::Argument), "{name}");
        }
        assert!(info(&with(&least, "max_value", Some("much".into()))).is_err());
    }

    #[test]
    fn a_bonus_is_a_share_or_in_the_propertys_unit() {
        let row = object([
            ("prop_id", 18u32.into()),
            ("min_value", "0".into()),
            ("max_value", "60".into()),
            ("postfix", " s".into()),
        ]);
        let bonus = |acts: Option<u32>, value| {
            let row = with(&row, "modifier_type", acts.map(Value::from));
            info(&row).unwrap().bonus(value)
        };
        assert_eq!(bonus(Some(0), -0.254), "-0.25 s");
        assert_eq!(bonus(Some(0), 8.), "+8 s");
        assert_eq!(bonus(Some(1), 0.018), "+1.8%");
        assert_eq!(bonus(None, -0.05), "-5%");
        assert_eq!(bonus(Some(0), -0.001), "0 s");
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
        let rifles = Category::Weapon(Gun::AssaultRifle);
        assert_eq!(parse(7), Ok(Message::Slots(vec![(Slot::Weapon1, rifles)])));
        assert_eq!(parse(23), Err(Fault::Argument));
    }
}
