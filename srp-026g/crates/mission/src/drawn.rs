//! What is drawn when a match begins: one option of each variant, the posts of each camp that are manned, and the way of each patrol.

mod camps;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ops::Deref;

use crate::names::Asks;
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
        let options = self.head.variants.iter().filter_map(|variant| {
            let option = variant.draw(&mut |all| below(Draw::Options, all))?;
            Some((variant.name.clone(), option.name.clone()))
        });
        let options = options.collect();
        let mut drawn = Drawn::with(self, options);
        // The site of a group, or its route, may hang on an option.
        camps::draw_posts(&mut drawn.mission, &mut |all| below(Draw::Posts, all));
        camps::draw_routes(&mut drawn.mission, &mut |all| below(Draw::Routes, all));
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

impl Drawn {
    /// With these options, by their variants, and all posts and routes.
    fn with(mission: ForMatch, options: BTreeMap<Name, Name>) -> Drawn {
        let ForMatch { mut mission, level } = mission;
        let mut things = BTreeMap::new();
        for variant in &mut mission.head.variants {
            for option in &mut variant.options {
                let aliases = std::mem::take(&mut option.aliases);
                if options.get(&variant.name) == Some(&option.name) {
                    things.extend(aliases.into_iter().map(|alias| (alias.name, alias.names)));
                }
            }
        }
        // An alias has a name that nothing else has.
        mission.asks(&mut |_, name| {
            if let Some(thing) = things.get(name) {
                name.clone_from(thing);
            }
        });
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

    /// The option of each variant, by the variants' names.
    pub fn options(&self) -> &BTreeMap<Name, Name> {
        &self.options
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
