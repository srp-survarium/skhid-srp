//! The active players held by a world during a read-only hook.

use super::{Thread, medical::Player, types::Place};
use crate::raw;

/// A world's places as core_active_player (0x2D0AB0) reads them: the places' vector and the bit of
/// each place in the world.
#[derive(Clone, Copy)]
struct Places {
    first: raw::CorePlace,
    count: usize,
    active: u32,
}

/// A world's active roster: the players core_active_player gives, read where they lie and
/// borrowed for a read-only scan on the hook's thread. The places own their players; game
/// code which can replace or release a place must run outside the scan. Bullet workers
/// finish before the world changes its roster. A new scan reads the current kit and mask.
#[derive(Clone, Copy)]
pub(super) struct Roster<'t> {
    pub(super) thread: &'t Thread,
    /// None without a world core (a lobby's player).
    places: Option<Places>,
}

impl<'t> Roster<'t> {
    pub(super) fn of(thread: &'t Thread, core: Option<raw::CoreWorld>) -> Self {
        // SAFETY: a live world core's places vector and the bits of its places in the world.
        let places = core.and_then(|core| unsafe {
            let (first, end) = (core.places()?, core.places_end()?);
            Some(Places { first, count: end.index_from(first)?, active: *core.active_places() })
        });
        Self { thread, places }
    }

    /// Its players in place order, each as core_active_player gives the place's (places 0..20 as
    /// the roster asked them one by one): none past the places' vector, for a place not in the
    /// world (its bit clear: a departed one), or without a player of its kit.
    pub(super) fn iter(self) -> impl Iterator<Item = Player<'t>> {
        self.indexed().map(|(_, player)| player)
    }

    /// Keep the vector index, including holes, when building a candidate set.
    pub(super) fn indexed(self) -> impl Iterator<Item = (srp_validate::Place, Player<'t>)> {
        let (first, count, active) = self.places.map_or((None, 0, 0), |places| (Some(places.first), places.count, places.active));
        (0..count.min(Place::COUNT)).filter(move |&place| active & (1 << place) != 0).filter_map(move |place| {
            // SAFETY: a place below the vector's end: its kit and that kit's player, the array
            // core_active_player indexes by it.
            let at = unsafe {
                let entry = first?.at(place);
                entry.kits().at(usize::from(*entry.kit())).player()?
            };
            Some((srp_validate::Place::new(place as u8)?, Player::new(self.thread, at)))
        })
    }

    /// Only narrow the live mask. Never infer a live player from an earlier scan.
    pub(super) fn restricted(mut self, candidates: srp_validate::Places) -> Self {
        if let Some(places) = self.places.as_mut() {
            places.active &= candidates.bits();
        }
        self
    }
}
