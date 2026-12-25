//! What is drawn when a match begins: one option of each variant, the posts of each camp that are manned, and the way of each patrol.

mod camps;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ops::Deref;

use crate::names::Asks;
use crate::trial::Trial;
use crate::{Choice, ForMatch, Mission, Name, Variant};

/// A mission as one match plays it. Each alias in it has become the name of the thing that it stands for with the options
/// drawn, so whoever plays it meets none.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    mission: Mission,
    level: Name,
    /// The option of each variant.
    options: BTreeMap<Name, Name>,
}

/// What chance decides. Each has numbers of its own, so a mission with one more of the one draws the others as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    Options,
    Posts,
    Routes,
}

/// The way that a patrol or a post's walk was drawn. Who asks has a drawn mission, where `routes` has no more than that one.
pub fn drawn_route(routes: &[Name]) -> &Name {
    routes.first().expect("a walk has a route")
}

impl ForMatch {
    /// The mission of one match, for as long as that lasts. An option and a post are drawn as often as their weights say.
    /// `below` gives a number from 0 up to the one it is given, which it leaves out.
    pub fn draw(self, below: &mut dyn FnMut(Draw, i64) -> i64) -> Drawn {
        self.draw_beside(None, below)
    }

    /// The mission as this trial of it is played: what the trial names is drawn, and the rest by its seed. Whoever plays
    /// trials draws by this.
    pub fn draw_for(self, trial: &Trial) -> Drawn {
        let mut seeds = trial.seed;
        let [mut options, mut posts, mut routes] = [(); 3].map(|()| next(&mut seeds));
        self.draw_beside(Some(trial), &mut |which, all| {
            let seed = match which {
                Draw::Options => &mut options,
                Draw::Posts => &mut posts,
                Draw::Routes => &mut routes,
            };
            (next(seed) % all.unsigned_abs().max(1)) as i64
        })
    }

    /// Every variant is drawn, those too whose option is named, so naming one leaves the others' draws as they were.
    fn draw_beside(self, named: Option<&Trial>, below: &mut dyn FnMut(Draw, i64) -> i64) -> Drawn {
        let options = self.head.variants.iter().filter_map(|variant| {
            let drawn = variant.draw(&mut |all| below(Draw::Options, all))?;
            let named = named.and_then(|trial| trial.draws.iter().find(|(of, _)| *of == variant.name));
            let option = named.map_or(&drawn.name, |(_, option)| option);
            Some((variant.name.clone(), option.clone()))
        });
        let options: BTreeMap<Name, Name> = options.collect();
        let things = self.things(&options);
        let mut drawn = Drawn::with(self, options, &things);
        // The site of a group, or its route, may hang on an option.
        if let Some(mut trial) = named.cloned() {
            in_place_of_aliases(&mut trial, &things);
            camps::name_posts(&mut drawn.mission, &trial.posts);
            camps::name_routes(&mut drawn.mission, &trial.routes);
        }
        camps::draw_posts(&mut drawn.mission, &mut |all| below(Draw::Posts, all));
        camps::draw_routes(&mut drawn.mission, &mut |all| below(Draw::Routes, all));
        drawn
    }

    /// What each alias stands for with these options.
    fn things(&self, options: &BTreeMap<Name, Name>) -> BTreeMap<Name, Name> {
        let variants = self.head.variants.iter();
        let drawn = variants.flat_map(|variant| variant.options.iter().filter(|option| options.get(&variant.name) == Some(&option.name)));
        let aliases = drawn.flat_map(|option| &option.aliases);
        aliases.map(|alias| (alias.name.clone(), alias.names.clone())).collect()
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

/// splitmix64: the same seed gives the same numbers on every machine.
fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut mixed = *seed;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

impl Drawn {
    /// With these options, by their variants, and all posts and routes. `things`: what the aliases stand for then.
    fn with(mission: ForMatch, options: BTreeMap<Name, Name>, things: &BTreeMap<Name, Name>) -> Drawn {
        let ForMatch { mut mission, level } = mission;
        for option in mission.head.variants.iter_mut().flat_map(|variant| &mut variant.options) {
            option.aliases.clear();
        }
        in_place_of_aliases(&mut mission, things);
        Drawn {
            mission,
            level,
            options,
        }
    }

    /// The level that the match is played at.
    pub fn level(&self) -> &Name {
        &self.level
    }

    /// Whether this option of the variant was drawn.
    pub fn has(&self, variant: &Name, option: &Name) -> bool {
        self.options.get(variant) == Some(option)
    }
}

impl Deref for Drawn {
    type Target = Mission;

    fn deref(&self) -> &Mission {
        &self.mission
    }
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
