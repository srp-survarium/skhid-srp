//! What leaves a triangle of the light on it: the game's program run at places all over it, and their mean.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::{Result, ensure};
use programs::Constants;
use surface_data::Leaves;

use crate::cut::{Crew, parallel, stops};
use crate::program::{Place, Prog, Reads, Tex, run, target_to_light};

/// A mesh's corners as a program gets them.
pub struct Corners {
    pub uvs: Vec<[f32; 2]>,
    /// The painted weights: a colour's alpha, or the coordinate's u without one.
    pub weights: Vec<f32>,
    pub triangles: Vec<[u16; 3]>,
}

/// A program with its numbers.
pub struct Given<'a> {
    pub prog: &'a Prog,
    pub constants: &'a Constants<'a>,
}

/// What a game with no material for a surface draws it in: a middle grey (0x123A74..0x123ACC).
pub fn grey() -> Leaves {
    let grey = target_to_light(0.5);
    Leaves {
        back: grey,
        tint: [1.0; 3],
        ..Leaves::default()
    }
}

/// The places a triangle with holes is asked at: one for each part of this size of a picture that lies on it, and as many at
/// least and at most.
const PART: f32 = 1.0 / 1000.0;
const PLACES: [usize; 2] = [21, 300];
/// Those a whole one is asked at.
const WHOLE: usize = 10;

/// How much of a picture lies on a triangle whose corners have these coordinates; 2 for two of them.
fn pictures([a, b, c]: [[f32; 2]; 3]) -> f32 {
    let [[p, q], [r, s]] = [b, c].map(|corner| [corner[0] - a[0], corner[1] - a[1]]);
    0.5 * (p * s - q * r).abs()
}

/// `many` places of a triangle, by the weights of its second and third corners; the surface's triangles before it had
/// `before`. They go on in one even sequence (Roberts' R2): a plant's triangles lie on the same few parts of its picture,
/// and the same places in each would see the same few leaves of it.
fn places(before: usize, many: usize) -> impl Iterator<Item = [f32; 2]> {
    (before..before + many).map(|at| {
        let [u, v] = [0.754_877_666_246_693, 0.569_840_290_998_053]
            .map(|step: f64| (0.5 + step * (at + 1) as f64).fract() as f32);
        if u + v > 1.0 {
            [1.0 - u, 1.0 - v]
        } else {
            [u, v]
        }
    })
}

/// Sums over a triangle's places, and over a surface's triangles.
#[derive(Clone, Copy, Default)]
struct Sums {
    much: f32,
    colour: [f32; 3],
    through: f32,
    mirror: [f32; 3],
    glow: [f32; 3],
}

impl Sums {
    fn add(&mut self, other: &Self) {
        self.much += other.much;
        self.through += other.through;
        for (sum, other) in [
            (&mut self.colour, &other.colour),
            (&mut self.mirror, &other.mirror),
            (&mut self.glow, &other.glow),
        ] {
            for (sum, other) in sum.iter_mut().zip(other) {
                *sum += other;
            }
        }
    }

    /// The mean of what is drawn, `None` where nothing is.
    fn leaves(&self) -> Option<Leaves> {
        let scale = 1.0 / self.much;
        (self.much > 0.0).then(|| {
            let colour = self.colour.map(|part| part * scale);
            let [r, g, b] = colour;
            let back = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            Leaves {
                back,
                through: self.through * scale,
                tint: colour.map(|part| part / back.max(f32::MIN_POSITIVE)),
                mirror: self.mirror.map(|part| part * scale),
                glow: self.glow.map(|part| part * scale),
            }
        })
    }
}

/// The triangles of a surface that a thread takes at a time.
const TURN: usize = 2048;

/// Each of the mesh's triangles'. One with no drawn place has what the surface has on the mean.
pub fn leaves(
    colour: &Given<'_>,
    glow: Option<&Given<'_>>,
    textures: &BTreeMap<&'static str, Arc<Tex>>,
    corners: &Corners,
    holes: bool,
    (crew, threads): (&Crew, usize),
) -> Result<Vec<Leaves>> {
    let of = |triangle: &[u16; 3]| triangle.map(|corner| corners.uvs[usize::from(corner)]);
    // One with holes is asked at the textures' finest. Each place of a whole one has the mean of its share of the triangle.
    let many = |triangle: &[u16; 3]| -> (usize, f32) {
        let on = pictures(of(triangle));
        if holes {
            let many = ((on / PART) as usize).clamp(PLACES[0], PLACES[1]);
            (many, 0.0)
        } else {
            (WHOLE, (on / WHOLE as f32).sqrt())
        }
    };
    let turns: Vec<(usize, &[[u16; 3]])> = (corners.triangles.chunks(TURN))
        .scan(0, |before, turn| {
            let own = *before;
            *before += turn.iter().map(|triangle| many(triangle).0).sum::<usize>();
            Some((own, turn))
        })
        .collect();
    let turn = |at: usize| -> Result<Vec<Sums>> {
        let _turn = crew.turn();
        let (mut asked, triangles) = turns[at];
        let mut reads = Reads {
            textures,
            unknown: BTreeSet::new(),
            glass_run: 0.0,
        };
        let mut all = Vec::with_capacity(triangles.len());
        for triangle in triangles {
            let mut sums = Sums::default();
            let ([p, q, r], (many, share)) = (of(triangle), many(triangle));
            let [i, j, k] = triangle.map(|corner| corners.weights[usize::from(corner)]);
            for [u, v] in places(asked, many) {
                let of = |a: f32, b: f32, c: f32| (1.0 - u - v) * a + u * b + v * c;
                let [x, y] = [0, 1].map(|along| of(p[along], q[along], r[along]) - 0.5 * share);
                let place = Place {
                    uv: [
                        [x, y],
                        [x + share, y],
                        [x, y + share],
                        [x + share, y + share],
                    ],
                    weight: [of(i, j, k); 4],
                    front: true,
                };
                sums.add(&one(colour, glow, &mut reads, &place)?);
            }
            asked += many;
            all.push(sums);
        }
        ensure!(
            reads.unknown.is_empty(),
            "its program reads {:?}, which nobody gave it",
            reads.unknown
        );
        Ok(all)
    };
    let all = parallel(threads, turns.len(), turn);
    let all = all.into_iter().collect::<Result<Vec<_>>>()?.concat();
    let mut whole = Sums::default();
    all.iter().for_each(|sums| whole.add(sums));
    let mean = whole.leaves().unwrap_or_default();
    Ok((all.iter())
        .map(|sums| sums.leaves().unwrap_or(mean))
        .collect())
}

fn one(
    colour: &Given<'_>,
    glow: Option<&Given<'_>>,
    reads: &mut Reads<'_>,
    place: &Place,
) -> Result<Sums> {
    reads.glass_run = 0.0;
    let mut drawn = run(colour.prog, colour.constants, place, reads)?;
    if !drawn.drawn && colour.prog.is_pane() {
        reads.glass_run = 1.0;
        drawn = run(colour.prog, colour.constants, place, reads)?;
    }
    let much = stops(colour.prog, drawn.drawn, drawn.colour[3]);
    if much <= 0.0 {
        return Ok(Sums::default());
    }
    let light = |part: f32| {
        if colour.prog.linear {
            part.abs().min(1.0)
        } else {
            target_to_light(part)
        }
    };
    let [r, g, b, _] = drawn.colour;
    let part = [r, g, b].map(|part| light(part) * much);
    // A byte from 0 to 1 holds each.
    let held = drawn.parameters.map(|part| {
        if part.is_nan() {
            0.0
        } else {
            part.clamp(0.0, 1.0)
        }
    });
    let [straight, gloss, translucency, strength] = held;
    let brightness = 0.2126 * part[0] + 0.7152 * part[1] + 0.0722 * part[2];
    let glow = match glow {
        Some(glow) => {
            let [r, g, b, _] = run(glow.prog, glow.constants, place, reads)?.colour;
            [r, g, b].map(|part| part.max(0.0) * much)
        }
        None => [0.0; 3],
    };
    Ok(Sums {
        much,
        colour: part,
        through: brightness * translucency,
        mirror: [straight, gloss, strength].map(|part| part * much),
        glow,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surfaces_places_lie_all_over_a_triangle() {
        let middle = |places: &[[f32; 2]]| {
            [0, 1].map(|k| places.iter().map(|at| at[k]).sum::<f32>() / places.len() as f32)
        };
        let near = |[u, v]: [f32; 2], most: f32| {
            (u - 1.0 / 3.0).abs() < most && (v - 1.0 / 3.0).abs() < most
        };
        let each: Vec<Vec<_>> = (0..40)
            .map(|triangle| places(21 * triangle, 21).collect())
            .collect();
        assert!(
            each.iter()
                .all(|own| own.len() == 21 && near(middle(own), 0.08))
        );
        let all = each.concat();
        assert!(
            all.iter()
                .all(|[u, v]| *u >= 0.0 && *v >= 0.0 && u + v <= 1.0)
        );
        assert!(near(middle(&all), 0.003));
        // No part of the triangle is left out: 10 squares a side, those within it.
        let mut met = [[0; 10]; 10];
        for [u, v] in all {
            met[(u * 10.0) as usize][(v * 10.0) as usize] += 1;
        }
        assert!((0..9).all(|u| (0..9 - u).all(|v| met[u][v] >= 8)));
    }

    #[test]
    fn a_triangle_has_as_much_of_a_picture_as_its_coordinates_span() {
        assert_eq!(pictures([[0.0; 2], [1.0, 0.0], [0.0, 1.0]]), 0.5);
        assert_eq!(pictures([[3.0, 1.0], [3.0, 3.0], [1.0, 1.0]]), 2.0);
        assert_eq!(pictures([[0.5; 2]; 3]), 0.0);
    }
}
