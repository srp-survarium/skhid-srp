//! A camp whose men stay home has a home: the site that it holds.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::Name;

use super::Breach;
use crate::files::{File, FileFault, Sources};
use crate::read::Given;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeSlip {
    /// The group is to stay home and holds no site.
    NoSite { group: Name },
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let homeless = sources.groups().filter(|(_, line)| {
        let holds_a_site = line.block().at_most_once("life").is_some_and(|life| life.block().at_most_once("site").is_some());
        line.flag("stays-home") && !holds_a_site
    });
    let fault = |(file, line): (&File, Given)| {
        let slip = HomeSlip::NoSite { group: line.one("id") };
        file.fault(line.node.line, Breach::Home(slip))
    };
    homeless.map(fault).collect()
}

impl fmt::Display for HomeSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HomeSlip::NoSite { group } => write!(f, "'{group}' is to stay home and holds no site: give it 'life' with a 'site', or leave 'stays-home' out"),
        }
    }
}
