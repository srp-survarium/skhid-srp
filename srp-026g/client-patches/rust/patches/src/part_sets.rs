//! The dictionary's per-gun modifications for visual parts. The lobby's
//! scratch record and preloaded player use the same slot transitions.
//! Model keys in the optional body table are never inventory item IDs.

#![forbid(unsafe_code)]

const FIRST: u8 = 7;
const LAST: u8 = 13;
pub const MAX_SLOTS: usize = 5; // eight modifiers, three reserved for rolls
pub const MAX_CHOICES: usize = u32::BITS as usize;
const MAX_FITS: usize = 256;
const MAX_BODIES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub part: u16,
    pub slot: u8,
    pub modification: u32,
    bit: u32,
    slot_mask: u32,
}

/// The lobby keeps hundreds of appearances. Each gun's dictionary has
/// at most one bit per compatible part and exactly one slot per bit.
/// This mask lives only as long as that dictionary. It is never sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts(u32);

impl Parts {
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn has(self, fit: Fit) -> bool {
        self.0 & fit.bit != 0
    }

    pub fn insert(&mut self, fit: Fit) -> Option<()> {
        if self.0 & fit.slot_mask != 0 {
            return None;
        }
        self.0 |= fit.bit;
        Some(())
    }

    /// A put replaces only its slot. A stale detach cannot undo its replacement.
    pub fn changed(self, fit: Fit, put: Option<u8>) -> Option<Parts> {
        match put {
            Some(slot) if slot == fit.slot => Some(Parts((self.0 & !fit.slot_mask) | fit.bit)),
            Some(_) => None,
            None => Some(Parts(self.0 & !fit.bit)),
        }
    }
}

#[derive(Clone, Copy)]
struct Body {
    gun: u16,
    parts: Parts,
    model: u16,
}

#[derive(Clone, Copy)]
pub struct Sets {
    fits: [Option<(u16, Fit)>; MAX_FITS],
    bodies: [Option<Body>; MAX_BODIES],
    /// An own paint with its own model on a gun that uses prebuilt bodies.
    paints: [Option<(u16, u16)>; MAX_BODIES],
}

impl Sets {
    pub const NONE: Sets = Sets { fits: [None; MAX_FITS], bodies: [None; MAX_BODIES], paints: [None; MAX_BODIES] };

    pub fn fits(&self, gun: u16) -> impl Iterator<Item = Fit> + '_ {
        self.fits.iter().map_while(|entry| *entry).filter_map(move |(base, fit)| (base == gun).then_some(fit))
    }

    pub fn fit(&self, gun: u16, part: u16) -> Option<Fit> {
        self.fits(gun).find(|fit| fit.part == part)
    }

    pub fn modification(&self, gun: u16, id: u32) -> Option<Fit> {
        self.fits(gun).find(|fit| fit.modification == id)
    }

    pub fn add_fit(&mut self, gun: u16, part: u16, slot: u8, modification: u32) -> Option<()> {
        if gun == 0 || part == 0 || modification == 0 || !(FIRST..=LAST).contains(&slot)
            || self.fit(gun, part).is_some()
            || self.fits.iter().flatten().any(|(_, existing)| existing.modification == modification)
        {
            return None;
        }
        let bit = 1u32.checked_shl(self.fits(gun).count() as u32)?;
        let mut slot_mask = bit;
        for (base, existing) in self.fits.iter_mut().flatten() {
            if *base == gun && existing.slot == slot {
                existing.slot_mask |= bit;
                slot_mask |= existing.bit;
            }
        }
        let fit = Fit { part, slot, modification, bit, slot_mask };
        *self.fits.iter_mut().find(|row| row.is_none())? = Some((gun, fit));
        Some(())
    }

    /// The cook reads normal modifiers in order. Append selected parts in
    /// slot order after every roll, regardless of the order of the clicks.
    pub fn ids(&self, gun: u16, parts: Parts) -> Option<[u32; MAX_SLOTS]> {
        let mut choices = [None; (LAST - FIRST + 1) as usize];
        for fit in self.fits(gun).filter(|&fit| parts.has(fit)) {
            choices[usize::from(fit.slot - FIRST)] = Some(fit.modification);
        }
        let mut ids = [0; MAX_SLOTS];
        let mut selected = choices.into_iter().flatten();
        for place in ids.get_mut(..parts.len())? {
            *place = selected.next()?;
        }
        Some(ids)
    }

    pub fn add_body(&mut self, gun: u16, parts: Parts, model: u16) -> Option<()> {
        if model == 0 || parts.is_empty()
            || self.bodies.iter().flatten().any(|row| row.gun == gun && row.parts == parts)
        {
            return None;
        }
        *self.bodies.iter_mut().find(|row| row.is_none())? = Some(Body { gun, parts, model });
        Some(())
    }

    /// Record only pairs that can select a prebuilt model. Ordinary painted
    /// guns still wear each part on its own socket.
    pub fn add_paint(&mut self, paint: u16, gun: u16) -> Option<()> {
        if self.bodies.iter().flatten().any(|row| row.gun == gun)
            && !self.paints.contains(&Some((paint, gun)))
        {
            *self.paints.iter_mut().find(|row| row.is_none())? = Some((paint, gun));
        }
        Some(())
    }

    /// Exact match, independent of the order the config cook gives us. An
    /// own paint replaces that model as a whole. Its optics and other
    /// accessories still need resolving against the paint's own record.
    pub fn body(&self, gun: u16, parts: impl IntoIterator<Item = u16>) -> Option<u16> {
        let host = self.paints.iter().map_while(|entry| *entry)
            .find_map(|(paint, base)| (paint == gun).then_some(base)).unwrap_or(gun);
        let mut selected = Parts::default();
        for part in parts {
            selected.insert(self.fit(host, part)?)?;
        }
        let body = self.bodies.iter().map_while(|entry| *entry)
            .find(|row| row.gun == host && row.parts == selected)?;
        Some(if host == gun { body.model } else { gun })
    }
}

#[cfg(test)]
pub fn stk2_and_rpd() -> Sets {
    let mut sets = Sets::NONE;
    for (gun, part, slot) in [(2296, 2682, 7), (2296, 2683, 8), (2296, 2685, 9), (2296, 2686, 10), (77, 2684, 9)] {
        sets.add_fit(gun, part, slot, 10000 + u32::from(part)).unwrap();
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_paint_covers_a_prebuilt_body_only_while_worn() {
        let mut sets = stk2_and_rpd();
        let mut parts = Parts::default();
        parts.insert(sets.fit(77, 2684).unwrap()).unwrap();
        sets.add_body(77, parts, 2300).unwrap();
        sets.add_paint(3315, 77).unwrap();
        assert_eq!(sets.body(77, [2684]), Some(2300));
        assert_eq!(sets.body(3315, [2684]), Some(3315));
        assert_eq!(sets.body(3315, [2682]), None);
        assert_eq!(sets.body(77, [2684]), Some(2300));
    }

    #[test]
    fn exact_combination_is_a_body_only_for_its_gun() {
        let mut sets = stk2_and_rpd();
        let mut parts = Parts::default();
        for part in [2682, 2685] {
            parts.insert(sets.fit(2296, part).unwrap()).unwrap();
        }
        sets.add_body(2296, parts, 2301).unwrap();
        assert_eq!(sets.body(2296, [2685, 2682]), Some(2301));
        assert_eq!(sets.body(2296, [2685, 2682, 2682]), None);
        assert_eq!(sets.body(2296, [2682]), None);
        assert_eq!(sets.body(77, [2682, 2685]), None);
        assert_eq!(sets.body(2296, [2682, 2685, 2686]), None);
    }
}
