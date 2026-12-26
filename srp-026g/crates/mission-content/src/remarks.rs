//! `remarks.kdl`: a friend's comments on what happens.

use std::collections::BTreeMap;

use mission::remark::Remark;
use mission::story::{Fires, Gesturing};
use mission::{Name, Seconds, Text};

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::forms::EventKind;
use crate::read::Given;
use crate::reader::Reader;
use crate::story::{event, fires};
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Remark> {
    let told = definitions.told("remarks", "remark", remark).into_iter();
    told.filter_map(|(name, remark)| Some((name, remark?))).collect()
}

/// None for a remark on an event that is not compiled yet.
fn remark(reader: &mut Reader, line: Given) -> Option<Remark> {
    let on = event(reader, line.event());
    let only_if: Option<Written> = line.at_most_one("if");
    let lines: Vec<Text> = line.block().all("line").map(|line| line.one("t")).collect();
    let each_once = line.flag("each-once");
    let fires = fires(line);
    if each_once && (!matches!(fires, Fires::Again(_)) || lines.len() < 2) {
        reader.fault(Fault::new(line.node.line, Unfit::EachOnceSaysOne));
    }
    // A remark begins no talk that a free line could be asked for.
    if EventKind::of(line.event().word()) == Some(EventKind::Enter) && line.event().has("in-sight") {
        reader.fault(Fault::new(line.node.line, Unfit::SightWithoutTalk));
    }
    let gesture: Option<Name> = line.at_most_one("gesture");
    let at = reader.at_most_one(line, "point-at");
    if gesture.is_none() && at.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::PointsWithoutGesture));
    }
    Some(Remark {
        speaker: line.one("c"),
        on: on?,
        only_if: only_if.map(|written| reader.condition(&written)),
        fires,
        calm: line.flag("calm"),
        each_once,
        low: line.flag("low"),
        face: reader.at_most_one(line, "face"),
        gesture: gesture.map(|gesture| Gesturing { gesture, at }),
        after: line.at_most_one("after").unwrap_or(Seconds(0.0)),
        rank: line.at_most_one::<i64>("rank").map_or(1, |rank| u8::try_from(rank).unwrap_or(1)),
        radio: line.flag("radio"),
        sees_down: line.flag("sees-down"),
        lines,
    })
}
