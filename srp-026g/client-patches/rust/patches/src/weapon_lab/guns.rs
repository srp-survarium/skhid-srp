//! The match's guns as the lab knows them: each one's values as built (its baseline, taken once,
//! before the lab writes it: its own and its recoil's tuning) and the version whose values it holds
//! now.

use weapon_lab::Version;

use super::apply::Values;
use super::motion::Motion;
use crate::vostok::weapon_lab::motion::{Actor, Optics, Target};
use crate::vostok::second_sight::WeaponId;
use crate::vostok::weapon_lab::DictId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub id: WeaponId,
    pub weapon: DictId,
    pub built: Values,
    /// The version whose values it holds.
    pub holds: Version,
    pub holder: Option<Actor>,
    pub view: (recoil::Aim, Optics),
    pub motion: Option<Motion>,
    pub pattern: Option<weapon_lab::pattern::Rule>,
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

    pub fn get_mut(&mut self, id: WeaponId) -> Option<&mut Gun> {
        self.guns.iter_mut().flatten().find(|gun| gun.id == id)
    }

    /// A gun seen for the first time: its baseline, holding version 0.
    pub fn add(&mut self, id: WeaponId, weapon: DictId, built: Values) -> Result<&mut Gun, Full> {
        let slot = self.guns.iter_mut().find(|slot| slot.is_none()).ok_or(Full)?;
        Ok(slot.insert(Gun { id, weapon, built, holds: Version::GAME_DATA, holder: None, view: (recoil::Aim::Hip, Optics::Bare), motion: None, pattern: None }))
    }

    /// A snapshot for the shared settings file. Count all matching
    /// instances across the match, including unequipped kits.
    pub fn counts(&self, item: weapon_lab::WeaponId, version: Version) -> (u32, u32) {
        let matching = self.guns.iter().flatten().filter(|gun| gun.weapon.0 == item.get());
        let ready = matching.clone().filter(|gun| gun.holds == version).count();
        (ready as u32, matching.count() as u32)
    }

    /// Draw workers take a copy and release the lock before sampling the clip.
    pub fn motion(&self, actor: Actor, item: WeaponId, bone: &[u8]) -> Option<(Motion, Target)> {
        self.guns.iter().flatten().find_map(|gun| {
            let motion = gun.motion?;
            if gun.holder == Some(actor)
                && (motion.uses_joints() || (motion.camera_changed() && bone.eq_ignore_ascii_case(b"Item")))
            {
                Some((motion, Target::Camera(gun.view.0)))
            } else if gun.id == item
                && (motion.uses_joints() || (motion.body_changed() && bone.eq_ignore_ascii_case(b"offset")))
            {
                Some((motion, Target::Body(gun.view.1)))
            } else {
                None
            }
        })
    }

    /// A gun destroyed: its address may be another gun's next.
    pub fn remove(&mut self, id: WeaponId) {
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
    use crate::vostok::weapon_lab::{Built, Idle, Reload, States};

    fn built() -> Values {
        let gun = Built {
            damage: [0.5; 7], melee: 1.0, dispersion: [1.0; 8], recoil: [1.0; 13], shot_interval: 0.1, aim_time: 0.3,
            fov_factor: 1.0, sway: [0.1; 3], weight: 3.0, movement: 0.0, magazine: 30,
            states: States { show: None, hide: None, fire: None, chamber: None, reload: Reload::None, idle: Idle::Single },
        };
        Values { gun, tuning: recoil::Tuning::STOCK }
    }

    #[test]
    fn counts_track_each_copy_and_do_not_mix_variants() {
        let mut guns = Guns::EMPTY;
        let item = weapon_lab::WeaponId::new(7).unwrap();
        let version = Version::new(1);
        guns.add(WeaponId::numbered(1), DictId(7), built()).unwrap().holds = version;
        guns.add(WeaponId::numbered(2), DictId(8), built()).unwrap().holds = version;
        guns.add(WeaponId::numbered(3), DictId(7), built()).unwrap();
        assert_eq!(guns.counts(item, version), (1, 2));
        guns.remove(WeaponId::numbered(3));
        assert_eq!(guns.counts(item, version), (1, 1));
    }

    #[test]
    fn a_gun_is_known_by_its_address_until_destroyed() {
        let mut guns = Guns::EMPTY;
        let a = WeaponId::numbered(0x1000);
        guns.add(a, DictId(7), built()).unwrap().holds = Version::new(2);
        assert_eq!(guns.get_mut(a).unwrap().holds, Version::new(2));
        assert!(guns.get_mut(WeaponId::numbered(0x2000)).is_none());
        guns.remove(a);
        assert!(guns.get_mut(a).is_none());
        // A new gun at the same address is a new baseline.
        assert_eq!(guns.add(a, DictId(8), built()).unwrap().holds, Version::GAME_DATA);
        for n in 1..ROOM as u32 {
            guns.add(WeaponId::numbered(n), DictId(1), built()).unwrap();
        }
        assert_eq!(guns.add(WeaponId::numbered(0x9999), DictId(1), built()).err(), Some(Full));
    }
}
