//! Executes a program for one vertex or for a quad of pixels.
//!
//! Where a branch hangs on a comparison that is open, the run follows the nominal outcome and says so
//! ([`Remark::OpenBranch`]); the sets of the numbers after it then hold for that path alone.

use std::fmt;

use thiserror::Error;

use crate::code::*;
use crate::given::{Attributes, Constants};
use crate::lane::Lane;
use crate::number::{self, Decision, Number, Product};
use crate::textures::{Asker, Level, Load, Measure, Point, Sample, Size, TextureFault, Textures};
use crate::{ElementPlace, Program, TextureKind};

/// Turns of one loop after which a run gives up.
pub const LOOP_LIMIT: u32 = 1 << 16;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("instruction {} ({}): {fault}", .at.0, .opcode.name())]
pub struct RunError {
    pub at: At,
    pub opcode: Opcode,
    pub fault: RunFault,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RunFault {
    #[error("{0} was not given")]
    NotGiven(String),
    #[error(transparent)]
    Texture(#[from] TextureFault),
    #[error("the loop does not end within {LOOP_LIMIT} turns")]
    Endless,
    #[error("array {} has no register {index}", .array.0)]
    ArrayBounds { array: Array, index: u32 },
}

/// Something about a run that its numbers alone do not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub at: At,
    pub opcode: Opcode,
    /// The pixel it happened in first.
    pub pixel: usize,
    pub remark: Remark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    /// In the nominal run.
    Nominal,
    /// Only on some other card that the documents allow.
    Possible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remark {
    /// A NaN came out where none went in.
    Nan(Certainty),
    /// An infinity came out where none went in.
    Infinity(Certainty),
    /// A comparison gives true on one card and false on another.
    OpenComparison,
    /// The way through the program hangs on such a comparison.
    OpenBranch,
    /// Whether the pixel is kept hangs on such a comparison.
    OpenDiscard,
    /// A register is read that nothing was written to: its content is undefined.
    Unwritten,
    /// The register to read or write, or the texel to load, differs from card to card.
    OpenIndex,
    /// A constant beyond its block is read. That gives 0, or whatever follows in a larger buffer.
    BeyondBlock,
    /// A derivative, or a sample that chooses its level by one, where not all four pixels run.
    LoneDerivative,
}

/// What became of a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Kept,
    Discarded,
    Open { nominal_kept: bool },
}

/// The outputs of one vertex or pixel.
#[derive(Clone, Debug)]
pub struct Shaded {
    /// By register and component; nothing where the program wrote nothing.
    pub outputs: Vec<[Option<Lane>; 4]>,
    pub depth: Option<Lane>,
    pub fate: Fate,
}

#[derive(Debug)]
pub struct Run<'p, const N: usize> {
    program: &'p Program,
    pub shaded: [Shaded; N],
    /// In the order they arose, each remark once for an instruction.
    pub notes: Vec<Note>,
}

impl<const N: usize> Run<'_, N> {
    /// An output by its name and number, `SV_Target` and 0: its components in order, for each pixel.
    pub fn output(&self, name: &str, index: u32) -> Option<[Vec<Option<Lane>>; N]> {
        let element = self
            .program
            .outputs
            .iter()
            .find(|element| element.is(name, index))?;
        Some(std::array::from_fn(|pixel| match element.place {
            ElementPlace::Depth => vec![self.shaded[pixel].depth],
            ElementPlace::Register { number, components } => {
                let register = self.shaded[pixel]
                    .outputs
                    .get(number as usize)
                    .copied()
                    .unwrap_or_default();
                let used = Component::ALL
                    .into_iter()
                    .filter(|c| components >> c.at() & 1 != 0);
                used.map(|c| register[c.at()]).collect()
            }
        }))
    }

    /// Whether the sets of the results hold for every card: no branch was open.
    pub fn covers_every_card(&self) -> bool {
        self.notes
            .iter()
            .all(|note| note.remark != Remark::OpenBranch)
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "instruction {} ({}), pixel {}: {:?}",
            self.at.0,
            self.opcode.name(),
            self.pixel,
            self.remark
        )
    }
}

/// Whether a value is a NaN or an infinity: on no card, on some, or in the nominal run.
#[derive(Clone, Copy, Debug)]
struct Oddity {
    nan: Option<Certainty>,
    infinity: Option<Certainty>,
}

impl Oddity {
    const NONE: Self = Self {
        nan: None,
        infinity: None,
    };

    fn of(x: Number) -> Self {
        let certainty = |nominal: bool, possible: bool| match (nominal, possible) {
            (true, _) => Some(Certainty::Nominal),
            (false, true) => Some(Certainty::Possible),
            (false, false) => None,
        };
        Self {
            nan: certainty(x.nominal().is_nan(), x.may().may_be_nan()),
            infinity: certainty(x.nominal().is_infinite(), x.may().may_be_infinite()),
        }
    }

    fn and(self, other: Self) -> Self {
        let surer = |a: Option<Certainty>, b: Option<Certainty>| match (a, b) {
            (Some(Certainty::Nominal), _) | (_, Some(Certainty::Nominal)) => {
                Some(Certainty::Nominal)
            }
            (a, b) => a.or(b),
        };
        Self {
            nan: surer(self.nan, other.nan),
            infinity: surer(self.infinity, other.infinity),
        }
    }

    /// What is in `self` and was in none of the operands.
    fn beyond(self, went_in: Self) -> impl Iterator<Item = Remark> {
        let new = |out: Option<Certainty>, went_in: Option<Certainty>| match (out, went_in) {
            (Some(Certainty::Nominal), None | Some(Certainty::Possible)) => {
                Some(Certainty::Nominal)
            }
            (Some(Certainty::Possible), None) => Some(Certainty::Possible),
            _ => None,
        };
        let nan = new(self.nan, went_in.nan).map(Remark::Nan);
        nan.into_iter()
            .chain(new(self.infinity, went_in.infinity).map(Remark::Infinity))
    }
}

/// The result of a float instruction before `_sat`, with what went into it.
struct Made {
    result: Number,
    went_in: Oddity,
}

/// Where a vertex or pixel stands in the block that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    On,
    /// Waits for the loop to end, or for its next turn.
    Broken,
    Continued,
    Returned,
}

/// A register of one pixel: nothing where nothing was written yet.
type Written = [Option<Lane>; 4];
type Results<const N: usize> = [Written; N];

struct Machine<'r, const N: usize> {
    program: &'r Program,
    attributes: &'r Attributes<'r, N>,
    constants: &'r Constants<'r>,
    textures: &'r mut dyn Textures,
    going: [Going; N],
    temps: Vec<[Written; N]>,
    arrays: Vec<Vec<[Written; N]>>,
    shaded: [Shaded; N],
    notes: Vec<Note>,
    at: At,
    opcode: Opcode,
}

pub(crate) fn run<'p, const N: usize>(
    program: &'p Program,
    attributes: &Attributes<N>,
    constants: &Constants,
    textures: &mut dyn Textures,
) -> Result<Run<'p, N>, RunError> {
    let code = &program.code;
    let nothing = Shaded {
        outputs: vec![[None; 4]; code.outputs as usize],
        depth: None,
        fate: Fate::Kept,
    };
    let mut machine = Machine {
        program,
        attributes,
        constants,
        textures,
        going: [Going::On; N],
        temps: vec![[[None; 4]; N]; code.temps as usize],
        arrays: code
            .arrays
            .iter()
            .map(|array| vec![[[None; 4]; N]; array.registers as usize])
            .collect(),
        shaded: std::array::from_fn(|_| nothing.clone()),
        notes: Vec::new(),
        at: At(0),
        opcode: Opcode::NONE,
    };
    match machine.block(&code.body) {
        Ok(()) => Ok(Run {
            program,
            shaded: machine.shaded,
            notes: machine.notes,
        }),
        Err(fault) => Err(RunError {
            at: machine.at,
            opcode: machine.opcode,
            fault,
        }),
    }
}

type Outcome<T> = Result<T, RunFault>;

impl<const N: usize> Machine<'_, N> {
    fn note(&mut self, pixel: usize, remark: Remark) {
        let (at, opcode) = (self.at, self.opcode);
        if !self
            .notes
            .iter()
            .any(|note| note.at == at && note.remark == remark)
        {
            self.notes.push(Note {
                at,
                opcode,
                pixel,
                remark,
            });
        }
    }

    fn pixels(&self) -> impl Iterator<Item = usize> + use<N> {
        let going = self.going;
        (0..N).filter(move |pixel| going[*pixel] == Going::On)
    }

    fn all_on(&self) -> bool {
        self.going.iter().all(|going| *going == Going::On)
    }

    fn block(&mut self, block: &Block) -> Outcome<()> {
        for step in block {
            if self.pixels().next().is_none() {
                break;
            }
            (self.at, self.opcode) = (step.at, step.opcode);
            self.step(&step.does)?;
        }
        Ok(())
    }

    fn step(&mut self, does: &Instruction) -> Outcome<()> {
        match does {
            Instruction::If {
                test,
                then,
                otherwise,
            } => {
                let before = self.going;
                let mut taken = [false; N];
                for pixel in self.pixels() {
                    taken[pixel] = self.holds(test, pixel)?;
                }
                // The pixels of the other side wait as if they had left a loop, and then go on.
                let mut after = before;
                for (side, block) in [(true, then), (false, otherwise)] {
                    for pixel in 0..N {
                        self.going[pixel] = if taken[pixel] == side {
                            before[pixel]
                        } else {
                            Going::Broken
                        };
                    }
                    self.block(block)?;
                    for pixel in 0..N {
                        if taken[pixel] == side && before[pixel] == Going::On {
                            after[pixel] = self.going[pixel];
                        }
                    }
                }
                self.going = after;
            }
            Instruction::Loop(body) => {
                let before = self.going;
                let (at, opcode) = (self.at, self.opcode);
                let mut turns = 0;
                while self.pixels().next().is_some() {
                    if turns == LOOP_LIMIT {
                        (self.at, self.opcode) = (at, opcode);
                        return Err(RunFault::Endless);
                    }
                    turns += 1;
                    self.block(body)?;
                    self.resume(before, Going::Continued);
                }
                self.resume(before, Going::Broken);
            }
            Instruction::Break(when) => self.leave(when, Going::Broken)?,
            Instruction::Continue(when) => self.leave(when, Going::Continued)?,
            Instruction::Return(when) => self.leave(when, Going::Returned)?,
            Instruction::Discard(test) => {
                for pixel in self.pixels() {
                    let discards = self.decide(test, pixel)?;
                    let fate = &mut self.shaded[pixel].fate;
                    // The pixel runs on: its neighbours need it for their derivatives (22.5.1).
                    *fate = match (*fate, discards) {
                        (Fate::Discarded, _) | (_, Decision::Sure(true)) => Fate::Discarded,
                        (fate, Decision::Sure(false)) => fate,
                        (Fate::Kept, Decision::Open { nominal }) => Fate::Open {
                            nominal_kept: !nominal,
                        },
                        (Fate::Open { nominal_kept }, Decision::Open { nominal }) => Fate::Open {
                            nominal_kept: nominal_kept && !nominal,
                        },
                    };
                    if discards.is_open() {
                        self.note(pixel, Remark::OpenDiscard);
                    }
                }
            }
            _ => self.compute(does)?,
        }
        Ok(())
    }

    /// Lets those that ran `before` and stopped for `reason` run again.
    fn resume(&mut self, before: [Going; N], reason: Going) {
        for (going, before) in self.going.iter_mut().zip(before) {
            if before == Going::On && *going == reason {
                *going = Going::On;
            }
        }
    }

    fn leave(&mut self, when: &When, to: Going) -> Outcome<()> {
        for pixel in self.pixels() {
            let leaves = match when {
                When::Always => true,
                When::If(test) => self.holds(test, pixel)?,
            };
            if leaves {
                self.going[pixel] = to;
            }
        }
        Ok(())
    }

    fn decide(&mut self, test: &Condition, pixel: usize) -> Outcome<Decision> {
        let set = self.scalar(&test.of, pixel)?.any_bit();
        Ok(if test.when_set { set } else { set.inverted() })
    }

    /// The nominal outcome of a test that the way through the program hangs on.
    fn holds(&mut self, test: &Condition, pixel: usize) -> Outcome<bool> {
        let decision = self.decide(test, pixel)?;
        if decision.is_open() {
            self.note(pixel, Remark::OpenBranch);
        }
        Ok(decision.nominal())
    }

    /// Runs an instruction that writes registers: first all of its results, then the writes, for a target may
    /// also be read.
    fn compute(&mut self, does: &Instruction) -> Outcome<()> {
        match does {
            Instruction::Float(to, op) => {
                self.each_float(to, |machine, pixel, c| machine.float_op(op, pixel, c))
            }
            Instruction::ToFloat(to, sign, of) => self.each_float(to, |machine, pixel, c| {
                let lane = machine.whole(of, pixel, c)?;
                Ok(Made {
                    result: float_of_whole(lane, *sign),
                    went_in: Oddity::NONE,
                })
            }),
            Instruction::Move(to, of) => {
                let mut results = [[None; 4]; N];
                for pixel in self.pixels() {
                    for c in to.target.mask.components() {
                        results[pixel][c.at()] = Some(self.moved(of, to.saturated, pixel, c)?);
                    }
                }
                self.write(&to.target, results)
            }
            Instruction::Select(to, test, yes, no) => {
                let mut results = [[None; 4]; N];
                for pixel in self.pixels() {
                    for c in to.target.mask.components() {
                        let decision = self.read(test, pixel, c)?.any_bit();
                        let mut side = |of| self.moved(of, to.saturated, pixel, c);
                        results[pixel][c.at()] = Some(match decision {
                            Decision::Sure(true) => side(yes)?,
                            Decision::Sure(false) => side(no)?,
                            Decision::Open { nominal } => {
                                let (yes, no) = (side(yes)?, side(no)?);
                                yes.or(no, if nominal { yes } else { no }.nominal())
                            }
                        });
                    }
                }
                self.write(&to.target, results)
            }
            Instruction::Bits(to, op) => {
                let mut results = [[None; 4]; N];
                for pixel in self.pixels() {
                    for c in to.mask.components() {
                        results[pixel][c.at()] = Some(self.bits_op(op, pixel, c)?);
                    }
                }
                self.write(to, results)
            }
            Instruction::SineCosine { sine, cosine, of } => {
                let mut results = [[[None; 4]; N]; 2];
                for (wave, to) in [sine, cosine].into_iter().enumerate() {
                    let Some(to) = to else { continue };
                    results[wave] = self.floats(to, |machine, pixel, c| {
                        let x = machine.float(of, pixel, c)?;
                        let (sine, cosine) = number::sine_and_cosine(x);
                        Ok(Made {
                            result: if wave == 0 { sine } else { cosine },
                            went_in: Oddity::of(x),
                        })
                    })?;
                }
                self.write_each(
                    [
                        sine.as_ref().map(|to| &to.target),
                        cosine.as_ref().map(|to| &to.target),
                    ],
                    results,
                )
            }
            Instruction::Divide {
                quotient,
                remainder,
                of,
                by,
            } => {
                let mut results = [[[None; 4]; N]; 2];
                let divisions = [u32::checked_div, u32::checked_rem];
                let targets = [quotient, remainder];
                for ((to, divide), results) in targets.iter().zip(divisions).zip(&mut results) {
                    let Some(to) = to else { continue };
                    for pixel in self.pixels() {
                        for c in to.mask.components() {
                            let (a, b) = (self.read(of, pixel, c)?, self.read(by, pixel, c)?);
                            // Both are all ones for a division by zero (22.12.9).
                            results[pixel][c.at()] =
                                Some(a.whole_op(b, |a, b| divide(a, b).unwrap_or(u32::MAX)));
                        }
                    }
                }
                self.write_each([quotient.as_ref(), remainder.as_ref()], results)
            }
            Instruction::Derivative(to, along, of) => {
                let lone = !self.all_on() && !self.is_steady(of);
                self.each_float(to, |machine, pixel, c| {
                    let mut made = machine.derivative(of, *along, pixel, c)?;
                    if lone {
                        machine.note(pixel, Remark::LoneDerivative);
                        made.result = Number::anything(made.result.nominal());
                    }
                    Ok(made)
                })
            }
            Instruction::Sample(sample) => self.sample(sample),
            Instruction::Load(load) => self.load(load),
            Instruction::Size(size) => self.size(size),
            Instruction::If { .. }
            | Instruction::Loop(_)
            | Instruction::Break(_)
            | Instruction::Continue(_)
            | Instruction::Return(_)
            | Instruction::Discard(_) => unreachable!("`step` runs these itself"),
        }
    }
}

/// Operands: one component at a time, so that nothing is read that the instruction does not use.
impl<const N: usize> Machine<'_, N> {
    /// The register number, and whether every card computes the same.
    fn index(&mut self, index: &Index, pixel: usize) -> Outcome<(u32, bool)> {
        let Some(plus) = &index.plus else {
            return Ok((index.base, true));
        };
        let lane = self.scalar(plus, pixel)?;
        if lane.sure().is_none() {
            self.note(pixel, Remark::OpenIndex);
        }
        Ok((
            index.base.wrapping_add(lane.nominal()),
            lane.sure().is_some(),
        ))
    }

    fn scalar(&mut self, scalar: &Scalar, pixel: usize) -> Outcome<Lane> {
        self.component(&scalar.register, pixel, scalar.component)
    }

    fn component(&mut self, register: &Register, pixel: usize, c: Component) -> Outcome<Lane> {
        let written = match register {
            Register::Literal(bits) => return Ok(Lane::bits(bits[c.at()])),
            Register::Input(input) => {
                return self
                    .attributes
                    .word(*input, pixel, c)
                    .map(Lane::bits)
                    .map_err(RunFault::NotGiven);
            }
            Register::Constant(block, index) => {
                let (row, sure) = self.index(index, pixel)?;
                let word = self
                    .constants
                    .word(*block, row, c)
                    .transpose()
                    .map_err(RunFault::NotGiven)?;
                return Ok(self.constant(word, sure, pixel));
            }
            Register::Table(index) => {
                let (row, sure) = self.index(index, pixel)?;
                let word = self
                    .program
                    .code
                    .table
                    .get(row as usize)
                    .map(|row| row[c.at()]);
                return Ok(self.constant(word, sure, pixel));
            }
            Register::Temp(temp) => self.temps[temp.at()][pixel][c.at()],
            Register::Array(array, index) => {
                let (index, sure) = self.index(index, pixel)?;
                let register = self.arrays[array.at()].get(index as usize);
                let lane = register.ok_or(RunFault::ArrayBounds {
                    array: *array,
                    index,
                })?[pixel][c.at()];
                if sure {
                    lane
                } else {
                    lane.map(|lane| Lane::anything(lane.nominal()))
                }
            }
        };
        if written.is_none() {
            self.note(pixel, Remark::Unwritten);
        }
        Ok(written.unwrap_or(Lane::anything(0)))
    }

    fn constant(&mut self, word: Option<u32>, sure: bool, pixel: usize) -> Lane {
        if word.is_none() {
            self.note(pixel, Remark::BeyondBlock);
        }
        match word {
            Some(word) if sure => Lane::bits(word),
            _ => Lane::anything(word.unwrap_or(0)),
        }
    }

    fn read(&mut self, read: &Read, pixel: usize, c: Component) -> Outcome<Lane> {
        self.component(&read.register, pixel, read.swizzle[c.at()])
    }

    fn whole(&mut self, of: &Whole, pixel: usize, c: Component) -> Outcome<Lane> {
        let lane = self.read(&of.read, pixel, c)?;
        Ok(if of.negated {
            lane.whole_op(lane, |x, _| x.wrapping_neg())
        } else {
            lane
        })
    }

    fn float(&mut self, of: &Float, pixel: usize, c: Component) -> Outcome<Number> {
        let x = self.read(&of.read, pixel, c)?.number();
        Ok(match of.sign {
            Sign::Kept => x,
            Sign::Negated => x.negate(),
            Sign::Absolute => x.absolute(),
            Sign::NegatedAbsolute => x.absolute().negate(),
        })
    }

    /// `mov` and `movc` move bits, unless they also do float work (3.1.3.2).
    fn moved(&mut self, of: &Float, saturated: bool, pixel: usize, c: Component) -> Outcome<Lane> {
        if of.sign == Sign::Kept && !saturated {
            return self.read(&of.read, pixel, c);
        }
        let x = self.float(of, pixel, c)?;
        Ok(if saturated { number::saturate(x) } else { x }.into())
    }

    fn product(&mut self, a: &Float, b: &Float, pixel: usize, c: Component) -> Outcome<Product> {
        let same = a.sign == b.sign
            && a.read.register == b.read.register
            && a.read.swizzle[c.at()] == b.read.swizzle[c.at()];
        let x = self.float(a, pixel, c)?;
        Ok(if same {
            Product::Square(x)
        } else {
            Product::Of(x, self.float(b, pixel, c)?)
        })
    }

    fn products<const K: usize>(&mut self, a: &Float, b: &Float, pixel: usize) -> Outcome<Made> {
        let mut products = [Product::Square(Number::exact(0.0)); K];
        for (product, c) in products.iter_mut().zip(Component::ALL) {
            *product = self.product(a, b, pixel, c)?;
        }
        let went_in = products
            .iter()
            .map(|p| oddity_of(*p))
            .fold(Oddity::NONE, Oddity::and);
        Ok(Made {
            result: number::sum(products, None),
            went_in,
        })
    }

    fn float_op(&mut self, op: &FloatOp, pixel: usize, c: Component) -> Outcome<Made> {
        let mut two = |a, b, f: fn(Number, Number) -> Number| {
            let (a, b) = (self.float(a, pixel, c)?, self.float(b, pixel, c)?);
            Ok(Made {
                result: f(a, b),
                went_in: Oddity::of(a).and(Oddity::of(b)),
            })
        };
        let (of, f): (_, fn(Number) -> Number) = match op {
            FloatOp::Add(a, b) => return two(a, b, number::add),
            FloatOp::Divide(a, b) => return two(a, b, number::divide),
            FloatOp::Least(a, b) => return two(a, b, number::least),
            FloatOp::Greatest(a, b) => return two(a, b, number::greatest),
            FloatOp::Multiply(a, b) => {
                let product = self.product(a, b, pixel, c)?;
                return Ok(Made {
                    result: number::multiply(product),
                    went_in: oddity_of(product),
                });
            }
            FloatOp::MultiplyAdd(a, b, rest) => {
                let (product, rest) = (self.product(a, b, pixel, c)?, self.float(rest, pixel, c)?);
                let went_in = oddity_of(product).and(Oddity::of(rest));
                return Ok(Made {
                    result: number::sum([product], Some(rest)),
                    went_in,
                });
            }
            FloatOp::Dot(DotLength::Two, a, b) => return self.products::<2>(a, b, pixel),
            FloatOp::Dot(DotLength::Three, a, b) => return self.products::<3>(a, b, pixel),
            FloatOp::Dot(DotLength::Four, a, b) => return self.products::<4>(a, b, pixel),
            FloatOp::Round(how, of) => {
                let x = self.float(of, pixel, c)?;
                return Ok(Made {
                    result: number::round(x, *how),
                    went_in: Oddity::of(x),
                });
            }
            FloatOp::Exponential(of) => (of, number::exponential),
            FloatOp::Logarithm(of) => (of, number::logarithm),
            FloatOp::SquareRoot(of) => (of, number::square_root),
            FloatOp::ReciprocalSquareRoot(of) => (of, number::reciprocal_square_root),
            FloatOp::Reciprocal(of) => (of, number::reciprocal),
            FloatOp::Fraction(of) => (of, number::fraction),
        };
        let x = self.float(of, pixel, c)?;
        Ok(Made {
            result: f(x),
            went_in: Oddity::of(x),
        })
    }

    fn bits_op(&mut self, op: &BitsOp, pixel: usize, c: Component) -> Outcome<Lane> {
        Ok(match op {
            BitsOp::And(a, b) => self.read(a, pixel, c)?.and(self.read(b, pixel, c)?),
            BitsOp::Or(a, b) => self.read(a, pixel, c)?.with_bits(self.read(b, pixel, c)?),
            BitsOp::Not(a) => self.read(a, pixel, c)?.invert(),
            BitsOp::Negate(a) => {
                let a = self.read(a, pixel, c)?;
                a.whole_op(a, |a, _| a.wrapping_neg())
            }
            BitsOp::Whole(op, a, b) => {
                let (a, b) = (self.whole(a, pixel, c)?, self.whole(b, pixel, c)?);
                a.whole_op(b, |a, b| whole_op(*op, a, b))
            }
            BitsOp::MultiplyAdd(a, b, rest) => {
                let (a, b, rest) = (
                    self.whole(a, pixel, c)?,
                    self.whole(b, pixel, c)?,
                    self.whole(rest, pixel, c)?,
                );
                a.whole_op(b, u32::wrapping_mul)
                    .whole_op(rest, u32::wrapping_add)
            }
            BitsOp::CompareWholes(how, a, b) => {
                let (a, b) = (self.whole(a, pixel, c)?, self.whole(b, pixel, c)?);
                self.compared(a.compare_whole(b, |a, b| compare_whole(*how, a, b)), pixel)
            }
            BitsOp::CompareFloats(how, a, b) => {
                let (a, b) = (self.float(a, pixel, c)?, self.float(b, pixel, c)?);
                self.compared(number::compare(a, b, *how), pixel)
            }
            BitsOp::FromFloat(sign, of) => whole_of_float(self.float(of, pixel, c)?, *sign),
        })
    }

    fn compared(&mut self, decision: Decision, pixel: usize) -> Lane {
        if decision.is_open() {
            self.note(pixel, Remark::OpenComparison);
        }
        decision.into()
    }
}

/// Derivatives and textures.
impl<const N: usize> Machine<'_, N> {
    /// Whether an operand is one that has a derivative even where not all pixels run: an input or a constant.
    fn is_steady(&self, of: &Float) -> bool {
        matches!(
            of.read.register,
            Register::Input(_)
                | Register::Literal(_)
                | Register::Constant(_, Index { plus: None, .. })
        )
    }

    /// The nominal difference is that of the pixel's own row or column. The documents ask for one pair of them
    /// per quad and leave open which.
    fn derivative(
        &mut self,
        of: &Float,
        along: ScreenAxis,
        pixel: usize,
        c: Component,
    ) -> Outcome<Made> {
        let (step, across) = match along {
            ScreenAxis::X => (1, 2),
            ScreenAxis::Y => (2, 1),
        };
        let mut difference = |from: usize| {
            let (here, next) = (self.float(of, from, c)?, self.float(of, from | step, c)?);
            Ok::<_, RunFault>(Made {
                result: number::add(next, here.negate()),
                went_in: Oddity::of(here).and(Oddity::of(next)),
            })
        };
        let own = difference(pixel & !step)?;
        let other = difference((pixel & !step) ^ across)?;
        let result = Number::among(
            own.result.nominal(),
            own.result.may().or(other.result.may()),
        );
        Ok(Made {
            result,
            went_in: own.went_in.and(other.went_in),
        })
    }

    fn point(&mut self, of: &Float, texture: TextureId, pixel: usize) -> Outcome<Point> {
        let mut point = [Number::exact(0.0); 3];
        for (slot, c) in point
            .iter_mut()
            .zip(Component::ALL)
            .take(coordinates(self.program.textures[texture.at()].kind))
        {
            *slot = self.float(of, pixel, c)?;
        }
        Ok(point)
    }

    fn sample(&mut self, sample: &SampleOp) -> Outcome<()> {
        let program = self.program;
        let texture = &program.textures[sample.texture.at()];
        let x = Component::ALL[0];
        let mut answers = [[Number::exact(0.0); 4]; N];
        for pixel in self.pixels() {
            let point = self.point(&sample.point, sample.texture, pixel)?;
            let mut reference = None;
            let level = match &sample.level {
                LevelFrom::Operand(level) => Level::At(self.float(level, pixel, x)?),
                LevelFrom::Gradients(across, down) => Level::Gradients {
                    across: self.point(across, sample.texture, pixel)?,
                    down: self.point(down, sample.texture, pixel)?,
                    bias: Number::exact(0.0),
                },
                LevelFrom::FinestCompared(with) => {
                    reference = Some(self.float(with, pixel, x)?);
                    Level::Finest
                }
                LevelFrom::Quad { .. } if !self.all_on() && !self.is_steady(&sample.point) => {
                    self.note(pixel, Remark::LoneDerivative);
                    Level::Any
                }
                LevelFrom::Quad { bias } => {
                    let bias = bias
                        .as_ref()
                        .map(|bias| self.float(bias, pixel, x))
                        .transpose()?;
                    let (mut across, mut down) = ([Number::exact(0.0); 3], [Number::exact(0.0); 3]);
                    for (n, c) in Component::ALL
                        .into_iter()
                        .enumerate()
                        .take(coordinates(texture.kind))
                    {
                        across[n] = self
                            .derivative(&sample.point, ScreenAxis::X, pixel, c)?
                            .result;
                        down[n] = self
                            .derivative(&sample.point, ScreenAxis::Y, pixel, c)?
                            .result;
                    }
                    Level::Gradients {
                        across,
                        down,
                        bias: bias.unwrap_or(Number::exact(0.0)),
                    }
                }
            };
            answers[pixel] = self.textures.sample(&Sample {
                by: Asker { at: self.at, pixel },
                texture,
                sampler: &program.samplers[sample.sampler.at()],
                point,
                offset: sample.offset,
                level,
                reference,
            })?;
        }
        self.each_float(&sample.to, |_, pixel, c| {
            Ok(Made {
                result: answers[pixel][sample.swizzle[c.at()].at()],
                went_in: Oddity::NONE,
            })
        })
    }

    fn load(&mut self, load: &LoadOp) -> Outcome<()> {
        let program = self.program;
        let texture = &program.textures[load.texture.at()];
        let mut results = [[None; 4]; N];
        for pixel in self.pixels() {
            let mut texel = [0; 3];
            let mut sure = true;
            let used = coordinates(texture.kind);
            for (n, c) in Component::ALL.into_iter().enumerate().take(used) {
                let lane = self.whole(&load.texel, pixel, c)?;
                sure &= lane.sure().is_some();
                // Layers have no offset (22.4.6).
                let offset = if texture.kind == TextureKind::Layers && n == 2 {
                    0
                } else {
                    load.offset[n]
                };
                texel[n] = (lane.nominal() as i32).wrapping_add(i32::from(offset));
            }
            let mut level = 0;
            if texture.kind != TextureKind::Buffer {
                let lane = self.whole(&load.texel, pixel, Component::ALL[3])?;
                sure &= lane.sure().is_some();
                level = lane.nominal();
            }
            if !sure {
                self.note(pixel, Remark::OpenIndex);
            }
            let answer = self.textures.load(&Load {
                by: Asker { at: self.at, pixel },
                texture,
                texel,
                level,
            })?;
            for c in load.to.mask.components() {
                let lane = answer[load.swizzle[c.at()].at()];
                self.note_odd(Oddity::of(lane.number()), Oddity::NONE, pixel);
                results[pixel][c.at()] = Some(if sure {
                    lane
                } else {
                    Lane::anything(lane.nominal())
                });
            }
        }
        self.write(&load.to, results)
    }

    fn size(&mut self, size: &SizeOp) -> Outcome<()> {
        let program = self.program;
        let texture = &program.textures[size.texture.at()];
        let mut results = [[None; 4]; N];
        for pixel in self.pixels() {
            let level = self.scalar(&size.level, pixel)?;
            if level.sure().is_none() {
                self.note(pixel, Remark::OpenIndex);
            }
            let ask = Measure {
                by: Asker { at: self.at, pixel },
                texture,
                level: level.nominal(),
            };
            let Size {
                extent: [width, height, depth],
                levels,
            } = self.textures.size(&ask)?;
            let answer = [width, height, depth, levels];
            for c in size.to.mask.components() {
                let value = answer[size.swizzle[c.at()].at()];
                let lane = match size.form {
                    SizeAs::Float => Lane::float(value as f32),
                    SizeAs::Unsigned => Lane::bits(value),
                };
                results[pixel][c.at()] = Some(if level.sure().is_some() {
                    lane
                } else {
                    Lane::anything(lane.nominal())
                });
            }
        }
        self.write(&size.to, results)
    }
}

/// Results.
impl<const N: usize> Machine<'_, N> {
    fn note_odd(&mut self, out: Oddity, went_in: Oddity, pixel: usize) {
        for remark in out.beyond(went_in) {
            self.note(pixel, remark);
        }
    }

    /// The results of a float instruction for every running pixel and written component.
    fn floats(
        &mut self,
        to: &FloatTarget,
        mut make: impl FnMut(&mut Self, usize, Component) -> Outcome<Made>,
    ) -> Outcome<Results<N>> {
        let mut results = [[None; 4]; N];
        for pixel in self.pixels() {
            for c in to.target.mask.components() {
                let Made { result, went_in } = make(self, pixel, c)?;
                self.note_odd(Oddity::of(result), went_in, pixel);
                let result = if to.saturated {
                    number::saturate(result)
                } else {
                    result
                };
                results[pixel][c.at()] = Some(result.into());
            }
        }
        Ok(results)
    }

    fn each_float(
        &mut self,
        to: &FloatTarget,
        make: impl FnMut(&mut Self, usize, Component) -> Outcome<Made>,
    ) -> Outcome<()> {
        let results = self.floats(to, make)?;
        self.write(&to.target, results)
    }

    fn write_each(&mut self, to: [Option<&Target>; 2], results: [Results<N>; 2]) -> Outcome<()> {
        to.into_iter()
            .zip(results)
            .try_for_each(|(to, results)| to.map_or(Ok(()), |to| self.write(to, results)))
    }

    /// Writes the results that are there.
    fn write(&mut self, to: &Target, results: Results<N>) -> Outcome<()> {
        for pixel in self.pixels() {
            let results = results[pixel];
            let register = match &to.place {
                Place::Temp(temp) => &mut self.temps[temp.at()][pixel],
                Place::Output(output) => &mut self.shaded[pixel].outputs[output.at()],
                Place::Depth => {
                    self.shaded[pixel].depth = results[0];
                    continue;
                }
                Place::Array(array, index) => {
                    let (index, sure) = self.index(index, pixel)?;
                    let registers = &mut self.arrays[array.at()];
                    if !sure {
                        // Any register of the array may have been written instead.
                        for c in to.mask.components() {
                            for register in registers.iter_mut() {
                                let before = register[pixel][c.at()];
                                register[pixel][c.at()] =
                                    before.map(|lane| Lane::anything(lane.nominal()));
                            }
                        }
                    }
                    let register = registers.get_mut(index as usize);
                    &mut register.ok_or(RunFault::ArrayBounds {
                        array: *array,
                        index,
                    })?[pixel]
                }
            };
            for (slot, result) in register.iter_mut().zip(results) {
                *slot = result.or(*slot);
            }
        }
        Ok(())
    }
}

/// How many components of a coordinate a texture uses.
fn coordinates(kind: TextureKind) -> usize {
    match kind {
        TextureKind::Buffer => 1,
        TextureKind::Flat => 2,
        TextureKind::Layers | TextureKind::Volume | TextureKind::Cube => 3,
    }
}

fn oddity_of(product: Product) -> Oddity {
    match product {
        Product::Of(a, b) => Oddity::of(a).and(Oddity::of(b)),
        Product::Square(a) => Oddity::of(a),
    }
}

fn whole_op(op: WholeOp, a: u32, b: u32) -> u32 {
    let (i, j) = (a as i32, b as i32);
    match op {
        WholeOp::Add => a.wrapping_add(b),
        WholeOp::Multiply => a.wrapping_mul(b),
        WholeOp::LeastSigned => i.min(j) as u32,
        WholeOp::GreatestSigned => i.max(j) as u32,
        WholeOp::LeastUnsigned => a.min(b),
        WholeOp::GreatestUnsigned => a.max(b),
        // Shifts count with the five low bits (22.11.7), as `wrapping_shl` does.
        WholeOp::ShiftLeft => a.wrapping_shl(b),
        WholeOp::ShiftRightSigned => i.wrapping_shr(b) as u32,
        WholeOp::ShiftRightUnsigned => a.wrapping_shr(b),
        WholeOp::ExclusiveOr => a ^ b,
    }
}

fn compare_whole(how: WholeComparison, a: u32, b: u32) -> bool {
    match how {
        WholeComparison::Equal => a == b,
        WholeComparison::NotEqual => a != b,
        WholeComparison::LessSigned => (a as i32) < b as i32,
        WholeComparison::GreaterOrEqualSigned => a as i32 >= b as i32,
        WholeComparison::LessUnsigned => a < b,
        WholeComparison::GreaterOrEqualUnsigned => a >= b,
    }
}

/// `itof` and `utof`: to the nearest float is advice, either neighbour is allowed (22.13.4).
fn float_of_whole(lane: Lane, sign: Signedness) -> Number {
    let exact = match sign {
        Signedness::Signed => f64::from(lane.nominal() as i32),
        Signedness::Unsigned => f64::from(lane.nominal()),
    };
    match lane.sure() {
        Some(_) => Number::rounded_either_way(exact),
        None => Number::anything(exact as f32),
    }
}

/// `ftoi` and `ftou`: towards zero, held to the range of the whole numbers, 0 for a NaN; as Rust's `as`.
fn whole_of_float(x: Number, sign: Signedness) -> Lane {
    let whole = |x: f32| match sign {
        Signedness::Signed => x as i32 as u32,
        Signedness::Unsigned => x as u32,
    };
    let nominal = whole(x.nominal());
    let same = x
        .may()
        .numbers()
        .is_none_or(|n| whole(n.low()) == nominal && whole(n.high()) == nominal);
    if same && (nominal == 0 || !x.may().may_be_nan()) {
        Lane::bits(nominal)
    } else {
        Lane::anything(nominal)
    }
}
