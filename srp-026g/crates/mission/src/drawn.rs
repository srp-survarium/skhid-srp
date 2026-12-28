//! What is drawn when a match begins: one option of each variant, the posts of each camp that are manned, the way of each patrol,
//! and the place of each carried thing and of each thing that is found, and where the circle lies that shows one of
//! them as an area.

mod circles;

mod camps;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use crate::names::Asks;
use crate::story::Event;
use crate::trial::Trial;
use crate::{Choice, ForMatch, Mission, Name, Seconds, Variant};

/// A mission as one match plays it. Each alias in it has become the name of the thing that it stands for with the options
/// drawn, so whoever plays it meets none.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    mission: Mission,
    level: Name,
    /// The option of each variant.
    options: BTreeMap<Name, Name>,
    /// By thing, where the middle of its circle lies from it.
    circles: BTreeMap<Name, circles::Aside>,
}

/// What chance decides. Each has numbers of its own, so a mission with one more of the one draws the others as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    Options,
    Posts,
    Routes,
    Places,
    Stashes,
    Circles,
}

/// The way that a patrol or a post's walk was drawn. Who asks has a drawn mission, where `routes` has no more than that one.
pub fn drawn_route(routes: &[Name]) -> &Name {
    routes.first().expect("a walk has a route")
}

impl ForMatch {
    /// The mission of one match, for as long as that lasts. An option and a post are drawn as often as their weights say.
    /// `below` gives a number from 0 up to the one it is given, which it leaves out.
    pub fn draw(self, below: &mut dyn FnMut(Draw, i64) -> i64) -> Drawn {
        let options = self.options_drawn(&mut |all| below(Draw::Options, all));
        self.finished(options, &[], &[], below)
    }

    /// As [`ForMatch::draw`] by the trial's seed, but the variants, posts and routes that the trial names are as it says.
    /// All are drawn nonetheless, so naming an option leaves the others' draws as they were. Whoever plays trials draws
    /// by this.
    pub fn draw_for(self, trial: &Trial) -> Drawn {
        let mut seed = trial.seed;
        let mut below = |of: i64| (next(&mut seed) % of.unsigned_abs().max(1)) as i64;
        let mut options = self.options_drawn(&mut below);
        options.extend(trial.draws.iter().cloned());
        // A trial may name a post or a route by an alias, which stands for another thing with each option.
        let mut named = trial.clone();
        in_place_of_aliases(&mut named, &self.things(&options));
        let mut drawn = self.finished(options, &named.posts, &named.routes, &mut |_, all| below(all));
        // A thing that the trial says lies at a place lies there, whatever was drawn for it.
        for (thing, place) in &named.lies {
            if let Some(carried) = drawn.mission.carried.get_mut(thing) {
                carried.at = vec![place.clone()];
            }
            if let Some(find) = drawn.mission.finds.get_mut(thing) {
                find.at = vec![place.clone()];
            }
        }
        drawn
    }

    /// What each alias stands for with these options.
    fn things(&self, options: &BTreeMap<Name, Name>) -> BTreeMap<Name, Name> {
        let variants = self.head.variants.iter();
        let drawn = variants.flat_map(|variant| variant.options.iter().filter(|option| options.get(&variant.name) == Some(&option.name)));
        let aliases = drawn.flat_map(|option| &option.aliases);
        aliases.map(|alias| (alias.name.clone(), alias.names.clone())).collect()
    }

    /// The option of each variant, each drawn as often as its weight says.
    fn options_drawn(&self, below: &mut dyn FnMut(i64) -> i64) -> BTreeMap<Name, Name> {
        let options = self.head.variants.iter().filter_map(|variant| {
            let option = variant.draw(below)?;
            Some((variant.name.clone(), option.name.clone()))
        });
        options.collect()
    }

    /// The mission of these options, its posts and routes drawn; those that are named go before chance.
    fn finished(
        self,
        options: BTreeMap<Name, Name>,
        posts: &[Name],
        routes: &[Name],
        below: &mut dyn FnMut(Draw, i64) -> i64,
    ) -> Drawn {
        let mut drawn = Drawn::with(self, options);
        // The site of a group, or its route, may hang on an option.
        camps::draw_posts(&mut drawn.mission, posts, &mut |all| below(Draw::Posts, all));
        camps::draw_routes(&mut drawn.mission, routes, &mut |all| below(Draw::Routes, all));
        for thing in drawn.mission.carried.values_mut() {
            let places = thing.at.iter().map(|_| 1);
            let place = one_of(places, &mut |all| below(Draw::Places, all));
            let place = place.expect("a thing has a place");
            thing.at = vec![thing.at.swap_remove(place)];
        }
        for find in drawn.mission.finds.values_mut() {
            // The stashes have numbers of their own.
            let draw = if find.is_stash() { Draw::Stashes } else { Draw::Places };
            let points = i64::try_from(find.at.len()).expect("a line holds a short list");
            let at = usize::try_from(below(draw, points)).expect("a number from 0 up to the one asked with");
            find.at = vec![find.at.swap_remove(at)];
        }
        drawn.tell_places();
        let things = drawn.mission.carried.keys().chain(drawn.mission.finds.keys());
        drawn.circles = circles::draw(things, &mut |all| below(Draw::Circles, all));
        drawn
    }

    /// The mission with each choice of an option of each variant, for whoever tries them all. All its posts are manned
    /// and all its routes kept, as none of those is drawn.
    pub fn every_draw(&self) -> Vec<Drawn> {
        let draws = self.head.variants.iter().fold(vec![BTreeMap::new()], |draws, variant| {
            let with = |draw: &BTreeMap<Name, Name>| {
                let each = variant.options.iter().map(|option| {
                    let mut draw = draw.clone();
                    draw.insert(variant.name.clone(), option.name.clone());
                    draw
                });
                each.collect::<Vec<_>>()
            };
            draws.iter().flat_map(with).collect()
        });
        draws.into_iter().map(|options| Drawn::with(self.clone(), options)).collect()
    }
}

/// splitmix64: the same seed gives the same numbers on every machine.
fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut mixed = *seed;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

impl Drawn {
    /// Gives each task whose texts are told apart by places the one for where its thing lies.
    fn tell_places(&mut self) {
        let Mission { objectives, carried, finds, .. } = &mut self.mission;
        for (name, objective) in objectives {
            let carried = carried.values().filter(|thing| thing.task.as_ref() == Some(name));
            let named = finds.values().filter(|find| find.named().and_then(|named| named.task.as_ref()) == Some(name));
            let lies = carried.map(|thing| &thing.at[0]).chain(named.map(|find| find.place()));
            let text = lies.flat_map(|at| objective.text_at.iter().filter(move |(point, _)| point == at)).next();
            if let Some((_, text)) = text {
                objective.text = Some(text.clone());
            }
            objective.text_at.clear();
        }
    }

    /// Leaves these rules, each by the stage, chapter or track it stands in and its line, in their places with nothing to
    /// wait for, to ask or to do: for who reads through what a story can come to, once a rule can tell it nothing more. A
    /// match is never played so.
    pub fn silence(&mut self, rules: &BTreeSet<(Name, u32)>) {
        let Mission { stages, chapters, tracks, .. } = &mut self.mission;
        let stages = stages.iter_mut().map(|(name, stage)| (name, &mut stage.rules));
        let chapters = chapters.iter_mut().map(|(name, chapter)| (name, &mut chapter.rules));
        let tracks = tracks.iter_mut().map(|(name, track)| (name, &mut track.rules));
        for (within, own) in stages.chain(chapters).chain(tracks) {
            for rule in own {
                if rules.contains(&(within.clone(), rule.line)) {
                    // A standstill that never comes.
                    rule.on = Event::NoProgress(Seconds(f64::MAX));
                    rule.only_if = None;
                    rule.needs = None;
                    rule.steps.clear();
                }
            }
        }
    }

    /// With these options, by their variants, and all posts and routes.
    fn with(mission: ForMatch, options: BTreeMap<Name, Name>) -> Drawn {
        let things = mission.things(&options);
        let ForMatch { mut mission, level, .. } = mission;
        for option in mission.head.variants.iter_mut().flat_map(|variant| &mut variant.options) {
            option.aliases.clear();
        }
        in_place_of_aliases(&mut mission, &things);
        Drawn {
            mission,
            level,
            options,
            circles: BTreeMap::new(),
        }
    }

    /// The level that the match is played at.
    pub fn level(&self) -> &Name {
        &self.level
    }

    /// The option of each variant, by the variants' names.
    pub fn options(&self) -> &BTreeMap<Name, Name> {
        &self.options
    }

    /// Whether this option of the variant was drawn.
    pub fn has(&self, variant: &Name, option: &Name) -> bool {
        self.options.get(variant) == Some(option)
    }
}

impl Drawn {
    /// Who has joined another group in this match: [`crate::Cast::join`].
    pub fn set_joined(&mut self, joined: BTreeMap<usize, Name>) {
        self.mission.cast.joined = joined;
    }
}

impl Deref for Drawn {
    type Target = Mission;

    fn deref(&self) -> &Mission {
        &self.mission
    }
}

/// An alias has a name that nothing else has.
fn in_place_of_aliases(of: &mut impl Asks, things: &BTreeMap<Name, Name>) {
    of.asks(&mut |_, name| {
        if let Some(thing) = things.get(name) {
            name.clone_from(thing);
        }
    });
}

impl Variant {
    /// None: it has no option.
    fn draw(&self, below: &mut dyn FnMut(i64) -> i64) -> Option<&Choice> {
        let weights = self.options.iter().map(|option| option.weight.unwrap_or(1));
        one_of(weights, below).map(|option| &self.options[option])
    }
}

/// The number of one of these, each drawn as often as its weight says. None: there is none with a weight.
fn one_of(weights: impl Iterator<Item = i64> + Clone, below: &mut dyn FnMut(i64) -> i64) -> Option<usize> {
    let all: i64 = weights.clone().sum();
    let mut left = if all > 0 { below(all) } else { return None };
    weights.into_iter().position(|weight| {
        left -= weight;
        left < 0
    })
}
