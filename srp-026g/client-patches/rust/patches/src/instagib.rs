//! Instagib's M82 fires from the hip in every client's simulation, and each
//! of its rounds draws a beam from the shooter to what it struck, in every
//! game that simulates the shot (the shooter's, his victim's, everyone
//! watching, a replay).
//!
//! `SKHID_INSTAGIB_LOG=on` (read once): srp_patches.log gets each beam made
//! (its ends, its length), the frame it is first drawn in and how many
//! frames it was drawn, each fatal Instagib hit and what the wall pin of its
//! body found and did (`ragdoll`). Off, nothing.
#![forbid(unsafe_code)]

use crate::vostok::log::{Piece, Piece::Dec, Piece::Text, line};
use crate::vostok::{
    self, Context, Flow, InstagibOnAimExit, Lock, Thread,
    bullet::BulletRay,
    clock,
    debug_lines::{DebugLines, LineColor},
};
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use ragdoll::math::Vec3;

pub fn on_aim(ctx: &mut Context<'_>) -> Flow<InstagibOnAimExit> {
    if vostok::instagib::aiming_with_barrett(ctx) {
        Flow::Exit(InstagibOnAimExit::Denied)
    } else {
        Flow::Continue
    }
}

/// How long a beam is drawn: fully bright for [`BRIGHT_MS`], then fading.
const LIFE_MS: u32 = 400;
const BRIGHT_MS: u32 = 150;
/// The beam's width: thin at the gun (the shooter looks along it), full
/// from [`TAPER_M`] on.
const WIDTH_AT_GUN_M: f32 = 0.006;
const WIDTH_M: f32 = 0.035;
const TAPER_M: f32 = 2.0;
const CYAN: LineColor = LineColor::opaque(84, 232, 255);
const CORE: LineColor = LineColor::opaque(225, 252, 255);

#[derive(Clone, Copy)]
struct Beam {
    from: [f32; 3],
    to: [f32; 3],
    made: u32,
    /// The number it is logged by, and the frames it was drawn in.
    number: u32,
    drawn: u32,
}

struct Trails {
    shots: [Option<Beam>; 64],
    next: usize,
    made: u32,
    frame: u32,
}

static BEAMS: Lock<Trails> = Lock::new(Trails { shots: [None; 64], next: 0, made: 0, frame: 0 });
static VISIBLE: AtomicBool = AtomicBool::new(false);

pub fn on_ray(ctx: &mut Context<'_>) -> Flow<vostok::NoExit> {
    if let Some(ray) = BulletRay::at(ctx).filter(BulletRay::shows_laser) {
        let mut from = ray.origin();
        let dir = ray.direction();
        let struck = ray.struck();
        let to = struck.unwrap_or_else(|| core::array::from_fn(|i| from[i] + dir[i] * ray.length()));
        // The firing ray starts at the eye: the beam starts below and right
        // of it, at the gun, so the shooter sees it run to the crosshair.
        from[0] += dir[2] * 0.14;
        from[1] -= 0.16;
        from[2] -= dir[0] * 0.14;
        let made = clock::milliseconds(ctx.thread());
        let number = BEAMS.with(ctx.thread(), |beams| {
            beams.made = beams.made.wrapping_add(1);
            let number = beams.made;
            if let Some(Some(old)) = beams.shots.get(beams.next).copied() {
                log_drawn(ctx.thread(), &old, "replaced");
            }
            beams.shots[beams.next] = Some(Beam { from, to, made, number, drawn: 0 });
            beams.next = (beams.next + 1) % beams.shots.len();
            number
        });
        VISIBLE.store(true, Ordering::Release);
        if logging(ctx.thread()) {
            let mut text = [Text(""); 32];
            let mut n = 0;
            for piece in [Text("instagib: beam "), Dec(number), Text(" made, bullet "), Dec(ray.id()), Text(", from")]
                .into_iter()
                .chain(point(from))
                .chain([Text(" to")])
                .chain(point(to))
                .chain([Text(if struck.is_some() { ", struck, " } else { ", nothing struck, " })])
                .chain(centimetres(distance(from, to)))
                .chain([Text(" cm")])
            {
                if n < text.len() {
                    text[n] = piece;
                    n += 1;
                }
            }
            line(&text[..n]);
        }
    }
    Flow::Continue
}

pub fn on_render(ctx: &mut Context<'_>) -> Flow<vostok::NoExit> {
    if !VISIBLE.load(Ordering::Acquire) {
        return Flow::Continue;
    }
    let Some(renderer) = DebugLines::at(ctx) else {
        return Flow::Continue;
    };
    let thread = ctx.thread();
    let now = clock::milliseconds(thread);
    let (live, frame) = BEAMS.with(thread, |beams| {
        beams.frame = beams.frame.wrapping_add(1);
        for slot in &mut beams.shots {
            match slot {
                Some(beam) if now.wrapping_sub(beam.made) >= LIFE_MS => {
                    log_drawn(thread, beam, "gone");
                    *slot = None;
                }
                Some(beam) => beam.drawn += 1,
                None => {}
            }
        }
        VISIBLE.store(beams.shots.iter().any(Option::is_some), Ordering::Release);
        (beams.shots, beams.frame)
    });
    for beam in live.into_iter().flatten() {
        let age = now.wrapping_sub(beam.made);
        let alpha = if age <= BRIGHT_MS { 255 } else { ((LIFE_MS - age) * 255 / (LIFE_MS - BRIGHT_MS)) as u8 };
        draw(&renderer, &beam, alpha);
        if beam.drawn == 1 && logging(thread) {
            line(&[Text("instagib: beam "), Dec(beam.number), Text(" first drawn in render frame "), Dec(frame),
                   Text(", "), Dec(age), Text(" ms after it was made")]);
        }
    }
    Flow::Continue
}

/// The beam as two crossed ribbons along it (seen from any side) and a
/// bright core line.
fn draw(renderer: &DebugLines<'_>, beam: &Beam, alpha: u8) {
    let (from, to) = (vec3(beam.from), vec3(beam.to));
    let length = (to - from).length();
    let Some(dir) = (to - from).direction().filter(|_| length.is_finite() && length > 1e-3) else {
        return;
    };
    let side = dir.any_perpendicular();
    let other = dir.cross(side);
    let taper = TAPER_M.min(length);
    let mid = from + dir * taper;
    let mid_width = WIDTH_AT_GUN_M + (WIDTH_M - WIDTH_AT_GUN_M) * taper / TAPER_M;
    let mut corners = [[0.0f32; 3]; 24];
    let mut n = 0;
    for axis in [side, other] {
        for (a, wa, b, wb) in [(from, WIDTH_AT_GUN_M, mid, mid_width), (mid, mid_width, to, WIDTH_M)] {
            let at = |p: Vec3, w: f32, s: f32| {
                let q = p + axis * (w * 0.5 * s);
                [q.x, q.y, q.z]
            };
            let quad = [at(a, wa, -1.0), at(a, wa, 1.0), at(b, wb, 1.0), at(a, wa, -1.0), at(b, wb, 1.0), at(b, wb, -1.0)];
            corners[n..n + 6].copy_from_slice(&quad);
            n += 6;
        }
    }
    renderer.triangles(&corners[..n], CYAN.shaded(1.0, alpha / 2 + alpha / 4));
    renderer.segment([beam.from, beam.to], CORE.shaded(1.0, alpha));
}

fn log_drawn(thread: &Thread, beam: &Beam, why: &'static str) {
    if logging(thread) {
        line(&[Text("instagib: beam "), Dec(beam.number), Text(" "), Text(why), Text(" after "), Dec(beam.drawn),
               Text(" drawn frames")]);
    }
}

/// Whether `SKHID_INSTAGIB_LOG` is `on` or `1`: read at the first ask.
pub fn logging(thread: &Thread) -> bool {
    const UNREAD: u8 = 0;
    const OFF: u8 = 1;
    const ON: u8 = 2;
    static SWITCH: AtomicU8 = AtomicU8::new(UNREAD);
    match SWITCH.load(Ordering::Relaxed) {
        ON => true,
        OFF => false,
        _ => {
            let mut value = [0u8; 8];
            let on = matches!(crate::vostok::memory_profile::environment(thread, b"SKHID_INSTAGIB_LOG\0", &mut value),
                              Some(v) if v.eq_ignore_ascii_case(b"on") || v == b"1");
            SWITCH.store(if on { ON } else { OFF }, Ordering::Relaxed);
            on
        }
    }
}

/// Signed centimetres: the sign, then the magnitude.
pub fn centimetres(metres: f32) -> [Piece<'static>; 2] {
    let cm = if metres.is_finite() { (metres * 100.0) as i32 } else { 0 };
    [Text(if cm < 0 { "-" } else { "" }), Dec(cm.unsigned_abs())]
}

/// ` (x y z)` in centimetres.
pub fn point(p: [f32; 3]) -> [Piece<'static>; 10] {
    let [xs, x] = centimetres(p[0]);
    let [ys, y] = centimetres(p[1]);
    let [zs, z] = centimetres(p[2]);
    [Text(" ("), xs, x, Text(" "), ys, y, Text(" "), zs, z, Text(")")]
}

fn vec3([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (vec3(b) - vec3(a)).length()
}
