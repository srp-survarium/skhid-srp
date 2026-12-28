//! Patch 900: a ball-shaped zone in the world and one demo of an odd rendering idea in it, to try such ideas as
//! anomalies on one's own machine (docs/notes/anomaly-demos.md, with how a demo is added on top). For the demo branches
//! alone, never released. No simulation state: the match server knows nothing of it.
//!
//! The console places the zone (`srp_demo_zone here 8`) and picks what it does (`srp_demo show`, `srp_demo off`). While
//! a demo is on, each frame tells every pixel program where the zone is, before the G-buffer is drawn
//! ([`on_stages`]), and the demo's own program is drawn over the finished picture before the screen displays
//! ([`on_picture`]). With none on, both are passed over at their gate and nothing of the demos exists on the card.

#![forbid(unsafe_code)]

use core::ffi::CStr;
use core::f32::math::sqrt;

use crate::capture::number;
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Fault, Line};
use crate::vostok::demo_field::{FieldFile, Filled, Filling, Rooms};
use crate::vostok::demo_zone::{Card, Onto, Painting, Program, Rows, Seen};
use crate::vostok::demo_zone_gate_State as STATE;
use crate::vostok::log::{self, Piece};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::world::{LoadedMap, loaded_map};
use crate::vostok::{Context, Flow, GateState, Lock, NoExit, OrigCcDelegateExecute, Thread, ThreadBound, demo_zone_methods_vtable_handle};

/// What a zone does. A demo on top adds itself here: the compiler names what it has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Demo {
    /// Shows where the zone is.
    Show,
    /// A field that spreads through a map's rooms (docs/notes/room-field.md). It was worked out for one source at one
    /// place: the zone has no part in it.
    Field(Door),
}

/// The field's one door that has two states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Door {
    Open,
    Shut,
}

impl Door {
    fn named(word: &[u8]) -> Option<Door> {
        let is = |name: &[u8]| word.eq_ignore_ascii_case(name);
        match () {
            () if is(b"open") => Some(Door::Open),
            () if is(b"shut") || is(b"closed") => Some(Door::Shut),
            () => None,
        }
    }
}

impl Demo {
    const ALL: [Demo; 2] = [Demo::Show, Demo::Field(Door::Open)];

    const fn name(self) -> &'static str {
        match self {
            Demo::Show => "show",
            Demo::Field(_) => "field",
        }
    }

    /// Whether what one has on the card is the other's too.
    fn is_kind(self, other: Demo) -> bool {
        core::mem::discriminant(&self) == core::mem::discriminant(&other)
    }

    /// The demo as one of its own words changes it; none for a word it does not have.
    fn with(self, word: &[u8]) -> Option<Demo> {
        match self {
            Demo::Show => None,
            Demo::Field(_) => Door::named(word).map(Demo::Field),
        }
    }

    /// The program drawn over the finished picture (shaders/demo.sh's bytecode of sm_4_0/demo/<name>.ps).
    const fn program(self) -> &'static [u8] {
        match self {
            Demo::Show => include_bytes!("demo_zone/show.ps.dxbc"),
            Demo::Field(_) => include_bytes!("demo_zone/field.ps.dxbc"),
        }
    }
}

const VERTEX: &[u8] = include_bytes!("demo_zone/full.vs.dxbc");

/// The radius, metres, when none is typed, and the ones taken.
const RADIUS: f32 = 8.0;
const RADII: core::ops::RangeInclusive<f32> = 0.5..=200.0;
/// The strengths taken; 1 when none is typed.
const STRENGTHS: core::ops::RangeInclusive<f32> = 0.05..=10.0;
/// The part of the radius over which the zone comes in from its edge (zone.h DEMO_FADE).
const FADE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    /// Where the eye is at the next frame.
    Eye,
    At([f32; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zone {
    place: Place,
    radius: f32,
}

impl Zone {
    const HERE: Zone = Zone { place: Place::Eye, radius: RADIUS };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Doing {
    demo: Demo,
    strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    Off,
    /// A zone, and what it does once that is picked.
    On(Zone, Option<Doing>),
    /// Taken away: the next frame lets go of what is on the card.
    Leaving,
}

/// A demo in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    demo: Demo,
    strength: f32,
    centre: [f32; 3],
    radius: f32,
}

impl GateState for State {
    const INACTIVE: Self = State::Off;
}

/// A console line, read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    /// The name alone: what is on?
    Tell,
    Off,
    Do(Doing),
    Put(Zone),
}

impl State {
    fn asked(self, request: Request) -> State {
        match (self, request) {
            (_, Request::Tell) => self,
            (State::On(..) | State::Leaving, Request::Off) => State::Leaving,
            (State::Off, Request::Off) => State::Off,
            (State::On(zone, _), Request::Do(doing)) => State::On(zone, Some(doing)),
            (_, Request::Do(doing)) => State::On(Zone::HERE, Some(doing)),
            (State::On(_, doing), Request::Put(zone)) => State::On(zone, doing),
            (_, Request::Put(zone)) => State::On(zone, None),
        }
    }

    /// A frame is seen from `eye`: a zone put "here" is there from now on. With what is drawn in it, when a demo is on.
    fn seen_from(self, eye: [f32; 3]) -> (State, Option<Shown>) {
        let State::On(Zone { place, radius }, doing) = self else { return (self, None) };
        let centre = match place {
            Place::Eye => eye,
            Place::At(centre) => centre,
        };
        let shown = doing.map(|Doing { demo, strength }| Shown { demo, strength, centre, radius });
        (State::On(Zone { place: Place::At(centre), radius }, doing), shown)
    }

    fn describe(self, line: &mut Line) {
        let State::On(zone, doing) = self else { return line.push("demo: off") };
        match doing {
            Some(Doing { demo: Demo::Field(door), strength }) => {
                line.push(match door {
                    Door::Open => "demo: field, its door open, strength ",
                    Door::Shut => "demo: field, its door shut, strength ",
                });
                return line.fixed(strength, 2);
            }
            Some(Doing { demo, strength }) => {
                line.push("demo: ");
                line.push(demo.name());
                line.push(", strength ");
                line.fixed(strength, 2);
            }
            None => {
                line.push("demo: none picked yet (srp_demo");
                name_all(line);
                line.push(")");
            }
        }
        line.push("; zone: ");
        line.fixed(zone.radius, 1);
        match zone.place {
            Place::Eye => line.push(" m around where you are"),
            Place::At(at) => {
                line.push(" m around");
                line.point(at, 2);
            }
        }
    }
}

fn name_all(line: &mut Line) {
    for (index, demo) in Demo::ALL.into_iter().enumerate() {
        line.push(if index == 0 { " " } else { "|" });
        line.push(demo.name());
    }
}

const DEMO: &CStr = c"srp_demo";
const ZONE: &CStr = c"srp_demo_zone";
/// The console looks a name up byte for byte: typed with the capitals on they are commands of their own.
const NAMES: [&CStr; 4] = [DEMO, ZONE, c"SRP_DEMO", c"SRP_DEMO_ZONE"];
static COMMANDS: [Command; 4] = [const { Command::new() }; 4];

fn words(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty())
}

/// `srp_demo`'s arguments: nothing, `off`, or a demo's name, maybe a word of its own (field's `open` or `shut`), and
/// maybe a strength.
fn demo_request(text: &[u8]) -> Option<Request> {
    let mut words = words(text);
    let request = match words.next() {
        None => Request::Tell,
        Some(word) if word.eq_ignore_ascii_case(b"off") => Request::Off,
        Some(word) => {
            let named = Demo::ALL.into_iter().find(|demo| word.eq_ignore_ascii_case(demo.name().as_bytes()))?;
            let mut words = words.by_ref().peekable();
            let own = words.peek().and_then(|word| named.with(word));
            if own.is_some() {
                words.next();
            }
            let strength = words.next().map_or(Some(1.0), number).filter(|strength| STRENGTHS.contains(strength))?;
            Request::Do(Doing { demo: own.unwrap_or(named), strength })
        }
    };
    words.next().is_none().then_some(request)
}

/// `srp_demo_zone`'s arguments: nothing, `off`, `here` or `at x y z`, the last two maybe with a radius.
fn zone_request(text: &[u8]) -> Option<Request> {
    let mut words = words(text);
    let place = match words.next() {
        None => return Some(Request::Tell),
        Some(word) if word.eq_ignore_ascii_case(b"off") => return words.next().is_none().then_some(Request::Off),
        Some(word) if word.eq_ignore_ascii_case(b"here") => Place::Eye,
        Some(word) if word.eq_ignore_ascii_case(b"at") => {
            let mut coordinate = || words.next().and_then(number);
            Place::At([coordinate()?, coordinate()?, coordinate()?])
        }
        Some(_) => return None,
    };
    let radius = words.next().map_or(Some(RADIUS), number).filter(|radius| RADII.contains(radius))?;
    words.next().is_none().then_some(Request::Put(Zone { place, radius }))
}

/// on_configs_loaded's start: the commands registered (once).
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for (command, name) in COMMANDS.iter().zip(NAMES) {
        command.register(ctx.thread(), name, demo_zone_methods_vtable_handle());
    }
    Flow::Continue
}

/// The console executes `srp_demo` or `srp_demo_zone`: the line says what is on from now on.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let text = arguments.text().map_or(&[][..], CStr::to_bytes);
    let of_zone = command.name().to_bytes().eq_ignore_ascii_case(ZONE.to_bytes());
    let mut line = Line::new();
    match if of_zone { zone_request(text) } else { demo_request(text) } {
        Some(request) => STATE.transition(thread, |state| (state.asked(request), state.asked(request))).describe(&mut line),
        None if of_zone => line.push("srp_demo_zone here [radius], srp_demo_zone at x y z [radius] or srp_demo off; a radius is 0.5 to 200 m"),
        None => {
            line.push("srp_demo");
            name_all(&mut line);
            line.push(" [strength] or srp_demo off; a strength is 0.05 to 10; field [open|shut] [strength] for its door");
        }
    }
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

/// The field of the map one is in. The game's thread asks for its file ([`on_tick`], [`on_loaded`]), the render thread
/// takes it ([`Showing::follow_field`]).
enum MapField {
    None,
    Asked(LoadedMap, Serial),
    Come(LoadedMap, FieldFile),
    /// Its file went to the render thread.
    Taken(LoadedMap),
    /// The map has none, or one this build does not read.
    Missing(LoadedMap),
}

impl MapField {
    fn map(&self) -> Option<&LoadedMap> {
        match self {
            MapField::None => None,
            MapField::Asked(map, _) | MapField::Come(map, _) | MapField::Taken(map) | MapField::Missing(map) => Some(map),
        }
    }
}

struct Files {
    next: Serial,
    field: MapField,
}

static FILES: Lock<Files> = Lock::new(Files { next: Serial::FIRST, field: MapField::None });

/// The longest path of a field's file.
const PATH: usize = 128;

/// `resources/demo_field/<level>`: the walls are a level's, whatever its weather and its mode.
fn path<'a>(map: &LoadedMap, room: &'a mut [u8; PATH]) -> Option<&'a CStr> {
    let level = map.name().split('/').next()?;
    let mut at = 0;
    for part in [&b"resources/demo_field/"[..], level.as_bytes(), b"\0"] {
        room.get_mut(at..at + part.len())?.copy_from_slice(part);
        at += part.len();
    }
    CStr::from_bytes_until_nul(room).ok()
}

/// `game.tick`, while a zone or a demo is on, on the game's thread: the file of the map one is in is asked for once the
/// field is picked, and nothing of it kept when it is not.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let picked = matches!(STATE.read(thread), State::On(_, Some(Doing { demo: Demo::Field(_), .. })));
    let map = if picked { loaded_map(thread) } else { None };
    let asked = FILES.with(thread, |files| {
        let known = files.field.map().map(LoadedMap::name);
        match map {
            Some(map) if known != Some(map.name()) => {
                let serial = files.next;
                files.next = serial.next();
                files.field = MapField::Asked(map, serial);
                Some((map, serial))
            }
            Some(_) => None,
            None => {
                files.field = MapField::None;
                None
            }
        }
    });
    let mut room = [0; PATH];
    if let Some((map, serial)) = asked
        && let Some(path) = path(&map, &mut room)
    {
        resources::query_data(thread, path, serial, crate::vostok::demo_zone_on_loaded_entry());
    }
    Flow::Continue
}

/// The file's query came back, on the game's thread.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Data(serial) = results.arrived(tag) else { return };
    let thread = results.thread();
    let file = results.data(tag, |bytes| bytes.map(FieldFile::copy_of));
    let mut line = Line::new();
    FILES.with(thread, |files| {
        let MapField::Asked(map, asked) = files.field else { return };
        if asked != serial {
            return;
        }
        files.field = match file {
            Some(Ok(file)) => {
                line.push("demo: the field spreads from");
                line.point(file.source().middle, 1);
                MapField::Come(map, file)
            }
            Some(Err(_)) => {
                line.push("demo: this map's field is not one this game reads");
                MapField::Missing(map)
            }
            None => {
                line.push("demo: no field was worked out for this map; Vector Laboratory has one");
                MapField::Missing(map)
            }
        };
    });
    if !line.text().is_empty() {
        console::game_line(thread, line.c_str());
        log::line(&[Piece::Text(line.text())]);
    }
}

/// The field on the card.
enum OnCard {
    Nothing,
    Partly(Filling),
    Whole {
        rooms: Rooms,
        /// How far its door is shut, 0 to 1.
        shut: f32,
    },
}

/// The time the field takes from the one state of its door to the other, seconds.
const DOOR_TAKES: f32 = 2.0;

/// How far the door is shut a frame of `step` seconds later.
fn moved(shut: f32, door: Door, step: f32) -> f32 {
    let step = step.clamp(0.0, 0.1) / DOOR_TAKES;
    match door {
        Door::Open => (shut - step).max(0.0),
        Door::Shut => (shut + step).min(1.0),
    }
}

/// What the chosen demo has on the card, and its clock.
struct Showing {
    card: Card,
    demo: Demo,
    program: Program,
    /// The renderer's clock at the demo's first frame and at the last one.
    began: f32,
    last: f32,
    frame: u32,
    /// Four numbers for the demo's own program (zone.h `demo_own`).
    own: [f32; 4],
    field: OnCard,
}

impl Showing {
    fn make(thread: &Thread, demo: Demo, now: f32) -> Option<Showing> {
        Some(Showing {
            card: Card::make(thread, VERTEX)?,
            demo,
            program: Program::make(thread, demo.program())?,
            began: now,
            last: now,
            frame: 0,
            own: [0.0; 4],
            field: OnCard::Nothing,
        })
    }

    /// The map's field as the game's thread has it now: its file taken when it came, and what is on the card let go when
    /// it is another map's. A frame's share of a new one is sent.
    fn follow_field(&mut self, ctx: &Context<'_>, door: Door, step: f32) -> Option<()> {
        enum Now {
            New(FieldFile),
            Same,
            Gone,
        }
        let empty = matches!(self.field, OnCard::Nothing);
        let now = FILES.with(ctx.thread(), |files| match core::mem::replace(&mut files.field, MapField::None) {
            MapField::Come(map, file) => {
                files.field = MapField::Taken(map);
                Now::New(file)
            }
            // What was on the card went with another demo: the next tick asks for the file again.
            MapField::Taken(_) if empty => Now::Gone,
            MapField::Taken(map) => {
                files.field = MapField::Taken(map);
                Now::Same
            }
            other => {
                files.field = other;
                Now::Gone
            }
        });
        let field = match now {
            Now::New(file) => OnCard::Partly(Filling::begin(ctx, file)?),
            Now::Same => core::mem::replace(&mut self.field, OnCard::Nothing),
            Now::Gone => OnCard::Nothing,
        };
        self.field = match field {
            OnCard::Partly(filling) => match filling.send(ctx)? {
                Filled::Partly(filling) => OnCard::Partly(filling),
                // As it is asked for: it fades only from one to the other.
                Filled::Whole(rooms) => OnCard::Whole { rooms, shut: if door == Door::Shut { 1.0 } else { 0.0 } },
            },
            OnCard::Whole { rooms, shut } => OnCard::Whole { rooms, shut: moved(shut, door, step) },
            OnCard::Nothing => OnCard::Nothing,
        };
        Some(())
    }

    /// zone.h's rows of the field: its source, its door and how far it is shut, its volumes' place.
    fn field_rows(&self) -> [[f32; 4]; 4] {
        let OnCard::Whole { rooms, shut } = &self.field else { return [[0.0; 4]; 4] };
        let row = |[x, y, z]: [f32; 3], w: f32| [x, y, z, w];
        let (corner, cell) = rooms.place();
        [
            row(rooms.source.middle, rooms.source.radius),
            row(rooms.door.low, *shut),
            row(rooms.door.high, 0.0),
            row(corner, cell),
        ]
    }

    /// zone.h's rows.
    fn rows(&self, shown: &Shown, seen: &Seen) -> Rows {
        let Shown { strength, centre, radius, .. } = *shown;
        let [x, y, z] = centre;
        let [corner, across, down] = rays(&seen.view, &seen.projection);
        let [clip_x, clip_y, clip_w] = clip(&seen.view, &seen.projection);
        let [ex, ey, ez] = seen.eye;
        let (hands, sky) = (depth_of(&seen.projection, seen.hands), 0.98 * depth_of(&seen.projection, 1.0));
        let [source, door_low, door_high, volumes] = self.field_rows();
        [
            [x, y, z, radius],
            [strength, amount(centre, radius, strength, seen.eye), seen.time - self.began, seen.time - self.last],
            [ex, ey, ez, 1.001 * hands],
            [corner[0], corner[1], corner[2], sky],
            [across[0], across[1], across[2], self.frame as f32],
            [down[0], down[1], down[2], 0.0],
            clip_x,
            clip_y,
            clip_w,
            self.own,
            source,
            door_low,
            door_high,
            volumes,
        ]
    }

    /// The demo over the finished picture.
    fn paint(&mut self, ctx: &Context<'_>) -> Option<()> {
        let Showing { card, demo, program, field, .. } = self;
        let rooms = match (*demo, &*field) {
            (Demo::Field(_), OnCard::Whole { rooms, .. }) => Some(rooms),
            // Not here yet, or this map has none.
            (Demo::Field(_), _) => return Some(()),
            (Demo::Show, _) => None,
        };
        let painting = Painting::begin(ctx, card)?;
        match rooms {
            Some(rooms) => painting.draw(program, Onto::Picture, &rooms.views()),
            None => painting.draw(program, Onto::Picture, &[]),
        }
        painting.show();
        Some(())
    }
}

/// The render thread's, while a demo is on.
static SHOWING: Lock<Option<ThreadBound<Showing>>> = Lock::new(None);
/// The frame being drawn, from its G-buffer to its finished picture.
static FRAME: Lock<Option<Seen>> = Lock::new(None);

static REFUSED: Fault = Fault::new(c"demo: the render device refused a part of it; nothing is shown");

/// Runs `f` on what the chosen demo has on the card; the demo goes off when the device refuses a part of it.
fn showing(thread: &Thread, demo: Demo, now: f32, f: impl FnOnce(&mut Showing) -> Option<()>) {
    let done = SHOWING.with(thread, |slot| {
        let kept = slot.take().and_then(|kept| kept.into_inner(thread).ok()).filter(|kept| kept.demo.is_kind(demo));
        let mut kept = kept.or_else(|| Showing::make(thread, demo, now))?;
        kept.demo = demo;
        f(&mut kept)?;
        *slot = Some(ThreadBound::new(thread, kept));
        Some(())
    });
    if done.is_none() {
        REFUSED.tell(thread);
        STATE.transition(thread, |_| (State::Leaving, ()));
    }
}

/// `gbuffer.targets_set`, once a frame that has a scene, on the render thread: from here on its programs read the zone.
pub fn on_stages(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(seen) = Seen::at_stages(ctx) else { return Flow::Continue };
    if let Some(shown) = STATE.transition(thread, |state| state.seen_from(seen.eye)) {
        showing(thread, shown.demo, seen.time, |showing| {
            showing.card.tell(ctx, &showing.rows(&shown, &seen));
            Some(())
        });
        FRAME.with(thread, |frame| *frame = Some(seen));
    }
    Flow::Continue
}

/// `render.flash_ui`, once a frame, one without a scene too, on the render thread: the demo's draws over the finished
/// picture, or the end of what it had.
pub fn on_picture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if STATE.read(thread) == State::Leaving {
        drop(SHOWING.with(thread, Option::take));
        FILES.with(thread, |files| files.field = MapField::None);
        // Asked for again meanwhile: it stays.
        STATE.transition(thread, |state| (if state == State::Leaving { State::Off } else { state }, ()));
    }
    let Some(seen) = FRAME.with(thread, Option::take).and_then(|seen| seen.at_end(ctx)) else { return Flow::Continue };
    if let Some(shown) = STATE.transition(thread, |state| state.seen_from(seen.eye)) {
        showing(thread, shown.demo, seen.time, |showing| {
            if let Demo::Field(door) = shown.demo {
                showing.follow_field(ctx, door, seen.time - showing.last)?;
            }
            showing.card.tell(ctx, &showing.rows(&shown, &seen));
            showing.paint(ctx)?;
            showing.last = seen.time;
            showing.frame += 1;
            Some(())
        });
    }
    Flow::Continue
}

/// zone.h's `demo_amount`: how much of the zone there is at a place.
fn amount(centre: [f32; 3], radius: f32, strength: f32, at: [f32; 3]) -> f32 {
    let away = sqrt((0..3).map(|k| (at[k] - centre[k]) * (at[k] - centre[k])).sum());
    let inside = ((radius - away) / (radius * FADE)).clamp(0.0, 1.0);
    strength * inside * inside * (3.0 - 2.0 * inside)
}

/// The view depth, metres, of a value of the depth buffer.
fn depth_of(projection: &[f32; 16], value: f32) -> f32 {
    -projection[14] / (projection[10] - value)
}

/// The way the eye looks through the picture's top left corner, as long as a view depth of 1 m, and what is added to it
/// from there to the right edge and to the bottom.
fn rays(view: &[f32; 16], projection: &[f32; 16]) -> [[f32; 3]; 3] {
    let axis = |column: usize| [view[column], view[4 + column], view[8 + column]];
    let (right, up, forward) = (axis(0), axis(1), axis(2));
    let (left, top) = ((-1.0 - projection[8]) / projection[0], (1.0 - projection[9]) / projection[5]);
    [
        core::array::from_fn(|k| forward[k] + left * right[k] + top * up[k]),
        right.map(|r| r * 2.0 / projection[0]),
        up.map(|u| u * -2.0 / projection[5]),
    ]
}

/// What a place of the world (x, y, z, 1) is multiplied with for its clip x, y and w.
fn clip(view: &[f32; 16], projection: &[f32; 16]) -> [[f32; 4]; 3] {
    [0, 1, 3].map(|column| core::array::from_fn(|row| (0..4).map(|k| view[row * 4 + k] * projection[k * 4 + column]).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOING: Doing = Doing { demo: Demo::Show, strength: 1.0 };

    #[test]
    fn a_line_in_any_case_is_one_request() {
        assert_eq!(demo_request(b""), Some(Request::Tell));
        assert_eq!(demo_request(b" OFF "), Some(Request::Off));
        assert_eq!(demo_request(b"Show"), Some(Request::Do(DOING)));
        assert_eq!(demo_request(b"show 0.5"), Some(Request::Do(Doing { strength: 0.5, ..DOING })));
        assert_eq!(zone_request(b"here"), Some(Request::Put(Zone::HERE)));
        assert_eq!(zone_request(b"HERE 12"), Some(Request::Put(Zone { place: Place::Eye, radius: 12.0 })));
        assert_eq!(zone_request(b"at 1 -2.5 3 4"), Some(Request::Put(Zone { place: Place::At([1.0, -2.5, 3.0]), radius: 4.0 })));
        let field = |door, strength| Some(Request::Do(Doing { demo: Demo::Field(door), strength }));
        assert_eq!(demo_request(b"field"), field(Door::Open, 1.0));
        assert_eq!(demo_request(b"field 2"), field(Door::Open, 2.0));
        assert_eq!(demo_request(b"FIELD SHUT"), field(Door::Shut, 1.0));
        assert_eq!(demo_request(b"field closed 0.5"), field(Door::Shut, 0.5));
        for line in [&b"nothing"[..], b"show 0", b"show 1 2", b"show x", b"off now", b"show open", b"field 1 shut", b"field open shut"] {
            assert_eq!(demo_request(line), None, "{line:?}");
        }
        for line in [&b"8"[..], b"here 0", b"here 1 2", b"at 1 2", b"off 1"] {
            assert_eq!(zone_request(line), None, "{line:?}");
        }
    }

    #[test]
    fn a_zone_stays_where_it_was_put() {
        let here = State::Off.asked(Request::Do(DOING));
        assert_eq!(here, State::On(Zone::HERE, Some(DOING)));
        let (there, shown) = here.seen_from([1.0, 2.0, 3.0]);
        assert_eq!(shown, Some(Shown { demo: Demo::Show, strength: 1.0, centre: [1.0, 2.0, 3.0], radius: RADIUS }));
        assert_eq!(there.seen_from([4.0; 3]), (there, shown));
        assert_eq!(there, State::On(Zone { place: Place::At([1.0, 2.0, 3.0]), radius: RADIUS }, Some(DOING)));
        // Another strength keeps the place, another place the demo.
        let stronger = Doing { strength: 2.0, ..DOING };
        assert!(matches!(there.asked(Request::Do(stronger)), State::On(Zone { place: Place::At(_), .. }, Some(d)) if d == stronger));
        assert_eq!(there.asked(Request::Put(Zone::HERE)), here);
        assert_eq!(there.asked(Request::Off), State::Leaving);
        assert_eq!(State::Off.asked(Request::Off), State::Off);
        // A zone that nothing is picked for is placed, and draws nothing.
        assert_eq!(State::Off.asked(Request::Put(Zone::HERE)).seen_from([1.0; 3]).1, None);
        assert_eq!(State::Leaving.asked(Request::Do(DOING)), here);
    }

    #[test]
    fn the_answer_says_what_is_on() {
        let says = |state: State| {
            let mut line = Line::new();
            state.describe(&mut line);
            line.text().to_string()
        };
        assert_eq!(says(State::Off), "demo: off");
        let placed = State::Off.asked(Request::Put(Zone::HERE));
        assert_eq!(says(placed), "demo: none picked yet (srp_demo show|field); zone: 8.0 m around where you are");
        let field = placed.asked(Request::Do(Doing { demo: Demo::Field(Door::Shut), strength: 2.0 }));
        assert_eq!(says(field), "demo: field, its door shut, strength 2.00");
        let on = placed.asked(Request::Do(DOING)).seen_from([1.0, 2.5, -3.0]).0;
        assert_eq!(says(on), "demo: show, strength 1.00; zone: 8.0 m around 1.00 2.50 -3.00");
    }

    #[test]
    fn a_field_is_a_level_s() {
        let mut room = [0; PATH];
        let of = |name: &[u8]| LoadedMap::new(name, None);
        assert_eq!(path(&of(b"level_07/day_4"), &mut room), Some(c"resources/demo_field/level_07"));
        assert_eq!(path(&of(b"level_03_v011/evening_8"), &mut room), Some(c"resources/demo_field/level_03_v011"));
    }

    #[test]
    fn a_door_takes_its_time_both_ways() {
        let mut shut = 0.0;
        for _ in 0..130 {
            shut = moved(shut, Door::Shut, DOOR_TAKES / 125.0);
        }
        assert_eq!(shut, 1.0);
        // A frame that took long (a load) does not jump.
        assert_eq!(moved(shut, Door::Open, 9.0), 1.0 - 0.1 / DOOR_TAKES);
        assert_eq!(moved(0.001, Door::Open, 0.1), 0.0);
    }

    #[test]
    fn the_zone_comes_in_from_its_edge() {
        let at = |x: f32| amount([10.0, 0.0, 0.0], 8.0, 2.0, [10.0 + x, 0.0, 0.0]);
        assert_eq!([at(0.0), at(6.0), at(8.0), at(9.0)], [2.0, 2.0, 0.0, 0.0]);
        assert!((at(7.0) - 1.0).abs() < 1e-6);
    }

    /// A view from (3, 1, -2) turned a quarter to +x, jittered.
    fn view() -> ([f32; 16], [f32; 16], [f32; 3]) {
        let eye = [3.0, 1.0, -2.0];
        let view = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, eye[2], -eye[1], -eye[0], 1.0];
        let (near, far) = (0.1, 1500.0);
        let depth = far / (far - near);
        let projection = [0.75, 0.0, 0.0, 0.0, 0.0, 1.3, 0.0, 0.0, 0.002, -0.001, depth, 1.0, 0.0, 0.0, -near * depth, 0.0];
        (view, projection, eye)
    }

    #[test]
    fn a_pixel_finds_its_place_in_the_world_and_back() {
        let (view, projection, eye) = view();
        let world = [9.0, 2.5, -4.0, 1.0f32];
        let dot = |row: &[f32; 4]| (0..4).map(|k| row[k] * world[k]).sum::<f32>();
        let [x, y, w] = clip(&view, &projection).map(|row| dot(&row));
        let uv = [x / w * 0.5 + 0.5, y / w * -0.5 + 0.5];
        let [corner, across, down] = rays(&view, &projection);
        for k in 0..3 {
            let there = eye[k] + w * (corner[k] + uv[0] * across[k] + uv[1] * down[k]);
            assert!((there - world[k]).abs() < 1e-4, "{k}: {there}");
        }
        assert!((w - 6.0).abs() < 1e-5);
    }

    #[test]
    fn the_first_person_ends_before_the_world() {
        let (_, projection, _) = view();
        assert!((depth_of(&projection, 0.0) - 0.1).abs() < 1e-5);
        assert!((depth_of(&projection, 0.12) - 0.1 / 0.88).abs() < 1e-4);
    }
}
