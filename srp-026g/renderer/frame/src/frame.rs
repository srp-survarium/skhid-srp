// SPDX-License-Identifier: GPL-3.0-or-later
use std::ops::Range;

use scene::Map;
use scene::draws::{Group, Level};
use scene::ids::{Bits, Id, StillId};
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
    pub show: Show,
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
    colours: Box<[u32]>,
}

/// One instanced draw.
#[derive(Clone, Debug)]
struct Draw {
    /// Its place in the map's groups.
    group: usize,
    /// Its part of the instances, not empty.
    instances: Range<u32>,
}

impl Frame {
    /// The first picture. Nothing in it has moved.
    pub fn new(map: &Map, there: &Bits<StillId>, shot: Shot) -> Self {
        let stills = map.stills().models.rows().len();
        let mut frame = Self {
            shot,
            view: shot.camera.view(&shot.camera),
            seen: vec![None; stills].into(),
            instances: Vec::with_capacity(map.draws().rows().len()),
            draws: Vec::with_capacity(map.draws().groups().len()),
            colours: vec![0; stills].into(),
        };
        frame.next(map, there, shot);
        frame
    }

    /// The picture after this one.
    pub fn next(&mut self, map: &Map, there: &Bits<StillId>, shot: Shot) {
        self.view = shot.camera.view(&self.shot.camera);
        self.shot = shot;
        self.see(map, there);
        self.list(map);
        self.colour(map);
    }

    fn see(&mut self, map: &Map, there: &Bits<StillId>) {
        let Shot { camera, detail, .. } = self.shot;
        let (stills, rules) = (map.stills(), map.rules());
        let boxes = &stills.boxes;
        self.seen.fill(None);
        camera.frustum().touch(
            boxes.middle.each_ref().map(|column| column.rows()),
            boxes.half.each_ref().map(|column| column.rows()),
            |number| {
                let still = stills.models.id(number).expect("every model has a box");
                if there.has(still) {
                    let rule = &rules[stills.models[still]];
                    self.seen[number] = Some(level(rule, &boxes.of(still), &camera, detail));
                }
            },
        );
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

    fn colour(&mut self, map: &Map) {
        let models = map.stills().models.rows();
        for (number, colour) in self.colours.iter_mut().enumerate() {
            *colour = match self.shot.show {
                Show::Still => colours::of_number(number),
                Show::Model => colours::of_number(models[number].row()),
                Show::Level => self.seen[number].map_or(0, colours::of_level),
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

    /// Of each placed model. Only the views that colour by it read them.
    pub fn colours(&self) -> &[u32] {
        &self.colours
    }
}
