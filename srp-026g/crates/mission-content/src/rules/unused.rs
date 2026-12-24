//! What a mission gives a name to, it uses.

use std::collections::BTreeSet;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Layer, Part, Sources};
use crate::kdl::Value;
use crate::lists::{Kind, Thing};
use crate::names::{Found, words};

/// The kinds of thing that stand in a mission's files only to be named elsewhere. Facts have rules of their own.
const KINDS: [Thing; 10] = [
    STAGE,
    VARIANT,
    ALIAS,
    Thing("track"),
    Thing("objective"),
    Thing("talk"),
    Thing("scene"),
    Thing("cutscene"),
    Thing("encounter"),
    Thing("ambush"),
];
const STAGE: Thing = Thing("stage");
const VARIANT: Thing = Thing("variant");
const ALIAS: Thing = Thing("alias");

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let used = used(sources);
    let mut told = BTreeSet::new();
    let mut faults = Vec::new();
    for file in sources.own_files() {
        for held in &file.checked.values {
            let (Kind::New(thing), Value::Word(word)) = (held.kind, &held.value) else {
                continue;
            };
            let unused = KINDS.contains(thing) && !used.contains(&(*thing, word.clone()));
            // Every option of a variant gives the same alias.
            if unused && told.insert((thing, word)) {
                let breach = Breach::Unused {
                    thing: *thing,
                    name: word.clone(),
                };
                faults.push(file.fault(held.line, breach));
            }
        }
    }
    faults
}

/// The things that the mission's files name. The order of the stages and the tests only list them.
fn used(sources: &Sources) -> BTreeSet<(Thing, String)> {
    let head = sources.head();
    let mut used = BTreeSet::new();
    let first = head.stages.iter().take(1);
    used.extend(first.map(|stage| (STAGE, stage.to_string())));
    let with_aliases = head.variants.iter().filter(|variant| {
        let mut options = variant.options.iter();
        options.any(|option| !option.aliases.is_empty())
    });
    used.extend(with_aliases.map(|variant| (VARIANT, variant.name.to_string())));
    let aliases: BTreeSet<&Name> = head
        .variants
        .iter()
        .flat_map(|variant| &variant.options)
        .flat_map(|option| &option.aliases)
        .map(|alias| &alias.name)
        .collect();
    let telling = sources
        .own_files()
        .filter(|file| file.checked.block() != "test-file");
    for file in telling {
        for (thing, name) in named_in(sources, file) {
            let thing = if aliases.contains(&name) {
                ALIAS
            } else {
                thing
            };
            used.insert((thing, name.to_string()));
        }
    }
    used
}

fn named_in(sources: &Sources, file: &File) -> Vec<(Thing, Name)> {
    let is_head = matches!(file.layer, Layer::Mission(Part::Head(_)));
    let names = sources.seen_from(file);
    let words = file
        .checked
        .values
        .iter()
        .flat_map(|held| words(held.kind, &held.value));
    let words = words.filter(|(kind, _)| !(is_head && kind.things() == [STAGE]));
    let named = words.filter(|(kind, _)| !kind.things().is_empty());
    let found = named.filter_map(|(kind, word)| match names.find(kind, &word) {
        Ok(Found::Named(thing, name)) => Some((thing, name)),
        Ok(Found::Word(_)) => None,
        Err(why) => panic!("a name that was looked up: {why}"),
    });
    found.collect()
}
