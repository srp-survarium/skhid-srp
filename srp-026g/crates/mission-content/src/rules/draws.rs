//! What the aliases of a mission stand for, by the options that can be drawn.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use mission::{Choice, Variant};

/// The variants of a mission. An alias belongs to one of them, and each of its options says what the alias stands for.
#[derive(Clone, Copy)]
pub(super) struct Draws<'a>(pub &'a [Variant]);

impl<'a> Draws<'a> {
    /// Every name that `word` can stand for: its own, or what an alias of this name names.
    pub fn names(self, word: &'a str) -> BTreeSet<&'a str> {
        let ways = self.ways_for(&[word]).into_iter();
        ways.map(|way| meant(&way, word)).collect()
    }

    /// Every way to draw the options, each as what a word stands for in it.
    pub fn all(self) -> impl Iterator<Item = impl Fn(&str) -> String> {
        let aliases = self.0.iter().flat_map(|variant| &variant.options);
        let aliases = aliases.flat_map(|option| &option.aliases);
        let words: Vec<&str> = aliases.map(|alias| alias.name.as_str()).collect();
        let ways = self.ways_for(&words).into_iter();
        ways.map(|way| move |word: &str| meant(&way, word).to_owned())
    }

    /// Whether these two lists can name the same things, one by one.
    pub fn can_be_same(self, one: &[&str], other: &[&str]) -> bool {
        let mut ways = self.ways_for(&[one, other].concat()).into_iter();
        let is_same = |way: &[&Choice]| {
            let mut pairs = one.iter().zip(other);
            pairs.all(|(one, other)| meant(way, one) == meant(way, other))
        };
        one.len() == other.len() && ways.any(|way| is_same(&way))
    }

    /// Every way to draw the options that these words depend on. All the other variants change nothing for them.
    fn ways_for(self, words: &[&str]) -> Vec<Vec<&'a Choice>> {
        let gives_one = |variant: &&Variant| {
            let mut aliases = variant.options.iter().flat_map(|option| &option.aliases);
            aliases.any(|alias| words.contains(&alias.name.as_str()))
        };
        let nothing_drawn = vec![Vec::new()];
        let variants = self.0.iter().filter(gives_one);
        variants.fold(nothing_drawn, |ways, variant| {
            let with = |way: &Vec<&'a Choice>| {
                let way = way.clone();
                let options = variant.options.iter();
                options.map(move |option| [way.as_slice(), &[option]].concat())
            };
            ways.iter().flat_map(with).collect()
        })
    }
}

/// What the word names when these options are drawn.
fn meant<'a>(way: &[&'a Choice], word: &'a str) -> &'a str {
    let mut aliases = way.iter().flat_map(|option| &option.aliases);
    let alias = aliases.find(|alias| alias.name.as_str() == word);
    alias.map_or(word, |alias| alias.names.as_str())
}
