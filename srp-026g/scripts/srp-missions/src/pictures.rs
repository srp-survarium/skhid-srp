//! The pictures and the film of a mission's short scenes, without the game. Where the men stand and the camera is
//! comes from [`mission_shots`], as a match reckons it; `preview/render.py` draws it over the map's own models.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use clap::Args;
use mission::cutscene::{BLACK_FOR, Shot};
use mission::reading::reading_time;
use mission::story::{Deed, Step};
use mission::{Name, Text};
use mission_content::{Scenes, scenes};
use mission_shots::{Stage, Stance};
use serde_json::{Value, json};

use crate::folder::Unusable;
use crate::given::Given;
use crate::refusal::Refusal;

/// The picture's width and height.
const SIZE: [u32; 2] = [1280, 720];
/// The pictures of a second of a film.
const FILM_RATE: u32 = 8;
/// The moments of a shot that a preview shows, by name and share of its time.
const MOMENTS: [(&str, f32); 3] = [("start", 0.0), ("middle", 0.5), ("end", 1.0)];

#[derive(Args)]
pub struct Drawing {
    /// The short scene; all of the mission's where none is named.
    scene: Option<String>,
    /// Where the list of frames and the pictures go.
    #[arg(long, value_name = "FOLDER")]
    to: PathBuf,
    /// The folder of the 0.26g game with resources.db. Without it only the list of frames is written.
    #[arg(long, value_name = "FOLDER")]
    game: Option<PathBuf>,
    /// Files of the map that the game does not have yet, at their game paths.
    #[arg(long, value_name = "FOLDER")]
    over: Option<PathBuf>,
    /// The Python that draws; it needs numpy and Pillow.
    #[arg(long, value_name = "PROGRAM", default_value = "python")]
    python: PathBuf,
}

/// Stills of each shot, or with `film` a film of each scene.
pub fn draw(given: &Given, drawing: &Drawing, film: bool) -> Result<String, Refusal> {
    let (sources, _) = given.read()?;
    let Scenes { map, doors, cast, cutscenes } = scenes(&sources);
    let stage = Stage::new(&map, &doors, &cast, &cutscenes).map_err(Refusal::Unstageable)?;
    let chosen: Vec<&Name> = match &drawing.scene {
        Some(scene) => {
            let found = cutscenes.keys().find(|name| name.as_str() == scene);
            vec![found.ok_or_else(|| Refusal::NoScene(scene.clone()))?]
        }
        None => cutscenes.keys().collect(),
    };
    let mut frames = Vec::new();
    for scene in chosen {
        for (place, shot) in cutscenes[scene].shots.iter().enumerate() {
            let taken = Taken { stage: &stage, scene, place, lasts: shot.camera_time(&read_for).as_secs_f32() };
            if film {
                let from_black = shot.is_from_black(place);
                let black = if from_black { BLACK_FOR.duration().as_secs_f32() } else { 0.0 };
                for nth in 0..(black * FILM_RATE as f32) as u32 {
                    let mut frame = taken.frame(0.0, shot);
                    frame["black"] = json!(1.0 - 0.5 * (nth as f32 / (black * FILM_RATE as f32)).powi(4));
                    frame["film"] = json!(scene.as_str());
                    frames.push(frame);
                }
                for nth in 0..(taken.lasts * FILM_RATE as f32) as u32 {
                    let mut frame = taken.frame(nth as f32 / (taken.lasts * FILM_RATE as f32), shot);
                    frame["film"] = json!(scene.as_str());
                    frames.push(frame);
                }
            } else {
                for (moment, share) in MOMENTS {
                    let mut frame = taken.frame(share, shot);
                    frame["name"] = json!(format!("{scene}-{}-{moment}", place + 1));
                    frames.push(frame);
                }
            }
        }
    }
    let list = json!({ "project": map.project, "size": SIZE, "rate": FILM_RATE, "frames": frames });
    fs::create_dir_all(&drawing.to).map_err(Unusable::new(&drawing.to))?;
    let file = drawing.to.join(if film { "film.json" } else { "preview.json" });
    fs::write(&file, list.to_string()).map_err(Unusable::new(&file))?;
    match &drawing.game {
        Some(game) => render(drawing, &file, game),
        None => Ok(format!("the frames are listed in {}; with --game they are drawn", file.display())),
    }
}

fn render(drawing: &Drawing, list: &Path, game: &Path) -> Result<String, Refusal> {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("preview/render.py");
    let mut command = Command::new(&drawing.python);
    command.arg(renderer).arg(list).arg(game).arg(&drawing.to);
    if let Some(over) = &drawing.over {
        command.arg("--over").arg(over);
    }
    let status = command.status().map_err(Unusable::new(&drawing.python))?;
    if status.success() {
        Ok(format!("drawn into {}", drawing.to.display()))
    } else {
        Err(Refusal::NotDrawn(status))
    }
}

/// One shot of a scene as it is being listed.
struct Taken<'a> {
    stage: &'a Stage<'a>,
    scene: &'a Name,
    place: usize,
    /// In seconds.
    lasts: f32,
}

impl Taken<'_> {
    /// The frame when `share` of the shot's time has gone. A shot whose man is nowhere is black, as in a match.
    fn frame(&self, share: f32, shot: &Shot) -> Value {
        let men: Vec<_> =
            self.stage.men(self.scene, self.place).into_iter().filter_map(|places| places.into_iter().next()).collect();
        let picture = self.stage.picture(self.scene, self.place, share, &men);
        let black = if picture.is_some() { 0.0 } else { 1.0 };
        let optics = picture.and_then(|picture| picture.optics).map(|optics| [optics.focus, optics.aperture]);
        let lamp = picture.and_then(|picture| picture.light).map(|light| {
            let at = light.position;
            json!({ "at": [at.x, at.y, at.z], "colour": light.colour, "radius": light.radius })
        });
        let pose = picture.map(|picture| picture.pose);
        let (eye, forward, fov) = pose.map_or(([0.0; 3], [0.0, 0.0, 1.0], 45.0), |pose| {
            ([pose.eye.x, pose.eye.y, pose.eye.z], [pose.forward.x, pose.forward.y, pose.forward.z], pose.fov)
        });
        let men: Vec<Value> = men
            .iter()
            .map(|man| {
                let stance = match man.stance {
                    Stance::Stand => "stand",
                    Stance::Sit => "sit",
                    Stance::Squat => "squat",
                };
                let side = self.stage.side(self.scene, &man.who).map(Name::as_str);
                json!({ "id": man.who.as_str(), "side": side, "feet": man.feet, "yaw": man.yaw, "stance": stance })
            })
            .collect();
        let caption = line_at(&shot.steps, share * self.lasts);
        let mut frame =
            json!({ "eye": eye, "forward": forward, "fov": fov, "black": black, "caption": caption, "men": men });
        frame["optics"] = json!(optics);
        frame["lamp"] = json!(lamp);
        frame
    }
}

/// The line in English.
fn words(line: &Text) -> String {
    line.forms(|_| "7".to_owned()).swap_remove(0)
}

fn read_for(line: &Text) -> Duration {
    Duration::from_secs(reading_time(&words(line)))
}

/// The line that is read `at` so many seconds of a shot: its lines come one after another, and one that is placed at a
/// second from then on.
fn line_at(steps: &[Step], at: f32) -> Option<String> {
    let mut from = 0.0;
    let mut said = None;
    for step in steps {
        match step {
            Step::Deed(Deed::Say { line, .. }) => {
                if at >= from {
                    said = Some(words(line));
                }
                from += read_for(line).as_secs_f32();
            }
            Step::Wait(time) => from += time.duration().as_secs_f32(),
            Step::Beside { after, steps } => {
                let after = after.duration().as_secs_f32();
                if at >= after {
                    said = line_at(steps, at - after).or(said);
                }
            }
            _ => {}
        }
    }
    said
}
