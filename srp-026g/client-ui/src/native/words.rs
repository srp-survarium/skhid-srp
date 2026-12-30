//! The words the game gives a movie, by key, in the player's language.
#![forbid(unsafe_code)]
use crate::Value;
use crate::ui::{Label, Scene};
use std::collections::BTreeMap;
use ui_model::{Fault, Reply};

/// One language's words, as the game sends them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(super) struct Dictionary(BTreeMap<String, String>);

impl Dictionary {
    pub fn parse(value: &Value) -> Reply<Self> {
        let Value::Object(fields) = value else {
            return Err(Fault::Argument);
        };
        fields
            .iter()
            .filter(|(_, word)| !matches!(word, Value::Undefined | Value::Null))
            .map(|(key, word)| match word {
                Value::String(word) => Ok((key.clone(), word.clone())),
                _ => Err(Fault::Argument),
            })
            .collect::<Reply<_>>()
            .map(Self)
    }
}

/// The words now, and the plain labels that follow them. A control's
/// caption is the control's: its screen sets it again after `install`.
#[derive(Default)]
pub(super) struct Words {
    dictionary: Option<Dictionary>,
    bound: Vec<(Label, &'static str)>,
}

impl Words {
    /// A key without a word is shown as itself, to be noticed.
    pub fn say(&self, key: &str) -> String {
        self.dictionary
            .as_ref()
            .and_then(|words| words.0.get(key))
            .cloned()
            .unwrap_or_else(|| format!("#{key}"))
    }

    /// Whether the game has sent a language yet.
    pub fn known(&self) -> bool {
        self.dictionary.is_some()
    }

    /// A label shows this word now and after every change of language. It
    /// must stay in the picture as long as the screen.
    pub fn bind(&mut self, scene: &Scene<'_>, label: Label, key: &'static str) -> Reply<()> {
        self.bound.push((label, key));
        if self.known() {
            scene.set_text(label, &self.say(key))?;
        }
        Ok(())
    }

    /// Whether the words changed. The game sends the same ones again on a
    /// change of its settings.
    pub fn install(&mut self, scene: &Scene<'_>, dictionary: Dictionary) -> Reply<bool> {
        if self.dictionary.as_ref() == Some(&dictionary) {
            return Ok(false);
        }
        self.dictionary = Some(dictionary);
        for &(label, key) in &self.bound {
            scene.set_text(label, &self.say(key))?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dictionary_is_words_only_and_a_missing_one_shows_its_key() {
        let object = |fields: &[(&str, Value)]| {
            Value::Object(
                fields
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.clone()))
                    .collect(),
            )
        };
        let words = Words {
            dictionary: Some(
                Dictionary::parse(&object(&[
                    ("exit", Value::from("Вихід")),
                    ("none", Value::Null),
                ]))
                .unwrap(),
            ),
            bound: Vec::new(),
        };
        assert_eq!(words.say("exit"), "Вихід");
        assert_eq!(words.say("none"), "#none");
        assert_eq!(Words::default().say("exit"), "#exit");
        assert!(Dictionary::parse(&object(&[("exit", Value::Bool(true))])).is_err());
        assert!(Dictionary::parse(&Value::Null).is_err());
    }
}
