//! What the clips that play make together (`bone_matrices_computer`): bone by bone, layer over layer.

use alloc::vec::Vec;

use engine_math::{Vec3, trig};

use crate::clip::{Clip, FRAMES_A_SECOND};
use crate::matrix::Matrix;
use crate::quaternion::{Quaternion, Sum, Weights};
use crate::skeleton::{Readers, Skeleton};

/// One clip as it plays.
#[derive(Clone, Copy, Debug)]
pub struct Playing<'a> {
    pub clip: Clip<'a>,
    /// The time of the clip.
    pub seconds: f32,
    pub weight: f32,
    /// Its layer: the lowest holds whole poses, whose weights share it; each other lies on those below.
    pub layer: u32,
    /// The parts of the body it plays on.
    pub parts: u32,
}

/// Whether a pose has the clips' scales, or leaves every bone as large as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scales {
    Mixed,
    Left,
}

/// A bone against its parent.
#[derive(Clone, Copy, Debug)]
struct Local {
    place: Vec3,
    turn: Quaternion,
    scale: Vec3,
}

/// A bone that a question asks for. Those asked stand parent before child, in the order the skeleton is walked in.
struct Asked {
    /// Its number in the skeleton.
    index: usize,
    track: u32,
    parts: u32,
    /// Where among those asked the bone it hangs on is; none for one that hangs on the object.
    parent: Option<usize>,
}

/// What one clip says of every bone asked, in columns: a clip is read from its first bone to its last once, and what is
/// worked out of a column (a turn of three angles) is worked out for all its bones side by side. A bone the clip does not
/// play on has noughts, which nobody reads.
#[derive(Default)]
struct Sampled {
    place: [Vec<f32>; 3],
    turn: [Vec<f32>; 4],
    scale: [Vec<f32>; 3],
}

impl Sampled {
    fn of(clip: &Playing<'_>, asked: &[Asked], scales: Scales) -> Self {
        let frame = clip.seconds * FRAMES_A_SECOND;
        let mut angles: [Vec<f32>; 3] = core::array::from_fn(|_| Vec::with_capacity(asked.len()));
        let mut sampled = Self::default();
        for column in sampled.place.iter_mut().chain(&mut sampled.scale) {
            column.reserve_exact(asked.len());
        }
        for bone in asked {
            let plays = clip.parts & bone.parts != 0;
            let values: [f32; 9] = match (plays, scales) {
                (false, _) => [0.0; 9],
                (true, Scales::Mixed) => clip.clip.bone(bone.track).values(frame),
                (true, Scales::Left) => {
                    let [px, py, pz, ax, ay, az]: [f32; 6] = clip.clip.bone(bone.track).values(frame);
                    [px, py, pz, ax, ay, az, 1.0, 1.0, 1.0]
                }
            };
            for (column, value) in sampled.place.iter_mut().chain(&mut angles).chain(&mut sampled.scale).zip(values) {
                column.push(value);
            }
        }
        sampled.turn = core::array::from_fn(|_| alloc::vec![0.0; asked.len()]);
        let [x, y, z, w] = &mut sampled.turn;
        Quaternion::from_angles_all([&angles[0], &angles[1], &angles[2]], [x, y, z, w]);
        sampled
    }

    fn place(&self, at: usize) -> Vec3 {
        Vec3::new(self.place[0][at], self.place[1][at], self.place[2][at])
    }

    fn turn(&self, at: usize) -> Quaternion {
        Quaternion { x: self.turn[0][at], y: self.turn[1][at], z: self.turn[2][at], w: self.turn[3][at] }
    }

    fn scale(&self, at: usize) -> Vec3 {
        Vec3::new(self.scale[0][at], self.scale[1][at], self.scale[2][at])
    }
}

/// The clips of one object at one moment.
pub struct Pose<'a> {
    /// Those with a weight, by layer, each layer's in the order given.
    playing: Vec<Playing<'a>>,
    /// How many layers the bones have: a clip of no weight counts here too.
    layers: u32,
    scales: Scales,
}

impl<'a> Pose<'a> {
    pub fn new(clips: impl Iterator<Item = Playing<'a>>, scales: Scales) -> Self {
        let mut playing: Vec<Playing<'a>> = Vec::with_capacity(clips.size_hint().0);
        let mut layers = 1;
        for clip in clips {
            layers = layers.max(clip.layer + 1);
            if clip.weight != 0.0 {
                // Usually only a handful of layers. Insert *after* ties so the
                // quaternion sum and the floating point additions keep their order.
                let at = playing.partition_point(|other| other.layer <= clip.layer);
                playing.insert(at, clip);
            }
        }
        Self { playing, layers, scales }
    }

    /// Every bone's matrix against the object, for those who read it (0x3B2B40); the others' are left as they are.
    pub fn against_object(&self, skeleton: &impl Skeleton, readers: Readers, out: &mut [Matrix]) {
        let asked = asked(skeleton, readers);
        let sampled = self.sampled(&asked);
        // its children hang on a bone unscaled
        let mut unscaled: Vec<Matrix> = Vec::with_capacity(asked.len());
        for (at, bone) in asked.iter().enumerate() {
            let local = self.local_of(&sampled, at, bone.parts);
            let matrix = local.matrix().then(bone.parent.map_or(&Matrix::IDENTITY, |parent| &unscaled[parent]));
            unscaled.push(matrix);
            out[bone.index - 1] = self.sized(matrix, local.scale);
        }
    }

    /// Every bone's matrix against its parent (0x3B2BF0).
    pub fn against_parents(&self, skeleton: &impl Skeleton, readers: Readers, out: &mut [Matrix]) {
        self.for_each_local(skeleton, readers, |index, matrix| out[index] = matrix);
    }

    /// Visit just the matrices this query produces. A render cache cannot read
    /// the other slots, which may never have been initialized.
    pub fn for_each_local(&self, skeleton: &impl Skeleton, readers: Readers, mut write: impl FnMut(usize, Matrix)) {
        let asked = asked(skeleton, readers);
        let sampled = self.sampled(&asked);
        for (at, bone) in asked.iter().enumerate() {
            let local = self.local_of(&sampled, at, bone.parts);
            write(bone.index - 1, self.sized(local.matrix(), local.scale));
        }
    }

    /// What each clip that plays says of the bones asked.
    fn sampled(&self, asked: &[Asked]) -> Vec<Sampled> {
        self.playing.iter().map(|clip| Sampled::of(clip, asked, self.scales)).collect()
    }

    /// A bone asked, against its parent, of what the clips say of it: as [`Pose::local`], which asks the clips itself.
    fn local_of(&self, sampled: &[Sampled], at: usize, parts: u32) -> Local {
        let mut above = 0;
        let mut layer = |number: u32| {
            let count = self.playing[above..].iter().take_while(|clip| clip.layer == number).count();
            let these = above..above + count;
            above += count;
            let weights = if number == 0 { Weights::Shares } else { Weights::Amounts };
            let of_bone = || these.clone().filter(|&clip| self.playing[clip].parts & parts != 0);
            self.mix(of_bone().map(|clip| {
                let said = &sampled[clip];
                (self.playing[clip].weight, said.place(at), said.turn(at), said.scale(at))
            }), of_bone().map(|clip| self.playing[clip].weight), weights)
        };
        let lowest = layer(0);
        (1..self.layers).map(layer).fold(lowest, |below, on| Local {
            place: on.place + below.place,
            turn: below.turn.joined(on.turn),
            scale: on.scale.scaled(below.scale),
        })
    }

    /// One bone's matrix against the object (0x3B28D0). Only the bone that hangs on the object is scaled, and what hangs
    /// on it with it (the original's way, kept).
    pub fn of_bone(&self, skeleton: &impl Skeleton, index: usize) -> Matrix {
        let bone = skeleton.bone(index);
        let local = self.local(bone.track, bone.parts);
        match bone.parent {
            Some(parent) if skeleton.bone(parent).parent.is_some() => {
                local.matrix().then(&self.of_bone(skeleton, parent))
            }
            _ => self.sized(local.matrix(), local.scale),
        }
    }

    fn sized(&self, matrix: Matrix, scale: Vec3) -> Matrix {
        match self.scales {
            Scales::Mixed => matrix.scaled(scale),
            Scales::Left => matrix,
        }
    }

    /// A bone against its parent: each layer's mix joined to those below it (0x3B23A0).
    fn local(&self, track: u32, parts: u32) -> Local {
        let mut above = &self.playing[..];
        let mut layer = |number: u32| {
            let count = above.iter().take_while(|clip| clip.layer == number).count();
            let (these, others) = above.split_at(count);
            above = others;
            self.mixed(these, track, parts, if number == 0 { Weights::Shares } else { Weights::Amounts })
        };
        let lowest = layer(0);
        (1..self.layers).map(layer).fold(lowest, |below, on| Local {
            place: on.place + below.place,
            turn: below.turn.joined(on.turn),
            scale: on.scale.scaled(below.scale),
        })
    }

    /// One layer of a bone (0x3B2050).
    fn mixed(&self, layer: &[Playing<'a>], track: u32, parts: u32, weights: Weights) -> Local {
        let of_bone = || layer.iter().filter(|clip| clip.parts & parts != 0);
        let said = of_bone().map(|clip| {
            let bone = clip.clip.bone(track);
            let frame = clip.seconds * FRAMES_A_SECOND;
            let scale = if self.scales == Scales::Mixed { bone.scale(frame) } else { Vec3::ONE };
            (clip.weight, bone.place(frame), Quaternion::from_angles(bone.angles(frame)), scale)
        });
        self.mix(said, of_bone().map(|clip| clip.weight), weights)
    }

    /// One layer of a bone, of what each of the layer's clips that play on it says: its weight, the bone's place, its
    /// turn and its scale.
    fn mix(
        &self,
        said: impl Iterator<Item = (f32, Vec3, Quaternion, Vec3)>,
        of_each: impl Iterator<Item = f32>,
        weights: Weights,
    ) -> Local {
        let share = match weights {
            Weights::Shares => share(of_each),
            Weights::Amounts => None,
        };
        let (mut place, mut turn, mut scale) = (Vec3::ZERO, Sum::Nothing, Vec3::ONE);
        for (weight, at, turned, part) in said {
            place = place + at * share.map_or(weight, |share| weight * share);
            turn = turn.with(turned, weight);
            if self.scales == Scales::Mixed {
                // a bone as large as it is stays so at any weight: one to any power is one, to the last bit
                let powered = |of: f32| if of == 1.0 && weight.is_finite() { 1.0 } else { trig::power(of, weight) };
                // the original rounds the powers of x and y, and z's only with what it multiplies
                scale.x *= powered(part.x) as f32;
                scale.y *= powered(part.y) as f32;
                scale.z = (powered(part.z) * f64::from(scale.z)) as f32;
            }
        }
        Local { place, turn: turn.turn(weights), scale }
    }
}

/// The bones a question asks for, parent before child: a bone nobody reads is left out with all that hangs on it.
fn asked(skeleton: &impl Skeleton, readers: Readers) -> Vec<Asked> {
    fn branch(skeleton: &impl Skeleton, index: usize, parent: Option<usize>, readers: Readers, out: &mut Vec<Asked>) {
        let bone = skeleton.bone(index);
        if !bone.computed_for.any_of(readers) {
            return;
        }
        let at = out.len();
        out.push(Asked { index, track: bone.track, parts: bone.parts, parent });
        for child in bone.children {
            branch(skeleton, child, Some(at), readers, out);
        }
    }
    let mut out = Vec::new();
    for child in skeleton.bone(0).children {
        branch(skeleton, child, None, readers, &mut out);
    }
    out
}

/// What makes a whole of the weights of a layer of shares, unless they are one already (0x3B223D).
fn share(weights: impl Iterator<Item = f32>) -> Option<f32> {
    /// How near one is one.
    const NEAR: f32 = 1.0e-5;
    let sum = weights.fold(0.0, |sum, weight| weight + sum);
    let sum = if 0.0 >= sum { 1.0 } else { sum };
    // a sum that is no number is no whole either
    let whole = NEAR > (sum - 1.0).abs();
    (!whole).then(|| 1.0 / sum)
}

impl Local {
    /// Its turn and then its place.
    fn matrix(&self) -> Matrix {
        Matrix::turned(self.turn).then(&Matrix::at(self.place))
    }
}

/// Matrices against their parents made matrices against the object, in place (0x3B2C90).
pub fn against_object(skeleton: &impl Skeleton, readers: Readers, matrices: &mut [Matrix]) {
    fn branch(skeleton: &impl Skeleton, index: usize, parent: &Matrix, readers: Readers, matrices: &mut [Matrix]) {
        let bone = skeleton.bone(index);
        if !bone.computed_for.any_of(readers) {
            return;
        }
        let matrix = matrices[index - 1].then(parent);
        matrices[index - 1] = matrix;
        for child in bone.children {
            branch(skeleton, child, &matrix, readers, matrices);
        }
    }
    for child in skeleton.bone(0).children {
        branch(skeleton, child, &Matrix::IDENTITY, readers, matrices);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;
    use crate::skeleton::Bone;

    /// A body whose bone `n` hangs on bone `n / 3`, each on its own track, every other one in a second part.
    struct Body(usize);

    impl Skeleton for Body {
        fn bone(&self, index: usize) -> Bone {
            let children = (3 * index).max(1)..(3 * index + 3).min(self.0 + 1);
            Bone {
                parent: (index > 0).then_some(index / 3),
                children: if children.start < children.end { children } else { 0..0 },
                parts: 1 << (index % 2),
                track: index.saturating_sub(1) as u32,
                computed_for: Readers(if index % 11 == 7 { 2 } else { 3 }),
            }
        }
    }

    /// The clips of the game, where a folder of them is named; the questions of many bones are the answers of each bone
    /// asked alone, to the last bit.
    #[test]
    fn columns_say_what_each_bone_says_alone() {
        let Some(folder) = std::env::var_os("ANIMATION_CLIPS") else { return };
        let mut clips: Vec<Vec<u8>> =
            std::fs::read_dir(folder).unwrap().map(|entry| std::fs::read(entry.unwrap().path()).unwrap()).collect();
        clips.sort();
        let bones = |bytes: &[u8]| u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let clips: Vec<&Vec<u8>> = clips.iter().filter(|bytes| bones(bytes) == 70).take(48).collect();
        assert!(clips.len() > 6);
        let body = Body(70);
        let mut seed = 0x9E37_79B9_u32;
        let mut next = move |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % below
        };
        for round in 0..300 {
            let count = 1 + next(6) as usize;
            let playing: Vec<Playing<'_>> = (0..count)
                .map(|_| Playing {
                    clip: Clip::new(clips[next(clips.len() as u32) as usize]),
                    seconds: next(900) as f32 * 0.0037,
                    weight: [0.0, 1.0, 0.25, 0.6][next(4) as usize],
                    layer: next(3),
                    parts: 1 + next(3),
                })
                .collect();
            for scales in [Scales::Left, Scales::Mixed] {
                let pose = Pose::new(playing.iter().copied(), scales);
                let readers = Readers(1 + (round % 2) as u8);
                let mut all = std::vec![Matrix::IDENTITY; 70];
                pose.against_parents(&body, readers, &mut all);
                for bone in asked(&body, readers) {
                    let alone = pose.local(bone.track, bone.parts);
                    let alone = pose.sized(alone.matrix(), alone.scale);
                    let bits = |matrix: &Matrix| matrix.0.map(|row| row.map(f32::to_bits));
                    assert_eq!(bits(&all[bone.index - 1]), bits(&alone), "round {round}, bone {}", bone.index);
                }
            }
        }
    }
}
