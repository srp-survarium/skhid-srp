//! What a film editor would say of a scene's shots: nothing of it stops a mission, it is told as a remark.
//!
//! Two shots of one man, one after the other, of nearly the same size from nearly the same side look like a jump of
//! the film. Two shots of two men from both sides of the line between them change which way each one looks. A focus
//! on what is not in the picture leaves all of it soft.

use std::fmt;

use mission::cutscene::Shot;
use mission::{Name, Spot};
use mission_shots::{Picture, Stage, Stood};

/// Sizes nearer to one another than this are alike.
const ALIKE_SIZES: f32 = 1.3;
/// Ways of looking nearer to one another than this, in degrees, are from one side.
const ALIKE_WAYS_DEG: f32 = 30.0;
/// The longest time of a shot: a line that needs longer is cut off.
const SHOT_AT_MOST_S: f32 = 25.5;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Remark {
    Alike(Name),
    CrossesLine(Name, Name),
    CutsALine { seconds: f32 },
    FocusOutOfPicture(Name),
    /// The lamp comes on only when the shot is over, or goes out before it has come on.
    LampNeverSeen,
}

/// What is to be said of the shot at this place of the scene. `men`: where each man stands.
pub(crate) fn remarks(stage: &Stage, scene: &Name, place: usize, seconds: f32) -> Vec<Remark> {
    let shot = stage.cutscenes[scene].shot(place);
    let mut found = Vec::new();
    if seconds > SHOT_AT_MOST_S {
        found.push(Remark::CutsALine { seconds });
    }
    if let Some(lamp) = &shot.film.lamp {
        let on = lamp.on.map_or(0.0, |on| on.0 as f32);
        if on >= seconds || lamp.off.is_some_and(|off| off.0 as f32 <= on) {
            found.push(Remark::LampNeverSeen);
        }
    }
    let picture = |place: usize, share| {
        let men: Vec<Stood> = stage.men(scene, place).into_iter().filter_map(|places| places.into_iter().next()).collect();
        stage.picture(scene, place, share, &men).map(|picture| (picture, men))
    };
    let focuses = [(shot.film.focus.as_ref(), 0.0), (shot.film.focus_to.as_ref(), 1.0)];
    for (focus, share) in focuses {
        let Some(Spot::Character(who)) = focus else { continue };
        let Some((picture, men)) = picture(place, share) else { continue };
        let man = men.iter().find(|man| man.who == *who);
        if man.is_some_and(|man| !super::is_in_picture(&picture, head_of(man))) {
            found.push(Remark::FocusOutOfPicture(who.clone()));
        }
    }
    // a cut through black may go anywhere, and a topic's shot follows no shot of the run
    let shots = &stage.cutscenes[scene].shots;
    if place == 0 || place >= shots.len() || shot.through_black {
        return found;
    }
    let (Some((before, men)), Some((after, _))) = (picture(place - 1, 1.0), picture(place, 0.0)) else {
        return found;
    };
    let (was, is) = (looks_at(&shots[place - 1]), looks_at(shot));
    let feet = |who: &Name| men.iter().find(|man| man.who == *who).map(|man| man.feet);
    match (was, is) {
        (Some(was), Some(is)) if was == is => {
            if let Some(at) = feet(is)
                && is_alike(&before, &after, at)
            {
                found.push(Remark::Alike(is.clone()));
            }
        }
        (Some(was), Some(is)) => {
            if let (Some(one), Some(other)) = (feet(was), feet(is))
                && is_across(&before, &after, one, other)
            {
                found.push(Remark::CrossesLine(was.clone(), is.clone()));
            }
        }
        _ => {}
    }
    found
}

/// The man whom the shot looks at.
fn looks_at(shot: &Shot) -> Option<&Name> {
    match &shot.look {
        Some(Spot::Character(who)) => Some(who),
        _ => None,
    }
}

fn head_of(man: &Stood) -> mission::map::Position {
    let [head, _] = man.stance.head_and_chest();
    let [x, y, z] = man.feet;
    super::position(x, y + head, z)
}

/// How much of the man's height a picture shows from top to bottom: the less, the nearer he looks.
fn size(picture: &Picture, feet: [f32; 3]) -> f32 {
    let [x, y, z] = feet;
    let eye = picture.pose.eye;
    let (east, up, north) = (x - eye.x, y + 1.3 - eye.y, z - eye.z);
    let far = (east * east + up * up + north * north).sqrt();
    2.0 * far * (picture.pose.fov / 2.0).to_radians().tan()
}

fn is_alike(before: &Picture, after: &Picture, feet: [f32; 3]) -> bool {
    let [one, other] = [before, after].map(|picture| size(picture, feet));
    let ratio = one.max(other) / one.min(other).max(0.01);
    let [from, to] = [before, after].map(|picture| picture.pose.forward);
    let turned = (from.x * to.x + from.y * to.y + from.z * to.z).clamp(-1.0, 1.0).acos().to_degrees();
    ratio < ALIKE_SIZES && turned < ALIKE_WAYS_DEG
}

/// Whether the two cameras stand on two sides of the line from one man to the other.
fn is_across(before: &Picture, after: &Picture, one: [f32; 3], other: [f32; 3]) -> bool {
    let side = |picture: &Picture| {
        let eye = picture.pose.eye;
        (other[0] - one[0]) * (eye.z - one[2]) - (other[2] - one[2]) * (eye.x - one[0])
    };
    side(before) * side(after) < 0.0
}

impl fmt::Display for Remark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Remark::Alike(who) => {
                write!(f, "this shot shows {who} as large as the one before and from the same side: a jump of the film")
            }
            Remark::CrossesLine(one, other) => {
                write!(f, "the camera has crossed the line between {one} and {other} since the shot before")
            }
            Remark::CutsALine { seconds } => {
                write!(f, "the shot needs {seconds:.0} s for what is said and lasts {SHOT_AT_MOST_S} s at the most")
            }
            Remark::FocusOutOfPicture(who) => write!(f, "the focus is on {who}, who is not in the picture"),
            Remark::LampNeverSeen => write!(f, "the lamp is never lit in this shot: see its \"on\" and \"off\""),
        }
    }
}
