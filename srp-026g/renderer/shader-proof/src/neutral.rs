// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether a neutral texture and number do the same as a program without that texture (shaders.md, 2.3), to the bit.
//! Both programs are shipped ones, run in the interpreter, so nothing but the claim is tried.

use std::collections::BTreeMap;

use anyhow::Result;
use game_files::material::{Amount, Surface};
use shaders::surface::{Neutral, Slot};

use crate::pixels::{Inputs, Set, outputs};
use crate::random::Random;
use crate::shipped::{EMISSION, Library, MATERIALS};

/// The surface with one texture whose numbers let it do nothing, and the same surface without it. `None` where it has
/// none.
type Pair = fn(&Surface<'static>) -> Option<(Surface<'static>, Surface<'static>)>;

/// What is made neutral, by which texel, and in which shipped program.
const CLAIMS: [(Slot, Neutral, &str, Pair); 7] = [
    (Slot::Base, Neutral::White, MATERIALS, |surface| {
        surface.base.texture.as_ref()?;
        let mut without = surface.clone();
        without.base.texture = None;
        Some((surface.clone(), without))
    }),
    (Slot::Roughness, Neutral::Black, MATERIALS, |surface| {
        let (mut with, mut without) = (surface.clone(), surface.clone());
        let Amount::Mapped(map) = &mut with.roughness else {
            return None;
        };
        map.to = map.from;
        without.roughness = Amount::Same(map.from);
        Some((with, without))
    }),
    (Slot::Fresnel, Neutral::Black, MATERIALS, |surface| {
        let (mut with, mut without) = (surface.clone(), surface.clone());
        let Amount::Mapped(map) = &mut with.fresnel else {
            return None;
        };
        map.to = map.from;
        without.fresnel = Amount::Same(map.from);
        Some((with, without))
    }),
    (Slot::Specular, Neutral::Black, MATERIALS, |surface| {
        let (mut with, mut without) = (surface.clone(), surface.clone());
        let map = with.specular_map.as_mut()?;
        (map.from, map.to) = (1.0, 1.0);
        without.specular_map = None;
        Some((with, without))
    }),
    (Slot::DetailNormal, Neutral::Half, MATERIALS, |surface| {
        let (mut with, mut without) = (surface.clone(), surface.clone());
        with.normal.as_ref()?;
        with.detail_normal.as_mut()?.scale = 0.0;
        without.detail_normal = None;
        Some((with, without))
    }),
    (Slot::Translucency, Neutral::Black, MATERIALS, |surface| {
        surface.translucency.as_ref()?;
        let mut without = surface.clone();
        without.translucency = None;
        Some((surface.clone(), without))
    }),
    (Slot::Emission, Neutral::White, EMISSION, |surface| {
        let mut without = surface.clone();
        without.emission.as_mut()?.paint.texture.take()?;
        Some((surface.clone(), without))
    }),
];

/// By what is neutral.
#[derive(Default)]
pub struct Claims(pub BTreeMap<Slot, Claim>);

#[derive(Default)]
pub struct Claim {
    /// Pairs of programs that were run.
    pub pairs: u64,
    /// Pairs of which the game has no program without the texture.
    pub untried: u64,
    pub numbers: u64,
    pub apart: u64,
}

pub fn prove(library: &Library, sets: &[Set<'_>]) -> Result<Claims> {
    let mut claims = Claims::default();
    for set in sets {
        for (slot, neutral, family, pair) in CLAIMS {
            let Some((with, without)) = pair(&set.solids[0].surface) else {
                continue;
            };
            let claim = claims.0.entry(slot).or_default();
            let key = |surface| library.pixel_key(family, surface, set.vertices);
            let (Some(key_with), Some(key_without)) = (key(&with)?, key(&without)?) else {
                claim.untried += 1;
                continue;
            };
            claim.pairs += 1;
            let programs = [
                library.pixel(family, &key_with)?,
                library.pixel(family, &key_without)?,
            ];
            let mut random = Random::of(&key_with);
            for inputs in [Inputs::Random, Inputs::Ends] {
                for _ in 0..32 {
                    let quad = crate::pixels::quad(0, &with, set.vertices, inputs, &mut random)
                        .with_texel(slot, neutral.texel());
                    let a = outputs(&programs[0], &with, &quad)?;
                    let b = outputs(&programs[1], &without, &quad)?;
                    for (a, b) in a.into_iter().zip(b) {
                        claim.numbers += 1;
                        // -0 and 0 are one number.
                        claim.apart += u64::from(a != b && !(a.is_nan() && b.is_nan()));
                    }
                }
            }
        }
    }
    Ok(claims)
}
