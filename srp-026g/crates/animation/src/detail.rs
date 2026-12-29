//! How much of a far player's pose is worked out on a frame (patch 563), and what is shown of it.
//!
//! A body is posed whole on every frame, or with [`Less`]: its small bones held, or its other bones mixed only on every
//! other or every fourth frame. The frames between show neither the last pose again nor a guess of the next: a body is
//! shown a little late, by as many frames as lie between two mixes less one, so what is shown always lies between two poses
//! that are there. Each frame then goes on by as much time as the frame before it took, however long that was.
//!
//! [`Crowd`] is the one place that decides, once a frame for each body, by numbers alone; it knows no order of arrival. What
//! is mixed and where the answer goes is its caller's.
//!
//! The fingers around a gun are nobody's bones here ([`Fingers`]): the gun's sets say where they are on every frame.

use alloc::vec::Vec;
use core::mem;

use engine_math::{GameTime, Vec3};

use crate::matrix::Matrix;
use crate::quaternion::Quaternion;
use crate::skeleton::BoneSet;
use crate::sqrt;

/// What is left out of a body's pose, each with what is left out before it. A body posed whole has none of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Less {
    /// The small bones stay as they were against the bone they hang on.
    Small,
    /// The others are mixed on every other frame.
    Half,
    /// On every fourth.
    Quarter,
}

impl Less {
    const DEEPEST_FIRST: [Less; 3] = [Less::Quarter, Less::Half, Less::Small];

    /// How many frames one mix serves.
    pub const fn frames(self) -> u8 {
        match self {
            Less::Small => 1,
            Less::Half => 2,
            Less::Quarter => 4,
        }
    }

    /// How late a body is shown: its frames between two mixes always lie between two poses then.
    const fn late(self) -> u8 {
        (self.frames() - 1) * FRAME
    }

    /// The part of the screen's height a body becomes so under, and is so no longer from.
    const fn heights(self) -> (f32, f32) {
        match self {
            Less::Small => (1.0 / 8.0, 1.0 / 7.0),
            Less::Half => (1.0 / 14.0, 1.0 / 12.0),
            Less::Quarter => (1.0 / 60.0, 1.0 / 50.0),
        }
    }
}

/// How long a frame took, in milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Step(u32);

impl Step {
    /// After a longer frame there is nothing to go on from.
    const LONGEST: u32 = 40;
    /// The most time from one mix to the next: a step of a run takes 300 ms.
    const BETWEEN_MIXES: u32 = 80;

    /// None for a frame of no time (a pause) and for a gap.
    pub fn new(milliseconds: u32) -> Option<Self> {
        (1..=Self::LONGEST).contains(&milliseconds).then_some(Self(milliseconds))
    }

    fn allows(self, less: Less) -> bool {
        self.0 * u32::from(less.frames()) <= Self::BETWEEN_MIXES
    }
}

/// Who looks: the camera of a frame.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    at: Vec3,
    forward: Vec3,
    /// The projection's scale upwards: more when a scope brings nearer.
    focal: f32,
}

/// A body as an eye has it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// How high it stands, as a part of the screen's height.
    height: f32,
    /// How far it is from the line of sight, as a part of how near the aim is.
    aside: f32,
}

/// How high a body stands, in metres.
const BODY: f32 = 1.8;

impl Eye {
    /// Of a camera's place in the world (rows: right, up, forward, place) and its projection; none when they are none.
    pub fn new(view: [f32; 16], projection: [f32; 16]) -> Option<Self> {
        let (forward, at) = (Vec3::new(view[8], view[9], view[10]), Vec3::new(view[12], view[13], view[14]));
        let focal = projection[5];
        let whole = focal.is_finite() && focal > 0.0 && at.to_array().iter().all(|x| x.is_finite());
        (whole && (0.99..=1.01).contains(&forward.dot(forward)))
            .then(|| Self { at, forward: forward * (1.0 / forward.length()), focal })
    }

    /// None for a body that is not before the eye.
    pub fn sees(&self, feet: Vec3) -> Option<Seen> {
        /// Near the aim is this many metres, or this part of the distance where that is more (3 degrees).
        const NEAR: (f32, f32) = (2.0, 0.05);
        let to = feet + Vec3::Y * (BODY * 0.5) - self.at;
        let depth = to.dot(self.forward);
        // not of the squares of two long sides, which are nearly the same far away
        let across = to.cross(self.forward).length();
        (depth > 0.0 && across.is_finite()).then(|| Seen {
            height: BODY * self.focal / (2.0 * depth),
            aside: across / NEAR.0.max(depth * NEAR.1),
        })
    }
}

impl Seen {
    /// What is left out of its pose, of `most` at the most, when that was `last` on the frame before.
    fn less(self, last: Option<Less>, step: Step, most: Less) -> Option<Less> {
        let away = if last.is_some() { 1.0 } else { 1.25 };
        let small = |less: Less| {
            let (under, from) = less.heights();
            self.height < if last >= Some(less) { from } else { under }
        };
        (self.aside > away)
            .then(|| Less::DEEPEST_FIRST.into_iter().find(|&less| less <= most && step.allows(less) && small(less)))
            .flatten()
    }
}

/// How late a body is shown is counted in parts of a frame. It becomes later, or less late, by one a frame, so a body that
/// changes to other mixes is shown to go on by seven or nine eighths of a frame for a while and never stands or leaps.
const FRAME: u8 = 8;

/// When a body was mixed, and which moment of it a frame shows.
#[derive(Clone, Copy, Debug)]
struct Pace {
    less: Less,
    /// How late it is shown, in parts of a [`FRAME`].
    late: u8,
    /// The time of this frame and of the three before it, the newest first.
    frames: [GameTime; 4],
    /// How many frames ago it was last mixed.
    ago: u8,
    newer: GameTime,
    /// The mix before that; none on its first frame.
    older: Option<GameTime>,
}

/// When a body has to be mixed again, if nothing changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Now,
    /// On the next frame; it may be on this one.
    Next,
    Later,
}

impl Pace {
    fn first(now: GameTime, less: Less) -> Self {
        Self { less, late: 0, frames: [now; 4], ago: 0, newer: now, older: None }
    }

    /// Whether a frame whose clips are at `now` is the next one of this body.
    fn goes_on(&self, now: GameTime) -> bool {
        (0..=Step::LONGEST as i32).contains(&now.since(self.frames[0]))
    }

    /// The next frame. It is mixed when what is to be shown lies after the newest pose, and when it is told to be `sooner`
    /// than it must, if the pose before the newest is not needed any more.
    fn next(mut self, now: GameTime, less: Less, sooner: bool) -> Self {
        self.less = less;
        self.late = match less.late() {
            late if late > self.late => self.late + 1,
            late if late < self.late => self.late - 1,
            late => late,
        };
        let [first, second, third, _] = self.frames;
        self.frames = [now, first, second, third];
        self.ago += 1;
        let newest = self.ago * FRAME;
        if self.late < newest || (sooner && self.late == newest) {
            self.older = Some(self.newer);
            self.newer = now;
            self.ago = 0;
        }
        self
    }

    fn mixes(&self) -> bool {
        self.ago == 0
    }

    /// Its turn on the frame that comes, for a body that is as late as it is to be.
    fn turn(&self) -> Option<Turn> {
        let after = |frames: u8| (self.ago + frames) * FRAME;
        (self.late == self.less.late()).then_some(if self.late < after(1) {
            Turn::Now
        } else if self.late < after(2) {
            Turn::Next
        } else {
            Turn::Later
        })
    }

    /// How far from the older pose to the newer what is shown lies.
    fn part(&self) -> f32 {
        let now = self.frames[0];
        let before = |frame: u8| now.elapsed(self.frames[usize::from(frame)]) as f32;
        let (whole, rest) = (self.late / FRAME, self.late % FRAME);
        let shown = if rest == 0 {
            before(whole)
        } else {
            before(whole) + (before(whole + 1) - before(whole)) * (f32::from(rest) / f32::from(FRAME))
        };
        let newer = now.elapsed(self.newer) as f32;
        match self.older.map(|older| now.elapsed(older) as f32) {
            Some(older) if shown > newer => (older - shown) / (older - newer),
            _ => 1.0,
        }
    }
}

/// Which bodies are mixed a frame sooner than they must, so that no frame mixes more than its share of those that are as
/// late as they are to be: of ten at [`Less::Half`] five. A frame hands what is too much for it to the one before, until
/// there is a frame with room.
fn sooner<const PLACES: usize>(turns: [Option<(Less, Turn)>; PLACES]) -> [bool; PLACES] {
    let mut sooner = [false; PLACES];
    for less in [Less::Half, Less::Quarter] {
        let of_these = |turn: Option<Turn>| {
            turns.iter().flatten().filter(move |of| of.0 == less && turn.is_none_or(|turn| of.1 == turn)).count()
        };
        let share = of_these(None).div_ceil(usize::from(less.frames()));
        let too_many = of_these(Some(Turn::Next)).saturating_sub(share);
        let next = turns.iter().enumerate().filter(|(_, turn)| **turn == Some((less, Turn::Next)));
        next.take(too_many).for_each(|(place, _)| sooner[place] = true);
    }
    sooner
}

/// Those of a skeleton's bones that are small, by their names in its order.
pub fn small<Name: AsRef<[u8]>>(names: impl Iterator<Item = Name>) -> BoneSet {
    names.enumerate().filter(|(_, name)| is_small(name.as_ref())).map(|(bone, _)| bone).collect()
}

/// Whether a bone is small by its name: a finger's joint, a toe, an eye or the jaw. The game's one human skeleton
/// (`scavengers_01.skeleton`) has 35 of them among its 69 bones, and nothing hangs on one but the finger's next joint.
pub fn is_small(name: &[u8]) -> bool {
    const FINGERS: [&[u8]; 5] = [b"Thumb", b"Index", b"Middle", b"Ring", b"Pinky"];
    let of_a_side = name.strip_prefix(b"Left").or_else(|| name.strip_prefix(b"Right"));
    match (of_a_side, name) {
        (Some(b"Toe" | b"Eye"), _) | (None, b"Jaw") => true,
        (Some([finger @ .., b'1'..=b'3']), _) => FINGERS.contains(&finger),
        _ => false,
    }
}

/// The fingers of who holds what has places for them, on one frame. Of anybody else none.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fingers {
    /// Every joint it has places for. None of them is held as a small bone: they go to the gun and away from it.
    pub led: BoneSet,
    /// Those on the gun ([`crate::ik::fingers::on_the_gun`]), which nobody need mix.
    pub on_the_gun: BoneSet,
}

/// A bone against its parent, as large as it is.
#[derive(Clone, Copy, Debug)]
struct Joint {
    place: Vec3,
    turn: Quaternion,
}

impl Joint {
    /// Of its matrix, the turn to its sign.
    fn of(matrix: &Matrix) -> Self {
        let [x, y, z, _] = matrix.0[3];
        Self { place: Vec3::new(x, y, z), turn: Quaternion::of(matrix) }
    }

    fn matrix(&self) -> Matrix {
        Matrix::turned(self.turn).then(&Matrix::at(self.place))
    }

    /// `part` of the way to where the same bone is a moment later: the place in a straight line, the turn the short way
    /// round. It is the sum of the two turns made one long again, no arc: they are a few frames apart, where the two ways
    /// differ by less than anybody sees, and half-way not at all.
    fn towards(&self, to: &Self, part: f32) -> Self {
        let (a, b) = (self.turn, to.turn);
        let dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
        let (from, side) = (1.0 - part, if 0.0 > dot { -part } else { part });
        let mixed = |a: f32, b: f32| a * from + b * side;
        let (x, y, z, w) = (mixed(a.x, b.x), mixed(a.y, b.y), mixed(a.z, b.z), mixed(a.w, b.w));
        let by = 1.0 / sqrt(x * x + y * y + z * z + w * w);
        Self {
            place: self.place * from + to.place * part,
            turn: Quaternion { x: x * by, y: y * by, z: z * by, w: w * by },
        }
    }
}

/// Some of a body's bones against their parents. A matrix has its bone's number less one: the first bone has none.
struct Bones {
    has: BoneSet,
    /// Those it does not have are anything.
    matrices: Vec<Matrix>,
}

impl Bones {
    const fn new() -> Self {
        Self { has: BoneSet::NONE, matrices: Vec::new() }
    }

    fn put(&mut self, at: usize, matrix: Matrix) {
        if self.matrices.len() <= at {
            self.matrices.resize(at + 1, Matrix::IDENTITY);
        }
        self.matrices[at] = matrix;
        self.has.insert(at + 1);
    }

    fn get(&self, at: usize) -> Option<&Matrix> {
        self.matrices.get(at).filter(|_| self.has.has(at + 1))
    }

    fn each(&self) -> impl Iterator<Item = (usize, &Matrix)> {
        self.matrices.iter().enumerate().filter(|(at, _)| self.has.has(at + 1))
    }
}

/// The memory of a body's poses, kept for the next body of its place.
struct Room {
    held: Bones,
    newer: Bones,
    older: Bones,
}

impl Room {
    const fn new() -> Self {
        Self { held: Bones::new(), newer: Bones::new(), older: Bones::new() }
    }
}

/// A body posed with less: the last two poses of its bones, and its small bones as they were on its first frame.
pub struct Body {
    pace: Pace,
    small: BoneSet,
    /// The fingers its newer pose has not, as they were on the gun.
    missing: BoneSet,
    room: Room,
}

/// A body whose pose is to be made for this frame. Only what comes of [`Due::pose`] goes on to the next.
pub struct Due(State);

enum State {
    First(Pace, Room),
    Next(Body),
}

impl Due {
    /// Its pose, each bone against its parent and as large as it is, by the number of its matrix. `mix` visits the bones of
    /// this frame's clips but those it is told to leave out, and is not called when nothing is to be mixed; `write` gets every
    /// bone there is to show, without the fingers on the gun. `small` says which bones are by themselves.
    pub fn pose(
        self,
        fingers: &Fingers,
        small: impl FnOnce() -> BoneSet,
        mut mix: impl FnMut(&BoneSet, &mut dyn FnMut(usize, Matrix)),
        write: impl FnMut(usize, Matrix),
    ) -> Body {
        let Fingers { led, on_the_gun } = fingers;
        let body = match self.0 {
            State::First(pace, mut room) => {
                let small = small().without(led);
                let Room { held, newer, .. } = &mut room;
                (held.has, newer.has) = (BoneSet::NONE, BoneSet::NONE);
                mix(on_the_gun, &mut |at, bone| if small.has(at + 1) { held.put(at, bone) } else { newer.put(at, bone) });
                Body { pace, small, missing: *on_the_gun, room }
            }
            State::Next(mut body) => {
                let Room { newer, older, .. } = &mut body.room;
                if body.pace.mixes() {
                    mem::swap(newer, older);
                    newer.has = BoneSet::NONE;
                    mix(&body.small.with(on_the_gun), &mut |at, bone| newer.put(at, bone));
                    body.missing = *on_the_gun;
                } else {
                    // fingers that began to leave the gun between two mixes: from now on they are the clips' too
                    let left = body.missing.without(on_the_gun);
                    if !left.is_empty() {
                        mix(&left.others(), &mut |at, bone| newer.put(at, bone));
                        body.missing = body.missing.without(&left);
                    }
                }
                body
            }
        };
        body.show(on_the_gun, write);
        body
    }
}

impl Body {
    fn show(&self, on_the_gun: &BoneSet, mut write: impl FnMut(usize, Matrix)) {
        let Room { held, newer, older } = &self.room;
        held.each().for_each(|(at, bone)| write(at, *bone));
        let part = self.pace.part();
        for (at, to) in newer.each().filter(|(at, _)| !on_the_gun.has(at + 1)) {
            // the older pose has no fingers that were on the gun then
            match older.get(at) {
                Some(from) if part < 1.0 => write(at, Joint::of(from).towards(&Joint::of(to), part).matrix()),
                _ => write(at, *to),
            }
        }
    }
}

/// One place of a match's roster.
enum Kept<Key> {
    /// Nobody to go on from.
    Nobody(Room),
    /// Who was posed with less on the frame before.
    Before(Key, Body),
    /// Who was on this one.
    Now(Key, Body),
    /// Being posed.
    Out,
}

struct Frame<const PLACES: usize> {
    eye: Eye,
    step: Step,
    most: Less,
    sooner: [bool; PLACES],
}

/// The bodies of a match by their place. The `Key` of a body is all that makes it the same one: a change of it, a gap, or a
/// frame it was not posed with less on, and it begins anew with a whole pose.
pub struct Crowd<Key, const PLACES: usize> {
    /// The newest camera, until a frame takes it.
    eye: Option<Eye>,
    /// None on a frame whose bodies are all posed whole.
    frame: Option<Frame<PLACES>>,
    places: [Kept<Key>; PLACES],
}

impl<Key, const PLACES: usize> Crowd<Key, PLACES> {
    pub const fn new() -> Self {
        Self { eye: None, frame: None, places: [const { Kept::Nobody(Room::new()) }; PLACES] }
    }

    /// The camera the next frame is judged by.
    pub fn look(&mut self, eye: Option<Eye>) {
        self.eye = eye;
    }
}

impl<Key: Copy + PartialEq, const PLACES: usize> Crowd<Key, PLACES> {
    /// A frame begins, before anybody of it is drawn: `most` is what the player lets us leave out. No step is a pause or a
    /// gap.
    pub fn begin(&mut self, step: Option<Step>, most: Option<Less>) {
        self.frame = None;
        for place in &mut self.places {
            *place = match mem::replace(place, Kept::Out) {
                Kept::Now(key, body) => Kept::Before(key, body),
                Kept::Before(_, Body { room, .. }) | Kept::Nobody(room) => Kept::Nobody(room),
                Kept::Out => Kept::Nobody(Room::new()),
            };
        }
        if let (Some(eye), Some(step), Some(most)) = (self.eye.take(), step, most) {
            let turns = core::array::from_fn(|place| match &self.places[place] {
                Kept::Before(_, Body { pace, .. }) => pace.turn().map(|turn| (pace.less, turn)),
                _ => None,
            });
            self.frame = Some(Frame { eye, step, most, sooner: sooner(turns) });
        }
    }

    /// Whoever is at `place` is about to be drawn, their clips at `now` and their feet at `feet`: the one decision of the
    /// frame about them. None for a body that is posed whole.
    pub fn draw(&mut self, place: usize, key: Key, now: GameTime, feet: Vec3) -> Option<Due> {
        let Frame { eye, step, most, sooner } = self.frame.as_ref()?;
        let kept = &mut self.places[place];
        let seen = eye.sees(feet);
        let less = |last| seen.and_then(|seen| seen.less(last, *step, *most));
        let (room, less) = match mem::replace(kept, Kept::Out) {
            Kept::Before(before, body) if before == key && body.pace.goes_on(now) => match less(Some(body.pace.less)) {
                Some(less) => {
                    let pace = body.pace.next(now, less, sooner[place]);
                    return Some(Due(State::Next(Body { pace, ..body })));
                }
                None => (body.room, None),
            },
            Kept::Before(_, Body { room, .. }) | Kept::Nobody(room) => (room, less(None)),
            // a second time on one frame
            twice => {
                *kept = twice;
                return None;
            }
        };
        match less {
            Some(less) => Some(Due(State::First(Pace::first(now, less), room))),
            None => {
                *kept = Kept::Nobody(room);
                None
            }
        }
    }

    /// The body that [`Crowd::draw`] gave out, posed.
    pub fn drawn(&mut self, place: usize, key: Key, body: Body) {
        self.places[place] = Kept::Now(key, body);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// The bones of `scavengers_01.skeleton` in its order, the root first.
    const PLAYER: &str = "object_movement Root Hip Weapon Pistol Item LeftUpLeg RightUpLeg Spin LeftUpLeg_Roll LeftKnee \
        LeftLeg LeftFoot LeftToe RightUpLeg_Roll RightKnee RightLeg RightFoot RightToe Spin_1 Chest RightClavicle Neck \
        LeftClavicle RightArm RightShoulder RightForeArm RightArm_Roll RightForeArm_Roll RightHand RightIndex1 \
        RightThumb1 RightRing1 RightMiddle1 RightPinky1 RightIndex2 RightIndex3 RightThumb2 RightThumb3 RightRing2 \
        RightRing3 RightMiddle2 RightMiddle3 RightPinky2 RightPinky3 Head LeftEye Jaw RightEye LeftShoulder LeftArm \
        LeftArm_Roll LeftForeArm LeftHand LeftForeArm_Roll LeftRing1 LeftIndex1 LeftThumb1 LeftMiddle1 LeftPinky1 \
        LeftRing2 LeftRing3 LeftIndex2 LeftIndex3 LeftThumb2 LeftThumb3 LeftMiddle2 LeftMiddle3 LeftPinky2 LeftPinky3";
    const BONES: usize = 69;
    const SMALL: usize = 35;
    /// The Weapon bone's matrix, and a finger's.
    const WEAPON: usize = 2;
    const FINGER: usize = 30;
    const PLACES: usize = 32;
    /// How far two moments of the same milliseconds may be apart after a bone's place was mixed of two.
    const ROUNDED: f32 = 0.01;

    fn small() -> BoneSet {
        super::small(PLAYER.split_ascii_whitespace())
    }

    /// The joints of a hand of the player's, by its side.
    fn joints(side: &str) -> BoneSet {
        let names = PLAYER.split_ascii_whitespace().enumerate();
        names.filter(|(_, name)| name.starts_with(side) && name.ends_with(['1', '2', '3'])).map(|(bone, _)| bone).collect()
    }

    fn eye(focal: f32) -> Option<Eye> {
        let mut view = [0.0; 16];
        (view[10], view[13]) = (1.0, 1.6);
        let mut projection = [0.0; 16];
        projection[5] = focal;
        Eye::new(view, projection)
    }

    /// Feet from which a body is so high on the screen, well off the aim.
    fn standing(height: f32) -> Vec3 {
        let depth = BODY * 1.6 / (2.0 * height);
        Vec3::new(3.0 + depth * 0.1, 0.0, depth)
    }

    /// The bones at a moment: each goes on by a metre a millisecond, which a straight line between two moments keeps.
    fn bone(now: GameTime) -> Matrix {
        Matrix::at(Vec3::new(now.0 as f32, 0.0, 0.0))
    }

    /// What was shown of a body on a frame.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Drawn {
        /// How many bones were mixed.
        mixed: usize,
        /// The moments the body and its fingers are of.
        body: f32,
        fingers: f32,
    }

    struct Match {
        crowd: Crowd<u32, PLACES>,
        /// Of who is drawn.
        hands: Fingers,
        now: GameTime,
        most: Option<Less>,
        focal: f32,
    }

    impl Match {
        fn new() -> Self {
            Self { crowd: Crowd::new(), hands: Fingers::default(), now: GameTime(5000), most: Some(Less::Quarter), focal: 1.6 }
        }

        fn frame(&mut self, step: u32) {
            self.now = self.now.after(step);
            self.crowd.look(eye(self.focal));
            self.crowd.begin(Step::new(step), self.most);
        }

        fn draw(&mut self, place: usize, key: u32, feet: Vec3) -> Drawn {
            let now = self.now;
            let Some(due) = self.crowd.draw(place, key, now, feet) else {
                return Drawn { mixed: BONES, body: now.0 as f32, fingers: now.0 as f32 };
            };
            let mut mixed = 0;
            let mut shown = [f32::NAN; BONES];
            let body = due.pose(
                &self.hands,
                small,
                |out, visit| {
                    for at in (0..BONES).filter(|at| !out.has(at + 1)) {
                        mixed += 1;
                        visit(at, bone(now));
                    }
                },
                |at, matrix| shown[at] = matrix.0[3][0],
            );
            self.crowd.drawn(place, key, body);
            assert!((0..BONES).all(|at| shown[at].is_finite() != self.hands.on_the_gun.has(at + 1)));
            Drawn { mixed, body: shown[WEAPON], fingers: shown[FINGER] }
        }

        fn one(&mut self, step: u32, feet: Vec3) -> Drawn {
            self.frame(step);
            self.draw(4, 7, feet)
        }
    }

    #[test]
    fn small_bones_are_told_by_name() {
        let names: Vec<&str> = PLAYER.split_ascii_whitespace().collect();
        assert_eq!((names.len(), names[WEAPON + 1], names[FINGER + 1]), (BONES + 1, "Weapon", "RightThumb1"));
        let of_them: Vec<&str> = names.iter().copied().filter(|name| is_small(name.as_bytes())).collect();
        assert_eq!(of_them.len(), SMALL);
        assert!(!["Hand", "Foot", "Head", "Roll", "Leg"].iter().any(|part| of_them.iter().any(|name| name.contains(part))));
        for other in ["Index1", "LeftIndex4", "LeftIndex", "LeftJaw", "Toe", "Left", "", "Jaw1"] {
            assert!(!is_small(other.as_bytes()), "{other}");
        }
        assert_eq!((0..200).filter(|&bone| small().has(bone)).count(), SMALL);
    }

    #[test]
    fn less_the_smaller_a_body_and_never_near_the_aim() {
        let step = Step::new(8).unwrap();
        let of = |feet, last| eye(1.6).unwrap().sees(feet).and_then(|seen| seen.less(last, step, Less::Quarter));
        for (height, fresh, small, half, quarter) in [
            (0.2, None, None, None, None),
            (0.13, None, Some(Less::Small), Some(Less::Small), Some(Less::Small)),
            (0.1, Some(Less::Small), Some(Less::Small), Some(Less::Small), Some(Less::Small)),
            (0.075, Some(Less::Small), Some(Less::Small), Some(Less::Half), Some(Less::Half)),
            (0.03, Some(Less::Half), Some(Less::Half), Some(Less::Half), Some(Less::Half)),
            (0.018, Some(Less::Half), Some(Less::Half), Some(Less::Half), Some(Less::Quarter)),
            (0.01, Some(Less::Quarter), Some(Less::Quarter), Some(Less::Quarter), Some(Less::Quarter)),
        ] {
            let told = [None, Some(Less::Small), Some(Less::Half), Some(Less::Quarter)].map(|last| of(standing(height), last));
            assert_eq!(told, [fresh, small, half, quarter], "{height}");
        }
        let far = |aside| Vec3::new(aside, 0.7, 30.0);
        assert_eq!([1.9, 2.2, 2.6].map(|x| of(far(x), None)), [None, None, Some(Less::Half)]);
        assert_eq!([1.9, 2.2, 2.6].map(|x| of(far(x), Some(Less::Half))), [None, Some(Less::Half), Some(Less::Half)]);
        // three degrees where that is more than two metres
        assert_eq!(of(Vec3::new(9.0, 0.7, 200.0), Some(Less::Quarter)), None);
        assert_eq!(of(Vec3::new(8.0, 0.0, -60.0), None), None);
        assert_eq!(of(Vec3::new(f32::NAN, 0.0, 60.0), None), None);
        // a scope brings them near
        let scoped = eye(6.4).unwrap().sees(standing(0.05)).unwrap();
        assert_eq!(scoped.less(Some(Less::Quarter), step, Less::Quarter), None);
        assert!(eye(0.0).is_none() && eye(f32::NAN).is_none() && Eye::new([0.0; 16], [1.0; 16]).is_none());
    }

    #[test]
    fn no_more_than_the_player_and_the_frames_allow() {
        let seen = eye(1.6).unwrap().sees(standing(0.01)).unwrap();
        for (step, most, told) in [
            (8, Less::Small, Less::Small),
            (8, Less::Half, Less::Half),
            (20, Less::Quarter, Less::Quarter),
            (21, Less::Quarter, Less::Half),
            (40, Less::Quarter, Less::Half),
        ] {
            assert_eq!(seen.less(None, Step::new(step).unwrap(), most), Some(told), "{step} {most:?}");
        }
        assert!(Step::new(0).is_none() && Step::new(41).is_none());
    }

    #[test]
    fn small_bones_are_held_and_the_others_are_of_now() {
        let mut game = Match::new();
        let feet = standing(0.1);
        assert_eq!(game.one(8, feet), Drawn { mixed: BONES, body: 5008.0, fingers: 5008.0 });
        for frame in 2..50 {
            let now = 5000.0 + 8.0 * frame as f32;
            assert_eq!(game.one(8, feet), Drawn { mixed: BONES - SMALL, body: now, fingers: 5008.0 });
        }
    }

    /// Every step of what is shown is a step of the frames, as many frames ago as the mixes leave between them; on the way
    /// there it is an eighth less.
    #[test]
    fn even_in_time_however_long_the_frames_are() {
        for (less, feet) in [(Less::Half, standing(0.05)), (Less::Quarter, standing(0.01))] {
            let late = usize::from(less.frames() - 1);
            for steps in [&[8][..], &[16, 17], &[5, 12, 7, 20, 3, 3, 18], &[1, 19]] {
                let mut game = Match::new();
                let (mut times, mut shown, mut mixed) = (Vec::new(), Vec::new(), Vec::new());
                for step in steps.iter().cycle().take(400) {
                    let drawn = game.one(*step, feet);
                    times.push(game.now.0 as f32);
                    shown.push(drawn.body);
                    mixed.push(drawn.mixed > 0);
                }
                for at in 1..400 {
                    let (went, longest) = (shown[at] - shown[at - 1], *steps.iter().max().unwrap() as f32);
                    assert!((-ROUNDED..=longest + ROUNDED).contains(&went), "{less:?} {steps:?} {at}: {went}");
                    if at > 8 * late {
                        assert!((shown[at] - times[at - late]).abs() <= ROUNDED, "{less:?} {steps:?} {at}");
                    }
                }
                let after = &mixed[8 * late + 4..];
                let of_all = after.iter().filter(|mixed| **mixed).count() * usize::from(less.frames());
                assert!(of_all.abs_diff(after.len()) <= usize::from(less.frames()), "{less:?} {steps:?}: {of_all}");
            }
        }
    }

    /// The same frames from any number of players, on even places only, in any order: no frame mixes more than its share.
    #[test]
    fn frames_share_the_bodies_evenly() {
        for (less, feet) in [(Less::Half, standing(0.05)), (Less::Quarter, standing(0.01))] {
            let frames = usize::from(less.frames());
            for players in 1..=16 {
                let mut orders = Vec::new();
                for order in 0..3 {
                    let mut game = Match::new();
                    let mut each = Vec::new();
                    for frame in 0..240 {
                        game.frame(8);
                        let mut mixed = [false; 16];
                        for n in 0..players {
                            let player = match order {
                                0 => n,
                                1 => players - 1 - n,
                                _ => (n + frame) % players,
                            };
                            mixed[player] = game.draw(2 * player, 7, feet).mixed > 0;
                        }
                        each.push(mixed);
                    }
                    orders.push(each);
                }
                assert!(orders.iter().all(|order| *order == orders[0]));
                for (frame, mixed) in orders[0].iter().enumerate().skip(80) {
                    let count = mixed.iter().filter(|mixed| **mixed).count();
                    assert!(count <= players.div_ceil(frames), "{less:?}, {players} players, frame {frame}: {count}");
                }
                for player in 0..players {
                    let count = orders[0][80..].iter().filter(|mixed| mixed[player]).count();
                    assert_eq!(count, 160 / frames, "{less:?}, {players} players, {player}");
                }
            }
        }
    }

    /// Some come and go, some come near and some take another gun while the others are drawn on.
    #[test]
    fn a_crowd_that_changes_stays_shared_and_even() {
        let mut game = Match::new();
        let mut last = [None; 16];
        let mut most = 0;
        for frame in 0..4000_usize {
            game.frame([8, 9, 7, 13][frame % 4]);
            let mut mixed = 0;
            for player in 0..16 {
                let there = !(frame / 97 + player).is_multiple_of(5);
                let feet = standing(if (frame / 211 + player).is_multiple_of(7) { 0.1 } else { 0.05 });
                let drawn = there.then(|| game.draw(player, (frame / 301 + player) as u32 / 9, feet));
                if let (Some(before), Some(Drawn { body, .. })) = (last[player], drawn) {
                    let (went, late) = (body - before, game.now.0 as f32 - body);
                    assert!((-ROUNDED..=26.0 + ROUNDED).contains(&went), "frame {frame}, player {player}: {went}");
                    assert!((-ROUNDED..=13.0 + ROUNDED).contains(&late), "frame {frame}, player {player}: {late}");
                }
                last[player] = drawn.map(|drawn| drawn.body);
                mixed += usize::from(drawn.is_some_and(|drawn| drawn.mixed > 0));
            }
            if frame % 97 > 40 && frame % 211 > 40 && frame % 301 > 40 {
                most = most.max(mixed);
            }
        }
        // three of the sixteen are gone at a time, two or three of the others near: half of ten and three
        assert!(most <= 9, "{most}");
    }

    #[test]
    fn whole_after_anything_that_is_no_next_frame() {
        let far = standing(0.05);
        let settled = || {
            let mut game = Match::new();
            for _ in 0..40 {
                game.one(8, far);
            }
            assert!(game.one(8, far).mixed < BONES);
            game
        };
        let whole = |game: &Match, drawn: Drawn| {
            let now = game.now.0 as f32;
            assert_eq!(drawn, Drawn { mixed: BONES, body: now, fingers: now });
        };
        // another life, gun or model
        let mut game = settled();
        game.frame(8);
        let drawn = game.draw(4, 8, far);
        whole(&game, drawn);
        // a frame they were not drawn on, a pause, a gap, a frame without a camera
        for between in [Some(8), Some(0), Some(41), None] {
            let mut game = settled();
            match between {
                Some(step) => game.frame(step),
                None => game.crowd.begin(Step::new(8), Some(Less::Quarter)),
            }
            if between != Some(8) {
                assert!(game.crowd.draw(4, 7, game.now, far).is_none());
            }
            let drawn = game.one(8, far);
            whole(&game, drawn);
        }
        // their clips' clock leaps or goes back
        for leap in [41, u32::MAX - 20] {
            let mut game = settled();
            game.now = game.now.after(leap);
            let drawn = game.one(8, far);
            whole(&game, drawn);
        }
        // near, aimed at, a scope on, the option off
        let mut game = settled();
        let drawn = game.one(8, standing(0.3));
        whole(&game, drawn);
        let drawn = game.one(8, Vec3::new(0.0, 0.0, 60.0));
        whole(&game, drawn);
        let mut game = settled();
        game.focal = 9.0;
        let drawn = game.one(8, far);
        whole(&game, drawn);
        let mut game = settled();
        game.most = None;
        let drawn = game.one(8, far);
        whole(&game, drawn);
        // drawn twice on a frame
        let mut game = settled();
        game.one(8, far);
        let drawn = game.draw(4, 7, far);
        whole(&game, drawn);
        assert!(game.one(8, far).mixed < BONES);
    }

    /// The clips' clock stands while the frames go on, as in a match that waits for its players.
    #[test]
    fn a_clock_that_stands_is_come_up_to() {
        let mut game = Match::new();
        for _ in 0..40 {
            game.one(8, standing(0.01));
        }
        let stood = game.now;
        let mut shown = Vec::new();
        for _ in 0..8 {
            game.frame(8);
            game.now = stood;
            shown.push(stood.0 as f32 - game.draw(4, 7, standing(0.01)).body);
        }
        assert_eq!(shown, [16.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn no_new_memory_once_every_place_is_warm() {
        let mut game = Match::new();
        let mut all = Vec::new();
        for frame in 0..600 {
            let height = [0.3, 0.1, 0.05, 0.01][frame / 50 % 4];
            game.one(8, standing(height));
            let room = match &game.crowd.places[4] {
                Kept::Nobody(room) | Kept::Before(_, Body { room, .. }) | Kept::Now(_, Body { room, .. }) => room,
                Kept::Out => unreachable!(),
            };
            let mut memory = [&room.newer, &room.older, &room.held].map(|bones| bones.matrices.as_ptr() as usize);
            memory[..2].sort_unstable();
            all.push(memory);
        }
        assert!(all[200..].iter().all(|memory| *memory == all[200]));
    }

    #[test]
    fn a_bone_is_its_place_and_its_turn() {
        for n in 0..400 {
            let [a, b, c] = [0.37, 0.91, 1.7].map(|by| n as f32 * by % 6.3 - 3.1);
            let bone = Matrix::turned(Quaternion::from_angles(Vec3::new(a, b, c))).then(&Matrix::at(Vec3::new(a, b, c)));
            let again = Joint::of(&bone).matrix();
            let off = bone.0.iter().flatten().zip(again.0.iter().flatten()).map(|(a, b)| (a - b).abs());
            assert!(off.fold(0.0, f32::max) < 1.0e-6, "{a} {b} {c}");
        }
    }

    #[test]
    fn a_turn_between_two_goes_the_short_way() {
        let about = |angle: f32| Joint { place: Vec3::ZERO, turn: Quaternion::about(Vec3::Y, angle) };
        for (from, to) in [(0.1, 0.3), (-0.2, 0.25), (3.1, 3.3)] {
            let other = Joint { turn: Quaternion::about(Vec3::Y, to + core::f32::consts::TAU), ..about(to) };
            for part in [0.25, 0.5, 0.75] {
                let wanted = about(from + (to - from) * part).matrix();
                for to in [about(to), other] {
                    let mixed = about(from).towards(&to, part).matrix();
                    let off = mixed.0.iter().flatten().zip(wanted.0.iter().flatten()).map(|(a, b)| (a - b).abs());
                    assert!(off.fold(0.0, f32::max) < 1.0e-3);
                }
            }
        }
    }

    /// The fingers of a hand around the gun are mixed for nobody, those that the clips have to say something of go on with the
    /// body at every level, and none is held.
    #[test]
    fn fingers_are_the_guns_or_go_with_the_body() {
        let (left, right) = (joints("Left"), joints("Right"));
        assert_eq!([&left, &right].map(|hand| (0..=BONES).filter(|&bone| hand.has(bone)).count()), [15, 15]);
        let both = left.with(&right);
        for (feet, frames) in [(standing(0.1), 1), (standing(0.05), 2), (standing(0.01), 4)] {
            let mut game = Match::new();
            game.hands = Fingers { led: both, on_the_gun: both };
            assert_eq!(game.one(8, feet).mixed, BONES - 30, "the first frame");
            let count = |game: &mut Match| (0..40).map(|_| game.one(8, feet).mixed).sum::<usize>();
            count(&mut game);
            let mut alone = 0;
            for time in 0..8 {
                assert_eq!(count(&mut game), 40 / frames * (BONES - SMALL), "{frames}, {time}");
                // on each of the frames between two mixes once
                (0..time).for_each(|_| assert!(game.one(8, feet).mixed <= BONES - SMALL));
                // the right hand's leave the gun: they are there at once, of this frame or of one the body is shown between
                game.hands.on_the_gun = left;
                let mut mixed_alone = 0;
                for _ in 0..40 {
                    let Drawn { mixed, fingers, .. } = game.one(8, feet);
                    assert!([0, 15, BONES - SMALL + 15].contains(&mixed), "{mixed}");
                    mixed_alone += usize::from(mixed == 15);
                    let late = game.now.0 as f32 - fingers;
                    assert!((-ROUNDED..=8.0 * (frames - 1) as f32 + ROUNDED).contains(&late), "{frames}, {time}: {late}");
                }
                assert!(mixed_alone <= 1);
                alone += mixed_alone;
                assert_eq!(count(&mut game), 40 / frames * (BONES - SMALL + 15), "{frames}, {time}");
                // and are around it again
                game.hands.on_the_gun = both;
            }
            assert_eq!(alone, 8 / frames * (frames - 1), "{frames}");
        }
    }
}
