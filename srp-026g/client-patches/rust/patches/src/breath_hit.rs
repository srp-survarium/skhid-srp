//! Patch 177: a hit that takes health breaks the victim's breath hold (the
//! owner, 2026-11-21: "when player gets hit they lose their breath holding";
//! docs/notes/breath-hit.md).
//!
//! - Any hit that took health past armour, of any type
//!   and by anyone: the rule patch 84 uses, for every hit type.
//! - The hold ends as running out of breath does: short breathing, and no new
//!   hold until it has passed.

#![forbid(unsafe_code)]

use crate::vostok::drug::AppliedHit;

/// A hit that took health.
pub fn on_hit(hit: &AppliedHit<'_>) {
    if let Some(breath) = hit.held_breath() {
        breath.spend();
    }
}
