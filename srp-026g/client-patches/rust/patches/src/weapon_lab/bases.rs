//! The game data's values of a weapon, read from its items dictionary entry's config, with the
//! defaults the exe gives a value a config does not have.

use core::cell::Cell;

use weapon_lab::text::GameData;
use weapon_lab::gear::Sets;
use weapon_lab::{Stat, WeaponId};

use crate::vostok::weapon_lab::{DictId, Dictionary, Weapon};

pub use weapon_lab::gear::base;

impl weapon_lab::gear::Config for Weapon<'_> {
    fn armour(&self) -> bool { self.armour() }
    fn number(&self, section: &str, key: &str) -> Option<f32> { self.number(section, key) }
    fn chamber(&self) -> bool { self.has("states", "chamber_a_round") }
    fn protection(&self, part: &str, kind: weapon_lab::gear::Hit) -> Option<f32> {
        use weapon_lab::gear::Hit;
        self.protection(part, match kind { Hit::Ranged => c"ranged", Hit::Toxic => c"toxic" })
    }
}

/// The game data a file is read against: the dictionary's guns (the last one asked for kept: a
/// file asks for a weapon's values one after another).
pub struct Data<'d, 't> {
    dictionary: &'d Dictionary<'t>,
    sets: &'d Sets,
    last: Cell<Option<(WeaponId, Weapon<'t>)>>,
}

impl<'d, 't> Data<'d, 't> {
    pub fn of(dictionary: &'d Dictionary<'t>, sets: &'d Sets) -> Self {
        Data { dictionary, sets, last: Cell::new(None) }
    }

    fn find(&self, weapon: WeaponId) -> Option<Weapon<'t>> {
        match self.last.get() {
            Some((id, found)) if id == weapon => Some(found),
            _ => {
                let found = self.dictionary.weapon(DictId(weapon.get()))?;
                self.last.set(Some((weapon, found)));
                Some(found)
            }
        }
    }

    /// A weapon's name.
    pub fn name(&self, weapon: WeaponId) -> Option<&[u8]> {
        if let Some(set) = self.sets.get(weapon) { return Some(set.name()) }
        self.find(weapon)?.name()
    }
}

impl GameData for Data<'_, '_> {
    fn profile(&self, id: WeaponId) -> Option<weapon_lab::pattern::Profile> {
        weapon_lab::pattern::Profile::find(super::RECOIL_BANK,id.get())
    }

    fn weapon(&self, name: &[u8]) -> Option<WeaponId> {
        if let Some(set) = self.sets.iter().find(|set| set.name() == name) { return Some(set.id()) }
        let item = self.dictionary.named(name)?;
        let id = WeaponId::new(item.dict_id().0)?;
        self.last.set(Some((id, item)));
        Some(id)
    }

    fn base(&self, weapon: WeaponId, stat: Stat) -> Option<f32> {
        if let Some(set) = self.sets.get(weapon) { return set.base(stat) }
        if stat.motion() { return super::motion::base(weapon, stat) }
        base(&self.find(weapon)?, stat)
    }
}
