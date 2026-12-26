//! By night in a mission: how each man of the view is lit, and what he looks with (`night_sight` says how far that lets
//! him be seen). The match tells it from the games' own state of the mission; any other match, a mission's day and a
//! mission that sets no light have none of it, and their bots see as they always do.

use mission_rule::{DAY_LEVEL, LightSource, MapLight, State, Tables, sky_level};
use night_sight::{Eyes, Flash, Lit};

use super::Bots;
use super::know::noticing::SHOT_MS;
use super::view::{MatchView, Place, SoundKind};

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
    level: f32,
    /// The map's lights that a player sees burn.
    burning: Vec<MapLight>,
    /// The bots that look through night vision.
    night_glass: Vec<Place>,
}

impl Night {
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

impl Bots {
    /// The mission's state as a game's world at `now` (ms) has it, and the match's tables.
    pub(crate) fn mission_night(&mut self, state: &State, tables: &Tables, now: u32) {
        let level = state.sky(tables, now).map(|sky| sky_level(&sky)).filter(|&level| level < DAY_LEVEL);
        let night = level.map(|level| {
            let lights: Vec<MapLight> = self.tactics.as_ref().map_or_else(Vec::new, |tactics| {
                tactics.world.map.glows.iter().map(map_light).collect()
            });
            let night_glass = self.bots.iter().enumerate();
            let night_glass = night_glass.filter(|(_, bot)| bot.as_ref().is_some_and(|bot| bot.features.alert.kind().night_vision));
            Night {
                level,
                burning: state.burning(tables, &lights).copied().collect(),
                night_glass: night_glass.map(|(place, _)| place).collect(),
            }
        });
        self.tracker.set_night(night);
    }
}

fn map_light(glow: &mapdata::project::Glow) -> MapLight {
    let source = if glow.is_hearth { LightSource::Hearth(glow.of) } else { LightSource::Lamp(glow.of) };
    MapLight { at: glow.at.to_array(), reach_m: glow.reach_m, source }
}

#[cfg(test)]
mod tests;
