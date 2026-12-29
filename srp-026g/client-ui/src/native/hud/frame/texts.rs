//! The game's texts by key, in the player's language. They come once when
//! the HUD's resources are ready, and again when a key is bound anew: some
//! of them name keys.
#![forbid(unsafe_code)]
use std::{borrow::Cow, collections::BTreeMap};

#[derive(Clone, Default, PartialEq, Debug)]
pub(in crate::native::hud) struct Texts(BTreeMap<String, String>);

impl Texts {
    pub fn new(texts: BTreeMap<String, String>) -> Self {
        Self(texts)
    }

    /// A text the game did not send shows its key, to be found and added.
    pub fn get(&self, key: &str) -> Cow<'_, str> {
        self.0
            .get(key)
            .map_or_else(|| format!("#{key}").into(), |text| text.as_str().into())
    }

    /// A text with values in it: `%1$s`, `%2$s`, in any order.
    pub fn format(&self, key: &str, values: &[&str]) -> String {
        let text = self.get(key).into_owned();
        values.iter().zip(1..).fold(text, |text, (value, n)| {
            text.replace(&format!("%{n}$s"), value)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_takes_its_values_in_the_order_of_its_language() {
        let texts = Texts::new(
            [("take", "%2$s: взяти %1$s"), ("empty", "")]
                .map(|(key, text)| (key.to_owned(), text.to_owned()))
                .into(),
        );
        assert_eq!(texts.format("take", &["АК-74", "E"]), "E: взяти АК-74");
        assert_eq!(texts.get("empty"), "");
        assert_eq!(texts.get("other"), "#other");
        assert_eq!(texts.format("other", &["x"]), "#other");
    }
}
