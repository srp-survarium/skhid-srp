//! The names by which one part of a mission asks for another.
//!
//! Each file of this crate walks through its own types ([`Asks`]), each type with all its fields: a new field does not
//! compile until somebody has said what it asks for. So a mission is looked through once, when it is loaded, and whoever
//! plays it finds everything that it names.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::cutscene::player_name;
use crate::cast::{Cast, People};
use crate::story::Step;
use crate::talk::Question;
use crate::{Company, Mission, Name};

/// What a name asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameKind {
    Act,
    Ambush,
    Answer,
    Area,
    Character,
    Chapter,
    /// Whatever a line can count: a fact, the people of a group or of a side, the lives of a target.
    Counted,
    Crate,
    Cutscene,
    Difficulty,
    Door,
    Effect,
    Encounter,
    Fact,
    Faction,
    Gathering,
    Gesture,
    Group,
    Light,
    Look,
    Objective,
    Option,
    Pair,
    Pastime,
    Point,
    Pose,
    Post,
    Profile,
    Prop,
    Question,
    Remark,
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
    Work,
}

/// What a line for players counts under a name ([`NameKind::Counted`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counted {
    /// The value of the fact of this name.
    Fact,
    /// Those of them who live.
    Living(Company),
    /// What the target of this name has left.
    Lives,
}

/// As the language calls it.
impl fmt::Display for NameKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NameKind::Act => "act",
            NameKind::Ambush => "ambush",
            NameKind::Answer => "answer",
            NameKind::Area => "area",
            NameKind::Character => "character",
            NameKind::Chapter => "chapter",
            NameKind::Counted => "number",
            NameKind::Crate => "crate",
            NameKind::Cutscene => "cutscene",
            NameKind::Difficulty => "difficulty",
            NameKind::Door => "door",
            NameKind::Effect => "effect",
            NameKind::Encounter => "encounter",
            NameKind::Fact => "fact",
            NameKind::Faction => "faction",
            NameKind::Gathering => "gathering",
            NameKind::Gesture => "gesture",
            NameKind::Group => "group",
            NameKind::Light => "light",
            NameKind::Look => "look",
            NameKind::Objective => "objective",
            NameKind::Option => "option",
            NameKind::Pair => "pair",
            NameKind::Pastime => "pastime",
            NameKind::Point => "point",
            NameKind::Pose => "pose",
            NameKind::Post => "post",
            NameKind::Profile => "profile",
            NameKind::Prop => "prop",
            NameKind::Question => "question",
            NameKind::Remark => "remark",
            NameKind::RespawnGroup => "respawn-group",
            NameKind::Route => "route",
            NameKind::Scene => "scene",
            NameKind::ShownName => "shown-name",
            NameKind::Side => "side",
            NameKind::Site => "site",
            NameKind::Stage => "stage",
            NameKind::Talk => "talk",
            NameKind::Target => "target",
            NameKind::Thing => "thing",
            NameKind::Topic => "topic",
            NameKind::Track => "track",
            NameKind::Trap => "trap",
            NameKind::Variant => "variant",
            NameKind::Work => "work",
        })
    }
}

impl NameKind {
    /// Whether an alias can stand for it; for what a line counts, as that can be a group. Who somebody is, how he looks
    /// and whose side he is on is known before a match draws anything: its people are seated and dressed by then.
    fn can_be_drawn(self) -> bool {
        use NameKind::{Area, Counted, Group, Point, Route, Scene, Site};
        matches!(self, Area | Counted | Group | Point | Route | Scene | Site)
    }
}

/// A part of a mission that can ask for others.
pub(crate) trait Asks {
    /// Gives `each` every name by which it asks for something. The name of a clock is none: a clock is there while it
    /// runs, and nobody looks it up.
    ///
    /// It gives them to be changed: as a match begins, the thing that an option has drawn takes the place of its alias.
    /// Whoever looks a mission through goes the same way.
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name));
}

impl<T: Asks> Asks for Option<T> {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        self.iter_mut().for_each(|part| part.asks(each));
    }
}

impl<T: Asks> Asks for Vec<T> {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        self.iter_mut().for_each(|part| part.asks(each));
    }
}

impl<K, T: Asks> Asks for BTreeMap<K, T> {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        self.values_mut().for_each(|part| part.asks(each));
    }
}

/// Gives `each` these names, which all ask for the same.
pub(crate) fn all<'a>(
    kind: NameKind,
    names: impl IntoIterator<Item = &'a mut Name>,
    each: &mut dyn FnMut(NameKind, &mut Name),
) {
    names.into_iter().for_each(|name| each(kind, name));
}

impl Mission {
    /// Every name that the story asks for outside this side track: in its stages, chapters, other tracks, clocks, talks,
    /// scenes and tasks. What the cast, the map and the plans of the fights name is not the story's.
    pub fn story_asks_beside(&self, track: &Name) -> BTreeSet<(NameKind, Name)> {
        let mut tracks = self.tracks.clone();
        tracks.remove(track);
        self.story_asks_with(tracks)
    }

    /// The same, of the whole story.
    pub fn story_asks(&self) -> BTreeSet<(NameKind, Name)> {
        self.story_asks_with(self.tracks.clone())
    }

    fn story_asks_with(&self, mut tracks: BTreeMap<Name, crate::story::Track>) -> BTreeSet<(NameKind, Name)> {
        let mut asked = BTreeSet::new();
        let mut note = |kind, name: &mut Name| {
            asked.insert((kind, name.clone()));
        };
        tracks.asks(&mut note);
        self.stages.clone().asks(&mut note);
        self.chapters.clone().asks(&mut note);
        self.clocks.clone().asks(&mut note);
        self.talks.clone().asks(&mut note);
        self.scenes.clone().asks(&mut note);
        self.cutscenes.clone().asks(&mut note);
        self.objectives.clone().asks(&mut note);
        asked
    }

    /// What is counted under this name, if anything is.
    pub fn counted(&self, name: &Name) -> Option<Counted> {
        self.all_counted().remove(name)
    }

    /// If two of them have one name, it is the fact's first and then the group's.
    fn all_counted(&self) -> BTreeMap<Name, Counted> {
        let Cast { sides, groups, .. } = &self.cast;
        let living = |company: fn(Name) -> Company| {
            move |name: &Name| (name.clone(), Counted::Living(company(name.clone())))
        };
        let sides = sides.iter().map(living(Company::Side));
        let groups = groups.keys().map(living(Company::Group));
        let facts = self.head.facts.iter();
        let facts = facts.map(|fact| (fact.name.clone(), Counted::Fact));
        let targets = self.targets.keys().map(|name| (name.clone(), Counted::Lives));
        sides.chain(groups).chain(targets).chain(facts).collect()
    }

    /// A name that asks for something the mission does not have, if there is one.
    pub(crate) fn unknown(&mut self) -> Option<(NameKind, Name)> {
        let mut given = self.given();
        given.extend(self.asked_of_the_players());
        let variants = self.head.variants.clone();
        let mut unknown = None;
        self.asks(&mut |kind, name| {
            let names = given.get(&kind);
            let is_given = |name: &Name| names.is_some_and(|names| names.contains(name));
            let is_alias = || {
                let mut things = variants.iter().filter_map(|variant| variant.things(name));
                kind.can_be_drawn() && things.any(|things| things.into_iter().all(is_given))
            };
            if unknown.is_none() && !is_given(name) && !is_alias() {
                unknown = Some((kind, name.clone()));
            }
        });
        unknown
    }

    /// The questions that steps put to the players, and their answers.
    fn asked_of_the_players(&mut self) -> [(NameKind, BTreeSet<Name>); 2] {
        let mut questions = BTreeSet::new();
        let mut answers = BTreeSet::new();
        self.each_step(&mut |step| {
            if let Step::Ask(ask) = step {
                questions.insert(ask.question.clone());
                answers.extend(ask.answers.iter().map(|offered| offered.name.clone()));
            }
        });
        [(NameKind::Question, questions), (NameKind::Answer, answers)]
    }

    /// Everything that can be asked for and is there. Of the kinds that are left out no mission can be compiled yet that
    /// has one, so nothing can ask for them.
    ///
    /// A post, an option and a topic only have to be somewhere in the mission. That each belongs to the site, the variant or
    /// the talk that asks for it, the reader of the mission's files has seen to.
    fn given(&self) -> BTreeMap<NameKind, BTreeSet<Name>> {
        fn keys<T>(table: &BTreeMap<Name, T>) -> Vec<&Name> {
            table.keys().collect()
        }
        let Mission {
            sources: _,
            head,
            shared,
            map,
            cast,
            traps,
            targets,
            carried,
            finds,
            levers,
            effects,
            doors,
            objectives,
            stages,
            chapters,
            tracks,
            clocks: _,
            talks,
            scenes,
            cutscenes,
            remarks,
            encounters,
            ambushes,
            trials: _,
            translations: _,
        } = self;
        let motions = &shared.motions;
        let facts = head.facts.iter().map(|fact| &fact.name);
        let counted = self.all_counted();
        let options = head.variants.iter().flat_map(|variant| &variant.options);
        let posts = map.sites.values().flat_map(|site| &site.posts);
        let people = cast.groups.values().flat_map(|group| &group.people);
        let characters = people.filter_map(|people| match people {
            People::Character(character) => Some(&character.name),
            People::Unnamed { .. } | People::Wave { .. } => None,
        });
        // A part of a scene is named in its steps as a character is.
        let parts = scenes.values().flat_map(|scene| scene.roles.keys());
        let parts = parts.chain(cutscenes.values().flat_map(|cutscene| cutscene.roles.keys()));
        // So are the players who are actors of a short scene.
        let most = cutscenes.values().map(|cutscene| cutscene.players).max().unwrap_or(0);
        let players: Vec<Name> = (1..=most).map(player_name).collect();
        let parts = parts.chain(&players);
        let questions = talks.values().flat_map(|talk| &talk.questions);
        let topics = questions.map(|question| match question {
            Question::Topic(topic) => &topic.name,
            Question::Job(job) => &job.name,
        });
        let all = [
            (NameKind::Act, keys(&motions.acts)),
            (NameKind::Ambush, keys(ambushes)),
            (NameKind::Area, keys(&map.areas)),
            (NameKind::Chapter, keys(chapters)),
            (NameKind::Character, characters.chain(parts).collect()),
            (NameKind::Counted, keys(&counted)),
            (NameKind::Crate, keys(&map.crates)),
            (NameKind::Cutscene, keys(cutscenes)),
            (NameKind::Difficulty, keys(&shared.difficulties)),
            (NameKind::Encounter, keys(encounters)),
            (NameKind::Fact, facts.collect()),
            (NameKind::Faction, keys(&shared.factions)),
            (NameKind::Gathering, map.sites.values().flat_map(|site| keys(&site.gatherings)).collect()),
            (NameKind::Gesture, keys(&motions.gestures)),
            (NameKind::Group, keys(&cast.groups)),
            (NameKind::Light, keys(&shared.lights)),
            (NameKind::Look, keys(&shared.looks)),
            (NameKind::Objective, keys(objectives)),
            (
                NameKind::Option,
                options.map(|option| &option.name).collect(),
            ),
            (NameKind::Door, keys(doors)),
            (NameKind::Pair, keys(&motions.pairs)),
            (NameKind::Pastime, keys(&shared.pastimes)),
            (NameKind::Point, keys(&map.points)),
            (NameKind::Pose, keys(&motions.poses)),
            (NameKind::Post, posts.map(|post| &post.name).collect()),
            (NameKind::Profile, keys(&shared.profiles)),
            (NameKind::Prop, keys(&shared.props)),
            (NameKind::Remark, keys(remarks)),
            (NameKind::RespawnGroup, keys(&map.respawn_groups)),
            (NameKind::Route, keys(&map.routes)),
            (NameKind::Scene, keys(scenes)),
            (NameKind::ShownName, keys(&shared.shown_names)),
            (NameKind::Side, cast.sides.iter().collect()),
            (NameKind::Site, keys(&map.sites)),
            (NameKind::Stage, keys(stages)),
            (NameKind::Talk, keys(talks)),
            (NameKind::Target, keys(targets)),
            // The things of a mission: those that are carried, those that are found and the levers.
            (NameKind::Thing, keys(carried).into_iter().chain(keys(finds)).chain(keys(levers)).collect()),
            (NameKind::Topic, topics.collect()),
            (NameKind::Track, keys(tracks)),
            (NameKind::Trap, keys(traps)),
            (NameKind::Effect, keys(effects)),
            (
                NameKind::Variant,
                head.variants.iter().map(|variant| &variant.name).collect(),
            ),
            (NameKind::Work, keys(&motions.works)),
        ];
        let owned = all.into_iter().map(|(kind, names)| {
            let names = names.into_iter().cloned();
            (kind, names.collect())
        });
        owned.collect()
    }
}

impl Asks for Mission {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Mission {
            sources: _,
            head,
            shared,
            map,
            cast,
            traps,
            targets,
            carried,
            finds,
            levers,
            effects,
            doors,
            objectives,
            stages,
            chapters,
            tracks,
            clocks,
            talks,
            scenes,
            cutscenes,
            remarks,
            encounters,
            ambushes,
            trials,
            translations,
        } = self;
        head.asks(each);
        shared.asks(each);
        map.asks(each);
        cast.asks(each);
        traps.asks(each);
        targets.asks(each);
        carried.asks(each);
        finds.asks(each);
        levers.asks(each);
        effects.asks(each);
        doors.asks(each);
        objectives.asks(each);
        stages.asks(each);
        chapters.asks(each);
        tracks.asks(each);
        clocks.asks(each);
        talks.asks(each);
        scenes.asks(each);
        cutscenes.asks(each);
        remarks.asks(each);
        encounters.asks(each);
        ambushes.asks(each);
        trials.asks(each);
        translations.asks(each);
    }
}
