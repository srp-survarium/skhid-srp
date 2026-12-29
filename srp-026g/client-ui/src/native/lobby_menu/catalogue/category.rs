//! The item dictionary's categories. The game tells an item's members, a
//! slot what it takes, and the lists their tabs by them.
use super::super::wire;
use crate::Value;
use ui_model::{Fault, Reply};

/// A piece of an outfit, in the order of the kit's first seven slots.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Piece {
    Helmet,
    Mask,
    Torso,
    Back,
    Legs,
    Gloves,
    Boots,
}

impl Piece {
    const ALL: [Self; 7] = [
        Self::Helmet,
        Self::Mask,
        Self::Torso,
        Self::Back,
        Self::Legs,
        Self::Gloves,
        Self::Boots,
    ];

    /// By its slot, as the game names the others a piece covers.
    pub fn read(value: &Value) -> Reply<Self> {
        let slot: usize = wire::narrow::<u8>(value)?.into();
        Self::ALL.get(slot).copied().ok_or(Fault::Argument)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Gun {
    AssaultRifle,
    SniperRifle,
    Shotgun,
    SubmachineGun,
    MachineGun,
    Pistol,
}

/// What a round is made for. A submachine gun fires a pistol's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Caliber {
    AssaultRifle,
    SniperRifle,
    Shotgun,
    Pistol,
    MachineGun,
}

/// What a pocket takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Supply {
    /// Drugs and boosters.
    Medicine,
    Trap,
    Grenade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Category {
    Outfit(Piece),
    Weapon(Gun),
    Round(Caliber),
    Supply(Supply),
    Artefact,
    /// A sight, a muzzle device, a grip or a weapon's part.
    Attachment,
    Camouflage,
    Decal,
    Voucher,
    Silver,
    Gold,
}

/// What the lists put together, in the order they sort by.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Group {
    Outfits,
    Weapons,
    Items,
    /// Looks, vouchers and money. They have no equipment level.
    Upgrades,
    /// In no list: rounds are chosen in the kit's drawer.
    Rounds,
}

/// `item_category` of the dictionary. 23 has no items.
const CODES: [(u32, Category); 28] = [
    (1, Category::Outfit(Piece::Helmet)),
    (2, Category::Outfit(Piece::Mask)),
    (3, Category::Outfit(Piece::Torso)),
    (4, Category::Outfit(Piece::Back)),
    (5, Category::Outfit(Piece::Legs)),
    (6, Category::Outfit(Piece::Gloves)),
    (7, Category::Outfit(Piece::Boots)),
    (8, Category::Weapon(Gun::AssaultRifle)),
    (9, Category::Round(Caliber::AssaultRifle)),
    (10, Category::Supply(Supply::Medicine)),
    (11, Category::Supply(Supply::Trap)),
    (12, Category::Artefact),
    (13, Category::Weapon(Gun::SniperRifle)),
    (14, Category::Weapon(Gun::Shotgun)),
    (15, Category::Weapon(Gun::SubmachineGun)),
    (16, Category::Weapon(Gun::MachineGun)),
    (17, Category::Weapon(Gun::Pistol)),
    (18, Category::Round(Caliber::SniperRifle)),
    (19, Category::Round(Caliber::Shotgun)),
    (20, Category::Round(Caliber::Pistol)),
    (21, Category::Round(Caliber::MachineGun)),
    (22, Category::Attachment),
    (24, Category::Supply(Supply::Grenade)),
    (25, Category::Camouflage),
    (26, Category::Decal),
    (27, Category::Voucher),
    (28, Category::Silver),
    (29, Category::Gold),
];

impl Category {
    pub fn read(value: &Value) -> Reply<Self> {
        let code = wire::uint(value)?;
        let known = CODES.iter().find(|&&(known, _)| known == code);
        known.map(|&(_, category)| category).ok_or(Fault::Argument)
    }

    pub fn group(self) -> Group {
        match self {
            Self::Outfit(_) => Group::Outfits,
            Self::Weapon(_) => Group::Weapons,
            Self::Round(_) => Group::Rounds,
            Self::Supply(_) | Self::Artefact | Self::Attachment => Group::Items,
            Self::Camouflage | Self::Decal | Self::Voucher | Self::Silver | Self::Gold => {
                Group::Upgrades
            }
        }
    }
}

/// By their codes, as the lists sort inside a group.
impl Ord for Category {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let place = |category: &Self| CODES.iter().position(|(_, known)| known == category);
        place(self).cmp(&place(other))
    }
}

impl PartialOrd for Category {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes of `ItemCategory.as`, and `ItemFactory.getCategory`'s groups.
    #[test]
    fn a_category_is_known_by_its_code_and_belongs_to_a_group() {
        let read = |code: u32| Category::read(&code.into());
        for (codes, group) in [
            (vec![1, 2, 3, 4, 5, 6, 7], Group::Outfits),
            (vec![8, 13, 14, 15, 16, 17], Group::Weapons),
            (vec![10, 11, 12, 22, 24], Group::Items),
            (vec![25, 26, 27, 28, 29], Group::Upgrades),
            (vec![9, 18, 19, 20, 21], Group::Rounds),
        ] {
            let of: Vec<_> = codes.iter().map(|&code| read(code).unwrap()).collect();
            assert!(of.iter().all(|category| category.group() == group));
            assert!(of.is_sorted());
        }
        assert_eq!(read(23), Err(Fault::Argument));
        assert_eq!(Piece::read(&3u32.into()), Ok(Piece::Back));
        assert_eq!(Piece::read(&7u32.into()), Err(Fault::Argument));
    }
}
