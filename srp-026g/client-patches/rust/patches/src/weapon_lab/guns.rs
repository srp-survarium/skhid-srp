//! The match's guns as the lab knows them: each one's values as built (its baseline, taken once,
//! before the lab writes it) and the version whose values it holds now.

use weapon_lab::Version;

use crate::vostok::weapon_lab::{Built, DictId, GunId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub id: GunId,
    pub weapon: DictId,
    pub built: Built,
    /// The version whose values it holds.
    pub holds: Version,
}

/// Room for every gun of a match: the registry's 255, with the picked copies a gun is swapped for.
const ROOM: usize = 320;

pub struct Guns {
    guns: [Option<Gun>; ROOM],
}

/// The table has no room for another gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

impl Guns {
    pub const EMPTY: Guns = Guns { guns: [None; ROOM] };

    pub fn get_mut(&mut self, id: GunId) -> Option<&mut Gun> {
        self.guns.iter_mut().flatten().find(|gun| gun.id == id)
    }

    /// A gun seen for the first time: its baseline, holding version 0.
    pub fn add(&mut self, id: GunId, weapon: DictId, built: Built) -> Result<&mut Gun, Full> {
        let slot = self.guns.iter_mut().find(|slot| slot.is_none()).ok_or(Full)?;
        Ok(slot.insert(Gun { id, weapon, built, holds: Version::GAME_DATA }))
    }

    /// A gun destroyed: its address may be another gun's next.
    pub fn remove(&mut self, id: GunId) {
        for slot in &mut self.guns {
            if slot.is_some_and(|gun| gun.id == id) {
                *slot = None;
            }
        }
    }

    pub fn clear(&mut self) {
        self.guns = [None; ROOM];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::weapon_lab::{Idle, Reload, States};

    fn built() -> Built {
        Built {
            damage: [0.5; 7], melee: 1.0, dispersion: [1.0; 8], recoil: [1.0; 13], shot_interval: 0.1, aim_time: 0.3,
            fov_factor: 1.0, sway: [0.1; 3], weight: 3.0, movement: 0.0, magazine: 30,
            states: States { show: None, hide: None, fire: None, chamber: None, reload: Reload::None, idle: Idle::Single },
        }
    }

    #[test]
    fn a_gun_is_known_by_its_address_until_destroyed() {
        let mut guns = Guns::EMPTY;
        let a = GunId::numbered(0x1000);
        guns.add(a, DictId(7), built()).unwrap().holds = Version::new(2);
        assert_eq!(guns.get_mut(a).unwrap().holds, Version::new(2));
        assert!(guns.get_mut(GunId::numbered(0x2000)).is_none());
        guns.remove(a);
        assert!(guns.get_mut(a).is_none());
        // A new gun at the same address is a new baseline.
        assert_eq!(guns.add(a, DictId(8), built()).unwrap().holds, Version::GAME_DATA);
        for n in 1..ROOM as u32 {
            guns.add(GunId::numbered(n), DictId(1), built()).unwrap();
        }
        assert_eq!(guns.add(GunId::numbered(0x9999), DictId(1), built()).err(), Some(Full));
    }
}
