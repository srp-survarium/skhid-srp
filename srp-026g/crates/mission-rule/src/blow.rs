//! The hit that a player of the squad is to die of, as long as his death is put off.

use core::num::NonZeroU16;

use match_place::Place;

/// How many kits a place has.
const KITS: u8 = 3;

/// What the games' statistics are told of the one who dies: who did it, and how. The rule only keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Blow {
    /// None: it was nobody's, as a fall is.
    pub by: Option<Place>,
    /// The kit that he played.
    pub kit: u8,
    /// The dict id of what it came from: a gun, a grenade, a trap.
    pub weapon: Option<NonZeroU16>,
    /// And its category.
    pub category: u8,
    /// How far away he was, in tenths of a metre.
    pub decimetres: Option<u16>,
    pub headshot: bool,
    /// With the gun's stock.
    pub melee: bool,
    pub through_cover: bool,
    pub ricochet: bool,
    /// Who died had a battery.
    pub carrier: bool,
}

const THERE: u8 = 1;
const FAR: u8 = 2;

impl Blow {
    pub(crate) const BYTES: usize = 8;

    /// The marks of its parts that are so or not, in the byte's order from the third bit on.
    fn marks(&mut self) -> [&mut bool; 5] {
        [&mut self.headshot, &mut self.melee, &mut self.through_cover, &mut self.ricochet, &mut self.carrier]
    }

    pub(crate) fn encode(mut self) -> [u8; Self::BYTES] {
        let far = if self.decimetres.is_some() { FAR } else { 0 };
        let marks = self.marks().into_iter().enumerate().filter(|(_, is_so)| **is_so);
        let head = marks.fold(THERE | far, |head, (at, _)| head | 4 << at);
        let [weapon, more] = self.weapon.map_or(0, NonZeroU16::get).to_le_bytes();
        let [near, on] = self.decimetres.unwrap_or(0).to_le_bytes();
        [head, self.by.map_or(0, |by| by.get() + 1), self.kit, self.category, weapon, more, near, on]
    }

    /// Of a place's bytes; the outer none for those that nothing writes, the inner one for a place without a blow.
    pub(crate) fn decode(bytes: [u8; Self::BYTES]) -> Option<Option<Blow>> {
        let [head, by, kit, category, weapon, more, near, on] = bytes;
        if head & THERE == 0 {
            return (bytes == [0; Self::BYTES]).then_some(None);
        }
        let decimetres = u16::from_le_bytes([near, on]);
        let far = head & FAR != 0;
        let is_one = head >> 7 == 0 && kit < KITS && (far || decimetres == 0);
        let mut blow = Blow {
            by: by.checked_sub(1).map(|by| Place::new(by).ok_or(())).transpose().ok()?,
            kit,
            weapon: NonZeroU16::new(u16::from_le_bytes([weapon, more])),
            category,
            decimetres: far.then_some(decimetres),
            ..Blow::default()
        };
        for (at, is_so) in blow.marks().into_iter().enumerate() {
            *is_so = head & 4 << at != 0;
        }
        is_one.then_some(Some(blow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blow_is_kept_whole() {
        let blow = Blow {
            by: Place::new(19),
            kit: 2,
            weapon: NonZeroU16::new(0x1234),
            category: 24,
            decimetres: Some(0),
            melee: true,
            carrier: true,
            ..Blow::default()
        };
        assert_eq!(blow.encode(), [0b0100_1011, 20, 2, 24, 0x34, 0x12, 0, 0]);
        for blow in [blow, Blow::default(), Blow { headshot: true, through_cover: true, ricochet: true, ..blow }] {
            assert_eq!(Blow::decode(blow.encode()), Some(Some(blow)));
        }
        assert_eq!(Blow::decode([0; Blow::BYTES]), Some(None));
    }

    #[test]
    fn what_no_blow_writes_is_none() {
        for (at, byte) in [(0, 0x81), (1, 21), (2, 3), (6, 1)] {
            let mut bytes = Blow::default().encode();
            bytes[at] = byte;
            assert_eq!(Blow::decode(bytes), None, "byte {at}");
        }
        assert_eq!(Blow::decode([0, 0, 0, 1, 0, 0, 0, 0]), None);
    }
}
