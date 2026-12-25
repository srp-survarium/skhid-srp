//! The seats of a mission's map: found on its geometry, near the places that its missions name, and written beside the
//! rows that its file of seats has already.

mod find;
mod sheet;

use std::collections::BTreeSet;
use std::path::Path;

use mapdata::Vec3;
use mission::map::Position;
use mission_content::{players_start, project};

use self::find::{Found, seats_round};
use crate::given::Given;
use crate::refusal::Refusal;
use crate::walked::Walked;

/// Two seats nearer to each other than this are one.
const APART_M: f32 = 0.8;

/// What the command makes: the rows of the seats that the map's file lacks, and the sheet of their pictures.
pub struct Seats {
    pub rows: String,
    pub count: usize,
    pub sheet: String,
}

/// The seats within `near_m` of a point of the mission's map that a man comes to and can stand at, and that no seat of its
/// file is at already.
pub fn seats(given: &Given, grid: &Path, map: &Path, near_m: f32) -> Result<Seats, Refusal> {
    let (sources, game) = given.read()?;
    let walked = Walked::read(grid, (map, &project(&sources)), players_start(&sources)?)?;
    let mission = mission_content::compile(&sources, &game)?;
    let vector = |at: Position| Vec3::new(at.x as f32, at.y as f32, at.z as f32);
    let places: Vec<Vec3> = mission.map.points.values().map(|point| vector(point.position)).collect();
    let mut taken: Vec<Vec3> = mission.map.points.values().filter(|point| point.seat.is_some()).map(|point| vector(point.position)).collect();
    let names: BTreeSet<String> = mission.map.points.keys().map(ToString::to_string).collect();

    let mut found: Vec<Found> = walked
        .floors_near(&places, near_m)
        .flat_map(|floor| seats_round(walked.solid(), floor))
        .filter(|seat| walked.takes_a_man(seat.boots))
        .collect();
    // The best first: the height nearest to the clips' own, then an order that does not change from run to run.
    let worse = |seat: &Found| ((seat.height - 0.45).abs() * 100.0).round() as i32;
    found.sort_by(|a, b| {
        worse(a).cmp(&worse(b)).then_with(|| a.boots.x.total_cmp(&b.boots.x)).then_with(|| a.boots.z.total_cmp(&b.boots.z))
    });
    found.retain(|seat| {
        let is_new = taken.iter().all(|other| (*other - seat.boots).length() >= APART_M);
        if is_new {
            taken.push(seat.boots);
        }
        is_new
    });

    let mut free = (1..).map(|number| format!("seat_{number}")).filter(|name| !names.contains(name));
    let mut rows = String::new();
    let mut pictures = Vec::with_capacity(found.len());
    for seat in &found {
        let name = free.next().expect("numbers without end");
        let Found { boots: Vec3 { x, y, z }, facing, height } = *seat;
        rows.push_str(&format!("seat {name} x={x:.2} y={y:.2} z={z:.2} facing={facing:.0} height={height:.2} kind=seat\n"));
        pictures.push((name, *seat));
    }
    let sheet = sheet::sheet(walked.triangles(), &pictures);
    Ok(Seats { rows, count: pictures.len(), sheet })
}
