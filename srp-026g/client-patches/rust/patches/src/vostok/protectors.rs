//! Who takes a part of the damage off a part of a player's body: each part keeps a list of them, in the order they came, and
//! asks each about each hit.

use core::iter::successors;

use super::medical::name_equal;
use super::world::read;
use crate::raw;

/// What a thing in use protects: as many as it says, one after another.
///
/// # Safety
/// `first` begins `count` live ones, which outlive what is made of this.
pub(super) unsafe fn each(first: Option<raw::MedicalProtection>, count: u8) -> impl Iterator<Item = raw::MedicalProtection> {
    // SAFETY: the caller's.
    first.into_iter().flat_map(move |first| (0..usize::from(count)).map(move |at| unsafe { first.at(at) }))
}

/// The one of them that is against this hit: of its part of the body and its kind.
///
/// # Safety
/// All are live, their names terminated texts.
pub(super) unsafe fn against(
    mut each: impl Iterator<Item = raw::MedicalProtection>,
    hit: raw::MedicalHit,
) -> Option<raw::MedicalProtection> {
    // SAFETY: the caller's.
    each.find(|one| unsafe { read(one.hit_kind()) == read(hit.kind()) && name_equal(one.name(), hit.name()) })
}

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
