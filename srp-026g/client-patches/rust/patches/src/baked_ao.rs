//! Patch 446: a map's large-scale ambient occlusion comes from its geometry, baked into a grid, the same from
//! every view (docs/notes/baked-ao.md; #4567).
//!
//! `ao-bake` writes a grid for a map's project from its static render models: how open each quarter-metre cell is
//! (`baked_ao/<level>/<weather>_<mode>.aogrid` in the game data, the `ao-grid` crate). When a match's project is
//! inserted its grid is asked of the resources; when its bytes come, the render thread makes a 3D texture of them
//! over a few frames. From then on the pass that multiplies the ambient diffuse by the occlusion
//! (`ambient.occlusion_applied`) reads the grid at each pixel's place in the world, and the screen-space occlusion
//! stage takes the way it takes with the occlusion switched off (`ssao.enabled`): its targets cleared to "open",
//! no program of it drawn. While a grid shades a scene, no occlusion comes from the screen: what a surface gets
//! is the same from every view (the owner, 2026-12-22: "I would expect on to be only").
//!
//! A map with no grid file, a file this build does not read, or the switch off: the pass's constants are zero,
//! its program returns exactly the screen-space value, and the screen-space stage runs as it did.
//!
//! The console's `srp_baked_ao` says what the loaded map has; `srp_baked_ao off` and `srp_baked_ao on` switch
//! between the screen-space occlusion and the grid from the next frame; `srp_baked_ao strength 1.5` sets how
//! dark the grid's shade is (the exponent of its value; [`STRENGTH`] until told otherwise).

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::baked_ao::{self as stage, Fill, Filled, GridFile, Refused, Textures};
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Line};
use crate::vostok::log::{self, Piece};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::RenderSceneId;
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::world::loaded_map;
use crate::vostok::{Context, Flag, Flow, Lock, NoExit, OrigCcDelegateExecute, baked_ao_methods_vtable_handle};

const NAME: &CStr = c"srp_baked_ao";

static COMMAND: Command = Command::new();

/// The exponent of the grid's value: 1 the bake's own share of the ambient light, more is darker.
const STRENGTH: f32 = 1.0;

/// What the player switched the map's occlusion to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    /// The screen-space occlusion, as on a map without a grid.
    Off,
    /// The grid alone.
    On,
}

/// The bytes of layers the render thread sends a frame while a texture fills.
const FRAME_BYTES: usize = 2 << 20;

/// The occlusion target's neutral value on a 0.11 weather's scene, whose programs read 2.5 times the target
/// (`ao_contact`'s clear).
const V011_ENCODE: f32 = 102.0 / 255.0;

/// Which map a grid is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Map {
    project: ProjectId,
    scene: RenderSceneId,
}

/// The loaded map's grid.
enum Grid {
    /// No match's project is in.
    NoMap,
    /// Its file was asked of the resources.
    Asked(Map, Serial),
    /// The game data has no grid for it, or one this build cannot use.
    Without(Map, Why),
    /// Its file's bytes are in; the render thread has yet to make the texture.
    Arrived(Map, GridFile),
    Filling(Map, Fill),
    Ready(Map, Textures),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    NoFile,
    Refused(Refused),
    /// The render device changed under the texture.
    DeviceLost,
}

impl Grid {
    fn map(&self) -> Option<Map> {
        match self {
            Grid::NoMap => None,
            Grid::Asked(map, _) | Grid::Without(map, _) | Grid::Arrived(map, _) | Grid::Filling(map, _) | Grid::Ready(map, _) => Some(*map),
        }
    }
}

struct State {
    grid: Grid,
    /// The next query's serial.
    serial: Serial,
    /// The player's switch (the console's; on until told otherwise).
    switch: Switch,
    /// The exponent of the grid's value.
    strength: f32,
    /// Whether this frame's occlusion stage got as far as its scene's switch: the Ambient occlusion setting is not
    /// Off. Taken by the frame's ambient pass; with the setting Off no grid shades either.
    wanted: bool,
    /// Whether the last frame's ambient pass read the grid: the screen-space programs' radius follows it.
    shaded: bool,
}

static STATE: Lock<State> = Lock::new(State { grid: Grid::NoMap, serial: Serial::FIRST, switch: Switch::On, strength: STRENGTH, wanted: false, shaded: false });

/// `ssao.enabled`, the occlusion stage's test of the scene view's switch (its `je` follows), reached only with the
/// Ambient occlusion setting not Off: the frame's ambient pass may read the grid. While the frame before this one
/// took its occlusion from a grid, the stage goes the way of a scene with the occlusion off, which clears its
/// targets to "open" and draws none of its programs.
pub fn on_occlusion_enabled(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let shaded = STATE.with(ctx.thread(), |state| {
        state.wanted = true;
        state.shaded
    });
    if shaded {
        ctx.set_flag(Flag::Zf, true);
        Flow::Skip
    } else {
        Flow::Continue
    }
}

/// on_configs_loaded's start: the command registered (once).
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    COMMAND.register(ctx.thread(), NAME, baked_ao_methods_vtable_handle());
    Flow::Continue
}

/// `stage_lights.constructed`: the pass's two constants registered.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::register_hosts(ctx);
    Flow::Continue
}

/// `apply_ssao.textures`: the pass's technique 0 gets the depth and the normal too.
pub fn on_textures(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::bind_inputs(ctx, stage::Technique::Plain);
    Flow::Continue
}

/// `apply_ssao.textures_hba`: its technique 1 gets the normal.
pub fn on_textures_hba(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::bind_inputs(ctx, stage::Technique::HeightBased);
    Flow::Continue
}

/// The longest grid path: `resources/baked_ao/` + a map's name + `.aogrid`.
const PATH: usize = 128;

/// `resources/baked_ao/<map>.aogrid` as a C string; none for a name that does not fit.
fn path<'a>(map: &str, room: &'a mut [u8; PATH]) -> Option<&'a CStr> {
    let parts = [&b"resources/baked_ao/"[..], map.as_bytes(), b".aogrid\0"];
    let mut at = 0;
    for part in parts {
        room.get_mut(at..at + part.len())?.copy_from_slice(part);
        at += part.len();
    }
    CStr::from_bytes_until_nul(&room[..at]).ok()
}

/// project.insert: a match's project asks for its grid. (The lobby's scenes are no map: nothing is asked.)
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(loaded) = loaded_map(thread) else { return Flow::Continue };
    let project = ProjectView::at_insert(ctx).expect("project.insert's project");
    let Some(scene) = project.render_scene() else { return Flow::Continue };
    let mut room = [0; PATH];
    let Some(path) = path(loaded.name(), &mut room) else { return Flow::Continue };
    let serial = STATE.with(thread, |state| {
        let serial = state.serial;
        state.serial = serial.next();
        state.grid = Grid::Asked(Map { project: project.id(), scene }, serial);
        serial
    });
    resources::query_data(thread, path, serial, crate::vostok::baked_ao_on_loaded_entry());
    Flow::Continue
}

/// The grid's query came back (on the thread that asked: the game's).
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Data(serial) = results.arrived(tag) else { return };
    let thread = results.thread();
    let file = results.data(tag, |bytes| match bytes {
        Some(bytes) => GridFile::copy_of(bytes).map_err(Why::Refused),
        None => Err(Why::NoFile),
    });
    STATE.with(thread, |state| {
        // A query of a map since gone, or asked again: its bytes are let go.
        let Grid::Asked(map, asked) = state.grid else { return };
        if asked != serial {
            return;
        }
        state.grid = match file {
            Ok(file) => {
                let [[x, y, z], [fx, fy, fz]] = file.layouts().map(|layout| layout.cells());
                log::line(&[
                    Piece::Text("baked_ao: the map's grid file, bytes "), Piece::Dec(file.size() as u32), Piece::Text(", near cells "),
                    Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y), Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "),
                    Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy), Piece::Text(" x "), Piece::Dec(fz),
                ]);
                Grid::Arrived(map, file)
            }
            Err(why) => {
                said_without(why);
                Grid::Without(map, why)
            }
        };
    });
}

fn said_without(why: Why) {
    let text = match why {
        Why::NoFile => "baked_ao: no grid for this map in the game data; its occlusion is the screen's alone",
        Why::Refused(Refused::File(_)) => "baked_ao: the map's grid file is not one this build reads; not used",
        Why::Refused(Refused::Memory) => "baked_ao: no memory for the map's grid; not used",
        Why::Refused(Refused::Device) => "baked_ao: the render device made no 3D texture for the map's grid; not used",
        Why::DeviceLost => "baked_ao: the render device changed; the map's grid is let go",
    };
    log::line(&[Piece::Text(text)]);
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    STATE.with(ctx.thread(), |state| {
        if project.is_some() && state.grid.map().map(|map| map.project) == project {
            state.grid = Grid::NoMap;
        }
    });
}

pub fn on_project_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::removed(ctx));
    Flow::Continue
}

pub fn on_project_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::destroyed(ctx));
    Flow::Continue
}

/// `ambient.occlusion_applied`, each frame on the render thread: a grid whose bytes came is made a texture, a few
/// layers a frame; a whole one shades its own scene while the switch is on.
pub fn on_applied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let drawn = stage::drawn_scene(ctx);
    STATE.with(ctx.thread(), |state| {
        state.grid = match core::mem::replace(&mut state.grid, Grid::NoMap) {
            Grid::Arrived(map, file) => match Fill::begin(ctx, file) {
                Ok(fill) => Grid::Filling(map, fill),
                Err(refused) => {
                    said_without(Why::Refused(refused));
                    Grid::Without(map, Why::Refused(refused))
                }
            },
            Grid::Filling(map, fill) => match fill.send(ctx, FRAME_BYTES) {
                Filled::Partly(fill) => Grid::Filling(map, fill),
                Filled::Whole(textures) => {
                    let [[x, y, z], [fx, fy, fz]] = textures.layouts().map(|layout| layout.cells());
                    log::line(&[
                        Piece::Text("baked_ao: the map's grids are loaded, near cells "), Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y),
                        Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "), Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy),
                        Piece::Text(" x "), Piece::Dec(fz), Piece::Text(", video memory KiB "), Piece::Dec((textures.bytes() >> 10) as u32),
                    ]);
                    Grid::Ready(map, textures)
                }
                Filled::Lost => {
                    said_without(Why::DeviceLost);
                    Grid::Without(map, Why::DeviceLost)
                }
            },
            other => other,
        };
        let wanted = core::mem::take(&mut state.wanted);
        let (shaded, lost) = match &state.grid {
            Grid::Ready(map, texture) if state.switch != Switch::Off && wanted && drawn == Some(map.scene) => {
                let encode = if crate::v011w_render::uses_alpha_lighting(ctx, drawn) { V011_ENCODE } else { 1.0 };
                if stage::shade(ctx, texture, encode, state.strength) { (true, None) } else { (false, Some(*map)) }
            }
            _ => (false, None),
        };
        if !shaded {
            stage::unshaded(ctx);
        }
        if let Some(map) = lost {
            said_without(Why::DeviceLost);
            state.grid = Grid::Without(map, Why::DeviceLost);
        }
        state.shaded = shaded;
    });
    Flow::Continue
}

/// What the console is told of the loaded map's grid.
fn describe(state: &State, line: &mut Line) {
    line.push("baked ao: ");
    line.push(match state.switch {
        Switch::Off => "off",
        Switch::On => "on, strength ",
    });
    if state.switch == Switch::On {
        line.fixed(state.strength, 2);
    }
    line.push("; ");
    match &state.grid {
        Grid::NoMap => line.push("no map loaded"),
        Grid::Asked(..) => line.push("the map's grid is being read"),
        Grid::Without(_, Why::NoFile) => line.push("this map has no grid (screen-space occlusion only)"),
        Grid::Without(_, Why::Refused(Refused::File(_))) => line.push("this map's grid file is not one this build reads"),
        Grid::Without(_, Why::Refused(Refused::Memory)) => line.push("no memory for this map's grid"),
        Grid::Without(_, Why::Refused(Refused::Device)) => line.push("the render device made no 3D texture for this map's grid"),
        Grid::Without(_, Why::DeviceLost) => line.push("the render device changed; this map's grid was let go"),
        Grid::Arrived(_, file) => {
            line.push("the map's grid file is in, bytes ");
            line.number(file.size() as u32);
        }
        Grid::Filling(_, fill) => {
            line.push("the map's grid is filling, layers left ");
            line.number(fill.left());
        }
        Grid::Ready(_, texture) => {
            let [near, far] = texture.layouts();
            let [x, y, z] = near.cells();
            line.push("the map's grids are loaded, near ");
            line.number(x);
            line.push(" x ");
            line.number(y);
            line.push(" x ");
            line.number(z);
            line.push(" cells of ");
            line.fixed(near.cell(), 2);
            line.push(" m, far cells of ");
            line.fixed(far.cell(), 2);
            line.push(" m, ");
            line.number((texture.bytes() >> 20) as u32);
            line.push(" MiB of video memory");
            line.push(if state.shaded { "; shading this frame" } else { "; not shading" });
        }
    }
}

/// A plain decimal number (`1`, `1.5`, `.75`); none for anything else.
fn decimal(text: &[u8]) -> Option<f32> {
    let (mut value, mut scale, mut digits) = (0.0f32, None::<f32>, 0);
    for &byte in text {
        match (byte, scale) {
            (b'0'..=b'9', None) => value = value * 10.0 + f32::from(byte - b'0'),
            (b'0'..=b'9', Some(place)) => {
                value += f32::from(byte - b'0') * place;
                scale = Some(place * 0.1);
            }
            (b'.', None) => {
                scale = Some(0.1);
                continue;
            }
            _ => return None,
        }
        digits += 1;
    }
    (digits > 0 && digits <= 8).then_some(value)
}

/// The console executes `srp_baked_ao`: `on` or `off` sets the switch, `strength <number>` the grid's exponent; any
/// line says what the map has.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let word = arguments.text().map_or(&[][..], CStr::to_bytes);
    let mut line = Line::new();
    STATE.with(thread, |state| {
        match word.trim_ascii() {
            b"on" | b"1" => state.switch = Switch::On,
            b"off" | b"0" => state.switch = Switch::Off,
            other => {
                if let Some(strength) = other.strip_prefix(b"strength").and_then(|number| decimal(number.trim_ascii())) {
                    state.strength = strength.clamp(0.25, 8.0);
                }
            }
        }
        describe(state, &mut line);
    });
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_names_its_grid_file() {
        let mut room = [0; PATH];
        assert_eq!(path("level_07/day_4", &mut room), Some(c"resources/baked_ao/level_07/day_4.aogrid"));
        let long = [b'a'; PATH];
        assert_eq!(path(core::str::from_utf8(&long).unwrap(), &mut room), None);
    }

    #[test]
    fn the_console_takes_plain_decimals() {
        assert_eq!(decimal(b"1"), Some(1.0));
        assert_eq!(decimal(b"1.5"), Some(1.5));
        assert_eq!(decimal(b".75"), Some(0.75));
        for other in [&b""[..], b".", b"1.5.2", b"-1", b"1e3", b"two"] {
            assert_eq!(decimal(other), None);
        }
    }
}
