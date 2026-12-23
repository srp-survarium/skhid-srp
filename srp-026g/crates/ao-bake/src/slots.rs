//! Hairline slots: two pieces of a map that end millimetres to centimetres apart, with daylight between them
//! (docs/notes/closed-seams.md).
//!
//! A piece's **border** is an edge only one of its triangles has, corners being the same where their places are, bit
//! for bit. A closed body (a plank, a brick, a beam) has none, so what lies between two of those is no slot here. A
//! **slot** is a border that runs beside another border no farther than [`WIDEST`] in front of it, the other facing
//! back: of the same model or of two placed ones.
//!
//! It counts when it is seen: from places in the slot, rays that reach a place where a player's eye can be, and whose
//! other way leaves the map upwards. How large it is to those eyes orders the list.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::bvh::{Bvh, Crossing};
use crate::eyes::Eyes;
use crate::math::Vec3;
use crate::scene::{Placed, Scene};

/// The widest a slot is, metres. The store hall's widest is 74 mm; wider, an opening is seen for one.
pub const WIDEST: f32 = 0.1;
/// Pieces this many times as large as the slot across it are sheets; smaller ones are planks and slats, whose gaps
/// are meant.
const SHEET: f32 = 20.0;
/// Two borders are parallel within this sine (2 degrees), and one plane's or fold's faces have their borders facing
/// each other within [`FACING`]'s cosine (30 degrees).
const PARALLEL: f32 = 0.035;
const FACING: f32 = 0.866;
/// Places are taken this far apart along a border, metres.
const STEP: f32 = 0.1;
/// How far an eye looks, metres; and from where on nothing is met any more.
const FAR: f32 = 40.0;
const SKY: f32 = 500.0;
/// A pixel's side at one metre: 1440 rows over a field of view of 65 degrees.
const PIXEL: f32 = 2.0 * 0.637_07 / 1440.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// Two sheets of one model and one surface that end on parallel borders: one sheet, meant.
    Fault,
    /// Borders that face each other, but of two surfaces, two models, or running apart: to be looked at.
    Unsure,
    /// Slats, or leaves.
    Meant,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Fault => "fault",
            Self::Unsure => "unsure",
            Self::Meant => "meant",
        })
    }
}

/// The two surfaces a slot is between, `model:surface` in their order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Between {
    pub verdict: Verdict,
    pub one: String,
    pub other: String,
    /// Whether they are two placed models.
    pub two_models: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Slot {
    /// How many placements (pairs of render visuals) have it.
    pub placements: std::collections::BTreeSet<(u32, u32)>,
    /// Metres of border in view against the sky, and the pixels an eye sees of it, the mean over the eyes found.
    pub length: f32,
    pub pixels: f32,
    pub widths: Vec<f32>,
    /// The place most seen.
    pub place: Vec3,
    pub place_pixels: f32,
}

struct Border {
    from: Vec3,
    to: Vec3,
    /// Along the face and away from it; the face's normal.
    out: Vec3,
    surface: usize,
    /// How far its piece reaches back from it, metres.
    deep: f32,
    /// Its triangle in the scene's faces.
    face: usize,
}

fn length(v: Vec3) -> f32 {
    v.dot(v).sqrt()
}

fn unit(v: Vec3) -> Option<Vec3> {
    let length = length(v);
    (length > 1e-9).then(|| v * (1.0 / length))
}

/// The place of the segment `from`..`to` nearest to `at`.
fn nearest_on(from: Vec3, to: Vec3, at: Vec3) -> Vec3 {
    let way = to - from;
    from + way * ((at - from).dot(way) / way.dot(way)).clamp(0.0, 1.0)
}

fn root(above: &mut [usize], mut at: usize) -> usize {
    while above[at] != at {
        above[at] = above[above[at]];
        at = above[at];
    }
    at
}

/// The borders of one placed model's surfaces.
fn borders(scene: &Scene, surfaces: &[Placed], of_model: &[usize], out: &mut Vec<Border>) {
    let mut ids: HashMap<[u32; 3], usize> = HashMap::new();
    let mut corners: Vec<Vec3> = Vec::new();
    let mut above: Vec<usize> = Vec::new();
    // An edge: how many triangles have it, and the first one's corner across it, surface and face.
    let mut edges: BTreeMap<(usize, usize), (u32, usize, usize, usize)> = BTreeMap::new();
    for &surface in of_model {
        let placed = &surfaces[surface];
        for index in placed.first..placed.first + placed.count {
            let face = &scene.faces[index];
            let id = face.corners.map(|corner| {
                // -0 and 0 are one place.
                let key = corner.array().map(|v| (v + 0.0).to_bits());
                *ids.entry(key).or_insert_with(|| {
                    corners.push(corner);
                    above.push(above.len());
                    above.len() - 1
                })
            });
            let [a, b, c] = id;
            if a == b || b == c || a == c {
                continue;
            }
            for (from, to, across) in [(a, b, c), (b, c, a), (c, a, b)] {
                let (x, y) = (root(&mut above, from), root(&mut above, to));
                above[x] = y;
                edges
                    .entry((from.min(to), from.max(to)))
                    .or_insert((0, across, surface, index))
                    .0 += 1;
            }
        }
    }
    let mut pieces: HashMap<usize, Vec<usize>> = HashMap::new();
    for corner in 0..corners.len() {
        pieces
            .entry(root(&mut above, corner))
            .or_default()
            .push(corner);
    }
    for ((from, to), (count, across, surface, face)) in edges {
        let (a, b) = (corners[from], corners[to]);
        let Some(along) = unit(b - a).filter(|_| count == 1 && length(b - a) >= STEP) else {
            continue;
        };
        let back = a - corners[across];
        let Some(away) = unit(back - along * back.dot(along)) else {
            continue;
        };
        let deep = pieces[&root(&mut above, from)]
            .iter()
            .map(|&corner| (a - corners[corner]).dot(away))
            .fold(0.0, f32::max);
        out.push(Border {
            from: a,
            to: b,
            out: away,
            surface,
            deep,
            face,
        });
    }
}

/// The scene's slots a player sees the sky through, by the surfaces they are between.
pub fn find(scene: &Scene, bvh: &Bvh, eyes: &Eyes, threads: usize) -> BTreeMap<Between, Slot> {
    let surfaces: Vec<Placed> = scene
        .placed
        .iter()
        .filter(|placed| placed.lod == 0 && placed.occludes)
        .cloned()
        .collect();
    let mut models: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, placed) in surfaces.iter().enumerate() {
        models.entry(placed.visual).or_default().push(index);
    }
    let mut all = Vec::new();
    for of_model in models.values() {
        borders(scene, &surfaces, of_model, &mut all);
    }
    let cell = |at: Vec3| at.array().map(|v| (v / (2.0 * WIDEST)).floor() as i32);
    let mut near: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (index, border) in all.iter().enumerate() {
        let way = border.to - border.from;
        let steps = (length(way) / WIDEST).ceil() as usize;
        let mut last = None;
        for step in 0..=steps {
            let at = cell(border.from + way * (step as f32 / steps as f32));
            if last != Some(at) {
                near.entry(at).or_default().push(index as u32);
                last = Some(at);
            }
        }
    }
    let directions = crate::bake::directions(512);
    const RUN: usize = 256;
    let found = crate::reuse::parallel(threads, all.len().div_ceil(RUN), |run| {
        let mut out = Vec::new();
        let mut crossings = Vec::new();
        for index in run * RUN..all.len().min((run + 1) * RUN) {
            let border = &all[index];
            let way = border.to - border.from;
            let long = length(way);
            let along = way * (1.0 / long);
            let steps = (long / STEP).ceil() as usize;
            for step in 0..steps {
                let at = border.from + way * ((step as f32 + 0.5) / steps as f32);
                let Some((width, other, to)) = beside(&all, &near, cell(at), border, along, at)
                else {
                    continue;
                };
                if !drawn(scene, border, at) || !drawn(scene, &all[other], to) {
                    continue;
                }
                let middle = (at + to) * 0.5;
                let across = (to - at) * (1.0 / width);
                // The slot's own surface: the plane that holds it and its borders.
                let normal = along.cross(across);
                let (mut looked, mut area) = (0, 0.0);
                for &direction in &directions {
                    if direction.y >= 0.0 {
                        continue;
                    }
                    let Some((eye, _)) =
                        eyes.along(middle, direction, sight(bvh, middle, direction))
                    else {
                        continue;
                    };
                    looked += 1;
                    if open_to_sky(bvh, middle, direction * -1.0, eye, &mut crossings) {
                        let far = length(eye - middle).max(0.5) * PIXEL;
                        area += width * (long / steps as f32) * direction.dot(normal).abs()
                            / (far * far);
                    }
                }
                if area > 0.0 {
                    out.push((
                        index,
                        other,
                        width,
                        middle,
                        long / steps as f32,
                        area / looked as f32,
                    ));
                }
            }
        }
        out
    });
    let mut slots: BTreeMap<Between, Slot> = BTreeMap::new();
    for (index, other, width, place, long, pixels) in found.into_iter().flatten() {
        let (one, two) = (&all[index], &all[other]);
        let (p, q) = (&surfaces[one.surface], &surfaces[two.surface]);
        let name = |placed: &Placed| format!("{}:{}", placed.model, placed.surface);
        let (p, q) = if (name(p), p.visual) <= (name(q), q.visual) {
            (p, q)
        } else {
            (q, p)
        };
        let between = Between {
            verdict: verdict(one, two, width, p, q),
            one: name(p),
            other: name(q),
            two_models: p.visual != q.visual,
        };
        let slot = slots.entry(between).or_default();
        slot.placements.insert((p.visual, q.visual));
        // Each slot is met from both of its borders.
        slot.length += 0.5 * long;
        slot.pixels += 0.5 * pixels;
        slot.widths.push(width);
        if pixels > slot.place_pixels {
            slot.place = place;
            slot.place_pixels = pixels;
        }
    }
    for slot in slots.values_mut() {
        slot.widths.sort_by(f32::total_cmp);
    }
    slots
}

/// The nearest border in front of `border` at its place `at` that faces it: how far, which, and its place.
fn beside(
    all: &[Border],
    near: &HashMap<[i32; 3], Vec<u32>>,
    cell: [i32; 3],
    border: &Border,
    along: Vec3,
    at: Vec3,
) -> Option<(f32, usize, Vec3)> {
    let mut best: Option<(f32, usize, Vec3)> = None;
    for step in 0..27 {
        let of = [step % 3 - 1, step / 3 % 3 - 1, step / 9 - 1];
        let Some(list) = near.get(&[cell[0] + of[0], cell[1] + of[1], cell[2] + of[2]]) else {
            continue;
        };
        for &other in list {
            let two = &all[other as usize];
            let to = nearest_on(two.from, two.to, at);
            let gap = to - at;
            let width = length(gap);
            // Nearer than a hundredth of a millimetre they are one line.
            if !(1e-5..=WIDEST).contains(&width) || best.is_some_and(|(best, ..)| best <= width) {
                continue;
            }
            let across = gap * (1.0 / width);
            if across.dot(border.out) < 0.7
                || across.dot(along).abs() > 0.2
                || two.out.dot(across) > 0.2
            {
                continue;
            }
            best = Some((width, other as usize, to));
        }
    }
    best
}

/// Whether the border's face is drawn right behind it, at the place `at`: where the texture is cut away there (a leaf's
/// card, wire), the piece ends inside its mesh, not at its border.
fn drawn(scene: &Scene, border: &Border, at: Vec3) -> bool {
    const BEHIND: f32 = 0.005;
    let face = &scene.faces[border.face];
    let [a, b, c] = face.corners;
    let (one, two, to) = (b - a, c - a, at - border.out * BEHIND - a);
    let normal = one.cross(two);
    let area = normal.dot(normal);
    let (u, v) = (
        to.cross(two).dot(normal) / area,
        one.cross(to).dot(normal) / area,
    );
    !face.skin.passes(&scene.maps, u, v)
}

/// How far a ray from a slot goes before a face that is drawn to who looks back along it.
fn sight(bvh: &Bvh, from: Vec3, direction: Vec3) -> f32 {
    bvh.hidden_from(from, direction, FAR, 0.0)
}

/// Whether nothing is drawn to `eye` beyond the slot.
fn open_to_sky(
    bvh: &Bvh,
    from: Vec3,
    direction: Vec3,
    eye: Vec3,
    crossings: &mut Vec<Crossing>,
) -> bool {
    bvh.crossings(from, direction, SKY, crossings);
    !crossings.iter().any(|crossing| crossing.drawn_to(eye))
}

fn verdict(one: &Border, two: &Border, width: f32, p: &Placed, q: &Placed) -> Verdict {
    if [p, q]
        .iter()
        .any(|placed| placed.material.starts_with("flora/") || placed.model.starts_with("flora/"))
        || one.deep.min(two.deep) < SHEET * width
    {
        return Verdict::Meant;
    }
    let ways = [one, two].map(|border| unit(border.to - border.from));
    let [Some(a), Some(b)] = ways else {
        return Verdict::Unsure;
    };
    let cross = a.cross(b);
    let parallel = length(cross) <= PARALLEL;
    let facing = one.out.dot(two.out) <= -FACING;
    if parallel && facing && p.visual == q.visual && p.material == q.material {
        Verdict::Fault
    } else {
        Verdict::Unsure
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_place_on_a_segment() {
        let v = Vec3::new;
        assert_eq!(
            nearest_on(v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(1.0, 1.0, 0.0)),
            v(1.0, 0.0, 0.0)
        );
        assert_eq!(
            nearest_on(v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(3.0, 1.0, 0.0)),
            v(2.0, 0.0, 0.0)
        );
    }
}
