//! What every item, bonus and slot is: sent while the lobby loads, and
//! read by every part that names an item or draws one.

pub(crate) mod attachment;
pub(crate) mod category;
pub(crate) mod entry;
pub(crate) mod filter;
pub(crate) mod fit;
pub(crate) mod icons;
pub(crate) mod message;
pub(crate) mod tables;

use super::ids::{DictId, PropertyId};
use category::Category;
use entry::{Entry, Kind};
use icons::Icon;
use message::{Message, PropertyInfo};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use ui_model::slots::Slot;

/// The one dictionary. Each list comes whole and replaces the one before.
#[derive(Default)]
pub(crate) struct Catalogue {
    /// The account's items share them.
    entries: BTreeMap<DictId, Rc<Entry>>,
    properties: BTreeMap<PropertyId, PropertyInfo>,
    /// Both ways.
    pairs: BTreeMap<DictId, BTreeSet<DictId>>,
    slots: Vec<(Slot, Category)>,
}

/// Which list is new.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    Items,
    Properties,
    Pairs,
    Slots,
}

impl Catalogue {
    pub fn told(&mut self, message: Message) -> Change {
        match message {
            Message::Items(entries) => {
                let entries = entries.into_iter().map(Rc::new);
                self.entries = entries.map(|entry| (entry.dict, entry)).collect();
                Change::Items
            }
            Message::Properties(infos) => {
                self.properties = infos.into_iter().map(|info| (info.id, info)).collect();
                Change::Properties
            }
            Message::Compatible(pairs) => {
                self.pairs.clear();
                for (one, other) in pairs {
                    self.pairs.entry(one).or_default().insert(other);
                    self.pairs.entry(other).or_default().insert(one);
                }
                Change::Pairs
            }
            Message::Slots(slots) => {
                self.slots = slots;
                Change::Slots
            }
        }
    }

    pub fn entry(&self, dict: DictId) -> Option<&Rc<Entry>> {
        self.entries.get(&dict)
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values().map(Rc::as_ref)
    }

    pub fn property(&self, id: PropertyId) -> Option<&PropertyInfo> {
        self.properties.get(&id)
    }

    pub fn properties(&self) -> impl Iterator<Item = &PropertyInfo> {
        self.properties.values()
    }

    /// What goes with an item, by its id: a weapon's rounds, attachments and
    /// own camouflages, or a round's weapons.
    pub fn partners(&self, dict: DictId) -> impl Iterator<Item = &Entry> {
        let partners = self.pairs.get(&dict).into_iter().flatten();
        partners.filter_map(move |&dict| self.entry(dict).map(Rc::as_ref))
    }

    pub fn goes_with(&self, one: DictId, other: DictId) -> bool {
        self.pairs.get(&one).is_some_and(|of| of.contains(&other))
    }

    pub fn takes(&self, slot: Slot, category: Category) -> bool {
        self.slots.contains(&(slot, category))
    }

    /// Whether a camouflage was made for some items.
    fn is_own_look(&self, camouflage: &Entry) -> bool {
        self.pairs.contains_key(&camouflage.dict)
    }

    /// The item's picture in the lists. The built-in sights have none.
    pub fn icon(&self, entry: &Entry) -> Option<Icon> {
        let cell = entry.icon?;
        Some(match entry.kind {
            Kind::Weapon { .. } => Icon::Weapon(cell),
            Kind::Outfit { .. } => Icon::Outfit(cell),
            Kind::Round { .. } | Kind::Supply { .. } | Kind::Artefact | Kind::Attachment(_) => {
                Icon::Item(cell)
            }
            Kind::Decal => Icon::Decal(cell),
            Kind::Camouflage if self.is_own_look(entry) => Icon::Paint(cell),
            Kind::Camouflage => Icon::Disc(cell),
            Kind::Voucher(_) | Kind::Silver | Kind::Gold => Icon::Voucher(cell),
        })
    }

    /// Its picture in a slot of the workshop.
    pub fn slot_icon(&self, entry: &Entry) -> Option<Icon> {
        match entry.kind {
            Kind::Camouflage => entry.icon.map(Icon::Square),
            _ => self.icon(entry),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ids::tests::dict;
    use super::super::wire::tests::object;
    use super::entry::tests::{more, rifle, row};
    use super::*;
    use crate::Value;
    use category::Gun;

    fn told(catalogue: &mut Catalogue, name: &str, rows: Vec<Value>) -> Change {
        catalogue.told(Message::parse(name, &[Value::List(rows)]).unwrap())
    }

    /// The calls in the order a loading lobby gets them: 0x221784, 0x221A22,
    /// then the two of 0x288730.
    #[test]
    fn the_lists_of_a_loading_lobby_answer_the_parts() {
        let mut catalogue = Catalogue::default();
        assert!(catalogue.entry(dict(3)).is_none());
        let weight = object([
            ("prop_id", 15u32.into()),
            ("prop_name", "Weight".into()),
            ("min_value", "0".into()),
            ("max_value", "25".into()),
        ]);
        let change = told(&mut catalogue, "set_props_data", vec![weight]);
        assert_eq!(change, Change::Properties);
        let name = |id| catalogue.property(PropertyId(id))?.name.as_deref();
        assert_eq!((name(15), name(16)), (Some("Weight"), None));

        let round = more(
            row(7, 9, [6, 2]),
            [
                ("is_stack", true.into()),
                ("clip_size", 30u32.into()),
                ("required_bags", 1u32.into()),
            ],
        );
        let items = vec![
            rifle(),
            round,
            row(154, 25, [1, 1]),
            row(155, 25, [2, 1]),
            row(69, 22, [0, 0]),
        ];
        let change = told(&mut catalogue, "_itemDescriptor.setItemsDictionary", items);
        assert_eq!(change, Change::Items);
        let pair = |one: u32, other: u32| {
            object([
                ("first_item_dict_id", one.into()),
                ("second_item_dict_id", other.into()),
            ])
        };
        // The live table names some items the dictionary does not have.
        let pairs = vec![pair(3, 7), pair(3, 155), pair(3, 6001)];
        let change = told(&mut catalogue, "set_items_compatibility", pairs);
        assert_eq!(change, Change::Pairs);
        let partners = |id| -> Vec<_> { catalogue.partners(dict(id)).map(|e| e.dict).collect() };
        assert_eq!(partners(3), [dict(7), dict(155)]);
        assert_eq!(partners(7), [dict(3)]);
        assert!(catalogue.goes_with(dict(7), dict(3)));
        assert!(!catalogue.goes_with(dict(3), dict(154)));

        // A camouflage of an item's own is a paint, any other a disc.
        let icons = |id| {
            let entry = catalogue.entry(dict(id)).unwrap();
            (catalogue.icon(entry), catalogue.slot_icon(entry))
        };
        let cell = |id| catalogue.entry(dict(id)).unwrap().icon.unwrap();
        let (disc, paint) = (cell(154), cell(155));
        assert_eq!(
            icons(154),
            (Some(Icon::Disc(disc)), Some(Icon::Square(disc)))
        );
        assert_eq!(
            icons(155),
            (Some(Icon::Paint(paint)), Some(Icon::Square(paint)))
        );
        let weapon = Some(Icon::Weapon(cell(3)));
        assert_eq!(icons(3), (weapon, weapon));
        assert_eq!(icons(69), (None, None));

        let slot = object([("slot_id", 7u32.into()), ("category_id", 8u32.into())]);
        let change = told(&mut catalogue, "set_profile_slots_restrictions", vec![slot]);
        assert_eq!(change, Change::Slots);
        let rifles = Category::Weapon(Gun::AssaultRifle);
        assert!(catalogue.takes(Slot::Weapon1, rifles));
        assert!(!catalogue.takes(Slot::Weapon2, rifles));

        // A list sent again replaces the one before.
        told(&mut catalogue, "set_items_compatibility", vec![]);
        assert_eq!(catalogue.partners(dict(3)).count(), 0);
    }
}
