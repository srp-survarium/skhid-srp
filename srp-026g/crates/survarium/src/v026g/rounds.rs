//! Rounds: the ammunition a kit may load (`docs/notes/ammo.md`; the owner, 2026-12-17: "no need
//! for ammo to be bought at all, you always have enough, it doesn't cost anything, the only way
//! ammo matters is which one you choose").
//!
//! Every round is every account's, full and free (`session::v026g::rounds`): no shop sells one
//! ([`super::prices`]), no drop gives one ([`super::drops`]), and the twists deal them
//! ([`super::roulette`]).

use super::dictionary::Item;
use super::item_params::item_params;
use super::prices;

/// Whether `dict_id` is ammunition (its config's kind): a round, or one no longer in the game.
pub fn is_ammo(dict_id: u16) -> bool {
    item_params(dict_id).is_some_and(|params| params.kind == "ammo")
}

/// Whether `item` is a round: an ammunition stack of the game data that a shop could sell (not
/// `not_sold`), as every one a shop sold before 2026-12-17 was.
pub fn is_round(item: &Item) -> bool {
    is_ammo(item.dict_id) && item.is_stack && !prices::is_not_sold(item)
}
