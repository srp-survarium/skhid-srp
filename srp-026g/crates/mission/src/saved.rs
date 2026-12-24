//! A compiled mission as a text: what the tool writes and the match server loads.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Mission;

/// The form of the text. It is the next one whenever a type of this crate is written in another way.
const FORM: u32 = 1;

#[derive(Serialize)]
struct Saved<'a> {
    form: u32,
    mission: &'a Mission,
}

/// Read before the rest, which only its own form can read.
#[derive(Deserialize)]
struct Form {
    form: u32,
}

#[derive(Deserialize)]
struct Loaded {
    mission: Mission,
}

/// Why a text is no compiled mission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unloadable {
    /// It was compiled for another build.
    OtherForm(u32),
    Unread(String),
}

impl Mission {
    /// The same mission gives the same text.
    pub fn save(&self) -> String {
        let saved = Saved {
            form: FORM,
            mission: self,
        };
        let text = serde_json::to_string_pretty(&saved);
        text.unwrap_or_else(|why| panic!("a mission is always a text: {why}")) + "\n"
    }

    pub fn load(text: &str) -> Result<Mission, Unloadable> {
        let Form { form } = read(text)?;
        if form == FORM {
            read(text).map(|Loaded { mission }| mission)
        } else {
            Err(Unloadable::OtherForm(form))
        }
    }
}

fn read<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, Unloadable> {
    serde_json::from_str(text).map_err(|why| Unloadable::Unread(why.to_string()))
}

impl fmt::Display for Unloadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unloadable::OtherForm(form) => write!(
                f,
                "the mission was compiled in form {form}, and this build loads form {FORM}: compile it again"
            ),
            Unloadable::Unread(why) => write!(f, "this is no compiled mission: {why}"),
        }
    }
}
