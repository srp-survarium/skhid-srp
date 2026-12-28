//! A compiled mission: what the tool that checks missions writes and the match server plays. Every value in it
//! has been checked; nothing here reads a mission's own files. A mission's tests are in it too: the
//! stand-in game of the match server's tests plays them from the compiled mission.
//!
//! A thing is named by its [`Name`], and whatever names it finds it in the table of its kind.

pub mod ambush;
pub mod bodies;
pub mod borrowed;
pub mod cast;
pub mod condition;
mod drawn;
pub mod encounter;
mod for_match;
pub mod hand;
mod hash;
mod head;
#[cfg(any(test, feature = "test-support"))]
mod kept;
mod language;
pub mod map;
pub mod motions;
mod posed;
mod name;
mod names;
mod optional_parts;
mod saved;
pub mod shared;
pub mod reading;
pub mod remark;
pub mod scene;
pub mod cutscene;
pub mod story;
mod subject;
pub mod talk;
pub mod text;
pub mod things;
pub mod trial;
mod units;
mod waves;
pub mod wielder;
pub mod words;

pub use cast::Cast;
pub use drawn::{Draw, Drawn, drawn_route};
pub use for_match::{ForMatch, NotOffered, men_of_line};
pub use hash::TextHash;
pub use head::{Alias, Choice, Distances, Fact, Head, Humans, Outcome, Variant};
#[cfg(any(test, feature = "test-support"))]
pub use kept::{KEPT_MISSION, kept_mission};
pub use language::Language;
pub use map::Map;
pub use motions::Motions;
pub use name::Name;
pub use names::{Counted, NameKind};
pub use saved::{FORM, Proof, Unloadable};
pub use shared::Shared;
pub use subject::{Arrival, Company, DeadEnd, Member, Played, Speaker, Spot, Whereabouts, Who};
pub use text::Text;
pub use units::{Degrees, MOST_DIGITS, Metres, Percent, Seconds, Span};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mission {
    /// Of the files it was compiled from. It ties a match that was played to the very lines an author wrote.
    pub sources: TextHash,
    pub head: Head,
    pub shared: Shared,
    pub map: Map,
    pub cast: Cast,
    pub traps: BTreeMap<Name, things::Trap>,
    pub targets: BTreeMap<Name, things::Target>,
    pub carried: BTreeMap<Name, things::Carried>,
    pub finds: BTreeMap<Name, things::Find>,
    pub levers: BTreeMap<Name, things::Levers>,
    pub effects: BTreeMap<Name, things::Effect>,
    pub doors: BTreeMap<Name, things::Door>,
    pub objectives: BTreeMap<Name, story::Objective>,
    pub stages: BTreeMap<Name, story::Stage>,
    /// By the folder of their stages.
    pub chapters: BTreeMap<Name, story::Chapter>,
    pub tracks: BTreeMap<Name, story::Track>,
    /// The clocks that run only while something holds, by their names.
    pub clocks: BTreeMap<Name, story::RunsWhile>,
    pub talks: BTreeMap<Name, talk::Talk>,
    pub scenes: BTreeMap<Name, scene::Scene>,
    pub cutscenes: BTreeMap<Name, cutscene::Cutscene>,
    pub remarks: BTreeMap<Name, remark::Remark>,
    pub encounters: BTreeMap<Name, encounter::Encounter>,
    pub ambushes: BTreeMap<Name, ambush::Ambush>,
    pub trials: BTreeMap<Name, trial::Trial>,
    /// Lines that players read, in each language by the English line, letter for letter as it stands in the other
    /// tables. One that is not here is read in English.
    pub translations: BTreeMap<Language, BTreeMap<String, text::Translated>>,
}

impl Mission {
    /// The posts whose holders play a part in a scene, of the world or with the camera: the match says who holds each.
    pub fn part_posts(&self) -> impl Iterator<Item = &Name> {
        let scenes = self.scenes.values().flat_map(|scene| scene.roles.values());
        scenes.chain(self.cutscenes.values().flat_map(|cutscene| cutscene.roles.values()))
    }
}
