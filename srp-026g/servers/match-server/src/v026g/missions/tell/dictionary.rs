//! The game's own words, from its dictionaries, for what the server says to a panel in its player's language.

use mission::Language;

macro_rules! dictionary {
    ($file:literal) => {
        include_str!(concat!("../../../../../../client-patches/localization/", $file, ".tsv"))
    };
}

/// The game's dictionary of this language: a line a word, its key and a tab before it.
fn dictionary(language: Option<Language>) -> &'static str {
    match language {
        None => dictionary!("english"),
        Some(Language::Belarusian) => dictionary!("belarusian"),
        Some(Language::Croatian) => dictionary!("croatian"),
        Some(Language::Czech) => dictionary!("czech"),
        Some(Language::Finnish) => dictionary!("finnish"),
        Some(Language::German) => dictionary!("german"),
        Some(Language::Hungarian) => dictionary!("hungarian"),
        Some(Language::Polish) => dictionary!("polish"),
        Some(Language::Portuguese) => dictionary!("portuguese"),
        Some(Language::Russian) => dictionary!("russian"),
        Some(Language::Serbian) => dictionary!("serbian"),
        Some(Language::Ukrainian) => dictionary!("ukrainian"),
    }
}

/// The game's word under this key; the key itself where the dictionary has none, which the tests rule out.
pub(super) fn game_word(language: Option<Language>, key: &'static str) -> &'static str {
    let mut lines = dictionary(language).lines();
    lines.find_map(|line| line.strip_prefix(key)?.strip_prefix('\t')).unwrap_or(key)
}
