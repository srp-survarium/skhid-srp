// SPDX-License-Identifier: GPL-3.0-or-later
//! What is there as a match begins, after its lamps break and with its battery stations in play, and whether [`Changing`]
//! says the same as a plain reading of the project's tables.
//!
//! The plain way keeps no state: it goes over the whole tables for a set of broken lamps and of stations in play, and
//! writes down what is there, by the project's own numbers. It is held to `Changing` as the map is loaded, after each lamp
//! or station alone has changed, after it is back, after all have changed one by one, and after all are back.

use std::collections::BTreeSet;
use std::fmt;

use game_files::Project;
use game_files::project::{Kind, ObjectId, Stands};
use scene::draws::Level;
use scene::ids::{Bits, Column, Id};
use scene::{Changing, Condition, Event, Map, Station};

pub struct States {
    /// Of the match's beginning, of the lamp that has the most, of all lamps, and of all stations.
    shown: Vec<Shown>,
    checked: usize,
    differences: Vec<String>,
}

/// What is there, by the project's numbers.
#[derive(Clone, Debug, PartialEq)]
struct There {
    stills: Vec<bool>,
    /// By station, in its order.
    of_stations: Vec<Vec<bool>>,
    /// Of the kinds that an event can switch; another is never there.
    objects: Vec<bool>,
    /// The stills whose pieces are loose.
    loose: BTreeSet<usize>,
}

struct Shown {
    when: String,
    /// As [`THINGS`] says.
    things: [usize; 9],
    /// Surfaces, draws and triangles at each level, the loose pieces with them.
    draws: [[usize; 3]; 3],
}

const THINGS: [&str; 9] = [
    "placed models that stand",
    "placed models that are hidden",
    "loose pieces",
    "lights",
    "ambient lights",
    "moving things",
    "particles",
    "probes",
    "sets of wires",
];

fn plainly(
    project: &Project<'_>,
    broken: impl Fn(usize) -> bool,
    in_play: impl Fn(usize) -> bool,
) -> There {
    let mut there = There {
        stills: vec![true; project.stills.len()],
        of_stations: Vec::new(),
        objects: (project.objects.iter())
            .map(|object| {
                let switched = match object.kind {
                    Kind::AmbientLight { on, .. } => on,
                    Kind::EnvironmentProbe(_)
                    | Kind::Light
                    | Kind::Moving(_)
                    | Kind::Particle
                    | Kind::WireSet => true,
                    _ => false,
                };
                switched && object.stands == Stands::Always
            })
            .collect(),
        loose: BTreeSet::new(),
    };
    for (number, station) in project.rules.stations.iter().enumerate() {
        let shows = station.shows.as_ref();
        let stills = shows.map_or(0, |shows| shows.stills.len());
        there.of_stations.push(vec![in_play(number); stills]);
        for object in shows.into_iter().flat_map(|shows| &shows.objects) {
            let object = object.0 as usize;
            if !matches!(project.objects[object].kind, Kind::ObjectSound) {
                there.objects[object] = in_play(number);
            }
        }
    }
    for (number, lamp) in project.lamps.lamps.iter().enumerate() {
        let (whole, broken) = (&lamp.whole, broken(number));
        for still in &whole.stills {
            there.stills[still.0 as usize] = !broken;
        }
        for still in &lamp.broken.stills {
            there.stills[still.0 as usize] = broken;
        }
        for piece in &lamp.broken.pieces {
            there.stills[piece.still.0 as usize] = false;
            if broken {
                there.loose.insert(piece.still.0 as usize);
            }
        }
        for objects in [
            &whole.lights,
            &whole.ambient_lights,
            &whole.particles,
            &whole.probes,
        ] {
            for object in objects {
                there.objects[object.0 as usize] = !broken;
            }
        }
        for object in &lamp.broken.probes {
            there.objects[object.0 as usize] = broken;
        }
    }
    there
}

/// The same, as `changing` has it.
fn said(project: &Project<'_>, map: &Map, changing: &Changing) -> There {
    let mut objects = vec![false; project.objects.len()];
    fn put<I: Id>(objects: &mut [bool], of: &Column<I, ObjectId>, bits: &Bits<I>) {
        for (id, object) in of.iter() {
            objects[object.0 as usize] = bits.has(id);
        }
    }
    let (there, of) = (changing.there(), map.objects());
    put(&mut objects, &of.lights, &there.lights);
    put(&mut objects, &of.ambient_lights, &there.ambient_lights);
    put(&mut objects, &of.moving, &there.moving);
    put(&mut objects, &of.particles, &there.particles);
    put(&mut objects, &of.probes, &there.probes);
    put(&mut objects, &of.wires, &there.wires);
    let mut stills = (map.stills().models.iter()).map(|(still, _)| there.stills.has(still));
    There {
        stills: stills.by_ref().take(project.stills.len()).collect(),
        of_stations: (project.rules.stations.iter())
            .map(|station| {
                let shown = (station.shows.as_ref()).map_or(0, |shows| shows.stills.len());
                stills.by_ref().take(shown).collect()
            })
            .collect(),
        objects,
        loose: (changing.loose(map))
            .map(|(piece, _)| map.lamps().pieces[piece].still.row())
            .collect(),
    }
}

/// `triangles`: how many each placed model has at each level, by the plain walk, where one was made.
pub fn check(
    project: &Project<'_>,
    map: &Map,
    triangles: Option<&[[usize; 3]]>,
) -> anyhow::Result<States> {
    let first = Changing::at_first(map);
    let mut states = States {
        shown: Vec::new(),
        checked: 0,
        differences: Vec::new(),
    };
    states.compare(
        "at first",
        &said(project, map, &first),
        &plainly(project, |_| false, |_| false),
    );
    states.show("at first", map, &first, triangles);

    let mut all = first.clone();
    let most =
        (map.lamps().lamps.iter()).max_by_key(|(_, lamp)| lamp.pieces.len() + lamp.whole.len());
    for (id, _) in map.lamps().lamps.iter() {
        let name = &map.names().lamps[id];
        let mut one = first.clone();
        one.apply(map, Event::Lamp(id, Condition::Broken))?;
        let when = format!("{name} broken");
        states.compare(
            &when,
            &said(project, map, &one),
            &plainly(project, |number| number == id.row(), |_| false),
        );
        if most.is_some_and(|(most, _)| most == id) {
            states.show(&when, map, &one, triangles);
        }
        one.apply(map, Event::Lamp(id, Condition::Whole))?;
        states.same(&format!("{name} whole again"), &one, &first);
        all.apply(map, Event::Lamp(id, Condition::Broken))?;
    }
    if most.is_some() {
        states.compare(
            "all broken",
            &said(project, map, &all),
            &plainly(project, |_| true, |_| false),
        );
        states.show("all broken", map, &all, triangles);
        for (id, _) in map.lamps().lamps.iter() {
            all.apply(map, Event::Lamp(id, Condition::Whole))?;
        }
        states.same("all whole again", &all, &first);
    }

    for (id, _) in map.stations().iter() {
        let mut one = first.clone();
        one.apply(map, Event::Station(id, Station::InPlay))?;
        let when = format!("station {} in play", id.row());
        states.compare(
            &when,
            &said(project, map, &one),
            &plainly(project, |_| false, |number| number == id.row()),
        );
        one.apply(map, Event::Station(id, Station::Away))?;
        states.same(&format!("station {} away again", id.row()), &one, &first);
        all.apply(map, Event::Station(id, Station::InPlay))?;
    }
    if map.stations().rows().iter().any(|shows| !shows.is_empty()) {
        let when = "all stations";
        states.compare(
            when,
            &said(project, map, &all),
            &plainly(project, |_| false, |_| true),
        );
        states.show(when, map, &all, triangles);
    }
    Ok(states)
}

impl States {
    fn compare(&mut self, when: &str, said: &There, plain: &There) {
        self.checked += 1;
        if said != plain {
            let off = |said: &[bool], plain: &[bool]| {
                (said.iter().zip(plain))
                    .position(|(said, plain)| said != plain)
                    .map_or("none".to_owned(), |number| number.to_string())
            };
            self.differences.push(format!(
                "{when}: first other still {}, of stations {}, first other object {}, loose {:?}, plainly {:?}",
                off(&said.stills, &plain.stills),
                off(&said.of_stations.concat(), &plain.of_stations.concat()),
                off(&said.objects, &plain.objects),
                said.loose,
                plain.loose,
            ));
        }
    }

    fn same(&mut self, when: &str, now: &Changing, first: &Changing) {
        self.checked += 1;
        if now != first {
            self.differences
                .push(format!("{when}: not as the match began"));
        }
    }

    fn show(
        &mut self,
        when: &str,
        map: &Map,
        changing: &Changing,
        triangles: Option<&[[usize; 3]]>,
    ) {
        let loose: BTreeSet<_> = (changing.loose(map))
            .map(|(piece, _)| map.lamps().pieces[piece].still)
            .collect();
        let there = changing.there();
        let seen = |still| there.stills.has(still) || loose.contains(&still);
        let mut draws = [[0; 3]; 3];
        for (level, draws) in Level::ALL.into_iter().zip(&mut draws) {
            for group in map.draws().groups() {
                let rows = map.draws().rows_of(group).iter();
                let count = rows.filter(|still| seen(**still)).count();
                if group.levels.has(level) && count > 0 {
                    let mesh = &map.geometry().meshes[group.mesh];
                    draws[0] += count;
                    draws[1] += 1;
                    draws[2] += count * mesh.index_count as usize / 3;
                }
            }
            if let Some(triangles) = triangles {
                let plain: usize = (map.stills().models.iter())
                    .filter(|(still, _)| seen(*still))
                    .map(|(still, _)| triangles[still.row()][level as usize])
                    .sum();
                if plain != draws[2] {
                    let drawn = draws[2];
                    let what = format!("{when}, {level:?}: {plain} triangles, {drawn} drawn");
                    self.differences.push(what);
                }
            }
        }
        let still = there.stills.count();
        self.shown.push(Shown {
            when: when.to_owned(),
            things: [
                still,
                map.stills().models.rows().len() - still,
                loose.len(),
                there.lights.count(),
                there.ambient_lights.count(),
                there.moving.count(),
                there.particles.count(),
                there.probes.count(),
                there.wires.count(),
            ],
            draws,
        });
    }

    pub fn agrees(&self) -> bool {
        self.differences.is_empty()
    }

    /// As a match begins: placed models that are hidden, and what is there of the rest.
    pub fn line(&self) -> String {
        let [_, hidden, ..] = self.shown[0].things;
        let count = self.checked;
        match self.differences.first() {
            None => format!("{hidden} hidden at first, {count} states as the table says"),
            Some(first) => format!("STATES DIFFER: {first}"),
        }
    }
}

impl fmt::Display for States {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "what is there")?;
        for shown in &self.shown {
            write!(f, "  {:>18}", shown.when)?;
        }
        let mut row = |what: &str, of: &dyn Fn(&Shown) -> usize| {
            write!(f, "\n  ")?;
            for shown in &self.shown {
                write!(f, "{:>10} ", of(shown))?;
            }
            write!(f, " {what}")
        };
        for (at, what) in THINGS.into_iter().enumerate() {
            row(what, &|shown| shown.things[at])?;
        }
        for level in Level::ALL {
            for (at, what) in ["surfaces", "draws", "triangles"].into_iter().enumerate() {
                let what = format!("{what} at level {}", level as u8);
                row(&what, &|shown| shown.draws[level as usize][at])?;
            }
        }
        for difference in self.differences.iter().take(20) {
            write!(f, "\n  {difference}")?;
        }
        match self.differences.len() {
            0 => write!(f, "\n  {} states are as the table says", self.checked),
            count => write!(f, "\n  {count} DIFFERENCES"),
        }
    }
}
