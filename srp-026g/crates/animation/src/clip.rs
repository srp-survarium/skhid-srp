//! A clip (`cubic_spline_skeleton_animation`): for each of its bones nine channels, each a cubic between every two knots.

use engine_math::Vec3;

/// A clip's time is in frames; the engine asks in seconds.
pub const FRAMES_A_SECOND: f32 = 30.0;

/// A bone of a clip has nine channels: its place, its turn (Euler angles) and its scale.
const CHANNELS: usize = 9;
/// A channel's head: how many knots, and where its memory is from the head on, in bytes.
const CHANNEL_WORDS: usize = 2;
/// What a clip says of each bone of a skeleton: 48h bytes, which of the clip's bones it is at +44h.
const TRACK_WORDS: usize = 18;
const TRACK_BONE: usize = 17;

/// Where the clip's tracks start, in bytes from its first; where its bones' channels start; whether it moves its object.
const TRACKS: usize = 0;
const BONES: usize = 5;
const KIND: usize = 6;

/// A clip as the game's cook makes it, its bytes as words. An offset past its end is a broken clip: a panic.
#[derive(Clone, Copy, Debug)]
pub struct Clip<'a> {
    words: &'a [u32],
}

/// What a clip does with its object's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its first bone moves the object.
    Moves,
    /// It is laid over others, or stays where it is.
    Stays,
}

impl<'a> Clip<'a> {
    pub fn new(words: &'a [u32]) -> Self {
        Self { words }
    }

    pub fn kind(self) -> Kind {
        if self.words[KIND] == 0 { Kind::Moves } else { Kind::Stays }
    }

    /// The channels of what the skeleton's bone `track` is in this clip.
    pub fn bone(self, track: u32) -> Bone<'a> {
        let record = self.words[TRACKS] as usize / 4 + track as usize * TRACK_WORDS;
        self.channels(self.words[record + TRACK_BONE] as usize)
    }

    /// The channels of the clip's first bone, which moves its object.
    pub fn root(self) -> Bone<'a> {
        self.channels(0)
    }

    fn channels(self, bone: usize) -> Bone<'a> {
        let first = self.words[BONES] as usize / 4 + bone * CHANNELS * CHANNEL_WORDS;
        Bone { clip: self.words, first }
    }
}

/// One bone's nine channels.
#[derive(Clone, Copy, Debug)]
pub struct Bone<'a> {
    clip: &'a [u32],
    first: usize,
}

impl<'a> Bone<'a> {
    fn channel(self, index: usize) -> Channel<'a> {
        let head = self.first + index * CHANNEL_WORDS;
        let count = self.clip[head] as usize;
        let memory = head + self.clip[head + 1] as usize / 4;
        let (cubics, knots) = self.clip[memory..memory + 5 * count].split_at(4 * count);
        Channel { cubics, knots }
    }

    fn three(self, first: usize, frame: f32) -> Vec3 {
        Vec3::new(self.channel(first).at(frame), self.channel(first + 1).at(frame), self.channel(first + 2).at(frame))
    }

    /// Its place at a frame of the clip.
    pub fn place(self, frame: f32) -> Vec3 {
        self.three(0, frame)
    }

    /// Its turn, as angles about x, y and z.
    pub fn angles(self, frame: f32) -> Vec3 {
        self.three(3, frame)
    }

    pub fn scale(self, frame: f32) -> Vec3 {
        self.three(6, frame)
    }
}

/// One number over the clip's time: at each knot a cubic (its constant first) that holds until the next.
#[derive(Clone, Copy, Debug)]
pub struct Channel<'a> {
    cubics: &'a [u32],
    knots: &'a [u32],
}

impl Channel<'_> {
    /// Its value at any frame (`evaluate_frame` 0x3B3180). Which cubic is asked by the frame kept within the knots; the
    /// cubic itself is asked at the frame as it is, so past the last knot it goes on.
    pub fn at(self, frame: f32) -> f32 {
        let from = self.span(frame);
        let cubic: [f32; 4] = core::array::from_fn(|power| f32::from_bits(self.cubics[from * 4 + power]));
        let into = frame - f32::from_bits(self.knots[from]);
        ((cubic[3] * into + cubic[2]) * into + cubic[1]) * into + cubic[0]
    }

    /// The first knot whose span has the frame (`time_channel::domain` 0x3B3340).
    fn span(self, frame: f32) -> usize {
        let knot = |at: usize| f32::from_bits(self.knots[at]);
        let last = knot(self.knots.len() - 1);
        let within = if frame <= knot(0) {
            knot(0)
        } else if frame <= last {
            frame
        } else {
            last
        };
        // the knots go up, so the first span that ends at the frame or after it is the one
        self.knots[1..].iter().position(|&end| within <= f32::from_bits(end)).expect("a clip's knots go up")
    }
}
