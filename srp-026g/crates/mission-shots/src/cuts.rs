//! How a scene's picture goes from shot to shot: straight, or through black.

use std::fmt;

use mission::Name;
use mission::story::{Deed, Step};
use mission::{Arrival, Who};

use crate::stage::Stage;

/// So near the next camera place may be for a cut straight to it: the textures there are sharp already.
pub const NEAR_M: f32 = 3.0;
/// After a shot of at least so long, the next place's textures have been asked ahead.
const ASKED_AHEAD_S: f64 = 1.5;

/// How the picture comes to a shot.
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// Through black: a scene begins so.
    Begins,
    /// Through black: the file asks for it.
    Asked,
    /// Straight: the camera goes so few metres.
    Near { metres: f32 },
    /// Straight: the shot before lasts so long, in which the next place is asked ahead.
    AskedAhead { metres: f32, seconds: f64 },
}

/// A cut that would be seen: the shot has to be written `through=black`.
#[derive(Clone, Debug, PartialEq)]
pub enum CutFault {
    /// The shot brings a man elsewhere, who would jump in view.
    Moves(Name),
    /// The camera goes far after a shot too short to ask for the next place.
    TooSoon { metres: f32, seconds: f64 },
}

/// The cut to each shot of the scene, in the shots' order.
pub fn cuts(stage: &Stage, scene: &Name) -> Vec<Result<Cut, CutFault>> {
    let shots = &stage.cutscenes[scene].shots;
    (0..shots.len()).map(|place| cut(stage, scene, place)).collect()
}

fn cut(stage: &Stage, scene: &Name, place: usize) -> Result<Cut, CutFault> {
    let shots = &stage.cutscenes[scene].shots;
    if place == 0 {
        return Ok(Cut::Begins);
    }
    if shots[place].through_black {
        return Ok(Cut::Asked);
    }
    if let Some(who) = shots[place].steps.iter().find_map(brought) {
        return Err(CutFault::Moves(who.clone()));
    }
    let eye = |shot: usize, share| {
        let men: Vec<_> = stage.men(scene, shot).into_iter().filter_map(|places| places.into_iter().next()).collect();
        stage.picture(scene, shot, share, &men).map(|picture| picture.pose.eye)
    };
    let metres = match (eye(place - 1, 1.0), eye(place, 0.0)) {
        (Some(from), Some(to)) => (to - from).length(),
        // A man who is nowhere: the checker tells that by itself.
        _ => 0.0,
    };
    let seconds = shots[place - 1].lasts.0;
    match (metres <= NEAR_M, seconds >= ASKED_AHEAD_S) {
        (true, _) => Ok(Cut::Near { metres }),
        (false, true) => Ok(Cut::AskedAhead { metres, seconds }),
        (false, false) => Err(CutFault::TooSoon { metres, seconds }),
    }
}

/// The man whom the step brings to a point.
fn brought(step: &Step) -> Option<&Name> {
    match step {
        Step::Deed(Deed::Teleport { who: Who::Character(who), .. } | Deed::Bring { who: Who::Character(who), at: Some(Arrival::Point(_)) }) => {
            Some(who)
        }
        Step::Sequence(steps) | Step::Beside { after: _, steps } => steps.iter().find_map(brought),
        _ => None,
    }
}

impl fmt::Display for Cut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cut::Begins => write!(f, "through black: the scene begins"),
            Cut::Asked => write!(f, "through black: the file asks for it"),
            Cut::Near { metres } => write!(f, "direct: the camera goes {metres:.1} m"),
            Cut::AskedAhead { metres, seconds } => write!(
                f,
                "direct: the camera goes {metres:.0} m, and the shot before lasts {seconds} s, in which the next place is \
                 asked ahead"
            ),
        }
    }
}

impl fmt::Display for CutFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CutFault::Moves(who) => write!(f, "this shot brings {who} elsewhere, in view: write through=black"),
            CutFault::TooSoon { metres, seconds } => write!(
                f,
                "the camera goes {metres:.0} m after a shot of {seconds} s, too short to ask for the next place: write \
                 through=black"
            ),
        }
    }
}
