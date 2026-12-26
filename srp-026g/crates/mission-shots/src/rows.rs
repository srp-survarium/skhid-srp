//! The rows of the table of shots ([`mission_rule::Shot`]): one for each shot of each scene, in the order of the
//! scenes' names.

use std::collections::BTreeMap;

use mission::cutscene::{Cutscene, Eye, LampSpot, Shot, ShotLamp, ShotMen};
use mission::map::Map;
use mission::things::Door;
use mission::words::{Breathing, CamSide, LampColour, ShotEase, Softness};
use mission::{Metres, Name, Seconds, Spot};
use mission_rule::{Beside, Breath, Ease, Film, Focus, Height, Lamp, LampAt, Lens, Look, Mix, PointRow, Soft, Tenths, Way};

/// Where the camera that keeps by a man stands where the file says nothing: so far from him, and so high.
const BACK_M: f32 = 3.0;
const UP_M: f32 = 1.6;
/// A close shot's camera: before his face and a little aside, at the height of his eyes, far enough that a long lens
/// frames his head and shoulders.
const CLOSE_AHEAD_M: f32 = 1.9;
const CLOSE_RIGHT_M: f32 = 0.45;
const EYES_M: f32 = 1.65;
const CLOSE_LENS: f64 = 28.0;
/// So high on a man a close shot looks: a little under his eyes, which so stand on the upper third.
const CLOSE_LOOK_M: f32 = 1.52;
/// So high on a man a camera looks that is told to look at him.
const CHEST_M: f32 = 1.5;
/// How long a lamp takes to come on or go out, where the file says nothing.
const LAMP_FADE_S: f64 = 0.3;
/// A lamp by a man, where the file says nothing: a step before him and over his head; and how far it lights.
const LAMP_AHEAD_M: f64 = 0.8;
const LAMP_UP_M: f64 = 1.8;
const LAMP_RADIUS_M: f64 = 3.0;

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
            (mission_rule::Eye::By(by), man(CLOSE_LOOK_M))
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
    let from = shot.film.lens.or(match &shot.eye {
        Eye::Along(cameras) => cameras.first().and_then(|camera| points.map.cameras[camera].field_of_view),
        Eye::With { .. } | Eye::OwnEyes => None,
        Eye::Close(_) => Some(mission::Degrees(CLOSE_LENS)),
    });
    let lens = |degrees: f64| Lens::new(degrees.round() as u8);
    let from = match from {
        Some(degrees) => lens(degrees.0)?,
        None => mission_rule::Shot::default().lens[0],
    };
    let to = match shot.zoom {
        Some(degrees) => lens(degrees.0)?,
        None => from,
    };
    Some(mission_rule::Shot { eye, look, lens: [from, to], film: film(points, shot)? })
}

/// None: it asks what no row can say, or is about more men than a command names.
fn film<F: Fn(&Name) -> Option<PointRow>>(points: &Points<F>, shot: &Shot) -> Option<Film> {
    let men = shot.men().ok()?;
    let said = &shot.film;
    let focus = |spot: &Spot| match spot {
        Spot::Character(who) => Some(if men.followed == Some(who) { Focus::Followed } else { Focus::LookedAt }),
        Spot::Point(point) => (points.of_point)(point).map(Focus::Point),
        Spot::Crate(name) => (points.of_point)(points.map.crates.get(name)?).map(Focus::Point),
        Spot::Door(name) => (points.of_point)(&points.doors[name].at).map(Focus::Point),
        Spot::Thing(_) => None,
    };
    let tenths = |time: Option<Seconds>| match time {
        Some(time) => Tenths::of(time.0 as f32),
        None => Some(Tenths(0)),
    };
    let then = match &said.focus_to {
        Some(spot) => Some(focus(spot)?),
        None => None,
    };
    let then_at = match (then, said.focus_at) {
        (Some(_), None) => Tenths::of(shot.lasts.0 as f32 / 2.0)?,
        _ => tenths(said.focus_at)?,
    };
    let part = |part: Option<f64>| part.map_or(Some(Mix::MOST), |part| u8::try_from(part.round() as i64).ok());
    let mix = match said.mix {
        Some(mix) => Mix { music: part(mix.music)?, world: part(mix.world)? },
        None => Mix::AS_IT_IS,
    };
    Some(Film {
        ease: match said.ease {
            None | Some(ShotEase::Both) => Ease::Both,
            Some(ShotEase::In) => Ease::In,
            Some(ShotEase::Out) => Ease::Out,
            Some(ShotEase::Running) => Ease::Running,
        },
        breath: match said.breath {
            None => Breath::Near,
            Some(Breathing::Still) => Breath::Still,
            Some(Breathing::Held) => Breath::Held,
        },
        soft: match said.soft {
            None => Soft::Usual,
            Some(Softness::Sharp) => Soft::Sharp,
            Some(Softness::Less) => Soft::Less,
            Some(Softness::More) => Soft::More,
        },
        focus: match &said.focus {
            Some(spot) => focus(spot)?,
            None => Focus::Look,
        },
        then,
        then_at,
        then_over: tenths(said.focus_over)?,
        zoom_at: tenths(said.zoom_at)?,
        zoom_for: tenths(said.zoom_for)?,
        lamp: match &said.lamp {
            Some(lamp) => Some(lamp_row(points, men, lamp)?),
            None => None,
        },
        mix,
    })
}

fn lamp_row<F: Fn(&Name) -> Option<PointRow>>(points: &Points<F>, men: ShotMen, lamp: &ShotLamp) -> Option<Lamp> {
    let at = match &lamp.at {
        LampSpot::Point(point) => LampAt::Point((points.of_point)(point)?),
        LampSpot::By { who, ahead, right, up } => {
            let metres = |said: Option<Metres>, usual: f64| said.map_or(usual, |metres| metres.0) as f32;
            let up = Height::of(metres(*up, LAMP_UP_M))?;
            let beside = Beside::of(metres(*ahead, LAMP_AHEAD_M), metres(*right, 0.0), up)?;
            if men.followed == Some(who) { LampAt::Followed(beside) } else { LampAt::LookedAt(beside) }
        }
    };
    // the source that the picture names says the colour
    let colour = match lamp.colour {
        LampColour::Fire => [255, 170, 105],
        LampColour::Lamp => [255, 190, 120],
        LampColour::Moon => [150, 180, 255],
        LampColour::Cold => [215, 230, 255],
        LampColour::Goggles => [90, 255, 120],
    };
    let strength = (lamp.strength.unwrap_or(1.0) * f64::from(Lamp::PLAIN)).round() as i64;
    let radius = (lamp.radius.map_or(LAMP_RADIUS_M, |metres| metres.0) * 10.0).round() as i64;
    let time = |said: Option<Seconds>, usual: f64| Tenths::of(said.map_or(usual, |seconds| seconds.0) as f32);
    let to = match &lamp.to {
        Some(point) => Some((points.of_point)(point)?),
        None => None,
    };
    Some(Lamp {
        at,
        colour,
        strength: u8::try_from(strength).ok()?,
        radius: u8::try_from(radius).ok()?,
        on: time(lamp.on, 0.0)?,
        off: time(lamp.off, 0.0)?,
        fade: time(lamp.fade, LAMP_FADE_S)?,
        to,
    })
}
