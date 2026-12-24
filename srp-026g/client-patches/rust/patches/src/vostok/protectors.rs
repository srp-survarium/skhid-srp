//! Who takes a part of the damage off a part of a player's body: each part keeps a list of them, in the order they came, and
//! asks each about each hit.

use core::iter::successors;

use super::world::read;
use crate::raw;

/// A player's part of the body by its name.
///
/// # Safety
/// `player` is a live player, `name` a terminated text.
pub(super) unsafe fn part(player: raw::Player, name: *const u8) -> raw::MedicalPool {
    // SAFETY: the caller's; a player in a world has a body.
    let found = unsafe {
        let body = player.damage_model().expect("protectors: a player's body");
        raw::engine_find_pool(Some(body.pools()), &name)
    };
    found.expect("protectors: a part of the body by its name")
}

/// One that protects no part protects this one.
///
/// # Safety
/// Both are live, on the thread that changes the player.
pub(super) unsafe fn join(part: raw::MedicalPool, protector: raw::DamageProtector) {
    // SAFETY: the caller's; a list's links lead to live protectors: who frees one takes it out first.
    unsafe {
        let list = part.protectors();
        protector.set_next(None);
        list.count().write(read(list.count()).wrapping_add(1));
        match list.first() {
            Some(_) => list.last().expect("protectors: a list's last").set_next(Some(protector)),
            None => list.set_first(Some(protector)),
        }
        list.set_last(Some(protector));
    }
}

/// It protects this part no more, if it did.
///
/// # Safety
/// As `join`.
pub(super) unsafe fn leave(part: raw::MedicalPool, protector: raw::DamageProtector) {
    // SAFETY: as `join`.
    unsafe {
        let list = part.protectors();
        let mut before = None;
        for one in successors(list.first(), |one| one.next()) {
            if one != protector {
                before = Some(one);
                continue;
            }
            let after = one.next();
            list.count().write(read(list.count()).wrapping_sub(1));
            match before {
                Some(before) => before.set_next(after),
                None => list.set_first(after),
            }
            if after.is_none() {
                list.set_last(before);
            }
            return;
        }
    }
}
