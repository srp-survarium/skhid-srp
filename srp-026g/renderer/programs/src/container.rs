//! The file around a program: the game's list of included files, the DXBC container and its two signatures.

use thiserror::Error;

use crate::bytes::{Bytes, Misread, Part};

/// The game puts a count and that many records of a path (260 bytes) and a time before the container.
const INCLUDE_RECORD: usize = 264;
/// Offset of the number of parts; the parts' offsets follow it.
const PART_COUNT: usize = 28;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ContainerError {
    #[error(transparent)]
    Misread(#[from] Misread),
    #[error("not a compiled program: it starts with {0:?} and not with DXBC")]
    NotAContainer([u8; 4]),
    #[error("the container has no part {0}")]
    NoPart(&'static str),
    #[error("signature element {name}{index} has the component type {kind}")]
    ElementKind { name: String, index: u32, kind: u32 },
}

/// The parts of one container that a run needs.
pub struct Container<'f> {
    pub inputs: Vec<Element>,
    pub outputs: Vec<Element>,
    pub resources: Bytes<'f>,
    pub code: Bytes<'f>,
}

/// The container in one of the game's shader files.
pub fn in_game_file(file: &[u8]) -> Result<&[u8], Misread> {
    let bytes = Bytes {
        part: Part::Includes,
        all: file,
    };
    let at = 4 + bytes.size(0)? * INCLUDE_RECORD;
    bytes.run(at, file.len().saturating_sub(at))
}

impl<'f> Container<'f> {
    pub fn read(file: &'f [u8]) -> Result<Self, ContainerError> {
        let bytes = Bytes {
            part: Part::Container,
            all: file,
        };
        let magic = bytes.run(0, 4)?;
        if magic != b"DXBC" {
            return Err(ContainerError::NotAContainer([
                magic[0], magic[1], magic[2], magic[3],
            ]));
        }
        let part = |tags: &[&'static str], part: Part| {
            for i in 0..bytes.size(PART_COUNT)? {
                let at = bytes.size(PART_COUNT + 4 + 4 * i)?;
                if tags.iter().any(|tag| {
                    bytes
                        .all
                        .get(at..)
                        .is_some_and(|rest| rest.starts_with(tag.as_bytes()))
                }) {
                    return Ok(Bytes {
                        part,
                        all: bytes.run(at + 8, bytes.size(at + 4)?)?,
                    });
                }
            }
            Err(ContainerError::NoPart(tags[0]))
        };
        Ok(Self {
            inputs: signature(part(&["ISGN"], Part::Inputs)?)?,
            outputs: signature(part(&["OSGN"], Part::Outputs)?)?,
            resources: part(&["RDEF"], Part::Resources)?,
            // Shader model 5 names the same part differently.
            code: part(&["SHDR", "SHEX"], Part::Code)?,
        })
    }
}

/// How the bits of a signature element are meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Unsigned,
    Signed,
    Float,
}

/// Where an element of a signature lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementPlace {
    /// Components of a numbered register: bit n of `components` is component n, and at least one is set.
    Register { number: u32, components: u8 },
    /// The one output without a number, `oDepth`.
    Depth,
}

/// One value a program takes or gives, by its name in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub index: u32,
    pub kind: ElementKind,
    pub place: ElementPlace,
}

impl Element {
    /// Names are compared as Direct3D does it, without regard to case.
    pub fn is(&self, name: &str, index: u32) -> bool {
        self.index == index && self.name.eq_ignore_ascii_case(name)
    }
}

fn signature(bytes: Bytes) -> Result<Vec<Element>, ContainerError> {
    const RECORD: usize = 24;
    (0..bytes.size(0)?)
        .map(|i| {
            let at = 8 + RECORD * i;
            let name = bytes.name(bytes.size(at)?)?.to_owned();
            let index = bytes.u32(at + 4)?;
            let kind = match bytes.u32(at + 12)? {
                1 => ElementKind::Unsigned,
                2 => ElementKind::Signed,
                3 => ElementKind::Float,
                kind => return Err(ContainerError::ElementKind { name, index, kind }),
            };
            let place = match bytes.u32(at + 16)? {
                u32::MAX => ElementPlace::Depth,
                number => ElementPlace::Register {
                    number,
                    components: bytes.u32(at + 20)? as u8 & 0xF,
                },
            };
            Ok(Element {
                name,
                index,
                kind,
                place,
            })
        })
        .collect()
}
