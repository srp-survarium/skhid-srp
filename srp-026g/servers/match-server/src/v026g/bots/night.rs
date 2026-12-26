//! By night in a mission: how each man of the view is lit, and what he looks with (`night_sight` says how far that lets
//! him be seen). The match tells it from the games' own state of the mission; any other match, a mission's day and a
//! mission that sets no light have none of it, and their bots see as they always do.

use mission_rule::MapLight;
use night_sight::{Eyes, Flash, Lit};

use super::view::{MatchView, Place, SoundKind};

/// How long a shot of his counts, ms.
pub(super) const SHOT_MS: u32 = 1_000;

/// What a place of the view has of the night. Default: by day, which changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ByNight {
    /// How he is lit where he stands.
    pub(crate) lit: Option<Lit>,
    /// What he looks with; none: as by day (a player, whose night vision the server does not follow).
    pub(crate) eyes: Option<Eyes>,
}

/// The night of the match now.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Night {
    pub(super) level: f32,
    /// The map's lights that a player sees burn.
    pub(super) burning: Vec<MapLight>,
    /// The bots that look through night vision.
    pub(super) night_glass: Vec<Place>,
}

impl Night {
    /// A night under a sky of `level` with no lamp alight, in which these look through night vision.
    #[cfg(test)]
    pub(super) fn under(level: f32, night_glass: &[Place]) -> Night {
        Night { level, burning: Vec::new(), night_glass: night_glass.to_vec() }
    }

    /// Sets on every place of `view` what the night is to him.
    pub(super) fn tell(&self, view: &mut MatchView) {
        for at in 0..view.places.len() {
            let flash = flash_of(view, view.places[at].place);
            let man = &mut view.places[at];
            man.by_night = ByNight {
                lit: Lit::at(self.level, flash, self.burning.iter(), man.feet.to_array()),
                eyes: man.bot.then(|| if self.night_glass.contains(&man.place) { Eyes::NightGlass } else { Eyes::Bare }),
            };
        }
    }
}

/// The flash of a shot that `by` fired a moment ago.
fn flash_of(view: &MatchView, by: Place) -> Flash {
    let lately = |time: u32| view.clock.saturating_sub(time) <= SHOT_MS;
    let shots = view.sounds.iter().filter(|sound| sound.from == by && sound.kind == SoundKind::Shot && lately(sound.time));
    let mut flash = Flash::None;
    for shot in shots {
        if !view.quiet_shots.iter().any(|quiet| quiet.by == by && quiet.time == shot.time) {
            return Flash::Loud;
        }
        flash = Flash::Silenced;
    }
    flash
}

#[cfg(test)]
mod tests;
