//! A map of the first surface in every direction around the probe. The folds of the
//! octahedron stay put in world space when the camera turns. Glass draws with the
//! opaque frame's state and never drives the simulation a second time.

use super::lattice::History;
use super::{Demo, Own, Shown, own};
use crate::vostok::demo_zone::{Card, Layer, Moment, Onto, Painting, Program, Stage, View};
use crate::vostok::{Context, Thread, demo_lamp};

/// skin.h. Every cell stores radius, substrate and two measured responses.
/// The two pairs of layers together use 4.5 MiB. Strain needs just one tiny
/// table of stress sources in place of the second pair. Its two derivative
/// passes use quarter-size layers. A frame with panes keeps one RGBA8 film.
const SIDE: u32 = 384;
const SIZE: [u32; 2] = [SIDE, SIDE];
const HALF4: u32 = 10;
const CONTACTS: u32 = 24;

struct Flow {
    evolve: Program,
    states: [Layer; 2],
    history: Option<History>,
    rate: f32,
    ticks: u32,
}

impl Flow {
    fn make(thread: &Thread, kernel: &[u8], rate: f32) -> Option<Self> {
        Some(Self {
            evolve: Program::make(thread, kernel)?,
            states: [Layer::make(thread, SIZE, HALF4)?, Layer::make(thread, SIZE, HALF4)?],
            history: None,
            rate,
            ticks: 0,
        })
    }

    fn advance(&mut self, paint: &Painting<'_>, skin: View<'_>, now: f32) {
        let (mut current, ticks, fraction) = History::steps(self.history, now, self.rate);
        for _ in 0..ticks {
            let front = current.map_or(0, |i| 1 - i);
            let before = current.map_or_else(View::empty, |i| self.states[i].view());
            paint.draw(&self.evolve, Onto::Layer(&self.states[front]), &[skin, before]);
            current = Some(front);
        }
        self.ticks = self.ticks.wrapping_add(ticks as u32);
        self.history = current.map(|front| History { front, time: now, fraction });
    }
}

/// Two reductions of the actual emission, then one low-resolution gather
/// over the receiving surfaces. No source follows the screen.
struct Bounce {
    find: Program,
    combine: Program,
    gather: Program,
    cells: Layer,
    lights: Layer,
    irradiance: Layer,
}

impl Bounce {
    fn make(thread: &Thread) -> Option<Self> {
        Some(Self {
            find: Program::make(thread, include_bytes!("hotspots.ps.dxbc"))?,
            combine: Program::make(thread, include_bytes!("hotspots_reduce.ps.dxbc"))?,
            gather: Program::make(thread, include_bytes!("spill.ps.dxbc"))?,
            cells: Layer::make(thread, [SIDE / 8; 2], HALF4)?,
            lights: Layer::make(thread, [SIDE / 32; 2], HALF4)?,
            irradiance: Layer::make(thread, [SIDE / 3; 2], HALF4)?,
        })
    }

    fn gather(&self, paint: &Painting<'_>, skin: View<'_>, field: View<'_>) {
        paint.draw(&self.find, Onto::Layer(&self.cells), &[skin, field]);
        paint.draw(&self.combine, Onto::Layer(&self.lights), &[skin, self.cells.view()]);
        paint.draw(&self.gather, Onto::Layer(&self.irradiance), &[skin, self.lights.view()]);
    }
}

/// The local texture frame belongs to the current G-buffer. A pane needs
/// its own measurement, at its own resolution. Reuse the room's temporary
/// textures when the glass and opaque passes are at the same scale.
struct Detail {
    measure: Program,
    smooth: Program,
    vertical: Option<Program>,
    sizes: [Option<[Layer; 2]>; 2],
}

impl Detail {
    fn lines(thread: &Thread) -> Option<Self> {
        Some(Self {
            measure: Program::make(thread, include_bytes!("structure.ps.dxbc"))?,
            smooth: Program::make(thread, include_bytes!("lines.ps.dxbc"))?,
            vertical: None,
            sizes: [None, None],
        })
    }

    fn stress(thread: &Thread) -> Option<Self> {
        Some(Self {
            measure: Program::make(thread, include_bytes!("strain_sheet.ps.dxbc"))?,
            smooth: Program::make(thread, include_bytes!("strain_x.ps.dxbc"))?,
            vertical: Some(Program::make(thread, include_bytes!("strain_y.ps.dxbc"))?),
            sizes: [None, None],
        })
    }

    fn field(&mut self, ctx: &Context<'_>, stage: &Stage<'_>, paint: &Painting<'_>, moment: Moment) -> Option<View<'_>> {
        let step = if self.vertical.is_some() { 4 } else { 2 };
        let size = paint.size().map(|pixels| pixels.div_ceil(step));
        let same = |slot: &Option<[Layer; 2]>| slot.as_ref().is_some_and(|pair| pair[0].size() == size);
        let index = usize::from(matches!(moment, Moment::Glass(_)) && !same(&self.sizes[0]));
        let slot = &mut self.sizes[index];
        if !same(slot) {
            *slot = Some([Layer::make(ctx.thread(), size, HALF4)?, Layer::make(ctx.thread(), size, HALF4)?]);
        }
        let [samples, field] = slot.as_ref()?;
        if self.vertical.is_some() && moment == Moment::Lit {
            crate::baked_ao::materials(ctx, |labels| {
                paint.on_surfaces(&self.measure, Onto::Layer(samples), &[], stage, ctx, labels);
            });
        } else {
            // The structure tensor needs no labels. A glass draw has its own ID.
            paint.on_surfaces(&self.measure, Onto::Layer(samples), &[], stage, ctx, [None, None]);
        }
        paint.draw(&self.smooth, Onto::Layer(field), &[samples.view()]);
        if let Some(vertical) = &self.vertical {
            paint.draw(vertical, Onto::Layer(samples), &[field.view()]);
            Some(samples.view())
        } else {
            Some(field.view())
        }
    }
}

/// Between the illumination of the sheet and its composite the game
/// restores the room's depth. Keep the pane's spectral filter across that
/// interval. One byte per band plus coverage suffices at the final scale.
struct Analyser {
    apply: Program,
    film: Option<Layer>,
    ready: bool,
}

impl Analyser {
    fn prepare(&mut self, thread: &Thread, size: [u32; 2]) -> Option<&Layer> {
        if self.film.as_ref().is_none_or(|film| film.size() != size) {
            self.film = Some(Layer::make(thread, size, 28)?);
        }
        self.ready = true;
        self.film.as_ref()
    }
}

enum Process {
    Lines(Detail),
    React(Flow),
    Press { locate: Program, points: Layer, edges: Detail },
}

pub(super) struct Patina {
    demo: Demo,
    measure: Program,
    surface: Program,
    process: Process,
    skin: [Layer; 2],
    spectrum: Option<Layer>,
    bounce: Option<Bounce>,
    analyser: Option<Analyser>,
    site: Option<([f32; 3], f32)>,
    current: Option<usize>,
}

impl Patina {
    pub(super) fn make(thread: &Thread, demo: Demo) -> Option<Self> {
        let (process, program): (_, &[u8]) = match demo {
            Demo::Wick => (
                Process::React(Flow::make(thread, include_bytes!("wick_step.ps.dxbc"), 96.0)?),
                include_bytes!("wick.ps.dxbc"),
            ),
            Demo::Etch => (
                Process::React(Flow::make(thread, include_bytes!("etch_step.ps.dxbc"), 96.0)?),
                include_bytes!("etch.ps.dxbc"),
            ),
            Demo::Pollen => (
                Process::React(Flow::make(thread, include_bytes!("pollen_step.ps.dxbc"), 36.0)?),
                include_bytes!("pollen.ps.dxbc"),
            ),
            Demo::Grain => (Process::Lines(Detail::lines(thread)?), include_bytes!("grain.ps.dxbc")),
            Demo::Rill => (Process::Lines(Detail::lines(thread)?), include_bytes!("rill.ps.dxbc")),
            Demo::Dew => (
                Process::React(Flow::make(thread, include_bytes!("dew_step.ps.dxbc"), 48.0)?),
                include_bytes!("dew.ps.dxbc"),
            ),
            Demo::Strain => (
                Process::Press {
                    locate: Program::make(thread, include_bytes!("strain_loads.ps.dxbc"))?,
                    points: Layer::make(thread, [CONTACTS, 2], HALF4)?,
                    edges: Detail::stress(thread)?,
                },
                include_bytes!("strain.ps.dxbc"),
            ),
            _ => return None,
        };
        Some(Self {
            demo,
            measure: Program::make(thread, include_bytes!("skin.ps.dxbc"))?,
            surface: Program::make(thread, program)?,
            process,
            skin: [Layer::make(thread, SIZE, HALF4)?, Layer::make(thread, SIZE, HALF4)?],
            spectrum: if demo == Demo::Dew { Some(Layer::make(thread, [320, 16], 28)?) } else { None },
            bounce: if matches!(demo, Demo::Wick | Demo::Etch) { Some(Bounce::make(thread)?) } else { None },
            analyser: if demo == Demo::Strain {
                Some(Analyser { apply: Program::make(thread, include_bytes!("strain_filter.ps.dxbc"))?, film: None, ready: false })
            } else {
                None
            },
            site: None,
            current: None,
        })
    }

    pub(super) fn is_of(&self, demo: Demo) -> bool {
        demo == self.demo
    }

    pub(super) fn own(&mut self, shown: &Shown, now: f32) -> Own {
        let site = (shown.centre, shown.radius);
        if self.site != Some(site) {
            self.site = Some(site);
            self.current = None;
            if let Process::React(flow) = &mut self.process {
                flow.history = None;
                flow.ticks = 0;
            }
        }
        // Pace sources in simulated time. With at most four ticks on a
        // slow frame, a brief excitation can otherwise be skipped entirely.
        let seconds = if let Process::React(flow) = &mut self.process {
            if flow.history.is_some_and(|h| !(0.0..0.5).contains(&(now - h.time))) {
                flow.ticks = 0;
            }
            flow.ticks as f32 / flow.rate
        } else {
            0.0
        };
        own(&[[u8::from(self.demo == Demo::Wick) as f32, u8::from(self.demo == Demo::Rill) as f32, seconds, 0.0]])
    }

    fn advance(&mut self, ctx: &Context<'_>, stage: &Stage<'_>, paint: &Painting<'_>, now: f32) {
        if let Some(analyser) = &mut self.analyser {
            analyser.ready = false;
        }
        if self.current.is_none() && let Some(spectrum) = &self.spectrum {
            let rgba: &[u8; 320 * 16 * 4] = include_bytes!("dew.rgba");
            spectrum.fill(ctx, rgba.as_chunks::<4>().0);
        }
        let old = self.current.map_or_else(View::empty, |i| self.skin[i].view());
        let next = self.current.map_or(0, |i| 1 - i);
        let [a, b, c, d, e, f] = demo_lamp::maps(ctx);
        let read = [old, View::empty(), a, b, c, d, e, f];
        crate::baked_ao::materials(ctx, |labels| {
            paint.on_surfaces(&self.measure, Onto::Layer(&self.skin[next]), &read, stage, ctx, labels);
        });
        self.current = Some(next);
        let skin = self.skin[next].view();
        match &mut self.process {
            Process::Lines(_) => {}
            Process::React(flow) => flow.advance(paint, skin, now),
            Process::Press { locate, points, .. } => paint.draw(locate, Onto::Layer(points), &[skin]),
        }
    }

    pub(super) fn draw(&mut self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, moment: Moment, time: f32) -> Option<()> {
        if let Moment::Drawn = moment {
            return Some(());
        }
        let paint = Painting::of_light(ctx, card, stage, moment)?;
        if let Moment::Lit = moment {
            self.advance(ctx, stage, &paint, time);
        }
        let Some(front) = self.current else { return Some(()) };
        let (field, detail) = match &mut self.process {
            Process::Lines(brush) => (brush.field(ctx, stage, &paint, moment)?, None),
            Process::React(flow) => {
                let Some(history) = flow.history else { return Some(()) };
                (flow.states[history.front].view(), None)
            }
            Process::Press { points, edges, .. } => (points.view(), Some(edges.field(ctx, stage, &paint, moment)?)),
        };
        let skin = self.skin[front].view();
        let extra = if let Some(stress) = detail {
            stress
        } else if let Some(bounce) = &self.bounce {
            if let Moment::Lit = moment {
                bounce.gather(&paint, skin, field);
            }
            bounce.irradiance.view()
        } else {
            self.spectrum.as_ref().map_or_else(View::empty, Layer::view)
        };
        let layers = [skin, field, extra];
        if matches!(moment, Moment::Glass(_)) && let Some(analyser) = &mut self.analyser {
            let film = analyser.prepare(ctx.thread(), paint.size())?;
            paint.on_surfaces(&self.surface, Onto::Layer(film), &layers, stage, ctx, [None, None]);
        } else {
            super::illuminate(ctx, stage, &paint, &self.surface, &layers);
        }
        paint.show();
        Some(())
    }

    pub(super) fn transmit(&mut self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, moment: Moment, panes: View<'_>) -> Option<()> {
        let Some(analyser) = &mut self.analyser else { return Some(()) };
        if !core::mem::take(&mut analyser.ready) {
            return Some(());
        }
        let film = analyser.film.as_ref()?;
        let paint = Painting::of_light(ctx, card, stage, moment)?;
        if film.size() != paint.size() {
            return Some(());
        }
        paint.draw(&analyser.apply, Onto::Picture, &[film.view(), panes]);
        paint.show();
        Some(())
    }
}
