//! The order back of a small camp: it has somewhere to go, those it calls are others of its own side, and it can do what
//! its line says.

use mission::Name;

use super::{AFTER_DEAD, EncounterSlip};
use crate::files::Sources;
use crate::read::Given;

/// What is wrong in the `order-back` line of the `encounter`, each with its line.
pub(super) fn faults<'a>(sources: &Sources, encounter: Given<'a>) -> Vec<(Given<'a>, EncounterSlip)> {
    let block = encounter.block();
    let Some(line) = block.at_most_once("order-back") else {
        return Vec::new();
    };
    let group: Name = encounter.one("group");
    let mut slips = Vec::new();
    if block.at_most_once("retreat").is_none() {
        slips.push(EncounterSlip::OrderBackNowhere);
    }
    let calls: Vec<Name> = line.at_most_one("calls").unwrap_or_default();
    let side_of = |group: &Name| cast_line(sources, group).map(|line| line.one::<Name>("side"));
    for (place, called) in calls.iter().enumerate() {
        if *called == group || calls[..place].contains(called) {
            slips.push(EncounterSlip::CalledTwice(called.clone()));
        } else if side_of(called) != side_of(&group) {
            slips.push(EncounterSlip::CalledStranger(called.clone()));
        }
    }
    slips.into_iter().map(|slip| (line, slip)).collect()
}

/// What may be as meant and is rarely so: nobody can ever be told, or nobody is left to go.
pub(super) fn warnings<'a>(sources: &Sources, encounter: Given<'a>) -> Vec<(Given<'a>, EncounterSlip)> {
    let block = encounter.block();
    let Some(line) = block.at_most_once("order-back") else {
        return Vec::new();
    };
    let group: Name = encounter.one("group");
    let Some(camp) = cast_line(sources, &group) else {
        return Vec::new();
    };
    let camp = camp.block();
    let mut slips = Vec::new();
    let home = camp.at_most_once("life").and_then(|life| life.block().at_most_once("site"));
    let home = home.map(|site| site.one::<Name>("site"));
    let haven = block.at_most_once("retreat").and_then(|retreat| retreat.at_most_one::<Name>("site"));
    let has_radio = |site: Option<Name>| site.is_some_and(|site| site_has_radio(sources, &site));
    if !has_radio(home) || !has_radio(haven) {
        slips.push(EncounterSlip::NobodyRadios);
    }
    let after_dead = line.at_most_one::<i64>("after-dead").unwrap_or(i64::from(AFTER_DEAD));
    let named = camp.all("character").count() as i64;
    let unnamed: i64 = camp.all("characters").map(|line| line.one::<i64>("n")).sum();
    if after_dead >= named + unnamed {
        slips.push(EncounterSlip::NobodyLeft);
    }
    slips.into_iter().map(|slip| (line, slip)).collect()
}

fn cast_line<'a>(sources: &'a Sources, group: &Name) -> Option<Given<'a>> {
    sources.groups().map(|(_, line)| line).find(|line| line.one::<Name>("id") == *group)
}

fn site_has_radio(sources: &Sources, site: &Name) -> bool {
    let files = sources.map_files().filter(|file| file.checked.block() == "sites");
    let mut sites = files.flat_map(|file| file.checked.lines().all("site"));
    sites.any(|line| line.one::<Name>("id") == *site && line.block().at_most_once("radio").is_some())
}
