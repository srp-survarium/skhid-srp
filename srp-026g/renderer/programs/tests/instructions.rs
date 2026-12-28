//! Every instruction once, from a small program that the game's own compiler made (`instructions.hlsl`), against
//! answers worked out by hand from the Direct3D 11.3 functional specification.

use std::path::Path;

use programs::code::At;
use programs::number::Number;
use programs::textures::{Level, Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{
    Attributes, Certainty, Constants, Fate, Lane, PixelProgram, Program, Remark, Run, Shipped,
};

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;
/// A denormal.
const TINY: f32 = 1e-40;
const YES: u32 = u32::MAX;

/// Answers with fixed numbers and keeps the questions.
#[derive(Default)]
struct Asked {
    questions: Vec<Question>,
}

#[derive(Debug, PartialEq)]
enum Question {
    Sample {
        pixel: usize,
        point: [f32; 3],
        offset: [i8; 3],
        level: How,
        reference: Option<f32>,
    },
    Load {
        texel: [i32; 3],
        level: u32,
    },
    Size {
        level: u32,
    },
}

#[derive(Debug, PartialEq)]
enum How {
    Finest,
    At(f32),
    Gradients {
        across: [f32; 3],
        down: [f32; 3],
        bias: f32,
    },
    Any,
}

impl Textures for Asked {
    fn sample(&mut self, ask: &Sample) -> Result<[Number; 4], TextureFault> {
        let nominal = |point: [Number; 3]| point.map(Number::nominal);
        let level = match ask.level {
            Level::Finest => How::Finest,
            Level::At(level) => How::At(level.nominal()),
            Level::Gradients { across, down, bias } => How::Gradients {
                across: nominal(across),
                down: nominal(down),
                bias: bias.nominal(),
            },
            Level::Any => How::Any,
        };
        let reference = ask.reference.map(Number::nominal);
        let (pixel, offset) = (ask.by.pixel, ask.offset);
        self.questions.push(Question::Sample {
            pixel,
            point: nominal(ask.point),
            offset,
            level,
            reference,
        });
        Ok([1.0, 2.0, 3.0, 4.0].map(Number::exact))
    }

    fn load(&mut self, ask: &Load) -> Result<[Lane; 4], TextureFault> {
        self.questions.push(Question::Load {
            texel: ask.texel,
            level: ask.level,
        });
        Ok([1.0, 2.0, 3.0, 4.0].map(Lane::float))
    }

    fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault> {
        self.questions.push(Question::Size { level: ask.level });
        Ok(Size {
            extent: [640, 480, 0],
            levels: 7,
        })
    }
}

fn shipped(name: &str) -> Shipped {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/compiled/{name}.dxbc"));
    let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Shipped::read(&file).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn pixel(name: &str) -> PixelProgram {
    let Shipped::Pixel(program) = shipped(name) else {
        panic!("{name} is not a pixel program")
    };
    program
}

/// The six vectors of the constant block; those a program does not have are skipped.
#[derive(Clone, Copy, Default)]
struct Given {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    i: [u32; 4],
    j: [u32; 4],
    k: [u32; 4],
}

impl Given {
    fn constants(self, program: &Program) -> Constants<'_> {
        let value = |name: &str, word: usize| match name {
            "a" => self.a[word].to_bits(),
            "b" => self.b[word].to_bits(),
            "c" => self.c[word].to_bits(),
            "i" => self.i[word],
            "j" => self.j[word],
            "k" => self.k[word],
            // Row n holds n + 1 times 1, 10, 100 and 1000.
            "rows" => ((word / 4 + 1) as f32 * 10_f32.powi(word as i32 % 4)).to_bits(),
            name => panic!("unknown constant {name}"),
        };
        let mut constants = Constants::of(program);
        for block in &program.blocks {
            let all = block.constants.iter();
            let words: Vec<u32> = all
                .flat_map(|constant| (0..constant.words).map(|word| value(&constant.name, word)))
                .collect();
            constants.set_block(&block.name, &words).unwrap();
        }
        constants
    }
}

/// Runs a program whose pixels are all alike, and gives the first pixel's colour.
fn colour(name: &str, given: Given) -> [Lane; 4] {
    let program = pixel(name);
    let constants = given.constants(program.program());
    let run = program.run(
        &Attributes::of(program.program()),
        &constants,
        &mut Asked::default(),
    );
    first_colour(&run.unwrap_or_else(|e| panic!("{name}: {e}")))
}

fn first_colour(run: &Run<4>) -> [Lane; 4] {
    colours(run)[0]
}

fn colours(run: &Run<4>) -> [[Lane; 4]; 4] {
    let target = run
        .output("SV_Target", 0)
        .expect("every program here has a colour");
    target.map(|pixel| std::array::from_fn(|c| pixel[c].expect("every component is written")))
}

/// Component by component: the same bits on every card. All NaNs are alike.
#[track_caller]
fn sure(lanes: [Lane; 4], wanted: [f32; 4]) {
    for (c, (lane, wanted)) in lanes.into_iter().zip(wanted).enumerate() {
        let got = lane.sure().map(f32::from_bits);
        let same = got.is_some_and(|got| {
            got.to_bits() == wanted.to_bits() || got.is_nan() && wanted.is_nan()
        });
        assert!(
            same,
            "component {c}: {lane:?} should be {wanted:?} on every card"
        );
    }
}

#[track_caller]
fn sure_wholes(lanes: [Lane; 4], wanted: [u32; 4]) {
    assert_eq!(lanes.map(Lane::sure), wanted.map(Some), "{lanes:?}");
}

/// The nominal value, and floats a card may and may not give instead.
#[track_caller]
fn about(lane: Lane, nominal: f32, may: &[f32], may_not: &[f32]) {
    let number = lane.number();
    assert_eq!(
        number.nominal().to_bits(),
        nominal.to_bits(),
        "{number:?} should be {nominal:?}"
    );
    assert!(lane.sure().is_none(), "{number:?} should be open");
    for x in may {
        assert!(
            number.may().hold(*x),
            "a card may give {x:?}, but the set is {number:?}"
        );
    }
    for x in may_not {
        assert!(
            !number.may().hold(*x),
            "no card may give {x:?}, but the set is {number:?}"
        );
    }
}

fn of_a(name: &str, a: [f32; 4]) -> [Lane; 4] {
    colour(
        name,
        Given {
            a,
            ..Given::default()
        },
    )
}

fn of_ab(name: &str, a: [f32; 4], b: [f32; 4]) -> [Lane; 4] {
    colour(
        name,
        Given {
            a,
            b,
            ..Given::default()
        },
    )
}

fn of_ij(name: &str, i: [u32; 4], j: [u32; 4]) -> [Lane; 4] {
    colour(
        name,
        Given {
            i,
            j,
            ..Given::default()
        },
    )
}

fn wholes(x: [i32; 4]) -> [u32; 4] {
    x.map(|x| x as u32)
}

#[test]
fn sums_and_products() {
    // The third sum lies halfway between two floats and goes to the even one.
    sure(
        of_ab(
            "p_add",
            [1.0, INF, 1.0, TINY],
            [2.0, -INF, 2_f32.powi(-24), TINY],
        ),
        [3.0, NAN, 1.0, 0.0],
    );
    sure(
        of_ab(
            "p_add",
            [-0.0, -0.0, f32::MAX, NAN],
            [-0.0, 0.0, f32::MAX, 1.0],
        ),
        [-0.0, 0.0, INF, NAN],
    );
    sure(
        of_ab(
            "p_mul",
            [3.0, 0.0, f32::MIN_POSITIVE, -0.0],
            [-2.0, INF, 0.5, 1.0],
        ),
        [-6.0, NAN, 0.0, -0.0],
    );
    sure(
        of_ab("p_mul_sat", [0.0, 2.0, -1.0, 0.5], [INF, 1.0, 1.0, 0.5]),
        [0.0, 1.0, 0.0, 0.25],
    );
}

#[test]
fn a_mad_may_be_fused() {
    let near_one = 1.0 + 2_f32.powi(-12);
    let c = -(1.0 + 2_f32.powi(-11));
    let given = Given {
        a: [near_one, 2.0, INF, 1.0],
        b: [near_one, 3.0, 0.0, 1.0],
        c: [c, 4.0, 1.0, NAN],
        ..Given::default()
    };
    let [first, rest @ ..] = colour("p_mad", given);
    // The product is 1 + 2^-11 + 2^-24; rounded on its own it loses the last term.
    about(
        first,
        0.0,
        &[0.0, 2_f32.powi(-24)],
        &[2_f32.powi(-22), -2_f32.powi(-22)],
    );
    sure(
        [rest[0], rest[1], rest[2], Lane::float(0.0)],
        [10.0, NAN, NAN, 0.0],
    );
}

#[test]
fn dots() {
    let (a, b) = ([1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]);
    sure(of_ab("p_dp2", a, b), [17.0; 4]);
    sure(of_ab("p_dp3", a, b), [38.0; 4]);
    sure(of_ab("p_dp4", a, b), [70.0; 4]);
    // In one order the 1 is lost beside 1e8, in another it stays.
    about(
        of_ab("p_dp4", [1e8, 1.0, -1e8, 0.0], [1.0; 4])[0],
        0.0,
        &[0.0, 1.0],
        &[4.0, -4.0],
    );
    // Overflows on the way, though the sum does not.
    about(
        of_ab("p_dp3", [f32::MAX, f32::MAX, -f32::MAX, 0.0], [1.0; 4])[0],
        INF,
        &[f32::MAX, INF],
        &[],
    );
}

#[test]
fn a_square_is_not_negative() {
    // mad gives an open number around 0, and its dot with itself must not reach below it.
    let near_one = 1.0 + 2_f32.powi(-12);
    let c = -(1.0 + 2_f32.powi(-11));
    let given = Given {
        a: [near_one; 4],
        b: [near_one; 4],
        c: [c; 4],
        ..Given::default()
    };
    about(
        colour("p_square", given)[0],
        0.0,
        &[0.0, 3.0 * 2_f32.powi(-48)],
        &[-f32::MIN_POSITIVE, 1e-9],
    );
}

#[test]
fn quotients() {
    let [third, rest @ ..] = of_ab("p_div", [1.0, -1.0, 0.0, 5.0], [3.0, 0.0, 0.0, 1.0]);
    let nominal = 1.0_f32 / 3.0;
    about(
        third,
        nominal,
        &[nominal.next_down(), nominal.next_up()],
        &[nominal * (1.0 + 4e-7), nominal * (1.0 - 4e-7)],
    );
    sure(
        [rest[0], rest[1], rest[2], Lane::float(0.0)],
        [-INF, NAN, 5.0, 0.0],
    );
    let [zero, one, ..] = of_ab("p_div", [1.0, -8.0, 0.0, 0.0], [INF, 2.0, 1.0, 1.0]);
    sure([zero, Lane::float(0.0), zero, zero], [0.0; 4]);
    about(one, -4.0, &[-4.0], &[-4.000002, -3.999998]);
}

#[test]
fn reciprocals() {
    let [quarter, rest @ ..] = of_a("p_rcp", [4.0, 0.0, -0.0, INF]);
    about(
        quarter,
        0.25,
        &[0.25 * (1.0 + 4.7e-7), 0.25 * (1.0 - 4.7e-7)],
        &[0.25 * (1.0 + 6e-7), 0.25 * (1.0 - 6e-7)],
    );
    sure(
        [rest[0], rest[1], rest[2], Lane::float(0.0)],
        [INF, -INF, 0.0, 0.0],
    );
    let [half, rest @ ..] = of_a("p_rsq", [4.0, 0.0, -0.0, -1.0]);
    about(
        half,
        0.5,
        &[0.5 * (1.0 + 4.7e-7), 0.5 * (1.0 - 4.7e-7)],
        &[0.5 * (1.0 + 6e-7), 0.5 * (1.0 - 6e-7)],
    );
    sure(
        [rest[0], rest[1], rest[2], Lane::float(0.0)],
        [INF, -INF, NAN, 0.0],
    );
}

#[test]
fn roots_and_logarithms() {
    let [two, rest @ ..] = of_a("p_sqrt", [4.0, -1.0, -0.0, INF]);
    about(
        two,
        2.0,
        &[2.0_f32.next_up(), 2.0_f32.next_down()],
        &[2.000001, 1.999999],
    );
    sure(
        [rest[0], rest[1], rest[2], Lane::float(0.0)],
        [NAN, -0.0, INF, 0.0],
    );

    let [three, zero, rest @ ..] = of_a("p_log", [8.0, 1.0, 0.0, -1.0]);
    about(
        three,
        3.0,
        &[3.0 + 1.3e-6, 3.0 - 1.3e-6],
        &[3.0 + 1.7e-6, 3.0 - 1.7e-6],
    );
    // Near 1 the tolerance is absolute: 2^-21.
    about(zero, 0.0, &[4.7e-7, -4.7e-7], &[4.8e-7, -4.8e-7]);
    sure(
        [rest[0], rest[1], zero_lane(), zero_lane()],
        [-INF, NAN, 0.0, 0.0],
    );
    sure(of_a("p_log", [-0.0, INF, NAN, -INF]), [-INF, INF, NAN, NAN]);

    let [eight, rest @ ..] = of_a("p_exp", [3.0, 0.0, -INF, INF]);
    about(
        eight,
        8.0,
        &[8.0 * (1.0 + 4.7e-7), 8.0 * (1.0 - 4.7e-7)],
        &[8.0 * (1.0 + 6e-7), 8.0 * (1.0 - 6e-7)],
    );
    sure(
        [rest[0], rest[1], rest[2], zero_lane()],
        [1.0, 0.0, INF, 0.0],
    );
}

fn zero_lane() -> Lane {
    Lane::float(0.0)
}

#[test]
fn the_lesser_and_the_greater() {
    let (a, b) = ([1.0, NAN, 3.0, NAN], [2.0, 5.0, NAN, NAN]);
    sure(of_ab("p_min", a, b), [1.0, 5.0, 3.0, NAN]);
    sure(of_ab("p_max", a, b), [2.0, 5.0, 3.0, NAN]);
    about(
        of_ab("p_min", [0.0; 4], [-0.0; 4])[0],
        -0.0,
        &[0.0],
        &[f32::MIN_POSITIVE],
    );
    about(
        of_ab("p_max", [0.0; 4], [-0.0; 4])[0],
        0.0,
        &[-0.0],
        &[f32::MIN_POSITIVE],
    );
}

#[test]
fn rounding() {
    let a = [0.5, 1.5, -0.5, -1.7];
    sure(of_a("p_round_ne", a), [0.0, 2.0, -0.0, -2.0]);
    sure(of_a("p_round_ni", a), [0.0, 1.0, -1.0, -2.0]);
    sure(of_a("p_round_pi", a), [1.0, 2.0, -0.0, -1.0]);
    sure(of_a("p_round_z", a), [0.0, 1.0, -0.0, -1.0]);
    sure(
        of_a("p_round_ne", [2.5, NAN, INF, 3.5]),
        [2.0, NAN, INF, 4.0],
    );
    sure(
        of_a("p_frc", [1.25, -1.25, INF, NAN]),
        [0.25, 0.75, NAN, NAN],
    );
    // 1 - 1e-10 rounds to 1, which the table of results leaves out.
    about(
        of_a("p_frc", [-1e-10; 4])[0],
        1.0_f32.next_down(),
        &[1.0],
        &[0.99],
    );
}

#[test]
fn moves() {
    let a = [1.0, -2.0, 3.0, TINY];
    // A move keeps a denormal; a move that turns a sign is float work and loses it.
    sure(of_a("p_mov", a), [TINY, 3.0, -2.0, 1.0]);
    sure(of_a("p_mov_signs", a), [-1.0, 2.0, -3.0, -0.0]);
    let given = Given {
        a,
        b: [9.0; 4],
        i: [1, 0, 0x8000_0000, 7],
        ..Given::default()
    };
    sure(colour("p_movc", given), [1.0, 9.0, 3.0, TINY]);
}

#[test]
fn comparisons() {
    // The denormal counts as 0. No comparison with a NaN holds but `ne`.
    let (a, b) = ([1.0, 2.0, NAN, TINY], [2.0, 1.0, 1.0, 0.0]);
    sure_wholes(of_ab("p_lt", a, b), [YES, 0, 0, 0]);
    sure_wholes(of_ab("p_ge", a, b), [0, YES, 0, YES]);
    sure_wholes(of_ab("p_eq", a, b), [0, 0, 0, YES]);
    sure_wholes(of_ab("p_ne", a, b), [YES, YES, YES, 0]);
    sure_wholes(
        of_ab("p_eq", [-0.0, NAN, INF, 1.0], [0.0, NAN, INF, 1.0]),
        [YES, 0, YES, YES],
    );

    let (i, j) = (wholes([-1, 1, 5, 3]), wholes([1, -1, 5, 4]));
    sure_wholes(of_ij("p_ieq", i, j), [0, 0, YES, 0]);
    sure_wholes(of_ij("p_ine", i, j), [YES, YES, 0, YES]);
    sure_wholes(of_ij("p_ilt", i, j), [YES, 0, 0, YES]);
    sure_wholes(of_ij("p_ige", i, j), [0, YES, YES, 0]);
    sure_wholes(of_ij("p_ult", i, j), [0, YES, 0, YES]);
    sure_wholes(of_ij("p_uge", i, j), [YES, 0, YES, 0]);
}

#[test]
fn whole_numbers() {
    let (i, j) = ([0b1100, YES, 0, 0x8000_0001], [0b1010, 0x0F, 5, 1]);
    sure_wholes(of_ij("p_and", i, j), [0b1000, 0x0F, 0, 1]);
    sure_wholes(of_ij("p_or", i, j), [0b1110, YES, 5, 0x8000_0001]);
    sure_wholes(of_ij("p_xor", i, j), [0b0110, 0xFFFF_FFF0, 5, 0x8000_0000]);
    sure_wholes(of_ij("p_not", i, j), [0xFFFF_FFF3, 0, YES, 0x7FFF_FFFE]);

    // A shift counts with the low five bits: by 33 is by 1.
    let (i, j) = ([1, 3, 0x8000_0000, 0x8000_0000], [4, 33, 4, 31]);
    sure_wholes(of_ij("p_ishl", i, j), [16, 6, 0, 0]);
    sure_wholes(of_ij("p_ushr", i, j), [0, 1, 0x0800_0000, 1]);
    sure_wholes(of_ij("p_ishr", i, j), [0, 1, 0xF800_0000, YES]);

    let (i, j) = (wholes([-3, 7, i32::MAX, -8]), wholes([5, 2, 1, -2]));
    sure_wholes(of_ij("p_iadd", i, j), wholes([2, 9, i32::MIN, -10]));
    sure_wholes(of_ij("p_isub", i, j), wholes([-8, 5, i32::MAX - 1, -6]));
    sure_wholes(of_ij("p_imul", i, j), wholes([-15, 14, i32::MAX, 16]));
    sure_wholes(of_ij("p_ineg", i, j), wholes([3, -7, -i32::MAX, 8]));
    sure_wholes(of_ij("p_imin", i, j), wholes([-3, 2, 1, -8]));
    sure_wholes(of_ij("p_imax", i, j), wholes([5, 7, i32::MAX, -2]));
    sure_wholes(of_ij("p_umin", i, j), wholes([5, 2, 1, -8]));
    sure_wholes(of_ij("p_umax", i, j), wholes([-3, 7, i32::MAX, -2]));
    sure_wholes(
        colour(
            "p_imad",
            Given {
                i,
                j,
                k: wholes([1, 2, 3, -4]),
                ..Given::default()
            },
        ),
        wholes([-14, 16, i32::MIN + 2, 12]),
    );

    // Division by zero gives all ones, twice.
    let (i, j) = ([7, 7, YES, 0], [2, 0, 10, 5]);
    sure_wholes(of_ij("p_udiv", i, j), [3, YES, 429_496_729, 0]);
    sure_wholes(of_ij("p_udiv_rest", i, j), [1, YES, 5, 0]);
}

#[test]
fn between_floats_and_whole_numbers() {
    sure_wholes(
        of_a("p_ftoi", [-1.7, 3e9, NAN, -INF]),
        wholes([-1, i32::MAX, 0, i32::MIN]),
    );
    sure_wholes(of_a("p_ftou", [1.7, 5e9, -1.0, NAN]), [1, YES, 0, 0]);
    let i = [YES, 1 << 24 | 1, 3, 0];
    let given = Given {
        i,
        ..Given::default()
    };
    // To the nearest is only advice where the number does not fit a float.
    let [minus_one, big, three, zero] = colour("p_itof", given);
    sure([minus_one, three, zero, zero], [-1.0, 3.0, 0.0, 0.0]);
    about(
        big,
        16_777_216.0,
        &[16_777_218.0],
        &[16_777_214.0, 16_777_220.0],
    );
    about(
        colour("p_utof", given)[0],
        4_294_967_296.0,
        &[4_294_967_040.0],
        &[4_294_966_784.0],
    );
}

#[test]
fn computed_registers() {
    let at = |name, n| {
        colour(
            name,
            Given {
                a: [1.0, 2.0, 3.0, 4.0],
                i: [n, 0, 0, 0],
                ..Given::default()
            },
        )
    };
    sure(at("p_row", 1), [2.0, 20.0, 200.0, 2000.0]);
    sure(at("p_table", 2), [9.0, 10.0, 11.0, 12.0]);
    sure(at("p_array", 2), [2.0, 4.0, 6.0, 8.0]);
    // Beyond a block lies 0, or the rest of a larger buffer.
    about(at("p_row", 3)[0], 0.0, &[5.0], &[]);
}

#[test]
fn what_a_program_asks_of_a_texture() {
    let given = Given {
        a: [0.25, 0.5, 0.75, 9.0],
        b: [1.0, 2.0, 3.0, 9.0],
        c: [4.0, 5.0, 6.0, 9.0],
        i: [7, 8, 2, 3],
        ..Given::default()
    };
    let ask = |name: &str| {
        let program = pixel(name);
        let mut textures = Asked::default();
        let constants = given.constants(program.program());
        let run = program.run(
            &Attributes::of(program.program()),
            &constants,
            &mut textures,
        );
        let colour = first_colour(&run.unwrap_or_else(|e| panic!("{name}: {e}")));
        (colour, textures.questions.swap_remove(0))
    };
    let sampled = |point, offset, level, reference| Question::Sample {
        pixel: 0,
        point,
        offset,
        level,
        reference,
    };

    let (colour, question) = ask("p_sample_l");
    sure(colour, [4.0, 3.0, 2.0, 1.0]);
    assert_eq!(
        question,
        sampled([0.25, 0.5, 0.0], [-3, 5, 0], How::At(0.75), None)
    );
    let how = How::Gradients {
        across: [1.0, 2.0, 3.0],
        down: [4.0, 5.0, 6.0],
        bias: 0.0,
    };
    assert_eq!(
        ask("p_sample_d").1,
        sampled([0.25, 0.5, 0.75], [0; 3], how, None)
    );
    let (colour, question) = ask("p_sample_c_lz");
    sure(colour, [1.0; 4]);
    assert_eq!(
        question,
        sampled([0.25, 0.5, 0.0], [0; 3], How::Finest, Some(0.75))
    );

    assert_eq!(
        ask("p_ld").1,
        Question::Load {
            texel: [8, 6, 0],
            level: 2
        }
    );
    assert_eq!(
        ask("p_ld_buffer").1,
        Question::Load {
            texel: [7, 0, 0],
            level: 0
        }
    );
    assert_eq!(
        ask("p_ld_layers").1,
        Question::Load {
            texel: [8, 6, 2],
            level: 3
        }
    );
    let (colour, question) = ask("p_resinfo");
    sure_wholes(colour, [640, 480, 7, 0]);
    assert_eq!(question, Question::Size { level: 7 });
}

/// Four pixels that differ only in `TEXCOORD0`.
fn quad<'p>(program: &'p PixelProgram, t: [[f32; 4]; 4], textures: &mut Asked) -> Run<'p, 4> {
    let mut attributes = Attributes::of(program.program());
    attributes.fill(|element| {
        let named = element.is("TEXCOORD", 0);
        t.map(|pixel| pixel.map(|x| if named { x.to_bits() } else { 0 }))
    });
    let given = Given {
        a: [2.5; 4],
        ..Given::default()
    };
    program
        .run(&attributes, &given.constants(program.program()), textures)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn inputs_by_name() {
    let program = pixel("p_inputs");
    let mut attributes = Attributes::of(program.program());
    attributes
        .set("SV_Position", 0, [[1.0; 4], [2.0; 4], [3.0; 4], [4.0; 4]])
        .unwrap();
    attributes
        .set("TEXCOORD", 0, [[5.0, 6.0, 7.0, 8.0]; 4])
        .unwrap();
    // The compiler packs two inputs into one register where it can; the caller need not know.
    attributes
        .set("texcoord", 1, [[9.0, 10.0, 0.0, 0.0]; 4])
        .unwrap();
    let run = program
        .run(
            &attributes,
            &Constants::of(program.program()),
            &mut Asked::default(),
        )
        .unwrap();
    for (pixel, colour) in colours(&run).into_iter().enumerate() {
        sure(colour, [pixel as f32 + 1.0, 6.0, 9.0, 10.0]);
    }

    let program = pixel("p_front");
    let mut attributes = Attributes::of(program.program());
    attributes
        .set_wholes("SV_IsFrontFace", 0, [[YES; 4], [0; 4], [YES; 4], [0; 4]])
        .unwrap();
    let given = Given {
        a: [1.0; 4],
        b: [2.0; 4],
        ..Given::default()
    };
    let run = program
        .run(
            &attributes,
            &given.constants(program.program()),
            &mut Asked::default(),
        )
        .unwrap();
    let front = colours(&run).map(|c| c[0].number().nominal());
    assert_eq!(front, [1.0, 2.0, 1.0, 2.0]);
}

#[test]
fn derivatives_of_a_quad() {
    let t = [[0.0; 4], [1.0; 4], [10.0; 4], [13.0; 4]];
    let program = pixel("p_deriv_rtx");
    let across = colours(&quad(&program, t, &mut Asked::default()));
    // The upper row differs by 1 and the lower by 3; a card takes one of them for all four pixels.
    for (pixel, own) in [1.0, 1.0, 3.0, 3.0].into_iter().enumerate() {
        about(across[pixel][0], own, &[1.0, 3.0], &[0.5, 3.5]);
    }
    let program = pixel("p_deriv_rty");
    let down = colours(&quad(&program, t, &mut Asked::default()));
    for (pixel, own) in [10.0, 12.0, 10.0, 12.0].into_iter().enumerate() {
        about(down[pixel][0], own, &[10.0, 12.0], &[9.0, 13.0]);
    }
    let level = |bias| How::Gradients {
        across: [3.0; 3],
        down: [10.0; 3],
        bias,
    };
    let mut asked = Asked::default();
    quad(&pixel("p_sample"), t, &mut asked);
    let wanted = Question::Sample {
        pixel: 2,
        point: [10.0; 3],
        offset: [0; 3],
        level: level(0.0),
        reference: None,
    };
    assert_eq!(asked.questions[2], wanted);
    let mut asked = Asked::default();
    quad(&pixel("p_sample_b"), t, &mut asked);
    let Question::Sample {
        level: How::Gradients { across, bias, .. },
        ..
    } = asked.questions[2]
    else {
        panic!("{:?}", asked.questions[2])
    };
    assert_eq!((across, bias), ([3.0, 3.0, 0.0], 2.5));
}

#[test]
fn sines() {
    let program = pixel("p_sincos");
    let t = [
        [0.0; 4],
        [std::f32::consts::FRAC_PI_2; 4],
        [-0.0; 4],
        [1000.0; 4],
    ];
    let run = quad(&program, t, &mut Asked::default());
    let [zero, quarter, minus_zero, far] = colours(&run);
    sure(zero, [0.0, 1.0, 0.0, 0.0]);
    sure(minus_zero, [-0.0, 1.0, 0.0, 0.0]);
    about(quarter[0], 1.0, &[0.9993], &[0.9991, 1.0001]);
    about(
        quarter[1],
        -4.371_139e-8,
        &[0.0007, -0.0007],
        &[0.0009, -0.0009],
    );
    // Beyond 100 pi nothing is promised but the range.
    about(far[0], 1000_f64.sin() as f32, &[-1.0, 1.0], &[1.1]);
}

#[test]
fn a_discarded_pixel_runs_on() {
    let program = pixel("p_discard");
    let run = quad(
        &program,
        [[-1.0; 4], [2.0; 4], [NAN; 4], [-0.0; 4]],
        &mut Asked::default(),
    );
    let fates = [0, 1, 2, 3].map(|pixel: usize| run.shaded[pixel].fate);
    assert_eq!(fates, [Fate::Discarded, Fate::Kept, Fate::Kept, Fate::Kept]);
    assert_eq!(colours(&run)[0][0].sure(), Some((-1.0_f32).to_bits()));
}

#[test]
fn an_open_way_is_told() {
    let program = pixel("p_open");
    let log = 3_f32.log2();
    let remarks = |t: [[f32; 4]; 4]| {
        let run = quad(&program, t, &mut Asked::default());
        let remarks: Vec<_> = run.notes.iter().map(|n| (n.pixel, n.remark)).collect();
        (run.shaded[1].fate, run.covers_every_card(), remarks)
    };
    let clear = [3.0, 1.0, 2.0, 0.0];
    assert_eq!(remarks([clear; 4]), (Fate::Kept, true, vec![]));
    // Only whether the pixel is kept: the numbers hold on every card.
    let open = (1, Remark::OpenComparison);
    let (fate, covers, told) = remarks([clear, [3.0, log, 2.0, 0.0], clear, clear]);
    assert!(matches!(fate, Fate::Open { .. }) && covers, "{fate:?}");
    assert_eq!(told, [open, (1, Remark::OpenDiscard)]);
    let (fate, covers, told) = remarks([clear, [3.0, 1.0, log, 0.0], clear, clear]);
    assert!(fate == Fate::Kept && !covers, "{fate:?}");
    // The compiler made two `if`s of it, one for each side.
    let branch = (1, Remark::OpenBranch);
    assert_eq!(told, [open, branch, branch]);
}

#[test]
fn branches_and_loops() {
    let program = pixel("p_if");
    let t = [
        [0.0, 1.0, 0.0, 0.0],
        [5.0, 1.0, 0.0, 0.0],
        [0.0, 2.0, 0.0, 0.0],
        [1.0, 1.0, 0.0, 0.0],
    ];
    let run = quad(&program, t, &mut Asked::default());
    // Eight turns over rows 0, 1, 2, 0, 1, 2, 0, 1, which hold 1, 2 and 3.
    let first = colours(&run).map(|c| c[0].number().nominal());
    assert_eq!(first, [15.0, 5.0, 30.0, 1.0]);

    // `x` ends the inner loop, `y` the program, `z` the outer loop.
    let program = pixel("p_loop");
    let t = [
        [2.0, 100.0, 1.0, 0.0],
        [9.0, 3.0, 9.0, 0.0],
        [1.0, 18.0, 9.0, 0.0],
        [9.0, 100.0, 9.0, 0.0],
    ];
    let run = quad(&program, t, &mut Asked::default());
    let ends = colours(&run).map(|c| c.map(|lane| lane.number().nominal()));
    let wanted = [
        // Two turns and 16 for the outer one, twice.
        [36.0, 0.0, 0.0, 0.0],
        // Out in the first round, at the fourth turn.
        [3.0, 1.0, 0.0, 3.0],
        // 17 after the first round, and 18 after one turn of the second.
        [18.0, 1.0, 1.0, 1.0],
        // Four full rounds of 4 + 16.
        [80.0, 0.0, 0.0, 0.0],
    ];
    assert_eq!(ends, wanted);
}

#[test]
fn depth_and_vertices() {
    let program = pixel("p_depth");
    let run = quad(&program, [[0.5; 4]; 4], &mut Asked::default());
    assert_eq!(
        run.shaded[3].depth.and_then(Lane::sure),
        Some(0.5_f32.to_bits())
    );

    let Shipped::Vertex(program) = shipped("v_instance") else {
        panic!("not a vertex program")
    };
    let mut attributes = Attributes::of(program.program());
    attributes
        .set("POSITION", 0, [[1.0; 4]])
        .unwrap()
        .set_wholes("SV_InstanceID", 0, [[2, 0, 0, 0]])
        .unwrap();
    let constants = Given::default().constants(program.program());
    let run = program
        .run(&attributes, &constants, &mut Asked::default())
        .unwrap();
    let [position] = run.output("SV_Position", 0).unwrap();
    let position = position
        .into_iter()
        .map(|lane| lane.and_then(Lane::sure).map(f32::from_bits));
    assert_eq!(
        position.collect::<Vec<_>>(),
        [4.0, 31.0, 301.0, 3001.0].map(Some)
    );
}

/// The remarks of a run whose pixels are alike.
fn remarks(name: &str, given: Given) -> Vec<(At, Remark)> {
    let program = pixel(name);
    let constants = given.constants(program.program());
    let run = program
        .run(
            &Attributes::of(program.program()),
            &constants,
            &mut Asked::default(),
        )
        .unwrap();
    run.notes
        .iter()
        .map(|note| (note.at, note.remark))
        .collect()
}

#[test]
fn where_a_nan_arises() {
    let nan = |a, b| {
        remarks(
            "p_mul_sat",
            Given {
                a: [a; 4],
                b: [b; 4],
                ..Given::default()
            },
        )
    };
    // Named although `_sat` hides it, but not where one was given already.
    assert_eq!(nan(0.0, INF), [(At(0), Remark::Nan(Certainty::Nominal))]);
    assert_eq!(nan(NAN, 1.0), []);
    assert_eq!(
        nan(2e38, 2.0),
        [(At(0), Remark::Infinity(Certainty::Nominal))]
    );
    let beyond = remarks(
        "p_row",
        Given {
            i: [3; 4],
            ..Given::default()
        },
    );
    assert!(
        beyond.contains(&(At(1), Remark::BeyondBlock))
            || beyond.contains(&(At(0), Remark::BeyondBlock)),
        "{beyond:?}"
    );
}

#[test]
fn what_was_not_given_is_named() {
    let program = pixel("p_add");
    let mut constants = Constants::of(program.program());
    constants.set("a", &[1.0; 4]).unwrap();
    let error = program
        .run(
            &Attributes::of(program.program()),
            &constants,
            &mut Asked::default(),
        )
        .unwrap_err();
    assert_eq!(error.to_string(), "instruction 0 (add): b was not given");
    assert_eq!(
        constants.set("i", &[1.0; 4]).unwrap_err().to_string(),
        "constant i holds whole numbers"
    );
}
