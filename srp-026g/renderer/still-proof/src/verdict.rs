// SPDX-License-Identifier: GPL-3.0-or-later
//! Holds one picture to the caster, pixel by pixel.

use std::collections::BTreeSet;
use std::fmt;

use gpu::Read;
use shaders::seen::{Seen, Side, UnknownWord};
use shaders::view::Depth;

use crate::caster::{Caster, Hit};
use crate::decals::{Decals, Expected, Pixel, Place};
use crate::footprint::{Holes, Steps, half};
use crate::triangles::Normals;
use crate::vector::{Vector, angle};

/// How near an edge the ray of a pixel has to pass for the pixel to show what lies on the other side, in pixels.
const MOST_SLACK: f64 = 0.5;

/// What the views show where nothing is drawn.
const LOUD: u32 = u32::from_le_bytes([255, 0, 255, 255]);

/// The slacks that are counted, in pixels. The first is a card's own step.
const SLACKS: [f64; 4] = [1.0 / 256.0, 1.0 / 64.0, 1.0 / 16.0, 1.0 / 4.0];

/// What the renderer has drawn.
pub struct Pictures<'here> {
    pub surface: Read,
    pub depth: Read,
    pub albedo: Read,
    pub normal: Read,
    /// The view of the still models, and the colour that each has in it.
    pub stills: Read,
    pub colours: &'here [u32],
}

/// What the picture is held to.
pub struct Scene<'here> {
    caster: &'here Caster<'here>,
    normals: &'here Normals<'here>,
    decals: &'here Decals<'here>,
}

impl<'here> Scene<'here> {
    pub fn new(
        caster: &'here Caster<'here>,
        normals: &'here Normals<'here>,
        decals: &'here Decals<'here>,
    ) -> Self {
        Self {
            caster,
            normals,
            decals,
        }
    }
}

#[derive(Default)]
pub struct Tally {
    pixels: u64,
    nothing: u64,
    stills: BTreeSet<u32>,
    /// Pixels that are right only if the card's filter has left, or cut, one certain hole.
    by_filter: u64,
    /// How many pixels are right only if an edge lies farther away than each of [`SLACKS`].
    over: [u64; SLACKS.len()],
    most_slack: f64,
    /// The largest share of its bound that a depth is off by, and the largest share of the depth itself.
    most_of_bound: f64,
    most_of_depth: f64,
    /// Depths that are off by more than 0.1 %.
    over_a_thousandth: u64,
    /// Depths whose bound is over 0.1 %: long thin triangles, and those that a ray passes along.
    loose: u64,
    /// In steps of 8 bits.
    albedo: Judged,
    /// In degrees.
    normal: Judged,
    /// The same two where a decal covers some of the surface.
    painted_albedo: Judged,
    painted_normal: Judged,
    /// How many of those have a colour outside of the ranges of each of [`Expected::WRONG`].
    told_apart: [u64; Expected::WRONG.len()],
    /// And outside of what the surface has without a decal.
    seen_painted: u64,
    wrong: u64,
    /// The first of them.
    examples: Vec<String>,
}

/// A number of the materials pass that is known to lie in a range.
#[derive(Default)]
struct Judged {
    pixels: u64,
    /// Of all ranges together.
    width: f64,
    outside: u64,
    /// How far outside, at the most.
    most: f64,
}

enum Fault {
    Word(UnknownWord),
    /// The depth and the word do not agree on whether anything is there.
    HalfThere,
    /// No triangle of this still model shows this side here.
    NotThere,
    /// Its nearest one is off by so many bounds.
    Depth(f64),
    /// Something nearer covers it, or it lies beside its triangle, by so many pixels.
    Covered(f64),
    /// The view of the still models has another colour.
    View(u32),
    /// The materials pass has drawn where the thin pass has not, or the other way round.
    OtherPass,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(UnknownWord(word)) => write!(f, "the unknown word {word:#x}"),
            Self::HalfThere => write!(f, "a depth without a surface, or a surface without"),
            Self::NotThere => write!(f, "nothing of the still model is there"),
            Self::Depth(bounds) => write!(f, "the depth is off by {bounds:.1} times its bound"),
            Self::Covered(pixels) => write!(f, "it is covered, by {pixels:.2} pixels"),
            Self::View(colour) => write!(f, "the view has the colour {colour:#x}"),
            Self::OtherPass => write!(f, "the materials pass does not agree"),
        }
    }
}

/// Why a pixel is right.
struct Explained<'hits> {
    slack: f64,
    by_filter: bool,
    /// The surfaces that may be the one that is seen: the first is the likeliest. None for the sky, and more than one
    /// where a model's surfaces lie in one another or meet.
    seen: Vec<&'hits Hit>,
}

/// `nearness` is 1 / the depth that the picture has.
fn explain(seen: Seen, nearness: f64, hits: &[Hit]) -> Result<Explained<'_>, Fault> {
    // By how much something covers all that is not nearer than `past`.
    let covered = |past: f64| {
        let nearer = |hit: &&Hit| hit.holes == Holes::None && hit.nearness - hit.bound > past;
        let insides = hits.iter().filter(nearer).map(|hit| hit.inside);
        insides.fold(0.0, f64::max)
    };
    let (slack, seen) = match seen {
        Seen::Sky => (covered(0.0), Vec::new()),
        Seen::StillPlain { still, side } => {
            let here =
                |hit: &&Hit| hit.still == still && hit.side == side && hit.holes != Holes::One;
            let off = |hit: &Hit| (hit.nearness - nearness).abs() / hit.bound;
            let nearest = (hits.iter().filter(here))
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .ok_or(Fault::NotThere)?;
            if off(nearest) > 1.0 {
                return Err(Fault::Depth(off(nearest)));
            }
            let mut seen: Vec<_> = (hits.iter().filter(here))
                .filter(|hit| off(hit) <= 1.0)
                .collect();
            seen.sort_by(|a, b| b.inside.total_cmp(&a.inside));
            let slack = covered(nearness + seen[0].bound).max(-seen[0].inside);
            seen.retain(|hit| -hit.inside <= SLACKS[0].max(slack));
            (slack, seen)
        }
    };
    if slack > MOST_SLACK {
        return Err(Fault::Covered(slack));
    }
    let by_filter = match seen.first() {
        Some(hit) => hit.holes == Holes::Perhaps,
        None => (hits.iter()).any(|hit| hit.holes == Holes::Perhaps && hit.inside > MOST_SLACK),
    };
    Ok(Explained {
        slack,
        by_filter,
        seen,
    })
}

/// The picture's rows from `first`, each `step`th.
pub fn judge(
    scene: &Scene<'_>,
    pictures: &Pictures<'_>,
    rows: std::iter::StepBy<std::ops::Range<u32>>,
) -> Tally {
    let mut tally = Tally::default();
    let mut hits = Vec::new();
    for y in rows {
        for x in 0..pictures.surface.size.width.get() {
            scene.caster.cast([x, y], &mut hits);
            tally.pixels += 1;
            if let Err(fault) = tally.pixel(scene, pictures, [x, y], &hits) {
                tally.wrong += 1;
                if tally.examples.len() < 3 {
                    tally.examples.push(format!("({x}, {y}): {fault}"));
                }
            }
        }
    }
    tally
}

fn bytes<const COUNT: usize>(read: &Read, [x, y]: [u32; 2]) -> [u8; COUNT] {
    let at = (y * read.size.width.get() + x) as usize * COUNT;
    std::array::from_fn(|i| read.bytes[at + i])
}

/// From the octahedron, unfolded. What decals have painted over a normal near an edge of the square lies past that edge,
/// where the octahedron goes on turned by half about the middle of the edge.
fn direction(halves: [u8; 4]) -> Vector {
    let [a, b, c, d] = halves;
    let [x, y] = [[a, b], [c, d]].map(|bytes| half(u16::from_le_bytes(bytes)));
    let past = |x: f64| 2.0_f64.copysign(x) - x;
    let [x, y] = if x.abs() > 1.0 { [past(x), -y] } else { [x, y] };
    let [x, y] = if y.abs() > 1.0 { [-x, past(y)] } else { [x, y] };
    let z = 1.0 - x.abs() - y.abs();
    if z >= 0.0 {
        return [x, y, z];
    }
    [
        (1.0 - y.abs()) * 1.0_f64.copysign(x),
        (1.0 - x.abs()) * 1.0_f64.copysign(y),
        z,
    ]
}

/// What a surface can look like at a pixel, before the decals.
struct Look {
    place: Place,
    /// `None`: nothing says what lies between.
    albedo: Option<[[f64; 2]; 3]>,
    normal: Option<(Vector, f64)>,
    /// Of its triangle.
    front: Vector,
}

impl Look {
    fn of(scene: &Scene<'_>, pictures: &Pictures<'_>, hit: &Hit, at: [u32; 2]) -> Option<Self> {
        let (caster, triangle) = (scene.caster, scene.caster.triangle(hit));
        let footprint = caster.footprint_of(hit, at);
        let turned = hit.side == Side::Back;
        let (map, surfaces) = (caster.map, caster.surfaces);
        // Along the ray, which is no more than twice as long as the depth ahead.
        let off = 2.0 * hit.bound / (hit.nearness * hit.nearness);
        Some(Self {
            place: Place::new(triangle, &footprint, off, steps(caster, pictures, hit, at))?,
            albedo: surfaces.albedo(map, triangle, &footprint),
            normal: surfaces.normal(map, scene.normals, triangle, &footprint, turned),
            front: if turned {
                triangle.front.map(|x| -x)
            } else {
                triangle.front
            },
        })
    }

    fn under(&self) -> Pixel {
        Pixel {
            albedo: self.albedo.unwrap_or([[0.0, 255.0]; 3]),
            // A normal map turns no surface by more.
            normal: self.normal.unwrap_or((self.front, 90.0)),
        }
    }
}

/// A decal's program takes the next pixel's place from its depth. Where that is off the surface by less than a quarter of
/// what the depth changes in a pixel, the step is off by no more, and the mip by less than [`filtered`] allows.
///
/// [`filtered`]: crate::footprint::filtered
fn steps(caster: &Caster<'_>, pictures: &Pictures<'_>, hit: &Hit, at: [u32; 2]) -> Steps {
    let size = pictures.depth.size;
    let last = [size.width.get(), size.height.get()].map(|side| f64::from(side) - 1.0);
    let at = at.map(f64::from);
    let here = caster.plane(hit, at);
    let on_the_surface = [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]].map(|[right, down]| {
        let beside = [at[0] + right, at[1] + down];
        if beside[0] < 0.0 || beside[1] < 0.0 || beside[0] > last[0] || beside[1] > last[1] {
            return true;
        }
        let there = caster.plane(hit, beside);
        let drawn = Depth(f32::from_le_bytes(bytes(
            &pictures.depth,
            beside.map(|x| x as u32),
        )));
        let drawn = drawn.ahead().map_or(0.0, |ahead| 1.0 / ahead);
        (drawn - there).abs() <= 0.25 * (there - here).abs() + hit.bound
    });
    if on_the_surface == [true; 4] {
        Steps::AsFar
    } else {
        Steps::OfAnother
    }
}

impl Tally {
    fn pixel(
        &mut self,
        scene: &Scene<'_>,
        pictures: &Pictures<'_>,
        at: [u32; 2],
        hits: &[Hit],
    ) -> Result<(), Fault> {
        let word = u32::from_le_bytes(bytes(&pictures.surface, at));
        let seen = Seen::read(word).map_err(Fault::Word)?;
        let depth = Depth(f32::from_le_bytes(bytes(&pictures.depth, at)));
        let albedo: [u8; 4] = bytes(&pictures.albedo, at);
        let ahead = depth.ahead();
        if ahead.is_none() != (seen == Seen::Sky) {
            return Err(Fault::HalfThere);
        }
        if (albedo[3] == 255) != ahead.is_some() {
            return Err(Fault::OtherPass);
        }
        let colour = match seen {
            Seen::Sky => LOUD,
            Seen::StillPlain { still, .. } => pictures.colours[still as usize],
        };
        let view = u32::from_le_bytes(bytes(&pictures.stills, at));
        if view != colour {
            return Err(Fault::View(view));
        }
        let nearness = ahead.map_or(0.0, |ahead| 1.0 / ahead);

        let explained = explain(seen, nearness, hits)?;
        self.most_slack = self.most_slack.max(explained.slack);
        for (count, slack) in self.over.iter_mut().zip(SLACKS) {
            *count += u64::from(explained.slack > slack);
        }
        self.by_filter += u64::from(explained.by_filter);
        let Some(hit) = explained.seen.first() else {
            self.nothing += 1;
            return Ok(());
        };
        self.stills.insert(hit.still);
        let off = (hit.nearness - nearness).abs();
        self.most_of_bound = self.most_of_bound.max(off / hit.bound);
        self.most_of_depth = self.most_of_depth.max(off / nearness);
        self.over_a_thousandth += u64::from(off > nearness * 1e-3);
        self.loose += u64::from(hit.bound > nearness * 1e-3);

        if hit.inside <= SLACKS[1] {
            // Beside an edge a card may take the numbers of a place that lies past it.
            return Ok(());
        }
        let drawn = (albedo, direction(bytes(&pictures.normal, at)));
        let looks: Option<Vec<_>> = (explained.seen.iter())
            .map(|hit| Look::of(scene, pictures, hit, at))
            .collect();
        if let Some(looks) = looks {
            self.look(scene, &looks, drawn);
        }
        Ok(())
    }

    /// `looks` are of the surfaces that may be the one that is seen.
    fn look(&mut self, scene: &Scene<'_>, looks: &[Look], (albedo, normal): ([u8; 4], Vector)) {
        let past_colour = |ranges: [[f64; 2]; 3]| {
            let mut all = (0.0_f64, f64::NEG_INFINITY);
            for ([least, most], step) in ranges.into_iter().zip(albedo) {
                let step = f64::from(step);
                // A card's error in a texture's block (`texels`), and half a step for the target's rounding.
                let off = 1.5 + 0.03 * (most - least);
                let past = (least - off - step).max(step - most - off);
                all = (all.0.max(most - least), all.1.max(past));
            }
            all
        };
        let past_normal = |(middle, bound): (Vector, f64)| (bound, angle(middle, normal) - bound);
        let painted = |expected| -> Option<Vec<(Pixel, u32)>> {
            let over = |look: &Look| scene.decals.over(&look.place, look.under(), expected);
            looks.iter().map(over).collect()
        };
        let Some(right) = painted(Expected::AsTheMapSays) else {
            return;
        };
        let covered = right.iter().all(|(_, covering)| *covering > 0);
        let (of_albedo, of_normal) = if covered {
            (&mut self.painted_albedo, &mut self.painted_normal)
        } else {
            (&mut self.albedo, &mut self.normal)
        };
        let pairs = || looks.iter().zip(&right);
        let colours = |(look, (after, _)): (&Look, &(Pixel, u32))| {
            look.albedo.map(|_| past_colour(after.albedo))
        };
        of_albedo.count(pairs().map(colours));
        of_normal.count(
            pairs().map(|(look, (after, _))| look.normal.map(|_| past_normal(after.normal))),
        );
        if !covered || looks.iter().any(|look| look.albedo.is_none()) {
            return;
        }
        let is_past = |pixel: &Pixel| past_colour(pixel.albedo).1 > 0.0;
        self.seen_painted += u64::from(looks.iter().all(|look| is_past(&look.under())));
        for (count, wrong) in self.told_apart.iter_mut().zip(Expected::WRONG) {
            let tells =
                painted(wrong).is_some_and(|all| all.iter().all(|(after, _)| is_past(after)));
            *count += u64::from(tells);
        }
    }

    pub fn join(&mut self, other: Self) {
        self.pixels += other.pixels;
        self.nothing += other.nothing;
        self.stills.extend(other.stills);
        self.by_filter += other.by_filter;
        for (count, more) in self.over.iter_mut().zip(other.over) {
            *count += more;
        }
        self.most_slack = self.most_slack.max(other.most_slack);
        self.most_of_bound = self.most_of_bound.max(other.most_of_bound);
        self.most_of_depth = self.most_of_depth.max(other.most_of_depth);
        self.over_a_thousandth += other.over_a_thousandth;
        self.loose += other.loose;
        self.albedo.join(&other.albedo);
        self.normal.join(&other.normal);
        self.painted_albedo.join(&other.painted_albedo);
        self.painted_normal.join(&other.painted_normal);
        for (count, more) in self.told_apart.iter_mut().zip(other.told_apart) {
            *count += more;
        }
        self.seen_painted += other.seen_painted;
        self.wrong += other.wrong;
        self.examples.extend(other.examples);
    }

    /// Whether every pixel shows what is there.
    pub fn holds(&self) -> bool {
        let judged = [
            &self.albedo,
            &self.normal,
            &self.painted_albedo,
            &self.painted_normal,
        ];
        self.wrong == 0 && judged.iter().all(|judged| judged.outside == 0)
    }
}

impl Judged {
    /// For each surface that may be the one seen, how wide its range is and how far outside of it the number is, above
    /// 0. `None`: that surface says nothing.
    fn count(&mut self, of_each: impl Iterator<Item = Option<(f64, f64)>>) {
        let all: Option<Vec<_>> = of_each.collect();
        let least = |all: Vec<(f64, f64)>| all.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((width, past)) = all.and_then(least) else {
            return;
        };
        self.pixels += 1;
        self.width += width;
        self.outside += u64::from(past > 0.0);
        self.most = self.most.max(past);
    }

    fn join(&mut self, other: &Self) {
        self.pixels += other.pixels;
        self.width += other.width;
        self.outside += other.outside;
        self.most = self.most.max(other.most);
    }
}

impl fmt::Display for Judged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mean = self.width / self.pixels.max(1) as f64;
        let Self {
            pixels, outside, ..
        } = self;
        write!(f, "{outside} of {pixels} outside of ranges {mean:.2} wide")?;
        if *outside > 0 {
            write!(f, ", by {:.2} at the most", self.most)?;
        }
        Ok(())
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let share = |count: u64| 100.0 * count as f64 / self.pixels as f64;
        writeln!(
            f,
            "    {} pixels wrong; {} still models, {:.1} % sky, {:.2} % by the card's filter",
            self.wrong,
            self.stills.len(),
            share(self.nothing),
            share(self.by_filter)
        )?;
        for example in self.examples.iter().take(6) {
            writeln!(f, "        {example}")?;
        }
        let [step, more, much, most] = self.over;
        writeln!(
            f,
            "    edges: {:.4} pixels at the most; over 1/256 {step}, 1/64 {more}, 1/16 {much}, 1/4 {most}",
            self.most_slack
        )?;
        writeln!(
            f,
            "    depth: {:.3} of its bound at the most, {:.4} % of itself; {} over 0.1 %, which the bound allows {}",
            self.most_of_bound,
            100.0 * self.most_of_depth,
            self.over_a_thousandth,
            self.loose
        )?;
        writeln!(f, "    albedo, in steps of 8 bits: {}", self.albedo)?;
        writeln!(f, "    normals, in degrees: {}", self.normal)?;
        writeln!(f, "    under decals, albedo: {}", self.painted_albedo)?;
        writeln!(f, "    under decals, normals: {}", self.painted_normal)?;
        write!(
            f,
            "    of those {} have another colour than the bare surface;",
            self.seen_painted
        )?;
        for (count, wrong) in self.told_apart.iter().zip(Expected::WRONG) {
            write!(f, " {count} than with decals {wrong:?}")?;
        }
        Ok(())
    }
}
