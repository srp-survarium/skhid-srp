//! The names a program's code no longer has: its constants, textures and samplers, from the resource definitions.

use std::fmt;

use thiserror::Error;

use crate::bytes::{Bytes, Misread};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResourceError {
    #[error(transparent)]
    Misread(#[from] Misread),
    #[error("{name} is bound as kind {kind}, which no program here uses")]
    BindingKind { name: String, kind: u32 },
    #[error("constants are bound under the name {0}, but no such block is defined")]
    NoBlock(String),
    #[error("constant {name} is of type {kind}")]
    ConstantKind { name: String, kind: u16 },
}

/// The names behind the register numbers.
#[derive(Debug, Default)]
pub struct Resources {
    pub blocks: Vec<Bound<Vec<Constant>>>,
    pub textures: Vec<Bound<()>>,
    pub samplers: Vec<Bound<()>>,
}

/// What lies in one numbered register of its kind.
#[derive(Debug)]
pub struct Bound<T> {
    pub register: u32,
    pub name: String,
    pub holds: T,
}

/// How the bits of a constant are meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstantKind {
    Float,
    Whole,
    /// A structure, whose members may be of several kinds.
    Structure,
}

impl fmt::Display for ConstantKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Float => "floats",
            Self::Whole => "whole numbers",
            Self::Structure => "a structure",
        })
    }
}

/// One named constant of a block, by 32-bit words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constant {
    pub name: String,
    pub kind: ConstantKind,
    pub first_word: usize,
    pub words: usize,
}

pub fn read(bytes: Bytes) -> Result<Resources, ResourceError> {
    const BLOCK: usize = 24;
    const BINDING: usize = 32;
    // Shader model 5 gives a constant four more words, for the textures inside structures.
    let constant_size = if bytes.u16(16)? >= 0x0500 { 40 } else { 24 };
    let (blocks, blocks_at) = (bytes.size(0)?, bytes.size(4)?);
    let (bindings, bindings_at) = (bytes.size(8)?, bytes.size(12)?);

    let block = |name: &str| {
        for i in 0..blocks {
            let at = blocks_at + BLOCK * i;
            if bytes.name(bytes.size(at)?)? == name {
                let (count, first) = (bytes.size(at + 4)?, bytes.size(at + 8)?);
                return (0..count)
                    .map(|k| constant(bytes, first + constant_size * k))
                    .collect();
            }
        }
        Err(ResourceError::NoBlock(name.to_owned()))
    };

    let mut all = Resources::default();
    for i in 0..bindings {
        let at = bindings_at + BINDING * i;
        let name = bytes.name(bytes.size(at)?)?.to_owned();
        let register = bytes.u32(at + 20)?;
        match bytes.u32(at + 4)? {
            0 => all.blocks.push(Bound {
                register,
                holds: block(&name)?,
                name,
            }),
            2 => all.textures.push(Bound {
                register,
                name,
                holds: (),
            }),
            3 => all.samplers.push(Bound {
                register,
                name,
                holds: (),
            }),
            kind => return Err(ResourceError::BindingKind { name, kind }),
        }
    }
    Ok(all)
}

fn constant(bytes: Bytes, at: usize) -> Result<Constant, ResourceError> {
    let name = bytes.name(bytes.size(at)?)?.to_owned();
    let kind_at = bytes.size(at + 16)?;
    let (class, scalar) = (bytes.u16(kind_at)?, bytes.u16(kind_at + 2)?);
    let kind = match (class, scalar) {
        (5, _) => ConstantKind::Structure,
        (0..=3, 3) => ConstantKind::Float,
        // bool, int, uint.
        (0..=3, 1 | 2 | 19) => ConstantKind::Whole,
        (_, kind) => return Err(ResourceError::ConstantKind { name, kind }),
    };
    Ok(Constant {
        name,
        kind,
        first_word: bytes.size(at + 4)? / 4,
        words: bytes.size(at + 8)? / 4,
    })
}
