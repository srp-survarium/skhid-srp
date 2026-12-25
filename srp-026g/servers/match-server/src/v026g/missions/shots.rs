//! The short scenes of a mission as the match's games show them: the rows of its table of shots ([`mission_rule::Shot`]),
//! one for each shot of each scene in the order of the scenes' names, and what a command says of the row that is shown.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Duration;

use ::mission::cast::Cast;
use ::mission::cutscene::{Cutscene, Eye, Shot};
use ::mission::map::Map;
use ::mission::words::CamSide;
use ::mission::{Metres, Name, Spot};
use mission_rule::{Beside, Height, Lasts, Lens, Look, Men, Place, PointRow, ShotRow, Showing, View, Way};
use mission_run::run::Camera;

use super::MenInPlaces;

/// Where the camera that keeps by a man stands where the file says nothing: so far from him, and so high.
const BACK_M: f32 = 3.0;
const UP_M: f32 = 1.6;
/// A close shot's camera: before his face and a little aside, at the height of his eyes.
const CLOSE_AHEAD_M: f32 = 1.2;
const CLOSE_RIGHT_M: f32 = 0.3;
const EYES_M: f32 = 1.65;
/// So high on a man a camera looks that is told to look at him.
const CHEST_M: f32 = 1.5;

/// The rows of the points that the shots' cameras and eyes name: the map's points in the tables' order, and behind them
/// its camera points in the order of their names.
struct Points<'a>(&'a Map);

impl Points<'_> {
    fn of_point(&self, name: &Name) -> Option<PointRow> {
        super::row_at(self.0, name)
    }

    fn of_camera(&self, name: &Name) -> Option<PointRow> {
        let row = self.0.points.len() + self.0.cameras.keys().position(|camera| camera == name)?;
        PointRow::new(u16::try_from(row).ok()?)
    }
}

/// The rows of the table of shots. Err: the scene that has a shot that no match can show.
pub(super) fn rows_of<'a>(map: &Map, cutscenes: &'a BTreeMap<Name, Cutscene>) -> Result<Vec<mission_rule::Shot>, &'a Name> {
    let points = Points(map);
    let shots = cutscenes.iter().flat_map(|(name, cutscene)| cutscene.shots.iter().map(move |shot| (name, shot)));
    shots.map(|(name, shot)| row(&points, shot).ok_or(name)).collect()
}

/// None: it asks what no row can say.
fn row(points: &Points, shot: &Shot) -> Option<mission_rule::Shot> {
    let man = |height| Height::of(height).map(Look::AtMan);
    let place = |point| points.of_point(point).map(Look::At);
    let metres = |said: Option<Metres>, usual: f32| said.map_or(usual, |metres| metres.0 as f32);
    let (eye, look_unless_told) = match &shot.eye {
        Eye::Along(cameras) => {
            let rows = cameras.iter().map(|camera| points.of_camera(camera)).collect::<Option<Vec<_>>>()?;
            (mission_rule::Eye::On(Way::through(&rows)?), None)
        }
        Eye::With { who: _, side, back, up } => {
            let back = metres(*back, BACK_M);
            let (ahead, right) = match side {
                CamSide::Behind => (-back, 0.0),
                CamSide::Before => (back, 0.0),
                CamSide::Beside => (0.0, back),
            };
            let by = Beside::of(ahead, right, Height::of(metres(*up, UP_M))?)?;
            (mission_rule::Eye::By(by), man(CHEST_M))
        }
        Eye::Close(_) => {
            let by = Beside::of(CLOSE_AHEAD_M, CLOSE_RIGHT_M, Height::of(EYES_M)?)?;
            (mission_rule::Eye::By(by), man(EYES_M))
        }
    };
    let look = match &shot.look {
        Some(Spot::Character(_)) => man(CHEST_M)?,
        Some(Spot::Point(point)) => place(point)?,
        Some(Spot::Crate(name)) => place(points.0.crates.get(name)?)?,
        // Where a thing lies is each run's own.
        Some(Spot::Thing(_)) => return None,
        None => look_unless_told?,
    };
    let from = match &shot.eye {
        Eye::Along(cameras) => cameras.first().and_then(|camera| points.0.cameras[camera].field_of_view),
        Eye::With { .. } | Eye::Close(_) => None,
    };
    let lens = |degrees: f64| Lens::new(degrees.round() as u8);
    let from = match from {
        Some(degrees) => lens(degrees.0)?,
        None => mission_rule::Shot::default().lens[0],
    };
    let to = match shot.zoom {
        Some(degrees) => lens(degrees.0)?,
        None => from,
    };
    Some(mission_rule::Shot { eye, look, lens: [from, to] })
}

/// Who is who in a match.
pub(crate) struct Meant<'a> {
    pub cast: &'a Cast,
    /// Who plays each part of the scenes that have begun.
    pub parts: &'a BTreeMap<Name, usize>,
    pub men: &'a MenInPlaces,
}

impl Meant<'_> {
    /// The match's place of the man of this name, while he has one.
    pub(crate) fn place(&self, name: &Name) -> Option<Place> {
        let man = self.parts.get(name).copied().unwrap_or_else(|| self.cast.man(name));
        Place::of_index(self.men.place_of(man)?)
    }
}

/// What the held players see at this moment of the scene of this name. A shot about a man who has no place in the match
/// is black.
pub(crate) fn view(cutscenes: &BTreeMap<Name, Cutscene>, name: &Name, camera: Camera, meant: &Meant) -> View {
    let (black, shot, lasts) = match camera {
        Camera::Own => return View::OWN,
        Camera::Black { next: None } => return View::BLACK,
        Camera::Black { next: Some(shot) } => (true, shot, cutscenes[name].shots[shot].lasts.duration()),
        Camera::Shot { shot, lasts } => (false, shot, lasts),
    };
    let shown = showing(cutscenes, name, shot, lasts, meant);
    View { black: black || shown.is_none(), shot: shown }
}

fn showing(cutscenes: &BTreeMap<Name, Cutscene>, name: &Name, shot: usize, lasts: Duration, meant: &Meant) -> Option<Showing> {
    let before: usize = cutscenes.range(..name).map(|(_, cutscene)| cutscene.shots.len()).sum();
    let row = ShotRow::new(u8::try_from(before + shot).ok()?)?;
    let shot = &cutscenes[name].shots[shot];
    let followed = match &shot.eye {
        Eye::With { who, .. } | Eye::Close(who) => Some(meant.place(who)?),
        Eye::Along(_) => None,
    };
    let looked_at = match (&shot.look, &shot.eye) {
        (Some(Spot::Character(who)), _) | (None, Eye::With { who, .. } | Eye::Close(who)) => Some(meant.place(who)?),
        _ => None,
    };
    let lasts = Lasts::of_ms(u32::try_from(lasts.as_millis()).ok()?)?;
    Some(Showing { shot: row, lasts, men: Men { followed, looked_at } })
}
