//! What became of the things bought here.
use super::super::ids::{ItemId, NewId, ThingId};
use std::collections::BTreeMap;

/// A window may still call a thing by the id it was bought under when the
/// server has long named it, so none is forgotten.
#[derive(Default, Debug)]
pub(crate) struct Register {
    bought: u32,
    /// `None` for what was not bought after all.
    answered: BTreeMap<NewId, Option<ItemId>>,
}

/// Why a thing has no id for the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Unnamed {
    /// Its purchase is not answered.
    Waits,
    /// It was not bought.
    Never,
}

impl Register {
    pub fn buy(&mut self) -> NewId {
        let id = NewId(self.bought);
        self.bought += 1;
        id
    }

    pub fn answer(&mut self, bought: NewId, item: Option<ItemId>) {
        self.answered.insert(bought, item);
    }

    pub fn find(&self, thing: ThingId) -> Result<ItemId, Unnamed> {
        match thing {
            ThingId::Known(item) => Ok(item),
            ThingId::New(bought) => match self.answered.get(&bought) {
                None => Err(Unnamed::Waits),
                Some(None) => Err(Unnamed::Never),
                Some(Some(item)) => Ok(*item),
            },
        }
    }

    /// By the server's id once there is one.
    pub fn now(&self, thing: ThingId) -> ThingId {
        self.find(thing).map_or(thing, ThingId::Known)
    }
}
