//! Whether each shot of a short scene shows what it is for, by the map's solid things: the camera's eye stands high
//! enough over the ground and clear of walls, no wall hides the man whom the shot names or the place it looks at, and
//! he is in the picture. The camera is walked through the whole shot, by the reckoning that a player's game runs.

mod film;
pub(crate) use film::Remark;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::Duration;

use mission::map::Position;
use mission::reading::reading_time;
use mission::{Name, Spot, Text};
use mission_shots::{Picture, Stage, Stood, cuts};

use crate::files::{File, FileFault, Sources};
use crate::reach::Floors;
use crate::scenes::scenes;

/// So far over the ground the camera's eye stands at the least.
const EYE_OVER_GROUND_M: f64 = 1.5;
/// So far at the least where the author says that the camera of a shot is low on purpose (`low-camera=#true`).
const LOW_EYE_OVER_GROUND_M: f64 = 0.25;
/// So near to a solid thing it does not come.
const CLEAR_M: f64 = 0.3;
/// A place that is looked at may be hidden for so much of the way to it: by the thing that stands there itself.
const AT_THE_PLACE_M: f64 = 1.0;
/// So high over a place on the floor the look at it is asked for.
const OVER_A_PLACE_M: f64 = 0.5;
/// The share of the picture's height that lies between the two black bars.
const BETWEEN_BARS: f32 = 0.72;
/// The top of a man's head, helmet and all, over the point of it that the camera reckons with; a character
/// whose hair or hood stands higher says so himself (`head-top=`).
const OVER_HIS_HEAD_M: f32 = 0.18;
/// The picture's width to its height.
const WIDE: f32 = 16.0 / 9.0;
/// The moments of a shot that are looked at: its beginning, its end and so many even steps between.
const STEPS: u8 = 8;
/// The moments of a low shot: nearer to one another, for so near the ground a small thing is in the way of the move.
const LOW_STEPS: u8 = 32;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unframed {
    /// Lower than a camera stands.
    Low,
    /// Lower than even a low camera may.
    TooLow,
    InWall,
    /// The camera's eye is below solid ground (nothing below it, solid surface above it).
    UnderGround,
    /// A wall stands between the camera and the man.
    Hidden(Name),
    OutOfPicture(Name),
    /// A black bar or the picture's edge cuts the head of a man whom the shot names or holds sharp.
    HeadCut(Name),
    /// A wall stands between the camera and the place that the shot looks at.
    PlaceHidden(Name),
    Nobody(Name),
    Stage(mission_shots::Unstageable),
    Cut(mission_shots::CutFault),
}

/// What is wrong with the shots, each at its shot's line, and how the picture goes from each shot to the next.
#[derive(Default)]
pub(crate) struct Framing {
    pub faults: Vec<FileFault>,
    pub cuts: Vec<FileFault>,
    /// What an editor would say of the shots.
    pub film: Vec<FileFault>,
}

pub(crate) fn answer(sources: &Sources, floors: &dyn Floors) -> Framing {
    let scenes = scenes(sources);
    let mut framing = Framing::default();
    let lines: Vec<SceneLines> = shot_lines(sources).collect();
    let tops = head_tops(sources);
    let stage = match Stage::new(&scenes.map, &scenes.doors, &scenes.cast, &scenes.cutscenes) {
        Ok(stage) => stage,
        Err(why) => {
            let first = lines.first().map(|(file, _, line, _)| file.fault(*line, Unframed::Stage(why)));
            framing.faults.extend(first);
            return framing;
        }
    };
    for (file, scene, _, shots) in &lines {
        for (place, (&(line, low), cut)) in shots.iter().zip(cuts(&stage, scene)).enumerate() {
            // Through his own eyes a player sees what he sees: no camera of the map's to judge.
            let is_own_eyes = stage.cutscenes[scene].shots[place].eye == mission::cutscene::Eye::OwnEyes;
            let found = if is_own_eyes { Vec::new() } else { shot_faults(&stage, floors, &tops, scene, place, low) };
            framing.faults.extend(found.into_iter().map(|what| file.fault(line, what)));
            match cut {
                Ok(cut) => framing.cuts.push(file.fault(line, Told(cut))),
                Err(why) => framing.faults.push(file.fault(line, Unframed::Cut(why))),
            }
            let shot = &stage.cutscenes[scene].shots[place];
            let needs = shot.camera_time(&read_for).as_secs_f32();
            framing.film.extend(film::remarks(&stage, scene, place, needs).into_iter().map(|what| file.fault(line, what)));
        }
    }
    of_topic_shots(sources, floors, &stage, &tops, &lines, &mut framing);
    framing
}

/// The shots of the topics of the talks that the scenes open, each told at its line in the talk's file. No cut of
/// theirs is judged: they follow no shot of the run.
fn of_topic_shots(
    sources: &Sources,
    floors: &dyn Floors,
    stage: &Stage,
    tops: &HeadTops,
    scenes: &[SceneLines],
    framing: &mut Framing,
) {
    let talks: Vec<(&File, Name, Name, u32, bool)> = topic_shot_lines(sources).collect();
    for (_, scene, ..) in scenes {
        let cutscene = &stage.cutscenes[scene];
        for (file, talk, topic, line, low) in &talks {
            let Some((place, shot)) = cutscene.topic_shot(talk, topic) else {
                continue;
            };
            let found = shot_faults(stage, floors, tops, scene, place, *low);
            framing.faults.extend(found.into_iter().map(|what| file.fault(*line, what)));
            let needs = shot.camera_time(&read_for).as_secs_f32();
            framing.film.extend(film::remarks(stage, scene, place, needs).into_iter().map(|what| file.fault(*line, what)));
        }
    }
}

/// Of the characters that say how high their head is (`head-top=`), each with it.
type HeadTops = Vec<(Name, f64)>;

fn head_tops(sources: &Sources) -> HeadTops {
    let files = sources.files().iter().filter(|file| file.checked.block() == "cast");
    let groups = files.flat_map(|file| file.checked.lines().any("group"));
    let characters = groups.flat_map(|group| group.block().all("character"));
    characters.filter_map(|line| Some((line.one("id"), line.at_most_one("head-top")?))).collect()
}

/// Of each topic with a shot: its talk's file, the talk, the topic, the shot's line and whether it is low on purpose.
fn topic_shot_lines(sources: &Sources) -> impl Iterator<Item = (&File, Name, Name, u32, bool)> {
    let files = sources.files().iter().filter(|file| file.checked.block() == "talk-file");
    files.flat_map(|file| {
        let talks = file.checked.lines().any("talk");
        talks.flat_map(move |talk| {
            let topics = talk.block().all("topic");
            topics.filter_map(move |topic| {
                let shot = topic.block().at_most_once("shot")?;
                Some((file, talk.one("id"), topic.one("id"), shot.node.line, shot.flag("low-camera")))
            })
        })
    })
}

type SceneLines<'a> = (&'a File, Name, u32, Vec<(u32, bool)>);

/// Of each scene: its file, its name, its line, and of each of its shots the line and whether it is low on purpose.
fn shot_lines(sources: &Sources) -> impl Iterator<Item = SceneLines<'_>> {
    let files = sources.files().iter().filter(|file| file.checked.block() == "scene-file");
    files.flat_map(|file| {
        file.checked.lines().any("cutscene").map(move |line| {
            let shots = line.block().all("shot").map(|shot| (shot.node.line, shot.flag("low-camera"))).collect();
            (file, line.one("id"), line.node.line, shots)
        })
    })
}

/// Each thing that is wrong with the shot, once.
fn shot_faults(
    stage: &Stage,
    floors: &dyn Floors,
    tops: &HeadTops,
    scene: &Name,
    place: usize,
    low: bool,
) -> Vec<Unframed> {
    let (over_ground, too_low, steps) = match low {
        true => (LOW_EYE_OVER_GROUND_M, Unframed::TooLow, LOW_STEPS),
        false => (EYE_OVER_GROUND_M, Unframed::Low, STEPS),
    };
    let mut faults = Vec::new();
    let men = stage.men(scene, place);
    // A topic's shot stands after those of the scene's own run.
    let shot = stage.cutscenes[scene].shot(place);
    let looked_at = match &shot.look {
        Some(Spot::Point(point)) => stage.map.points.get(point).map(|at| (point, at.position)),
        _ => None,
    };
    // Every man who is named, at every stop where he may be, with the others at their first.
    let firsts: Vec<Stood> = men.iter().map(|places| places[0].clone()).collect();
    let mut casts = vec![firsts.clone()];
    for (man, places) in men.iter().enumerate() {
        casts.extend(places.iter().skip(1).map(|other| {
            let mut all = firsts.clone();
            all[man] = other.clone();
            all
        }));
    }
    let named: Vec<&Name> = match &shot.eye {
        mission::cutscene::Eye::With { who, .. } | mission::cutscene::Eye::Close(who) => vec![who],
        mission::cutscene::Eye::Along(_) | mission::cutscene::Eye::OwnEyes => Vec::new(),
    };
    let named = named.into_iter().chain(match &shot.look {
        Some(Spot::Character(who)) => Some(who),
        _ => None,
    });
    let named: Vec<&Name> = named.collect();
    // whose face the focus is on: his head is what the shot shows of him
    let sharp = [&shot.film.focus, &shot.film.focus_to].into_iter().filter_map(|spot| match spot {
        Some(Spot::Character(who)) => Some(who),
        _ => None,
    });
    let faces: Vec<&Name> = named.iter().copied().chain(sharp).collect();
    let mut add = |fault| {
        if !faults.contains(&fault) {
            faults.push(fault);
        }
    };
    for cast in &casts {
        let mut before = None;
        for step in 0..=steps {
            let share = f32::from(step) / f32::from(steps);
            let Some(picture) = stage.picture(scene, place, share, cast) else {
                named.iter().filter(|who| !cast.iter().any(|man| man.who == ***who)).for_each(|who| {
                    add(Unframed::Nobody((*who).clone()));
                });
                continue;
            };
            let eye = position(picture.pose.eye.x, picture.pose.eye.y, picture.pose.eye.z);
            let below = Position { y: eye.y - over_ground + 0.01, ..eye };
            if floors.meets(eye, below).is_some() {
                add(too_low.clone());
            }
            let far_below = Position { y: eye.y - 20.0, ..eye };
            let far_above = Position { y: eye.y + 20.0, ..eye };
            if floors.meets(eye, far_below).is_none()
                && floors.meets(far_above, eye).is_some_and(|hit| hit.y > eye.y + 0.05)
            {
                add(Unframed::UnderGround);
            }
            // the way from the moment before: a low camera may not go through what stands between two moments
            let through = before.replace(eye).is_some_and(|before| low && floors.meets(before, eye).is_some());
            if through || is_near_a_wall(floors, eye, low) {
                add(Unframed::InWall);
            }
            for man in cast.iter().filter(|man| faces.contains(&&man.who)) {
                let [head, chest] = man.stance.head_and_chest();
                let [head, chest] = [head, chest].map(|up| {
                    let [x, y, z] = man.feet;
                    position(x, y + up, z)
                });
                let top = tops.iter().find(|(who, _)| *who == man.who).map_or(f64::from(OVER_HIS_HEAD_M), |&(_, top)| top);
                let over = Position { y: head.y + top, ..head };
                // a face that the focus passes to need not be in the picture before it does
                let is_held = named.contains(&&man.who);
                if is_held && floors.meets(eye, head).is_some() {
                    add(Unframed::Hidden(man.who.clone()));
                }
                if is_held && (!is_in_picture(&picture, head) || !is_in_picture(&picture, chest)) {
                    add(Unframed::OutOfPicture(man.who.clone()));
                } else if is_in_picture(&picture, chest) && !is_in_picture(&picture, over) {
                    add(Unframed::HeadCut(man.who.clone()));
                }
            }
            if let Some((point, at)) = looked_at {
                let at = Position { y: at.y + OVER_A_PLACE_M, ..at };
                let far = distance(eye, at);
                let met = floors.meets(eye, at);
                if met.is_some_and(|met| distance(eye, met) < far - AT_THE_PLACE_M) {
                    add(Unframed::PlaceHidden(point.clone()));
                }
            }
        }
    }
    faults
}

/// How long a line stays, by its longest form in the language it is written in.
fn read_for(line: &Text) -> Duration {
    let forms = line.forms(|_| "7".to_owned());
    Duration::from_secs(forms.iter().map(|words| reading_time(words)).max().unwrap_or(0))
}

fn is_near_a_wall(floors: &dyn Floors, eye: Position, low: bool) -> bool {
    let Position { x, y, z } = eye;
    let around = [
        (x + CLEAR_M, y, z),
        (x - CLEAR_M, y, z),
        (x, y + CLEAR_M, z),
        (x, y, z + CLEAR_M),
        (x, y, z - CLEAR_M),
    ];
    let hit = around.into_iter().any(|(x, y, z)| floors.meets(eye, Position { x, y, z }).is_some());
    // Low cameras are intentionally allowed down to LOW_EYE_OVER_GROUND_M (0.25 m < CLEAR_M 0.30 m);
    // Unframed::UnderGround separately catches eyes below solid terrain.
    hit || (!low && floors.meets(eye, Position { x, y: y - CLEAR_M, z }).is_some())
}

fn is_in_picture(picture: &Picture, at: Position) -> bool {
    let pose = &picture.pose;
    let way = [at.x - f64::from(pose.eye.x), at.y - f64::from(pose.eye.y), at.z - f64::from(pose.eye.z)];
    let [x, y, z] = way.map(|metres| metres as f32);
    let view = mission_shots::view(pose.eye, pose.forward);
    let along = |row: usize| x * view[row * 4] + y * view[row * 4 + 1] + z * view[row * 4 + 2];
    let [right, up, ahead] = [along(0), along(1), along(2)];
    let half_high = (pose.fov / 2.0).to_radians().tan() * ahead;
    ahead > 0.0 && up.abs() <= half_high * BETWEEN_BARS && right.abs() <= half_high * WIDE
}

fn position(x: f32, y: f32, z: f32) -> Position {
    Position { x: x.into(), y: y.into(), z: z.into() }
}

fn distance(a: Position, b: Position) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// A cut as it is told to the author.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Told(pub mission_shots::Cut);

impl fmt::Display for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Display for Unframed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unframed::Low => write!(
                f,
                "the camera comes lower than {EYE_OVER_GROUND_M} m over the ground (a shot that is meant to be so low \
                 says low-camera=#true)"
            ),
            Unframed::TooLow => {
                write!(f, "the camera of this low shot comes lower than {LOW_EYE_OVER_GROUND_M} m over the ground")
            }
            Unframed::InWall => write!(f, "the camera comes within {CLEAR_M} m of a wall or another solid thing"),
            Unframed::UnderGround => write!(f, "the camera's eye is under the ground"),
            Unframed::Hidden(who) => write!(f, "a wall or another solid thing hides {who} from the camera"),
            Unframed::OutOfPicture(who) => write!(f, "{who} is not in the picture"),
            Unframed::HeadCut(who) => write!(f, "the black bars or the picture's edge cut the head of {who}"),
            Unframed::PlaceHidden(point) => write!(f, "a wall or another solid thing hides '{point}' from the camera"),
            Unframed::Nobody(who) => write!(f, "nothing in the files says where {who} stands"),
            Unframed::Stage(why) => why.fmt(f),
            Unframed::Cut(why) => why.fmt(f),
        }
    }
}
