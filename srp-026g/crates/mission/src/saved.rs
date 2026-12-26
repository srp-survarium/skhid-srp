//! A compiled mission as a text: what the tool writes and the match server loads.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Mission, Name, NameKind, TextHash};

/// The form of the text. It is the next one whenever a type of this crate is written in another way, or a rule of the
/// compiler changes: a server goes by what the rules promise, so it loads only what these rules let through.
pub const FORM: u32 = 80;

#[derive(Serialize)]
struct Saved<'a> {
    form: u32,
    /// Of the mission as it is written here. It is against damage and not against a cheater, who can write it
    /// anew.
    hash: TextHash,
    /// Written only of a mission that was not proven: a proven one reads as it always did, and whoever does not know
    /// the mark takes a text with it for a damaged one.
    #[serde(skip_serializing_if = "is_won")]
    not_proven_winnable: bool,
    mission: &'a Mission,
}

fn is_won(not_proven: &bool) -> bool {
    !not_proven
}

/// How far the compiler went with a mission that is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The search found that it can be won in every order of play.
    Won,
    /// The search was left out: the text is for a trial of the mission, and only whoever asks for trials loads it.
    ForTrial,
}

/// Read before the rest, which only its own form can read.
#[derive(Deserialize)]
struct Form {
    form: u32,
}

#[derive(Deserialize)]
pub(crate) struct Loaded {
    #[serde(default)]
    not_proven_winnable: bool,
    pub mission: Mission,
}

/// Why a text is no compiled mission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unloadable {
    /// It was compiled for another build.
    OtherForm(u32),
    Unread(String),
    /// Nothing proved that it can be won, and no trial was asked for.
    NotProven,
    /// It reads, and its mission is not saved as this text: it was damaged, or a value is missing or strange.
    Unlike,
    /// It names something that it does not have.
    Unknown {
        kind: NameKind,
        name: Name,
    },
}

impl Mission {
    /// The same mission gives the same text.
    pub fn save(&self) -> String {
        self.save_as(Proof::Won)
    }

    /// The same, marked with how far it was proven.
    pub fn save_as(&self, proof: Proof) -> String {
        let saved = Saved {
            form: FORM,
            hash: TextHash::of(&to_text(self)),
            not_proven_winnable: proof == Proof::ForTrial,
            mission: self,
        };
        to_text(&saved)
    }

    /// The mission that was saved as this text. Everything that it names is in it.
    pub fn load(text: &str) -> Result<Mission, Unloadable> {
        Mission::load_as(text, Proof::Won)
    }

    /// The same for one who `accepts` that much: [`Proof::ForTrial`] takes a mission that nothing proved, too.
    pub fn load_as(text: &str, accepts: Proof) -> Result<Mission, Unloadable> {
        let Form { form } = read(text)?;
        if form != FORM {
            return Err(Unloadable::OtherForm(form));
        }
        let Loaded { not_proven_winnable, mut mission } = read(text)?;
        let proof = if not_proven_winnable { Proof::ForTrial } else { Proof::Won };
        // This holds the text against its hash, too, for the mission that was read is saved with a hash of its
        // own. And the reader takes a missing value for None and passes over one it does not know.
        if mission.save_as(proof) != text {
            return Err(Unloadable::Unlike);
        }
        if proof == Proof::ForTrial && accepts == Proof::Won {
            return Err(Unloadable::NotProven);
        }
        match mission.unknown() {
            Some((kind, name)) => Err(Unloadable::Unknown { kind, name }),
            None => Ok(mission),
        }
    }
}

fn to_text(value: &impl Serialize) -> String {
    let text = serde_json::to_string_pretty(value);
    text.unwrap_or_else(|why| panic!("a mission is always a text: {why}")) + "\n"
}

pub(crate) fn read<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, Unloadable> {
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
            Unloadable::NotProven => f.write_str(
                "it was compiled for a trial only, NOT PROVEN WINNABLE: compile it without --trial, or set SRP_MISSIONS_TRIAL=1 for a trial",
            ),
            Unloadable::Unlike => f.write_str(
                "this is not as this build saves a mission, it was damaged or changed, or another build saved it: compile it again",
            ),
            Unloadable::Unknown { kind, name } => {
                write!(f, "the mission asks for the {kind} '{name}', which it does not have")
            }
        }
    }
}
