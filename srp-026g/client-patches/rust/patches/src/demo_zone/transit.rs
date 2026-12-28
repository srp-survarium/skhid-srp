//! A camera with a narrow time gate. The source and its first reflections light the
//! surfaces at different instants according to path length. The air is drawn last.

use crate::vostok::demo_zone::{Card, Layer, Moment, Onto, Painting, Program, Stage};
use crate::vostok::{Context, Thread, demo_lamp};

/// transit.h RETURNS, two RGBA16F texels per point on the reflecting surfaces.
const RETURNS: u32 = 32;
const HALF4: u32 = 10;

pub(super) struct Transit {
    locate: Program,
    expose: Program,
    scatter: Program,
    sources: Layer,
}

impl Transit {
    pub(super) fn make(thread: &Thread) -> Option<Self> {
        Some(Self {
            locate: Program::make(thread, include_bytes!("transit_sources.ps.dxbc"))?,
            expose: Program::make(thread, include_bytes!("transit.ps.dxbc"))?,
            scatter: Program::make(thread, include_bytes!("transit_air.ps.dxbc"))?,
            sources: Layer::make(thread, [RETURNS, 2], HALF4)?,
        })
    }

    pub(super) fn draw(&self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, moment: Moment) -> Option<()> {
        let [normal, paint] = stage.surfaces(ctx);
        let [a, b, c, d, e, f] = demo_lamp::maps(ctx);
        let painting = Painting::of_light(ctx, card, stage, moment)?;
        let program = match moment {
            Moment::Lit | Moment::Glass(_) => {
                painting.draw(&self.locate, Onto::Layer(&self.sources), &[normal, paint, a, b, c, d, e, f]);
                &self.expose
            }
            Moment::Drawn => &self.scatter,
        };
        painting.draw(program, Onto::Picture, &[normal, self.sources.view(), a, b, c, d, e, f]);
        painting.show();
        Some(())
    }
}
