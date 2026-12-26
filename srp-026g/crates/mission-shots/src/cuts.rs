//! How a scene's picture goes from shot to shot: straight, or through black.

use std::fmt;

use mission::cutscene::Eye;
use mission::Name;
use mission::story::{Deed, Step};
use mission::{Arrival, Who};

use crate::stage::Stage;

/// So near the next camera place may be for a cut straight to it: the textures there are sharp already.
pub const NEAR_M: f32 = 3.0;
/// Two shots whose camera stands so near one place are seen from the same camera.
const SAME_CAMERA_M: f32 = 0.5;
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
    /// To or from a shot through each player's own eyes, who stands where the scene is.
    OwnEyes,
}

/// A cut that would be seen: the shot has to be written `through=black`.
#[derive(Clone, Debug, PartialEq)]
pub enum CutFault {
    /// The shot brings a man elsewhere, who would jump in view.
    Moves(Name),
    /// The camera goes far after a shot too short to ask for the next place.
    TooSoon { metres: f32, seconds: f64 },
}

/// The cut to each shot of the scene, in the shots' order: the first that no match can make, of all the forms in
/// which the scene has the shot, and else that of its first.
pub fn cuts(stage: &Stage, scene: &Name) -> Vec<Result<Cut, CutFault>> {
    let cutscene = &stage.cutscenes[scene];
    let forms: Vec<Vec<usize>> = cutscene.forms().map(|actors| cutscene.shown(actors).iter().map(|(place, _)| *place).collect()).collect();
    let judged = |place: usize| {
        let before = forms.iter().filter_map(|shown| {
            let at = shown.iter().position(|one| *one == place)?;
            Some(at.checked_sub(1).map(|before| shown[before]))
        });
        let mut judged = before.map(|before| cut(stage, scene, before, place));
        let first = judged.next().unwrap_or(Ok(Cut::Begins));
        first.and_then(|first| judged.find_map(Result::err).map_or(Ok(first), Err))
    };
    (0..cutscene.shots.len()).map(judged).collect()
}

fn cut(stage: &Stage, scene: &Name, before: Option<usize>, place: usize) -> Result<Cut, CutFault> {
    let shots = &stage.cutscenes[scene].shots;
    let Some(before) = before else {
        return Ok(Cut::Begins);
    };
    if shots[place].through_black {
        return Ok(Cut::Asked);
    }
    // One who is moved while the shot runs jumps in view.
    if let Some(who) = shots[place].steps.iter().filter(|step| is_run_later(step)).find_map(brought) {
        return Err(CutFault::Moves(who.clone()));
    }
    let moved_at_the_cut = shots[place].steps.iter().filter(|step| !is_run_later(step)).find_map(brought);
    if [before, place].into_iter().any(|shot| shots[shot].eye == Eye::OwnEyes) {
        return moved_at_the_cut.map_or(Ok(Cut::OwnEyes), |who| Err(CutFault::Moves(who.clone())));
    }
    let eye = |shot: usize, share| {
        let men: Vec<_> = stage.men(scene, shot).into_iter().filter_map(|places| places.into_iter().next()).collect();
        stage.picture(scene, shot, share, &men).map(|picture| picture.pose.eye)
    };
    let metres = match (eye(before, 1.0), eye(place, 0.0)) {
        (Some(from), Some(to)) => (to - from).length(),
        // A man who is nowhere: the checker tells that by itself.
        _ => 0.0,
    };
    // One who is moved in the same instant as the picture changes to another camera is not seen to jump; from
    // the same camera he is.
    if let Some(who) = moved_at_the_cut.filter(|_| metres < SAME_CAMERA_M) {
        return Err(CutFault::Moves(who.clone()));
    }
    let seconds = shots[before].lasts.0;
    match (metres <= NEAR_M, seconds >= ASKED_AHEAD_S) {
        (true, _) => Ok(Cut::Near { metres }),
        (false, true) => Ok(Cut::AskedAhead { metres, seconds }),
        (false, false) => Err(CutFault::TooSoon { metres, seconds }),
    }
}

/// Whether the step is one of those that run beside the shot or one after another, and not one of those
/// that are done as the shot begins.
fn is_run_later(step: &Step) -> bool {
    matches!(step, Step::Sequence(_) | Step::Beside { .. })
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
            Cut::OwnEyes => write!(f, "direct: to or from each player's own eyes"),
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
