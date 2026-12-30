//! Who is in the match: a place that comes and a place that leaves.
//!
//! A place's rows mean something only while the place is in the world's set
//! ([`World::places`](crate::World)). So that two worlds with the same places are the same
//! world, a place that is out has nothing: every row of it is empty, and no table all places
//! share holds a row of it. [`leave`] makes it so, part by part; [`come`] puts a place in with
//! empty rows, which the rules then fill from the match's setup (its kit, its parts) and from
//! what it left behind (the statistics' note).
//!
//! What is the roster's stays: a place's statistics, its score, its wait for a respawn and its
//! last spawns are of the place whether its player is in the match or not, and so are the
//! grenades and traps of its kits in the world's list. What names the place from outside the
//! players' parts (a use of a crate, a container or a trap, an artefact in its kit) is ended by
//! the rules that are told of the leave, as they are today.

use crate::anim::Trees;
use crate::column::Cell;
use crate::id::{Place, PlaceSet};
use crate::players::{head, items, rest};

/// A place comes into the match (`world_step`'s `comes`): it is in the set. Its rows are
/// empty, as [`leave`] or the match's start left them.
pub fn come(place: Place, places: &mut Cell<PlaceSet>) {
    let with = places.get().with(place);
    places.set(with);
}

/// A place leaves the match (`world_step`'s `leaves`, `Leaving::go`): it is out of the set,
/// and nothing of its player is left in the players' parts: no row of its head, its items,
/// its body or its tree, no battery in its hands, no medicine in use, no affect, hit or turn
/// sample. Other places' rows keep their order.
pub fn leave(
    place: Place,
    places: &mut Cell<PlaceSet>,
    heads: &mut head::State,
    items: &mut items::State,
    rest: &mut rest::State,
    trees: &mut Trees,
) {
    let without = places.get().without(place);
    places.set(without);
    heads.leave(place);
    items.clear(place);
    rest.leave(place);
    trees.forget(place);
}
