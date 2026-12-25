//! A match's static info for the players who read some of its names in a language of their own. The names over the heads
//! and in the kill list are the roster's, and a mission's are in its tables too, for whoever comes into a body later, so
//! each such language has a static info of its own.

use std::collections::BTreeMap;
use std::sync::Arc;

use mission::Language;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::static_info::{MatchOptions, OptionsBeyond, StaticInfo, StaticInfoError};

use super::beyond::Beyond;
use super::missions::tables_in;
use super::registry::Place;

/// The static info in each language that a player of `places` reads and in which some name of the match differs.
/// `written`: the options with every name as its profile has it, of a match that is `beyond` its mode.
pub(super) fn translated(
    written: &MatchOptions,
    places: &[Place],
    beyond: &Beyond,
) -> Result<BTreeMap<Language, StaticInfo>, StaticInfoError> {
    let mut translated = BTreeMap::new();
    for language in places.iter().filter_map(|place| place.language) {
        let has_names = places.iter().any(|place| place.called.contains_key(&language));
        let tables = match beyond {
            Beyond::Mission { drawn, tables, .. } => tables_in(drawn, tables, language),
            Beyond::Plain | Beyond::Range(_) => None,
        };
        if !has_names && tables.is_none() || translated.contains_key(&language) {
            continue;
        }
        let mut theirs = written.clone();
        for (profile, place) in theirs.players.iter_mut().zip(places) {
            if let Some(name) = place.called.get(&language) {
                profile.name.clone_from(name);
            }
        }
        if let Some(tables) = tables {
            theirs.kind = OptionsBeyond::Mission(Arc::new(tables));
        }
        translated.insert(language, StaticInfo::new(&theirs, Dictionary::shared())?);
    }
    Ok(translated)
}
