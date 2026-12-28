//! `srp_demo fog` (#5079) on the card: the flow ([`fog`]) told to the programs, and what they draw for each other: the
//! fog's light into the frame's own, and the fog itself over the lit scene (sm_4_0/demo/fog_*.ps).

use super::fog;
use crate::vostok::demo_zone::{self as frame, Card, Layer, Onto, Painting, Part, Program, Stage, Texel};
use crate::vostok::{Context, Lock, Thread};

/// The stages after which it draws: the lamps' and the fog volumes'.
const LAMPS: usize = 7;
const DRAWN: usize = 21;

/// The side of the noise's texture, which repeats.
const NOISE: usize = 128;
/// The texels of the drawn shape in a cell's side.
const FINER: usize = 4;
/// DXGI_FORMAT_R16G16B16A16_FLOAT.
const HALF_FLOATS: u32 = 10;
/// The eye over a standing body's feet, metres.
const EYE: f32 = 1.65;

static FLOW: Lock<fog::Fog> = Lock::new(fog::Fog::NONE);
static TEXELS: Lock<fog::Texels> = Lock::new(fog::Texels::EMPTY);
/// The feet of the players, as the game's thread last saw them.
static BODIES: Lock<fog::Bodies> = Lock::new([None; fog::BODIES]);

pub(super) struct Fog {
    /// The flow's cells: the floors, which stay, and the frame's fog.
    floor: Layer,
    state: Layer,
    speed: Layer,
    marks: Layer,
    noise: Layer,
    /// The fog's floor and top on each storey, finer than the cells; its brightness, and what falls.
    shape: Layer,
    glow: Layer,
    /// The fog as it is seen, at half the frame's size: made for the first frame of a size.
    air: Option<Layer>,
    shape_program: Program,
    glow_program: Program,
    light_program: Program,
    air_program: Program,
    over_program: Program,
}

/// The part of the frame just done that it draws into, by the slot of the stage.
pub(super) fn part(slot: usize) -> Option<Part> {
    match slot {
        LAMPS => Some(Part::Light),
        DRAWN => Some(Part::Scene),
        _ => None,
    }
}

/// `game_world.after_move`, on the game's thread: where the players are.
pub(super) fn on_moved(ctx: &Context<'_>) {
    let bodies = frame::feet(ctx);
    BODIES.with(ctx.thread(), |kept| *kept = bodies);
}

impl Fog {
    pub(super) fn make(thread: &Thread) -> Option<Fog> {
        let cells = |format| Layer::make(thread, [fog::COLUMNS as u32, fog::ROWS as u32], format);
        let finer = |by: usize| Layer::make(thread, [(fog::COLUMNS * by) as u32, (fog::ROWS * by) as u32], HALF_FLOATS);
        let program = |code| Program::make(thread, code);
        FLOW.with(thread, fog::Fog::begin);
        Some(Fog {
            floor: cells(<[u16; 4]>::FORMAT)?,
            state: cells(<[u16; 4]>::FORMAT)?,
            speed: cells(<[i8; 4]>::FORMAT)?,
            marks: cells(<[u8; 4]>::FORMAT)?,
            noise: Layer::make(thread, [NOISE as u32; 2], <[u8; 4]>::FORMAT)?,
            shape: finer(FINER)?,
            glow: finer(FINER)?,
            air: None,
            shape_program: program(include_bytes!("fog_shape.ps.dxbc"))?,
            glow_program: program(include_bytes!("fog_glow.ps.dxbc"))?,
            light_program: program(include_bytes!("fog_light.ps.dxbc"))?,
            air_program: program(include_bytes!("fog_air.ps.dxbc"))?,
            over_program: program(include_bytes!("fog_over.ps.dxbc"))?,
        })
    }

    /// Its programs' `demo_own()`: where the cells begin, and their side.
    pub(super) fn own(&self) -> [f32; 4] {
        [fog::CORNER[0], fog::CORNER[1], fog::CORNER[2], fog::CELL]
    }

    /// `seconds` of flow, and the cells on the card. `eye`: who looks pushes the fog aside too.
    pub(super) fn flow(&self, ctx: &Context<'_>, seconds: f32, eye: [f32; 3], first: bool) {
        let thread = ctx.thread();
        let mut bodies = BODIES.with(thread, |bodies| *bodies);
        bodies[fog::BODIES - 1] = Some([eye[0], eye[1] - EYE, eye[2]]);
        TEXELS.with(thread, |texels| {
            if first {
                fog::floor_texels(&mut texels.state);
                self.floor.fill(ctx, &texels.state);
                fog::noise_texels(&mut texels.marks, NOISE);
                self.noise.fill(ctx, &texels.marks[..NOISE * NOISE]);
            }
            FLOW.with(thread, |flow| {
                flow.pass(seconds, &bodies);
                flow.texels(texels);
            });
            self.state.fill(ctx, &texels.state);
            self.speed.fill(ctx, &texels.speed);
            self.marks.fill(ctx, &texels.marks);
        });
    }

    /// The draws of a part of the frame just done: with the light the shape too, which both read.
    pub(super) fn draw(&mut self, ctx: &Context<'_>, card: &mut Card, stage: &Stage<'_>, part: Part) -> Option<()> {
        let painting = Painting::within(ctx, card, stage, part)?;
        let half = painting.size().map(|side| side.div_ceil(2));
        if part == Part::Scene && self.air.as_ref().is_none_or(|air| air.size() != half) {
            self.air = Some(Layer::make(ctx.thread(), half, HALF_FLOATS)?);
        }
        let Fog { floor, state, speed, marks, noise, shape, glow, air, .. } = self;
        match part {
            Part::Light => {
                let cells = [floor.view(), state.view(), speed.view(), marks.view(), noise.view()];
                painting.draw(&self.shape_program, Onto::Layer(shape), &cells);
                painting.draw(&self.glow_program, Onto::Layer(glow), &cells);
                painting.draw(&self.light_program, Onto::Picture, &[floor.view(), state.view(), shape.view()]);
            }
            Part::Scene => {
                let air = air.as_ref()?;
                painting.draw(&self.air_program, Onto::Layer(air), &[shape.view(), glow.view(), noise.view()]);
                painting.draw(&self.over_program, Onto::Picture, &[air.view()]);
            }
        }
        painting.show();
        Some(())
    }
}
