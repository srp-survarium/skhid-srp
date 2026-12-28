//! Two cameras over the finished picture. See docs/notes/anomaly-optics.md.
//! The scanner keeps projections between frames. The wave plate reuses storage only.

use super::{Clock, Shown, own};
use crate::vostok::demo_zone::{Card, Layer, Onto, Painting, Program, Seen};
use crate::vostok::{Context, Thread};

/// DXGI_FORMAT_R16G16B16A16_FLOAT. Two complex amplitudes or four signed sums.
const HALF4: u32 = 10;
/// RG32_FLOAT for the projection sums, RG16_FLOAT for their filtered differences.
const LINE: u32 = 16;
const RAMP: u32 = 34;
/// radon.h. Each row measures all detector elements at one angle.
const ANGLES: u32 = 64;
const SCANNER: [u32; 2] = [512, ANGLES];

/// Preserve the aspect at typical sizes. Cap the work for a panorama and do not magnify a small window.
fn plate([width, height]: [u32; 2], rows: u32) -> [u32; 2] {
    let h = height.min(rows);
    [((width * h + height / 2) / height.max(1)).clamp(1, 3 * rows), h.max(1)]
}

fn dimensions(layer: &Layer) -> [f32; 4] {
    let [width, height] = layer.size();
    [width as f32, height as f32, 0.0, 0.0]
}

pub(super) struct Fresnel {
    plate: Program,
    across: Program,
    down: Program,
    show: Program,
    work: Option<[Layer; 2]>,
}

impl Fresnel {
    pub(super) fn make(thread: &Thread) -> Option<Self> {
        Some(Self {
            plate: Program::make(thread, include_bytes!("fresnel_plate.ps.dxbc"))?,
            across: Program::make(thread, include_bytes!("fresnel_x.ps.dxbc"))?,
            down: Program::make(thread, include_bytes!("fresnel_y.ps.dxbc"))?,
            show: Program::make(thread, include_bytes!("fresnel.ps.dxbc"))?,
            work: None,
        })
    }

    pub(super) fn paint(&mut self, ctx: &Context<'_>, card: &mut Card, clock: &Clock, shown: &Shown, seen: &Seen) -> Option<()> {
        let painting = Painting::begin(ctx, card)?;
        let size = plate(painting.size(), 360);
        let work = self.work.take().filter(|[layer, _]| layer.size() == size);
        let [field, across] = self.work.insert(match work {
            Some(pair) => pair,
            None => [Layer::make(ctx.thread(), size, HALF4)?, Layer::make(ctx.thread(), size, HALF4)?],
        });
        painting.tell(ctx, &clock.rows(shown, seen, &own(&[dimensions(field)])));
        painting.draw(&self.plate, Onto::Layer(field), &[]);
        painting.draw(&self.across, Onto::Layer(across), &[field.view()]);
        painting.draw(&self.down, Onto::Layer(field), &[across.view()]);
        painting.draw(&self.show, Onto::Picture, &[field.view()]);
        painting.show();
        Some(())
    }
}

/// A sinogram can span a turn or a step, but not a move of the zone or a change of window.
#[derive(Clone, Copy, PartialEq)]
struct Setup {
    centre: [f32; 3],
    radius: f32,
    screen: [u32; 2],
}

struct Scan {
    setup: Setup,
    /// Position of the scanner in rows, always in [0, ANGLES).
    head: f32,
}

impl Scan {
    /// Which detector rows to overwrite, in order round the half-circle. On a cut we must fill
    /// both textures, even if the frame is short. No uninitialized row is ever backprojected.
    fn advance(last: Option<&Self>, setup: Setup, dt: f32, strength: f32) -> (Self, [f32; 4]) {
        let rows = ANGLES as f32;
        let elapsed = dt / (1.45 * strength.clamp(0.2, 3.0));
        let Some(scan) = last.filter(|scan| scan.setup == setup && (0.0..1.0).contains(&elapsed)) else {
            return (Self { setup, head: 0.0 }, [0.0, rows, 0.0, 0.0]);
        };
        let start = scan.head;
        let stop = start + rows * elapsed;
        let head = if stop >= rows { stop - rows } else { stop };
        let first = start as u32;
        (Self { setup, head }, [first as f32, (stop as u32 - first) as f32, head, 0.0])
    }
}

pub(super) struct Radon {
    expose: Program,
    measure: Program,
    compare: Program,
    filter: Program,
    window: Program,
    back: Program,
    show: Program,
    lines: Layer,
    moments: Layer,
    error: Layer,
    ramp: Layer,
    image: Option<Layer>,
    scan: Option<Scan>,
}

impl Radon {
    pub(super) fn make(thread: &Thread) -> Option<Self> {
        Some(Self {
            expose: Program::make(thread, include_bytes!("radon_scan.ps.dxbc"))?,
            measure: Program::make(thread, include_bytes!("radon_moments.ps.dxbc"))?,
            compare: Program::make(thread, include_bytes!("radon_consistency.ps.dxbc"))?,
            filter: Program::make(thread, include_bytes!("radon_filter.ps.dxbc"))?,
            window: Program::make(thread, include_bytes!("radon_window.ps.dxbc"))?,
            back: Program::make(thread, include_bytes!("radon_back.ps.dxbc"))?,
            show: Program::make(thread, include_bytes!("radon.ps.dxbc"))?,
            lines: Layer::make(thread, SCANNER, LINE)?,
            moments: Layer::make(thread, [ANGLES, 1], LINE)?,
            error: Layer::make(thread, [1, 1], RAMP)?,
            ramp: Layer::make(thread, SCANNER, RAMP)?,
            image: None,
            scan: None,
        })
    }

    pub(super) fn paint(&mut self, ctx: &Context<'_>, card: &mut Card, clock: &Clock, shown: &Shown, seen: &Seen) -> Option<()> {
        let painting = Painting::begin(ctx, card)?;
        let setup = Setup { centre: shown.centre, radius: shown.radius, screen: painting.size() };
        let (scan, rows) = Scan::advance(self.scan.as_ref(), setup, seen.time - clock.last, shown.strength);
        let size = plate(setup.screen, 256);
        let kept = self.image.take().filter(|image| image.size() == size);
        let image = self.image.insert(kept.or_else(|| Layer::make(ctx.thread(), size, HALF4))?);
        painting.tell(ctx, &clock.rows(shown, seen, &own(&[rows, dimensions(image)])));
        if rows[1] > 0.0 {
            // Only new angles change in the two histories, the moments and the sharp ramp.
            painting.draw(&self.expose, Onto::Layer(&self.lines), &[]);
            painting.draw(&self.measure, Onto::Layer(&self.moments), &[self.lines.view()]);
            painting.draw(&self.compare, Onto::Layer(&self.error), &[self.moments.view()]);
            painting.draw(&self.filter, Onto::Layer(&self.ramp), &[self.lines.view()]);
            // All angles share the new bandwidth. Reuse the raw lines once both readers have finished.
            painting.draw(&self.window, Onto::Layer(&self.lines), &[self.ramp.view(), self.error.view()]);
        }
        painting.draw(&self.back, Onto::Layer(image), &[self.lines.view(), self.error.view()]);
        painting.draw(&self.show, Onto::Picture, &[image.view()]);
        painting.show();
        self.scan = Some(scan);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETUP: Setup = Setup { centre: [0.0; 3], radius: 8.0, screen: [1920, 1080] };

    #[test]
    fn projections_survive_turns_but_not_cuts() {
        let (scan, fresh) = Scan::advance(None, SETUP, 0.0, 1.0);
        assert_eq!(fresh[1], 64.0);
        for setup in [Setup { centre: [1.0; 3], ..SETUP }, Setup { radius: 4.0, ..SETUP }, Setup { screen: [800, 600], ..SETUP }] {
            assert_eq!(Scan::advance(Some(&scan), setup, 0.0, 1.0).1[1], 64.0);
        }
        assert_eq!(Scan::advance(Some(&scan), SETUP, 0.0, 1.0).1[1], 0.0);
        for jump in [-1.0, 4.0] {
            assert_eq!(Scan::advance(Some(&scan), SETUP, jump, 1.0).1[1], 64.0);
        }
    }

    #[test]
    fn every_detector_is_rewritten_once_across_a_wrap() {
        let mut scan = Scan { setup: SETUP, head: 61.5 };
        let mut visits = [0u32; ANGLES as usize];
        for _ in 0..87 {
            let (next, [first, count, ..]) = Scan::advance(Some(&scan), SETUP, 1.0 / 60.0, 1.0);
            for offset in 0..count as u32 {
                visits[((first as u32 + offset) % ANGLES) as usize] += 1;
            }
            scan = next;
        }
        assert_eq!(visits, [1; ANGLES as usize]);
    }
}
