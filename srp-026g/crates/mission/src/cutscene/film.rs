//! What a shot says beside its camera's way: how it starts and stops, its lens, what is in focus, its own lamp and
//! how loud its sounds are. A shot that says none of it is still filmed well.

use serde::{Deserialize, Serialize};

use super::{Eye, Shot};
use crate::names::{Asks, NameKind};
use crate::units::{Degrees, Metres, Seconds};
use crate::words::{Breathing, LampColour, ShotEase, Softness};
use crate::{Name, Spot};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Filming {
    pub ease: Option<ShotEase>,
    pub breath: Option<Breathing>,
    pub soft: Option<Softness>,
    /// What is in focus; none: what the shot looks at.
    pub focus: Option<Spot>,
    /// What the focus passes to.
    pub focus_to: Option<Spot>,
    /// When it begins to pass; none: at half the shot.
    pub focus_at: Option<Seconds>,
    pub focus_over: Option<Seconds>,
    /// The view angle at the shot's beginning.
    pub lens: Option<Degrees>,
    /// When the lens begins to change to `zoom` and how long it takes; none of both: over the whole shot.
    pub zoom_at: Option<Seconds>,
    pub zoom_for: Option<Seconds>,
    pub lamp: Option<ShotLamp>,
    pub mix: Option<ShotMix>,
}

/// The lamp that belongs to a shot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotLamp {
    pub at: LampSpot,
    pub colour: LampColour,
    /// 1 is a plain lamp.
    pub strength: Option<f64>,
    pub radius: Option<Metres>,
    /// At which second of the shot it comes on and goes out, and how long each takes.
    pub on: Option<Seconds>,
    pub off: Option<Seconds>,
    pub fade: Option<Seconds>,
    /// The point that it has moved to by the shot's end.
    pub to: Option<Name>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LampSpot {
    Point(Name),
    /// By a man: before him, to his right and over his feet.
    By { who: Name, ahead: Option<Metres>, right: Option<Metres>, up: Option<Metres> },
}

/// How loud the sounds are while the shot is shown, each in hundredths of what the player has set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotMix {
    pub music: Option<f64>,
    pub world: Option<f64>,
}

/// The two men that a command which shows a shot can name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShotMen<'a> {
    /// The man whom the camera is with, or else one whom it is about.
    pub followed: Option<&'a Name>,
    /// The man whom the shot looks at, or else one whom it is about.
    pub looked_at: Option<&'a Name>,
}

impl<'a> ShotMen<'a> {
    /// Whether he is one of the two, or takes a free place among them. False: there is none left.
    fn take(&mut self, who: &'a Name) -> bool {
        if self.followed == Some(who) || self.looked_at == Some(who) {
            return true;
        }
        let free = match (self.followed, self.looked_at) {
            (None, _) => &mut self.followed,
            (_, None) => &mut self.looked_at,
            _ => return false,
        };
        *free = Some(who);
        true
    }
}

impl Shot {
    /// The men whom the shot is about. Err: the one who is one too many, for a shot knows two at the most.
    pub fn men(&self) -> Result<ShotMen<'_>, &Name> {
        let followed = match &self.eye {
            Eye::With { who, .. } | Eye::Close(who) => Some(who),
            Eye::Along(_) | Eye::OwnEyes => None,
        };
        let looked_at = match &self.look {
            Some(Spot::Character(who)) => Some(who),
            Some(Spot::Point(_) | Spot::Crate(_) | Spot::Thing(_) | Spot::Door(_)) => None,
            None => followed,
        };
        let mut men = ShotMen { followed, looked_at };
        let focused = [&self.film.focus, &self.film.focus_to].into_iter().flatten().filter_map(|spot| match spot {
            Spot::Character(who) => Some(who),
            _ => None,
        });
        let lit = self.film.lamp.as_ref().and_then(|lamp| match &lamp.at {
            LampSpot::By { who, .. } => Some(who),
            LampSpot::Point(_) => None,
        });
        match focused.chain(lit).find(|who| !men.take(who)) {
            Some(who) => Err(who),
            None => Ok(men),
        }
    }
}

impl Asks for Filming {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        for spot in [&mut self.focus, &mut self.focus_to].into_iter().flatten() {
            spot.asks(each);
        }
        match self.lamp.as_mut().map(|lamp| &mut lamp.at) {
            Some(LampSpot::Point(point)) => each(NameKind::Point, point),
            Some(LampSpot::By { who, .. }) => each(NameKind::Character, who),
            None => {}
        }
        if let Some(to) = self.lamp.as_mut().and_then(|lamp| lamp.to.as_mut()) {
            each(NameKind::Point, to);
        }
    }
}
