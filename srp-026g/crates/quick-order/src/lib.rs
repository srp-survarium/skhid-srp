//! Which of a kit's quick places each of the six quick keys uses (`docs/notes/quick-slots.md`,
//! "Any place on any key"). srp keeps a kit's [`Order`] and gives it to the match; exe patch 256
//! reads it there and maps the player's own keys; the lobby movie draws the same keys (its
//! `QuickOrder.as` is this crate's rule, line for line). Pure Rust, no game bindings.
//!
//! A kit's quick places are its pockets that hold an item and its artefact containers, six at
//! most ([`Place`]); the worn oxygen tank has none (its own key, exe patch 252). The order names a
//! place for each key, or none. What the keys use is [`Order::keys`], a total rule over the places
//! a kit has now: a key keeps the place it names while the kit has it; every other place takes the
//! first key left free. So an item taken out or a container more never moves another place's key,
//! and the default order (no place named) is the game's own: the places in their order on keys 1
//! to 6.
#![cfg_attr(not(test), no_std)]

/// The quick keys: quick use 1 to 6 (input bits 14 to 19).
pub const KEYS: usize = 6;

/// One of the six quick keys, 0 (quick use 1) to 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(u8);

impl Key {
    pub const ALL: [Key; KEYS] = [Key(0), Key(1), Key(2), Key(3), Key(4), Key(5)];

    pub const fn parse(key: u8) -> Option<Key> {
        if (key as usize) < KEYS { Some(Key(key)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A pocket's or a container's number among its kind, 0 to 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Index(u8);

impl Index {
    pub const fn parse(index: u8) -> Option<Index> {
        if (index as usize) < KEYS { Some(Index(index)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A quick place of a kit.
///
/// In srp's kit and the lobby a pocket is the kit's pocket (profile slot 13 + its index); in the
/// match it is the match's pocket of that index: srp packs the pockets holding an item to the
/// first ones (`MatchKit::new`) and names them so ([`Order::pockets_moved`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Pocket(Index),
    /// The kit's artefact container of that index.
    Container(Index),
}

impl Place {
    /// Its code: 1 to 6 the pockets, 8 to 13 the containers (0 is no place).
    pub const fn code(self) -> u8 {
        match self {
            Place::Pocket(index) => 1 + index.0,
            Place::Container(index) => 8 + index.0,
        }
    }
}

/// What a key's code names: no place, a place, or none for a code past 13. 0 is no place; 7 was
/// the worn oxygen tank's until it lost its quick key (2026-12-09), so a saved order naming it
/// names no place on that key.
const fn named(code: u8) -> Option<Option<Place>> {
    match code {
        0 | 7 => Some(None),
        1..=6 => Some(Some(Place::Pocket(Index(code - 1)))),
        8..=13 => Some(Some(Place::Container(Index(code - 8)))),
        _ => None,
    }
}

/// The codes a key's entry takes: none, the 12 places and the tank's old code.
const CODES: u32 = 14;

/// The place each key names, none named twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order([Option<Place>; KEYS]);

impl Default for Order {
    fn default() -> Self {
        Order::DEFAULT
    }
}

impl Order {
    /// No place named: the game's own order.
    pub const DEFAULT: Order = Order([None; KEYS]);

    /// The order of `keys` (key 1 first); none when a place is named twice.
    pub fn new(keys: [Option<Place>; KEYS]) -> Option<Order> {
        let twice = (0..KEYS).any(|a| keys[a].is_some() && keys[a + 1..].contains(&keys[a]));
        (!twice).then_some(Order(keys))
    }

    pub fn get(&self, key: Key) -> Option<Place> {
        self.0[key.index()]
    }

    /// Its number: key `k`'s place code times 14^k, summed (0 the default, below 14^6). srp's
    /// rows and the lobby's request carry it.
    pub fn code(&self) -> u32 {
        self.0.iter().rev().fold(0, |code, place| code * CODES + u32::from(place.map_or(0, Place::code)))
    }

    /// The order a number is; none past 14^6 or for a place named twice.
    pub fn of_code(code: u32) -> Option<Order> {
        let mut rest = code;
        let mut keys = [None; KEYS];
        for key in &mut keys {
            *key = named((rest % CODES) as u8)?;
            rest /= CODES;
        }
        if rest != 0 {
            return None;
        }
        Order::new(keys)
    }

    /// The match's entry of it: three bytes, key `k`'s code in byte `k / 2`, the low nibble for
    /// an even key.
    pub fn nibbles(&self) -> [u8; 3] {
        let code = |key: usize| self.0[key].map_or(0, Place::code);
        core::array::from_fn(|byte| code(2 * byte) | code(2 * byte + 1) << 4)
    }

    /// The order three bytes of the match's entry are; none for a nibble that is no code (14,
    /// 15) or a place named twice.
    pub fn of_nibbles(bytes: [u8; 3]) -> Option<Order> {
        let mut keys = [None; KEYS];
        for (key, place) in keys.iter_mut().enumerate() {
            *place = named(bytes[key / 2] >> (4 * (key % 2)) & 0xF)?;
        }
        Order::new(keys)
    }

    /// The order with each pocket renamed by `moved` (srp's kit pocket to the match's, none for a
    /// pocket the match does not have): its key then names no place.
    pub fn pockets_moved(&self, moved: impl Fn(Index) -> Option<Index>) -> Order {
        Order(self.0.map(|place| match place {
            Some(Place::Pocket(index)) => moved(index).map(Place::Pocket),
            other => other,
        }))
    }

    /// What each key uses among `present`, the kit's quick places in the game's order (the
    /// pockets holding an item, then the containers; `None` for a place no order can name):
    /// the index in `present` of the key's place. A key keeps the place it names while `present`
    /// has it; each other entry of `present`, in its order, takes the first key no place has. Past
    /// six entries nothing.
    pub fn keys(&self, present: &[Option<Place>]) -> [Option<usize>; KEYS] {
        let present = &present[..present.len().min(KEYS)];
        let mut keys: [Option<usize>; KEYS] =
            self.0.map(|named| named.and_then(|named| present.iter().position(|&place| place == Some(named))));
        for at in 0..present.len() {
            if keys.contains(&Some(at)) {
                continue;
            }
            if let Some(free) = keys.iter_mut().find(|key| key.is_none()) {
                *free = Some(at);
            }
        }
        keys
    }

    /// The order after the player gives `present[at]` the key `key` (the lobby's pick): the keys
    /// as they are now ([`Self::keys`]), the place that had `key` taking `present[at]`'s. Each
    /// present place is then named, the rest none. A place no order can name, or `at` past
    /// `present`, changes nothing.
    pub fn picked(&self, present: &[Option<Place>], at: usize, key: Key) -> Order {
        let keys = self.keys(present);
        let Some(from) = keys.iter().position(|&key| key == Some(at)) else { return *self };
        let mut places = keys.map(|key| key.and_then(|at| present[at]));
        if present[at].is_none() {
            return *self;
        }
        places.swap(from, key.index());
        Order(places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pocket(n: u8) -> Option<Place> {
        Some(Place::Pocket(Index(n)))
    }
    fn container(n: u8) -> Option<Place> {
        Some(Place::Container(Index(n)))
    }

    #[test]
    fn the_default_is_the_games_order() {
        let present = [pocket(0), pocket(1), container(0)];
        assert_eq!(Order::DEFAULT.keys(&present), [Some(0), Some(1), Some(2), None, None, None]);
        assert_eq!(Order::DEFAULT.keys(&[]), [None; KEYS]);
    }

    #[test]
    fn a_named_place_keeps_its_key_and_the_others_take_the_first_free() {
        // container 0 on key 1, pocket 1 on key 5
        let order = Order::new([container(0), None, None, None, pocket(1), None]).unwrap();
        let present = [pocket(0), pocket(1), container(0)];
        assert_eq!(order.keys(&present), [Some(2), Some(0), None, None, Some(1), None]);
    }

    #[test]
    fn a_place_gone_leaves_its_key_free_and_moves_no_other() {
        let order = Order::new([pocket(0), pocket(1), container(0), container(1), None, None]).unwrap();
        // pocket 1's item taken out: key 2 empty, the containers keep 3 and 4
        let present = [pocket(0), container(0), container(1)];
        assert_eq!(order.keys(&present), [Some(0), None, Some(1), Some(2), None, None]);
        // a container more: it takes the first free key
        let present = [pocket(0), container(0), container(1), container(2)];
        assert_eq!(order.keys(&present), [Some(0), Some(3), Some(1), Some(2), None, None]);
        // the item back: key 2 again
        let present = [pocket(0), pocket(1), container(0), container(1)];
        assert_eq!(order.keys(&present), [Some(0), Some(1), Some(2), Some(3), None, None]);
    }

    #[test]
    fn an_unnameable_place_takes_a_free_key() {
        let order = Order::new([container(0), None, None, None, None, None]).unwrap();
        assert_eq!(order.keys(&[None, container(0)]), [Some(1), Some(0), None, None, None, None]);
        // past six: none
        let seven = [pocket(0), pocket(1), pocket(2), pocket(3), pocket(4), pocket(5), container(0)];
        assert_eq!(Order::DEFAULT.keys(&seven), [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)]);
    }

    #[test]
    fn a_pick_swaps_two_keys_and_names_every_place() {
        let present = [pocket(0), pocket(1), container(0)];
        // the container (key 3) onto key 1: the pocket there takes key 3
        let order = Order::DEFAULT.picked(&present, 2, Key(0));
        assert_eq!(order, Order::new([container(0), pocket(1), pocket(0), None, None, None]).unwrap());
        assert_eq!(order.keys(&present), [Some(2), Some(1), Some(0), None, None, None]);
        // a free key: pocket 1 onto key 6, key 2 left empty
        let order = order.picked(&present, 1, Key(5));
        assert_eq!(order.keys(&present), [Some(2), None, Some(0), None, None, Some(1)]);
        // its own key, an unnameable place or a place not present: nothing
        assert_eq!(order.picked(&present, 1, Key(5)), order);
        assert_eq!(order.picked(&[None], 0, Key(1)), order);
        assert_eq!(order.picked(&present, 9, Key(1)), order);
    }

    #[test]
    fn codes_and_nibbles_round_trip() {
        let order = Order::new([container(1), None, pocket(5), container(5), pocket(0), container(0)]).unwrap();
        assert_eq!(Order::of_code(order.code()), Some(order));
        assert_eq!(Order::of_nibbles(order.nibbles()), Some(order));
        assert_eq!(Order::DEFAULT.code(), 0);
        assert_eq!(Order::DEFAULT.nibbles(), [0; 3]);
        assert_eq!(Order::new([container(0), None, None, None, None, None]).unwrap().code(), 8);
        assert_eq!(Order::new([None, pocket(0), None, None, None, None]).unwrap().nibbles(), [0x10, 0, 0]);
        assert!(Order::of_code(14u32.pow(6)).is_none(), "past six keys");
        assert!(Order::of_nibbles([0x0E, 0, 0]).is_none(), "no place code");
        assert!(Order::of_nibbles([0x11, 0, 0]).is_none(), "a pocket twice");
        assert!(Order::new([pocket(0), pocket(0), None, None, None, None]).is_none());
    }

    /// Orders saved while the worn tank had a quick key (its code 7) read with that key free.
    #[test]
    fn the_tanks_old_code_names_no_place() {
        let kept = Order::new([None, pocket(0), None, None, None, container(0)]).unwrap();
        assert_eq!(Order::of_code(7 + 14 + 8 * 14u32.pow(5)), Some(kept));
        assert_eq!(Order::of_nibbles([0x17, 0, 0x80]), Some(kept));
        assert_eq!(Order::of_code(7), Some(Order::DEFAULT));
    }

    #[test]
    fn pockets_move_to_the_matchs() {
        let order = Order::new([pocket(3), pocket(1), container(0), None, None, None]).unwrap();
        // kit pockets 1 and 3 hold items: the match's 0 and 1
        let moved = order.pockets_moved(|index| match index.get() {
            1 => Index::parse(0),
            3 => Index::parse(1),
            _ => None,
        });
        assert_eq!(moved, Order::new([pocket(1), pocket(0), container(0), None, None, None]).unwrap());
        assert_eq!(order.pockets_moved(|_| None), Order::new([None, None, container(0), None, None, None]).unwrap());
    }
}
