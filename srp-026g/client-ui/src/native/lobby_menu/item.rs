//! What the game says of one item, the same in the inventory, in another
//! player's kit, among the results and in the workshop's windows.
use super::ids::{DictId, ModifierId, PropertyId, Rarity};
use super::wire::{self, Fields};
use crate::Value;
use ui_model::Reply;

/// A property's value, or its change by a bonus. What it is called and its
/// unit are the catalogue's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Property {
    pub id: PropertyId,
    pub value: f64,
}

impl Property {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: PropertyId(row.uint("prop_id")?),
            value: row.read("prop_value", wire::decimal)?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ModifierKind {
    /// A rolled bonus, or a weapon's fitted part.
    Modification,
    /// Wear. The costs of its repair come with it, and nothing is repaired.
    Defect,
}

/// `build_modifier_object`, 0x229A40. Its `id` is our patch's.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Modifier {
    pub id: ModifierId,
    pub kind: ModifierKind,
    pub name: String,
    pub icon: u32,
    pub properties: Vec<Property>,
}

impl Modifier {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            id: ModifierId(row.uint("id")?),
            kind: if row.flag("state")? {
                ModifierKind::Defect
            } else {
                ModifierKind::Modification
            },
            name: row.text("name")?,
            icon: row.uint("icon")?,
            properties: row.rows("props", Property::read)?,
        })
    }

    pub fn list(value: &Value) -> Reply<Vec<Self>> {
        wire::rows(value, Self::read)
    }
}

pub(crate) fn rarity(row: &Fields<'_>) -> Reply<Rarity> {
    row.read("rarity_level", wire::narrow).map(Rarity)
}

/// An item the results give: dropped after the match, or behind a card.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Prize {
    pub dict: DictId,
    /// Units of a stack, or the condition out of a hundred.
    pub amount: u32,
    pub rarity: Rarity,
    pub modifiers: Vec<Modifier>,
}

impl Prize {
    pub fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            dict: row.read("dict_id", DictId::read)?,
            amount: row.uint("condition_or_stack")?,
            rarity: rarity(row)?,
            modifiers: row.read("modifiers", Modifier::list)?,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::ids::tests::dict;
    use super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    /// A modification as 0x229A40 and patch `item_roll.describe` build it.
    pub(crate) fn modifier_row(id: u32) -> Value {
        object([
            ("id", id.into()),
            ("state", false.into()),
            ("icon", 7u32.into()),
            ("name", "Light bolt".into()),
            (
                "props",
                Value::List(vec![object([
                    ("prop_id", 12u32.into()),
                    ("prop_value", "0.05".into()),
                ])]),
            ),
        ])
    }

    pub(crate) fn modifier(id: u32) -> Modifier {
        Modifier {
            id: ModifierId(id),
            kind: ModifierKind::Modification,
            name: "Light bolt".into(),
            icon: 7,
            properties: vec![Property {
                id: PropertyId(12),
                value: 0.05,
            }],
        }
    }

    #[test]
    fn a_modifier_is_a_modification_unless_its_state_is_set() {
        let read = |row: &Value| Modifier::read(&Fields::of(row)?);
        assert_eq!(read(&modifier_row(4070)), Ok(modifier(4070)));
        needs_every_member(&modifier_row(4070), read);
        let mut defect = with(&modifier_row(9), "state", Some(true.into()));
        for cost in ["fix_cost_gold", "fix_cost_general", "fix_time_general"] {
            defect = with(&defect, cost, Some(0u32.into()));
        }
        assert_eq!(read(&defect).unwrap().kind, ModifierKind::Defect);
        assert!(read(&with(&defect, "state", Some(1u32.into()))).is_err());
    }

    #[test]
    fn a_prize_is_an_item_of_a_kind() {
        let row = object([
            ("dict_id", 363u32.into()),
            ("condition_or_stack", 100u32.into()),
            ("rarity_level", 2u32.into()),
            ("modifiers", Value::List(vec![modifier_row(5)])),
        ]);
        let read = |row: &Value| Prize::read(&Fields::of(row)?);
        assert_eq!(
            read(&row),
            Ok(Prize {
                dict: dict(363),
                amount: 100,
                rarity: Rarity(2),
                modifiers: vec![modifier(5)],
            })
        );
        needs_every_member(&row, read);
        assert!(read(&with(&row, "dict_id", Some(0u32.into()))).is_err());
    }
}
