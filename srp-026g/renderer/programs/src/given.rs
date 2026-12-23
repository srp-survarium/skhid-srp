//! What a run is given: constants and attributes, by the names the program has for them.

use thiserror::Error;

use crate::code::{BlockId, Component, Input};
use crate::container::{ElementKind, ElementPlace};
use crate::resources::{Constant, ConstantKind};
use crate::{ConstantBlock, Element, Program};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GivenError {
    #[error("the program has no constant {0}")]
    NoConstant(String),
    #[error("the program has no input {name}{index}")]
    NoAttribute { name: String, index: u32 },
    #[error("constant {name} has {wanted} words, not {given}")]
    Length {
        name: String,
        given: usize,
        wanted: usize,
    },
    #[error("constant {name} holds {holds}")]
    ConstantKind { name: String, holds: ConstantKind },
    #[error("input {name}{index} is of kind {kind:?}")]
    AttributeKind {
        name: String,
        index: u32,
        kind: ElementKind,
    },
}

/// The constants of one program. A word that was not given is an error once the program reads it.
#[derive(Clone, Debug)]
pub struct Constants<'p> {
    blocks: &'p [ConstantBlock],
    /// By block and word.
    words: Vec<Vec<Option<u32>>>,
}

impl<'p> Constants<'p> {
    pub fn of(program: &'p Program) -> Self {
        let words = program
            .blocks
            .iter()
            .map(|block| vec![None; 4 * block.rows as usize])
            .collect();
        Self {
            blocks: &program.blocks,
            words,
        }
    }

    /// Sets a constant of floats, with the padding between its rows if it has more than one.
    pub fn set(&mut self, name: &str, values: &[f32]) -> Result<&mut Self, GivenError> {
        self.write(
            name,
            &values.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            Some(ConstantKind::Float),
        )
    }

    /// Sets a constant of whole numbers.
    pub fn set_wholes(&mut self, name: &str, values: &[u32]) -> Result<&mut Self, GivenError> {
        self.write(name, values, Some(ConstantKind::Whole))
    }

    /// Sets any constant, a structure among them, by its raw words.
    pub fn set_words(&mut self, name: &str, values: &[u32]) -> Result<&mut Self, GivenError> {
        self.write(name, values, None)
    }

    /// Asks for every word of every constant.
    pub fn fill(&mut self, mut value: impl FnMut(&Constant, usize) -> u32) -> &mut Self {
        for (block, words) in self.blocks.iter().zip(&mut self.words) {
            for constant in &block.constants {
                for word in 0..constant.words {
                    if let Some(slot) = words.get_mut(constant.first_word + word) {
                        *slot = Some(value(constant, word));
                    }
                }
            }
        }
        self
    }

    fn find(&self, name: &str) -> Result<(usize, &'p Constant), GivenError> {
        let mut all = self
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(n, block)| block.constants.iter().map(move |c| (n, c)));
        all.find(|(_, constant)| constant.name == name)
            .ok_or_else(|| GivenError::NoConstant(name.to_owned()))
    }

    fn write(
        &mut self,
        name: &str,
        values: &[u32],
        kind: Option<ConstantKind>,
    ) -> Result<&mut Self, GivenError> {
        let (block, constant) = self.find(name)?;
        if kind.is_some_and(|kind| kind != constant.kind) {
            return Err(GivenError::ConstantKind {
                name: name.to_owned(),
                holds: constant.kind,
            });
        }
        if constant.words != values.len() {
            return Err(GivenError::Length {
                name: name.to_owned(),
                given: values.len(),
                wanted: constant.words,
            });
        }
        for (word, value) in values.iter().enumerate() {
            // The tail of a block that the program never reads is not declared.
            if let Some(slot) = self.words[block].get_mut(constant.first_word + word) {
                *slot = Some(*value);
            }
        }
        Ok(self)
    }

    /// The word, or the name of what was not given; nothing beyond the block.
    pub(crate) fn word(
        &self,
        block: BlockId,
        row: u32,
        component: Component,
    ) -> Option<Result<u32, String>> {
        let at = 4 * row as usize + component.at();
        let word = self.words[block.at()].get(at)?;
        Some(word.ok_or_else(|| {
            let block = &self.blocks[block.at()];
            let constant = block
                .constants
                .iter()
                .find(|c| (c.first_word..c.first_word + c.words).contains(&at));
            constant.map_or_else(
                || format!("{} at word {at}", block.name),
                |c| c.name.clone(),
            )
        }))
    }
}

/// The interpolated or per-vertex inputs of `N` pixels or vertices.
#[derive(Clone, Debug)]
pub struct Attributes<'p, const N: usize> {
    elements: &'p [Element],
    /// By register, then pixel.
    registers: Vec<[[Option<u32>; 4]; N]>,
}

impl<'p, const N: usize> Attributes<'p, N> {
    pub fn of(program: &'p Program) -> Self {
        let registers = vec![[[None; 4]; N]; program.code.inputs as usize];
        Self {
            elements: &program.inputs,
            registers,
        }
    }

    /// Sets a float input by its name and number, `TEXCOORD` and 1. Components the program does not have are
    /// dropped.
    pub fn set(
        &mut self,
        name: &str,
        index: u32,
        values: [[f32; 4]; N],
    ) -> Result<&mut Self, GivenError> {
        let wanted = |kind| kind == ElementKind::Float;
        self.write(
            name,
            index,
            values.map(|pixel| pixel.map(f32::to_bits)),
            wanted,
        )
    }

    /// Sets an input of whole numbers, such as the side of a triangle (all ones for its front).
    pub fn set_wholes(
        &mut self,
        name: &str,
        index: u32,
        values: [[u32; 4]; N],
    ) -> Result<&mut Self, GivenError> {
        self.write(name, index, values, |kind| kind != ElementKind::Float)
    }

    /// Asks for every component of every input, by pixel and component.
    pub fn fill(&mut self, mut value: impl FnMut(&Element, usize, Component) -> u32) -> &mut Self {
        for element in self.elements {
            let values =
                std::array::from_fn(|pixel| Component::ALL.map(|c| value(element, pixel, c)));
            self.place(element, values);
        }
        self
    }

    fn write(
        &mut self,
        name: &str,
        index: u32,
        values: [[u32; 4]; N],
        wanted: impl Fn(ElementKind) -> bool,
    ) -> Result<&mut Self, GivenError> {
        let element = self.elements.iter().find(|element| element.is(name, index));
        let element = element.ok_or_else(|| GivenError::NoAttribute {
            name: name.to_owned(),
            index,
        })?;
        if !wanted(element.kind) {
            return Err(GivenError::AttributeKind {
                name: name.to_owned(),
                index,
                kind: element.kind,
            });
        }
        self.place(element, values);
        Ok(self)
    }

    /// The first given value goes to the element's first component, wherever that lies in its register.
    fn place(&mut self, element: &Element, values: [[u32; 4]; N]) {
        let ElementPlace::Register { number, components } = element.place else {
            return;
        };
        // An input that the program never reads has a place in the signature and none in the code.
        let Some(register) = self.registers.get_mut(number as usize) else {
            return;
        };
        for (pixel, values) in register.iter_mut().zip(values) {
            let slots = Component::ALL
                .into_iter()
                .filter(|c| components >> c.at() & 1 != 0);
            for (slot, value) in slots.zip(values) {
                pixel[slot.at()] = Some(value);
            }
        }
    }

    /// The bits, or the name of the input that was not given.
    pub(crate) fn word(
        &self,
        register: Input,
        pixel: usize,
        component: Component,
    ) -> Result<u32, String> {
        self.registers[register.at()][pixel][component.at()].ok_or_else(|| {
            let here = |place| {
                matches!(place, ElementPlace::Register { number, components }
                if number == register.0 && components >> component.at() & 1 != 0)
            };
            let element = self.elements.iter().find(|element| here(element.place));
            element.map_or_else(
                || format!("v{}", register.0),
                |e| format!("{}{}", e.name, e.index),
            )
        })
    }
}
