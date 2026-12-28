//! Where the gun of a calm man is and what he holds, at a pastime or at a stop of a route: what a server can show of it.
//! The server refuses the same without a place in a file, and also a clip that the game's list lacks.

#[cfg(test)]
mod tests;

use std::fmt;

use mission::words::{Gun, PropKind, Rest};
use mission::{Mission, Name};
use mission_rule::HandThing;

use super::Breach;
use crate::files::{FileFault, Sources};
use crate::read::Given;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BearingSlip {
    /// The game has no clip of a man who holds his gun so.
    GunUp,
    /// With no gun to be seen on him a man takes no part in his group's alarm.
    GunHidden,
    /// A pose with a clip is played by a calm man only.
    ReadyInAPose,
    /// Who has his gun ready is not shown calm, and makes no motion.
    ReadyAtAStopToAct,
    ThingWithoutAClip,
    /// The game has a model for a few things in the hand.
    ThingWithoutAModel,
    /// A seat has a motion of its own, without the thing.
    ThingOnASeat,
}

pub(super) fn faults(sources: &Sources, mission: &Mission) -> Vec<FileFault> {
    let mut faults = Vec::new();
    for file in sources.files() {
        let lines = file.checked.lines();
        let slips: Vec<(u32, BearingSlip)> = match file.checked.block() {
            "pastimes" => {
                let each = lines.all("pastime").filter_map(|pastime| pastime.block().at_most_once("each"));
                each.filter_map(|line| Some((line.node.line, of_each(mission, line)?))).collect()
            }
            "routes" => {
                let stops = lines.deep().into_iter().filter(|line| line.word() == "stop");
                stops.filter_map(|line| Some((line.node.line, of_stop(line)?))).collect()
            }
            _ => continue,
        };
        faults.extend(slips.into_iter().map(|(line, slip)| file.fault(line, Breach::Bearing(slip))));
    }
    faults
}

fn of_each(mission: &Mission, each: Given) -> Option<BearingSlip> {
    let motions = &mission.shared.motions;
    let name: Name = each.one("pose");
    let has_clip = motions.poses.get(&name).is_some_and(|pose| pose.clip.is_some());
    match each.at_most_one::<Gun>("gun") {
        Some(Gun::Up) => return Some(BearingSlip::GunUp),
        Some(Gun::Hidden) => return Some(BearingSlip::GunHidden),
        Some(Gun::Ready) if has_clip => return Some(BearingSlip::ReadyInAPose),
        Some(Gun::Ready | Gun::Down) | None => {}
    }
    let thing: Name = each.at_most_one("holding")?;
    let is_small = mission.shared.props.get(&thing).is_some_and(|prop| prop.kind == PropKind::Hand);
    let is_sat = motions.poses.values().any(|pose| pose.on == Some(Rest::Seat) && pose.stands_for.as_ref() == Some(&name));
    if !has_clip {
        Some(BearingSlip::ThingWithoutAClip)
    } else if !is_small || !HandThing::ALL.into_iter().any(|model| model.word() == thing.as_str()) {
        Some(BearingSlip::ThingWithoutAModel)
    } else {
        is_sat.then_some(BearingSlip::ThingOnASeat)
    }
}

fn of_stop(stop: Given) -> Option<BearingSlip> {
    match stop.at_most_one::<Gun>("gun")? {
        Gun::Up => Some(BearingSlip::GunUp),
        Gun::Hidden => Some(BearingSlip::GunHidden),
        Gun::Ready => (stop.at_most_one::<Name>("do").is_some() || stop.flag("meet")).then_some(BearingSlip::ReadyAtAStopToAct),
        Gun::Down => None,
    }
}

impl fmt::Display for BearingSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BearingSlip::GunUp => "gun=up: the game has no clip for it; a calm man has his gun low (gun=down)",
            BearingSlip::GunHidden => "gun=hidden would take a calm man out of his group's alarm",
            BearingSlip::ReadyInAPose => "gun=ready in a pose with a clip: the games play it for a calm man only",
            BearingSlip::ReadyAtAStopToAct => "gun=ready at a stop with do= or meet: he is not shown calm there, and makes no motion",
            BearingSlip::ThingWithoutAClip => "holding= in a pose without a clip: nothing shows the thing in his hand",
            BearingSlip::ThingWithoutAModel => "holding= names a thing that the game has no model of",
            BearingSlip::ThingOnASeat => "holding= in a pose that a man takes on a seat: the seat's motion has no thing",
        })
    }
}
