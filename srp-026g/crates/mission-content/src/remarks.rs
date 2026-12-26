//! `remarks.kdl`: a friend's comments on what happens.

use std::collections::BTreeMap;

use mission::Name;
use mission::remark::Remark;

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::read::Given;
use crate::reader::Reader;
use crate::story::{event, fires};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Remark> {
    let told = definitions.told("remarks", "remark", remark).into_iter();
    told.filter_map(|(name, remark)| Some((name, remark?))).collect()
}

/// None for a remark on an event that is not compiled yet.
fn remark(reader: &mut Reader, line: Given) -> Option<Remark> {
    let on = event(reader, line.event());
    let only_if: Option<Written> = line.at_most_one("if");
    let lines = line.block().all("line").map(|line| line.one("t")).collect();
    Some(Remark {
        speaker: line.one("c"),
        on: on?,
        only_if: only_if.map(|written| reader.condition(&written)),
        fires: fires(line),
        calm: line.flag("calm"),
        rank: line.at_most_one::<i64>("rank").map_or(1, |rank| u8::try_from(rank).unwrap_or(1)),
        radio: line.flag("radio"),
        sees_down: line.flag("sees-down"),
        lines,
    })
}
