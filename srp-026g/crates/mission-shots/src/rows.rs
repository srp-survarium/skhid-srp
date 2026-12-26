//! The rows of the table of shots ([`mission_rule::Shot`]): one for each shot of each scene, in the order of the
//! scenes' names.

use std::collections::BTreeMap;

use mission::cutscene::{Cutscene, Eye, Shot};
use mission::map::Map;
use mission::things::Door;
use mission::words::CamSide;
use mission::{Metres, Name, Spot};
use mission_rule::{Beside, Height, Lens, Look, PointRow, Way};

/// Where the camera that keeps by a man stands where the file says nothing: so far from him, and so high.
const BACK_M: f32 = 3.0;
const UP_M: f32 = 1.6;
/// A close shot's camera: before his face and a little aside, at the height of his eyes.
const CLOSE_AHEAD_M: f32 = 1.2;
const CLOSE_RIGHT_M: f32 = 0.3;
const EYES_M: f32 = 1.65;
/// So high on a man a camera looks that is told to look at him.
const CHEST_M: f32 = 1.5;

/// The rows of the points that the shots' cameras and eyes name.
struct Points<'a, F> {
    map: &'a Map,
    doors: &'a BTreeMap<Name, Door>,
    of_point: F,
    /// The camera points stand from this row on, in the order of their names.
    first_camera: usize,
}

impl<F: Fn(&Name) -> Option<PointRow>> Points<'_, F> {
    fn of_camera(&self, name: &Name) -> Option<PointRow> {
        let row = self.first_camera + self.map.cameras.keys().position(|camera| camera == name)?;
        PointRow::new(u16::try_from(row).ok()?)
    }
}

/// The rows of the table of shots. `of_point` gives the row of a point of the map in the same table, and the map's
/// camera points stand in it from `first_camera` on, in the order of their names. Err: the scene that has a shot that
/// no match can show.
pub fn rows_of<'a>(
    map: &Map,
    doors: &BTreeMap<Name, Door>,
    of_point: impl Fn(&Name) -> Option<PointRow>,
    first_camera: usize,
    cutscenes: &'a BTreeMap<Name, Cutscene>,
) -> Result<Vec<mission_rule::Shot>, &'a Name> {
    let points = Points { map, doors, of_point, first_camera };
    let shots = cutscenes.iter().flat_map(|(name, cutscene)| cutscene.shots.iter().map(move |shot| (name, shot)));
    shots.map(|(name, shot)| row(&points, shot).ok_or(name)).collect()
}

/// None: it asks what no row can say.
fn row<F: Fn(&Name) -> Option<PointRow>>(points: &Points<F>, shot: &Shot) -> Option<mission_rule::Shot> {
    // No camera shows it, and no view names its row: the row only keeps the numbers of those behind it.
    if shot.eye == Eye::OwnEyes {
        return Some(mission_rule::Shot::default());
    }
    let man = |height| Height::of(height).map(Look::AtMan);
    let place = |point| (points.of_point)(point).map(Look::At);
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
        Eye::OwnEyes => return None,
        Eye::Close(_) => {
            let by = Beside::of(CLOSE_AHEAD_M, CLOSE_RIGHT_M, Height::of(EYES_M)?)?;
            (mission_rule::Eye::By(by), man(EYES_M))
        }
    };
    let look = match &shot.look {
        Some(Spot::Character(_)) => man(CHEST_M)?,
        Some(Spot::Point(point)) => place(point)?,
        Some(Spot::Crate(name)) => place(points.map.crates.get(name)?)?,
        Some(Spot::Door(name)) => place(&points.doors[name].at)?,
        // Where a thing lies is each run's own.
        Some(Spot::Thing(_)) => return None,
        None => look_unless_told?,
    };
    let from = match &shot.eye {
        Eye::Along(cameras) => cameras.first().and_then(|camera| points.map.cameras[camera].field_of_view),
        Eye::With { .. } | Eye::Close(_) | Eye::OwnEyes => None,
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
