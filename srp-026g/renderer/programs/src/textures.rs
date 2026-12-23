//! What a program asks of its textures, and who answers.

use thiserror::Error;

use crate::code::At;
use crate::lane::Lane;
use crate::number::Number;
use crate::{Sampler, Texture};

/// Answers a program's reads of its textures: from pictures ([`Images`](crate::image::Images)), or from whatever
/// a test makes up.
pub trait Textures {
    /// The four components of a filtered read. For a comparing one, all four are its result.
    fn sample(&mut self, ask: &Sample) -> Result<[Number; 4], TextureFault>;

    /// The bits of one texel.
    fn load(&mut self, ask: &Load) -> Result<[Lane; 4], TextureFault>;

    fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault>;
}

/// Why a texture gives no answer.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TextureFault {
    #[error("no texture was given for {0}")]
    NoTexture(String),
    #[error("no sampler was given for {0}")]
    NoSampler(String),
    #[error("the texture given for {name} is a {given}, and the program reads a {wanted}")]
    WrongKind {
        name: String,
        given: &'static str,
        wanted: &'static str,
    },
}

/// Which pixel or vertex asks, and with which instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asker {
    pub at: At,
    /// 0 to 3 in a quad: along x first, then y. 0 for a vertex.
    pub pixel: usize,
}

/// A place in a texture. How many numbers count depends on its kind: two for a flat one, three for the others.
pub type Point = [Number; 3];

#[derive(Clone, Copy, Debug)]
pub struct Sample<'p> {
    pub by: Asker,
    pub texture: &'p Texture,
    pub sampler: &'p Sampler,
    pub point: Point,
    /// In texels of the level that is read.
    pub offset: [i8; 3],
    pub level: Level,
    /// For a comparing sample, what each texel is compared with.
    pub reference: Option<Number>,
}

#[derive(Clone, Copy, Debug)]
pub enum Level {
    Finest,
    At(Number),
    /// Chosen by how far the point moves from one pixel to the next, along x and along y of the screen.
    Gradients {
        across: Point,
        down: Point,
        bias: Number,
    },
    /// No neighbour pixels run this instruction, so the documents promise no level.
    Any,
}

#[derive(Clone, Copy, Debug)]
pub struct Load<'p> {
    pub by: Asker,
    pub texture: &'p Texture,
    /// The instruction's offset is in it.
    pub texel: [i32; 3],
    pub level: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Measure<'p> {
    pub by: Asker,
    pub texture: &'p Texture,
    pub level: u32,
}

/// The answer to `resinfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width, height and depth (or the number of layers) of the level asked for; 0 where there is none.
    pub extent: [u32; 3],
    pub levels: u32,
}
