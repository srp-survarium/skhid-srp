//! Match-only cosmetics on the lobby link. Each acquisition starts a new
//! copy. Neither the pickup record nor the simulation knows about these.
#![forbid(unsafe_code)]

use super::{Ms, WeaponSlot};

/// Inventory request 46 0E and the non-table discriminator of A9.
pub const SHARE: u8 = 0x0e;
pub const LIVE: u8 = 0xff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acquired {
    Spawn(Ms),
    Pickup(Ms),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyId {
    pub slot: WeaponSlot,
    pub acquired: Acquired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Main,
    Second,
}

impl Sight {
    pub const BOTH: [Self; 2] = [Self::Main, Self::Second];
}

/// A drop also identifies the last holder to a client joining after the death.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Held,
    Dropped,
}

/// The receiver checks the four indices against its own model's lists.
/// The sender's place comes only from the lobby's roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub copy: CopyId,
    pub location: Location,
    pub sight: Sight,
    pub dict: u16,
    pub numbers: [u8; 4],
}

impl Mark {
    pub const BYTES: usize = 12;

    pub fn encode(self) -> [u8; Self::BYTES] {
        let (source, time) = match self.copy.acquired {
            Acquired::Spawn(time) => (0, time),
            Acquired::Pickup(time) => (2, time),
        };
        let side = match self.sight {
            Sight::Main => 0,
            Sight::Second => 1,
        };
        let ground = match self.location {
            Location::Held => 0,
            Location::Dropped => 4,
        };
        let [a, b, c, d] = time.0.to_le_bytes();
        let [lo, hi] = self.dict.to_le_bytes();
        let [pattern, size, colour, brightness] = self.numbers;
        [self.copy.slot.slot(), source | side | ground, a, b, c, d, lo, hi, pattern, size, colour, brightness]
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let &[slot, flags, a, b, c, d, lo, hi, p, s, c1, b1] = bytes else { return None };
        let slot = WeaponSlot::from_slot(slot)?;
        let time = Ms(u32::from_le_bytes([a, b, c, d]));
        let location = if flags & 4 == 0 { Location::Held } else { Location::Dropped };
        let acquired = match flags & !4 {
            0 | 1 => Acquired::Spawn(time),
            2 | 3 => Acquired::Pickup(time),
            _ => return None,
        };
        let sight = if flags & 1 == 0 { Sight::Main } else { Sight::Second };
        Some(Self { copy: CopyId { slot, acquired }, location, sight, dict: u16::from_le_bytes([lo, hi]), numbers: [p, s, c1, b1] })
    }

    pub fn request(self, seed: u32) -> [u8; 5 + Self::BYTES] {
        let mut bytes = [SHARE; 5 + Self::BYTES];
        bytes[1..5].copy_from_slice(&seed.to_le_bytes());
        bytes[5..].copy_from_slice(&self.encode());
        bytes
    }
}
