//! A permitted range build, in the same slot order the inventory cook will see.
#![forbid(unsafe_code)]

use range_desk::Build;
use weapon_modules::{DictId, Look, Side, Wanted};

use crate::attachments::assembly::{Plan, from_named};
use crate::vostok::attachments::{self, Named};
use crate::vostok::Thread;

/// Construct the same names that the stock weapon cook reads out of the config, including
/// the kit's slot order for body parts. Never accept asset paths from the movie.
fn named(build: Build, parts: crate::part_sets::Parts) -> Option<Named> {
    let gun = DictId::new(build.gun.get())?;
    let look = crate::vostok::part_sets::with(|sets| {
        let mut chosen = [None; 7]; // slots 7 to 13
        for fit in sets.fits(gun.get()).filter(|&f| parts.has(f)) {
            *chosen.get_mut(usize::from(fit.slot.checked_sub(7)?))? = DictId::new(fit.part);
        }
        Look::of(chosen.into_iter().flatten())
    })?;
    let second_sight = match build.second_sight {
        Some((sight, side)) => Some((DictId::new(sight.get())?, match side {
            range_desk::Side::Left => Side::Left,
            range_desk::Side::Right => Side::Right,
        })),
        None => None,
    };
    Some(Named {
        gun,
        wanted: Wanted {
            scope: build.scope.and_then(|id| DictId::new(id.get())),
            muzzle: build.muzzle.and_then(|id| DictId::new(id.get())),
            grip: build.grip.and_then(|id| DictId::new(id.get())),
            second_sight,
            look,
        },
    })
}

pub fn plan(thread: &Thread, build: Build) -> Option<Plan> {
    let desk = super::dressed(&build)?;
    if !crate::range_bench::can_preview(thread, &build, desk.parts) { return None; }
    let chosen = named(build, desk.parts)?;
    // Rotating ammunition displays belong to the native weapon object.
    if attachments::live_ammo_count(chosen.gun) != 0 { return None; }
    from_named(thread, chosen)
}
