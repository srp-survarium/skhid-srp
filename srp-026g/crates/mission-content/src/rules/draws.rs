//! What the aliases of a mission stand for, in every way in which its options can be drawn.

use std::collections::{BTreeMap, BTreeSet};

use mission::{Head, Name, Variant};

/// One way to draw the options: what each alias stands for then.
type Draw<'a> = BTreeMap<&'a str, &'a Name>;

pub(super) struct Draws<'a>(Vec<Draw<'a>>);

impl<'a> Draws<'a> {
    pub fn of(head: &'a Head) -> Draws<'a> {
        let with_aliases = head.variants.iter().filter(|variant| {
            let mut options = variant.options.iter();
            options.any(|option| !option.aliases.is_empty())
        });
        let once = vec![Draw::new()];
        Draws(with_aliases.fold(once, |draws, variant| every_way(&draws, variant)))
    }

    /// Every name that `word` can stand for: its own, or what an alias of this name names.
    pub fn names<'w>(&'w self, word: &'w str) -> BTreeSet<&'w str> {
        let draws = self.0.iter();
        draws.map(|draw| meant(draw, word)).collect()
    }

    /// Whether these two lists can name the same things, one by one.
    pub fn can_be_same(&self, one: &[&str], other: &[&str]) -> bool {
        let meant = |draw, words: &[&str]| -> Vec<String> {
            let words = words.iter();
            words.map(|word| meant(draw, word).to_owned()).collect()
        };
        let mut draws = self.0.iter();
        one == other || draws.any(|draw| meant(draw, one) == meant(draw, other))
    }
}

fn every_way<'a>(draws: &[Draw<'a>], variant: &'a Variant) -> Vec<Draw<'a>> {
    let with = |draw: &Draw<'a>| {
        let draw = draw.clone();
        variant.options.iter().map(move |option| {
            let mut draw = draw.clone();
            let aliases = option.aliases.iter();
            draw.extend(aliases.map(|alias| (alias.name.as_str(), &alias.names)));
            draw
        })
    };
    draws.iter().flat_map(with).collect()
}

fn meant<'a>(draw: &Draw<'a>, word: &'a str) -> &'a str {
    draw.get(word).map_or(word, |name| name.as_str())
}
