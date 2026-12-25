//! The routes that the story has its people walk.

use mission::Name;
use mission::words::How;

use crate::files::{File, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Mention};

/// An order to walk a route, or to carry a thing along one if its own way is shut.
pub(crate) struct Walk<'a> {
    pub file: &'a File,
    pub line: Given<'a>,
    /// A character or a group of the cast.
    pub who: String,
    pub route: Name,
    pub how: Option<How>,
}

pub(crate) fn walks(sources: &Sources) -> Vec<Walk<'_>> {
    let mut walks = Vec::new();
    for file in sources.own_files() {
        let steps = file.checked.lines().deep().into_iter();
        for step in steps.filter(|line| line.step() == Some(StepKind::Order)) {
            let Mention(who) = step.one("w");
            let order = step.block();
            let walked = order.any("walk").map(|line| (line, line.at_most_one::<Mention>("route"), line.at_most_one("how")));
            let carried = order.any("carry").map(|line| (line, line.at_most_one::<Mention>("fallback"), None));
            walks.extend(walked.chain(carried).filter_map(|(line, route, how)| {
                let route = Name::new(&route?.0)?;
                Some(Walk { file, line, who: who.clone(), route, how })
            }));
        }
    }
    walks
}

/// The characters whom a name of an order means, each with his line: the one of this name, or those of the group of this name.
pub(crate) fn ordered<'a>(sources: &'a Sources, who: &'a str) -> impl Iterator<Item = Given<'a>> {
    sources.groups().flat_map(move |(_, group)| {
        let whole = group.one::<Name>("id").as_str() == who;
        let named = group.block().any("character").filter(move |line| whole || line.one::<Name>("id").as_str() == who);
        let unnamed = group.block().any("characters").filter(move |_| whole);
        named.chain(unnamed)
    })
}
