//! What the views show: the server's state with everything asked and not
//! answered done, and the marks on each thing.
use super::super::catalogue::fit::Place;
use super::super::ids::{DictId, ItemId, KitId, Silver, ThingId};
use super::super::inventory::Inventory;
use super::super::inventory::owned::{Held, Own, Owned};
use super::super::kits::loadouts::{Loadout, Loadouts, Use};
use super::event::Change;
use super::kit::Kit;
use super::known::Known;
use super::names::GivenName;
use super::rolls::Roll;
use std::collections::{BTreeMap, BTreeSet};
use ui_model::kit::Index;
use ui_model::slots::Slot;

/// What has a thing now. A stack is in no use: its tile has a count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InUse {
    No,
    /// The kit shown wears it.
    Worn(Slot),
    /// It is on this item.
    On(ItemId),
}

/// What is on a thing, as its tile's corner tells it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fittings {
    None,
    /// The brush.
    Some,
    /// The scope's picture in place of the brush.
    Scope(DictId),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Marks {
    pub in_use: InUse,
    pub fittings: Fittings,
    /// Those that use it, by the server's rule (`session`'s `presets::uses`).
    /// A sale of it asks first.
    pub loadouts: Vec<Loadout>,
    /// The player's own name of it.
    pub name: Option<GivenName>,
}

/// One of the account's things.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Thing<'a> {
    pub owned: &'a Owned,
    pub marks: &'a Marks,
}

impl<'a> Thing<'a> {
    pub fn name(self) -> &'a str {
        let own = self.marks.name.as_ref();
        own.map_or(&self.owned.entry.name, GivenName::as_str)
    }

    /// Whether it takes a name of the player's own (`item_names::Renamable`).
    pub fn may_be_named(self) -> bool {
        matches!(self.owned.own, Own::Outfit(_) | Own::Weapon(_))
    }
}

/// Which loadouts and kits use a thing, as the server's list has it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Uses {
    active: Loadout,
    /// The account's, in their order.
    kits: Vec<KitId>,
    of: BTreeMap<ItemId, Use>,
}

impl Uses {
    pub fn new(list: &Loadouts) -> Self {
        Self {
            active: list.active,
            kits: list.perks.iter().map(|perks| perks.kit).collect(),
            of: list.uses.iter().map(|used| (used.item, *used)).collect(),
        }
    }

    /// The active loadout uses what a kit holds, and what the kit shown holds
    /// is known here first. The other kits and loadouts are the server's.
    fn by(&self, thing: ThingId, kit: Option<&Kit>) -> Vec<Loadout> {
        let told = thing.known().and_then(|item| self.of.get(&item));
        let shown = kit.filter(|kit| self.kits.contains(&kit.id));
        let held = |(at, id): (usize, &KitId)| match shown {
            Some(kit) if kit.id == *id => kit.wears(thing),
            _ => {
                let index = i32::try_from(at).ok().and_then(Index::parse);
                told.zip(index).is_some_and(|(told, kit)| told.held(kit))
            }
        };
        let uses = |loadout: &Loadout| {
            if *loadout == self.active && shown.is_some() {
                self.kits.iter().enumerate().any(held)
            } else {
                told.is_some_and(|told| told.by(*loadout))
            }
        };
        Loadout::ALL.into_iter().filter(uses).collect()
    }
}

fn in_use(item: &Owned, kit: Option<&Kit>) -> InUse {
    match item.own {
        Own::Outfit(_) | Own::Weapon(_) => {
            let slot = kit.and_then(|kit| kit.slot_of(item.id));
            slot.map_or(InUse::No, InUse::Worn)
        }
        Own::Attachment { on, .. } | Own::Look { on } => on.map_or(InUse::No, InUse::On),
        Own::Stack { .. } => InUse::No,
    }
}

fn fittings(item: &Owned, inventory: &Inventory) -> Fittings {
    let fitted = item.fitted();
    let scope = fitted.iter().find_map(|held| match held {
        (Place::Scope, Held::Item(scope)) => inventory.item(*scope),
        _ => None,
    });
    match scope {
        Some(scope) => Fittings::Scope(scope.entry.dict),
        None if fitted.is_empty() => Fittings::None,
        None => Fittings::Some,
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Shown {
    pub kit: Option<Kit>,
    pub inventory: Inventory,
    marks: BTreeMap<ThingId, Marks>,
    pub silver: Option<Silver>,
    pub rolls: BTreeMap<ItemId, Roll>,
    pub loadout_names: BTreeMap<Loadout, GivenName>,
    /// Something shown waits for its answer.
    pub waits: bool,
}

impl Shown {
    pub fn new(
        known: Known,
        uses: Option<&Uses>,
        mut names: BTreeMap<ThingId, GivenName>,
        loadout_names: BTreeMap<Loadout, GivenName>,
        waits: bool,
    ) -> Self {
        let inventory = known.inventory;
        let kit = known.kit.map(|kit| kit.of(&inventory));
        let marks = inventory.items().map(|item| {
            let marks = Marks {
                in_use: in_use(item, kit.as_ref()),
                fittings: fittings(item, &inventory),
                loadouts: uses.map_or(Vec::new(), |uses| uses.by(item.id, kit.as_ref())),
                name: names.remove(&item.id),
            };
            (item.id, marks)
        });
        Self {
            marks: marks.collect(),
            kit,
            inventory,
            silver: known.silver,
            rolls: known.rolls,
            loadout_names,
            waits,
        }
    }

    pub fn thing(&self, id: ThingId) -> Option<Thing<'_>> {
        Some(Thing {
            owned: self.inventory.item(id)?,
            marks: self.marks.get(&id)?,
        })
    }

    pub fn things(&self) -> impl Iterator<Item = Thing<'_>> {
        let marks = self.marks.values();
        let things = self.inventory.items().zip(marks);
        things.map(|(owned, marks)| Thing { owned, marks })
    }

    /// What the views must draw again.
    pub fn since(&self, before: &Self) -> Vec<Change> {
        fn all<K: Copy + Ord, V>(now: &BTreeMap<K, V>, before: &BTreeMap<K, V>) -> BTreeSet<K> {
            now.keys().chain(before.keys()).copied().collect()
        }
        let mut things = all(&self.marks, &before.marks);
        things.retain(|&id| self.thing(id) != before.thing(id));
        let mut rolls = all(&self.rolls, &before.rolls);
        rolls.retain(|item| self.rolls.get(item) != before.rolls.get(item));
        let mut changes = Vec::new();
        if !things.is_empty() {
            changes.push(Change::Things(things));
        }
        if self.kit != before.kit {
            changes.push(Change::Kit);
        }
        if self.silver != before.silver {
            changes.push(Change::Silver);
        }
        if !rolls.is_empty() {
            changes.push(Change::Rolls(rolls));
        }
        if self.loadout_names != before.loadout_names {
            changes.push(Change::LoadoutNames);
        }
        if self.waits != before.waits {
            changes.push(Change::Waits);
        }
        changes
    }
}
