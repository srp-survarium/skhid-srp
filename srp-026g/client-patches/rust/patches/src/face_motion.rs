//! Patch 620: a face that moves. A face whose entry in `body_parts.heads` has a `moves` table has
//! weights for bones that no other face hangs on: it blinks, its eyes turn to the player who
//! watches, and its jaw and brows go with what its man says.
//!
//! Drawn only. The bones are written into mt_draw's own array, placed from the head's bone, so the
//! hit pass and everything the game simulates or records stay as they are.
//!
//! The upper lids hang on the bone `Item` and the brows on `Pistol`, which nothing else of a man
//! seen from outside reads. Both rest at the skeleton's origin, so they are put on the head in every
//! picture, also while the face does nothing.
#![forbid(unsafe_code)]

use crate::vostok::config::{ConfigTable, ConfigValue};
use crate::vostok::draw::DrawnBones;
use crate::vostok::{Context, Flow, GameCell, NoExit, Thread, trig};
use crate::{face_speech, faces};

/// A row-vector 4x4, as mt_draw's bones are.
type Matrix = [f32; 16];

/// The rest places of the bones in 0.26g's human skeleton (the game's `bind_pose` files).
const HEAD_REST: Matrix = [0., 1., 0., 0., 0., 0., 1., 0., 1., 0., 0., 0., 0., 1.620998, -0.018722, 1.];
const JAW_REST: Matrix = [-1., 0., 0., 0., 0., 1., -0.00006, 0., 0., -0.00006, -1., 0., 0., 1.611349, 0.020943, 1.];
const LEFT_EYE_REST: Matrix = [-1., 0., 0., 0., 0., 1., -0.00006, 0., 0., -0.00006, -1., 0., -0.032067, 1.674282, 0.076677, 1.];
const RIGHT_EYE_REST: Matrix = [-1., 0., 0., 0., 0., -1., 0.00006, 0., 0., 0.00006, 1., 0., 0.032067, 1.674285, 0.076677, 1.];
/// `Item` and `Pistol`: the origin, turned half a turn about the up axis.
const SPARE_REST: Matrix = [-1., 0., 0., 0., 0., 1., 0., 0., 0., 0., -1., 0., 0., 0., 0., 1.];

/// The bones a face writes, in the order of [`Pose::bones`].
const BONES: [&str; 5] = ["Jaw", "LeftEye", "RightEye", "Item", "Pistol"];

/// How many faces of one match can move.
const MOVING: usize = 16;

/// What one face's own shape says of its movements, in the head's rest space, metres and radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The middle of the eyeball on the `+x` side; the other mirrors it.
    eye: [f32; 3],
    /// The line the upper lids turn about: its height and depth (it runs along `x`).
    lids: [f32; 2],
    /// The lids' turn from open to shut.
    shut: f32,
}

impl Shape {
    /// The `moves` table of a face's entry.
    pub fn of(table: &ConfigTable<'_>) -> Option<Shape> {
        let value = |name| table.get(name).ok().flatten();
        let eye = value(c"eye")?.vector().ok()?;
        let lids = match value(c"lids")? {
            ConfigValue::Pair(pair) => pair,
            _ => return None,
        };
        let shut = value(c"shut_degrees")?.number().ok()?.to_radians();
        Some(Shape { eye, lids, shut })
    }
}

/// The moving faces seen in the data, by face.
static SHAPES: GameCell<[Option<(u8, Shape)>; MOVING]> = GameCell::new([None; MOVING]);

/// The cook of a head met a face that moves.
pub fn learn(thread: &Thread, face: u8, shape: Shape) {
    let mut shapes = SHAPES.get(thread);
    let free = shapes.iter().position(|entry| entry.is_none_or(|(known, _)| known == face));
    if let Some(at) = free {
        shapes[at] = Some((face, shape));
        SHAPES.set(thread, shapes);
    }
}

fn shape_of(thread: &Thread, face: u8) -> Option<Shape> {
    SHAPES.get(thread).iter().flatten().find(|(known, _)| *known == face).map(|&(_, shape)| shape)
}

/// What the face does in one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doing {
    /// The jaw's opening, radians.
    pub jaw: f32,
    /// Up is positive, 1 the whole way.
    pub brow: f32,
    /// The upper lids: 0 open, 1 shut.
    pub lids: f32,
    /// Where the eyes point: a unit way in the head's rest space, `+z` straight ahead.
    pub gaze: [f32; 3],
}

impl Doing {
    /// A dead man's face, and any face the patch knows nothing to do with.
    const REST: Doing = Doing { jaw: 0.0, brow: 0.0, lids: 0.0, gaze: [0.0, 0.0, 1.0] };
}

/// A blink: the lids go down, rest and come up slower, milliseconds.
const SHUTS: f32 = 90.0;
const SHUT: f32 = 12.0;
const OPENS: f32 = 205.0;
/// One blink in this long, somewhere in its first part; some come in pairs.
const EVERY_MS: u32 = 3400;
const WITHIN_MS: u32 = 1900;
const SECOND_AFTER_MS: u32 = 420;
const PAIRS_IN_A_HUNDRED: u32 = 18;
/// The lids of an open eye at rest, a part of their way: a wide open eye stares.
const RELAXED: f32 = 0.10;

/// A spread of numbers from a slot of time and a place, the same everywhere. Its factors are small
/// (the build reads a number from 0x10000 up as a game address).
fn mixed(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(40_503) ^ b.wrapping_mul(52_967);
    x ^= x >> 7;
    x = x.wrapping_mul(0xD0E9);
    x ^= x >> 11;
    x = x.wrapping_mul(0xCA6B);
    x ^ (x >> 16)
}

fn eased(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

/// How far down one blink has the lids `ms` after it began.
fn one_blink(ms: f32) -> f32 {
    if ms < 0.0 {
        0.0
    } else if ms < SHUTS + SHUT {
        eased(ms / SHUTS)
    } else {
        // He opens faster at first than at the end.
        let u = ((ms - SHUTS - SHUT) / OPENS).clamp(0.0, 1.0);
        1.0 - eased(u * (1.35 - 0.35 * u))
    }
}

/// How far down the lids are at `ms` of the game's clock for the man at `place`. The same on every
/// computer and in a replay, and no two men in step.
pub fn blink(ms: u32, place: u32) -> f32 {
    let slot = ms / EVERY_MS;
    let mut down = 0.0f32;
    for k in slot.saturating_sub(1)..=slot {
        let pick = mixed(k, place);
        let start = k.wrapping_mul(EVERY_MS).wrapping_add(pick % WITHIN_MS);
        down = down.max(one_blink(ms.wrapping_sub(start) as i32 as f32));
        if (pick >> 16) % 100 < PAIRS_IN_A_HUNDRED {
            down = down.max(one_blink(ms.wrapping_sub(start + SECOND_AFTER_MS) as i32 as f32));
        }
    }
    down
}

/// The eyes turn this far at the most, as tangents: 25 degrees aside, 12 down and 4 up. Up is short:
/// no bone moves a lower lid, so an eye turned further up leaves white under its iris. A man who
/// holds his head low, as in the idle stance, then looks a little under the eyes of one level with
/// him.
const ASIDE: f32 = 0.4663;
const DOWN: f32 = 0.2126;
const UP: f32 = 0.0699;
/// Past these the man does not look: 45 degrees aside (as a tangent).
const BEHIND: f32 = 1.0;
/// Living eyes do not hold one point: they jump this far (a tangent, about a degree), this often.
const DART: f32 = 0.018;
const DART_EVERY_MS: u32 = 900;

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = core::f32::math::sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if length > 1e-6 { [v[0] / length, v[1] / length, v[2] / length] } else { [0.0, 0.0, 1.0] }
}

/// Where the eyes point when the one looked at is at `at`, from between the eyes, in the head's rest
/// space.
pub fn gaze(at: [f32; 3], ms: u32, place: u32) -> [f32; 3] {
    let [x, y, z] = at;
    if z <= 0.0 || x.abs() > BEHIND * z {
        return [0.0, 0.0, 1.0];
    }
    let pick = mixed(ms / DART_EVERY_MS, place ^ 0x55);
    let dart = |bits: u32| DART * ((bits % 201) as f32 / 100.0 - 1.0);
    let aside = (x / z).clamp(-ASIDE, ASIDE) + dart(pick);
    let up = (y / z).clamp(-DOWN, UP) + 0.5 * dart(pick >> 8);
    unit([aside, up, 1.0])
}

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    core::array::from_fn(|i| {
        let (row, column) = (i / 4, i % 4);
        (0..4).map(|k| a[row * 4 + k] * b[k * 4 + column]).sum()
    })
}

/// The inverse of a turn and a place.
fn inverse(m: &Matrix) -> Matrix {
    let mut out = [0.0; 16];
    for row in 0..3 {
        for column in 0..3 {
            out[row * 4 + column] = m[column * 4 + row];
        }
        out[12 + row] = -(m[12] * m[row * 4] + m[13] * m[row * 4 + 1] + m[14] * m[row * 4 + 2]);
    }
    out[15] = 1.0;
    out
}

/// The point `v` through `m`.
fn moved(v: [f32; 3], m: &Matrix) -> [f32; 3] {
    core::array::from_fn(|i| v[0] * m[i] + v[1] * m[4 + i] + v[2] * m[8 + i] + m[12 + i])
}

/// The turn `rows` with the point `about` left where it is.
fn turned_about(rows: [[f32; 3]; 3], about: [f32; 3]) -> Matrix {
    let mut m = [0.0; 16];
    for (r, row) in rows.iter().enumerate() {
        m[r * 4..r * 4 + 3].copy_from_slice(row);
    }
    let there = moved(about, &{
        let mut turn = m;
        turn[15] = 1.0;
        turn
    });
    for i in 0..3 {
        m[12 + i] = about[i] - there[i];
    }
    m[15] = 1.0;
    m
}

/// A turn about `x`: a positive angle takes what is ahead downwards.
fn about_x(angle: f32) -> [[f32; 3]; 3] {
    let (s, c) = (trig::sin(angle).unwrap_or(0.0), trig::cos(angle).unwrap_or(1.0));
    [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]]
}

/// The turn that takes straight ahead to the unit way `to`, without a roll.
fn towards(to: [f32; 3]) -> [[f32; 3]; 3] {
    let [x, y, z] = to;
    let level = core::f32::math::sqrt(x * x + z * z).max(1e-6);
    let (sy, cy) = (x / level, z / level);
    [[cy, 0.0, -sy], [-y * sy, level, -y * cy], [level * sy, y, level * cy]]
}

/// How far the brows travel, metres: up the whole way, and forward when they frown.
const BROW_RISE: f32 = 0.0034;
const BROW_FORWARD: f32 = 0.0006;
/// With a blink the brows dip (a part of their way) and the eyeballs turn down (a tangent).
const BLINK_DIPS: f32 = 0.16;
const BLINK_TURNS_DOWN: f32 = 0.105;
/// The open lids follow the eyes up and down by this part of the eyes' angle.
const LIDS_FOLLOW: f32 = 0.5;

/// The bones of a face that does `doing`, in the order of [`BONES`], for a head bone at `head`.
pub fn pose(shape: Shape, doing: Doing, head: &Matrix) -> [Matrix; 5] {
    // What carries the head from its rest to where it is now.
    let carry = times(&inverse(&HEAD_REST), head);
    let lids = doing.lids.clamp(0.0, 1.0);

    let jaw_pivot = [JAW_REST[12], JAW_REST[13], JAW_REST[14]];
    let jaw = turned_about(about_x(doing.jaw), jaw_pivot);

    let [gx, gy, gz] = doing.gaze;
    let eyes = unit([gx, gy - BLINK_TURNS_DOWN * lids * gz, gz]);
    let [ex, ey, ez] = shape.eye;
    let eye = |x: f32| turned_about(towards(eyes), [x, ey, ez]);
    // The bone named left stands on the `-x` side.
    let (left, right) = (eye(-ex), eye(ex));

    // Looking down lowers an open lid; the angle is small, so its tangent will do.
    let follow = -LIDS_FOLLOW * (eyes[1] / eyes[2].max(0.5)) * (1.0 - lids);
    let axis = [0.0, shape.lids[0], shape.lids[1]];
    let lid = turned_about(about_x(shape.shut * lids + follow), axis);

    let brow = doing.brow - BLINK_DIPS * lids;
    let mut brows = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
    brows[13] = BROW_RISE * brow;
    brows[14] = BROW_FORWARD * (-brow).max(0.0);

    let place = |rest: &Matrix, shift: &Matrix| times(&times(rest, shift), &carry);
    [
        place(&JAW_REST, &jaw),
        place(&LEFT_EYE_REST, &left),
        place(&RIGHT_EYE_REST, &right),
        place(&SPARE_REST, &lid),
        place(&SPARE_REST, &brows),
    ]
}

/// The bones' places in mt_draw's array: the skeleton's order without its root.
fn found(bones: &DrawnBones<'_>, name: &str) -> Option<u32> {
    let skeleton = bones.skeleton();
    (1..skeleton.bone_count()).find(|&i| skeleton.bone_named(i, name)).map(|i| i - 1).filter(|&i| i < bones.count())
}

/// mt_draw's bones, after a ragdoll wrote a dead man's: the face of a man whose face moves.
pub fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    draw(ctx);
    Flow::Continue
}

fn draw(ctx: &mut Context<'_>) -> Option<()> {
    let bones = DrawnBones::at(ctx)?;
    let player = bones.player();
    let place = u32::try_from(player.carry_key()?.index / 3).ok()?;
    let thread = player.thread();
    let shape = shape_of(thread, faces::of_place(thread, place)?)?;
    let head = bones.get(found(&bones, "Head")?)?;
    let doing = if player.alive() {
        let ms = player.carry_time().0;
        let viewer = player.watcher_eye();
        let between = [0.0, shape.eye[1], shape.eye[2]];
        // The one looked at, in the head's rest space, from between the eyes.
        let seen = viewer.map(|eye| {
            let in_model = moved(eye, &inverse(&player.transform()));
            let rest = moved(in_model, &inverse(&times(&inverse(&HEAD_REST), &head)));
            core::array::from_fn(|i| rest[i] - between[i])
        });
        let said = face_speech::said(thread, place, ms, seen);
        let lids = blink(ms, place) * 1.06;
        Doing {
            jaw: said.jaw,
            brow: said.brow,
            lids: lids.max(RELAXED * (1.0 - lids)),
            gaze: seen.map_or(Doing::REST.gaze, |at| gaze(at, ms, place)),
        }
    } else {
        Doing::REST
    };
    for (name, matrix) in BONES.iter().zip(pose(shape, doing, &head)) {
        bones.set(found(&bones, name)?, matrix);
    }
    Some(())
}

#[cfg(test)]
mod tests;
