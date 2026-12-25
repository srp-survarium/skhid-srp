//! The short scenes of a mission as the match's games show them: what a command says of the row of the table of shots
//! ([`mission_shots::rows_of`]) that is shown.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Duration;

use ::mission::cast::Cast;
use ::mission::cutscene::{Cutscene, Eye, player_number};
use ::mission::{Name, Spot};
use mission_rule::{Lasts, Men, Place, ShotRow, Showing, View};
use mission_run::run::Camera;

use super::MenInPlaces;

/// Who is who in a match.
pub(crate) struct Meant<'a> {
    pub cast: &'a Cast,
    /// Who plays each part of the scenes that have begun.
    pub parts: &'a BTreeMap<Name, usize>,
    pub men: &'a MenInPlaces,
    /// The places of the players who are the scene's actors, `player_1` first.
    pub actors: &'a [usize],
}

impl Meant<'_> {
    /// The match's place of the man of this name, while he has one.
    pub(crate) fn place(&self, name: &Name) -> Option<Place> {
        // One of the actors who left in the middle of the scene: the first who is left stands for him.
        if let Some(number) = player_number(name) {
            let actor = self.actors.get(usize::from(number) - 1).or(self.actors.first());
            return Place::of_index(*actor?);
        }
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
    if cutscenes[name].shots[shot].eye == Eye::OwnEyes {
        return View { black, ..View::EYES };
    }
    let shown = showing(cutscenes, name, shot, lasts, meant);
    View { black: black || shown.is_none(), shot: shown, eyes: false }
}

fn showing(cutscenes: &BTreeMap<Name, Cutscene>, name: &Name, shot: usize, lasts: Duration, meant: &Meant) -> Option<Showing> {
    let before: usize = cutscenes.range(..name).map(|(_, cutscene)| cutscene.shots.len()).sum();
    let row = ShotRow::new(u8::try_from(before + shot).ok()?)?;
    let shot = &cutscenes[name].shots[shot];
    let followed = match &shot.eye {
        Eye::With { who, .. } | Eye::Close(who) => Some(meant.place(who)?),
        Eye::Along(_) | Eye::OwnEyes => None,
    };
    let looked_at = match (&shot.look, &shot.eye) {
        (Some(Spot::Character(who)), _) | (None, Eye::With { who, .. } | Eye::Close(who)) => Some(meant.place(who)?),
        _ => None,
    };
    let lasts = Lasts::of_ms(u32::try_from(lasts.as_millis()).ok()?)?;
    Some(Showing { shot: row, lasts, men: Men { followed, looked_at } })
}
