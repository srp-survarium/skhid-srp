//! The bones as the picture draws them: the pose of [`crate::pose`] worked out four bones at a time in single precision. It
//! gives other last bits than that one, which a bullet meets, and stays within a hundredth of a millimetre at a metre of it
//! (the test below measures how near). A bone where the two could take different ways round is given to that one.

use core::simd::cmp::{SimdPartialEq, SimdPartialOrd};
use core::simd::num::SimdFloat;
use core::simd::{Select, f32x4, u32x4};

use crate::lanes::{Four, LANES, Lanes, ONE, Which, ZERO, put, turned_over};
use crate::pose::{Clips, Voice};
use crate::quaternion::{LEAST, NEAR_IN_A_LINE, Weights};
use crate::turns::Turns;

const NONE: Which = Which::splat(false);
const TWO: Lanes = f32x4::splat(2.0);
const SIGN: u32x4 = u32x4::splat(1 << 31);

/// Four bones against their parents.
#[derive(Clone, Copy)]
pub(crate) struct Locals {
    place: [Lanes; 3],
    turn: Turns,
}

/// A polynomial of `x`, its constant first.
#[inline(always)]
fn polynomial<const N: usize>(x: Lanes, terms: [Lanes; N]) -> Lanes {
    let mut sum = terms[N - 1];
    for &term in terms[..N - 1].iter().rev() {
        sum = sum * x + term;
    }
    sum
}

/// The same number in each lane, for each of these.
const fn all<const N: usize>(numbers: [f32; N]) -> [Lanes; N] {
    let mut lanes = [ZERO; N];
    let mut at = 0;
    while at < N {
        lanes[at] = Lanes::splat(numbers[at]);
        at += 1;
    }
    lanes
}

/// The sines and the cosines of halves of angles, and which angles are so large that these are not good.
#[optimize(speed)]
fn half_waves(angles: Lanes) -> (Lanes, Lanes, Which) {
    /// Added and taken away again it leaves a whole number, which is in its sum's last bits.
    const ROUND: Lanes = f32x4::splat(12_582_912.0);
    /// A quarter of a turn in three parts: a small whole number times each of the first two is exact.
    const QUARTER: [f32; 3] = [1.570_312_5, 4.837_513e-4, 7.549_79e-8];
    const LARGE: Lanes = f32x4::splat(200.0);
    let half = angles * Lanes::splat(0.5);
    let sum = half * Lanes::splat(core::f32::consts::FRAC_2_PI) + ROUND;
    let (quarters, whole) = (sum.to_bits(), sum - ROUND);
    let [much, more, rest] = QUARTER.map(Lanes::splat);
    let left = half - whole * much - whole * more - whole * rest;
    let squared = left * left;
    let of = Lanes::splat;
    let sine = left + left * squared * ((of(-1.951_529_6e-4) * squared + of(8.332_161e-3)) * squared + of(-1.666_665_5e-1));
    let cosine = ONE - squared * of(0.5)
        + squared * squared * ((of(2.443_315_7e-5) * squared + of(-1.388_731_6e-3)) * squared + of(4.166_664_6e-2));
    let odd = (quarters & u32x4::splat(1)).simd_ne(u32x4::splat(0));
    let turned = |wave: Lanes, quarters: u32x4| signed(wave, Lanes::from_bits(quarters << u32x4::splat(30)));
    let (sine, cosine) = (odd.select(cosine, sine), odd.select(sine, cosine));
    (turned(sine, quarters), turned(cosine, quarters + u32x4::splat(1)), !angles.abs().simd_le(LARGE))
}

/// sin(`part` · a) / sin(a), where the cosine of a is 1 - `short`: how much of a turn there is in one that is `part` of the way
/// round to it. Both from 0 to 1, where this is within 3e-7. Fitted for the least worst error to the form its series has.
#[optimize(speed)]
fn share_of_arc(part: Lanes, short: Lanes) -> Lanes {
    let squared = part * part;
    let series = polynomial(short, [
        const { Lanes::splat(0.333_370_95) },
        polynomial(squared, const { all([0.132_391_5, -0.033_159_435]) }),
        polynomial(squared, const { all([0.064_882_92, -0.022_941_696, 0.001_813_86]) }),
        polynomial(squared, const { all([-0.003_898_788_5, -0.000_117_468_6, 0.000_835_084_9, -0.001_561_241_8]) }),
        polynomial(squared, const { all([0.068_583_15, -0.028_553_447, 0.000_599_016_14, 0.005_645_487_5]) }),
        polynomial(squared, const { all([-0.051_527_895, 0.022_464_88, 0.000_878_123_33, -0.006_979_086]) }),
        polynomial(squared, const { all([0.026_993_837, -0.012_859_621, 0.000_396_025_34, 0.002_743_331_5]) }),
    ]);
    part + part * (ONE - squared) * short * series
}

impl Turns {
    /// Of the angles clips keep, as [`Turns::from_angles`], and which of them are too large for that.
    fn drawn([x, y, z]: [Lanes; 3]) -> (Self, Which) {
        let ((sx, cx, wide_x), (sy, cy, wide_y), (sz, cz, wide_z)) = (half_waves(x), half_waves(y), half_waves(z));
        (Self::of_waves([(sx, cx), (sy, cy), (sz, cz)]), wide_x | wide_y | wide_z)
    }

    /// Made as long as a turn is, from nearly that.
    fn unit(self) -> Self {
        let by = Lanes::splat(1.5) - self.dot(self) * Lanes::splat(0.5);
        self.each(self, |of, _| of * by)
    }

    /// From this turn to another, `part` of the shorter way round ([`Quaternion::towards`](crate::quaternion::Quaternion::towards)),
    /// and for which of the four the other way may choose otherwise: where both ways round are nearly as long, where a
    /// straight line is only just near enough, or where the part is none of a way.
    #[optimize(speed)]
    fn towards(self, to: Self, part: Lanes) -> (Self, Which) {
        const LINE: Lanes = f32x4::splat(NEAR_IN_A_LINE);
        let dot = self.dot(to);
        let cosine = dot.abs();
        let short = LINE.simd_gt(cosine).select(ONE - cosine, ZERO);
        let from_part = share_of_arc(ONE - part, short);
        let to_part = signed(share_of_arc(part, short), dot);
        let sure = sure(cosine, part) & (cosine - LINE).abs().simd_ge(Lanes::splat(1.0e-6));
        (self.each(to, |from, to| from * from_part + to * to_part), !sure)
    }

    /// `part` of this turn, the shorter way round, and where that may be the longer one: from no turn at all to this, and
    /// never in a straight line.
    #[optimize(speed)]
    fn part(self, part: Lanes) -> (Self, Which) {
        let cosine = self.w.abs();
        let short = ONE - cosine;
        let to_part = signed(share_of_arc(part, short), self.w);
        let Self { x, y, z, w } = self.each(self, |of, _| of * to_part);
        (Self { x, y, z, w: w + share_of_arc(ONE - part, short) }, !sure(cosine, part))
    }
}

/// A number with its sign changed where another is below nought.
fn signed(number: Lanes, by: Lanes) -> Lanes {
    Lanes::from_bits(number.to_bits() ^ by.to_bits() & SIGN)
}

/// Whether one way round is the shorter beyond doubt, by the cosine between two turns, and the part one of a way.
fn sure(cosine: Lanes, part: Lanes) -> Which {
    const EVEN: Lanes = f32x4::splat(1.0e-4);
    cosine.simd_ge(EVEN) & part.simd_ge(ZERO) & part.simd_le(ONE + EVEN)
}

impl Locals {
    const UNMOVED: Self = Self { place: [ZERO; 3], turn: Turns::NONE };

    /// This with the next layer laid on it.
    fn under(self, on: Self) -> Self {
        let [(x, on_x), (y, on_y), (z, on_z)] = [0, 1, 2].map(|axis| (self.place[axis], on.place[axis]));
        Self { place: [on_x + x, on_y + y, on_z + z], turn: self.turn.joined(on.turn) }
    }

    /// The rows of their matrices, of each row four bones'.
    #[inline(always)]
    pub(crate) fn rows(self) -> [[Lanes; LANES]; 4] {
        let Turns { x, y, z, w } = self.turn;
        let (xx, yy, zz) = (x * x, y * y, z * z);
        let (xy, xz, yz) = (y * x, z * x, z * y);
        let (wx, wy, wz) = (w * x, w * y, w * z);
        let [px, py, pz] = self.place;
        [
            turned_over([ONE - (zz + yy) * TWO, (xy - wz) * TWO, (wy + xz) * TWO, ZERO]),
            turned_over([(wz + xy) * TWO, ONE - (zz + xx) * TWO, (yz - wx) * TWO, ZERO]),
            turned_over([(xz - wy) * TWO, (wx + yz) * TWO, ONE - (yy + xx) * TWO, ZERO]),
            turned_over([px, py, pz, ONE]),
        ]
    }
}

/// One layer of four bones; none that no clip of it plays on. The places have the other way's bits.
#[optimize(speed)]
fn mixed(layer: &[Voice<'_>], four: &Four<'_>, weights: Weights, doubtful: &mut Which) -> Option<Locals> {
    let share = match weights {
        Weights::Amounts => ONE,
        Weights::Shares => {
            let sum = layer.iter().fold(ZERO, |sum, clip| {
                sum + four.played(clip.parts).select(Lanes::splat(clip.weight), ZERO)
            });
            let whole = ZERO.simd_ge(sum) | Lanes::splat(crate::pose::NEAR_A_WHOLE).simd_gt((sum - ONE).abs());
            whole.select(ONE, ONE / sum)
        }
    };
    let Locals { mut place, mut turn } = Locals::UNMOVED;
    // how much the turns so far weigh together, and which bones have had one, two and more of them
    let (mut before, mut one, mut two, mut more) = (ZERO, NONE, NONE, NONE);
    let mut plays = false;
    for clip in layer {
        let played = four.played(clip.parts);
        let Some(tracks) = four.tracks(played) else { continue };
        plays = true;
        let [px, py, pz, ax, ay, az] = clip.sampler.four(tracks);
        let weight = Lanes::splat(clip.weight);
        for (sum, at) in place.iter_mut().zip([px, py, pz]) {
            put(played, *sum + at * (weight * share), sum);
        }
        if LEAST > clip.weight.abs() {
            continue;
        }
        let (next, wide) = Turns::drawn([ax, ay, az]);
        *doubtful |= wide & played;
        let all = before + weight;
        let had = one | two | more;
        let mixed = if (had & played).any() {
            let (mixed, unsure) = turn.towards(next, weight / all);
            *doubtful |= unsure & played & had;
            next.each(mixed, |first, mixed| had.select(mixed, first))
        } else {
            next
        };
        turn = turn.each(mixed, |old, new| played.select(new, old));
        put(played, all, &mut before);
        (one, two, more) = (played & !had | one & !played, played & one | two & !played, more | played & two);
    }
    if weights == Weights::Amounts && plays {
        // a turn that weighs one is whole: which of its two signs it has makes no difference to a matrix
        if two.any() {
            turn = turn.each(turn.unit(), |turn, unit| two.select(unit, turn));
        }
        let part = (one | two) & before.simd_ne(ONE);
        if part.any() {
            let (parts, unsure) = turn.part(before);
            *doubtful |= unsure & part;
            turn = turn.each(parts, |whole, part_of| part.select(part_of, whole));
        }
    }
    plays.then_some(Locals { place, turn })
}

impl Clips<'_> {
    /// Four bones against their parents, without the clips' scales, and which of them are to be worked out the other way.
    #[optimize(speed)]
    pub(crate) fn shown(&self, four: &Four<'_>) -> (Locals, Which) {
        let (mut locals, mut doubtful) = (None::<Locals>, NONE);
        for (weights, clips) in self.layers() {
            if let Some(on) = mixed(clips, four, weights, &mut doubtful) {
                locals = Some(locals.map_or(on, |below| below.under(on)));
            }
        }
        (locals.unwrap_or(Locals::UNMOVED), doubtful)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;
    use std::println;

    use engine_math::Vec3;

    use super::*;
    use crate::clip::Clip;
    use crate::matrix::Matrix;
    use crate::pose::tests::{Body, Numbers, clips};
    use crate::pose::{Playing, Pose, Room, Scales};
    use crate::quaternion::{Quaternion, Sum};
    use crate::skeleton::{BoneSet, Readers};

    fn apart(a: Quaternion, b: Quaternion) -> f32 {
        [a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w].into_iter().fold(0.0, |worst, by| worst.max(by.abs()))
    }

    #[test]
    fn four_turns_are_those_of_one_at_a_time() {
        let mut next = Numbers::new();
        let mut angles = |wide: f32| core::array::from_fn::<_, 3, _>(|_| core::array::from_fn(|_| (next.one() - 0.5) * wide));
        let mut worst = [0.0_f32; 3];
        for round in 0..200_000 {
            let [a, b] = [angles(26.0), angles(if round % 3 == 0 { 0.02 } else { 7.0 })];
            let parts: [f32; LANES] = angles(1.0)[0].map(|part| part + 0.5);
            let (one, other) = (Turns::drawn(a.map(Lanes::from_array)), Turns::drawn(b.map(Lanes::from_array)));
            assert!(!(one.1 | other.1).any());
            // near one another too
            let other = if round % 3 == 0 { one.0.joined(other.0) } else { other.0 };
            let (between, unsure) = one.0.towards(other, Lanes::from_array(parts));
            let (part, unsure_part) = other.part(Lanes::from_array(parts));
            for lane in 0..LANES {
                let exact = Quaternion::from_angles(Vec3::new(a[0][lane], a[1][lane], a[2][lane]));
                worst[0] = worst[0].max(apart(exact, one.0.lane(lane)));
                if !unsure.test(lane) {
                    let exact = one.0.lane(lane).towards(other.lane(lane), parts[lane]);
                    worst[1] = worst[1].max(apart(exact, between.lane(lane)));
                }
                if !unsure_part.test(lane) && parts[lane] >= LEAST {
                    let exact = Sum::Nothing.with(other.lane(lane), parts[lane]).turn(Weights::Amounts);
                    worst[2] = worst[2].max(apart(exact, part.lane(lane)));
                }
            }
        }
        println!("a turn of its angles {:.2e}, a turn between two {:.2e}, a part of one {:.2e}", worst[0], worst[1], worst[2]);
        assert!(worst[0] < 3.0e-7 && worst[1] < 9.0e-7 && worst[2] < 9.0e-7);
    }

    #[test]
    fn what_may_go_either_way_is_doubtful() {
        let still = Turns::NONE;
        let half_round = Turns { x: ONE, y: ZERO, z: ZERO, w: ZERO };
        assert!(still.towards(half_round, Lanes::splat(0.5)).1.all() && half_round.part(Lanes::splat(0.5)).1.all());
        assert!(still.towards(still, Lanes::from_array([-0.1, 1.1, f32::NAN, f32::INFINITY])).1.all());
        assert!(!still.towards(still, Lanes::from_array([0.0, 0.3, 1.0, 1.000_000_1])).1.any());
        assert!(half_waves(Lanes::from_array([201.0, -1.0e9, f32::NAN, f32::NEG_INFINITY])).2.all());
    }

    /// A cooked clip that turns its bones by these angles all the time.
    fn turned_by(bones: &[[f32; 3]]) -> Vec<u8> {
        const HEAD: usize = 28;
        const RECORD: usize = 72;
        let words = |words: &[u32]| words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<u8>>();
        let mut clip = words(&[HEAD as u32, 0, 0, 0, 0, (HEAD + RECORD * bones.len()) as u32, 0]);
        // the skeleton's bones are the clip's from the last to the first
        for bone in (0..bones.len()).rev() {
            clip.resize(clip.len() + RECORD - 4, 0);
            clip.extend(words(&[bone as u32]));
        }
        let channels: Vec<f32> = bones.iter().rev().flat_map(|&[x, y, z]| [0.0, 0.0, 0.0, x, y, z, 1.0, 1.0, 1.0]).collect();
        for at in 0..channels.len() {
            // two knots, and where they are from this word on: behind all the heads, 40 bytes a channel
            clip.extend(words(&[2, (8 * channels.len() - 8 * at + 40 * at) as u32]));
        }
        for value in channels {
            clip.extend([value, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 30.0].iter().flat_map(|word: &f32| word.to_le_bytes()));
        }
        clip
    }

    /// Two clips half a turn apart, and one of half a turn that is laid on by a part: which way round that goes hangs on a last
    /// bit, and the picture goes the way a bullet meets.
    #[test]
    fn half_a_turn_goes_one_way_for_both() {
        let (body, mut room, mut next) = (Body(1), Room::default(), Numbers::new());
        for round in 0..400 {
            let mut angles = || core::array::from_fn::<f32, 3, _>(|_| (next.one() - 0.5) * 6.0);
            let ([ax, ay, az], [bx, by, _]) = (angles(), angles());
            // laid on a whole it turns by itself, from no turn at all
            let layer = round % 2;
            let from = if layer == 0 { Quaternion::from_angles(Vec3::new(ax, ay, az)) } else { Quaternion::IDENTITY };
            // how near two turns are goes like a wave with the last angle: here it goes through nought
            let near = |z: f32| {
                let to = Quaternion::from_angles(Vec3::new(bx, by, z));
                from.x * to.x + from.y * to.y + from.z * to.z + from.w * to.w
            };
            let nought = 2.0 * (-near(0.0) / near(core::f32::consts::PI)).atan();
            for step in -6..=6 {
                let clips = [turned_by(&[[ax, ay, az]]), turned_by(&[[bx, by, nought + step as f32 * 6.0e-8]])];
                let weights = if layer == 0 { [0.4, 0.6] } else { [1.0, 0.5] };
                let playing = [0, 1].map(|n| Playing {
                    clip: Clip::new(&clips[n]),
                    seconds: 0.5,
                    weight: weights[n],
                    layer: layer * n as u32,
                    parts: u32::MAX,
                });
                let mut pose = Pose::new(playing.into_iter(), Scales::Left, &mut room);
                let [mut exact, mut shown] = [Matrix::IDENTITY; 2];
                pose.for_each_local(&body, Readers(3), |_, matrix| exact = matrix);
                pose.for_each_shown(&body, Readers(3), &BoneSet::NONE, |_, matrix| shown = matrix);
                for (exact, shown) in exact.0.iter().flatten().zip(shown.0.iter().flatten()) {
                    assert!((exact - shown).abs() < 2.0e-6, "round {round}, step {step}: {exact} and {shown}");
                }
            }
        }
    }

    /// Which bones share the four lanes hangs on who is left out: no bone may hang on that.
    #[test]
    fn a_bone_has_the_same_bits_whoever_is_left_out() {
        const BONES: usize = 23;
        let (body, mut room, mut next) = (Body(BONES), Room::default(), Numbers::new());
        for round in 0..400 {
            let mut turned = || {
                let bones: Vec<_> = (0..BONES).map(|_| core::array::from_fn(|_| (next.one() - 0.5) * 6.0)).collect();
                turned_by(&bones)
            };
            let clips = [turned(), turned(), turned()];
            let playing: Vec<_> = clips
                .iter()
                .enumerate()
                .map(|(n, clip)| Playing {
                    clip: Clip::new(clip),
                    seconds: 0.5,
                    weight: next.one(),
                    layer: n as u32 / 2,
                    parts: 1 + next.below(3),
                })
                .collect();
            let left_out: BoneSet = (0..=BONES).filter(|_| next.below(3) == 0).collect();
            for scales in [Scales::Left, Scales::Mixed] {
                let mut pose = Pose::new(playing.iter().copied(), scales, &mut room);
                let mut ask = |left_out| {
                    let mut asked = [None; BONES];
                    pose.for_each_shown(&body, Readers(3), left_out, |at, matrix| {
                        assert!(asked[at].replace(matrix.0.map(|row| row.map(f32::to_bits))).is_none());
                    });
                    asked
                };
                let (all, some) = (ask(&BoneSet::NONE), ask(&left_out));
                for (at, (all, some)) in all.iter().zip(some).enumerate() {
                    assert!(all.is_some());
                    assert_eq!(some, all.filter(|_| !left_out.has(at + 1)), "round {round}, bone {}", at + 1);
                }
            }
        }
    }

    /// The game's clips of a body, one to six at once, in layers, at any weights: no number of a matrix is further from the
    /// other way's than this.
    #[test]
    fn the_picture_is_where_a_bullet_hits() {
        const BOUND: f32 = 1.0e-5;
        let clips = clips();
        let (body, mut next, mut room) = (Body(70), Numbers::new(), Room::default());
        for count in 1..=if clips.is_empty() { 0 } else { 6 } {
            let (mut worst, mut bones, mut doubtful, mut bits) = ([0.0_f32; 2], 0, 0, 0_u64);
            // each clip is asked in each round
            for round in 0..clips.len() * 6 {
                let layered = round % 3 != 0;
                let mut playing: Vec<Playing<'_>> = (0..count)
                    .map(|n| {
                        let layer = if layered { next.below(4) } else { 0 };
                        Playing {
                            clip: Clip::new(&clips[if n == 0 { round % clips.len() } else { next.below(clips.len() as u32) as usize }]),
                            seconds: next.one() * 5.0,
                            weight: if next.below(3) == 0 { 1.0 } else { next.one() },
                            layer,
                            parts: [u32::MAX, u32::MAX, 1, 2][next.below(4) as usize],
                        }
                    })
                    .collect();
                // what is laid over others comes in and goes out against its like: together they are one, as in the game
                if round % 8 != 0 {
                    let whole = playing.clone();
                    for clip in playing.iter_mut().filter(|clip| clip.layer != 0) {
                        clip.weight /= whole.iter().filter(|other| other.layer == clip.layer).map(|other| other.weight).sum::<f32>().max(1.0);
                    }
                }
                let said: Vec<_> = playing.iter().map(|clip| (clip.layer, clip.parts, clip.weight, clip.seconds)).collect();
                let mut pose = Pose::new(playing.iter().copied(), Scales::Left, &mut room);
                let [mut exact, mut shown] = [std::vec![Matrix::IDENTITY; 70], std::vec![Matrix::IDENTITY; 70]];
                pose.against_parents(&body, Readers(3), &mut exact);
                pose.for_each_shown(&body, Readers(3), &BoneSet::NONE, |at, matrix| shown[at] = matrix);
                doubtful += pose.doubtful();
                bones += exact.len();
                for (n, (exact, shown)) in exact.iter().zip(&shown).enumerate() {
                    for (row, (exact, shown)) in exact.0.iter().zip(&shown.0).enumerate() {
                        for (exact, shown) in exact.iter().zip(shown) {
                            let by = (exact - shown).abs();
                            assert!(by <= BOUND, "{count} clips, round {round}, bone {n}, row {row}: {exact} and {shown}: {said:?}");
                            worst[row / 3] = worst[row / 3].max(by);
                            bits = (bits ^ u64::from(shown.to_bits())).wrapping_mul(0x0100_0000_01B3);
                        }
                    }
                }
            }
            let [turn, place] = worst;
            // the bits: another machine must print the same
            println!("{count} clips: a turn {turn:.2e} off, a place {place:.2e}; {doubtful} of {bones} bones the other way; {bits:016x}");
            // 4.6e-6 with six clips when this was written: more is a loss, though the bound still holds
            assert!(turn < 6.0e-6 && place == 0.0, "worse than it was");
        }
    }
}
