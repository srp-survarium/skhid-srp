//! What the panels are told when a player has a strike ([`crate::blame`]): he himself what happened and what a second
//! time does, the others who fired.

use mission::Language;

use super::dictionary::game_word;
use super::line::Line;
use super::words::reading_time;
use super::{Moment, Teller, Told, shown_name};
use crate::blame::Strike;

/// The keys of the game's words: of the player's own first strike, of another's, and of another who is put out. `%1$s`
/// is the friend's name, `%2$s` the player's.
const OWN_FIRE_YOU: &str = "st_srp_hud_own_fire_you";
const OWN_FIRE_MATE: &str = "st_srp_hud_own_fire_mate";
const OWN_FIRE_OUT: &str = "st_srp_hud_own_fire_out";

impl Teller {
    /// Each strike with the name of its player. One who is put out is told nothing here: his panel goes with him.
    pub fn strikes(&mut self, strikes: &[(Strike, String)], moment: Moment) -> Vec<Told> {
        if moment.run.state().end.is_some() {
            return Vec::new();
        }
        let told = strikes.iter().flat_map(|(strike, player)| {
            self.to_each(|to, language| {
                let key = match (to == strike.by, strike.is_out) {
                    (true, true) => return None,
                    (true, false) => OWN_FIRE_YOU,
                    (false, false) => OWN_FIRE_MATE,
                    (false, true) => OWN_FIRE_OUT,
                };
                Some(strike_line(key, strike, player, language, moment))
            })
        });
        told.collect()
    }
}

fn strike_line(key: &'static str, strike: &Strike, player: &str, language: Option<Language>, moment: Moment) -> String {
    let victim = &moment.run.mission().cast.character(&strike.victim).person;
    let victim = shown_name(victim, language, moment);
    let words = game_word(language, key);
    let text = words.replace("%1$s", &victim).replace("%2$s", player);
    Line::Hint { seconds: reading_time(&text), text }.to_string()
}
