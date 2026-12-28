//! Runs the game's compiled Direct3D programs on the processor.
//!
//! Every shader of the renderer is written by hand and held to the program the game shipped. This crate is that
//! program's answer for any input, without a graphics card: [`Shipped::read`] takes a compiled program of shader
//! model 4.0 to 5.0, [`PixelProgram::run`] and [`VertexProgram::run`] execute it.
//!
//! Direct3D fixes some results to the bit and leaves others to the card. Each number of a run is therefore a
//! [`Lane`]: a nominal value and the set of what a card that follows the documents may hold in its place. The
//! run also lists, in [`Run::notes`], where the answer hangs on such a liberty and where a NaN or an infinity
//! first arose. Section numbers in comments are those of the Direct3D 11.3 functional specification.
//!
//! It is a tool for tests and never part of the renderer.

#![forbid(unsafe_code)]

mod bytes;
pub mod code;
mod container;
mod given;
pub mod image;
mod lane;
pub mod number;
mod resources;
mod run;
pub mod textures;
mod tokens;

use thiserror::Error;

pub use bytes::{Misread, Part, Wanted};
pub use container::{ContainerError, Element, ElementKind, ElementPlace, in_game_file};
pub use given::{Attributes, Constants, GivenError};
pub use lane::{Lane, May};
pub use resources::{Constant, ConstantKind, ResourceError};
pub use run::{Certainty, Fate, LOOP_LIMIT, Note, Remark, Run, RunError, RunFault, Shaded};
pub use tokens::{CodeError, CodeFault};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProgramError {
    #[error(transparent)]
    Container(#[from] ContainerError),
    #[error(transparent)]
    Resources(#[from] ResourceError),
    #[error(transparent)]
    Code(#[from] CodeError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Vertex,
    Pixel,
}

/// A block of constants bound to one register, `cb0`.
#[derive(Debug)]
pub struct ConstantBlock {
    pub name: String,
    pub register: u32,
    /// How many rows of four numbers the program declares.
    pub rows: u32,
    /// None reaches beyond another; the space between them has no name.
    pub constants: Vec<Constant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureKind {
    Buffer,
    /// `texture2d`.
    Flat,
    /// `texture2darray`.
    Layers,
    /// `texture3d`.
    Volume,
    Cube,
}

impl TextureKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Buffer => "buffer",
            Self::Flat => "2D texture",
            Self::Layers => "2D texture array",
            Self::Volume => "3D texture",
            Self::Cube => "cube texture",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texture {
    /// `t51` for the one in register 51 when the program does not define it.
    pub name: String,
    pub register: u32,
    pub kind: TextureKind,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sampler {
    pub name: String,
    pub register: u32,
    /// Compares each texel with a reference before it filters.
    pub compares: bool,
}

/// A compiled program and the names of everything it reads and writes.
#[derive(Debug)]
pub struct Program {
    pub inputs: Vec<Element>,
    pub outputs: Vec<Element>,
    pub blocks: Vec<ConstantBlock>,
    pub textures: Vec<Texture>,
    pub samplers: Vec<Sampler>,
    pub code: code::Code,
}

/// Runs for one vertex.
#[derive(Debug)]
pub struct VertexProgram(Program);

/// Runs for four neighbouring pixels at once, which its derivatives need.
#[derive(Debug)]
pub struct PixelProgram(Program);

#[derive(Debug)]
pub enum Shipped {
    Vertex(VertexProgram),
    Pixel(PixelProgram),
}

impl Shipped {
    /// Reads a compiled program, which starts with `DXBC`. In the game's own files the list of included files
    /// comes first: see [`in_game_file`].
    pub fn read(compiled: &[u8]) -> Result<Self, ProgramError> {
        let container = container::Container::read(compiled)?;
        let names = resources::read(container.resources)?;
        let tokens::Parsed {
            stage,
            blocks,
            textures,
            samplers,
            code,
        } = tokens::read(container.code, names)?;
        let program = Program {
            inputs: container.inputs,
            outputs: container.outputs,
            blocks,
            textures,
            samplers,
            code,
        };
        Ok(match stage {
            Stage::Vertex => Self::Vertex(VertexProgram(program)),
            Stage::Pixel => Self::Pixel(PixelProgram(program)),
        })
    }

    pub fn program(&self) -> &Program {
        match self {
            Self::Vertex(VertexProgram(program)) | Self::Pixel(PixelProgram(program)) => program,
        }
    }
}

impl VertexProgram {
    pub fn program(&self) -> &Program {
        &self.0
    }

    pub fn run(
        &self,
        attributes: &Attributes<1>,
        constants: &Constants,
        textures: &mut dyn textures::Textures,
    ) -> Result<Run<'_, 1>, RunError> {
        run::run(&self.0, attributes, constants, textures)
    }
}

impl PixelProgram {
    pub fn program(&self) -> &Program {
        &self.0
    }

    /// The pixels come along x first, then y.
    pub fn run(
        &self,
        attributes: &Attributes<4>,
        constants: &Constants,
        textures: &mut dyn textures::Textures,
    ) -> Result<Run<'_, 4>, RunError> {
        run::run(&self.0, attributes, constants, textures)
    }
}
