//! The safe ground to which a group falls back (an encounter's `retreat`): somewhere in it a man has to be out of sight
//! from several sides, or the men who get there are no safer than where they were.

use mission::Name;
use mission::hand::EYES_M;
use mission::map::Position;

use super::{Floors, Unreached, lines, points, stands_for};
use crate::files::{FileFault, Sources};
use crate::map::{area, position};

/// From so far a shooter looks in, in metres, from so many sides evenly round, and at so much of a man over the floor.
const FROM_M: f64 = 40.0;
const SIDES: u32 = 8;
const BODY_M: f64 = 1.0;
/// So many of the sides see nothing of him: about a wall's worth.
const HIDDEN_SIDES: usize = 3;
/// So far round a site's centre its ground goes, in metres, as the server has it.
const SITE_M: f64 = 12.0;

pub(super) fn faults(sources: &Sources, floors: &dyn Floors) -> Vec<FileFault> {
    let encounters = sources.lines_of("encounters", "encounter");
    let retreats = encounters.flat_map(|(file, encounter)| encounter.block().at_most_once("retreat").map(move |line| (file, line)));
    let told = retreats.filter_map(|(file, line)| {
        let to: Option<Name> = line.at_most_one("to");
        let site: Option<Name> = line.at_most_one("site");
        let (name, has_cover) = match (to, site) {
            (Some(to), _) => (to.clone(), area_has_cover(sources, &to, floors)),
            (None, Some(site)) => (site.clone(), site_has_cover(sources, &site, floors)),
            (None, None) => return None,
        };
        (!has_cover).then(|| file.fault(line.node.line, Unreached::OpenHaven(name)))
    });
    told.collect()
}

fn area_has_cover(sources: &Sources, name: &Name, floors: &dyn Floors) -> bool {
    let places: Vec<(Name, Position)> = points(sources).map(|(_, line)| (line.one("id"), position(line))).collect();
    let place = |point: &Name| places.iter().find(|(named, _)| named == point).map(|&(_, at)| at);
    let of_name = lines(sources, "areas", "area").find(|(_, line)| line.one::<Name>("id") == *name);
    of_name.is_none_or(|(_, line)| {
        let area = area(line).unwrap_or_else(|_| panic!("a checked area has its ground"));
        let inside = |floor| area.holds(floor, |point| place(point).expect("a checked area's centre is a point"));
        floors.is_any_with_a_way(&|floor| inside(floor) && is_hidden(floor, floors))
    })
}

fn site_has_cover(sources: &Sources, name: &Name, floors: &dyn Floors) -> bool {
    let of_name = lines(sources, "sites", "site").find(|(_, line)| line.one::<Name>("id") == *name);
    let center = of_name.and_then(|(_, site)| stands_for(sources.head(), site.one("center")).into_iter().next());
    let at = center.and_then(|center| points(sources).find(|(_, line)| line.one::<Name>("id") == center));
    at.is_none_or(|(_, line)| {
        let middle = position(line);
        let is_near = |floor: Position| (floor.x - middle.x).hypot(floor.z - middle.z) <= SITE_M;
        floors.is_any_with_a_way(&|floor| is_near(floor) && is_hidden(floor, floors))
    })
}

/// Whether enough of the sides see nothing of a man who stands here.
fn is_hidden(floor: Position, floors: &dyn Floors) -> bool {
    let body = Position { y: floor.y + BODY_M, ..floor };
    let is_blind = |&side: &u32| {
        let (sin, cos) = (f64::from(side) * std::f64::consts::TAU / f64::from(SIDES)).sin_cos();
        let eyes = Position { x: floor.x + FROM_M * cos, y: floor.y + EYES_M, z: floor.z + FROM_M * sin };
        floors.meets(eyes, body).is_some()
    };
    (0..SIDES).filter(is_blind).count() >= HIDDEN_SIDES
}
