//! What a player carries: the 23 slots of a kit, what comes into them of what they own when a life begins, what goes back
//! when it ends, and what an ammo crate adds (0.26g `inventory`, 0x2FC5D0 to 0x2FE920, and `inventory_item`, 0x2FFC40 to
//! 0x2FFFE0).

use crate::ammo_crate::Offer;

/// How many slots there are.
pub const SLOTS: u8 = 23;

/// The slots of the two guns,
pub const GUNS: [u8; 2] = [7, 10];
/// of the rounds that they are loaded from,
pub const ROUNDS: [u8; 8] = [8, 9, 11, 12, 19, 20, 21, 22];
/// and what is worn. An oxygen tank is on the back.
const WORN: [u8; 7] = [BACK, 0, 1, 2, 4, 5, 6];
pub const BACK: u8 = 3;
pub const POCKETS: [u8; 6] = [FIRST_POCKET, 14, 15, 16, 17, 18];
const FIRST_POCKET: u8 = 13;
const PAST_POCKETS: u8 = 19;

/// The pockets and then what is worn.
pub fn usable() -> impl Iterator<Item = u8> {
    POCKETS.into_iter().chain(WORN)
}

/// What is worn, in its order.
pub fn worn() -> impl Iterator<Item = u8> {
    WORN.into_iter()
}

/// How a thing is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// It is only carried or worn.
    Never,
    /// Its key does what it does.
    AtOnce,
    /// Its key takes it in the hands.
    InHand,
}

impl Use {
    /// As the game numbers them.
    pub fn parse(kind: u32) -> Option<Use> {
        match kind {
            0 => Some(Use::Never),
            1 => Some(Use::AtOnce),
            2 => Some(Use::InHand),
            _ => None,
        }
    }
}

/// How good a thing is that is no stack, 0 to 1, of what its owner's account counts: millionths.
pub fn condition(millionths: u32) -> f32 {
    millionths as f32 * 1e-6
}

/// The millionths of a condition.
pub fn millionths(condition: f32) -> u32 {
    (condition * 1e6 + 0.5) as u32
}

/// The condition of a thing that wears by so much.
pub fn worn_by(condition: f32, wear: f32) -> f32 {
    condition - if wear > condition { condition } else { wear }
}

/// How many more of a kind come to who has some of the as many that they want, from what they own. Whoever has more than they
/// want gets all that there are: the game's difference wraps around.
pub fn more(wanted: u16, have: u32, owned: u32) -> u32 {
    u32::from(wanted).wrapping_sub(have).min(owned)
}

/// What a gun has in it, and the slot that it is loaded from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub from: u32,
    pub rounds: u8,
}

/// How many rounds of a slot's a player has: those in it and those in the first of their guns that is loaded from it.
pub fn with_the_gun(slot: u8, left: u16, guns: [Option<Loaded>; 2]) -> u32 {
    let gun = guns.into_iter().flatten().find(|gun| gun.from == u32::from(slot));
    u32::from(left) + gun.map_or(0, |gun| u32::from(gun.rounds))
}

/// What a crate finds of one kind of things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// Whether there are fewer than its carrier wants,
    pub lacks: bool,
    /// and whether they own any more.
    pub owned: bool,
}

/// What a crate has for who carries these.
pub fn offer(needs: impl IntoIterator<Item = Need>) -> Offer {
    let mut offer = Offer::Full;
    for need in needs {
        match need {
            Need { lacks: true, owned: true } => return Offer::Supplies,
            Need { lacks: true, owned: false } => offer = Offer::NothingLeft,
            Need { lacks: false, .. } => {}
        }
    }
    offer
}

/// What so many of each, so heavy a piece, weigh together, kg, in their order.
pub fn weight(things: impl IntoIterator<Item = (u16, f32)>) -> f32 {
    things.into_iter().fold(0.0, |all, (count, each)| f32::from(count) * each + all)
}

/// How many artefacts a player can wear whose kit has room for so many, from a pocket on.
pub fn artefact_slots(first: u8, room: f32) -> u8 {
    (room as u8).min(PAST_POCKETS - first)
}

/// The slots where a player's artefacts are, one after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtefactSlots {
    pub first: u8,
    pub count: u8,
}

impl ArtefactSlots {
    pub fn slots(self) -> impl DoubleEndedIterator<Item = u8> {
        self.first..self.first + self.count
    }

    /// Where the next artefact goes, by which of them are empty.
    pub fn place(self, is_empty: impl Fn(u8) -> bool) -> Place {
        match self.slots().find(|&slot| is_empty(slot)) {
            Some(slot) => Place::Empty(slot),
            None => Place::AfterAll,
        }
    }
}

/// Where an artefact goes that a player takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Empty(u8),
    /// All slots are taken: the first artefact goes, the others move up and the new one is the last.
    AfterAll,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_has_one_place() {
        let mut slots: Vec<u8> = usable().chain(GUNS).chain(ROUNDS).collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..SLOTS).collect::<Vec<_>>());
        assert_eq!(usable().take(8).collect::<Vec<_>>(), [13, 14, 15, 16, 17, 18, 3, 0]);
    }

    #[test]
    fn a_condition_goes_there_and_back() {
        for millionths_of_it in [0, 1, 7, 499_999, 500_000, 999_999, 1_000_000] {
            assert_eq!(millionths(condition(millionths_of_it)), millionths_of_it);
        }
    }

    #[test]
    fn nothing_is_worn_below_nothing() {
        assert_eq!(worn_by(0.5, 0.125), 0.375);
        assert_eq!(worn_by(0.125, 0.5), 0.0);
        assert_eq!(worn_by(0.0, 0.0), 0.0);
    }

    #[test]
    fn a_stack_is_filled_from_what_is_owned() {
        assert_eq!(more(90, 30, 1000), 60);
        assert_eq!(more(90, 30, 10), 10);
        assert_eq!(more(90, 90, 10), 0);
        assert_eq!(more(90, 91, 10), 10);
    }

    #[test]
    fn a_guns_rounds_are_its_slots_too() {
        let guns = [Some(Loaded { from: 8, rounds: 31 }), Some(Loaded { from: 11, rounds: 5 })];
        assert_eq!(with_the_gun(8, 60, guns), 91);
        assert_eq!(with_the_gun(11, 0, guns), 5);
        assert_eq!(with_the_gun(9, 60, guns), 60);
        assert_eq!(with_the_gun(8, 60, [None, None]), 60);
        // Two guns that share a stack: the first's alone.
        assert_eq!(with_the_gun(8, 1, [guns[0], Some(Loaded { from: 8, rounds: 7 })]), 32);
    }

    #[test]
    fn a_crate_has_something_for_one_need_that_it_can_fill() {
        let need = |lacks, owned| Need { lacks, owned };
        assert_eq!(offer([]), Offer::Full);
        assert_eq!(offer([need(false, true), need(false, false)]), Offer::Full);
        assert_eq!(offer([need(true, false), need(false, true)]), Offer::NothingLeft);
        assert_eq!(offer([need(true, false), need(true, true)]), Offer::Supplies);
    }

    #[test]
    fn artefacts_have_the_pockets_that_are_left() {
        assert_eq!(artefact_slots(16, 2.0), 2);
        assert_eq!(artefact_slots(16, 2.9), 2);
        assert_eq!(artefact_slots(17, 5.0), 2);
        assert_eq!(artefact_slots(13, 0.0), 0);
    }

    #[test]
    fn a_new_artefact_takes_an_empty_slot_or_the_first_ones() {
        let slots = ArtefactSlots { first: 16, count: 3 };
        assert_eq!(slots.place(|slot| slot > 16), Place::Empty(17));
        assert_eq!(slots.place(|_| false), Place::AfterAll);
    }
}
