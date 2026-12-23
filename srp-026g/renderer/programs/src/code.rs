//! A program's code as typed instructions.
//!
//! Every register number in here is below the count its table declares, and every block is closed: the reader
//! (`tokens`) checks both once.

use std::collections::BTreeSet;
use std::fmt;

use crate::number::{Comparison, Rounding};

macro_rules! index {
    ($(#[$meta:meta] $name:ident)*) => {$(
        #[$meta]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);

        impl $name {
            pub fn at(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}

index! {
    /// The number of an instruction, counted from 0 without the declarations, as `fxc /Ni` prints it.
    At
    /// A temporary register, `r0`.
    Temp
    /// An array of temporary registers, `x0`.
    Array
    /// An input register, `v0`.
    Input
    /// An output register, `o0`.
    Output
    /// An index into [`Program::blocks`](crate::Program::blocks).
    BlockId
    /// An index into [`Program::textures`](crate::Program::textures).
    TextureId
    /// An index into [`Program::samplers`](crate::Program::samplers).
    SamplerId
}

/// One of a register's four components, 0 to 3.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Component(u8);

impl Component {
    pub const ALL: [Self; 4] = [Self(0), Self(1), Self(2), Self(3)];

    /// The component in the two lowest bits.
    pub fn from_bits(bits: u32) -> Self {
        Self((bits & 3) as u8)
    }

    pub fn at(self) -> usize {
        usize::from(self.0)
    }
}

impl fmt::Debug for Component {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(["x", "y", "z", "w"][self.at()])
    }
}

/// The components an instruction writes; at least one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mask(u8);

impl Mask {
    pub const X: Self = Self(1);

    pub fn from_bits(bits: u32) -> Option<Self> {
        Some(Self((bits & 0xF) as u8)).filter(|mask| mask.0 != 0)
    }

    pub fn has(self, c: Component) -> bool {
        self.0 >> c.0 & 1 != 0
    }

    pub fn components(self) -> impl Iterator<Item = Component> {
        Component::ALL.into_iter().filter(move |c| self.has(*c))
    }
}

/// A register number, fixed or with a part computed by the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    pub base: u32,
    pub plus: Option<Box<Scalar>>,
}

/// One component of a register that holds a whole number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scalar {
    pub register: Register,
    pub component: Component,
}

/// What an operand reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Register {
    Temp(Temp),
    Array(Array, Index),
    Input(Input),
    Constant(BlockId, Index),
    /// The table of numbers in the code itself.
    Table(Index),
    Literal([u32; 4]),
}

/// An operand as four components: component n of the operand is component `swizzle[n]` of the register.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub register: Register,
    pub swizzle: [Component; 4],
}

/// What happens to the sign of a float operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Kept,
    Negated,
    Absolute,
    NegatedAbsolute,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Float {
    pub read: Read,
    pub sign: Sign,
}

/// A whole number, or its two's complement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    pub read: Read,
    pub negated: bool,
}

/// Where a result goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub place: Place,
    pub mask: Mask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Temp(Temp),
    Array(Array, Index),
    Output(Output),
    Depth,
}

/// A float result, clamped to 0..1 on the way when `saturated`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloatTarget {
    pub target: Target,
    pub saturated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FloatOp {
    Add(Float, Float),
    Multiply(Float, Float),
    Divide(Float, Float),
    Least(Float, Float),
    Greatest(Float, Float),
    MultiplyAdd(Float, Float, Float),
    Dot(DotLength, Float, Float),
    Exponential(Float),
    Logarithm(Float),
    SquareRoot(Float),
    ReciprocalSquareRoot(Float),
    Reciprocal(Float),
    Fraction(Float),
    Round(Rounding, Float),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotLength {
    Two,
    Three,
    Four,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WholeOp {
    Add,
    /// The low 32 bits of the product.
    Multiply,
    LeastSigned,
    GreatestSigned,
    LeastUnsigned,
    GreatestUnsigned,
    ShiftLeft,
    ShiftRightSigned,
    ShiftRightUnsigned,
    ExclusiveOr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WholeComparison {
    Equal,
    NotEqual,
    LessSigned,
    GreaterOrEqualSigned,
    LessUnsigned,
    GreaterOrEqualUnsigned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signedness {
    Signed,
    Unsigned,
}

/// Instructions whose result is 32 bits and not a float.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BitsOp {
    And(Read, Read),
    Or(Read, Read),
    Not(Read),
    Negate(Read),
    Whole(WholeOp, Whole, Whole),
    MultiplyAdd(Whole, Whole, Whole),
    CompareWholes(WholeComparison, Whole, Whole),
    CompareFloats(Comparison, Float, Float),
    FromFloat(Signedness, Float),
}

/// A test of one component: any bit set, or none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub of: Scalar,
    pub when_set: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    If(Condition),
}

/// A way across the screen that a derivative is taken along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenAxis {
    X,
    Y,
}

/// How a sample chooses its level of detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelFrom {
    /// From the difference to the neighbouring pixels: `sample`, or `sample_b` with a bias.
    Quad { bias: Option<Float> },
    /// `sample_l`.
    Operand(Float),
    /// `sample_d`: along x and y of the screen.
    Gradients(Float, Float),
    /// `sample_c_lz`: the finest, against this reference.
    FinestCompared(Float),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleOp {
    pub to: FloatTarget,
    pub point: Float,
    pub texture: TextureId,
    /// Which component of the answer goes to which of the target.
    pub swizzle: [Component; 4],
    pub sampler: SamplerId,
    pub offset: [i8; 3],
    pub level: LevelFrom,
}

/// `ld`: one texel by its whole-number place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadOp {
    pub to: Target,
    pub texel: Whole,
    pub texture: TextureId,
    pub swizzle: [Component; 4],
    pub offset: [i8; 3],
}

/// The form in which `resinfo` gives a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeAs {
    Float,
    Unsigned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SizeOp {
    pub to: Target,
    pub level: Scalar,
    pub texture: TextureId,
    pub swizzle: [Component; 4],
    pub form: SizeAs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Instruction {
    Float(FloatTarget, FloatOp),
    Bits(Target, BitsOp),
    /// `itof` and `utof`.
    ToFloat(FloatTarget, Signedness, Whole),
    Move(FloatTarget, Float),
    /// `movc`: the first where any bit of the test is set, else the second.
    Select(FloatTarget, Read, Float, Float),
    SineCosine {
        sine: Option<FloatTarget>,
        cosine: Option<FloatTarget>,
        of: Float,
    },
    /// `udiv`.
    Divide {
        quotient: Option<Target>,
        remainder: Option<Target>,
        of: Read,
        by: Read,
    },
    Derivative(FloatTarget, ScreenAxis, Float),
    Sample(Box<SampleOp>),
    Load(LoadOp),
    Size(SizeOp),
    If {
        test: Condition,
        then: Block,
        otherwise: Block,
    },
    Loop(Block),
    Break(When),
    Continue(When),
    Return(When),
    Discard(Condition),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub at: At,
    pub opcode: Opcode,
    pub does: Instruction,
}

pub type Block = Vec<Step>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArraySize {
    pub registers: u32,
}

#[derive(Debug, Default)]
pub struct Code {
    pub temps: u32,
    pub arrays: Vec<ArraySize>,
    pub table: Vec<[u32; 4]>,
    /// One more than the greatest declared register number.
    pub inputs: u32,
    /// Input registers that hold the first vertex's value in every pixel. The others are interpolated.
    pub flat_inputs: BTreeSet<u32>,
    pub outputs: u32,
    pub body: Block,
}

/// The kind of an instruction by its number in the file. Always one of [`NAMES`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Opcode(u8);

impl Opcode {
    /// `nop`: stands for the start of a program.
    pub(crate) const NONE: Self = Self(58);

    pub fn from_number(number: u32) -> Option<Self> {
        u8::try_from(number)
            .ok()
            .filter(|n| usize::from(*n) < NAMES.len())
            .map(Self)
    }

    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.0)]
    }
}

impl fmt::Debug for Opcode {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Every instruction and declaration of shader models 4.0 to 5.0, in the order of `D3D10_SB_OPCODE_TYPE`
/// (`d3d12TokenizedProgramFormat.hpp`).
#[rustfmt::skip]
pub const NAMES: [&str; 209] = [
    "add", "and", "break", "breakc", "call", "callc", "case", "continue", "continuec", "cut", "default",
    "deriv_rtx", "deriv_rty", "discard", "div", "dp2", "dp3", "dp4", "else", "emit", "emitthencut", "endif",
    "endloop", "endswitch", "eq", "exp", "frc", "ftoi", "ftou", "ge", "iadd", "if", "ieq", "ige", "ilt", "imad",
    "imax", "imin", "imul", "ine", "ineg", "ishl", "ishr", "itof", "label", "ld", "ld_ms", "log", "loop", "lt",
    "mad", "min", "max", "customdata", "mov", "movc", "mul", "ne", "nop", "not", "or", "resinfo", "ret", "retc",
    "round_ne", "round_ni", "round_pi", "round_z", "rsq", "sample", "sample_c", "sample_c_lz", "sample_l",
    "sample_d", "sample_b", "sqrt", "switch", "sincos", "udiv", "ult", "uge", "umul", "umad", "umax", "umin",
    "ushr", "utof", "xor", "dcl_resource", "dcl_constantbuffer", "dcl_sampler", "dcl_indexrange",
    "dcl_outputtopology", "dcl_inputprimitive", "dcl_maxout", "dcl_input", "dcl_input_sgv", "dcl_input_siv",
    "dcl_input_ps", "dcl_input_ps_sgv", "dcl_input_ps_siv", "dcl_output", "dcl_output_sgv", "dcl_output_siv",
    "dcl_temps", "dcl_indexableTemp", "dcl_globalFlags", "reserved 107", "lod", "gather4", "samplepos",
    "sampleinfo", "reserved 112", "hs_decls", "hs_control_point_phase", "hs_fork_phase", "hs_join_phase",
    "emit_stream", "cut_stream", "emitthencut_stream", "fcall", "bufinfo", "deriv_rtx_coarse", "deriv_rtx_fine",
    "deriv_rty_coarse", "deriv_rty_fine", "gather4_c", "gather4_po", "gather4_po_c", "rcp", "f32tof16", "f16tof32",
    "uaddc", "usubb", "countbits", "firstbit_hi", "firstbit_lo", "firstbit_shi", "ubfe", "ibfe", "bfi", "bfrev",
    "swapc", "dcl_stream", "dcl_function_body", "dcl_function_table", "dcl_interface",
    "dcl_input_control_point_count", "dcl_output_control_point_count", "dcl_tessellator_domain",
    "dcl_tessellator_partitioning", "dcl_tessellator_output_primitive", "dcl_hs_max_tessfactor",
    "dcl_hs_fork_phase_instance_count", "dcl_hs_join_phase_instance_count", "dcl_thread_group", "dcl_uav_typed",
    "dcl_uav_raw", "dcl_uav_structured", "dcl_tgsm_raw", "dcl_tgsm_structured", "dcl_resource_raw",
    "dcl_resource_structured", "ld_uav_typed", "store_uav_typed", "ld_raw", "store_raw", "ld_structured",
    "store_structured", "atomic_and", "atomic_or", "atomic_xor", "atomic_cmp_store", "atomic_iadd", "atomic_imax",
    "atomic_imin", "atomic_umax", "atomic_umin", "imm_atomic_alloc", "imm_atomic_consume", "imm_atomic_iadd",
    "imm_atomic_and", "imm_atomic_or", "imm_atomic_xor", "imm_atomic_exch", "imm_atomic_cmp_exch",
    "imm_atomic_imax", "imm_atomic_imin", "imm_atomic_umax", "imm_atomic_umin", "sync", "dadd", "dmax", "dmin",
    "dmul", "deq", "dge", "dlt", "dne", "dmov", "dmovc", "dtof", "ftod", "eval_snapped", "eval_sample_index",
    "eval_centroid", "dcl_gs_instance_count", "abort", "debugbreak",
];
