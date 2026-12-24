// SPDX-License-Identifier: GPL-3.0-or-later
//! Holds the renderer's WGSL to the programs that the game shipped (shaders.md, 6).
//!
//! `VK_DRIVER_FILES=<lavapipe's lvp_icd.*.json> cargo run --release -p shader-proof -- <folder of the shipped programs>
//! <those of the released packs> <game folder>`
//!
//! Ours runs as a compute program on the processor, the shipped one in the interpreter `programs`, both with the same
//! numbers and the same answers from their textures. The materials are the game folder's; vertices and texels are made
//! up. The sky, the fog and the last picture are held to the programs that players have, with the changes that our packs
//! made to them, by the weathers of all projects of the game folder. Ends with 1 where a number is beyond its limit by no listed cause or by more than that
//! allows, and where a fault that was planted is not found.

#![forbid(unsafe_code)]

mod card;
mod decals;
mod finish;
mod game;
mod harness;
mod limits;
mod listed;
mod neutral;
mod pixels;
mod random;
mod shipped;
mod sky;
mod vertices;
mod weathers;

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use anyhow::{Context, Result};
use scene::Part;
use scene::material::{key, undrawn};

use card::Card;
use game::{Paint, Solid};
use harness::Change;
use limits::{PLACE, Tallies};
use pixels::{AwayNormals, Found, FromExact, Inputs, Ours, Set};
use shipped::{DECALS, DEPTH, EMISSION, Library, MATERIALS, VERTICES, Vertices, switches};
use vertices::{NORMALS_AS_SHIPPED, Scales};
use weathers::Weather;

/// Faults that the proof has to find: what each is, and where it is put into the source.
const PLANTED: [(&str, Change); 5] = [
    (
        "roughness from the texture's red",
        (
            "textureSample(t_roughness, anisotropic, in.uv).g",
            "textureSample(t_roughness, anisotropic, in.uv).r",
        ),
    ),
    (
        "mix in place of lerp",
        (
            "fn lerp3(a: vec3f, b: vec3f, share: f32) -> vec3f {\n    return a + share * (b - a);",
            "fn lerp3(a: vec3f, b: vec3f, share: f32) -> vec3f {\n    return mix(a, b, share);",
        ),
    ),
    (
        "alpha test on the second layer",
        (
            "return first.texel.a - row.alpha_cut;",
            "return textureSample(t_second_base, anisotropic, vec2f()).a - row.alpha_cut;",
        ),
    ),
    (
        "tiled mask turned the other way",
        (
            "uv.x * turned.x - uv.y * turned.y, uv.x * turned.y + uv.y * turned.x",
            "uv.x * turned.x + uv.y * turned.y, uv.y * turned.x - uv.x * turned.y",
        ),
    ),
    (
        "projection transposed",
        (
            "position_view * view.clip_from_view",
            "view.clip_from_view * position_view",
        ),
    ),
];

const ALL: [Inputs; 5] = [
    Inputs::Materials,
    Inputs::Ends,
    Inputs::Random,
    Inputs::Covered,
    Inputs::Breaking,
];

fn main() -> Result<ExitCode> {
    let mut folders = std::env::args_os().skip(1);
    let mut folder = |what| folders.next().with_context(|| format!("which {what}?"));
    let (programs, released, game) = (
        folder("folder of the shipped programs")?,
        folder("folder of the released packs' programs")?,
        folder("game folder")?,
    );
    let card = Card::open()?;
    let families = [MATERIALS, EMISSION, DEPTH, VERTICES, DECALS];
    let library = Library::open(programs.as_ref(), &families)?;
    let (solids, paints) = game::materials(game.as_ref())?;
    let sets = sets(&library, &solids)?;
    let released = Library::open(
        released.as_ref(),
        &[&sky::PROGRAMS[..], &finish::PROGRAMS].concat(),
    )?;
    let (weathers, unread) = weathers::weathers(game.as_ref())?;
    println!(
        "weathers: {} different ones, {unread} projects without one that is read",
        weathers.len()
    );
    sky::has_all_kinds(&weathers)?;

    let mut fine = true;
    fine &= prove_vertices(&card, &library)?;
    fine &= prove_pixels(&card, &library, &sets)?;
    fine &= prove_neutral(&library, &sets)?;
    fine &= prove_decals(&card, &library, &paints)?;
    fine &= prove_sky(&card, &released, &weathers)?;
    fine &= prove_last(&card, &released, &weathers)?;
    fine &= find_planted(&card, &library, &sets, &paints)?;
    fine &= find_planted_in_weather(&card, &released, &weathers)?;
    println!(
        "\n{}",
        if fine {
            "all within their limits, or listed and within their bounds"
        } else {
            "BEYOND A LIMIT"
        }
    );
    Ok(if fine {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The materials by the shipped programs that draw them. What a surface emits is a program of its own, so a program of
/// the materials pass can have several sets.
fn sets<'a>(library: &Library, solids: &'a [Solid]) -> Result<Vec<Set<'a>>> {
    let mut sets = BTreeMap::<_, Vec<&Solid>>::new();
    let mut left = BTreeMap::<Part, usize>::new();
    let (mut drawn, mut missing) = (0, Vec::new());
    for solid in solids {
        // The wind and the skin have no part in these programs.
        let undrawn: Vec<Part> = undrawn(&solid.surface)
            .filter(|what| !matches!(what, Part::Wind | Part::Skin))
            .collect();
        for &what in &undrawn {
            *left.entry(what).or_default() += 1;
        }
        if !undrawn.is_empty() {
            continue;
        }
        drawn += 1;
        for vertices in [Vertices::Plain, Vertices::Coloured] {
            if vertices == Vertices::Coloured && !solid.made_for.coloured {
                continue;
            }
            if let Some(key) = library.pixel_key(MATERIALS, &solid.surface, vertices)? {
                let emission = switches(&solid.surface, vertices, "EMISSIVE");
                (sets.entry((key, vertices, emission)).or_default()).push(solid);
            } else {
                let key = library.key(MATERIALS, |name| switches(&solid.surface, vertices, name));
                missing.push(format!("{}: {}", key?, solid.name));
            }
        }
    }
    println!(
        "materials with a surface: {}, drawn whole: {drawn}",
        solids.len()
    );
    println!("left for later, by what they ask for: {left:?}");
    println!(
        "on some kind of vertices without a shipped program: {}",
        missing.len()
    );
    for missing in &missing {
        println!("  {missing}");
    }
    let forms: BTreeMap<_, usize> = solids.iter().fold(BTreeMap::new(), |mut forms, solid| {
        *forms.entry(key(&solid.surface).form).or_default() += 1;
        forms
    });
    println!("forms: {forms:?}");
    Ok((sets.into_iter())
        .map(|((key, vertices, _), solids)| Set {
            key,
            vertices,
            solids,
        })
        .collect())
}

fn prove_vertices(card: &Card, library: &Library) -> Result<bool> {
    let mut tallies = Tallies::default();
    for scales in [Scales::Even, Scales::Uneven] {
        vertices::prove(card, library, scales, &NORMALS_AS_SHIPPED, &mut tallies)?;
    }
    println!("\nvertices, with normals as shipped\n{tallies}");
    let mut fine = tallies.beyond() == 0;
    for scales in [Scales::Even, Scales::Uneven] {
        let mut tallies = Tallies::default();
        let mut angles = vertices::prove(card, library, scales, &[], &mut tallies)?;
        fine &= tallies.beyond() == 0 && angles.to_true < 0.01;
        println!(
            "our normals, {scales:?} scale: {:.5} degrees from the true one at most; from the shipped one {}",
            angles.to_true,
            spread(&mut angles.to_shipped)
        );
    }
    Ok(fine)
}

fn prove_pixels(card: &Card, library: &Library, sets: &[Set<'_>]) -> Result<bool> {
    let ours = Ours::new(card, &[])?;
    let mut found = Found::default();
    for set in sets {
        pixels::prove(card, &ours, library, set, &ALL, &mut found)?;
    }
    let materials: usize = sets.iter().map(|set| set.solids.len()).sum();
    let programs: BTreeSet<&str> = sets.iter().map(|set| set.key.as_str()).collect();
    println!(
        "\npixels: {} programs, {materials} materials on their kinds of vertices, {} pixels\n{}",
        programs.len(),
        found.pixels,
        found.tallies
    );
    println!(
        "  cut or kept within 1e-6 of the threshold: {}",
        found.at_the_edge
    );
    println!("  cut or kept left open by Direct3D: {}", found.open);
    println!(
        "  NaNs made by the shipped programs, in quads: {:?}",
        found.nans
    );
    let AwayNormals { apart, from_away } = found.away_normals;
    println!(
        "  listed normals: {apart:.5} degrees apart at most, {from_away:.1} from straight away at most"
    );
    let limits = |FromExact { count, sum, most }: &FromExact| {
        let mean = sum / *count as f64;
        format!(
            "{:.2} limits in the mean, {:.1} at most",
            mean / PLACE,
            most / PLACE
        )
    };
    println!(
        "  from the exact place on a tiled mask: ours {}, shipped {}",
        limits(&found.mask_places.ours),
        limits(&found.mask_places.shipped)
    );
    println!(
        "  degrees from our mixed normal to what the shipped target gives back: {}",
        spread(&mut found.mixed_normals)
    );
    Ok(found.tallies.beyond() == 0)
}

fn prove_neutral(library: &Library, sets: &[Set<'_>]) -> Result<bool> {
    let claims = neutral::prove(library, sets)?;
    println!("\nneutral values, shipped program with against without");
    for (slot, claim) in &claims.0 {
        println!(
            "  {slot:?}: {} pairs, {} numbers, {} apart; {} without a program to compare",
            claim.pairs, claim.numbers, claim.apart, claim.untried
        );
    }
    Ok(claims
        .0
        .values()
        .all(|claim| claim.pairs > 0 && claim.apart == 0))
}

fn prove_decals(card: &Card, library: &Library, paints: &[Paint]) -> Result<bool> {
    let mut found = decals::Found::default();
    decals::prove(card, library, paints, &[], &mut found)?;
    println!(
        "\ndecals: {} programs, {} materials, {} pixels, {} of them painted\n{}",
        found.programs, found.materials, found.pixels, found.painted, found.tallies
    );
    println!(
        "  at a side of the box or at the angle where it is cut, nearer than both round: {}",
        found.at_the_edge
    );
    println!(
        "  degrees from our normal to what the shipped target gives back: {}",
        spread(&mut found.tilted)
    );
    Ok(found.tallies.beyond() == 0)
}

fn prove_sky(card: &Card, library: &Library, weathers: &[Weather]) -> Result<bool> {
    let mut found = sky::Found::default();
    sky::prove_air(library, weathers, &mut found)?;
    sky::prove(card, library, weathers, &[], &mut found)?;
    println!("\nsky and fog: {} rays\n{}", found.rays, found.tallies);
    let [v026g, v011] = &mut found.around;
    println!(
        "  the table that goes with the angle from the sun is another by these shares: 0.26g {}; 0.11e {}",
        spread(v026g),
        spread(v011)
    );
    Ok(found.tallies.beyond() == 0)
}

fn prove_last(card: &Card, library: &Library, weathers: &[Weather]) -> Result<bool> {
    let mut tallies = Tallies::default();
    finish::prove_curve(card, library, weathers, &[], &mut tallies)?;
    finish::prove_way(
        card,
        library,
        &finish::sharpens(weathers),
        &[],
        &mut tallies,
    )?;
    println!("\nlast picture\n{tallies}");
    Ok(tallies.beyond() == 0)
}

/// As [`find_planted`], in the sky, the fog and the last picture.
fn find_planted_in_weather(card: &Card, library: &Library, weathers: &[Weather]) -> Result<bool> {
    let counted = |tallies: Tallies| -> BTreeMap<&'static str, u64> {
        let tallies = tallies.0.into_iter();
        tallies.map(|(kind, tally)| (kind, tally.beyond)).collect()
    };
    let of_sky = |changes: &[Change]| {
        let mut found = sky::Found::default();
        sky::prove(card, library, weathers, changes, &mut found)?;
        Ok(counted(found.tallies))
    };
    let of_curve = |changes: &[Change]| {
        let mut tallies = Tallies::default();
        finish::prove_curve(card, library, weathers, changes, &mut tallies)?;
        Ok(counted(tallies))
    };
    let of_way = |changes: &[Change]| {
        let mut tallies = Tallies::default();
        finish::prove_way(
            card,
            library,
            &finish::sharpens(weathers),
            changes,
            &mut tallies,
        )?;
        Ok(counted(tallies))
    };
    let mut fine = plant(&sky::PLANTED, &of_sky)?;
    fine &= plant(&finish::PLANTED_CURVE, &of_curve)?;
    fine &= plant(&finish::PLANTED_WAY, &of_way)?;
    Ok(fine)
}

/// A fault is found where some kind of number lies beyond its limit more often than without the fault.
fn find_planted(
    card: &Card,
    library: &Library,
    sets: &[Set<'_>],
    paints: &[Paint],
) -> Result<bool> {
    let beyond = |changes: &[Change]| -> Result<BTreeMap<&'static str, u64>> {
        let ours = Ours::new(card, changes)?;
        let mut found = Found::default();
        for set in sets {
            pixels::prove(card, &ours, library, set, &ALL[1..], &mut found)?;
        }
        let changes = [NORMALS_AS_SHIPPED.as_slice(), changes].concat();
        vertices::prove(card, library, Scales::Even, &changes, &mut found.tallies)?;
        let tallies = found.tallies.0.into_iter();
        Ok(tallies.map(|(kind, tally)| (kind, tally.beyond)).collect())
    };
    let of_decals = |changes: &[Change]| -> Result<BTreeMap<&'static str, u64>> {
        let mut found = decals::Found::default();
        decals::prove(card, library, paints, changes, &mut found)?;
        let tallies = found.tallies.0.into_iter();
        Ok(tallies.map(|(kind, tally)| (kind, tally.beyond)).collect())
    };
    println!("\nplanted faults: numbers beyond their limits, and how many are without the fault");
    let fine = plant(&PLANTED, &beyond)?;
    Ok(plant(&decals::PLANTED, &of_decals)? && fine)
}

type Beyond<'a> = &'a dyn Fn(&[Change]) -> Result<BTreeMap<&'static str, u64>>;

fn plant(faults: &[(&str, Change)], beyond: Beyond<'_>) -> Result<bool> {
    let sound = beyond(&[])?;
    let mut fine = true;
    for (what, change) in faults {
        let by: Vec<String> = (beyond(&[*change])?.into_iter())
            .map(|(kind, count)| (kind, count, sound.get(kind).copied().unwrap_or(0)))
            .filter(|(_, count, sound)| count > sound)
            .map(|(kind, count, sound)| format!("{kind} {count} and {sound}"))
            .collect();
        fine &= !by.is_empty();
        let by = if by.is_empty() {
            "NOT FOUND".to_owned()
        } else {
            by.join(", ")
        };
        println!("  {what}: {by}");
    }
    Ok(fine)
}

/// The median, the hundredth largest of each hundred, and the largest.
fn spread(degrees: &mut [f32]) -> String {
    degrees.sort_by(f32::total_cmp);
    let at = |share: f64| degrees.get((share * (degrees.len().max(1) - 1) as f64) as usize);
    match (at(0.5), at(0.99), at(1.0)) {
        (Some(half), Some(most), Some(all)) => {
            format!("{half:.3} at the median, {most:.3} at p99, {all:.3} at most")
        }
        _ => "none".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use naga::front::wgsl;

    use crate::harness::Change;

    use super::{PLANTED, decals, finish, pixels, sky, vertices};

    /// The proof itself needs the shipped programs. What it does to our sources has to fit them all the same.
    #[test]
    fn naga_reads_our_programs_as_the_proof_runs_them() {
        type Source = fn(&[Change]) -> anyhow::Result<String>;
        let all: [(Source, &[(&str, Change)]); 6] = [
            (pixels::source, &PLANTED),
            (vertices::source, &PLANTED),
            (decals::source, &decals::PLANTED),
            (sky::source, &sky::PLANTED),
            (finish::curve_source, &finish::PLANTED_CURVE),
            (finish::way_source, &finish::PLANTED_WAY),
        ];
        for (source, planted) in all {
            for &(_, change) in planted {
                for changes in [&[][..], &[change]] {
                    let source = source(changes).expect("the sources have what is changed");
                    wgsl::parse_str(&source)
                        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                }
            }
        }
    }
}
