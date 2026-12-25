//! What a match has room for on its map: the numbers are the rule's own ([`mission_rule`]), and the stashes' is that of the
//! report a player is sent at its end ([`mission_report`]). A mission that asks for more would be
//! refused by the server as it starts. Whether its people have bodies is asked of each match that it offers ([`super::cast`]).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::words::ThingKind;
use mission::map::Position;
use mission_rule::tables::Point;
use mission_rule::{PointRow, SOUNDS};

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::map::position;
use crate::reach::points;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitSlip {
    /// So far from the middle of the map that the games cannot be told where it is.
    TooFar(Name),
    /// This is the first point for which there is no room, of so many.
    Points(usize),
    /// The bell of this site is the first for which there is no room, of so many.
    Bells(usize),
    /// The mission has so many stashes, more than the results screen holds.
    Stashes(usize),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = far_points(sources);
    faults.extend(points_without_room(sources));
    faults.extend(bells_without_room(sources));
    faults.extend(stashes_without_room(sources));
    faults
}

fn far_points(sources: &Sources) -> Vec<FileFault> {
    let far = points(sources).filter(|(_, line)| {
        let Position { x, y, z } = position(*line);
        Point::at([x, y, z].map(|metres| metres as f32), 0.0).is_none()
    });
    far.map(|(file, line)| {
        file.fault(line.node.line, Breach::Limit(LimitSlip::TooFar(line.one("id"))))
    })
    .collect()
}

fn points_without_room(sources: &Sources) -> Option<FileFault> {
    let points: Vec<_> = points(sources).collect();
    let (file, line) = points.get(PointRow::COUNT)?;
    Some(file.fault(line.node.line, Breach::Limit(LimitSlip::Points(points.len()))))
}

/// Several sites can have one bell.
fn bells_without_room(sources: &Sources) -> Option<FileFault> {
    let files = sources.map_files().filter(|file| file.checked.block() == "sites");
    let sites = files.flat_map(|file| file.checked.lines().all("site").map(move |site| (file, site)));
    let mut bells = BTreeSet::new();
    let mut first_without = None;
    for (file, site) in sites {
        let Some(bell) = site.block().at_most_once("alarm") else {
            continue;
        };
        bells.insert(bell.one::<Name>("at"));
        if bells.len() > usize::from(SOUNDS) {
            first_without.get_or_insert((file, bell.node.line));
        }
    }
    let (file, line) = first_without?;
    Some(file.fault(line, Breach::Limit(LimitSlip::Bells(bells.len()))))
}

fn stashes_without_room(sources: &Sources) -> Option<FileFault> {
    let stashes = sources.things_of(ThingKind::Stash);
    let (file, line) = stashes.get(mission_report::MOST_ITEMS)?;
    Some(file.fault(line.node.line, Breach::Limit(LimitSlip::Stashes(stashes.len()))))
}

impl fmt::Display for LimitSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LimitSlip::TooFar(point) => write!(
                f,
                "the point '{point}' lies too far out: a match can have one up to {:.0} m from the middle of its map, \
                 along each axis",
                Point::FARTHEST_M.floor()
            ),
            LimitSlip::Points(points) => write!(
                f,
                "no room for this point: the map has {points} with its seats, and a match has {} of them",
                PointRow::COUNT
            ),
            LimitSlip::Bells(bells) => write!(
                f,
                "no room for this bell: the map's sites have {bells}, and a match has {SOUNDS} of them"
            ),
            LimitSlip::Stashes(stashes) => write!(
                f,
                "no room for this stash: the mission has {stashes}, and its results screen shows {}",
                mission_report::MOST_ITEMS
            ),
        }
    }
}
