//! What the panels are told when a player has a strike ([`crate::blame`]): he himself what happened and what a second
//! time does, the others who fired.

use mission::Language;

use super::dictionary::game_word;
use super::line::Line;
use super::words::{filled_in, reading_time};
use super::{Moment, Teller, Told, shown_name};
use crate::blame::{Strike, Victim};

/// The keys of the game's words: of the player's own first strike, of another's, and of another who is put out, for a
/// friend's death and for a thing's destruction. `%1$s` is the friend's name or the thing's title, `%2$s` the player's.
const OWN_FIRE_YOU: &str = "st_srp_hud_own_fire_you";
const OWN_FIRE_MATE: &str = "st_srp_hud_own_fire_mate";
const OWN_FIRE_OUT: &str = "st_srp_hud_own_fire_out";
const OWN_THING_YOU: &str = "st_srp_hud_own_thing_you";
const OWN_THING_MATE: &str = "st_srp_hud_own_thing_mate";

impl Teller {
    /// Each strike with the name of its player. One who is put out is told nothing here: his panel goes with him.
    pub fn strikes(&mut self, strikes: &[(Strike, String)], moment: Moment) -> Vec<Told> {
        if moment.run.state().end.is_some() {
            return Vec::new();
        }
        let told = strikes.iter().flat_map(|(strike, player)| {
            self.to_each(|to, language| {
                let key = match (&strike.victim, to == strike.by, strike.is_out) {
                    (_, true, true) => return None,
                    (_, false, true) => OWN_FIRE_OUT,
                    (Victim::Friend(_), true, false) => OWN_FIRE_YOU,
                    (Victim::Friend(_), false, false) => OWN_FIRE_MATE,
                    (Victim::Thing(_), true, false) => OWN_THING_YOU,
                    (Victim::Thing(_), false, false) => OWN_THING_MATE,
                };
                Some(strike_line(key, strike, player, language, moment))
            })
        });
        told.collect()
    }
}

fn strike_line(key: &'static str, strike: &Strike, player: &str, language: Option<Language>, moment: Moment) -> String {
    let mission = moment.run.mission();
    let victim = match &strike.victim {
        Victim::Friend(name) => shown_name(&mission.cast.character(name).person, language, moment),
        Victim::Thing(name) => filled_in(&mission.targets[name].title, language, moment),
    };
    let words = game_word(language, key);
    let text = words.replace("%1$s", &victim).replace("%2$s", player);
    Line::Hint { seconds: reading_time(&text), text }.to_string()
}
