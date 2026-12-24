//! A hit on its way to a part of a player's body (patch 491, `body::hit`): its damage is what the
//! victim's invulnerability leaves, and goes next to the part's armour. Every game runs it for
//! every hit of every player in its simulation, so what is decided there is decided alike
//! everywhere (patch 108, docs/notes/hand-kill.md). Every field is fields_026g.tsv's.

use game_core::hit::HitKind;

use super::hook::Thread;
use super::types::Place;
use super::world::read;
use crate::raw;

/// The hit, before armour.
pub struct DealingHit<'t> {
    hit: raw::HitInfo,
    victim: raw::Player,
    damage: f32,
    thread: &'t Thread,
}

/// Who dealt it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dealer {
    /// A damage zone.
    Nobody,
    /// The victim (a fall, their own grenade).
    Themselves,
    /// Another player.
    Player(Place),
}

impl<'t> DealingHit<'t> {
    /// # Safety
    /// `hit` is a live record of a hit on `victim`, a live player, on the thread that deals it.
    pub(super) unsafe fn new(thread: &'t Thread, hit: raw::HitInfo, victim: raw::Player, damage: f32) -> DealingHit<'t> {
        DealingHit { hit, victim, damage, thread }
    }

    pub fn kind(&self) -> Option<HitKind> {
        // SAFETY: `new`'s contract.
        HitKind::at(unsafe { read(self.hit.kind()) })
    }

    /// Who dealt it: the hit's attacker (+44h, the place kill credit and the kill feed name; 0FFh,
    /// nobody, is past the places).
    pub fn dealer(&self) -> Dealer {
        // SAFETY: as `kind`.
        let (attacker, own) = unsafe { (read(self.hit.attacker()), read(self.victim.place())) };
        match Place::new(u32::from(attacker)) {
            _ if attacker == own => Dealer::Themselves,
            Some(place) => Dealer::Player(place),
            None => Dealer::Nobody,
        }
    }

    /// The other player who dealt it, at his place.
    pub fn attacker(&self) -> Option<Place> {
        match self.dealer() {
            Dealer::Player(place) => Some(place),
            Dealer::Nobody | Dealer::Themselves => None,
        }
    }

    /// What it came from: a grenade's stack, a trap's set, a gun.
    pub(super) fn item(&self) -> Option<raw::Item> {
        // SAFETY: as `kind`.
        unsafe { self.hit.item() }
    }

    /// The player it hits.
    pub(super) fn victim(&self) -> raw::Player {
        self.victim
    }

    pub(super) fn thread(&self) -> &'t Thread {
        self.thread
    }

    /// The damage the part's armour and pools would be dealt from here.
    pub fn damage(&self) -> f32 {
        self.damage
    }

    pub fn set_damage(&mut self, damage: f32) {
        self.damage = damage;
    }
}
