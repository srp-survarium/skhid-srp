//! Hairline slots: two pieces of a map that end millimetres to centimetres apart, with daylight between them
//! (docs/notes/closed-seams.md).
//!
//! A piece's **border** is an edge only one of its triangles has, corners being the same where their places are, bit
//! for bit. A closed body (a plank, a brick, a beam) has none, so what lies between two of those is no slot here. A
//! **slot** is a border that runs beside another border no farther than [`WIDEST`] in front of it, the other facing
//! back: of the same model or of two placed ones.
//!
//! Most sheets do not end at another sheet but at a body: laid over a beam with air between, or short of a wall. So from
//! each border the nearest face of another piece is looked for too, across the sheet and in front of it ([`How`]).
//!
//! It counts when it is seen: from places in the slot, rays that reach a place where a player's eye can be, and whose
//! other way leaves the map upwards. How large it is to those eyes orders the list.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::bvh::{Bvh, Crossing, Ray};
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

/// How the pieces of a slot stand to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Two borders, facing.
    Borders,
    /// The border lies over (or under) the other piece's face, with air between.
    Over,
    /// The border ends in front of the other piece's face.
    Short,
}

impl fmt::Display for How {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Borders => "borders",
            Self::Over => "over",
            Self::Short => "short",
        })
    }
}

/// The two surfaces a slot is between, `model:surface`: in their order where both have a border there, else the one
/// with the border first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Between {
    pub verdict: Verdict,
    pub how: How,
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
    /// The face's normal, unit.
    normal: Vec3,
}

/// What a border has within [`WIDEST`] at one of its places.
enum Across {
    /// Another border.
    Border(usize),
    /// A face of another piece, in the scene's faces.
    Body(How, usize),
}

/// A place of a border and what is across from it there.
struct Beside {
    at: Vec3,
    to: Vec3,
    across: Across,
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

/// The borders of one placed model's surfaces; `piece_of` gets each of its faces' piece.
fn borders(
    scene: &Scene,
    surfaces: &[Placed],
    of_model: &[usize],
    piece_of: &mut [u32],
    out: &mut Vec<Border>,
) {
    let mut ids: HashMap<[u32; 3], usize> = HashMap::new();
    let mut corners: Vec<Vec3> = Vec::new();
    let mut above: Vec<usize> = Vec::new();
    let mut names: HashMap<usize, u32> = HashMap::new();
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
    for &surface in of_model {
        let placed = &surfaces[surface];
        for index in placed.first..placed.first + placed.count {
            let key = scene.faces[index].corners[0]
                .array()
                .map(|v| (v + 0.0).to_bits());
            // A piece's name: the first face met of those that hang together with its corners.
            let corner = root(&mut above, ids[&key]);
            piece_of[index] = *names.entry(corner).or_insert(index as u32);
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
        let Some(normal) = unit(along.cross(away)) else {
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
            normal,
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
    let mut piece_of = vec![u32::MAX; scene.faces.len()];
    for of_model in models.values() {
        borders(scene, &surfaces, of_model, &mut piece_of, &mut all);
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
    let found = crate::threads::parallel(threads, all.len().div_ceil(RUN), |run| {
        let mut out = Vec::new();
        let mut crossings = Vec::new();
        for index in run * RUN..all.len().min((run + 1) * RUN) {
            let border = &all[index];
            let way = border.to - border.from;
            let long = length(way);
            let along = way * (1.0 / long);
            let steps = (long / STEP).ceil() as usize;
            let places: Vec<Vec3> = (0..steps)
                .map(|step| border.from + way * ((step as f32 + 0.5) / steps as f32))
                .filter(|&at| drawn(scene, border, at))
                .collect();
            let mut found: Vec<(Beside, f32)> = Vec::new();
            for &at in &places {
                if let Some((_, other, to)) = beside(&all, &near, cell(at), border, along, at)
                    && drawn(scene, &all[other], to)
                {
                    let across = Across::Border(other);
                    found.push((Beside { at, to, across }, 0.0));
                }
            }
            let facing: Vec<Vec3> = found.iter().map(|(beside, _)| beside.at).collect();
            for (way, how) in [
                (border.normal, How::Over),
                (border.normal * -1.0, How::Over),
                (border.out, How::Short),
            ] {
                // How far the body is, and whether it lies as what the sheet is laid on or fitted to.
                let met: Vec<(Beside, bool)> = places
                    .iter()
                    .filter(|at| how != How::Short || !facing.contains(at))
                    .filter_map(|&at| {
                        // A sheet hangs over the flange it lies on by a little in places.
                        let behind: &[f32] = match how {
                            How::Over => &[0.0, 0.02, 0.04, 0.06, 0.08],
                            How::Short | How::Borders => &[0.0],
                        };
                        let (at, (to, face, faces)) = behind.iter().find_map(|&back| {
                            let at = at - border.out * back;
                            Some((at, body(bvh, &piece_of, border, at, way, &mut crossings)?))
                        })?;
                        Some((
                            Beside {
                                at,
                                to,
                                across: Across::Body(how, face),
                            },
                            faces,
                        ))
                    })
                    .collect();
                let share =
                    met.iter().filter(|(_, faces)| *faces).count() as f32 / places.len() as f32;
                found.extend(met.into_iter().map(|(beside, _)| (beside, share)));
            }
            for (
                Beside {
                    at,
                    to,
                    across: other,
                },
                share,
            ) in found
            {
                let width = length(to - at);
                let middle = (at + to) * 0.5;
                let across = (to - at) * (1.0 / width);
                // The slot's own surface: the plane that holds it and its borders.
                let normal = along.cross(across);
                let (mut looked, mut area) = (0, 0.0);
                for &direction in &directions {
                    if direction.y >= 0.0 {
                        continue;
                    }
                    let Some(distance) =
                        eyes.along(middle, direction, sight(bvh, middle, direction))
                    else {
                        continue;
                    };
                    let eye = middle + direction * distance;
                    looked += 1;
                    if open_to_sky(bvh, middle, direction * -1.0, eye, &mut crossings) {
                        let far = length(eye - middle).max(0.5) * PIXEL;
                        area += width * (long / steps as f32) * direction.dot(normal).abs()
                            / (far * far);
                    }
                }
                if area > 0.0 {
                    out.push(Seen {
                        border: index,
                        other,
                        share,
                        width,
                        middle,
                        long: long / steps as f32,
                        pixels: area / looked as f32,
                    });
                }
            }
        }
        out
    });
    let mut slots: BTreeMap<Between, Slot> = BTreeMap::new();
    let mut by_first: Vec<&Placed> = surfaces.iter().collect();
    by_first.sort_by_key(|placed| placed.first);
    let name = |placed: &Placed| format!("{}:{}", placed.model, placed.surface);
    for seen in found.into_iter().flatten() {
        let one = &all[seen.border];
        let mut p = &surfaces[one.surface];
        // Each slot between borders is met from both.
        let (mut q, how, verdict, part) = match seen.other {
            Across::Border(other) => {
                let two = &all[other];
                let q = &surfaces[two.surface];
                (q, How::Borders, verdict(one, two, seen.width, p, q), 0.5)
            }
            Across::Body(how, face) => {
                let q = by_first[by_first.partition_point(|q| q.first <= face) - 1];
                (q, how, laid(one, seen.width, seen.share, p, q), 1.0)
            }
        };
        if how == How::Borders && (name(p), p.visual) > (name(q), q.visual) {
            (p, q) = (q, p);
        }
        let between = Between {
            verdict,
            how,
            one: name(p),
            other: name(q),
            two_models: p.visual != q.visual,
        };
        let slot = slots.entry(between).or_default();
        slot.placements.insert((p.visual, q.visual));
        slot.length += part * seen.long;
        slot.pixels += part * seen.pixels;
        slot.widths.push(seen.width);
        if seen.pixels > slot.place_pixels {
            slot.place = seen.middle;
            slot.place_pixels = seen.pixels;
        }
    }
    for slot in slots.values_mut() {
        slot.widths.sort_by(f32::total_cmp);
    }
    slots
}

/// A slot at one place, seen against the sky.
struct Seen {
    border: usize,
    other: Across,
    /// How much of the border has a body there that faces it.
    share: f32,
    width: f32,
    middle: Vec3,
    long: f32,
    pixels: f32,
}

/// The nearest face of another piece from the border's place `at` along `way`: where it is met, which, and whether it
/// faces the border as a body does: with a face across the way and a back behind it. Another single sheet says nothing:
/// the two plates of a double shell have air between them by design.
fn body(
    bvh: &Bvh,
    piece_of: &[u32],
    border: &Border,
    at: Vec3,
    way: Vec3,
    crossings: &mut Vec<Crossing>,
) -> Option<(Vec3, usize, bool)> {
    bvh.crossings(at, way, WIDEST, Ray::Eye, crossings);
    let met = crossings
        .iter()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
    // Nearer than a hundredth of a millimetre it lies on it; of its own piece, the sheet is folded there.
    let piece = piece_of[met.face as usize];
    let thick = crossings
        .iter()
        .any(|back| back.distance > met.distance + 1e-3 && piece_of[back.face as usize] == piece);
    (met.distance >= 1e-5 && piece != piece_of[border.face]).then(|| {
        let faces = thick && unit(met.normal).is_some_and(|normal| normal.dot(way).abs() >= FACING);
        (at + way * met.distance, met.face as usize, faces)
    })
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
    face.skin.stops(&scene.holes, u, v) >= 1.0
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
    bvh.crossings(from, direction, SKY, Ray::Eye, crossings);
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

/// A sheet and a body that faces it at `share` of the border's places (a flange under it, a wall in front of it). Along
/// the whole border the sheet is laid on the body or fitted to it, and the two were meant to touch; a body that only
/// passes, or lies askew, says nothing, and neither does a single sheet ([`body`]).
fn laid(border: &Border, width: f32, share: f32, p: &Placed, q: &Placed) -> Verdict {
    const ALL: f32 = 0.9;
    let flora = |placed: &Placed| {
        placed.material.starts_with("flora/") || placed.model.starts_with("flora/")
    };
    if flora(p) || flora(q) || border.deep < SHEET * width {
        Verdict::Meant
    } else if share >= ALL && p.visual == q.visual {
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
