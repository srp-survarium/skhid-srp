//! A match's static info for the players who read some of its names in a language of their own. The names over the heads
//! and in the kill list are the roster's, so each such language has a static info of its own.

use std::collections::BTreeMap;

use mission::Language;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::static_info::{MatchOptions, StaticInfo, StaticInfoError};

use super::registry::Place;

/// The static info in each language that a player of `places` reads and that somebody there has a name in. `written`:
/// the options with every name as its profile has it.
pub(super) fn translated(
    written: &MatchOptions,
    places: &[Place],
) -> Result<BTreeMap<Language, StaticInfo>, StaticInfoError> {
    let mut translated = BTreeMap::new();
    for language in places.iter().filter_map(|place| place.language) {
        let has_names = places.iter().any(|place| place.called.contains_key(&language));
        if !has_names || translated.contains_key(&language) {
            continue;
        }
        let mut theirs = written.clone();
        for (profile, place) in theirs.players.iter_mut().zip(places) {
            if let Some(name) = place.called.get(&language) {
                profile.name.clone_from(name);
            }
        }
        translated.insert(language, StaticInfo::new(&theirs, Dictionary::shared())?);
    }
    Ok(translated)
}
