//! Where the men of a scene stand at each of its shots, as far as its files say it, and the picture of its camera by
//! the reckoning that a player's game runs ([`scene_camera`]).
//!
//! A man stands where the scene has brought him; else at the post that his part names, or that he is given first;
//! else where the scene's players gather; else where he starts. A man whose post is a route may be at any stop of it.

use std::collections::BTreeMap;
use std::fmt;

use mission::cast::{Cast, Group, People, Routine};
use mission::cutscene::{Cutscene, Shot};
use mission::map::{Leg, Map, Position, Post, PostPlace};
use mission::story::{Deed, Step};
use mission::things::Door;
use mission::words::PostKind;
use mission::{Arrival, Name, Who};
use mission_rule::tables::{Character, Point, Tables};
use mission_rule::{PointRow, ShotRow};
use scene_camera::{Light, Man, Moment, Optics, Pose, at};

use crate::rows_of;

/// How a man holds himself, as far as a picture and a camera care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Stand,
    Sit,
    Squat,
}

impl Stance {
    /// The heights of his head and of his chest over the floor, in metres.
    pub fn head_and_chest(self) -> [f32; 2] {
        match self {
            Stance::Stand => [1.65, 1.3],
            Stance::Sit => [1.15, 0.85],
            Stance::Squat => [1.2, 0.9],
        }
    }
}

/// One man at one moment of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub who: Name,
    pub feet: [f32; 3],
    /// As a compass: 0 looks north (+z) and 90 east (+x).
    pub yaw: f32,
    pub stance: Stance,
}

impl Stood {
    pub fn as_the_camera_takes_him(&self) -> Man {
        let (east, north) = self.yaw.to_radians().sin_cos();
        let man = Man::new(self.feet, east, north);
        // one who sits or squats is looked at as low as he is
        Man { eyes: self.stance.head_and_chest()[0], ..man }
    }
}

/// The camera's picture at one moment, and the men it is taken by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub pose: Pose,
    pub followed: Option<Man>,
    pub looked_at: Option<Man>,
    pub optics: Option<Optics>,
    pub light: Option<Light>,
}

/// Why no match can show the scenes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unstageable {
    /// This scene has a shot that no row of the table of shots can say.
    Shot(Name),
    /// The points or the shots are more than a match's tables hold.
    TooMany,
}

impl fmt::Display for Unstageable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unstageable::Shot(scene) => write!(f, "the scene {scene} has a shot that no match can show"),
            Unstageable::TooMany => write!(f, "the scenes' points and shots are more than a match's tables hold"),
        }
    }
}

/// The mission's scenes with their rows, ready to be looked at.
pub struct Stage<'a> {
    pub map: &'a Map,
    pub cast: &'a Cast,
    pub cutscenes: &'a BTreeMap<Name, Cutscene>,
    tables: Tables,
}

impl<'a> Stage<'a> {
    pub fn new(
        map: &'a Map,
        doors: &BTreeMap<Name, Door>,
        cast: &'a Cast,
        cutscenes: &'a BTreeMap<Name, Cutscene>,
    ) -> Result<Stage<'a>, Unstageable> {
        let row_of = |name: &Name| {
            let row = map.points.keys().position(|point| point == name)?;
            PointRow::new(u16::try_from(row).ok()?)
        };
        let shots = rows_of(map, doors, row_of, map.points.len(), cutscenes).map_err(|name| Unstageable::Shot(name.clone()))?;
        let places = map.points.values().map(|point| point.position);
        let places = places.chain(map.cameras.values().map(|camera| camera.position));
        let points: Option<Vec<Point>> = places.map(|at| Point::at(metres(at), 0.0)).collect();
        let tables = points.and_then(|points| {
            Tables::of(Default::default(), &points, &[Character::default()], &[])?.with_shots(&shots)
        });
        let tables = tables.ok_or(Unstageable::TooMany)?;
        Ok(Stage { map, cast, cutscenes, tables })
    }

    /// The camera of the shot at this place of this scene, when `share` of its time has gone, with the men of
    /// [`Stage::men`]. None: a man it needs is not among them.
    pub fn picture(&self, scene: &Name, shot: usize, share: f32, men: &[Stood]) -> Option<Picture> {
        let before: usize = self.cutscenes.range(..scene).map(|(_, one)| one.filmed().count()).sum();
        let row = self.tables.shot(ShotRow::new(u8::try_from(before + shot).ok()?)?)?;
        let shot = self.cutscenes[scene].shot(shot);
        let man = |who: Option<&Name>| {
            who.map(|who| men.iter().find(|man| man.who == *who).map(Stood::as_the_camera_takes_him))
        };
        let about = shot.men().ok()?;
        let [followed, looked_at] = [about.followed, about.looked_at].map(man);
        let [followed, looked_at] = [followed, looked_at].map(Option::flatten);
        let when = Moment::at(share, (shot.lasts.0 * 1_000.0) as u32);
        let pose = at(&row, &self.tables, when, followed, looked_at)?;
        let optics = scene_camera::optics(&row, &self.tables, when, &pose, followed, looked_at);
        let light = scene_camera::light(&row, &self.tables, when, followed, looked_at);
        Some(Picture { pose, followed, looked_at, optics, light })
    }

    /// The side of the man of this name in the scene: of the character, or of whoever holds the part's post.
    pub fn side(&self, scene: &Name, who: &Name) -> Option<&Name> {
        let group = match self.cutscenes[scene].roles.get(who) {
            Some(post) => {
                let has_the_post = |site: &mission::map::Site| site.posts.iter().any(|one| one.name == *post);
                let (site, _) = self.map.sites.iter().find(|(_, site)| has_the_post(site))?;
                let mans_it = |group: &&Group| matches!(&group.life, Some(Routine::Site(its)) if its == site);
                self.cast.groups.values().find(mans_it)
            }
            None => self.cast.groups.values().find(|group| {
                let is_him = |people: &People| matches!(people, People::Character(one) if one.name == *who);
                group.people.iter().any(is_him)
            }),
        };
        group.map(|group| &group.side)
    }

    /// Where each man of the scene may be during the shot at this place of it; the first of each man's places is the
    /// one that a picture shows.
    pub fn men(&self, scene: &Name, shot: usize) -> Vec<Vec<Stood>> {
        let cutscene = &self.cutscenes[scene];
        let mut names: Vec<&Name> = cutscene.roles.keys().chain(&cutscene.actors).collect();
        let about = |shot| Shot::men(shot).ok().map(|men| [men.followed, men.looked_at]);
        for who in cutscene.filmed().filter_map(about).flatten().flatten() {
            if !names.contains(&who) {
                names.push(who);
            }
        }
        let mut men: Vec<Vec<Stood>> = names.iter().map(|who| self.home(cutscene, who)).collect();
        for step in cutscene.run_up_to(shot).into_iter().flat_map(|shot| &shot.steps) {
            self.moves(step, &names, &mut men);
        }
        men.retain(|places| !places.is_empty());
        men
    }

    /// Where the man is when the scene begins.
    fn home(&self, cutscene: &Cutscene, who: &Name) -> Vec<Stood> {
        let character = self.character(who);
        let post = cutscene.roles.get(who).or_else(|| character.and_then(|one| one.prefers.as_ref()));
        if let Some(post) = post.and_then(|post| self.post(post)) {
            return self.at_post(who, post);
        }
        let start = character.and_then(|one| one.starts.as_ref()).map(|start| &start.at);
        let point = cutscene.mark.as_ref().or(start);
        point.and_then(|point| self.at_point(who, point, Stance::Stand)).into_iter().collect()
    }

    fn character(&self, who: &Name) -> Option<&mission::cast::Character> {
        let people = self.cast.groups.values().flat_map(|group| &group.people);
        people
            .filter_map(|people| match people {
                People::Character(character) => Some(character),
                People::Unnamed { .. } | People::Wave { .. } => None,
            })
            .find(|character| character.name == *who)
    }

    fn post(&self, name: &Name) -> Option<&Post> {
        self.map.sites.values().flat_map(|site| &site.posts).find(|post| post.name == *name)
    }

    fn at_post(&self, who: &Name, post: &Post) -> Vec<Stood> {
        let stance = match post.kind {
            PostKind::Sit => Stance::Sit,
            PostKind::Squat => Stance::Squat,
            _ => Stance::Stand,
        };
        let mut places: Vec<Stood> = match &post.place {
            PostPlace::Point(point) => self.at_point(who, point, stance).into_iter().collect(),
            PostPlace::Route(routes) => {
                let stops = routes.first().and_then(|route| self.map.routes.get(route));
                let stops = stops.into_iter().flat_map(|route| &route.way).flat_map(|leg| match leg {
                    Leg::Stop(stop) => std::slice::from_ref(stop),
                    Leg::Fork(ways) => ways.values().next().map_or(&[][..], Vec::as_slice),
                });
                stops.filter_map(|stop| self.at_point(who, &stop.at, stance)).collect()
            }
            PostPlace::Inside => Vec::new(),
        };
        if let Some(face) = &post.face {
            for man in &mut places {
                man.yaw = self.yaw_to(man.feet, face).unwrap_or(man.yaw);
            }
        }
        places
    }

    /// None: the map has no such point.
    fn at_point(&self, who: &Name, point: &Name, stance: Stance) -> Option<Stood> {
        let point = self.map.points.get(point)?;
        let yaw = point.yaw.map_or(0.0, |yaw| yaw.0 as f32);
        Some(Stood { who: who.clone(), feet: metres(point.position), yaw, stance })
    }

    fn yaw_to(&self, from: [f32; 3], point: &Name) -> Option<f32> {
        let to = metres(self.map.points.get(point)?.position);
        Some((to[0] - from[0]).atan2(to[2] - from[2]).to_degrees())
    }

    /// `teleport`: the man is at the named point from then on. `bring` only gives a body to one who has none, as in a match.
    fn moves(&self, step: &Step, names: &[&Name], men: &mut [Vec<Stood>]) {
        let (who, point) = match step {
            Step::Deed(Deed::Teleport { who: Who::Character(who), at, black: _ }) => (who, at.first()),
            Step::Deed(Deed::Bring { who: Who::Character(who), at: Some(Arrival::Point(point)) }) => (who, Some(point)),
            Step::Sequence(steps) | Step::Beside { after: _, steps } => {
                return steps.iter().for_each(|step| self.moves(step, names, men));
            }
            _ => return,
        };
        let is_brought = matches!(step, Step::Deed(Deed::Bring { .. }));
        for (name, places) in names.iter().zip(men) {
            if *name == who && (places.is_empty() || !is_brought) {
                places.clear();
                places.extend(point.and_then(|point| self.at_point(who, point, Stance::Stand)));
            }
        }
    }
}

fn metres(at: Position) -> [f32; 3] {
    [at.x, at.y, at.z].map(|metres| metres as f32)
}
