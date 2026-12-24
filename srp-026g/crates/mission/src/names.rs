//! The names by which one part of a mission asks for another.
//!
//! Each file of this crate walks through its own types ([`Asks`]), each type with all its fields: a new field does not
//! compile until somebody has said what it asks for. So a mission is looked through once, when it is loaded, and whoever
//! plays it finds everything that it names.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::cast::People;
use crate::talk::Question;
use crate::{Mission, Name};

/// What a name asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Act,
    Answer,
    Area,
    Character,
    /// Whatever a line can count: a fact, the people of a group or of a side, the lives of a target.
    Counted,
    Crate,
    Cutscene,
    Difficulty,
    Door,
    Fact,
    Faction,
    Gesture,
    Group,
    Look,
    Objective,
    Option,
    Pastime,
    Point,
    Pose,
    Post,
    Profile,
    Prop,
    Question,
    RespawnGroup,
    Route,
    Scene,
    ShownName,
    Side,
    Site,
    Stage,
    Talk,
    Target,
    Thing,
    Topic,
    Track,
    Trap,
    Variant,
}

/// A part of a mission that can ask for others.
pub(crate) trait Asks {
    /// Gives `each` every name by which it asks for something. The name of a clock is none: a clock is there while it
    /// runs, and nobody looks it up.
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name));
}

impl<T: Asks> Asks for Option<T> {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        self.iter_mut().for_each(|part| part.asks(each));
    }
}

impl<T: Asks> Asks for Vec<T> {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        self.iter_mut().for_each(|part| part.asks(each));
    }
}

impl<T: Asks> Asks for BTreeMap<Name, T> {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        self.values_mut().for_each(|part| part.asks(each));
    }
}

/// Gives `each` these names, which all ask for the same.
pub(crate) fn all<'a>(
    kind: Kind,
    names: impl IntoIterator<Item = &'a mut Name>,
    each: &mut dyn FnMut(Kind, &mut Name),
) {
    names.into_iter().for_each(|name| each(kind, name));
}

/// An option of this variant was not drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDrawn(pub Name);

impl Mission {
    /// The mission with these options drawn, one of each variant. Each alias is replaced by the name of the thing that it
    /// stands for, so whoever plays the mission meets none.
    pub fn drawn(mut self, options: &BTreeMap<Name, Name>) -> Result<Mission, NotDrawn> {
        let mut things = BTreeMap::new();
        for variant in &mut self.head.variants {
            let name = options.get(&variant.name);
            let mut own = variant.options.iter();
            let drawn = own.find(|option| Some(&option.name) == name);
            let drawn = drawn.ok_or_else(|| NotDrawn(variant.name.clone()))?;
            let aliases = drawn.aliases.iter();
            things.extend(aliases.map(|alias| (alias.name.clone(), alias.names.clone())));
            for option in &mut variant.options {
                option.aliases.clear();
            }
        }
        // An alias has a name that nothing else has.
        self.asks(&mut |_, name| {
            if let Some(thing) = things.get(name) {
                name.clone_from(thing);
            }
        });
        Ok(self)
    }

    /// A name that asks for something the mission does not have, if there is one.
    pub(crate) fn unknown(&mut self) -> Option<(Kind, Name)> {
        let given = self.given();
        let variants = self.head.variants.clone();
        let mut unknown = None;
        self.asks(&mut |kind, name| {
            let names = given.get(&kind);
            let is_given = |name: &Name| names.is_some_and(|names| names.contains(name));
            let is_alias = || {
                let mut things = variants.iter().filter_map(|variant| variant.things(name));
                things.any(|things| things.into_iter().all(is_given))
            };
            if unknown.is_none() && !is_given(name) && !is_alias() {
                unknown = Some((kind, name.clone()));
            }
        });
        unknown
    }

    /// Everything that can be asked for and is there. Of the kinds that are left out no mission can be compiled yet that
    /// has one, so nothing can ask for them.
    fn given(&self) -> BTreeMap<Kind, BTreeSet<Name>> {
        fn keys<T>(table: &BTreeMap<Name, T>) -> Vec<&Name> {
            table.keys().collect()
        }
        let Mission {
            sources: _,
            head,
            shared,
            map,
            cast,
            objectives,
            stages,
            talks,
            trials: _,
        } = self;
        let motions = &shared.motions;
        let facts = head.facts.iter().map(|fact| &fact.name);
        let counted = facts.clone().chain(cast.groups.keys()).chain(&cast.sides);
        let options = head.variants.iter().flat_map(|variant| &variant.options);
        let posts = map.sites.values().flat_map(|site| &site.posts);
        let people = cast.groups.values().flat_map(|group| &group.people);
        let characters = people.filter_map(|people| match people {
            People::Character(character) => Some(&character.name),
            People::Unnamed { .. } => None,
        });
        let questions = talks.values().flat_map(|talk| &talk.questions);
        let topics = questions.map(|question| match question {
            Question::Topic(topic) => &topic.name,
            Question::Job(job) => &job.name,
        });
        let all = [
            (Kind::Act, keys(&motions.acts)),
            (Kind::Area, keys(&map.areas)),
            (Kind::Character, characters.collect()),
            (Kind::Counted, counted.collect()),
            (Kind::Crate, keys(&map.crates)),
            (Kind::Difficulty, keys(&shared.difficulties)),
            (Kind::Fact, facts.collect()),
            (Kind::Faction, keys(&shared.factions)),
            (Kind::Gesture, keys(&motions.gestures)),
            (Kind::Group, keys(&cast.groups)),
            (Kind::Look, keys(&shared.looks)),
            (Kind::Objective, keys(objectives)),
            (Kind::Option, options.map(|option| &option.name).collect()),
            (Kind::Pastime, keys(&shared.pastimes)),
            (Kind::Point, keys(&map.points)),
            (Kind::Pose, keys(&motions.poses)),
            (Kind::Post, posts.map(|post| &post.name).collect()),
            (Kind::Profile, keys(&shared.profiles)),
            (Kind::Prop, keys(&shared.props)),
            (Kind::RespawnGroup, keys(&map.respawn_groups)),
            (Kind::Route, keys(&map.routes)),
            (Kind::ShownName, keys(&shared.shown_names)),
            (Kind::Side, cast.sides.iter().collect()),
            (Kind::Site, keys(&map.sites)),
            (Kind::Stage, keys(stages)),
            (Kind::Talk, keys(talks)),
            (Kind::Topic, topics.collect()),
            (
                Kind::Variant,
                head.variants.iter().map(|variant| &variant.name).collect(),
            ),
        ];
        let owned = all.into_iter().map(|(kind, names)| {
            let names = names.into_iter().cloned();
            (kind, names.collect())
        });
        owned.collect()
    }
}

impl Asks for Mission {
    fn asks(&mut self, each: &mut dyn FnMut(Kind, &mut Name)) {
        let Mission {
            sources: _,
            head,
            shared,
            map,
            cast,
            objectives,
            stages,
            talks,
            trials,
        } = self;
        head.asks(each);
        shared.asks(each);
        map.asks(each);
        cast.asks(each);
        objectives.asks(each);
        stages.asks(each);
        talks.asks(each);
        trials.asks(each);
    }
}

impl fmt::Display for NotDrawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no option of the variant '{}' was drawn", self.0)
    }
}
