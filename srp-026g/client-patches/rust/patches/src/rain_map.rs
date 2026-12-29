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
//! skips its clear and its draw. The matrix a draw returns takes the
//! camera's view space to the map, so a frame that keeps the map makes its
//! own from the map's place in the world ([`Place`]) and its camera. Pack
//! `rain-map` gives the programs' taps the same half metre they had. With `SKHID_RAIN_MAP_LOG=on` (read once)
//! each draw of the map is a line of the patches' log.

#![forbid(unsafe_code)]

use crate::motion_data::{inverse, product, wide, Wide};
use crate::vostok::rain_map::{self as engine, Asked, Finished, MapId, Stills};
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

/// Where a drawn map is: world space to its texture space and depth (row
/// vectors), the same for every camera.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place(Wide);

impl Place {
    /// A draw's matrix is its camera's view-to-world times this.
    fn of(finished: &Finished) -> Place {
        let world_to_view = inverse(&wide(&finished.camera)).expect("a camera's view has an inverse");
        Place(product(&world_to_view, &wide(&finished.matrix)))
    }

    /// What a draw would return for `camera` (its view space to world).
    fn seen_from(&self, camera: &[f32; 16]) -> [f32; 16] {
        let matrix = product(&wide(camera), &self.0);
        core::array::from_fn(|at| matrix[at] as f32)
    }
}

/// The stage's map.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Map {
    /// Not drawn by this patch yet: each frame's start clears its depth.
    Fresh,
    /// A draw of it is under way.
    Drawing(Drawn),
    Kept(Drawn, Place),
}

/// What happens to the map.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// A frame comes to its draw, which would be of this.
    Asked(Drawn),
    /// A draw ends.
    Finished(Place),
}

/// What the frame does at the event.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Keep(Place),
    /// Drawn anew; `cleared`: the frame's start cleared it.
    Draw { cleared: bool },
    Nothing,
}

/// The map's one transition.
fn step(map: Map, event: Event) -> (Map, Action) {
    match (map, event) {
        (Map::Kept(drawn, place), Event::Asked(asked)) if drawn == asked => (map, Action::Keep(place)),
        (Map::Fresh, Event::Asked(asked)) => (Map::Drawing(asked), Action::Draw { cleared: true }),
        (Map::Drawing(_) | Map::Kept(..), Event::Asked(asked)) => (Map::Drawing(asked), Action::Draw { cleared: false }),
        (Map::Drawing(drawn), Event::Finished(place)) => (Map::Kept(drawn, place), Action::Nothing),
        // a draw this patch did not ask for: the map as the game drew it, not kept
        (Map::Fresh | Map::Kept(..), Event::Finished(_)) => (Map::Fresh, Action::Nothing),
    }
}

/// The stage's map, the render thread's.
static MAP: Lock<Map> = Lock::new(Map::Fresh);

/// `glass_layer.rain_map`: the frame's draw of the map, or none.
pub fn on_map(ctx: &mut Context<'_>) -> Flow<RainMapOnMapExit> {
    let Some(asked) = engine::asked(ctx) else { return Flow::Continue };
    let action = MAP.with(ctx.thread(), |map| {
        let (next, action) = step(*map, Event::Asked(Drawn::of(&asked)));
        *map = next;
        action
    });
    if matches!(action, Action::Draw { .. }) && log_on(ctx.thread()) {
        let [x, y, z] = Cell::of(asked.eye).middle().map(|metres| metres as i32);
        let sign = |metres: i32| Text(if metres < 0 { "-" } else { "" });
        line(&[
            Text("rain map: drawn, its middle at "), sign(x), Dec(x.unsigned_abs()), Text(" "), sign(y), Dec(y.unsigned_abs()), Text(" "),
            sign(z), Dec(z.unsigned_abs()), Text(" m, still models "), Dec(asked.stills.count()),
        ]);
    }
    match action {
        Action::Keep(place) => {
            engine::keep(ctx, place.seen_from(&engine::camera(ctx)));
            Flow::Exit(RainMapOnMapExit::Kept)
        }
        Action::Draw { cleared: false } => {
            engine::clear(ctx);
            Flow::Continue
        }
        Action::Draw { cleared: true } | Action::Nothing => Flow::Continue,
    }
}

/// `rain_map.drawn`: the map's place, from the draw's own matrix.
pub fn on_drawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let place = Place::of(&engine::finished(ctx));
    MAP.with(ctx.thread(), |map| *map = step(*map, Event::Finished(place)).0);
    Flow::Continue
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
    let Map::Drawing(drawn) = MAP.with(ctx.thread(), |map| *map) else {
        panic!("the rain map's cell is chosen before its draw");
    };
    engine::put_at(ctx, drawn.cell.middle());
    Flow::Continue
}

/// `rain_map.clear`: a kept map keeps its depth.
pub fn on_clear(ctx: &mut Context<'_>) -> Flow<RainMapOnClearExit> {
    match MAP.with(ctx.thread(), |map| *map) {
        Map::Fresh => Flow::Continue,
        Map::Drawing(_) | Map::Kept(..) => Flow::Exit(RainMapOnClearExit::Kept),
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
        let place = Place(core::array::from_fn(|at| at as f64));
        // not drawn yet: the frame's start cleared it
        assert_eq!(step(Map::Fresh, Event::Asked(drawn(here, 7))), (Map::Drawing(drawn(here, 7)), Action::Draw { cleared: true }));
        assert_eq!(step(Map::Drawing(drawn(here, 7)), Event::Finished(place)), (Map::Kept(drawn(here, 7), place), Action::Nothing));
        let kept = Map::Kept(drawn(here, 7), place);
        assert_eq!(step(kept, Event::Asked(drawn(here, 7))), (kept, Action::Keep(place)));
        // a still model added or moved, or another cell: drawn anew over a map whose clear was skipped
        assert_eq!(step(kept, Event::Asked(drawn(here, 8))), (Map::Drawing(drawn(here, 8)), Action::Draw { cleared: false }));
        let there = Cell::of([300.0, 7.4, -42.2]);
        assert_eq!(step(kept, Event::Asked(drawn(there, 7))), (Map::Drawing(drawn(there, 7)), Action::Draw { cleared: false }));
    }

    /// A kept map's matrix follows the camera: the owner's School in rain,
    /// 2026-12-29, where a kept map's shelter turned with the view.
    #[test]
    fn a_kept_map_is_seen_from_the_frames_camera() {
        // a camera at (10, 2, -5) turned a quarter about y, and one at (-30, 2, 40) unturned
        let turned = [0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 10.0, 2.0, -5.0, 1.0];
        let unturned = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -30.0, 2.0, 40.0, 1.0];
        // world to a top-down map of 1024 m around (0, 64, 0): u from x, v from z, depth from height
        let world_to_map = [1.0 / 1024.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0 / 381.0, 0.0, 0.0, -1.0 / 1024.0, 0.0, 0.0, 0.5, 0.5, 164.0 / 381.0, 1.0];
        let returned = |camera: &[f32; 16]| -> [f32; 16] {
            let matrix = product(&wide(camera), &wide(&world_to_map));
            core::array::from_fn(|at| matrix[at] as f32)
        };
        let place = Place::of(&Finished { camera: turned, matrix: returned(&turned) });
        for camera in [turned, unturned] {
            let (seen, wanted) = (place.seen_from(&camera), returned(&camera));
            for at in 0..16 {
                assert!((seen[at] - wanted[at]).abs() < 1e-5, "{at}: {} for {}", seen[at], wanted[at]);
            }
        }
        assert_ne!(returned(&turned), returned(&unturned));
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
