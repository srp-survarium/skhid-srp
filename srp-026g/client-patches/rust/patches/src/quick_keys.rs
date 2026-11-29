//! Patch 256: any quick place on any quick key (the rules: docs/notes/quick-slots.md, "Any place
//! on any key"; client_patch.md section 3.121).
//!
//! srp gives every game the kits' orders in its block after the options (entry 9, three bytes a
//! kit, `quick_order::Order::of_nibbles`). The local game alone uses them, for its own player
//! (the hud's, the network client's local one; a replay's recorder):
//!
//! - at the input builder's end, before every other patch there, the six quick keys' bits
//!   (14..19, a key's whatever its state) become the bits of the walk ordinals of their places
//!   (`Order::keys` over the game's walk now): the input carries the game's own ordinals, so
//!   process_quick_slots, every other game, the server and a replay play it as they always did,
//!   and patches 252, 149 and 78 add and read ordinals as before. A key with no place: no bit;
//! - the hud's cell n is drawn from the place on key n (its item, patch 77's activity), an empty
//!   cell for a key with no place while a later key has one, and the loop ends after the last.
//!
//! No order for the player (no entry: an older server's options, a kit with the default order)
//! is the game's own: every key its ordinal. Nothing a match computes changes.

#![forbid(unsafe_code)]

use artefact_carry::carry::QuickSlot;
use quick_order::{KEYS, Key, Order};

use crate::vostok::log::{self, Piece::*};
use crate::vostok::parse::Reader;
use crate::vostok::quick_keys::{self as native, Drawn, Holder};
use crate::vostok::{ActionMask, Context, Flow, InputHandler, Lock, NoExit, OptionsRead, QuickKeysOnCellExit, Thread};

/// srp's block after the options: its magic, then `{u8 tag, u8 len, bytes}`.
const SRPX: [u8; 4] = *b"SRPX";
/// The quick keys' entry (the server's `SRPX_QUICK_KEYS`).
const TAG_QUICK_KEYS: u8 = 9;
/// The kits a place has.
const KITS: usize = 3;
/// A place's bytes of the entry: three a kit.
const PLACE_BYTES: usize = 3 * KITS;
/// The places a match has at most.
const PLACES: usize = 20;

/// Each place's kits' orders, the match or replay shown's (none: the game's own order).
type Orders = [[Order; KITS]; PLACES];

static ORDERS: Lock<Option<Orders>> = Lock::new(None);

/// The quick keys' entry of srp's block, parsed: none when there is no entry or it is no entry
/// srp sends (another length than a place's bytes a place, past 20 places, a nibble no place's,
/// a place twice in a kit); an entry of another tag is stepped over, a cut one ends the block.
pub fn orders_in(mut rest: Reader<'_>) -> Option<Orders> {
    if rest.array::<4>() != Some(SRPX) {
        return None;
    }
    let mut entry = None;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(bytes) = rest.take(usize::from(len)) else { break };
        if tag == TAG_QUICK_KEYS {
            entry = Some(bytes);
        }
    }
    let entry = entry?;
    if entry.len() % PLACE_BYTES != 0 || entry.len() / PLACE_BYTES > PLACES {
        return None;
    }
    let mut orders = [[Order::DEFAULT; KITS]; PLACES];
    for (place, bytes) in orders.iter_mut().zip(entry.chunks_exact(PLACE_BYTES)) {
        for (kit, nibbles) in place.iter_mut().zip(bytes.chunks_exact(3)) {
            *kit = Order::of_nibbles([nibbles[0], nibbles[1], nibbles[2]])?;
        }
    }
    Some(orders)
}

fn options_read(thread: &Thread, read: Option<OptionsRead<'_>>) -> Flow<NoExit> {
    let orders = read.and_then(|read| {
        let orders = orders_in(read.rest());
        if orders.is_none() && has_entry(read.rest()) {
            log::line(&[Text("quick keys: the options' entry is none srp sends; the game's own order")]);
        }
        orders
    });
    ORDERS.with(thread, |known| *known = orders);
    Flow::Continue
}

/// Whether srp's block has the quick keys' entry at all.
fn has_entry(mut rest: Reader<'_>) -> bool {
    if rest.array::<4>() != Some(SRPX) {
        return false;
    }
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        if tag == TAG_QUICK_KEYS {
            return true;
        }
        if rest.take(usize::from(len)).is_none() {
            break;
        }
    }
    false
}

/// process_static_match_info after its deserialize (0x27B92D).
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_static_info(ctx))
}

/// A replay's chunk 1 after its deserialize (0x1F0971).
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx.thread(), OptionsRead::at_replay(ctx))
}

/// game_world::on_deactivate (0x1F9520): the match's or the replay's scene is left, its orders too.
pub fn on_world_left(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ORDERS.with(ctx.thread(), |known| *known = None);
    Flow::Continue
}

/// What each key uses now for `holder`: a walk ordinal; the game's own (key n ordinal n, while
/// the walk has it) without an order.
fn keys(thread: &Thread, holder: &Holder) -> [Option<QuickSlot>; KEYS] {
    let order = ORDERS.with(thread, |known| {
        known.as_ref().and_then(|orders| orders.get(usize::from(holder.place))?.get(usize::from(holder.kit)).copied())
    });
    order
        .unwrap_or(Order::DEFAULT)
        .keys(holder.walk.present())
        .map(|ordinal| ordinal.and_then(|ordinal| QuickSlot::parse(ordinal as u8)))
}

/// The hud's cell of the walk ordinal `ordinal` for the input's local player: the quick key that
/// uses it now (the hud's cell n is key n's place). None for a place no key has.
pub fn cell_of(thread: &Thread, handler: &InputHandler<'_>, ordinal: QuickSlot) -> Option<QuickSlot> {
    let holder = native::input_holder(handler)?;
    let key = keys(thread, &holder).iter().position(|&used| used == Some(ordinal))?;
    QuickSlot::parse(key as u8)
}

/// The quick-use bits a key mask `pressed` (bits 14..19, key 1 first) makes with `keys`: each
/// pressed key's place's ordinal; none for a key with no place.
fn mapped(pressed: ActionMask, keys: &[Option<QuickSlot>; KEYS]) -> ActionMask {
    Key::ALL
        .into_iter()
        .filter_map(|key| QuickSlot::parse(key.get()))
        .filter(|&key| pressed.intersection(ActionMask::quick_use(key)) != ActionMask::NONE)
        .filter_map(|key| keys[usize::from(key.get())])
        .fold(ActionMask::NONE, |bits, ordinal| bits.union(ActionMask::quick_use(ordinal)))
}

/// The input builder's end (process_first_person_mode's epilogue, its early exit too), first.
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(mut handler) = InputHandler::at_builder_end(ctx) else { return Flow::Continue };
    let actions = handler.actions();
    let pressed = actions.intersection(ActionMask::QUICK_USE);
    if pressed == ActionMask::NONE {
        return Flow::Continue;
    }
    let Some(holder) = native::input_holder(&handler) else { return Flow::Continue };
    let bits = mapped(pressed, &keys(ctx.thread(), &holder));
    handler.set_actions(actions.without(ActionMask::QUICK_USE).union(bits));
    Flow::Continue
}

/// What hud cell `cell` shows with `keys`: its key's place; empty while a later key has one;
/// else the end of the loop.
fn drawn(cell: QuickSlot, keys: &[Option<QuickSlot>; KEYS]) -> Drawn {
    let at = usize::from(cell.get());
    match keys[at] {
        Some(ordinal) => Drawn::Ordinal(ordinal),
        None if keys[at + 1..].iter().any(Option::is_some) => Drawn::Empty,
        None => Drawn::End,
    }
}

/// update_local_player_state's cell (quick_slots.activity, 0x23B7A0), before patch 77: EAX the
/// walk's slot for this cell's ordinal, 17h past the walk (quick_keys_026g.asm).
pub fn on_cell(ctx: &mut Context<'_>) -> Flow<QuickKeysOnCellExit> {
    let Some(cell) = native::hud_cell(ctx) else {
        // Not the site's objects: the game's own test of the walk's end.
        return match native::walk_ended(ctx) {
            true => Flow::Exit(QuickKeysOnCellExit::End),
            false => Flow::Continue,
        };
    };
    let shown = drawn(cell.cell, &keys(ctx.thread(), &cell.holder));
    match (native::draw_cell(ctx, cell.cell, shown), shown) {
        (true, _) => Flow::Continue,
        (false, Drawn::End) => Flow::Exit(QuickKeysOnCellExit::End),
        (false, _) => Flow::Exit(QuickKeysOnCellExit::Next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::quick_keys::Walk;
    use quick_order::{Index, Place};

    fn slot(n: u8) -> QuickSlot {
        QuickSlot::parse(n).unwrap()
    }
    fn pocket(n: u8) -> Option<Place> {
        Some(Place::Pocket(Index::parse(n).unwrap()))
    }
    fn container(n: u8) -> Option<Place> {
        Some(Place::Container(Index::parse(n).unwrap()))
    }

    #[test]
    fn the_entry_is_each_places_kits() {
        let tank_first = Order::new([Some(Place::Tank), None, None, None, None, None]).unwrap();
        let mut block = b"SRPX\x05\x02\x01\x00\x09\x12".to_vec();
        block.extend([0, 0, 0, 0x07, 0, 0, 0, 0, 0]); // place 0: kit 1 the tank on key 1
        block.extend([0; 9]);
        let orders = orders_in(Reader::new(&block)).unwrap();
        assert_eq!(orders[0], [Order::DEFAULT, tank_first, Order::DEFAULT]);
        assert_eq!(orders[1], [Order::DEFAULT; KITS]);
        assert!(orders_in(Reader::new(b"SRPX\x05\x01\x01")).is_none(), "no entry");
        assert!(orders_in(Reader::new(b"SRPX\x09\x03\x0E\x00\x00")).is_none(), "a nibble no place's");
        assert!(orders_in(Reader::new(b"SRPX\x09\x09\x11\x00\x00\x00\x00\x00\x00\x00\x00")).is_none(), "a pocket twice");
        assert!(has_entry(Reader::new(b"SRPX\x09\x03\x0E\x00\x00")));
    }

    #[test]
    fn a_key_presses_its_places_ordinal() {
        // the walk: pockets 0 and 1, the tank, container 0; the tank on key 1, the pockets after it
        let order = Order::new([Some(Place::Tank), pocket(0), pocket(1), None, None, None]).unwrap();
        let walk = Walk::of_places(&[pocket(0), pocket(1), Some(Place::Tank), container(0)]);
        let keys = order.keys(walk.present()).map(|at| at.and_then(|at| QuickSlot::parse(at as u8)));
        let key = |n: u8| ActionMask::quick_use(slot(n));
        assert_eq!(mapped(key(0), &keys), key(2), "key 1: the tank's ordinal 2");
        assert_eq!(mapped(key(1).union(key(3)), &keys), key(0).union(key(3)), "key 4: the container, first free");
        assert_eq!(mapped(key(5), &keys), ActionMask::NONE, "key 6: no place");
    }

    #[test]
    fn a_cell_is_its_keys_place_and_the_loop_ends_after_the_last() {
        let keys = [Some(slot(2)), None, Some(slot(0)), None, None, None];
        assert_eq!(drawn(slot(0), &keys), Drawn::Ordinal(slot(2)));
        assert_eq!(drawn(slot(1), &keys), Drawn::Empty);
        assert_eq!(drawn(slot(2), &keys), Drawn::Ordinal(slot(0)));
        assert_eq!(drawn(slot(3), &keys), Drawn::End);
        // the game's own order: the walk's cells, then the end
        let own = [Some(slot(0)), Some(slot(1)), None, None, None, None];
        assert_eq!(drawn(slot(1), &own), Drawn::Ordinal(slot(1)));
        assert_eq!(drawn(slot(2), &own), Drawn::End);
    }
}
