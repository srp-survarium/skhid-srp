//! `srp_demo dark` (#5077): a lamp in the zone's middle that takes light away. Its shadow maps, what the spot sees, are
//! the engine's own of a black lamp in the scene (vostok/demo_lamp.rs). sm_4_0/demo/dark.ps takes the light on the lit
//! surfaces and on the see-through glass, dark_air.ps darkens the air in its middle.

use crate::vostok::demo_zone::{Card, Moment, Onto, Painting, Program, Stage};
use crate::vostok::{Context, Thread, demo_lamp};

/// The stages after which it draws: the composition, with every light summed on the opaque surfaces and no fog over them
/// yet, and the fog volumes', the last but the first person's optics and the post-process.
const COMPOSED: usize = 11;
const DRAWN: usize = 21;

pub(super) struct Dark {
    lit: Program,
    air: Program,
}

/// When in the frame it draws, by the slot of the stage just done; the glass is the glass layer's to tell.
pub(super) fn moment(slot: usize) -> Option<Moment> {
    match slot {
        COMPOSED => Some(Moment::Lit),
        DRAWN => Some(Moment::Drawn),
        _ => None,
    }
}

impl Dark {
    pub(super) fn make(thread: &Thread) -> Option<Dark> {
        Some(Dark {
            lit: Program::make(thread, include_bytes!("dark.ps.dxbc"))?,
            air: Program::make(thread, include_bytes!("dark_air.ps.dxbc"))?,
        })
    }

    pub(super) fn draw(&self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, moment: Moment) -> Option<()> {
        let program = match moment {
            Moment::Lit | Moment::Glass(_) => &self.lit,
            Moment::Drawn => &self.air,
        };
        let ([normal, colour], [right, left, up, down, front, back]) = (stage.surfaces(ctx), demo_lamp::maps(ctx));
        let painting = Painting::of_light(ctx, card, stage, moment)?;
        painting.draw(program, Onto::Picture, &[normal, colour, right, left, up, down, front, back]);
        painting.show();
        Some(())
    }
}
