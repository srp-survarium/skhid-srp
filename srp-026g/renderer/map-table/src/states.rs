// SPDX-License-Identifier: GPL-3.0-or-later
//! What is there as a match begins and after its lamps break, and whether [`Changing`] says the same as a plain
//! reading of the project's table.
//!
//! The plain way keeps no state: it goes over the whole table for a set of broken lamps and writes down what is there,
//! by the project's own numbers. It is held to `Changing` as the match begins, after each lamp alone has broken, after it
//! is whole again, after all have broken one by one, and after all are whole again.

use std::collections::BTreeSet;
use std::fmt;

use game_files::Project;
use scene::draws::Level;
use scene::ids::{Bits, Column, Id};
use scene::{Changing, Condition, Event, Map};

pub struct States {
    /// Of the match's beginning, of the lamp that has the most, and of all.
    shown: Vec<Shown>,
    checked: usize,
    differences: Vec<String>,
}

/// What is there, by the project's numbers.
#[derive(Clone, Debug, PartialEq)]
struct There {
    stills: Vec<bool>,
    /// Every kind of object; one that no lamp can have is always there.
    objects: Vec<bool>,
    /// The stills whose pieces are loose.
    loose: BTreeSet<usize>,
}

struct Shown {
    when: String,
    /// Placed models, hidden ones, loose pieces, lights, ambient lights, particles, probes.
    things: [usize; 7],
    /// Surfaces, draws and triangles at each level, the loose pieces with them.
    draws: [[usize; 3]; 3],
}

fn plainly(project: &Project<'_>, broken: impl Fn(usize) -> bool) -> There {
    let mut there = There {
        stills: vec![true; project.stills.len()],
        objects: vec![true; project.objects.len()],
        loose: BTreeSet::new(),
    };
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
    let mut objects = vec![true; project.objects.len()];
    fn put<I: Id>(
        objects: &mut [bool],
        of: &Column<I, game_files::project::ObjectId>,
        bits: &Bits<I>,
    ) {
        for (id, object) in of.iter() {
            objects[object.0 as usize] = bits.has(id);
        }
    }
    let of = map.objects();
    put(&mut objects, &of.lights, changing.lights());
    put(&mut objects, &of.ambient_lights, changing.ambient_lights());
    put(&mut objects, &of.particles, changing.particles());
    put(&mut objects, &of.probes, changing.probes());
    There {
        stills: (map.stills().models.iter())
            .map(|(still, _)| changing.stills().has(still))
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
        &plainly(project, |_| false),
    );
    states.show("at first", map, &first, triangles);

    let mut all = first.clone();
    let most = (map.lamps().lamps.iter())
        .max_by_key(|(_, lamp)| lamp.broken.pieces.len() + lamp.whole.stills.len());
    for (id, _) in map.lamps().lamps.iter() {
        let name = &map.names().lamps[id];
        let mut one = first.clone();
        one.apply(map, Event::Lamp(id, Condition::Broken))?;
        let when = format!("{name} broken");
        states.compare(
            &when,
            &said(project, map, &one),
            &plainly(project, |number| number == id.row()),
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
            &plainly(project, |_| true),
        );
        states.show("all broken", map, &all, triangles);
        for (id, _) in map.lamps().lamps.iter() {
            all.apply(map, Event::Lamp(id, Condition::Whole))?;
        }
        states.same("all whole again", &all, &first);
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
                "{when}: first other still {}, first other object {}, loose {:?}, plainly {:?}",
                off(&said.stills, &plain.stills),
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
        let seen = |still| changing.stills().has(still) || loose.contains(&still);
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
        let still = changing.stills().count();
        self.shown.push(Shown {
            when: when.to_owned(),
            things: [
                still,
                map.stills().models.rows().len() - still,
                loose.len(),
                changing.lights().count(),
                changing.ambient_lights().count(),
                changing.particles().count(),
                changing.probes().count(),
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
        for (at, what) in [
            "placed models that stand",
            "placed models that are hidden",
            "loose pieces",
            "lights",
            "ambient lights",
            "particles",
            "probes",
        ]
        .into_iter()
        .enumerate()
        {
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
