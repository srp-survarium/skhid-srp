//! Patch 112: the mouse look's pitch (docs/notes/mouse-pitch.md). The hooks
//! are `mouse_pitch.toml`'s:
//!
//! - on_configs_loaded before user.cfg (`configs.start`, after patch 88): the
//!   console variables `srp_mouse_vertical_locked` (on|off, on by default:
//!   "Lock vertical sensitivity") and `srp_mouse_vertical` (the vertical
//!   sensitivity, 0.01 to 10 as the stock `mouse_sensitivity`, 1 by default),
//!   and the [`Slider`]s' (`srp_mouse_aim`, `srp_mouse_scope`, `srp_mouse_accel`,
//!   `srp_mouse_accel_start`, `srp_mouse_accel_limit`), saved in user.cfg;
//! - the Settings' call (`options.callback`, after patches 79 and 83):
//!   `srp_mouse_vertical_locked` answers `root.srp_check_option(name, label,
//!   saved)`, `srp_mouse_vertical` answers `root.srp_slider_option(name,
//!   label, saved hundredths)`, a [`Slider`] with its range and default too,
//!   each saving its argument first (user.cfg at once);
//! - on_mouse_move's pitch step (`mouse.pitch_step`): locked, the stock
//!   formula with h / w fixed at 16:9's 0.5625 (bit for bit the game at a
//!   16:9 window); unlocked, the factor that makes a count's pitch radians
//!   the yaw's at the vertical sensitivity, looking up and down ([`View`]);
//!   then both steps x the acceleration's gain ([`Acceleration`]) and the
//!   aimed one ([`AimSensitivity`]: aim or scope, docs/notes/mouse-options.md);
//! - every poll that read the mouse (`mouse.read`): its counts' speed over
//!   the time since the last poll, smoothed ([`Pace`]);
//! - patch 46's death camera asks the same [`Pitch`] (`mouse.death_pitch`).
//!
//! The input carries the turn: nothing a match computes.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use ragdoll::math::{exp_neg, max, min, sqrt};
use second_sight::{Sight, View as Sights};

use crate::vostok::match_input::MouseRead;
use crate::vostok::mouse::{AimedGun, DeathPitch, PitchStep, PollMoment, View, Zoom};
use crate::vostok::settings::{ConsoleBool, ConsoleFloat, OptionsCall, SliderSteps, save_user_config};
use crate::vostok::{Context, Flow, Lock, MousePitchOnOptionsCallExit, NoExit, Thread};

/// 16:9's height over width: the stock pitch step's h / w at every window
/// while the vertical sensitivity is locked (1080 / 1920 is exactly it).
pub const SIXTEEN_NINE: f32 = 0.5625;

/// The pitch step's factor in place of h / w that makes a count's pitch
/// radians the yaw's: a unit is 60 degrees of view up (pi/3: the step x 3/pi
/// x pi/3), 67.5 down (60 / 67.5), a radian in the warmup's orbit (pi/3).
pub fn factor(view: View) -> f32 {
    match view {
        View::Up => 1.0,
        View::Down => 60.0 / 67.5,
        View::Orbit => core::f32::consts::FRAC_PI_3,
    }
}

/// The yaw's step's factor of the option sensitivity (0x921948, 0.1).
const TENTH: f32 = 0.1;

/// The stock `mouse_sensitivity`'s range (its registration, 0x851EF6:
/// 0.01 to 10), which `srp_mouse_vertical` keeps too.
const LEAST: f32 = 0.01;
const MOST: f32 = 10.0;

pub const LOCKED_NAME: &CStr = c"srp_mouse_vertical_locked";
pub const VERTICAL_NAME: &CStr = c"srp_mouse_vertical";
const LOCKED_LABEL: &CStr = c"st_srp_mouse_lock_option";
const VERTICAL_LABEL: &CStr = c"st_srp_mouse_vertical_option";

static LOCKED: ConsoleBool = ConsoleBool::with(true);
static VERTICAL: ConsoleFloat = ConsoleFloat::new(1.0, LEAST, MOST);

/// A slider of this patch's in the Settings' hundredths: its least, most
/// and default. Its console variable's range is 0 to the most: a value the
/// console cannot read it stores as 0, below every least here but a least
/// of 0, which is then the default too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    least: u16,
    most: u16,
    default: u16,
}

impl Range {
    /// The hundredths of `value` when it is within the range.
    fn steps(self, value: f32) -> Option<SliderSteps> {
        let n = f64::from(value) * 100.0;
        let within = n >= f64::from(self.least) - 0.5 && n < f64::from(self.most) + 0.5;
        within.then(|| SliderSteps::new((n + 0.5) as u16))
    }

    /// The setting of a variable's value: itself within the range, else
    /// the default (a hand-edited user.cfg: missing, out of the range, not
    /// a number).
    pub fn value(self, variable: f32) -> f32 {
        match self.steps(variable) {
            Some(_) => variable,
            None => hundredths(SliderSteps::new(self.default)),
        }
    }

    /// The Settings' text of a position within the range (decimal digits).
    pub fn parse(self, text: &CStr) -> Option<SliderSteps> {
        SliderSteps::parse(text).filter(|n| (self.least..=self.most).contains(&n.get()))
    }

    /// What the slider shows of a variable's value.
    fn saved(self, variable: f32) -> SliderSteps {
        self.steps(variable).unwrap_or(SliderSteps::new(self.default))
    }
}

/// A position's value as the sliders give theirs: n x 0.01 (a double), as
/// a float.
fn hundredths(n: SliderSteps) -> f32 {
    (f64::from(n.get()) * 0.01) as f32
}

/// One of this patch's sliders the exe keeps in user.cfg: its console
/// variable, the Settings' call (its name), label and tip, its range.
pub struct Slider {
    name: &'static CStr,
    label: &'static CStr,
    hint: Option<&'static CStr>,
    variable: ConsoleFloat,
    range: Range,
}

impl Slider {
    const fn new(name: &'static CStr, label: &'static CStr, hint: Option<&'static CStr>, range: Range) -> Slider {
        // the floats [`hundredths`] makes: the default 100 is 1.0 exactly
        let (default, most) = ((range.default as f64 * 0.01) as f32, (range.most as f64 * 0.01) as f32);
        Slider { name, label, hint, variable: ConsoleFloat::new(default, 0.0, most), range }
    }

    /// The setting now (the variable read once).
    pub fn value(&self, thread: &Thread) -> f32 {
        self.range.value(self.variable.get(thread))
    }

    fn register(&'static self, thread: &Thread) {
        self.variable.register(thread, self.name);
    }

    /// The Settings' call of it: a position within the range sets it
    /// (user.cfg at once; any other text sets nothing), and with or without
    /// one it answers `root.srp_slider_option(name, label, saved, least,
    /// most, default[, tip])`, the values in hundredths.
    fn answer(&self, call: &OptionsCall<'_>) {
        let thread = call.thread();
        if let Some(n) = call.string_argument(0).and_then(|text| self.range.parse(text)) {
            self.variable.set(thread, hundredths(n));
            save_user_config(thread);
        }
        let mut label = [0; 0x200];
        let label = call.translate(self.label, &mut label);
        let mut rooms = [[0; 8]; 4];
        let [saved, least, most, default] = &mut rooms;
        let range = self.range;
        let saved = range.saved(self.variable.get(thread)).text(saved);
        let least = SliderSteps::new(range.least).text(least);
        let most = SliderSteps::new(range.most).text(most);
        let default = SliderSteps::new(range.default).text(default);
        let mut hint = [0; 0x200];
        match self.hint {
            Some(text) => {
                let hint = call.translate(text, &mut hint);
                call.answer(c"root.srp_slider_option", &[self.name, label, saved, least, most, default, hint])
            }
            None => call.answer(c"root.srp_slider_option", &[self.name, label, saved, least, most, default]),
        };
    }
}

/// "Aim sensitivity" (low zoom): a multiplier of the normal sensitivity
/// while aimed with anything but a scope (iron sights, every red dot, a
/// second sight), x0.10 to x4.00, x1.00 by default (nobody's aim changes at
/// the update).
pub static AIM: Slider = Slider::new(
    c"srp_mouse_aim",
    c"st_srp_mouse_aim_option",
    None,
    Range { least: 10, most: 400, default: 100 },
);

/// "Scope sensitivity" (high zoom): the same while aimed through a scope.
pub static SCOPE: Slider = Slider::new(
    c"srp_mouse_scope",
    c"st_srp_mouse_scope_option",
    None,
    Range { least: 10, most: 400, default: 100 },
);

/// The two aimed multipliers, read once: low zoom's and high zoom's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimSensitivity {
    low: f32,
    high: f32,
}

impl AimSensitivity {
    pub fn now(thread: &Thread) -> AimSensitivity {
        AimSensitivity { low: AIM.value(thread), high: SCOPE.value(thread) }
    }

    fn of(self, zoom: Zoom) -> f32 {
        match zoom {
            Zoom::Low => self.low,
            Zoom::High => self.high,
        }
    }

    /// The steps' gain with the gun the local player holds: x1 at the hip,
    /// eased by the aim's progress (held to 0..1, a NaN 0) to its sight's
    /// multiplier, during a switch of two sights the main sight's and the
    /// second's (a red dot: low zoom) blended by their shares; x1 without a
    /// gun.
    pub fn gain(self, gun: Option<AimedGun>) -> f32 {
        let Some(gun) = gun else { return 1.0 };
        let progress = if gun.progress >= 0.0 { gun.progress.min(1.0) } else { 0.0 };
        let main = gun.sights.map_or(1.0, |sights| main_share(&sights));
        let aimed = main * (self.of(gun.zoom) - 1.0) + (1.0 - main) * (self.of(Zoom::Low) - 1.0);
        1.0 + progress * aimed
    }
}

/// "Mouse acceleration": the gain's rise per count per millisecond of the
/// mouse's speed, 0 (off, the default) to 0.20.
pub static ACCEL: Slider = Slider::new(
    c"srp_mouse_accel",
    c"st_srp_mouse_accel_option",
    Some(ACCEL_HINT),
    Range { least: 0, most: 20, default: 0 },
);

/// "Acceleration limit": the most the gain reaches, x1.00 to x4.00, x2.00 by
/// default.
pub static ACCEL_LIMIT: Slider = Slider::new(
    c"srp_mouse_accel_limit",
    c"st_srp_mouse_accel_limit_option",
    None,
    Range { least: 100, most: 400, default: 200 },
);

/// "Acceleration start": the mouse's speed below which there is no
/// acceleration, 0 (from rest, the default) to 20 counts per millisecond (the
/// curve's picture runs to 40: its ramp stays in it).
pub static ACCEL_START: Slider = Slider::new(
    c"srp_mouse_accel_start",
    c"st_srp_mouse_accel_start_option",
    None,
    Range { least: 0, most: 2000, default: 0 },
);

/// The tip under the acceleration's sliders, given with its answer.
const ACCEL_HINT: &CStr = c"st_srp_mouse_accel_hint";

/// The acceleration's curve, read once: gain = min(1 + rate x max(0, speed -
/// start), limit), the speed in counts per millisecond (Quake Live's
/// `cl_mouseAccel` with its offset, Raw Accel's "linear"): x1 up to the start,
/// a kink there and at the limit, no jump. A rate of 0 is x1 at every speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acceleration {
    rate: f32,
    start: f32,
    limit: f32,
}

impl Acceleration {
    pub fn now(thread: &Thread) -> Acceleration {
        Acceleration { rate: ACCEL.value(thread), start: ACCEL_START.value(thread), limit: ACCEL_LIMIT.value(thread) }
    }

    pub fn gain(self, speed: f32) -> f32 {
        min(1.0 + self.rate * max(0.0, speed - self.start), self.limit)
    }
}

/// The time constant the speed is smoothed over (ms): a 125 Hz mouse's
/// reports, one poll in two or three at 300 fps, come out within 4 % of the
/// mean speed of the counts they carry.
const SMOOTHING_MS: f32 = 10.0;

/// The mouse's speed from poll to poll (`mouse.read`), as the acceleration
/// reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// No poll yet.
    Unstarted,
    /// At the last poll, `at`: the smoothed speed then, and the smoothed
    /// speed's mean over that poll's own interval (counts/ms), the one its
    /// counts take the gain of.
    Polled { at: PollMoment, speed: f32, mean: f32 },
}

impl Pace {
    /// After a poll at `now` that read a step `length` counts long. The
    /// speed is smoothed exponentially, exactly for the poll's own speed
    /// over its interval, so the same swipe smooths the same at any rate of
    /// polls. The first poll, and one with no time since the last, have no
    /// speed of their own: their counts are not accelerated.
    pub fn polled(self, now: PollMoment, length: f32) -> Pace {
        let Pace::Polled { at, speed, .. } = self else { return Pace::Polled { at: now, speed: 0.0, mean: 0.0 } };
        let elapsed = now.since(at) as f32;
        if elapsed <= 0.0 {
            return Pace::Polled { at, speed, mean: 0.0 };
        }
        let own = length / elapsed;
        let x = elapsed / SMOOTHING_MS;
        let kept = exp_neg(x);
        Pace::Polled { at: now, speed: own + (speed - own) * kept, mean: own + (speed - own) * (1.0 - kept) / x }
    }

    /// The speed the last poll's counts take.
    pub fn mean(self) -> f32 {
        match self {
            Pace::Unstarted => 0.0,
            Pace::Polled { mean, .. } => mean,
        }
    }
}

/// The game's thread polls the mouse and turns the look by it.
static PACE: Lock<Pace> = Lock::new(Pace::Unstarted);

/// The main sight's share of the view in a switch of two sights: 1 settled
/// on it, 0 on the second, 1 - s and s on the way out and in.
fn main_share(sights: &Sights) -> f32 {
    let of = |sight| if sight == Sight::Main { 1.0 } else { 0.0 };
    of(sights.from) * (1.0 - sights.s) + of(sights.to) * sights.s
}

/// A sensitivity of the Settings' sliders in hundredths, as they snap it:
/// 1 to 1000 (0.01 to 10): the sliders' whole steps within that range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hundredths(SliderSteps);

const LEAST_STEPS: SliderSteps = SliderSteps::new(1);
const MOST_STEPS: SliderSteps = SliderSteps::new(1000);

impl Hundredths {
    pub fn new(n: u32) -> Option<Hundredths> {
        (1..=1000).contains(&n).then(|| Hundredths(SliderSteps::new(n as u16)))
    }

    /// The Settings' text of one: decimal digits, nothing else.
    pub fn parse(text: &CStr) -> Option<Hundredths> {
        SliderSteps::parse(text).and_then(|steps| Hundredths::new(u32::from(steps.get())))
    }

    /// The nearest one to a sensitivity.
    pub fn nearest(sensitivity: Sensitivity) -> Hundredths {
        Hundredths(SliderSteps::nearest(sensitivity.get(), 100.0, LEAST_STEPS, MOST_STEPS))
    }

    /// Its value as the stock sliders give theirs to the exe: the slider's
    /// position n x 0.01 (a double, CLIK's Slider.lockValue), as a float.
    pub fn sensitivity(self) -> Sensitivity {
        Sensitivity((f64::from(self.0.get()) * 0.01) as f32)
    }

    /// Its digits into `out`, with the zero.
    pub fn text(self, out: &mut [u8; 8]) -> &CStr {
        self.0.text(out)
    }
}

/// A sensitivity within the stock range (the console keeps the variable's
/// there: a value out of it, or not a number, is stored as the least).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensitivity(f32);

impl Sensitivity {
    /// The variable's value; the least for one outside the range.
    pub fn of(value: f32) -> Sensitivity {
        Sensitivity(if (LEAST..=MOST).contains(&value) { value } else { LEAST })
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

/// The pitch's sensitivity: the option sensitivity's (`Same`, one slider for
/// both axes, "Lock vertical sensitivity" ticked) or its own (`Split`, unticked).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch {
    Same,
    Split(Sensitivity),
}

impl Pitch {
    /// The two variables, read once.
    pub fn now(thread: &Thread) -> Pitch {
        if LOCKED.get(thread) { Pitch::Same } else { Pitch::Split(Sensitivity::of(VERTICAL.get(thread))) }
    }

    /// The pitch's step before the invert and 3/pi. `Same`: the stock 16:9
    /// one, 0.5625 x the yaw's step s, as the game's `movss` / `mulss` make it.
    /// `Split`: the view's factor x the handler's fov factor x the vertical
    /// sensitivity x 0.1, a count's pitch radians the yaw's at that value.
    pub fn step(self, view: View, horizontal: f32, fov_factor: f32) -> f32 {
        match self {
            Pitch::Same => SIXTEEN_NINE * horizontal,
            Pitch::Split(vertical) => factor(view) * (fov_factor * vertical.get() * TENTH),
        }
    }
}

pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    LOCKED.register(ctx.thread(), LOCKED_NAME);
    VERTICAL.register(ctx.thread(), VERTICAL_NAME);
    AIM.register(ctx.thread());
    SCOPE.register(ctx.thread());
    ACCEL.register(ctx.thread());
    ACCEL_START.register(ctx.thread());
    ACCEL_LIMIT.register(ctx.thread());
    Flow::Continue
}

/// The Settings' value of a checkbox: "1" checked, "0" not.
fn choice(text: &CStr) -> Option<bool> {
    match text.to_bytes() {
        b"1" => Some(true),
        b"0" => Some(false),
        _ => None,
    }
}

/// The Settings' two calls of this patch: each saves its argument when it is
/// one (user.cfg at once) and answers the saved value with its label.
pub fn on_options_call(ctx: &mut Context<'_>) -> Flow<MousePitchOnOptionsCallExit> {
    let Some(call) = OptionsCall::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let mut label = [0; 0x200];
    if call.method() == LOCKED_NAME {
        if let Some(on) = call.string_argument(0).and_then(choice) {
            LOCKED.set(thread, on);
            save_user_config(thread);
        }
        let label = call.translate(LOCKED_LABEL, &mut label);
        let saved = if LOCKED.get(thread) { c"1" } else { c"0" };
        call.answer(c"root.srp_check_option", &[LOCKED_NAME, label, saved]);
    } else if call.method() == VERTICAL_NAME {
        if let Some(value) = call.string_argument(0).and_then(Hundredths::parse) {
            VERTICAL.set(thread, value.sensitivity().get());
            save_user_config(thread);
        }
        let label = call.translate(VERTICAL_LABEL, &mut label);
        let mut text = [0; 8];
        let saved = Hundredths::nearest(Sensitivity::of(VERTICAL.get(thread))).text(&mut text);
        call.answer(c"root.srp_slider_option", &[VERTICAL_NAME, label, saved]);
    } else if let Some(slider) = [&AIM, &SCOPE, &ACCEL, &ACCEL_START, &ACCEL_LIMIT].into_iter().find(|slider| call.method() == slider.name) {
        slider.answer(&call);
    } else {
        return Flow::Continue;
    }
    Flow::Exit(MousePitchOnOptionsCallExit::Done)
}

/// mouse::execute with a state read (`mouse.read`, every poll that read the
/// mouse, DirectInput's or patch 271's): the speed of its counts, timed by
/// the poll. on_mouse_move runs right after it for the poll's counts
/// (input_world::tick 0x3B7BD0: the device's execute, then its process).
pub fn on_mouse_read(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(read) = MouseRead::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let (x, y) = (read.x as f32, read.y as f32);
    let now = PollMoment::now(thread);
    PACE.with(thread, |pace| *pace = pace.polled(now, sqrt(x * x + y * y)));
    Flow::Continue
}

/// on_mouse_move's pitch step: the replaced lines' XMM1 and XMM2, skipped;
/// in the first-person look (not the warmup's orbit) both x the
/// acceleration's gain of the poll's speed and the aim's (aim or scope
/// sensitivity).
pub fn on_pitch_step(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let pitch = Pitch::now(thread);
    let aimed = AimSensitivity::now(thread);
    let accelerated = Acceleration::now(thread).gain(PACE.with(thread, |pace| pace.mean()));
    let Some(step) = PitchStep::at(ctx) else { return Flow::Continue };
    let gain = match step.view() {
        View::Up | View::Down => accelerated * aimed.gain(step.gun()),
        View::Orbit => 1.0,
    };
    let yaw = step.horizontal();
    let value = pitch.step(step.view(), yaw, step.fov_factor());
    step.set(value * gain, yaw * gain);
    Flow::Skip
}

/// Patch 46's drag: locked, its stock 16:9 step; unlocked, the vertical
/// sensitivity at 1:1 (its pitch is in radians: the yaw's step).
pub fn on_death_pitch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let pitch = Pitch::now(ctx.thread());
    let death = DeathPitch::at(ctx);
    match pitch {
        Pitch::Same => death.locked(),
        Pitch::Split(vertical) => death.split(vertical.get()),
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths_are_the_sliders_digits() {
        assert_eq!(Hundredths::parse(c"1"), Hundredths::new(1));
        assert_eq!(Hundredths::parse(c"123"), Hundredths::new(123));
        assert_eq!(Hundredths::parse(c"1000"), Hundredths::new(1000));
        for bad in [c"", c"0", c"1001", c"12a", c"-5", c"1.5", c" 12", c"00000"] {
            assert_eq!(Hundredths::parse(bad), None, "{bad:?}");
        }
        for n in 1..=1000 {
            let h = Hundredths::new(n).unwrap();
            let mut out = [0; 8];
            assert_eq!(Hundredths::parse(h.text(&mut out)), Some(h));
            assert_eq!(Hundredths::nearest(h.sensitivity()), h);
        }
    }

    /// A slider snapping to 0.01 or 0.1 gives the exe n x 0.01 or m x 0.1 (a
    /// double); a float of either is the hundredths' float.
    #[test]
    fn a_hundredths_float_is_a_sliders_float() {
        for n in 1..=1000u32 {
            let ours = Hundredths::new(n).unwrap().sensitivity().get();
            assert_eq!(ours.to_bits(), ((f64::from(n) * 0.01) as f32).to_bits());
            assert_eq!(ours.to_bits(), ((f64::from(n) / 100.0) as f32).to_bits(), "{n}");
            if n % 10 == 0 {
                assert_eq!(ours.to_bits(), ((f64::from(n / 10) * 0.1) as f32).to_bits(), "{n}");
            }
        }
    }

    /// Locked: 0.5625 x the game's yaw step, what the game's own lines give
    /// at a 16:9 window (1080 / 1920 = 0.5625 exactly), in every view.
    #[test]
    fn locked_is_the_stock_step_at_16_9() {
        for n in 1..=1000 {
            let sensitivity = Hundredths::new(n).unwrap().sensitivity().get();
            for fov_factor in [1.0f32, 0.25, 0.8333333, 0.6, 1.0 / 1.2] {
                let horizontal = fov_factor * sensitivity * TENTH;
                let stock = (1080.0f32 / 1920.0) * horizontal;
                for view in [View::Up, View::Down, View::Orbit] {
                    assert_eq!(Pitch::Same.step(view, horizontal, fov_factor).to_bits(), stock.to_bits());
                }
            }
        }
    }

    /// Unlocked: a count's pitch radians are the yaw's at the vertical value:
    /// the step x 3/pi (0xA2DAC4) is look-pitch units, a unit 60 degrees up,
    /// 67.5 down, a radian in the orbit.
    #[test]
    fn unlocked_pitch_radians_are_the_yaws() {
        let three_over_pi = 3.0 / core::f64::consts::PI;
        for (view, radians) in [(View::Up, 60f64.to_radians()), (View::Down, 67.5f64.to_radians()), (View::Orbit, 1.0)] {
            for (v, fov_factor) in [(1.0f32, 1.0f32), (0.37, 0.25), (10.0, 0.8333333)] {
                let s = fov_factor * v * TENTH;
                let pitch = f64::from(Pitch::Split(Sensitivity::of(v)).step(view, 0.123, fov_factor)) * three_over_pi * radians;
                assert!((pitch / f64::from(s) - 1.0).abs() < 1e-6, "{view:?} {v} {pitch}");
            }
        }
        assert_eq!(Sensitivity::of(f32::NAN).get(), LEAST);
        assert_eq!(Sensitivity::of(20.0).get(), LEAST);
    }

    #[test]
    fn the_settings_value_is_one_or_zero() {
        assert_eq!(choice(c"1"), Some(true));
        assert_eq!(choice(c"0"), Some(false));
        assert_eq!(choice(c"on"), None);
    }

    /// Aimed, iron sights and red dots take the aim multiplier, a scope the
    /// scope one, eased by the aim's progress; a switch of a scope to its
    /// second sight (a red dot) blends the two; x1 at the hip, without a gun
    /// and at the defaults.
    #[test]
    fn iron_sights_take_the_aim_gain_a_scope_the_scope_gain() {
        let set = AimSensitivity { low: 2.0, high: 0.5 };
        let gun = |zoom, progress, sights| Some(AimedGun { progress, zoom, sights });
        assert_eq!(set.gain(None), 1.0, "no gun: normal sensitivity");
        assert_eq!(set.gain(gun(Zoom::Low, 0.0, None)), 1.0, "at the hip");
        assert_eq!(set.gain(gun(Zoom::Low, 1.0, None)), 2.0, "iron sights, a red dot: the aim gain");
        assert_eq!(set.gain(gun(Zoom::Low, 0.5, None)), 1.5);
        assert_eq!(set.gain(gun(Zoom::High, 1.0, None)), 0.5, "a scope: the scope gain");
        assert_eq!(set.gain(gun(Zoom::High, 0.5, None)), 0.75);
        assert_eq!(set.gain(gun(Zoom::High, f32::NAN, None)), 1.0);
        let switching = |from, to, s| Some(Sights { from, to, s });
        assert_eq!(set.gain(gun(Zoom::High, 1.0, switching(Sight::Main, Sight::Second, 0.25))), 0.75 * 0.5 + 0.25 * 2.0,
            "the scope's gain fades to the second sight's aim gain");
        assert_eq!(set.gain(gun(Zoom::High, 1.0, switching(Sight::Second, Sight::Main, 0.25))), 0.25 * 0.5 + 0.75 * 2.0);
        assert_eq!(set.gain(gun(Zoom::High, 1.0, switching(Sight::Second, Sight::Second, 0.0))), 2.0);
        let default = AimSensitivity { low: AIM.range.value(1.0), high: SCOPE.range.value(1.0) };
        for zoom in [Zoom::Low, Zoom::High] {
            for sights in [None, switching(Sight::Main, Sight::Second, 0.3)] {
                assert_eq!(default.gain(gun(zoom, 0.7, sights)).to_bits(), 1.0f32.to_bits(), "x1.00 changes nothing");
            }
        }
        // what user.cfg holds: a position's float, or the console's 0 for a value it cannot read
        assert_eq!(SCOPE.range.value(hundredths(SliderSteps::new(37))), 0.37);
        assert_eq!(SCOPE.range.value(0.0), 1.0);
        assert_eq!(SCOPE.range.value(4.5), 1.0);
        assert_eq!(SCOPE.range.parse(c"400"), Some(SliderSteps::new(400)));
        assert_eq!(SCOPE.range.parse(c"9"), None);
    }

    /// The curve, and the same swipe polled at 30 and at 300 fps: 200 ms
    /// still, 300 ms at 8 counts/ms, 200 ms still. Under the limit both turn
    /// the same (the smoothing is exact for each poll's speed); with the
    /// limit reached or a start, within their crossing in the swipe's first
    /// frames.
    #[test]
    fn a_swipe_turns_the_same_at_30_and_300_fps() {
        let off = Acceleration { rate: 0.0, start: 0.0, limit: 2.0 };
        assert_eq!(off.gain(1.0e6).to_bits(), 1.0f32.to_bits(), "off: x1 at any speed");
        let curve = Acceleration { rate: 0.05, start: 0.0, limit: 2.0 };
        assert_eq!((curve.gain(0.0), curve.gain(10.0), curve.gain(100.0)), (1.0, 1.5, 2.0));
        let started = Acceleration { rate: 0.05, start: 3.0, limit: 2.0 };
        assert_eq!((started.gain(2.0), started.gain(3.0), started.gain(13.0), started.gain(100.0)), (1.0, 1.0, 1.5, 2.0),
            "x1 up to the start, then the ramp from it");
        let first = Pace::Unstarted.polled(PollMoment::at(5.0), 100.0);
        assert_eq!((first.mean(), first.polled(PollMoment::at(5.0), 100.0).mean()), (0.0, 0.0),
            "the first poll and a poll with no time since the last: no speed");
        let turned = |curve: Acceleration, frame_ms: f64| {
            let moving = |from: f64, to: f64| (to.min(500.0) - from.max(200.0)).max(0.0);
            let mut pace = Pace::Unstarted;
            let mut turn = 0.0f64;
            for n in 0..=(700.0 / frame_ms).round() as u32 {
                let at = f64::from(n) * frame_ms;
                let counts = 8.0 * moving(at - frame_ms, at);
                pace = pace.polled(PollMoment::at(at), counts as f32);
                turn += counts * f64::from(curve.gain(pace.mean()));
            }
            turn
        };
        let (slow, fast) = (turned(curve, 100.0 / 3.0), turned(curve, 10.0 / 3.0));
        assert!((slow / fast - 1.0).abs() < 1.0e-4, "30 fps {slow}, 300 fps {fast}");
        assert!(slow > 2400.0 * 1.35 && slow < 2400.0 * 1.4, "accelerated by up to x1.4: {slow}");
        let limited = Acceleration { rate: 0.05, start: 0.0, limit: 1.2 };
        let (slow, fast) = (turned(limited, 100.0 / 3.0), turned(limited, 10.0 / 3.0));
        assert!((slow / fast - 1.0).abs() < 5.0e-3, "30 fps {slow}, 300 fps {fast}");
        let (slow, fast) = (turned(started, 100.0 / 3.0), turned(started, 10.0 / 3.0));
        assert!((slow / fast - 1.0).abs() < 2.0e-3, "a start: 30 fps {slow}, 300 fps {fast}");
        assert!(slow > 2400.0 * 1.2 && slow < 2400.0 * 1.25, "accelerated by up to x1.25 from 3 counts/ms: {slow}");
    }
}
