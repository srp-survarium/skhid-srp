//! The turn a poll's mouse counts make, and the look the simulation makes of
//! it, as the game computes them (docs/notes/frame-warp.md, "Turn and
//! picture maths"; mouse-pitch.md). One source of the number: the warp turns
//! a picture by [`turn`] of the counts since the frame's poll, and the poll's
//! own handler can take the same function.
//!
//! - `player_input_handler::on_mouse_move` (0x240200): the yaw's step
//!   s = (fov factor x sensitivity) x 0.1 and the pitch's (patch 112's step,
//!   0x2402E9, x the invert x 3/pi); each half of the handler's turn (+338h
//!   the yaw, +33Ah the pitch) becomes `half(float(half) - ((counts x 1/180)
//!   x pi) x step)`, in that order of single-precision operations
//!   (0x24031D..0x2403D1). `on_before_processing` (0x241090) zeroes the
//!   halves before each poll, which hands the move once.
//! - `base_player::apply_rotation` (0x2D8AD0): the yaw (+490h) is the float
//!   of its half plus the yaw; the pitch's goes to `weapon_core::
//!   apply_look_pitch` (0x2E0FB0): a downward turn first takes the recoil's
//!   climb (+478h), then the look pitch (+48Ch) is clamped to -1..1.
//! - The view's pitch is `weapon_core::look_pitch` (0x2E0F60): the look pitch
//!   plus the climb, clamped to -1..1; the look clip turns the eye 60 degrees
//!   a unit up and 67.5 down (on_site_camera_look, mouse-pitch.md).
//!
//! Not modelled: the input journal's playback (journal_usage 2, a developer
//! tool, 0x24025A), the keyboard's look actions (process_first_person_mode
//! 0x241250) and halves that are not numbers (srp relays no such input).
#![forbid(unsafe_code)]

use super::half::Half;
use crate::mouse_pitch::Pitch;
use crate::vostok::mouse::View;

/// The constants of on_mouse_move (the tests check their bits: 0x921948,
/// 0xA2D7E8, 0x9CC970, 0xA2DAC4).
const TENTH: f32 = 0.1;
const DEGREE: f32 = 1.0 / 180.0;
const PI: f32 = core::f32::consts::PI;
const THREE_OVER_PI: f32 = 0.95492965;

/// A run of the mouse's counts as a poll hands them to on_mouse_move (its
/// two ints: DIMOUSESTATE2's lX, right, and lY, toward the player).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub x: i32,
    pub y: i32,
}

/// The two halves an input carries: the yaw's turn in radians (less is to
/// the right) and the look pitch's in units (more is up).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub yaw: Half,
    pub pitch: Half,
}

/// The mouse's invert (`mouse_invertion`, the byte 0x1F1D9D3, not 0 on):
/// the pitch's sign alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invert {
    Off,
    On,
}

impl Invert {
    /// 1 (0xA70884) or -1 (0xA2D778).
    fn sign(self) -> f32 {
        match self {
            Invert::Off => 1.0,
            Invert::On => -1.0,
        }
    }
}

/// What on_mouse_move reads at a poll besides the counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// `mouse_sensitivity`'s value (0xA74AEC).
    pub sensitivity: f32,
    /// The handler's fov factor (+94h): 1 unaimed, the aim's zoom aimed.
    pub fov_factor: f32,
    pub invert: Invert,
    /// Patch 112's two variables.
    pub pitch: Pitch,
    /// What a unit of pitch turns (the handler's mode, the look pitch's side).
    pub view: View,
}

impl Factors {
    /// The yaw's step s (0x24026C..0x24027C).
    pub fn yaw_step(&self) -> f32 {
        (self.fov_factor * self.sensitivity) * TENTH
    }

    /// The pitch's: patch 112's step, then the invert (0x2402FB) and 3/pi (0x240301).
    pub fn pitch_step(&self) -> f32 {
        (self.pitch.step(self.view, self.yaw_step(), self.fov_factor) * self.invert.sign()) * THREE_OVER_PI
    }
}

/// One axis of on_mouse_move: the half less the counts' turn.
fn moved(half: Half, counts: i32, step: f32) -> Half {
    Half::from_f32(half.to_f32() - ((counts as f32 * DEGREE) * PI) * step)
}

impl Turn {
    pub const ZERO: Turn = Turn { yaw: Half::ZERO, pitch: Half::ZERO };

    /// on_mouse_move given `counts` with this turn in the handler.
    pub fn moved(self, counts: Counts, factors: &Factors) -> Turn {
        Turn {
            yaw: moved(self.yaw, counts.x, factors.yaw_step()),
            pitch: moved(self.pitch, counts.y, factors.pitch_step()),
        }
    }

    /// `player_input_state::merge` (0x2C5B60) of two inputs, `first` its
    /// EAX's and `second` its stack's: each half added (0x2C6640), the
    /// second's as 0xF67B0's EDX.
    pub fn merge(first: Turn, second: Turn) -> Turn {
        Turn { yaw: Half::add(second.yaw, first.yaw), pitch: Half::add(second.pitch, first.pitch) }
    }
}

/// The turn a poll's counts make: the poll's single on_mouse_move from the
/// halves on_before_processing zeroed.
pub fn turn(counts: Counts, factors: &Factors) -> Turn {
    Turn::ZERO.moved(counts, factors)
}

/// The recoil's climb, the top kick its calculator (weapon +468h) keeps at
/// +478h and `look_pitch` adds to the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Climb {
    /// No shot since the calculator's reset (its last shot, +470h, -1): a turn takes none of it.
    Rested(f32),
    /// After a shot: a downward turn takes it first.
    Kicked(f32),
}

impl Climb {
    fn value(self) -> f32 {
        match self {
            Climb::Rested(climb) | Climb::Kicked(climb) => climb,
        }
    }
}

/// The local player's look as the simulation keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// +490h, radians: less is to the right.
    pub yaw: f32,
    /// +48Ch, units: -1 down to 1 up.
    pub pitch: f32,
    pub climb: Climb,
}

/// Clamped to -1..1 as the game's two `comiss` do (not a number: 1).
fn clamp_unit(value: f32) -> f32 {
    if value <= -1.0 {
        -1.0
    } else if value <= 1.0 {
        value
    } else {
        1.0
    }
}

/// `apply_look_pitch` (0x2E0FB0) of a turn's pitch `d`.
fn apply_look_pitch(pitch: f32, climb: Climb, d: f32) -> (f32, Climb) {
    let (d, climb) = match climb {
        Climb::Kicked(kick) if !(d >= 0.0) && !(0.0 >= kick) => {
            let up = -d;
            let taken = if up > kick { kick } else { up };
            (taken + d, Climb::Kicked(kick - taken))
        }
        climb => (d, climb),
    };
    (clamp_unit(pitch + d), climb)
}

impl Look {
    /// The view's pitch in units: `look_pitch` (0x2E0F60).
    pub fn view_pitch(self) -> f32 {
        clamp_unit(self.pitch + self.climb.value())
    }
}

/// A turn applied as the simulation applies an input's (0x2D89A4..0x2D8B9F).
pub fn apply(look: Look, turn: Turn) -> Look {
    let (pitch, climb) = apply_look_pitch(look.pitch, look.climb, turn.pitch.to_f32());
    Look { yaw: turn.yaw.to_f32() + look.yaw, pitch, climb }
}

/// The direction a picture is drawn towards, in radians: the yaw about the
/// world's up (less is to the right) and the pitch, the elevation over the
/// horizon (up is more).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewAngles {
    pub yaw: f64,
    pub pitch: f64,
}

/// A look's view: the yaw as it is, the view's pitch through the look clip's
/// two slopes (60 degrees a unit up, 67.5 down). That the eye turns by the
/// clip alone, and about itself, is `homography.rs`'s assumption.
pub fn view_angles(look: Look) -> ViewAngles {
    let unit = f64::from(look.view_pitch());
    let slope = if unit >= 0.0 { core::f64::consts::FRAC_PI_3 } else { 3.0 * core::f64::consts::FRAC_PI_8 };
    ViewAngles { yaw: f64::from(look.yaw), pitch: unit * slope }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_pitch::Sensitivity;

    fn factors(pitch: Pitch, view: View) -> Factors {
        Factors { sensitivity: 1.0, fov_factor: 1.0, invert: Invert::Off, pitch, view }
    }

    /// The exe's constants: 0.1 (0x921948), 1/180 (0xA2D7E8), pi (0x9CC970), 3/pi (0xA2DAC4).
    #[test]
    fn the_constants_are_the_exes() {
        let exe = [0x3DCC_CCCD, 0x3BB6_0B61, 0x4049_0FDB, 0x3F74_7645];
        assert_eq!([TENTH, DEGREE, PI, THREE_OVER_PI].map(f32::to_bits), exe);
    }

    #[test]
    fn a_count_turns_a_tenth_of_a_degree_at_sensitivity_one() {
        let f = factors(Pitch::Same, View::Up);
        let one = turn(Counts { x: 1, y: 0 }, &f);
        let degree = (0.1f32).to_radians();
        assert!((one.yaw.to_f32() + degree).abs() < degree * 1e-3, "{:?}", one.yaw.to_f32());
        assert_eq!(one.pitch, Half::from_f32(0.0));
        assert_eq!(turn(Counts::default(), &f), Turn::ZERO);
        let down = turn(Counts { x: 0, y: 10 }, &f);
        assert!(down.pitch.to_f32() < 0.0);
        let inverted = turn(Counts { x: 0, y: 10 }, &Factors { invert: Invert::On, ..f });
        assert_eq!(inverted.pitch.to_bits(), down.pitch.to_bits() ^ 0x8000);
    }

    fn look(pitch: f32, climb: Climb) -> Look {
        Look { yaw: 0.25, pitch, climb }
    }

    fn pitch_turn(d: f32) -> Turn {
        Turn { yaw: Half::ZERO, pitch: Half::from_f32(d) }
    }

    /// A downward turn takes the climb first: the view moves by the turn, the
    /// look pitch only by what the climb did not take.
    #[test]
    fn a_downward_turn_takes_the_climb_first() {
        let after = apply(look(0.0, Climb::Kicked(0.25)), pitch_turn(-0.125));
        assert_eq!((after.pitch, after.climb), (0.0, Climb::Kicked(0.125)));
        assert_eq!(after.view_pitch(), 0.125);
        let after = apply(look(0.0, Climb::Kicked(0.25)), pitch_turn(-0.5));
        assert_eq!((after.pitch, after.climb), (-0.25, Climb::Kicked(0.0)));
        let up = apply(look(0.0, Climb::Kicked(0.25)), pitch_turn(0.5));
        assert_eq!((up.pitch, up.climb), (0.5, Climb::Kicked(0.25)));
        let rested = apply(look(0.0, Climb::Rested(0.25)), pitch_turn(-0.125));
        assert_eq!((rested.pitch, rested.climb), (-0.125, Climb::Rested(0.25)));
    }

    #[test]
    fn the_pitch_stops_at_its_ends_and_the_yaw_does_not() {
        let after = apply(Look { yaw: 100.0, pitch: 0.9, climb: Climb::Rested(0.0) }, Turn {
            yaw: Half::from_f32(2.0),
            pitch: Half::from_f32(0.5),
        });
        assert_eq!((after.yaw, after.pitch), (102.0, 1.0));
        assert_eq!(apply(look(-0.9, Climb::Rested(0.0)), pitch_turn(-0.5)).pitch, -1.0);
        assert_eq!(look(0.75, Climb::Kicked(0.5)).view_pitch(), 1.0);
    }

    #[test]
    fn a_unit_of_pitch_is_sixty_degrees_up_and_sixty_seven_and_a_half_down() {
        let up = view_angles(look(1.0, Climb::Rested(0.0)));
        assert!((up.pitch - 60f64.to_radians()).abs() < 1e-12);
        let down = view_angles(look(-0.5, Climb::Rested(0.0)));
        assert!((down.pitch + 33.75f64.to_radians()).abs() < 1e-12);
        assert_eq!(up.yaw, 0.25);
    }

    /// The game's own numbers: `look_exe.tsv`, written by
    /// `check_frame_warp_look_026g.py` from the original exe run in Unicorn
    /// (the three half routines over their sets, on_mouse_move over its), each
    /// set an FNV-1a digest of the outputs, the inputs made here alike.
    mod exe {
        use super::*;

        /// xorshift32, the script's.
        struct Draw(u32);

        impl Draw {
            fn next(&mut self) -> u32 {
                let mut x = self.0;
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                self.0 = x;
                x
            }

            /// Uniform over the bit patterns from `low` to `high`.
            fn bits(&mut self, low: f32, high: f32) -> f32 {
                let (low, high) = (low.to_bits(), high.to_bits());
                f32::from_bits(low + self.next() % (high - low + 1))
            }
        }

        struct Digest(u64);

        impl Digest {
            fn new() -> Digest {
                Digest(0xCBF2_9CE4_8422_2325)
            }

            fn bytes(&mut self, bytes: &[u8]) {
                for &byte in bytes {
                    self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3);
                }
            }
        }

        fn expected(set: &str) -> (u32, u64) {
            let table = include_str!("look_exe.tsv");
            let row = table.lines().find(|line| line.split('\t').next() == Some(set)).expect(set);
            let fields: std::vec::Vec<&str> = row.split('\t').collect();
            (fields[1].parse().unwrap(), u64::from_str_radix(fields[2], 16).unwrap())
        }

        fn check(set: &str, count: u32, digest: Digest) {
            let (rows, want) = expected(set);
            assert_eq!(count, rows, "{set}: how many");
            assert_eq!(digest.0, want, "{set}: the game's numbers differ");
        }

        /// Floats of every value of their top 20 bits, with four low parts.
        #[test]
        fn float_to_half_structured() {
            let mut digest = Digest::new();
            let mut count = 0;
            for high in 0..1u32 << 20 {
                for low in [0, 1, 0xFFF, (high.wrapping_mul(0x9E37_79B1) >> 20) & 0xFFF] {
                    digest.bytes(&Half::from_f32(f32::from_bits(high << 12 | low)).to_bits().to_le_bytes());
                    count += 1;
                }
            }
            check("float_to_half_structured", count, digest);
        }

        #[test]
        fn float_to_half_random() {
            let mut draw = Draw(0x1234_5678);
            let mut digest = Digest::new();
            for _ in 0..1 << 20 {
                digest.bytes(&Half::from_f32(f32::from_bits(draw.next())).to_bits().to_le_bytes());
            }
            check("float_to_half_random", 1 << 20, digest);
        }

        #[test]
        fn half_to_float_all() {
            let mut digest = Digest::new();
            for bits in 0..=u16::MAX {
                digest.bytes(&Half::from_bits(bits).to_f32().to_bits().to_le_bytes());
            }
            check("half_to_float_all", 1 << 16, digest);
        }

        /// Magnitudes at the edges of each kind (zero, denormals, the normal
        /// range's ends, infinity, NaNs), each of both signs.
        const EDGES: [u16; 32] = [
            0x0000, 0x0001, 0x0002, 0x0007, 0x0100, 0x01FF, 0x0200, 0x03FF, 0x0400, 0x0401, 0x07FF, 0x0800,
            0x0C00, 0x1000, 0x2000, 0x2E66, 0x3555, 0x3800, 0x3BFF, 0x3C00, 0x3C01, 0x3E00, 0x4000, 0x4248,
            0x5000, 0x6000, 0x7000, 0x7800, 0x7BFF, 0x7C00, 0x7C01, 0x7E00,
        ];

        /// Every half beside each edge value, on either side of the add.
        #[test]
        fn half_add_structured() {
            let mut digest = Digest::new();
            let mut count = 0;
            for x in 0..=u16::MAX {
                for edge in EDGES {
                    for y in [edge, edge | 0x8000] {
                        for (a, b) in [(x, y), (y, x)] {
                            digest.bytes(&Half::add(Half::from_bits(a), Half::from_bits(b)).to_bits().to_le_bytes());
                            count += 1;
                        }
                    }
                }
            }
            check("half_add_structured", count, digest);
        }

        #[test]
        fn half_add_random() {
            let mut draw = Draw(0x0BAD_F00D);
            let mut digest = Digest::new();
            for _ in 0..1 << 22 {
                let pair = draw.next();
                let (x, y) = (Half::from_bits(pair as u16), Half::from_bits((pair >> 16) as u16));
                digest.bytes(&Half::add(x, y).to_bits().to_le_bytes());
            }
            check("half_add_random", 1 << 22, digest);
        }

        /// What on_mouse_move is given, drawn as the script draws it.
        struct Move {
            previous: Turn,
            counts: Counts,
            factors: Factors,
        }

        fn counts(draw: &mut Draw) -> i32 {
            match draw.next() % 4 {
                0 => (draw.next() % 201) as i32 - 100,
                1 => i32::from(draw.next() as u16 as i16),
                2 => draw.next() as i32 >> 8,
                _ => draw.next() as i32,
            }
        }

        /// A half that is a number, a third of the time; else 0.
        fn previous(draw: &mut Draw) -> Half {
            let bits = draw.next();
            if bits % 3 != 0 {
                return Half::ZERO;
            }
            let half = (bits >> 16) as u16;
            Half::from_bits(if half & 0x7C00 == 0x7C00 { half & 0xBFFF } else { half })
        }

        fn draw_move(draw: &mut Draw, split: bool) -> Move {
            let previous = Turn { yaw: previous(draw), pitch: previous(draw) };
            let counts = Counts { x: counts(draw), y: counts(draw) };
            let sensitivity = draw.bits(0.01, 10.0);
            let fov_factor = draw.bits(0.2, 1.0);
            let invert = if draw.next() & 1 == 1 { Invert::On } else { Invert::Off };
            let vertical = draw.bits(0.01, 10.0);
            let view = [View::Up, View::Down, View::Orbit][(draw.next() % 3) as usize];
            let pitch = if split { Pitch::Split(Sensitivity::of(vertical)) } else { Pitch::Same };
            Move { previous, counts, factors: Factors { sensitivity, fov_factor, invert, pitch, view } }
        }

        fn on_mouse_move(set: &str, seed: u32, split: bool) {
            let mut draw = Draw(seed);
            let mut digest = Digest::new();
            for _ in 0..1 << 14 {
                let Move { previous, counts, factors } = draw_move(&mut draw, split);
                let turn = previous.moved(counts, &factors);
                digest.bytes(&turn.yaw.to_bits().to_le_bytes());
                digest.bytes(&turn.pitch.to_bits().to_le_bytes());
            }
            check(set, 1 << 14, digest);
        }

        /// Patch 112 locked: the original exe at a 16:9 window (1080 / 1920
        /// is its 0.5625 exactly).
        #[test]
        fn on_mouse_move_locked() {
            on_mouse_move("on_mouse_move_locked", 0x0C0F_FEE5, false);
        }

        /// Patch 112 unlocked: the original exe with the step the script
        /// makes as patch 112's lohook does, given at 0x2402E9.
        #[test]
        fn on_mouse_move_split() {
            on_mouse_move("on_mouse_move_split", 0x5EED_1E55, true);
        }
    }
}
