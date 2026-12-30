// SPDX-License-Identifier: GPL-3.0-or-later
use std::ops::Range;

use scene::draws::{Group, Level};
use scene::ids::{Id, LookId, StillId};
use scene::space::WorldBoxes;
use scene::{Map, There};
use shaders::present::PresentRow;
use shaders::show::Show;
use shaders::view::{Moment, Seconds, View};

use crate::camera::Camera;
use crate::colours;
use crate::level::{Detail, level};

/// What a picture is asked for with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub camera: Camera,
    pub time: Seconds,
    pub detail: Detail,
    /// `None`: the picture as the game has it.
    pub show: Option<Show>,
    /// The player's, 1 for the game's.
    pub gamma: f32,
    pub stripes: Stripes,
}

/// Over surfaces whose material asks for something that no program draws yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stripes {
    #[default]
    Drawn,
    Off,
}

/// All that a card is told for one picture. It is of one map, and goes with no other.
///
/// Its lists have room for everything on the map, so no picture allocates.
#[derive(Clone, Debug)]
pub struct Frame {
    shot: Shot,
    view: View,
    /// The level of each placed model that is there and may be in the picture.
    seen: Box<[Option<Level>]>,
    instances: Vec<u32>,
    draws: Vec<Draw>,
    paints: Vec<Paint>,
    lit: Box<[u32]>,
    colours: Box<[u32]>,
    present: PresentRow,
}

/// One instanced draw.
#[derive(Clone, Debug)]
struct Draw {
    /// Its place in the map's groups.
    group: usize,
    /// Its part of the instances, not empty.
    instances: Range<u32>,
}

/// Decals of one look that are painted one after another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paint {
    pub look: LookId,
    /// Their rows in the map. Not empty.
    pub decals: Range<u32>,
}

impl Frame {
    /// The first picture. Nothing in it has moved.
    pub fn new(map: &Map, there: &There, shot: Shot) -> Self {
        let stills = map.stills().models.rows().len();
        let mut frame = Self {
            shot,
            view: shot.camera.view(&shot.camera),
            seen: vec![None; stills].into(),
            instances: Vec::with_capacity(map.draws().rows().len()),
            draws: Vec::with_capacity(map.draws().groups().len()),
            paints: Vec::with_capacity(map.decals().rows.rows().len()),
            lit: vec![0; 2 * lit(there).count()].into(),
            colours: vec![0; stills].into(),
            present: PresentRow::as_it_is(),
        };
        frame.next(map, there, shot);
        frame
    }

    /// The picture after this one.
    pub fn next(&mut self, map: &Map, there: &There, shot: Shot) {
        self.view = shot.camera.view(&self.shot.camera);
        self.shot = shot;
        self.see(map, there);
        self.list(map);
        self.paint(map);
        for (words, &both) in self.lit.as_chunks_mut().0.iter_mut().zip(lit(there)) {
            *words = [both as u32, (both >> 32) as u32];
        }
        self.colour(map);
        self.present = match shot.show {
            None => map.weather().present(shot.gamma),
            Some(_) => PresentRow::as_it_is(),
        };
    }

    fn see(&mut self, map: &Map, there: &There) {
        let Shot { camera, detail, .. } = self.shot;
        let (stills, rules) = (map.stills(), map.rules());
        self.seen.fill(None);
        touch(&camera, &stills.boxes, |still| {
            if there.stills.has(still) {
                let rule = &rules[stills.models[still]];
                let level = level(rule, &stills.boxes.of(still), &camera, detail);
                self.seen[still.row()] = Some(level);
            }
        });
    }

    fn list(&mut self, map: &Map) {
        let draws = map.draws();
        self.instances.clear();
        self.draws.clear();
        for (group, of) in draws.groups().iter().enumerate() {
            let first = self.instances.len();
            let seen = (draws.rows_of(of).iter().map(|still| still.row()))
                .filter(|&still| self.seen[still].is_some_and(|level| of.levels.has(level)));
            self.instances.extend(seen.map(|still| still as u32));
            if self.instances.len() > first {
                // Neither is more than the map's list has, whose numbers are 32 bits long.
                let instances = first as u32..self.instances.len() as u32;
                self.draws.push(Draw { group, instances });
            }
        }
    }

    /// In the map's order, which is the one that they are painted in.
    fn paint(&mut self, map: &Map) {
        let decals = map.decals();
        self.paints.clear();
        touch(&self.shot.camera, &decals.boxes, |decal| {
            // A map has no more than `u32::MAX` of anything.
            let (row, look) = (decal.row() as u32, decals.looks[decal]);
            match self.paints.last_mut() {
                Some(last) if last.look == look && last.decals.end == row => last.decals.end += 1,
                _ => self.paints.push(Paint {
                    look,
                    decals: row..row + 1,
                }),
            }
        });
    }

    fn colour(&mut self, map: &Map) {
        let models = map.stills().models.rows();
        for (number, colour) in self.colours.iter_mut().enumerate() {
            *colour = match self.shot.show {
                Some(Show::Still) => colours::of_number(number),
                Some(Show::Model) => colours::of_number(models[number].row()),
                Some(Show::Level) => self.seen[number].map_or(0, colours::of_level),
                _ => return,
            };
        }
    }

    pub fn shot(&self) -> &Shot {
        &self.shot
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn moment(&self) -> Moment {
        Moment::at(self.shot.time)
    }

    /// How the finished picture gets onto a screen.
    pub fn present(&self) -> PresentRow {
        self.present
    }

    /// `None`: it is not there, or not in the picture.
    pub fn level(&self, still: StillId) -> Option<Level> {
        self.seen[still.row()]
    }

    /// The number of each instance's placed model.
    pub fn instances(&self) -> &[u32] {
        &self.instances
    }

    /// The groups of which something may be in the picture, in the map's order: their numbers there, and their parts of
    /// [`Self::instances`].
    pub fn draws<'map>(
        &self,
        map: &'map Map,
    ) -> impl Iterator<Item = (usize, &'map Group, Range<u32>)> + use<'_, 'map> {
        let groups = map.draws().groups();
        (self.draws.iter()).map(|draw| (draw.group, &groups[draw.group], draw.instances.clone()))
    }

    /// The decals that may be in the picture, in the order in which they are painted.
    pub fn paints(&self) -> &[Paint] {
        &self.paints
    }

    /// Which lights there are now, as `lit` in the shaders has them.
    pub fn lit(&self) -> &[u32] {
        &self.lit
    }

    /// Of each placed model. Only the views that colour by it read them.
    pub fn colours(&self) -> &[u32] {
        &self.colours
    }
}

/// A bit each: the probes, and from the next whole word on the ambient lights.
fn lit(there: &There) -> impl Iterator<Item = &u64> {
    (there.probes.words().iter()).chain(there.ambient_lights.words())
}

/// Calls `seen` with each of `boxes` that may be in the picture, in their order.
fn touch<I: Id>(camera: &Camera, boxes: &WorldBoxes<I>, mut seen: impl FnMut(I)) {
    camera.frustum().touch(
        boxes.middle.each_ref().map(|column| column.rows()),
        boxes.half.each_ref().map(|column| column.rows()),
        |number| seen(boxes.middle[0].id(number).expect("its box has the number")),
    );
}
