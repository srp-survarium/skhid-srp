//! The kit shown: which thing is in which slot.
use super::super::action::Few;
use super::super::ids::{KitId, ThingId};
use super::super::inventory::Inventory;
use super::super::kits::action::Action;
use super::super::kits::message::{Counts, Kit as Told};
use std::collections::BTreeMap;
use ui_model::slots::Slot;

/// Where a thing of the account is put.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Spot {
    Slot(Slot),
    Inventory,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Worn {
    pub thing: ThingId,
    /// Units of a stack, and one of anything else.
    pub amount: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Kit {
    pub id: KitId,
    pub name: String,
    pub counts: Counts,
    worn: BTreeMap<Slot, Worn>,
}

impl Kit {
    pub fn told(kit: Told, before: Option<&Self>) -> Self {
        let none = Counts {
            pockets: 0,
            containers: 0,
        };
        let worn = kit.items.into_iter().map(|worn| {
            let thing = worn.item.into();
            let amount = worn.amount;
            (worn.slot, Worn { thing, amount })
        });
        Self {
            id: kit.id,
            name: kit.name,
            // Left out, they come alone right after.
            counts: kit.counts.or(before.map(|kit| kit.counts)).unwrap_or(none),
            worn: worn.collect(),
        }
    }

    pub fn worn(&self) -> impl Iterator<Item = (Slot, Worn)> {
        self.worn.iter().map(|(&slot, &worn)| (slot, worn))
    }

    pub fn wears(&self, thing: ThingId) -> bool {
        self.slot_of(thing).is_some()
    }

    /// The first, for a stack may be in several.
    pub fn slot_of(&self, thing: ThingId) -> Option<Slot> {
        let mut worn = self.worn();
        worn.find_map(|(slot, worn)| (worn.thing == thing).then_some(slot))
    }

    /// Puts a thing that is no stack somewhere, as the server does
    /// (`rules::relocate`): it leaves the slots it was in, and the slot it
    /// goes to is emptied. The slots a suit covers are left to the server's
    /// answer.
    pub fn place(&mut self, thing: ThingId, to: Spot) {
        self.worn.retain(|_, worn| worn.thing != thing);
        if let Spot::Slot(slot) = to {
            self.worn.insert(slot, Worn { thing, amount: 1 });
        }
    }

    /// Without what the account does not have, and with no amount of a thing
    /// that is no stack: the game tells its condition there.
    pub fn of(&self, inventory: &Inventory) -> Self {
        let worn = self.worn().filter_map(|(slot, worn)| {
            let stack = inventory.item(worn.thing)?.units().is_some();
            let amount = if stack { worn.amount } else { 1 };
            Some((slot, Worn { amount, ..worn }))
        });
        Self {
            worn: worn.collect(),
            ..self.clone()
        }
    }

    /// The kit as the lobby's character wears it. A thing without the
    /// server's id leaves its slot bare until it has one.
    pub fn told_character(&self) -> Action {
        let worn = self.worn().map(|(slot, worn)| (slot, worn.thing.known()));
        Action::Shown {
            kit: self.id,
            worn: Few::new(worn.collect()).expect("a kit has no more slots than there are"),
        }
    }

    /// Whether both have the same things in the same slots.
    pub fn as_worn(&self, other: &Self) -> bool {
        let things = |kit: &Self| -> Vec<_> {
            let worn = kit.worn();
            worn.map(|(slot, worn)| (slot, worn.thing)).collect()
        };
        things(self) == things(other)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::tests::item;
    use super::*;

    /// The harness's `pure`: a rifle and a helmet worn, a pistol and another
    /// helmet not.
    #[test]
    fn a_thing_is_in_one_slot_and_a_slot_has_one_thing() {
        let thing = |id| ThingId::Known(item(id));
        let [rifle, pistol, helmet, other] = [1, 2, 3, 4].map(thing);
        let kit = |worn: &[(Slot, ThingId)]| Kit {
            id: KitId(1),
            name: String::new(),
            counts: Counts {
                pockets: 4,
                containers: 0,
            },
            worn: worn
                .iter()
                .map(|&(slot, thing)| (slot, Worn { thing, amount: 1 }))
                .collect(),
        };
        let (first, second, head) = (Slot::Weapon1, Slot::Weapon2, Slot::Head);
        let base = kit(&[(first, rifle), (head, helmet)]);
        let after = |moves: &[(ThingId, Spot)]| {
            let mut kit = base.clone();
            moves.iter().for_each(|&(thing, to)| kit.place(thing, to));
            kit
        };
        let on = [(pistol, Spot::Slot(second))];
        let armed = kit(&[(first, rifle), (second, pistol), (head, helmet)]);
        assert_eq!(after(&on), armed);
        // Asked twice, it is as asked once.
        assert_eq!(after(&[on[0], on[0]]), armed);
        assert_eq!(after(&[(helmet, Spot::Inventory)]), kit(&[(first, rifle)]));
        let changed = kit(&[(first, rifle), (head, other)]);
        assert_eq!(after(&[(other, Spot::Slot(head))]), changed);
        // The weapons change places.
        let swap = [
            on[0],
            (rifle, Spot::Slot(second)),
            (pistol, Spot::Slot(first)),
        ];
        let swapped = kit(&[(first, pistol), (second, rifle), (head, helmet)]);
        assert_eq!(after(&swap), swapped);
    }
}
