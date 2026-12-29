//! Symbols the art counts through.
use super::*;

impl Scene<'_> {
    /// The exported symbols named by this word and a number, by the number.
    pub fn series(&self, word: &str) -> BTreeMap<u32, Symbol> {
        self.0
            .art
            .symbols
            .iter()
            .filter_map(|(name, &symbol)| {
                let number = name.strip_prefix(word)?.parse().ok()?;
                Some((number, Symbol(symbol)))
            })
            .collect()
    }
}
