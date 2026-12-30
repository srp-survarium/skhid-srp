//! One state of the account: the server's, or that with guesses made on it.
use super::super::ids::{DictId, ItemId, NewId, Silver, ThingId};
use super::super::inventory::Inventory;
use super::super::inventory::owned::{Own, Owned};
use super::ask::{Destination, Guess, Moves, Purchase, Sale};
use super::kit::{Kit, Spot};
use super::register::Register;
use super::rolls::{Roll, Stage};
use std::collections::BTreeMap;

/// `None` of what the game has not told yet.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Known {
    pub kit: Option<Kit>,
    pub inventory: Inventory,
    pub silver: Option<Silver>,
    /// Of what can have modifications.
    pub rolls: BTreeMap<ItemId, Roll>,
}

impl Known {
    fn pay(&mut self, cost: Silver) -> bool {
        let left = self.silver.and_then(|own| own.0.checked_sub(cost.0));
        if let Some(left) = left {
            self.silver = Some(Silver(left));
        }
        left.is_some()
    }

    fn place(&mut self, thing: ThingId, to: Spot) {
        if let Some(kit) = &mut self.kit {
            kit.place(thing, to);
        }
    }

    /// The thing is no longer the account's.
    fn lose(&mut self, thing: ThingId) {
        self.inventory.remove(thing);
        self.place(thing, Spot::Inventory);
    }

    /// Makes a guess as the server does what is asked: all of it, or nothing
    /// where this state does not allow it.
    pub fn guess(&mut self, guess: &Guess, register: &Register) {
        match guess {
            Guess::Move(moves) => self.moved(moves, register),
            Guess::Buy { purchase, bought } => {
                if self.pay(purchase.cost()) {
                    self.bought(purchase, bought);
                }
            }
            Guess::Sell(sale) => self.sold(sale, register),
            Guess::Change { item, old } => {
                let Ok(item) = register.find(*item) else {
                    return;
                };
                let (Some(roll), Some(owned)) = (self.rolls.get(&item), self.inventory.item(item))
                else {
                    return;
                };
                let mut roll = roll.clone();
                if roll.change(owned, *old) && self.pay(roll.cost) {
                    self.rolls.insert(item, roll);
                }
            }
            Guess::Choose { item, choice, .. } => {
                if let Ok(item) = register.find(*item)
                    && let Some(roll) = self.rolls.get_mut(&item)
                {
                    self.inventory
                        .amend(item.into(), |owned| roll.choose(owned, *choice));
                }
            }
            Guess::Upgrade { item, donor, cost } => {
                self.upgraded(register.now(*item), register.now(*donor), *cost);
            }
        }
    }

    fn moved(&mut self, moves: &Moves, register: &Register) {
        if let Some(kit) = &mut self.kit
            && kit.id == moves.kit
        {
            for step in moves.steps.as_slice() {
                kit.place(register.now(step.thing), step.to);
            }
        }
    }

    fn bought(&mut self, purchase: &Purchase, ids: &[NewId]) {
        let entry = &purchase.entry;
        let units = purchase.units();
        let stack = self.stack(entry.dict).map(|stack| stack.id);
        if let Some(stack) = stack {
            self.inventory.amend(stack, |stack| {
                if let Own::Stack { units: own } = &mut stack.own {
                    *own = own.saturating_add(units);
                }
            });
            return;
        }
        for &id in ids {
            let item = Owned::bought(id, entry, purchase.seller, units);
            self.inventory.put(item);
        }
        if let Destination::Slot(id, slot) = purchase.to
            && let Some(kit) = self.kit.as_mut().filter(|kit| kit.id == id)
            && let Some(&first) = ids.first()
        {
            kit.place(ThingId::New(first), Spot::Slot(slot));
        }
    }

    /// The account has one stack of a kind.
    fn stack(&self, dict: DictId) -> Option<&Owned> {
        let mut stacks = self.inventory.of_kind(dict);
        stacks.find(|item| item.units().is_some())
    }

    fn sold(&mut self, sale: &Sale, register: &Register) {
        let thing = register.now(sale.thing);
        let Some(item) = self.inventory.item(thing) else {
            return;
        };
        let sold = sale.count.saturating_mul(item.entry.step().get());
        if item.units().is_some_and(|units| units > sold) {
            self.inventory.amend(thing, |item| {
                if let Own::Stack { units } = &mut item.own {
                    *units -= sold;
                }
            });
        } else {
            self.lose(thing);
        }
        if let Some(Silver(silver)) = &mut self.silver {
            *silver = silver.saturating_add(sale.pay().0);
        }
    }

    /// Nothing happens where the lobby cannot say what the item gains.
    fn upgraded(&mut self, item: ThingId, donor: ThingId, cost: Silver) {
        let mut after = self.clone();
        let Some(roll) = item.known().and_then(|item| after.rolls.get_mut(&item)) else {
            return;
        };
        let mut gained = None;
        after
            .inventory
            .amend(item, |item| gained = roll.upgrade(item));
        if gained.is_some() && self.inventory.item(donor).is_some() && after.pay(cost) {
            after.lose(donor);
            *self = after;
        }
    }

    /// The things of a purchase that the server has made since `before`.
    pub fn came(&self, purchase: &Purchase, before: &Self) -> Vec<ItemId> {
        let dict = purchase.entry.dict;
        let known = |item: &Owned| item.id.known();
        if purchase.entry.stacks() {
            return self.stack(dict).and_then(known).into_iter().collect();
        }
        let new = |item: &&Owned| before.inventory.item(item.id).is_none();
        let new = self.inventory.of_kind(dict).filter(new);
        new.filter_map(known).collect()
    }

    /// Whether the server did what was asked, by its state `before` and now.
    pub fn did(&self, guess: &Guess, before: &Self, register: &Register) -> bool {
        let units = |known: &Self, dict| known.stack(dict).and_then(Owned::units).unwrap_or(0);
        let stage = |item: ThingId| {
            let item = register.find(item).ok()?;
            self.rolls.get(&item).map(|roll| &roll.stage)
        };
        match guess {
            Guess::Move(moves) => {
                let mut again = self.clone();
                again.moved(moves, register);
                match (&self.kit, &again.kit) {
                    (Some(now), Some(again)) => now.as_worn(again),
                    _ => true,
                }
            }
            Guess::Buy { purchase, .. } => {
                let dict = purchase.entry.dict;
                if purchase.entry.stacks() {
                    units(self, dict) > units(before, dict)
                } else {
                    self.came(purchase, before).len() >= purchase.count as usize
                }
            }
            Guess::Sell(sale) => {
                let thing = register.now(sale.thing);
                match (self.inventory.item(thing), before.inventory.item(thing)) {
                    (None, _) => true,
                    (Some(now), Some(was)) => now.units() < was.units(),
                    (Some(_), None) => false,
                }
            }
            Guess::Change { item, .. } => stage(*item) != Some(&Stage::Ready),
            Guess::Choose { item, .. } => stage(*item) == Some(&Stage::Ready),
            Guess::Upgrade { donor, .. } => self.inventory.item(register.now(*donor)).is_none(),
        }
    }
}
