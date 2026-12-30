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
        for child in skeleton.bone(0).children {
            self.branch(skeleton, child, &Matrix::IDENTITY, readers, out);
        }
    }

    fn branch(&self, skeleton: &impl Skeleton, index: usize, parent: &Matrix, readers: Readers, out: &mut [Matrix]) {
        let bone = skeleton.bone(index);
        if !bone.computed_for.any_of(readers) {
            return;
        }
        let local = self.local(bone.track, bone.parts);
        let matrix = local.matrix().then(parent);
        for child in bone.children {
            self.branch(skeleton, child, &matrix, readers, out);
        }
        // its children hang on it unscaled
        out[index - 1] = self.sized(matrix, local.scale);
    }

    /// Every bone's matrix against its parent (0x3B2BF0).
    pub fn against_parents(&self, skeleton: &impl Skeleton, readers: Readers, out: &mut [Matrix]) {
        self.for_each_local(skeleton, readers, |index, matrix| out[index] = matrix);
    }

    /// Visit just the matrices this query produces. A render cache cannot read
    /// the other slots, which may never have been initialized.
    pub fn for_each_local(&self, skeleton: &impl Skeleton, readers: Readers, mut write: impl FnMut(usize, Matrix)) {
        for child in skeleton.bone(0).children {
            self.local_branch(skeleton, child, readers, &mut write);
        }
    }

    fn local_branch(&self, skeleton: &impl Skeleton, index: usize, readers: Readers, write: &mut impl FnMut(usize, Matrix)) {
        let bone = skeleton.bone(index);
        if !bone.computed_for.any_of(readers) {
            return;
        }
        let local = self.local(bone.track, bone.parts);
        write(index - 1, self.sized(local.matrix(), local.scale));
        for child in bone.children {
            self.local_branch(skeleton, child, readers, write);
        }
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
        let share = match weights {
            Weights::Shares => share(of_bone().map(|clip| clip.weight)),
            Weights::Amounts => None,
        };
        let (mut place, mut turn, mut scale) = (Vec3::ZERO, Sum::Nothing, Vec3::ONE);
        for clip in of_bone() {
            let bone = clip.clip.bone(track);
            let frame = clip.seconds * FRAMES_A_SECOND;
            place = place + bone.place(frame) * share.map_or(clip.weight, |share| clip.weight * share);
            turn = turn.with(Quaternion::from_angles(bone.angles(frame)), clip.weight);
            if self.scales == Scales::Mixed {
                let part = bone.scale(frame);
                let powered = |of: f32| trig::power(of, clip.weight);
                // the original rounds the powers of x and y, and z's only with what it multiplies
                scale.x *= powered(part.x) as f32;
                scale.y *= powered(part.y) as f32;
                scale.z = (powered(part.z) * f64::from(scale.z)) as f32;
            }
        }
        Local { place, turn: turn.turn(weights), scale }
    }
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
