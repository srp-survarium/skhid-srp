//! Both simulations run on the render thread, entirely in texture space. One update for the
//! opaque scene, however many panes of glass follow it. No step reads what it draws.

use super::orbit::Orbit;
use super::{Demo, Own, Shown, own};
use crate::vostok::demo_zone::{Card, Layer, Moment, Onto, Painting, Program, Seen, Stage};
use crate::vostok::{Context, Thread, demo_lamp};

/// lattice.h packs SIDE slices into an atlas. The half-float wake can forget a little energy,
/// but rounding a grain's mass down every step would empty the room within minutes.
const SIDE: u32 = 40;
const SIZE: [u32; 2] = [SIDE * SIDE, SIDE];
const FLOAT4: u32 = 2;
const HALF4: u32 = 10;
const HALF2: u32 = 34;

enum Model {
    Deficit(Orbit),
    Pressure,
}

impl Model {
    const fn hz(&self) -> f32 {
        match self {
            Self::Deficit(_) => 48.0, // orbit_step.ps integrates the phosphor at this rate.
            Self::Pressure => 96.0,
        }
    }
}

#[derive(Clone, Copy)]
struct History {
    front: usize,
    time: f32,
    fraction: f32,
}

impl History {
    /// Discard the previous field after a clock jump, bound the catch-up after a stall,
    /// and keep fractional time on frames shorter than a simulation tick.
    fn steps(history: Option<Self>, now: f32, hz: f32) -> (Option<usize>, usize, f32) {
        let last = history.filter(|h| (0.0..0.5).contains(&(now - h.time)));
        let elapsed = last.map_or(1.0, |h| h.fraction + hz * (now - h.time));
        let ticks = elapsed as usize;
        (last.map(|h| h.front), ticks.min(4), elapsed - ticks as f32)
    }
}

pub(super) struct Lattice {
    model: Model,
    fill: Program,
    scatter: Program,
    surface: Program,
    feed: Layer,
    grid: [Layer; 2],
    site: Option<([f32; 3], f32)>,
    history: Option<History>,
}

impl Lattice {
    pub(super) fn orbit(thread: &Thread) -> Option<Self> {
        Self::make(thread, Model::Deficit(Orbit::make(thread)?))
    }

    pub(super) fn chladni(thread: &Thread) -> Option<Self> {
        Self::make(thread, Model::Pressure)
    }

    fn make(thread: &Thread, model: Model) -> Option<Self> {
        let (fill, scatter, surface, input, state) = match model {
            Model::Deficit(_) => (
                &include_bytes!("orbit_feed.ps.dxbc")[..],
                &include_bytes!("orbit_step.ps.dxbc")[..],
                &include_bytes!("orbit.ps.dxbc")[..],
                HALF4,
                HALF4,
            ),
            Model::Pressure => (
                &include_bytes!("chladni_room.ps.dxbc")[..],
                &include_bytes!("chladni_step.ps.dxbc")[..],
                &include_bytes!("chladni.ps.dxbc")[..],
                HALF2,
                FLOAT4,
            ),
        };
        Some(Self {
            model,
            fill: Program::make(thread, fill)?,
            scatter: Program::make(thread, scatter)?,
            surface: Program::make(thread, surface)?,
            feed: Layer::make(thread, SIZE, input)?,
            grid: [Layer::make(thread, SIZE, state)?, Layer::make(thread, SIZE, state)?],
            site: None,
            history: None,
        })
    }

    pub(super) fn is_of(&self, demo: Demo) -> bool {
        matches!((&self.model, demo), (Model::Pressure, Demo::Chladni) | (Model::Deficit(_), Demo::Orbit))
    }

    pub(super) fn own(&mut self, shown: &Shown, seen: &Seen) -> Own {
        let site = (shown.centre, shown.radius);
        if self.site != Some(site) {
            self.site = Some(site);
            self.history = None;
        }
        match &mut self.model {
            Model::Deficit(orbit) => orbit.own(shown, seen),
            Model::Pressure => own(&[]),
        }
    }

    fn transfer(&mut self, ctx: &Context<'_>, stage: &Stage<'_>, painting: &Painting<'_>, now: f32) {
        let (mut current, ticks, fraction) = History::steps(self.history, now, self.model.hz());
        if ticks > 0 {
            let [normal, paint] = stage.surfaces(ctx);
            let [a, b, c, d, e, f] = demo_lamp::maps(ctx);
            painting.draw(&self.fill, Onto::Layer(&self.feed), &[normal, paint, a, b, c, d, e, f]);
            for _ in 0..ticks {
                let next = current.map_or(0, |old| 1 - old);
                let target = Onto::Layer(&self.grid[next]);
                // A new wake starts with the feed itself. For the wave equation, unbound t3
                // reads zero and chladni_step seeds the driver, pressure and uniform dust.
                let before = current.map(|i| &self.grid[i]).or_else(|| matches!(self.model, Model::Deficit(_)).then_some(&self.feed));
                match before {
                    Some(layer) => painting.draw(&self.scatter, target, &[self.feed.view(), layer.view()]),
                    None => painting.draw(&self.scatter, target, &[self.feed.view()]),
                }
                current = Some(next);
            }
        }
        self.history = current.map(|front| History { front, time: now, fraction });
    }

    pub(super) fn draw(&mut self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, moment: Moment, time: f32) -> Option<()> {
        if matches!((&self.model, moment), (Model::Pressure, Moment::Drawn)) {
            return Some(());
        }
        let painting = Painting::of_light(ctx, card, stage, moment)?;
        if let Moment::Lit = moment {
            self.transfer(ctx, stage, &painting, time);
        }
        let Some(history) = &self.history else { return Some(()) };
        let field = self.grid[history.front].view();
        match moment {
            Moment::Lit | Moment::Glass(_) => {
                let [normal, paint] = stage.surfaces(ctx);
                painting.draw(&self.surface, Onto::Picture, &[field, normal, paint]);
            }
            Moment::Drawn => {
                if let Model::Deficit(orbit) = &mut self.model {
                    orbit.air(&painting, field);
                }
            }
        }
        painting.show();
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_old_field_on_a_cut_and_no_burst_after_a_stall() {
        let last = Some(History { front: 1, time: 1.0, fraction: 0.25 });
        for previous in [None, last] {
            for now in [0.0, 1.5, 65.0] {
                assert_eq!(History::steps(previous, now, 48.0), (None, 1, 0.0));
            }
        }
        assert_eq!(History::steps(last, 1.0, 96.0), (Some(1), 0, 0.25));
        assert_eq!(History::steps(last, 1.125, 96.0), (Some(1), 4, 0.25));
    }

    #[test]
    fn a_second_costs_the_same_number_of_ticks_at_different_frame_rates() {
        for hz in [48, 96] {
            for fps in [30, 60, 75, 120, 144, 240] {
                let mut last = History { front: 0, time: 0.0, fraction: 0.5 };
                let mut total = 0;
                for i in 1..=fps {
                    let time = i as f32 / fps as f32;
                    let (_, ticks, fraction) = History::steps(Some(last), time, hz as f32);
                    total += ticks;
                    last = History { front: (last.front + ticks) % 2, time, fraction };
                }
                assert_eq!(total, hz);
                assert!((last.fraction - 0.5).abs() < 0.001);
            }
        }
    }
}
