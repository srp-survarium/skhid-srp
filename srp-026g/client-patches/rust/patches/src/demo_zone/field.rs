//! `srp_demo field` (#5078, docs/notes/room-field.md): a field that spreads through a map's rooms from one source. It
//! was worked out beforehand: the game's thread asks for the map's file ([`on_tick`], [`on_loaded`]), the render thread
//! takes it ([`Field::follow`]) and sm_4_0/demo/field.ps reads it.

use core::ffi::CStr;

use super::{Demo, Doing, STATE, State};
use crate::vostok::console::{self, Line};
use crate::vostok::demo_field::{FieldFile, Filled, Filling, Rooms};
use crate::vostok::demo_zone::{Card, Onto, Painting, Program};
use crate::vostok::log::{self, Piece};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::world::{LoadedMap, loaded_map};
use crate::vostok::{Context, Lock, Thread};

/// The field's one door that has two states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Door {
    Open,
    Shut,
}

impl Door {
    pub(super) fn named(word: &[u8]) -> Option<Door> {
        let is = |name: &[u8]| word.eq_ignore_ascii_case(name);
        match () {
            () if is(b"open") => Some(Door::Open),
            () if is(b"shut") || is(b"closed") => Some(Door::Shut),
            () => None,
        }
    }
}

/// The field of the map one is in.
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

/// `game.tick`, on the game's thread: the file of the map one is in is asked for once the field is picked, and nothing of
/// it kept when it is not.
pub(super) fn on_tick(thread: &Thread) {
    let picked = matches!(STATE.read(thread), State::On(Doing { demo: Demo::Field(_), .. }, _));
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
}

/// The file's query came back, on the game's thread.
pub(super) fn on_loaded(results: &QueryResults<'_>, tag: QueryTag) {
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

/// The demos are off.
pub(super) fn forget(thread: &Thread) {
    FILES.with(thread, |files| files.field = MapField::None);
}

/// The field's volumes on the card.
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

pub(super) struct Field {
    program: Program,
    on_card: OnCard,
}

impl Field {
    pub(super) fn make(thread: &Thread) -> Option<Field> {
        Some(Field { program: Program::make(thread, include_bytes!("field.ps.dxbc"))?, on_card: OnCard::Nothing })
    }

    /// The map's field as the game's thread has it now: its file taken when it came, and what is on the card let go when
    /// it is another map's. A frame's share of a new one is sent.
    pub(super) fn follow(&mut self, ctx: &Context<'_>, door: Door, step: f32) -> Option<()> {
        enum Now {
            New(FieldFile),
            Same,
            Gone,
        }
        let empty = matches!(self.on_card, OnCard::Nothing);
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
            Now::Same => core::mem::replace(&mut self.on_card, OnCard::Nothing),
            Now::Gone => OnCard::Nothing,
        };
        self.on_card = match field {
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

    /// zone.h's `demo_field_*` rows: its source, its door and how far it is shut, its volumes' place.
    pub(super) fn rows(&self) -> [[f32; 4]; 4] {
        let OnCard::Whole { rooms, shut } = &self.on_card else { return [[0.0; 4]; 4] };
        let row = |[x, y, z]: [f32; 3], w: f32| [x, y, z, w];
        let (corner, cell) = rooms.place();
        [
            row(rooms.source.middle, rooms.source.radius),
            row(rooms.door.low, *shut),
            row(rooms.door.high, 0.0),
            row(corner, cell),
        ]
    }

    /// Over the finished picture, once it is on the card.
    pub(super) fn paint(&self, ctx: &Context<'_>, card: &mut Card) -> Option<()> {
        let OnCard::Whole { rooms, .. } = &self.on_card else { return Some(()) };
        let painting = Painting::begin(ctx, card)?;
        painting.draw(&self.program, Onto::Picture, &rooms.views());
        painting.show();
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
