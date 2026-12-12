//! The game data's values of a weapon, read from its items dictionary entry's config, with the
//! defaults the exe gives a value a config does not have.

use core::cell::Cell;

use weapon_lab::text::GameData;
use weapon_lab::gear::{Sets, PARTS};
use weapon_lab::{Stat, WeaponId};

use crate::vostok::weapon_lab::{DictId, Dictionary, Weapon};

/// A value of the game data, as the exe reads it.
pub fn base(weapon: &Weapon<'_>, stat: Stat) -> Option<f32> {
    if weapon.armour() {
        return match stat {
            Stat::Weight => weapon.number("parameters", "weight"),
            Stat::Armor | Stat::Back | Stat::Arms => PARTS.iter().filter(|part| Stat::physical(part) == stat)
                .find_map(|part| weapon.protection(part, c"ranged")),
            Stat::Anomaly => PARTS.iter().find_map(|part| weapon.protection(part, c"toxic")),
            _ => None,
        };
    }
    if !stat.for_gun() { return None }
    let (section, key) = stat.key();
    let own = weapon.number(section, key);
    match stat {
        // query_weapon_states 0x30B393, 0x30B3CB: the whole reload's time when it has none.
        Stat::ReloadStart | Stat::ReloadEnd => own.or_else(|| weapon.number("parameters", "reload_time")),
        // Read only for a gun whose states have chambering (0x30B42B); none has no such value.
        Stat::Chamber => weapon.has("states", "chamber_a_round").then_some(own).flatten(),
        // load_config_parameters 0x30AC6D: 0.2.
        Stat::AimTime => own.or(Some(0.2)),
        // weapon_dispersion_parameters::load 0x330FE3, 0x331034: 1.
        Stat::HipSpread | Stat::AimSpread => own.or(Some(1.0)),
        // dictionary_item_params::load 0x2C8420: a modifier it has not is 0.
        Stat::Movement => own.or(Some(0.0)),
        // Patch 274's keys: the rule's own when a config has none (a kick's time, the shot
        // interval of the game data's fire rate).
        _ => own.or_else(|| stat.unsaid(weapon.number("parameters", "rounds_per_minute")?)),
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
    fn weapon(&self, name: &[u8]) -> Option<WeaponId> {
        if let Some(set) = self.sets.iter().find(|set| set.name() == name) { return Some(set.id()) }
        let item = self.dictionary.named(name)?;
        let id = WeaponId::new(item.dict_id().0)?;
        self.last.set(Some((id, item)));
        Some(id)
    }

    fn base(&self, weapon: WeaponId, stat: Stat) -> Option<f32> {
        if let Some(set) = self.sets.get(weapon) { return set.base(stat) }
        base(&self.find(weapon)?, stat)
    }
}
