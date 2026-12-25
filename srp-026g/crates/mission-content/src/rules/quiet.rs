//! The quiet way: whom the story may have lead the players past a watch.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::Name;
use mission::words::{How, OpensFire};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::shared::profiles;
use crate::walks::{ordered, walks};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuietSlip {
    /// He would shoot at the men whom he is to lead the players past.
    OpensFire { who: String, profile: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let kinds = profiles(&mut sources.definitions());
    let quiet = walks(sources).into_iter().filter(|walk| walk.how == Some(How::Quiet));
    let faults = quiet.filter_map(|walk| {
        let mut men = ordered(sources, &walk.who).map(|man| man.one::<Name>("profile"));
        let profile = men.find(|profile| {
            kinds.get(profile).is_some_and(|kind| kind.fight.fire != Some(OpensFire::WithHumans))
        })?;
        let slip = QuietSlip::OpensFire { who: walk.who.clone(), profile };
        Some(walk.file.fault(walk.line.node.line, Breach::Quiet(slip)))
    });
    faults.collect()
}

impl fmt::Display for QuietSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QuietSlip::OpensFire { who, profile } => write!(
                f,
                "'{who}' is to lead quietly, and opens fire by himself: give the profile '{profile}' 'fight fire=with-humans', or \
                 order another way than how=quiet"
            ),
        }
    }
}
