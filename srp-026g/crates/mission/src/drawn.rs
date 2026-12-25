//! What is drawn when a match begins: one option of each variant.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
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

/// None of the options of this variant was named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDrawn(pub Name);

impl ForMatch {
    /// Draws an option of each variant, each as often as its weight says. `below` gives a number from 0 up to the one it is
    /// given, which it leaves out.
    pub fn draw(self, below: &mut dyn FnMut(i64) -> i64) -> Drawn {
        let options = self.head.variants.iter().filter_map(|variant| {
            let option = variant.draw(below)?;
            Some((variant.name.clone(), option.name.clone()))
        });
        let options = options.collect();
        Drawn::of(self, options)
    }

    /// As [`ForMatch::draw`] by the trial's seed, but the variants whose option the trial names have that one. Every
    /// variant is drawn, so naming one leaves the others' draws as they were. Whoever plays trials draws by this.
    pub fn draw_for(self, trial: &Trial) -> Drawn {
        let mut seed = trial.seed;
        let mut below = |of: i64| (next(&mut seed) % of.unsigned_abs().max(1)) as i64;
        let options = self.head.variants.iter().filter_map(|variant| {
            let drawn = variant.draw(&mut below)?;
            let named = trial.draws.iter().find(|(of, _)| *of == variant.name);
            let option = named.map_or(&drawn.name, |(_, option)| option);
            Some((variant.name.clone(), option.clone()))
        });
        let options = options.collect();
        Drawn::of(self, options)
    }

    /// The mission with these options drawn, by their variants.
    pub fn drawn(self, options: &BTreeMap<Name, Name>) -> Result<Drawn, NotDrawn> {
        let is_named = |variant: &Variant| {
            let name = options.get(&variant.name);
            variant
                .options
                .iter()
                .any(|option| Some(&option.name) == name)
        };
        match self.head.variants.iter().find(|variant| !is_named(variant)) {
            Some(variant) => Err(NotDrawn(variant.name.clone())),
            None => Ok(Drawn::of(self, options.clone())),
        }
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
    fn of(mission: ForMatch, options: BTreeMap<Name, Name>) -> Drawn {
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
        let weight = |option: &Choice| option.weight.unwrap_or(1);
        let all: i64 = self.options.iter().map(weight).sum();
        let mut left = if all > 0 { below(all) } else { return None };
        self.options.iter().find(|option| {
            left -= weight(option);
            left < 0
        })
    }
}

impl std::error::Error for NotDrawn {}

impl fmt::Display for NotDrawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no option of the variant '{}' was drawn", self.0)
    }
}
