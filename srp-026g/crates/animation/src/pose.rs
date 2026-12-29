//! What the clips that play make together (`bone_matrices_computer`): bone by bone, layer over layer.

use alloc::vec::Vec;
use core::mem;

use engine_math::{Vec3, trig};

use crate::clip::{Clip, FRAMES_A_SECOND, Sampler};
use crate::lanes::{Four, LANES, Lanes, ONE};
use crate::matrix::Matrix;
use crate::quaternion::{Quaternion, Sum, Weights};
use crate::skeleton::{Asked, BoneSet, Readers, Skeleton, Sought, ask};
use crate::turns::Turns;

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

/// One that plays, with what is read of it once for all bones.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Voice<'a> {
    pub(crate) sampler: Sampler<'a>,
    pub(crate) weight: f32,
    pub(crate) parts: u32,
    layer: u32,
    clip: Clip<'a>,
    frame: f32,
}

/// What poses need memory for while they are worked out, kept from one to the next: a thread that has one asks its process
/// for none any more after its first few poses.
#[derive(Debug, Default)]
pub struct Room {
    playing: Vec<Voice<'static>>,
    /// The bones asked, parent before child.
    asked: Vec<Asked>,
    /// The same as a clip has them.
    order: Vec<Sought>,
    /// And each against its parent, by its number in the skeleton.
    locals: Vec<Local>,
    unscaled: Vec<Matrix>,
}

/// The memory of a list whose clips may go.
fn emptied<'b>(mut playing: Vec<Voice<'_>>) -> Vec<Voice<'b>> {
    playing.clear();
    // an empty list of the same things made of another: the standard library makes it in place
    playing.into_iter().map(|_| unreachable!("an empty list")).collect()
}

/// The clips of one object at one moment, and the questions they are asked.
pub struct Pose<'r, 'a> {
    clips: Clips<'a>,
    room: &'r mut Room,
}

impl Drop for Pose<'_, '_> {
    fn drop(&mut self) {
        self.room.playing = emptied(mem::take(&mut self.clips.playing));
    }
}

pub(crate) struct Clips<'a> {
    /// Those with a weight, by layer, each layer's in the order given.
    playing: Vec<Voice<'a>>,
    /// How many layers the bones have: a clip of no weight counts here too.
    layers: u32,
    pub(crate) scales: Scales,
}

// The questions stay functions of their own: inside a caller that is compiled for size they would be too, and copy each matrix
// a word at a time.
impl<'r, 'a> Pose<'r, 'a> {
    pub fn new(clips: impl Iterator<Item = Playing<'a>>, scales: Scales, room: &'r mut Room) -> Self {
        let mut playing: Vec<Voice<'a>> = emptied(mem::take(&mut room.playing));
        playing.reserve(clips.size_hint().0);
        let mut layers = 1;
        for Playing { clip, seconds, weight, layer, parts } in clips {
            layers = layers.max(layer + 1);
            if weight != 0.0 {
                // Usually only a handful of layers. Insert *after* ties so the
                // quaternion sum and the floating point additions keep their order.
                let at = playing.partition_point(|other| other.layer <= layer);
                let sampler = Sampler::new(clip, seconds);
                playing.insert(at, Voice { sampler, weight, parts, layer, clip, frame: seconds * FRAMES_A_SECOND });
            }
        }
        Self { clips: Clips { playing, layers, scales }, room }
    }

    /// Every bone's matrix against the object, for those who read it (0x3B2B40); the others' are left as they are.
    #[inline(never)]
    #[optimize(speed)]
    pub fn against_object(&mut self, skeleton: &impl Skeleton, readers: Readers, out: &mut [Matrix]) {
        let Room { asked, order, unscaled, locals, .. } = &mut *self.room;
        ask(skeleton, readers, asked);
        locals.resize(out.len(), Local::UNMOVED);
        self.clips.each_local(asked, order, |bone, local| locals[bone.index - 1] = *local);
        // its children hang on a bone unscaled
        unscaled.clear();
        for &Asked { bone: Sought { index, .. }, parent, .. } in &*asked {
            let local = &locals[index - 1];
            let matrix = local.matrix().then(parent.map_or(&Matrix::IDENTITY, |parent| &unscaled[parent]));
            unscaled.push(matrix);
            out[index - 1] = self.clips.sized(matrix, local.scale);
        }
    }

    /// Every bone's matrix against its parent (0x3B2BF0).
    pub fn against_parents(&mut self, skeleton: &impl Skeleton, readers: Readers, out: &mut [Matrix]) {
        self.for_each_local(skeleton, readers, |index, matrix| out[index] = matrix);
    }

    /// Visit just the matrices this query produces. A render cache cannot read
    /// the other slots, which may never have been initialized.
    #[inline(never)]
    #[optimize(speed)]
    pub fn for_each_local(&mut self, skeleton: &impl Skeleton, readers: Readers, mut write: impl FnMut(usize, Matrix)) {
        let Room { asked, order, .. } = &mut *self.room;
        ask(skeleton, readers, asked);
        self.clips.each_local(asked, order, |bone, local| {
            write(bone.index - 1, self.clips.sized(local.matrix(), local.scale));
        });
    }

    /// As [`Pose::for_each_local`], for the picture alone: without the bones `left_out`, faster, and another matrix than a
    /// bullet meets by less than a hundredth of a millimetre at a metre. With the clips' scales it is the same.
    #[inline(never)]
    #[optimize(speed)]
    pub fn for_each_shown(
        &mut self,
        skeleton: &impl Skeleton,
        readers: Readers,
        left_out: &BoneSet,
        mut write: impl FnMut(usize, Matrix),
    ) {
        if self.clips.scales == Scales::Mixed {
            return self.for_each_local(skeleton, readers, |at, matrix| {
                if !left_out.has(at + 1) {
                    write(at, matrix);
                }
            });
        }
        let Room { asked, order, .. } = &mut *self.room;
        ask(skeleton, readers, asked);
        self.clips.order(asked, left_out, order);
        for bones in order.chunks(LANES) {
            let (locals, doubtful) = self.clips.shown(&Four::of(bones));
            let (rows, doubtful) = (locals.rows(), doubtful.to_bitmask() as u32);
            for (lane, bone) in bones.iter().enumerate() {
                let matrix = if doubtful >> lane & 1 == 0 {
                    Matrix([rows[0][lane], rows[1][lane], rows[2][lane], rows[3][lane]].map(Lanes::to_array))
                } else {
                    self.clips.local(bone.track, bone.parts).matrix()
                };
                write(bone.index - 1, matrix);
            }
        }
    }

    /// One bone's matrix against the object (0x3B28D0). Only the bone that hangs on the object is scaled, and what hangs
    /// on it with it (the original's way, kept).
    pub fn of_bone(&self, skeleton: &impl Skeleton, index: usize) -> Matrix {
        let bone = skeleton.bone(index);
        let local = self.clips.local(bone.track, bone.parts);
        match skeleton.parent(index) {
            Some(parent) if skeleton.parent(parent).is_some() => local.matrix().then(&self.of_bone(skeleton, parent)),
            _ => self.clips.sized(local.matrix(), local.scale),
        }
    }
}

#[cfg(test)]
impl Pose<'_, '_> {
    /// How many of the bones last asked the picture leaves to the other way.
    pub(crate) fn doubtful(&self) -> u32 {
        let of = |bones| self.clips.shown(&Four::of(bones)).1.to_bitmask().count_ones();
        self.room.order.chunks(LANES).map(of).sum()
    }
}

impl<'a> Clips<'a> {
    /// Its layers from the lowest up, and how the weights in each are meant. One of no clip is there too.
    pub(crate) fn layers(&self) -> impl Iterator<Item = (Weights, &[Voice<'a>])> {
        let mut above = &self.playing[..];
        (0..self.layers).map(move |number| {
            let count = above.iter().take_while(|clip| clip.layer == number).count();
            let (these, others) = above.split_at(count);
            above = others;
            (if number == 0 { Weights::Shares } else { Weights::Amounts }, these)
        })
    }

    /// The bones asked but those `left_out`, in the order in which the first clip has their curves, and so all clips of one body: each clip is read
    /// from its start to its end, as a processor reads ahead.
    #[optimize(speed)]
    fn order(&self, asked: &[Asked], left_out: &BoneSet, order: &mut Vec<Sought>) {
        const NOBODY: u8 = u8::MAX;
        order.clear();
        order.reserve(asked.len());
        let (mut places, mut end) = ([NOBODY; 256], 0);
        for (n, asked) in asked.iter().enumerate().filter(|(_, asked)| !left_out.has(asked.bone.index)) {
            let place = self.playing.first().map_or(places.len(), |clip| clip.sampler.bone(asked.bone.track));
            match places.get_mut(place) {
                Some(free) if *free == NOBODY && n < usize::from(NOBODY) => {
                    *free = n as u8;
                    end = end.max(place + 1);
                }
                // more bones than there are places, or two of one curve: anywhere
                _ => order.push(asked.bone),
            }
        }
        order.extend(places[..end].iter().filter(|&&n| n != NOBODY).map(|&n| asked[usize::from(n)].bone));
    }

    /// The bones asked against their parents, in no order of theirs.
    #[inline(always)]
    fn each_local(&self, asked: &[Asked], order: &mut Vec<Sought>, mut answer: impl FnMut(&Sought, &Local)) {
        self.order(asked, &BoneSet::NONE, order);
        for bones in order.chunks(LANES) {
            let locals = self.locals(&Four::of(bones));
            for (bone, local) in bones.iter().zip(&locals) {
                answer(bone, local);
            }
        }
    }

    fn sized(&self, matrix: Matrix, scale: Vec3) -> Matrix {
        match self.scales {
            Scales::Mixed => matrix.scaled(scale),
            Scales::Left => matrix,
        }
    }

    /// Four bones against their parents: each has the bits [`Clips::local`] gives it. A clip is read for all four at once.
    #[optimize(speed)]
    fn locals(&self, four: &Four<'_>) -> [Local; LANES] {
        let mut locals = [Local::UNMOVED; LANES];
        for (number, (weights, clips)) in self.layers().enumerate() {
            // a lane past the last bone has no part, and so no clip
            let mut mixes: [Mix; LANES] =
                core::array::from_fn(|lane| Mix::of(clips, four.bones.get(lane).map_or(0, |bone| bone.parts), weights));
            for clip in clips {
                let played = four.played(clip.parts);
                let Some(tracks) = four.tracks(played) else { continue };
                let [px, py, pz, ax, ay, az, sx, sy, sz] = match self.scales {
                    Scales::Mixed => clip.sampler.four(tracks),
                    Scales::Left => {
                        let [px, py, pz, ax, ay, az] = clip.sampler.four(tracks);
                        [px, py, pz, ax, ay, az, ONE, ONE, ONE]
                    }
                };
                let turns = Turns::from_angles([ax, ay, az]);
                for (lane, mix) in mixes.iter_mut().enumerate().filter(|&(lane, _)| played.test(lane)) {
                    let place = Vec3::new(px[lane], py[lane], pz[lane]);
                    mix.add(clip.weight, place, turns.lane(lane), Vec3::new(sx[lane], sy[lane], sz[lane]), self.scales);
                }
            }
            for ((local, mix), _) in locals.iter_mut().zip(&mixes).zip(four.bones) {
                let on = mix.local(weights);
                *local = if number == 0 { on } else { local.under(on) };
            }
        }
        locals
    }

    /// A bone against its parent: each layer's mix joined to those below it (0x3B23A0).
    fn local(&self, track: u32, parts: u32) -> Local {
        let layers = self.layers().map(|(weights, clips)| self.mixed(clips, track, parts, weights));
        layers.reduce(Local::under).unwrap_or(Local::UNMOVED)
    }

    /// One layer of a bone (0x3B2050).
    fn mixed(&self, layer: &[Voice<'a>], track: u32, parts: u32, weights: Weights) -> Local {
        let mut mix = Mix::of(layer, parts, weights);
        for clip in layer.iter().filter(|clip| clip.parts & parts != 0) {
            let bone = clip.clip.bone(track);
            let scale = if self.scales == Scales::Mixed { bone.scale(clip.frame) } else { Vec3::ONE };
            mix.add(clip.weight, bone.place(clip.frame), Quaternion::from_angles(bone.angles(clip.frame)), scale, self.scales);
        }
        mix.local(weights)
    }
}

/// One layer of one bone while its clips are laid together.
struct Mix {
    share: Option<f32>,
    place: Vec3,
    turn: Sum,
    scale: Vec3,
}

impl Mix {
    /// Before the first of the layer's clips; `parts` are the bone's.
    fn of(layer: &[Voice<'_>], parts: u32, weights: Weights) -> Self {
        let share = match weights {
            Weights::Shares => share(layer.iter().filter(|clip| clip.parts & parts != 0).map(|clip| clip.weight)),
            Weights::Amounts => None,
        };
        Self { share, place: Vec3::ZERO, turn: Sum::Nothing, scale: Vec3::ONE }
    }

    /// The next clip that plays on it: where that has the bone, how it is turned and how large it is.
    fn add(&mut self, weight: f32, place: Vec3, turn: Quaternion, scale: Vec3, scales: Scales) {
        self.place = self.place + place * self.share.map_or(weight, |share| weight * share);
        self.turn = self.turn.with(turn, weight);
        if scales == Scales::Mixed {
            // a bone as large as it is stays so at any weight: one to any power is one, to the last bit
            let powered = |of: f32| if of == 1.0 && weight.is_finite() { 1.0 } else { trig::power(of, weight) };
            // the original rounds the powers of x and y, and z's only with what it multiplies
            self.scale.x *= powered(scale.x) as f32;
            self.scale.y *= powered(scale.y) as f32;
            self.scale.z = (powered(scale.z) * f64::from(self.scale.z)) as f32;
        }
    }

    fn local(&self, weights: Weights) -> Local {
        Local { place: self.place, turn: self.turn.turn(weights), scale: self.scale }
    }
}

/// How near one the weights of a layer of shares are one.
pub(crate) const NEAR_A_WHOLE: f32 = 1.0e-5;

/// What makes a whole of the weights of a layer of shares, unless they are one already (0x3B223D).
fn share(weights: impl Iterator<Item = f32>) -> Option<f32> {
    let sum = weights.fold(0.0, |sum, weight| weight + sum);
    let sum = if 0.0 >= sum { 1.0 } else { sum };
    // a sum that is no number is no whole either
    let whole = NEAR_A_WHOLE > (sum - 1.0).abs();
    (!whole).then(|| 1.0 / sum)
}

impl Local {
    const UNMOVED: Self = Self { place: Vec3::ZERO, turn: Quaternion::IDENTITY, scale: Vec3::ONE };

    /// This with the next layer laid on it.
    fn under(self, on: Self) -> Self {
        Self { place: on.place + self.place, turn: self.turn.joined(on.turn), scale: on.scale.scaled(self.scale) }
    }

    /// Its turn and then its place.
    fn matrix(&self) -> Matrix {
        Matrix::turned(self.turn).then(&Matrix::at(self.place))
    }
}

/// Matrices against their parents made matrices against the object, in place (0x3B2C90).
#[inline(never)]
#[optimize(speed)]
pub fn against_object(skeleton: &impl Skeleton, readers: Readers, matrices: &mut [Matrix], room: &mut Room) {
    let Room { asked, .. } = room;
    ask(skeleton, readers, asked);
    for &Asked { bone: Sought { index, .. }, parent, .. } in &*asked {
        let parent = parent.map_or(&Matrix::IDENTITY, |parent| &matrices[asked[parent].bone.index - 1]);
        matrices[index - 1] = matrices[index - 1].then(parent);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;
    use crate::skeleton::Bone;

    /// A body whose bone `n` hangs on bone `n / 3`, each on its own track, every other one in a second part.
    pub(crate) struct Body(pub(crate) usize);

    impl Skeleton for Body {
        fn bone(&self, index: usize) -> Bone {
            let children = (3 * index).max(1)..(3 * index + 3).min(self.0 + 1);
            Bone {
                children: if children.start < children.end { children } else { 0..0 },
                parts: 1 << (index % 2),
                track: index.saturating_sub(1) as u32,
                computed_for: Readers(if index % 11 == 7 { 2 } else { 3 }),
            }
        }

        fn parent(&self, index: usize) -> Option<usize> {
            (index > 0).then_some(index / 3)
        }
    }

    /// Numbers that look like chance, the same each time.
    pub(crate) struct Numbers(u32);

    impl Numbers {
        pub(crate) fn new() -> Self {
            Self(0x9E37_79B9)
        }

        pub(crate) fn below(&mut self, below: u32) -> u32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) % below
        }

        pub(crate) fn one(&mut self) -> f32 {
            self.below(1 << 24) as f32 / (1 << 24) as f32
        }
    }

    /// The body's clips of the game, where a folder of cooked clips is named.
    pub(crate) fn clips() -> Vec<Vec<u8>> {
        let Some(folder) = std::env::var_os("ANIMATION_CLIPS") else { return Vec::new() };
        let mut clips: Vec<Vec<u8>> =
            std::fs::read_dir(folder).unwrap().map(|entry| std::fs::read(entry.unwrap().path()).unwrap()).collect();
        clips.retain(|bytes| bytes[4..8] == 70_u32.to_le_bytes());
        clips.sort();
        assert!(clips.len() > 6);
        clips
    }

    /// The questions of many bones are the answers of each bone asked alone, to the last bit.
    #[test]
    fn four_at_once_say_what_each_bone_says_alone() {
        let clips = clips();
        let (body, mut next, mut room) = (Body(70), Numbers::new(), Room::default());
        for round in 0..if clips.is_empty() { 0 } else { 600 } {
            let playing: Vec<Playing<'_>> = (0..=next.below(6))
                .map(|_| Playing {
                    clip: Clip::new(&clips[next.below(clips.len() as u32) as usize]),
                    seconds: next.below(900) as f32 * 0.0037,
                    weight: [0.0, 1.0, 0.25, 0.6][next.below(4) as usize],
                    layer: next.below(3),
                    parts: 1 + next.below(3),
                })
                .collect();
            for scales in [Scales::Left, Scales::Mixed] {
                let mut pose = Pose::new(playing.iter().copied(), scales, &mut room);
                let readers = Readers(1 + (round % 2) as u8);
                let mut all = std::vec![Matrix::IDENTITY; 70];
                pose.against_parents(&body, readers, &mut all);
                assert!(pose.room.asked.len() > 40);
                for Asked { bone, .. } in &pose.room.asked {
                    let alone = pose.clips.local(bone.track, bone.parts);
                    let alone = pose.clips.sized(alone.matrix(), alone.scale);
                    let bits = |matrix: &Matrix| matrix.0.map(|row| row.map(f32::to_bits));
                    assert_eq!(bits(&all[bone.index - 1]), bits(&alone), "round {round}, bone {}", bone.index);
                }
            }
        }
    }

    #[test]
    fn a_room_keeps_its_memory() {
        let mut room = Room { playing: Vec::with_capacity(9), ..Room::default() };
        let was = room.playing.as_ptr();
        drop(Pose::new(core::iter::empty(), Scales::Left, &mut room));
        assert_eq!((room.playing.as_ptr(), room.playing.capacity()), (was, 9));
    }
}
