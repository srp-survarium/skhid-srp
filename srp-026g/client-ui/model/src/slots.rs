//! Profile slot ids use the order of the game's slots_restrictions.
//! Keep the linkage for the constants, the named children on the paper
//! doll and the indices used by the ammo panel in one place.
use crate::{Name, Value};

macro_rules! profile_slots {
    ($($slot:ident => $field:literal, $child:literal;)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        #[repr(u8)]
        pub enum Slot { $($slot,)+ }

        impl Slot {
            pub const BINDINGS: &'static [(Slot, Name, Name)] = &[
                $((Self::$slot, $field, $child),)+
            ];
        }
    };
}

profile_slots! {
    Head => "HEAD", "slotHead";
    Mask => "MASK", "slotMask";
    Body => "BODY", "slotBody";
    Back => "BACK", "slotBack";
    Legs => "LEGS", "slotLegs";
    Arms => "ARMS", "slotArms";
    Foot => "FOOT", "slotFoot";
    Weapon1 => "WEAPON_1", "slotWpn1";
    Ammo1 => "WEAPON_1_AMMO_1", "slotWpn1A1";
    Ammo2 => "WEAPON_1_AMMO_2", "slotWpn1A2";
    Weapon2 => "WEAPON_2", "slotWpn2";
    Ammo3 => "WEAPON_2_AMMO_1", "slotWpn2A1";
    Ammo4 => "WEAPON_2_AMMO_2", "slotWpn2A2";
    Quick1 => "QUICK_1", "slotQck1";
    Quick2 => "QUICK_2", "slotQck2";
    Quick3 => "QUICK_3", "slotQck3";
    Quick4 => "QUICK_4", "slotQck4";
    Quick5 => "QUICK_5", "slotQck5";
    Quick6 => "QUICK_6", "slotQck6";
    Ammo5 => "AMMO_5", "slotWpn5";
    Ammo6 => "AMMO_6", "slotWpn6";
    Ammo7 => "AMMO_7", "slotWpn7";
    Ammo8 => "AMMO_8", "slotWpn8";
}

impl Slot {
    pub const WEAPONS: [Self; 2] = [Self::Weapon1, Self::Weapon2];
    pub const AMMO: [Self; 8] = [
        Self::Ammo1,
        Self::Ammo2,
        Self::Ammo3,
        Self::Ammo4,
        Self::Ammo5,
        Self::Ammo6,
        Self::Ammo7,
        Self::Ammo8,
    ];
    pub const POCKETS: [Self; 6] = [
        Self::Quick1,
        Self::Quick2,
        Self::Quick3,
        Self::Quick4,
        Self::Quick5,
        Self::Quick6,
    ];

    pub fn from_index(index: i32) -> Option<Self> {
        Self::BINDINGS
            .get(usize::try_from(index).ok()?)
            .map(|&(slot, _, _)| slot)
    }

    pub fn index(self) -> Value {
        Value::Number(f64::from(self as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_indices_are_disjoint_and_match_the_kit() {
        for (slot, (entry, _, _)) in Slot::BINDINGS.iter().enumerate() {
            assert_eq!(Slot::from_index(slot as i32), Some(*entry));
            assert_eq!(entry.index(), Value::Number(slot as f64));
        }
        assert_eq!(Slot::WEAPONS.map(|s| s as u8), [7, 10]);
        assert_eq!(Slot::AMMO.map(|s| s as u8), [8, 9, 11, 12, 19, 20, 21, 22]);
        assert_eq!(Slot::POCKETS.map(|s| s as u8), [13, 14, 15, 16, 17, 18]);
        for invalid in [-1, 23, 999] {
            assert_eq!(Slot::from_index(invalid), None);
        }
    }
}
