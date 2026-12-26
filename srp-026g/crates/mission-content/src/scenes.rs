//! A mission's short scenes alone, with what they are seen by: for whoever looks at a scene before the rest of the
//! mission can be compiled.

use std::collections::BTreeMap;

use mission::Name;
use mission::cast::Cast;
use mission::cutscene::Cutscene;
use mission::map::Map;
use mission::things::Door;

use crate::definitions::Definitions;
use crate::files::Sources;
use crate::{cast, cutscene, map, talk, things};

pub struct Scenes {
    pub map: Map,
    pub doors: BTreeMap<Name, Door>,
    pub cast: Cast,
    pub cutscenes: BTreeMap<Name, Cutscene>,
}

/// What the files of these say that can be read; what nothing plays yet is left out, and the checker tells of it.
/// A point that a variant of the mission names otherwise stands where its first option has it.
pub fn scenes(sources: &Sources) -> Scenes {
    let mut definitions = sources.definitions();
    let mut map = map::read(&mut definitions);
    for alias in sources.head().variants.iter().filter_map(|variant| variant.options.first()).flat_map(|one| &one.aliases)
    {
        if let Some(point) = map.points.get(&alias.names) {
            map.points.insert(alias.name.clone(), point.clone());
        }
    }
    let cutscenes = cutscenes(&mut definitions);
    Scenes {
        map,
        doors: things::doors(&mut definitions),
        cast: cast::read(&mut definitions),
        cutscenes,
    }
}

/// The short scenes alone, each with the staged talks that its shots open. Nothing else of the mission needs to be
/// whole for them, so a rule may ask for them while other files still break one.
pub(crate) fn cutscenes(definitions: &mut Definitions) -> BTreeMap<Name, Cutscene> {
    let mut cutscenes = cutscene::read(definitions);
    cutscene::opens_talks(&mut cutscenes, &talk::staged(definitions));
    cutscenes
}
