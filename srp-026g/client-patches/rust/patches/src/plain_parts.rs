//! Patch 497: a character's part with nothing to bake is not asked to be baked.
//!
//! bake_decals (0x129830) asks for a camouflage bake (class 108) of every part whose item has
//! `camo_available` or `decal_available`, worn plain too: the surface's own camouflage
//! (`<diffuse>_camo`, `_camo_nmap`, `_camo_smap`) is then the bake's one layer. The STK2 outfits,
//! the exoskeleton bodies, the premium looks and some others have none of the three. Each such
//! part, for each character made, was five queries that could only fail, its textures loaded for
//! them, and "cook of '' [quid N][class 108] failed" in the console (8577 in the owner's hundred
//! logs of 2026-12-12..22); the character waited for them and was then drawn with the part's own
//! textures, as it is without.
//!
//! What is asked for is as before: a part with a decal or a camouflage, one whose surface has any
//! of its own three, one whose surface or game data cannot be read here. The look only.

#![forbid(unsafe_code)]

use crate::bake_cache::{self, OwnLayer};
use crate::vostok::baker::{Part, TextureKind};
use crate::vostok::{Context, Flow, PlainPartsOnPartExit};

/// The types a camouflage layer has: the fresnel's bake takes none (0x12E0EA).
const CAMOUFLAGE: [TextureKind; 3] = [TextureKind::D, TextureKind::N, TextureKind::S];

/// `bake.part`: bake_decals at one part of the model.
pub fn on_part(ctx: &mut Context<'_>) -> Flow<PlainPartsOnPartExit> {
    let Some(Part::Plain { diffuse: Some(diffuse) }) = Part::at(ctx) else { return Flow::Continue };
    let own = CAMOUFLAGE.map(|kind| bake_cache::own_layer(ctx.thread(), diffuse.to_bytes(), kind));
    if nothing_to_bake(own) { Flow::Exit(PlainPartsOnPartExit::Next) } else { Flow::Continue }
}

/// Whether a plain part's surface is known to have no camouflage of its own.
fn nothing_to_bake(own: [OwnLayer; 3]) -> bool {
    own.iter().all(|&layer| layer == OwnLayer::NotInGameData)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_left_out_only_when_all_three_are_known_not_to_be_there() {
        use OwnLayer::{InGameData, NotInGameData, NotKnown};
        assert!(nothing_to_bake([NotInGameData; 3]));
        for other in [InGameData, NotKnown] {
            for at in 0..3 {
                let mut own = [NotInGameData; 3];
                own[at] = other;
                assert!(!nothing_to_bake(own));
            }
        }
    }
}
