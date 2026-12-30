//! What the account owns, and the list that shows it.

pub(crate) mod action;
pub(crate) mod message;
pub(crate) mod owned;

use super::catalogue::Catalogue;
use super::catalogue::fit::Place;
use super::ids::{DictId, ThingId};
use message::Reticle;
use owned::{Held, Own, Owned};
use std::collections::BTreeMap;
use std::rc::Rc;
use ui_model::Reply;

/// The account's things, as the game told them last or as the lobby shows
/// them (`holdings`). A copy shares them with what it is a copy of.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Inventory {
    items: BTreeMap<ThingId, Rc<Owned>>,
    /// The marks of the sights it does not own.
    pub reticle_offers: Rc<[(DictId, Reticle)]>,
}

impl Inventory {
    /// A row the dictionary does not have refuses them all.
    pub fn new(rows: Vec<message::Item>, catalogue: &Catalogue) -> Reply<Self> {
        let mut items = BTreeMap::new();
        let mut reticle_offers = Vec::new();
        for mut row in rows {
            reticle_offers.append(&mut row.reticle_offers);
            let item = Owned::new(row, catalogue)?;
            items.insert(item.id, Rc::new(item));
        }
        Ok(Self {
            items,
            reticle_offers: reticle_offers.into(),
        })
    }

    /// One thing as the game tells it alone. It leaves out a sight's mark and
    /// which second sight a weapon has, so they stay.
    pub fn update(&mut self, mut item: Owned) {
        if let Some(before) = self.items.get(&item.id) {
            match (&mut item.own, &before.own) {
                (Own::Attachment { reticle, .. }, Own::Attachment { reticle: mark, .. }) => {
                    reticle.clone_from(mark);
                }
                (Own::Weapon(weapon), Own::Weapon(before)) => {
                    if let Some((sight @ Held::Kind(_), _)) = &mut weapon.second_sight
                        && let Some((before, _)) = before.second_sight
                        && self.kind(before) == self.kind(*sight)
                    {
                        *sight = before;
                    }
                }
                _ => {}
            }
        }
        self.put(item);
    }

    pub fn put(&mut self, item: Owned) {
        self.items.insert(item.id, Rc::new(item));
    }

    pub fn remove(&mut self, id: ThingId) {
        self.items.remove(&id);
    }

    /// Changes a thing the account has.
    pub fn amend(&mut self, id: ThingId, change: impl FnOnce(&mut Owned)) {
        if let Some(item) = self.items.get_mut(&id) {
            change(Rc::make_mut(item));
        }
    }

    fn kind(&self, held: Held) -> Option<DictId> {
        match held {
            Held::Item(item) => self.item(item).map(|item| item.entry.dict),
            Held::Kind(kind) => Some(kind),
        }
    }

    pub fn item(&self, id: impl Into<ThingId>) -> Option<&Owned> {
        self.items.get(&id.into()).map(Rc::as_ref)
    }

    /// By their ids, what was bought a moment ago last.
    pub fn items(&self) -> impl Iterator<Item = &Owned> {
        self.items.values().map(Rc::as_ref)
    }

    pub fn of_kind(&self, dict: DictId) -> impl Iterator<Item = &Owned> {
        self.items().filter(move |item| item.entry.dict == dict)
    }

    /// What is on an item, in the order of the workshop's places. Where only
    /// the kind is known it is the account's first of it that the item does
    /// not have already, as the game takes it.
    pub fn fitted(&self, host: &Owned) -> Vec<(Place, &Owned)> {
        let mut fitted: Vec<(Place, &Owned)> = Vec::new();
        for (place, held) in host.fitted() {
            let item = match held {
                Held::Item(item) => self.item(item),
                Held::Kind(kind) => self.of_kind(kind).find(|item| {
                    let used = fitted.iter().any(|(_, used)| used.id == item.id);
                    !used
                }),
            };
            fitted.extend(item.map(|item| (place, item)));
        }
        fitted
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalogue::entry::tests::{kinds, row as entry_row};
    use super::super::ids::tests::item;
    use super::super::wire::tests::{object, with};
    use super::message::Side;
    use super::message::tests::{kit, read, row};
    use super::owned::tests::catalogue;
    use super::*;
    use crate::Value;
    use ui_model::Fault;

    fn list(row: &Value, name: &str, rows: Vec<Value>) -> Value {
        with(row, name, Some(Value::List(rows)))
    }

    fn told(rows: &[Value], catalogue: &Catalogue) -> Reply<Inventory> {
        let rows = rows.iter().map(|row| read(row).unwrap());
        Inventory::new(rows.collect(), catalogue)
    }

    fn mark(pattern: u32) -> Value {
        let number = |name| (name, 1u32.into());
        object([
            ("pattern", pattern.into()),
            number("size"),
            number("colour"),
            number("brightness"),
            number("sizes"),
            ("patterns", Value::List(vec![])),
            ("colours", Value::List(vec![])),
        ])
    }

    /// One sight as the scope and another as the second one: the first the
    /// account owns that the weapon does not have yet.
    #[test]
    fn a_kind_on_a_weapon_is_the_first_the_account_has_left() {
        let scope = |id| row(id, 2101, 100);
        let muzzle = entry_row(2601, 22, [1, 1]);
        let items = catalogue(&[kinds::rifle(), kinds::scope(), muzzle]);
        let own = (30, Place::Scope);
        let named = [("kit_second", 2101), ("kit_muzzle", 2601)];
        let rifle = list(
            &row(13, 3, 100),
            "upgrades",
            vec![kit(own, &named, Side::Left)],
        );
        let on = |rows: &[Value]| -> Vec<_> {
            let inventory = told(rows, &items).unwrap();
            let rifle = inventory.item(item(13)).unwrap();
            let fitted = inventory.fitted(rifle).into_iter();
            fitted.map(|(place, item)| (place, item.id)).collect()
        };
        let main = (Place::Scope, item(30).into());
        let all = [
            rifle.clone(),
            scope(31),
            scope(30),
            scope(32),
            row(40, 2601, 100),
        ];
        let second = (Place::SecondSight, item(31).into());
        let muzzle = (Place::Muzzle, item(40).into());
        assert_eq!(on(&all), [main, second, muzzle]);
        // What the account does not own is not shown on the weapon.
        assert_eq!(on(&[rifle, scope(30)]), [main]);
    }

    #[test]
    fn an_item_told_again_keeps_what_only_the_whole_list_says() {
        let items = catalogue(&[kinds::rifle(), kinds::scope()]);
        let sight = row(30, 2101, 100);
        let named = [("kit_second", 2101)];
        let kit = kit((31, Place::Scope), &named, Side::Right);
        let rifle = list(&row(13, 3, 100), "upgrades", vec![kit]);
        let offer = with(&mark(4), "dictId", Some(2101u32.into()));
        let first = list(&sight, "srp_reticle_offers", vec![offer]);
        let mut inventory = told(
            &[
                with(&first, "srp_reticle", Some(mark(2))),
                row(31, 2101, 100),
                row(32, 2101, 100),
                with(&rifle, "srp_second_item", Some(32u32.into())),
            ],
            &items,
        )
        .unwrap();
        assert_eq!(inventory.reticle_offers[0].1.pattern, 4);
        let before = inventory.clone();
        for row in [&sight, &rifle] {
            inventory.update(Owned::new(read(row).unwrap(), &items).unwrap());
        }
        assert_eq!(inventory, before);
        let rifle = inventory.item(item(13)).unwrap();
        let second = inventory.fitted(rifle)[1];
        let expected = (Place::SecondSight, item(32).into());
        assert_eq!((second.0, second.1.id), expected);
    }

    #[test]
    fn a_row_of_no_kind_refuses_them_all() {
        let items = catalogue(&[kinds::rifle()]);
        let refused = told(&[row(13, 3, 100), row(14, 2101, 100)], &items);
        assert_eq!(refused, Err(Fault::Argument));
    }
}
