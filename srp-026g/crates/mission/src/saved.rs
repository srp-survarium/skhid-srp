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
    /// It reads, and its mission is not saved as this text: a value is missing or strange.
    Unlike,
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

    /// The mission that was saved as this text. Its names are not looked up again: whoever plays it looks them
    /// all up before the match begins, and refuses it there.
    pub fn load(text: &str) -> Result<Mission, Unloadable> {
        let Form { form } = read(text)?;
        if form != FORM {
            return Err(Unloadable::OtherForm(form));
        }
        let Loaded { mission } = read(text)?;
        // The reader takes a missing value for None and passes over one it does not know.
        if mission.save() == text {
            Ok(mission)
        } else {
            Err(Unloadable::Unlike)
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
            Unloadable::Unlike => f.write_str(
                "this is not as this build saves a mission, a value is missing or strange: compile it again",
            ),
        }
    }
}
