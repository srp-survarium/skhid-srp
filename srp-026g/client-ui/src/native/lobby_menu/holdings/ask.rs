//! What may be asked of the account, and the game's call for each.
use super::super::action::{Action, Few};
use super::super::catalogue::entry::Entry;
use super::super::catalogue::fit::Place;
use super::super::ids::{
    BundleId, DictId, Faction, ItemId, KitId, MatchId, ModifierId, NewId, Silver, ThingId,
};
use super::super::inventory::action::Action as Inventory;
use super::super::inventory::message::Side;
use super::super::kits::action::{Action as Kits, Move, Place as Where};
use super::super::results::action::{Action as Results, CardUse};
use super::super::shell::message::{KitLock, Lock};
use super::super::shop::action::Action as Shop;
use super::super::workshop::action::{Action as Workshop, Choice, Mark};
use super::kit::Spot;
use super::names::GivenName;
use super::register::{Register, Unnamed};
use std::rc::Rc;
use ui_model::slots::Slot;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Step {
    pub thing: ThingId,
    pub dict: DictId,
    pub from: Spot,
    pub to: Spot,
    /// Of a stack. One of anything else.
    pub units: u32,
}

/// Made in this order, or none of them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Moves {
    pub kit: KitId,
    pub steps: Few<Step, 1, 255>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Destination {
    Inventory,
    /// Of no stack: what a pocket or a weapon gets is the drawer's to ask
    /// (`kits::Action::Refill`), and the server buys what is missing.
    Slot(KitId, Slot),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Purchase {
    pub entry: Rc<Entry>,
    /// Clips of a round, pieces of anything else.
    pub count: u32,
    /// Of one of the count.
    pub price: Silver,
    pub seller: Option<Faction>,
    pub to: Destination,
}

impl Purchase {
    pub fn cost(&self) -> Silver {
        times(self.price, self.count)
    }

    pub fn units(&self) -> u32 {
        self.count.saturating_mul(self.entry.step().get())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Sale {
    pub thing: ThingId,
    /// Clips of a round, pieces of anything else.
    pub count: u32,
    /// What one of the count pays.
    pub price: Silver,
}

impl Sale {
    pub fn pay(&self) -> Silver {
        times(self.price, self.count)
    }
}

fn times(price: Silver, count: u32) -> Silver {
    Silver(price.0.saturating_mul(count))
}

/// Asked, and shown as done at once.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Guess {
    /// Of things that are no stack, in the kit shown.
    Move(Moves),
    Buy {
        purchase: Purchase,
        /// One for each piece, or the one stack's.
        bought: Vec<NewId>,
    },
    Sell(Sale),
    /// Pays for up to three others in place of a modification.
    Change {
        item: ThingId,
        old: ModifierId,
    },
    Choose {
        item: ThingId,
        old: ModifierId,
        choice: Choice,
    },
    /// The donor is used up.
    Upgrade {
        item: ThingId,
        donor: ThingId,
        cost: Silver,
    },
}

/// Asked, and nothing shown before the server has done it. Whoever asks may
/// show what it wants meanwhile.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Request {
    /// With a stack among the things. Its rounds are fitted to the slot, and
    /// the missing ones bought, by the server.
    Move(Moves),
    BuyBundle(BundleId),
    /// Shown with the names. Without one it is the stock name again.
    Rename {
        thing: ThingId,
        name: Option<GivenName>,
    },
    /// A visor opened or closed.
    SwitchForm(ThingId),
    OpenWorkshop(ThingId),
    CloseWorkshop(ThingId),
    Fit {
        host: ThingId,
        thing: ThingId,
        place: Place,
    },
    Remove {
        host: ThingId,
        thing: ThingId,
    },
    EditDecal {
        host: ThingId,
        decal: ThingId,
    },
    CancelDecalEdit {
        host: ThingId,
        decal: ThingId,
    },
    /// A second sight turned to the other side.
    PlaceSight {
        host: ThingId,
        sight: ThingId,
        side: Side,
    },
    SaveReticle {
        sight: ThingId,
        mark: Mark,
    },
    /// The modification window opened: the server tells where its item
    /// stands.
    OpenChange(ThingId),
    /// A drop card, for the results.
    UseCard {
        id: MatchId,
        card: ThingId,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Ask {
    Guess(Guess),
    Request(Request),
}

impl Moves {
    fn call(&self, register: &Register) -> Result<Action, Unnamed> {
        let place = |spot| match spot {
            Spot::Slot(slot) => Where::Slot(slot),
            Spot::Inventory => Where::Inventory,
        };
        let moves = self.steps.try_map(|step| {
            Ok(Move {
                kit: self.kit,
                item: Some(register.find(step.thing)?),
                dict: step.dict,
                from: place(step.from),
                to: place(step.to),
                count: step.units,
            })
        });
        moves.map(|moves| Action::Kits(Kits::Move(moves)))
    }
}

impl Purchase {
    fn call(&self) -> Action {
        let dict = self.entry.dict;
        match self.to {
            Destination::Inventory => Action::Shop(Shop::Buy {
                dict,
                count: self.count,
                seller: self.seller,
            }),
            Destination::Slot(kit, slot) => Action::Kits(Kits::Move(Few::one(Move {
                kit,
                item: None,
                dict,
                from: Where::Shop,
                to: Where::Slot(slot),
                count: self.count,
            }))),
        }
    }
}

impl Guess {
    /// `drawn` says whether an upgrade's result is shown already: the game
    /// sends the whole inventory after one that is not (patch 294).
    pub fn call(&self, register: &Register, drawn: bool) -> Result<Action, Unnamed> {
        let find = |thing: &ThingId| register.find(*thing);
        Ok(match self {
            Self::Move(moves) => moves.call(register)?,
            Self::Buy { purchase, .. } => purchase.call(),
            Self::Sell(sale) => Action::Shop(Shop::Sell {
                item: find(&sale.thing)?,
                count: sale.count,
            }),
            Self::Change { item, old } => Action::Workshop(Workshop::Change {
                item: find(item)?,
                old: *old,
            }),
            Self::Choose { item, old, choice } => Action::Workshop(Workshop::Choose {
                item: find(item)?,
                old: *old,
                choice: *choice,
            }),
            Self::Upgrade { item, donor, .. } => Action::Workshop(Workshop::Upgrade {
                item: find(item)?,
                donor: find(donor)?,
                shown: drawn,
            }),
        })
    }

    /// The panels the game locks inside the call until the answer. They stay
    /// open, for what was asked is shown.
    pub fn opens(&self) -> &'static [Lock] {
        const KIT: Lock = Lock::Kit(KitLock::Open);
        const SHOP: Lock = Lock::Shop(false);
        match self {
            Self::Move(_) => &[KIT],
            Self::Buy { purchase, .. } => match purchase.to {
                Destination::Inventory => &[SHOP],
                Destination::Slot(..) => &[SHOP, KIT],
            },
            Self::Sell(_) => &[Lock::Inventory(false)],
            Self::Change { .. } | Self::Choose { .. } | Self::Upgrade { .. } => &[],
        }
    }
}

impl Request {
    pub fn call(&self, register: &Register) -> Result<Action, Unnamed> {
        let find = |thing: &ThingId| -> Result<ItemId, Unnamed> { register.find(*thing) };
        Ok(match self {
            Self::Move(moves) => moves.call(register)?,
            Self::BuyBundle(bundle) => Action::Shop(Shop::BuyBundle(*bundle)),
            Self::Rename { thing, name } => Action::Inventory(Inventory::Rename {
                item: find(thing)?,
                name: GivenName::sent(name.as_ref()),
            }),
            Self::SwitchForm(thing) => Action::Inventory(Inventory::SwitchForm(find(thing)?)),
            Self::OpenWorkshop(thing) => Action::Workshop(Workshop::Open(find(thing)?)),
            Self::CloseWorkshop(thing) => Action::Workshop(Workshop::Close(find(thing)?)),
            Self::Fit { host, thing, place } => Action::Workshop(Workshop::Fit {
                host: find(host)?,
                item: find(thing)?,
                place: *place,
            }),
            Self::Remove { host, thing } => Action::Workshop(Workshop::Remove {
                host: find(host)?,
                item: find(thing)?,
            }),
            Self::EditDecal { host, decal } => Action::Workshop(Workshop::EditDecal {
                host: find(host)?,
                decal: find(decal)?,
            }),
            Self::CancelDecalEdit { host, decal } => Action::Workshop(Workshop::CancelDecalEdit {
                host: find(host)?,
                decal: find(decal)?,
            }),
            Self::PlaceSight { host, sight, side } => Action::Workshop(Workshop::PlaceSight {
                host: find(host)?,
                sight: find(sight)?,
                side: *side,
            }),
            Self::SaveReticle { sight, mark } => Action::Workshop(Workshop::SaveReticle {
                item: find(sight)?,
                mark: *mark,
            }),
            Self::OpenChange(thing) => Action::Workshop(Workshop::OpenChange(find(thing)?)),
            Self::UseCard { id, card } => Action::Results(Results::UseCard(CardUse {
                id: *id,
                card: find(card)?,
            })),
        })
    }
}
