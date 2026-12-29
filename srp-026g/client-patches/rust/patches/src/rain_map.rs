//! Patch 531: the rain shadow map covers what a player can see and stays
//! where it is (renderer-026g.md, "The rain shadow map").
//!
//! The game draws a top-down depth map each frame that says what is under a
//! roof: 128 texels over 128 m, its middle 16 m ahead of the camera, moved in
//! steps of 4 m. Every program that reads it takes a place outside it as
//! rained on. A sheltered wall 76 to 80 m ahead was therefore darker or paler
//! by where the map's edge had last stepped to (the owner, London (v0.42) in
//! rain, 2026-12-29: "lighting switching at a distance", "on the very far
//! wall"). The draw also left out every caster the camera's occlusion called
//! hidden or that was small on the camera's screen.
//!
//! Now the map is 1024 texels over 1024 m (rain_map_026g.asm), a metre a
//! texel as before, with the game's depth; its middle stands on a grid of
//! [`GRID`] m, so everything within 256 m of the eye is always inside; and it
//! takes every caster. A map drawn is kept ([`step`]) until the scene, the
//! grid cell or the scene's still models are others: a frame that keeps it
//! skips its clear and its draw. Pack `rain-map` gives the programs' taps
//! the same half metre they had. With `SKHID_RAIN_MAP_LOG=on` (read once)
//! each draw of the map is a line of the patches' log.

#![forbid(unsafe_code)]

use crate::vostok::rain_map::{self as engine, Asked, MapId, Stills};
use crate::vostok::render_stage::RenderSceneId;
use crate::vostok::log::{line, Piece::*};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, RainMapOnClearExit, RainMapOnMapExit, Thread};

/// The grid the map's middle stands on, m: half the map's side.
const GRID: f32 = 512.0;
/// The grid's step in height, m. The map's eye is 100 m over its middle, and
/// the middle is the first step at or over the camera's eye: the map holds
/// at least what the game's held over the camera.
const HEIGHT: f32 = 64.0;

/// A cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    x: i32,
    y: i32,
    z: i32,
}

impl Cell {
    fn of(eye: [f32; 3]) -> Cell {
        let nearest = |value: f32| (value / GRID + if value < 0.0 { -0.5 } else { 0.5 }) as i32;
        let up = |value: f32| {
            let steps = (value / HEIGHT) as i32;
            if (steps as f32) * HEIGHT < value { steps + 1 } else { steps }
        };
        Cell { x: nearest(eye[0]), y: up(eye[1]), z: nearest(eye[2]) }
    }

    fn middle(self) -> [f32; 3] {
        [self.x as f32 * GRID, self.y as f32 * HEIGHT, self.z as f32 * GRID]
    }
}

/// What a drawn map is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drawn {
    scene: RenderSceneId,
    map: MapId,
    cell: Cell,
    stills: Stills,
}

impl Drawn {
    fn of(asked: &Asked) -> Drawn {
        Drawn { scene: asked.scene, map: asked.map, cell: Cell::of(asked.eye), stills: asked.stills }
    }
}

/// What a frame does with the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Keep,
    /// Drawn anew; `cleared`: the frame's start cleared it (none was kept).
    Draw { cleared: bool },
}

/// The map's one transition: a frame asks for `asked` while `kept` is there.
fn step(kept: Option<Drawn>, asked: Drawn) -> (Option<Drawn>, Action) {
    let action = match kept {
        Some(drawn) if drawn == asked => Action::Keep,
        Some(_) => Action::Draw { cleared: false },
        None => Action::Draw { cleared: true },
    };
    (Some(asked), action)
}

/// The map kept, the render thread's.
static KEPT: Lock<Option<Drawn>> = Lock::new(None);

/// `glass_layer.rain_map`: the frame's draw of the map, or none.
pub fn on_map(ctx: &mut Context<'_>) -> Flow<RainMapOnMapExit> {
    let Some(asked) = engine::asked(ctx) else { return Flow::Continue };
    let action = KEPT.with(ctx.thread(), |kept| {
        let (next, action) = step(*kept, Drawn::of(&asked));
        *kept = next;
        action
    });
    if action != Action::Keep && log_on(ctx.thread()) {
        let [x, y, z] = Cell::of(asked.eye).middle().map(|metres| metres as i32);
        let sign = |metres: i32| Text(if metres < 0 { "-" } else { "" });
        line(&[
            Text("rain map: drawn, its middle at "), sign(x), Dec(x.unsigned_abs()), Text(" "), sign(y), Dec(y.unsigned_abs()), Text(" "),
            sign(z), Dec(z.unsigned_abs()), Text(" m, still models "), Dec(asked.stills.count()),
        ]);
    }
    match action {
        Action::Keep => {
            engine::keep(ctx);
            Flow::Exit(RainMapOnMapExit::Kept)
        }
        Action::Draw { cleared: false } => {
            engine::clear(ctx);
            Flow::Continue
        }
        Action::Draw { cleared: true } => Flow::Continue,
    }
}

/// SKHID_RAIN_MAP_LOG as the game was started with it, read at the first draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    Unread,
    Off,
    On,
}

static LOG: GameCell<Switch> = GameCell::new(Switch::Unread);

fn log_on(thread: &Thread) -> bool {
    let switch = match LOG.get(thread) {
        Switch::Unread => {
            let mut room = [0u8; 8];
            let len = crate::vostok::renderer::get_environment(thread, c"SKHID_RAIN_MAP_LOG", &mut room);
            let value = room.get(..len).unwrap_or(&[]);
            let read = if value.eq_ignore_ascii_case(b"on") || value == b"1" { Switch::On } else { Switch::Off };
            LOG.set(thread, read);
            read
        }
        known => known,
    };
    switch == Switch::On
}

/// `rain_map.inputs`: the map's place is its cell's middle.
pub fn on_inputs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let drawn = KEPT.with(ctx.thread(), |kept| *kept).expect("the rain map's cell is chosen before its draw");
    engine::put_at(ctx, drawn.cell.middle());
    Flow::Continue
}

/// `rain_map.clear`: a kept map keeps its depth.
pub fn on_clear(ctx: &mut Context<'_>) -> Flow<RainMapOnClearExit> {
    match KEPT.with(ctx.thread(), |kept| *kept) {
        Some(_) => Flow::Exit(RainMapOnClearExit::Kept),
        None => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_kept_while_what_it_is_of_stays() {
        let drawn = |cell: Cell, stills: u64| Drawn {
            scene: RenderSceneId::test(0x1000),
            map: MapId::test(0x2000),
            cell,
            stills: Stills::test(1835, stills),
        };
        let here = Cell::of([27.7, 7.4, -42.2]);
        // nothing kept: the frame's start cleared it
        assert_eq!(step(None, drawn(here, 7)), (Some(drawn(here, 7)), Action::Draw { cleared: true }));
        assert_eq!(step(Some(drawn(here, 7)), drawn(here, 7)), (Some(drawn(here, 7)), Action::Keep));
        // a still model added or moved, or another cell: drawn anew over a map whose clear was skipped
        assert_eq!(step(Some(drawn(here, 7)), drawn(here, 8)), (Some(drawn(here, 8)), Action::Draw { cleared: false }));
        let there = Cell::of([300.0, 7.4, -42.2]);
        assert_eq!(step(Some(drawn(here, 7)), drawn(there, 7)), (Some(drawn(there, 7)), Action::Draw { cleared: false }));
    }

    #[test]
    fn a_cell_holds_everything_within_256_m_of_the_eye() {
        assert_eq!(Cell::of([27.7, 7.4, -42.2]), Cell { x: 0, y: 1, z: 0 });
        assert_eq!(Cell::of([27.7, 7.4, -42.2]).middle(), [0.0, 64.0, 0.0]);
        assert_eq!(Cell::of([255.9, 64.0, -255.9]), Cell { x: 0, y: 1, z: 0 });
        assert_eq!(Cell::of([256.1, 64.1, -256.1]), Cell { x: 1, y: 2, z: -1 });
        assert_eq!(Cell::of([-700.0, -10.0, 0.0]), Cell { x: -1, y: 0, z: 0 });
    }
}
