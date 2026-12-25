//! What a match has room for: the numbers are the rule's own ([`mission_rule`]). A mission that asks for more would be
//! refused by the server as it starts.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;
use mission::map::Position;
use mission_rule::tables::Point;
use mission_rule::{PLACES, PointRow, SOUNDS};

use super::{Breach, Men};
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
    /// So many men have no bodies in a match with so many players.
    Men { men: i64, players: i64 },
}

pub(super) fn faults(sources: &Sources, men: &Men) -> Vec<FileFault> {
    let mut faults = far_points(sources);
    faults.extend(points_without_room(sources));
    faults.extend(bells_without_room(sources));
    faults.extend(men_without_bodies(sources, men));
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

/// The match with the most players has the most men and the fewest bodies for them.
fn men_without_bodies(sources: &Sources, men: &Men) -> Option<FileFault> {
    let (men, players) = (men.everybody()?, sources.head().humans.most);
    if men + players <= i64::from(PLACES) {
        return None;
    }
    let head = sources.head_file();
    let line = head.checked.lines().once("mission").block().once("humans");
    Some(head.fault(line.node.line, Breach::Limit(LimitSlip::Men { men, players })))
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
            LimitSlip::Men { men, players } => write!(
                f,
                "the mission has {men} men at its hardest level, those of every wave among them, and beside its players \
                 ({players}) a match has bodies for {}",
                i64::from(PLACES) - players
            ),
        }
    }
}
