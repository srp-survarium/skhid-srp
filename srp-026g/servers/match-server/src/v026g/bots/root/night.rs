//! What the match tells its bots of a mission's night: the map's lamps, and at each world how dark it is ([`super::super::night`]).

use std::path::Path;

use mapdata::project::glows;
use mission_rule::{DAY_LEVEL, LightSource, MapLight, State, Tables, sky_level};

use super::super::Bots;
use super::super::night::Night;

impl Bots {
    /// Reads the lights of the match's map from the file beside it in `mapdata` (`mapdata-dump` writes it for a
    /// mission's map). Without the file the night is lit by the sky alone.
    pub(crate) fn read_lamps(&mut self, mapdata: &Path, project: &str) {
        let path = glows::file_beside(&mapdata.join(mapdata::format::file_name(project)));
        let read = std::fs::read_to_string(&path).map_err(|why| why.to_string());
        match read.and_then(|text| glows::from_text(&text).map_err(|why| why.to_string())) {
            Ok(lamps) => self.tracker.set_lamps(lamps.iter().map(map_light).collect()),
            Err(why) => log::warn!("The bots see no lamps or fires at night: {}: {why}", path.display()),
        }
    }

    /// The mission's state as a game's world at `now` (ms) has it, and the match's tables.
    pub(crate) fn mission_night(&mut self, state: &State, tables: &Tables, now: u32) {
        let level = state.sky(tables, now).map(|sky| sky_level(&sky)).filter(|&level| level < DAY_LEVEL);
        let night = level.map(|level| {
            let night_glass = self.bots.iter().enumerate();
            let night_glass = night_glass.filter(|(_, bot)| bot.as_ref().is_some_and(|bot| bot.features.alert.kind().night_vision));
            Night {
                level,
                burning: state.burning(tables, self.tracker.lamps()).copied().collect(),
                night_glass: night_glass.map(|(place, _)| place).collect(),
            }
        });
        self.tracker.set_night(night);
    }
}

fn map_light(glow: &glows::Glow) -> MapLight {
    let source = if glow.is_hearth { LightSource::Hearth(glow.of) } else { LightSource::Lamp(glow.of) };
    MapLight { at: glow.at.to_array(), reach_m: glow.reach_m, source }
}
