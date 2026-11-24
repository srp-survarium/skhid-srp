//! Instagib's M82 fires from the hip in every client's simulation.
#![forbid(unsafe_code)]

use crate::vostok::{self, Context, Flow, InstagibOnAimExit};

pub fn on_aim(ctx: &mut Context<'_>) -> Flow<InstagibOnAimExit> {
    if vostok::instagib::aiming_with_barrett(ctx) {
        Flow::Exit(InstagibOnAimExit::Denied)
    } else {
        Flow::Continue
    }
}

use crate::vostok::{
    Lock,
    bullet::BulletRay,
    clock,
    debug_lines::{DebugLines, LineColor, LineVertex},
};
use core::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy)]
struct Beam {
    from: [f32; 3],
    to: [f32; 3],
    time: u32,
}

const LIFE_MS: u32 = 125;
struct Trails {
    shots: [Option<Beam>; 64],
    next: usize,
}

static BEAMS: Lock<Trails> = Lock::new(Trails {
    shots: [None; 64],
    next: 0,
});
static VISIBLE: AtomicBool = AtomicBool::new(false);

pub fn on_ray(ctx: &mut Context<'_>) -> Flow<vostok::NoExit> {
    if let Some(ray) = BulletRay::at(ctx).filter(BulletRay::shows_laser) {
        let mut from = ray.origin();
        let dir = ray.direction();
        let to = ray
            .struck()
            .unwrap_or_else(|| core::array::from_fn(|i| from[i] + dir[i] * ray.length()));
        // The firing ray starts at the eye. Place the visible flash below and to
        // its right so even the shooter's end-on view sees the beam converge.
        from[0] += dir[2] * 0.14;
        from[1] -= 0.16;
        from[2] -= dir[0] * 0.14;
        let time = clock::milliseconds(ctx.thread());
        BEAMS.with(ctx.thread(), |beams| {
            beams.shots[beams.next] = Some(Beam { from, to, time });
            beams.next = (beams.next + 1) % beams.shots.len();
            VISIBLE.store(true, Ordering::Relaxed);
        });
    }
    Flow::Continue
}

pub fn on_render(ctx: &mut Context<'_>) -> Flow<vostok::NoExit> {
    if !VISIBLE.load(Ordering::Relaxed) {
        return Flow::Continue;
    }
    let Some(renderer) = DebugLines::at(ctx) else {
        return Flow::Continue;
    };
    let (now, live) = BEAMS.with(ctx.thread(), |beams| {
        let now = clock::milliseconds(ctx.thread());
        for beam in &mut beams.shots {
            if beam.is_some_and(|b| now.wrapping_sub(b.time) >= LIFE_MS) {
                *beam = None;
            }
        }
        VISIBLE.store(beams.shots.iter().any(Option::is_some), Ordering::Relaxed);
        (now, beams.shots)
    });
    for beam in live.into_iter().flatten() {
        let alpha = ((LIFE_MS - now.wrapping_sub(beam.time)) * 255 / LIFE_MS) as u8;
        let color = LineColor::opaque(84, 232, 255).shaded(1.0, alpha);
        renderer.segment([
            LineVertex {
                at: beam.from,
                color,
            },
            LineVertex { at: beam.to, color },
        ]);
    }
    Flow::Continue
}
