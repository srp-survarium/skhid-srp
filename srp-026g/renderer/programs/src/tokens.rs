//! From the 32-bit words of a program to typed instructions. The layout of the words is that of
//! `d3d12TokenizedProgramFormat.hpp`.

use thiserror::Error;

use crate::bytes::{Bytes, Misread};
use crate::code::*;
use crate::number::{Comparison, Rounding};
use crate::resources::{Bound, Resources};
use crate::{ConstantBlock, Sampler, Stage, Texture, TextureKind};

#[derive(Debug, Error, PartialEq, Eq)]
#[error("word {word} of the code{}: {fault}", .opcode.map(|o| format!(" ({})", o.name())).unwrap_or_default())]
pub struct CodeError {
    pub word: usize,
    pub opcode: Option<Opcode>,
    pub fault: CodeFault,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CodeFault {
    #[error(transparent)]
    Misread(#[from] Misread),
    #[error("the code ends inside an instruction")]
    Ended,
    #[error("the program is for stage {0}: only pixel (0) and vertex (1) programs are run")]
    Stage(u32),
    #[error("there is no instruction with the number {0}")]
    NoSuchInstruction(u32),
    #[error("this instruction is not supported")]
    Unsupported,
    #[error("this instruction has no meaning in a vertex program")]
    NotInVertexPrograms,
    #[error(
        "the driver may reorder this arithmetic, so no result is promised: compile it with /Gis"
    )]
    Reordered,
    #[error("texture kind {0} is not supported")]
    TextureKind(u32),
    #[error("sampler mode {0} is not supported")]
    SamplerMode(u32),
    #[error("a table of kind {0} is not supported")]
    Table(u32),
    #[error("extended word {0:#x} is not supported")]
    Extension(u32),
    #[error("operand {0:#x} cannot stand here")]
    Operand(u32),
    #[error("an operand is {0:?}, which this instruction does not allow")]
    Sign(Sign),
    #[error("{what} register {number} is not declared")]
    NotDeclared { what: &'static str, number: u32 },
    #[error("{what} register {number} has no name in the resource definitions")]
    NoName { what: &'static str, number: u32 },
    #[error("a block is not closed, or closed twice")]
    Unbalanced,
    #[error("a comparing sample needs a comparing sampler, and only it")]
    WrongSampler,
}

/// What the code part gives: the code itself and the tables it declares, each with its name.
pub struct Parsed {
    pub stage: Stage,
    pub blocks: Vec<ConstantBlock>,
    pub textures: Vec<Texture>,
    pub samplers: Vec<Sampler>,
    pub code: Code,
}

pub fn read(bytes: Bytes, names: Resources) -> Result<Parsed, CodeError> {
    let mut reader = Reader {
        bytes,
        names,
        at: 0,
        end: 0,
        opcode: None,
        step: 0,
        stage: Stage::Pixel,
        reorders: false,
        out: Tables::default(),
    };
    let result = reader.program();
    let body = result.map_err(|fault| CodeError {
        word: reader.at,
        opcode: reader.opcode,
        fault,
    })?;
    let Tables {
        blocks,
        textures,
        samplers,
        code,
    } = reader.out;
    Ok(Parsed {
        stage: reader.stage,
        blocks,
        textures,
        samplers,
        code: Code { body, ..code },
    })
}

#[derive(Default)]
struct Tables {
    blocks: Vec<ConstantBlock>,
    textures: Vec<Texture>,
    samplers: Vec<Sampler>,
    code: Code,
}

struct Reader<'f> {
    bytes: Bytes<'f>,
    names: Resources,
    /// The next word, and the first one after the current instruction.
    at: usize,
    end: usize,
    opcode: Option<Opcode>,
    step: u32,
    stage: Stage,
    /// Arithmetic may be reordered where an instruction is not marked as precise (model 5 only).
    reorders: bool,
    out: Tables,
}

type Parse<T> = Result<T, CodeFault>;

/// What closed a block.
#[derive(PartialEq)]
enum Closed {
    Else,
    EndIf,
    EndLoop,
    EndOfCode,
}

/// The first word of an instruction.
#[derive(Clone, Copy)]
struct Head(u32);

impl Head {
    fn bits(self, low: u32, count: u32) -> u32 {
        self.0 >> low & ((1 << count) - 1)
    }

    fn saturated(self) -> bool {
        self.bits(13, 1) != 0
    }

    /// The `_nz` forms of the conditional instructions.
    fn when_set(self) -> bool {
        self.bits(18, 1) != 0
    }
}

/// An operand before it is known what it may be.
struct Operand {
    word: u32,
    sign: Sign,
}

impl Operand {
    fn components(&self) -> u32 {
        self.word & 3
    }

    /// How the four components are chosen: 0 a mask, 1 a swizzle, 2 one of them.
    fn choice(&self) -> u32 {
        self.word >> 2 & 3
    }

    fn kind(&self) -> u32 {
        self.word >> 12 & 0xFF
    }

    fn dimensions(&self) -> u32 {
        self.word >> 20 & 3
    }

    fn swizzle(&self) -> [Component; 4] {
        match self.choice() {
            1 => std::array::from_fn(|n| Component::from_bits(self.word >> (4 + 2 * n))),
            _ => [Component::from_bits(self.word >> 4); 4],
        }
    }

    fn refused(&self) -> CodeFault {
        CodeFault::Operand(self.word)
    }
}

impl Reader<'_> {
    fn next(&mut self) -> Parse<u32> {
        let word = self.bytes.u32(4 * self.at)?;
        if self.at >= self.end {
            return Err(CodeFault::Ended);
        }
        self.at += 1;
        Ok(word)
    }

    fn program(&mut self) -> Parse<Block> {
        self.end = 2;
        let version = self.next()?;
        self.stage = match version >> 16 {
            0 => Stage::Pixel,
            1 => Stage::Vertex,
            stage => return Err(CodeFault::Stage(stage)),
        };
        let words = self.next()? as usize;
        let (body, closed) = self.block(words)?;
        if closed == Closed::EndOfCode {
            Ok(body)
        } else {
            Err(CodeFault::Unbalanced)
        }
    }

    /// Reads instructions up to the one that closes the block.
    fn block(&mut self, words: usize) -> Parse<(Block, Closed)> {
        let mut block = Block::new();
        loop {
            self.opcode = None;
            if self.at == words {
                return Ok((block, Closed::EndOfCode));
            }
            let start = self.at;
            self.end = start + 1;
            let head = Head(self.next()?);
            let opcode = Opcode::from_number(head.bits(0, 11))
                .ok_or(CodeFault::NoSuchInstruction(head.bits(0, 11)))?;
            self.opcode = Some(opcode);
            if opcode.name() == "customdata" {
                self.table(head, start)?;
                continue;
            }
            self.end = start + head.bits(24, 7) as usize;
            let offset = self.extensions(head)?;
            if opcode.name().starts_with("dcl_") {
                self.declaration(opcode, head)?;
                continue;
            }
            let at = At(self.step);
            self.step += 1;
            let closed = match opcode.name() {
                "else" => Some(Closed::Else),
                "endif" => Some(Closed::EndIf),
                "endloop" => Some(Closed::EndLoop),
                _ => None,
            };
            if let Some(closed) = closed {
                return Ok((block, closed));
            }
            let does = self.instruction(opcode, head, offset, words)?;
            block.push(Step { at, opcode, does });
        }
    }

    fn finished(&self) -> Parse<()> {
        if self.at == self.end {
            Ok(())
        } else {
            Err(CodeFault::Ended)
        }
    }

    /// The words between an instruction's first and its operands: a texel offset; for shader model 5 also the
    /// kind of texture, which the declaration has said already.
    fn extensions(&mut self, head: Head) -> Parse<[i8; 3]> {
        let mut offset = [0; 3];
        let mut more = head.bits(31, 1) != 0;
        while more {
            let word = self.next()?;
            more = word >> 31 != 0;
            match word & 0x3F {
                1 => offset = [9, 13, 17].map(|low| ((word >> low & 0xF) as i8) << 4 >> 4),
                2 | 3 => {}
                _ => return Err(CodeFault::Extension(word)),
            }
        }
        Ok(offset)
    }

    /// The table of numbers in the code (`dcl_immediateConstantBuffer`).
    fn table(&mut self, head: Head, start: usize) -> Parse<()> {
        const NUMBERS: u32 = 3;
        if head.bits(11, 21) != NUMBERS {
            return Err(CodeFault::Table(head.bits(11, 21)));
        }
        self.end = start + 2;
        self.end = start + self.next()? as usize;
        while self.at < self.end {
            let row = [self.next()?, self.next()?, self.next()?, self.next()?];
            self.out.code.table.push(row);
        }
        Ok(())
    }

    fn declaration(&mut self, opcode: Opcode, head: Head) -> Parse<()> {
        const INPUT: u32 = 1;
        const OUTPUT: u32 = 2;
        const SAMPLER: u32 = 6;
        const TEXTURE: u32 = 7;
        const BLOCK: u32 = 8;
        const DEPTH: u32 = 12;
        match opcode.name() {
            "dcl_resource" => {
                let kind = match head.bits(11, 5) {
                    1 => TextureKind::Buffer,
                    3 => TextureKind::Flat,
                    5 => TextureKind::Volume,
                    6 => TextureKind::Cube,
                    8 => TextureKind::Layers,
                    kind => return Err(CodeFault::TextureKind(kind)),
                };
                let register = self.declared(TEXTURE)?;
                self.next()?;
                // Some programs were given one more texture after they were compiled, without a definition.
                let bound = name_of(&mut self.names.textures, "texture", register);
                let name = bound.map_or_else(|_| format!("t{register}"), |bound| bound.name);
                self.out.textures.push(Texture {
                    name,
                    register,
                    kind,
                });
            }
            "dcl_sampler" => {
                let compares = match head.bits(11, 4) {
                    0 => false,
                    1 => true,
                    mode => return Err(CodeFault::SamplerMode(mode)),
                };
                let register = self.declared(SAMPLER)?;
                let name = name_of(&mut self.names.samplers, "sampler", register)?.name;
                self.out.samplers.push(Sampler {
                    name,
                    register,
                    compares,
                });
            }
            "dcl_constantbuffer" => {
                let operand = self.operand()?;
                if operand.kind() != BLOCK || operand.dimensions() != 2 {
                    return Err(operand.refused());
                }
                let (register, rows) = (self.next()?, self.next()?);
                let Bound {
                    name,
                    holds: constants,
                    ..
                } = name_of(&mut self.names.blocks, "constant", register)?;
                self.out.blocks.push(ConstantBlock {
                    name,
                    register,
                    rows,
                    constants,
                });
            }
            "dcl_input" | "dcl_input_ps" | "dcl_input_siv" | "dcl_input_sgv"
            | "dcl_input_ps_siv" | "dcl_input_ps_sgv" => {
                let register = self.declared(INPUT)?;
                self.out.code.inputs = self.out.code.inputs.max(register + 1);
                const CONSTANT: u32 = 1;
                if head.bits(11, 4) == CONSTANT {
                    self.out.code.flat_inputs.insert(register);
                }
                self.at = self.end;
            }
            "dcl_output" | "dcl_output_siv" | "dcl_output_sgv" => {
                let operand = self.operand()?;
                match operand.kind() {
                    OUTPUT if operand.dimensions() == 1 => {
                        let register = self.next()?;
                        self.out.code.outputs = self.out.code.outputs.max(register + 1);
                    }
                    DEPTH => {}
                    _ => return Err(operand.refused()),
                }
                self.at = self.end;
            }
            "dcl_temps" => self.out.code.temps = self.next()?,
            "dcl_indexableTemp" => {
                let (number, registers, _components) = (self.next()?, self.next()?, self.next()?);
                if number as usize != self.out.code.arrays.len() {
                    return Err(CodeFault::NotDeclared {
                        what: "array",
                        number: self.out.code.arrays.len() as u32,
                    });
                }
                self.out.code.arrays.push(ArraySize { registers });
            }
            "dcl_globalFlags" => self.reorders = head.bits(11, 1) != 0,
            _ => return Err(CodeFault::Unsupported),
        }
        self.finished()
    }

    /// The register number of a declared operand of this kind.
    fn declared(&mut self, kind: u32) -> Parse<u32> {
        let operand = self.operand()?;
        if operand.kind() != kind || operand.dimensions() != 1 || operand.word >> 22 & 7 != 0 {
            return Err(operand.refused());
        }
        self.next()
    }

    fn operand(&mut self) -> Parse<Operand> {
        let word = self.next()?;
        let mut sign = Sign::Kept;
        if word >> 31 != 0 {
            let extension = self.next()?;
            const MODIFIER: u32 = 1;
            // Above the modifier lies the least precision, which shader model 4 does not have.
            if extension & 0x3F != MODIFIER || extension >> 14 != 0 {
                return Err(CodeFault::Extension(extension));
            }
            sign = match extension >> 6 & 0xFF {
                0 => Sign::Kept,
                1 => Sign::Negated,
                2 => Sign::Absolute,
                3 => Sign::NegatedAbsolute,
                _ => return Err(CodeFault::Extension(extension)),
            };
        }
        Ok(Operand { word, sign })
    }

    /// The index of an operand in its dimension `n`.
    fn index(&mut self, operand: &Operand, n: u32) -> Parse<Index> {
        let (base, relative) = match operand.word >> (22 + 3 * n) & 7 {
            0 => (self.next()?, false),
            2 => (0, true),
            3 => (self.next()?, true),
            _ => return Err(operand.refused()),
        };
        let plus = if relative {
            Some(Box::new(self.scalar()?))
        } else {
            None
        };
        Ok(Index { base, plus })
    }

    fn scalar(&mut self) -> Parse<Scalar> {
        let operand = self.operand()?;
        let one = operand.components() == 1 || operand.choice() == 2;
        if !one || operand.sign != Sign::Kept {
            return Err(operand.refused());
        }
        Ok(Scalar {
            register: self.register(&operand)?,
            component: operand.swizzle()[0],
        })
    }

    fn checked(&self, what: &'static str, number: u32, count: usize) -> Parse<u32> {
        if (number as usize) < count {
            Ok(number)
        } else {
            Err(CodeFault::NotDeclared { what, number })
        }
    }

    /// The register an operand reads, from the words after its first.
    fn register(&mut self, operand: &Operand) -> Parse<Register> {
        Ok(match (operand.kind(), operand.dimensions()) {
            (0, 1) => {
                let number = self.fixed(operand, 0)?;
                Register::Temp(Temp(self.checked(
                    "temporary",
                    number,
                    self.out.code.temps as usize,
                )?))
            }
            (1, 1) => {
                let number = self.fixed(operand, 0)?;
                Register::Input(Input(self.checked(
                    "input",
                    number,
                    self.out.code.inputs as usize,
                )?))
            }
            (3, 2) => {
                let (array, index) = self.array(operand)?;
                Register::Array(array, index)
            }
            (4, 0) if operand.components() == 1 => Register::Literal([self.next()?; 4]),
            (4, 0) => Register::Literal([self.next()?, self.next()?, self.next()?, self.next()?]),
            (8, 2) => {
                let register = self.fixed(operand, 0)?;
                let index = self.index(operand, 1)?;
                let block = self.out.blocks.iter().position(|b| b.register == register);
                let block = block.ok_or(CodeFault::NotDeclared {
                    what: "constant",
                    number: register,
                })?;
                if index.plus.is_none() {
                    self.checked("constant", index.base, self.out.blocks[block].rows as usize)?;
                }
                Register::Constant(BlockId(block as u32), index)
            }
            (9, 1) => {
                let index = self.index(operand, 0)?;
                if index.plus.is_none() {
                    self.checked("table", index.base, self.out.code.table.len())?;
                }
                Register::Table(index)
            }
            _ => return Err(operand.refused()),
        })
    }

    /// An index the program does not compute.
    fn fixed(&mut self, operand: &Operand, n: u32) -> Parse<u32> {
        let Index { base, plus: None } = self.index(operand, n)? else {
            return Err(operand.refused());
        };
        Ok(base)
    }

    fn array(&mut self, operand: &Operand) -> Parse<(Array, Index)> {
        let number = self.fixed(operand, 0)?;
        let index = self.index(operand, 1)?;
        let array = Array(self.checked("array", number, self.out.code.arrays.len())?);
        if index.plus.is_none() {
            self.checked(
                "array",
                index.base,
                self.out.code.arrays[array.at()].registers as usize,
            )?;
        }
        Ok((array, index))
    }

    fn float(&mut self) -> Parse<Float> {
        let operand = self.operand()?;
        let register = self.register(&operand)?;
        // A literal has its components in order, and no choice of them.
        let swizzle = if matches!(register, Register::Literal(_)) {
            Component::ALL
        } else {
            operand.swizzle()
        };
        Ok(Float {
            read: Read { register, swizzle },
            sign: operand.sign,
        })
    }

    fn whole(&mut self) -> Parse<Whole> {
        let Float { read, sign } = self.float()?;
        match sign {
            Sign::Kept => Ok(Whole {
                read,
                negated: false,
            }),
            Sign::Negated => Ok(Whole {
                read,
                negated: true,
            }),
            Sign::Absolute | Sign::NegatedAbsolute => Err(CodeFault::Sign(sign)),
        }
    }

    fn bits(&mut self) -> Parse<Read> {
        match self.float()? {
            Float {
                read,
                sign: Sign::Kept,
            } => Ok(read),
            Float { sign, .. } => Err(CodeFault::Sign(sign)),
        }
    }

    /// Where a result goes, or nothing for the `null` register.
    fn optional_target(&mut self) -> Parse<Option<Target>> {
        const NULL: u32 = 13;
        const DEPTH: u32 = 12;
        let operand = self.operand()?;
        if operand.sign != Sign::Kept {
            return Err(CodeFault::Sign(operand.sign));
        }
        if operand.kind() == NULL {
            return Ok(None);
        }
        if operand.kind() == DEPTH {
            return Ok(Some(Target {
                place: Place::Depth,
                mask: Mask::X,
            }));
        }
        if operand.components() != 2 || operand.choice() != 0 {
            return Err(operand.refused());
        }
        let mask = Mask::from_bits(operand.word >> 4).ok_or(operand.refused())?;
        let place = match operand.kind() {
            0 => {
                let number = self.fixed(&operand, 0)?;
                Place::Temp(Temp(self.checked(
                    "temporary",
                    number,
                    self.out.code.temps as usize,
                )?))
            }
            2 => {
                let number = self.fixed(&operand, 0)?;
                Place::Output(Output(self.checked(
                    "output",
                    number,
                    self.out.code.outputs as usize,
                )?))
            }
            3 => {
                let (array, index) = self.array(&operand)?;
                Place::Array(array, index)
            }
            _ => return Err(operand.refused()),
        };
        Ok(Some(Target { place, mask }))
    }

    fn target(&mut self) -> Parse<Target> {
        let word = self.at;
        let target = self.optional_target()?;
        target.ok_or(CodeFault::Operand(self.bytes.u32(4 * word)?))
    }

    fn float_target(&mut self, head: Head) -> Parse<FloatTarget> {
        Ok(FloatTarget {
            target: self.target()?,
            saturated: head.saturated(),
        })
    }

    fn condition(&mut self, head: Head) -> Parse<Condition> {
        Ok(Condition {
            of: self.scalar()?,
            when_set: head.when_set(),
        })
    }

    fn texture(&mut self) -> Parse<(TextureId, [Component; 4])> {
        let operand = self.operand()?;
        if (operand.kind(), operand.dimensions()) != (7, 1) {
            return Err(operand.refused());
        }
        let number = self.fixed(&operand, 0)?;
        let place = self.out.textures.iter().position(|t| t.register == number);
        let place = place.ok_or(CodeFault::NotDeclared {
            what: "texture",
            number,
        })?;
        Ok((TextureId(place as u32), operand.swizzle()))
    }

    fn sampler(&mut self) -> Parse<SamplerId> {
        let operand = self.operand()?;
        if (operand.kind(), operand.dimensions()) != (6, 1) {
            return Err(operand.refused());
        }
        let number = self.fixed(&operand, 0)?;
        let place = self.out.samplers.iter().position(|s| s.register == number);
        Ok(SamplerId(place.ok_or(CodeFault::NotDeclared {
            what: "sampler",
            number,
        })? as u32))
    }

    fn sample(&mut self, head: Head, name: &str, offset: [i8; 3]) -> Parse<Instruction> {
        let to = self.float_target(head)?;
        let point = self.float()?;
        let (texture, swizzle) = self.texture()?;
        let sampler = self.sampler()?;
        let level = match name {
            "sample" => LevelFrom::Quad { bias: None },
            "sample_b" => LevelFrom::Quad {
                bias: Some(self.float()?),
            },
            "sample_l" => LevelFrom::Operand(self.float()?),
            "sample_d" => LevelFrom::Gradients(self.float()?, self.float()?),
            _ => LevelFrom::FinestCompared(self.float()?),
        };
        if self.stage == Stage::Vertex && matches!(level, LevelFrom::Quad { .. }) {
            return Err(CodeFault::NotInVertexPrograms);
        }
        if self.out.samplers[sampler.at()].compares != matches!(level, LevelFrom::FinestCompared(_))
        {
            return Err(CodeFault::WrongSampler);
        }
        Ok(Instruction::Sample(Box::new(SampleOp {
            to,
            point,
            texture,
            swizzle,
            sampler,
            offset,
            level,
        })))
    }

    fn instruction(
        &mut self,
        opcode: Opcode,
        head: Head,
        offset: [i8; 3],
        words: usize,
    ) -> Parse<Instruction> {
        let one = |r: &mut Self, op: fn(Float) -> FloatOp| {
            Ok(Instruction::Float(r.float_target(head)?, op(r.float()?)))
        };
        let two = |r: &mut Self, op: fn(Float, Float) -> FloatOp| {
            Ok(Instruction::Float(
                r.float_target(head)?,
                op(r.float()?, r.float()?),
            ))
        };
        let round = |r: &mut Self, how| {
            Ok(Instruction::Float(
                r.float_target(head)?,
                FloatOp::Round(how, r.float()?),
            ))
        };
        let dot = |r: &mut Self, length| {
            Ok(Instruction::Float(
                r.float_target(head)?,
                FloatOp::Dot(length, r.float()?, r.float()?),
            ))
        };
        let compare = |r: &mut Self, how| {
            Ok(Instruction::Bits(
                r.target()?,
                BitsOp::CompareFloats(how, r.float()?, r.float()?),
            ))
        };
        let compare_wholes = |r: &mut Self, how| {
            Ok(Instruction::Bits(
                r.target()?,
                BitsOp::CompareWholes(how, r.whole()?, r.whole()?),
            ))
        };
        let wholes = |r: &mut Self, op| {
            Ok(Instruction::Bits(
                r.target()?,
                BitsOp::Whole(op, r.whole()?, r.whole()?),
            ))
        };
        let pixels_only = |r: &Self| {
            if r.stage == Stage::Pixel {
                Ok(())
            } else {
                Err(CodeFault::NotInVertexPrograms)
            }
        };

        let name = opcode.name();
        let result = match name {
            "add" => two(self, FloatOp::Add),
            "mul" => two(self, FloatOp::Multiply),
            "div" => two(self, FloatOp::Divide),
            "min" => two(self, FloatOp::Least),
            "max" => two(self, FloatOp::Greatest),
            "mad" => {
                let to = self.float_target(head)?;
                Ok(Instruction::Float(
                    to,
                    FloatOp::MultiplyAdd(self.float()?, self.float()?, self.float()?),
                ))
            }
            "dp2" => dot(self, DotLength::Two),
            "dp3" => dot(self, DotLength::Three),
            "dp4" => dot(self, DotLength::Four),
            "exp" => one(self, FloatOp::Exponential),
            "log" => one(self, FloatOp::Logarithm),
            "sqrt" => one(self, FloatOp::SquareRoot),
            "rsq" => one(self, FloatOp::ReciprocalSquareRoot),
            "rcp" => one(self, FloatOp::Reciprocal),
            "frc" => one(self, FloatOp::Fraction),
            "round_ne" => round(self, Rounding::NearestEven),
            "round_ni" => round(self, Rounding::Down),
            "round_pi" => round(self, Rounding::Up),
            "round_z" => round(self, Rounding::TowardsZero),
            "lt" => compare(self, Comparison::Less),
            "ge" => compare(self, Comparison::GreaterOrEqual),
            "eq" => compare(self, Comparison::Equal),
            "ne" => compare(self, Comparison::NotEqual),
            "ieq" => compare_wholes(self, WholeComparison::Equal),
            "ine" => compare_wholes(self, WholeComparison::NotEqual),
            "ilt" => compare_wholes(self, WholeComparison::LessSigned),
            "ige" => compare_wholes(self, WholeComparison::GreaterOrEqualSigned),
            "ult" => compare_wholes(self, WholeComparison::LessUnsigned),
            "uge" => compare_wholes(self, WholeComparison::GreaterOrEqualUnsigned),
            "iadd" => wholes(self, WholeOp::Add),
            "imin" => wholes(self, WholeOp::LeastSigned),
            "imax" => wholes(self, WholeOp::GreatestSigned),
            "umin" => wholes(self, WholeOp::LeastUnsigned),
            "umax" => wholes(self, WholeOp::GreatestUnsigned),
            "ishl" => wholes(self, WholeOp::ShiftLeft),
            "ishr" => wholes(self, WholeOp::ShiftRightSigned),
            "ushr" => wholes(self, WholeOp::ShiftRightUnsigned),
            "xor" => wholes(self, WholeOp::ExclusiveOr),
            // The upper half of the product is asked for by no program.
            "imul" => match self.optional_target()? {
                None => wholes(self, WholeOp::Multiply),
                Some(_) => Err(CodeFault::Unsupported),
            },
            "imad" => {
                let to = self.target()?;
                Ok(Instruction::Bits(
                    to,
                    BitsOp::MultiplyAdd(self.whole()?, self.whole()?, self.whole()?),
                ))
            }
            "and" => Ok(Instruction::Bits(
                self.target()?,
                BitsOp::And(self.bits()?, self.bits()?),
            )),
            "or" => Ok(Instruction::Bits(
                self.target()?,
                BitsOp::Or(self.bits()?, self.bits()?),
            )),
            "not" => Ok(Instruction::Bits(self.target()?, BitsOp::Not(self.bits()?))),
            "ineg" => Ok(Instruction::Bits(
                self.target()?,
                BitsOp::Negate(self.bits()?),
            )),
            "ftoi" => Ok(Instruction::Bits(
                self.target()?,
                BitsOp::FromFloat(Signedness::Signed, self.float()?),
            )),
            "ftou" => Ok(Instruction::Bits(
                self.target()?,
                BitsOp::FromFloat(Signedness::Unsigned, self.float()?),
            )),
            "itof" => Ok(Instruction::ToFloat(
                self.float_target(head)?,
                Signedness::Signed,
                self.whole()?,
            )),
            "utof" => Ok(Instruction::ToFloat(
                self.float_target(head)?,
                Signedness::Unsigned,
                self.whole()?,
            )),
            "mov" => Ok(Instruction::Move(self.float_target(head)?, self.float()?)),
            "movc" => Ok(Instruction::Select(
                self.float_target(head)?,
                self.bits()?,
                self.float()?,
                self.float()?,
            )),
            "sincos" => {
                let mut target = || {
                    let target = self.optional_target()?;
                    Ok::<_, CodeFault>(target.map(|target| FloatTarget {
                        target,
                        saturated: head.saturated(),
                    }))
                };
                let (sine, cosine) = (target()?, target()?);
                Ok(Instruction::SineCosine {
                    sine,
                    cosine,
                    of: self.float()?,
                })
            }
            "udiv" => {
                let (quotient, remainder) = (self.optional_target()?, self.optional_target()?);
                Ok(Instruction::Divide {
                    quotient,
                    remainder,
                    of: self.bits()?,
                    by: self.bits()?,
                })
            }
            "deriv_rtx" | "deriv_rty" => {
                pixels_only(self)?;
                let along = if name == "deriv_rtx" {
                    ScreenAxis::X
                } else {
                    ScreenAxis::Y
                };
                Ok(Instruction::Derivative(
                    self.float_target(head)?,
                    along,
                    self.float()?,
                ))
            }
            "sample" | "sample_b" | "sample_l" | "sample_d" | "sample_c_lz" => {
                self.sample(head, name, offset)
            }
            "ld" => {
                let (to, texel) = (self.target()?, self.whole()?);
                let (texture, swizzle) = self.texture()?;
                Ok(Instruction::Load(LoadOp {
                    to,
                    texel,
                    texture,
                    swizzle,
                    offset,
                }))
            }
            "resinfo" => {
                let form = match head.bits(11, 2) {
                    0 => SizeAs::Float,
                    2 => SizeAs::Unsigned,
                    _ => return Err(CodeFault::Unsupported),
                };
                let (to, level) = (self.target()?, self.scalar()?);
                let (texture, swizzle) = self.texture()?;
                Ok(Instruction::Size(SizeOp {
                    to,
                    level,
                    texture,
                    swizzle,
                    form,
                }))
            }
            "if" => {
                let test = self.condition(head)?;
                self.finished()?;
                let (then, closed) = self.block(words)?;
                let otherwise = match closed {
                    Closed::EndIf => Block::new(),
                    Closed::Else => match self.block(words)? {
                        (otherwise, Closed::EndIf) => otherwise,
                        _ => return Err(CodeFault::Unbalanced),
                    },
                    Closed::EndLoop | Closed::EndOfCode => return Err(CodeFault::Unbalanced),
                };
                return Ok(Instruction::If {
                    test,
                    then,
                    otherwise,
                });
            }
            "loop" => {
                self.finished()?;
                return match self.block(words)? {
                    (body, Closed::EndLoop) => Ok(Instruction::Loop(body)),
                    _ => Err(CodeFault::Unbalanced),
                };
            }
            "break" => Ok(Instruction::Break(When::Always)),
            "breakc" => Ok(Instruction::Break(When::If(self.condition(head)?))),
            "continue" => Ok(Instruction::Continue(When::Always)),
            "continuec" => Ok(Instruction::Continue(When::If(self.condition(head)?))),
            "ret" => Ok(Instruction::Return(When::Always)),
            "retc" => Ok(Instruction::Return(When::If(self.condition(head)?))),
            "discard" => {
                pixels_only(self)?;
                Ok(Instruction::Discard(self.condition(head)?))
            }
            _ => Err(CodeFault::Unsupported),
        }?;
        if let Instruction::Float(to, _) = &result
            && self.reorders
            && !to
                .target
                .mask
                .components()
                .all(|c| head.bits(19 + c.at() as u32, 1) != 0)
        {
            return Err(CodeFault::Reordered);
        }
        self.finished()?;
        Ok(result)
    }
}

/// Takes the name of a register out of the resource definitions.
fn name_of<T>(names: &mut Vec<Bound<T>>, what: &'static str, number: u32) -> Parse<Bound<T>> {
    let place = names.iter().position(|bound| bound.register == number);
    Ok(names.swap_remove(place.ok_or(CodeFault::NoName { what, number })?))
}
