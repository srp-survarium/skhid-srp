//! What a match has room for on its map: the numbers are the rule's own ([`mission_rule`]), and the stashes' is that of the
//! report a player is sent at its end ([`mission_report`]). A mission that asks for more would be
//! refused by the server as it starts. Whether its people have bodies is asked of each match that it offers ([`super::cast`]).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use mission::words::{RevealHow, ShownHow};
use mission::Name;
use mission::words::ThingKind;
use mission::map::Position;
use mission::story::MOST_PINS;
use mission_rule::tables::Point;
use mission_rule::{PointRow, SHOTS, SOUNDS};

use super::Breach;
use crate::files::{File, FileFault, Sources};
use crate::forms::StepKind;
use crate::map::position;
use crate::names::words;
use crate::reach::points;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitSlip {
    /// So far from the middle of the map that the games cannot be told where it is.
    TooFar(Name),
    /// This is the first point for which there is no room, of so many.
    Points(usize),
    /// The mission's sounds are more than a match has rows for: what takes a row, in the rows' order.
    Sounds(Vec<String>),
    /// The mission has so many stashes, more than the results screen holds.
    Stashes(usize),
    /// This is the first marked place for whose pin a panel has no room, of so many.
    Pins(usize),
    /// This is the first shot for which there is no room, of so many in all the short scenes together.
    Shots(usize),
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let mut faults = far_points(sources);
    faults.extend(points_without_room(sources));
    faults.extend(sounds_without_room(sources));
    faults.extend(stashes_without_room(sources));
    faults.extend(pins_without_room(sources));
    faults.extend(shots_without_room(sources));
    faults
}

/// The match has one table of shots, for all the short scenes of the mission: the shots of each scene's own run, and
/// those of the topics of the talks that it opens, which are told at the scene's line.
fn shots_without_room(sources: &Sources) -> Option<FileFault> {
    let cutscenes = crate::scenes::cutscenes(&mut sources.definitions());
    let files = sources.files().iter().filter(|file| file.checked.block() == "scene-file");
    let mut shots = Vec::new();
    for file in files {
        for scene in file.checked.lines().any("cutscene") {
            let name: Name = scene.one("id");
            let of_topics = cutscenes.get(&name).map_or(0, |one| one.filmed().count() - one.shots.len());
            let own = scene.block().any("shot").map(|shot| shot.node.line);
            shots.extend(own.chain(std::iter::repeat_n(scene.node.line, of_topics)).map(|line| (file, line)));
        }
    }
    let &(file, line) = shots.get(usize::from(SHOTS))?;
    Some(file.fault(line, Breach::Limit(LimitSlip::Shots(shots.len()))))
}

/// A pin is of a place: however often it is pinned, it is one. A marker sets one, and a thing whose place is known
/// has one.
fn pins_without_room(sources: &Sources) -> Option<FileFault> {
    let mut places = BTreeSet::new();
    let mut first_without = None;
    for (file, line, place) in pinned(sources) {
        places.insert(place);
        if places.len() > MOST_PINS {
            first_without.get_or_insert((file, line));
        }
    }
    let (file, line) = first_without?;
    Some(file.fault(line, Breach::Limit(LimitSlip::Pins(places.len()))))
}

/// Each place that the files can have pinned, with the line that does so.
fn pinned(sources: &Sources) -> impl Iterator<Item = (&File, u32, String)> {
    let marked = sources.own_files().flat_map(|file| {
        let markers = file.checked.values.iter().filter(|held| (held.word, held.key) == ("marker", Some("at")));
        markers.flat_map(move |held| {
            let places = words(held.kind, &held.value).into_iter();
            places.map(move |(_, place)| (file, held.line, place.to_owned()))
        })
    });
    let exact = sources.things().filter(|(_, line)| line.at_most_one::<ShownHow>("shown") == Some(ShownHow::Exact));
    let exact = exact.map(|(file, line)| (file, line.node.line, line.one::<Name>("id").to_string()));
    let revealed = sources.own_files().flat_map(|file| {
        let lines = file.checked.lines().deep().into_iter();
        let lines = lines.filter(|line| line.step() == Some(StepKind::Reveal));
        let exact = lines.filter(|line| line.one::<RevealHow>("how") == RevealHow::Exact);
        exact.map(move |line| (file, line.node.line, line.one::<Name>("t").to_string()))
    });
    let kept = sources.lines_of("things", "target").filter(|(_, line)| line.has("task"));
    let kept = kept.flat_map(|(file, line)| {
        let places = line.one::<Vec<Name>>("at").into_iter();
        places.map(move |place| (file, line.node.line, place.to_string()))
    });
    marked.chain(exact).chain(revealed).chain(kept)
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

/// A row of a match's sounds is a bell of the map, which several sites can have, or a sound that steps play or end at
/// a point, however often they do. The bells come first, as the match server lays its rows.
fn sounds_without_room(sources: &Sources) -> Option<FileFault> {
    let bells = sources.map_files().filter(|file| file.checked.block() == "sites").flat_map(|file| {
        let sites = file.checked.lines().all("site");
        sites.filter_map(move |site| {
            let bell = site.block().at_most_once("alarm")?;
            Some((file, bell.node.line, format!("bell at {}", bell.one::<Name>("at"))))
        })
    });
    let played = sources.map_files().chain(sources.own_files()).flat_map(|file| {
        let lines = file.checked.lines().deep().into_iter();
        let sounds = lines.filter(|line| matches!(line.step(), Some(StepKind::Sound | StepKind::SoundOff)));
        sounds.map(move |line| {
            let row = format!("{} at {}", line.one::<String>("name"), line.one::<Name>("at"));
            (file, line.node.line, row)
        })
    });
    let (mut seen, mut rows) = (BTreeSet::new(), Vec::new());
    let mut first_without = None;
    for (file, line, row) in bells.chain(played) {
        if seen.insert(row.clone()) {
            rows.push(row);
            if rows.len() > usize::from(SOUNDS) {
                first_without.get_or_insert((file, line));
            }
        }
    }
    let (file, line) = first_without?;
    Some(file.fault(line, Breach::Limit(LimitSlip::Sounds(rows))))
}

fn stashes_without_room(sources: &Sources) -> Option<FileFault> {
    let stashes = sources.things_of(ThingKind::Stash);
    let (file, line) = stashes.get(mission_report::MOST_ITEMS)?;
    Some(file.fault(line.node.line, Breach::Limit(LimitSlip::Stashes(stashes.len()))))
}

impl fmt::Display for LimitSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LimitSlip::Pins(places) => write!(
                f,
                "no room for this pin: the mission can pin {places} places, and a panel shows {MOST_PINS} pins beside \
                 the goal's"
            ),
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
            LimitSlip::Sounds(rows) => write!(
                f,
                "no room for this sound: a match has {SOUNDS} rows of sounds, one for each bell of the map and each \
                 sound that steps play at a point, and here are {}: {}",
                rows.len(),
                rows.join(", ")
            ),
            LimitSlip::Shots(shots) => write!(
                f,
                "no room for this shot: the mission's short scenes have {shots} shots together, and a match has {SHOTS} \
                 of them"
            ),
            LimitSlip::Stashes(stashes) => write!(
                f,
                "no room for this stash: the mission has {stashes}, and its results screen shows {}",
                mission_report::MOST_ITEMS
            ),
        }
    }
}
