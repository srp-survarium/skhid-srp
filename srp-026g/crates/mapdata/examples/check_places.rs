//! Every place of a project that something lies at (spawns, batteries, containers, charging stations, artefact
//! containers, and the points given with `--points`: a mode config's) against the mounted map's own collision.
//!
//! ```text
//! check_places --db <resources.db> [--patch <resources.db.patch_n>]... --project v021d_level_05/day_2 ...
//!     [--points <file>]
//! ```
//!
//! Tab-separated, a row a place: `floor` is how far the place is above the nearest surface under it (negative:
//! that surface is above the place, which is buried by as much; `-`: none within 60 m), of the walker's and
//! the bullets' collision the nearer; `cover` how far the nearest surface above it is.
use std::path::PathBuf;

use clap::Parser;
use mapdata::project::ZoneKind;
use mapdata::{MapData, Materials, RayTree, Resources, Vec3};

#[derive(Parser)]
struct Cli {
    #[arg(long)]
    db: PathBuf,
    #[arg(long = "patch")]
    patches: Vec<PathBuf>,
    #[arg(long = "project", required = true)]
    projects: Vec<String>,
    /// More places: rows of `project<TAB>kind<TAB>name<TAB>x<TAB>y<TAB>z`.
    #[arg(long)]
    points: Option<PathBuf>,
}

struct Place {
    kind: String,
    name: String,
    at: Vec3,
}

/// A ray starts this far over its place: a surface up to as much above the place is the floor it is buried in.
const START_ABOVE: f32 = 0.3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let mut layers = vec![cli.db];
    layers.extend(cli.patches);
    let mut resources = Resources::open_layers(&layers)?;
    let materials = Materials::load(&mut resources)?;
    let given = match &cli.points {
        Some(path) => given_places(&std::fs::read_to_string(path)?)?,
        None => Vec::new(),
    };
    println!("project\tkind\tname\tx\ty\tz\tfloor\tcover");
    for project in &cli.projects {
        let map = MapData::load(&mut resources, &materials, project)?;
        let mut places = project_places(&map);
        places.extend(
            given
                .iter()
                .filter(|(of, _)| of == project)
                .map(|(_, place)| Place {
                    kind: place.kind.clone(),
                    name: place.name.clone(),
                    at: place.at,
                }),
        );
        let trees = [
            RayTree::build(&map.walker_triangles()),
            map.bullet_mesh().build_tree(),
        ];
        for place in places {
            let origin = place.at + Vec3::new(0.0, START_ABOVE, 0.0);
            let nearest = |direction: Vec3| {
                trees
                    .iter()
                    .filter_map(|tree| tree.ray_cast(origin, direction, 60.0))
                    .min_by(f32::total_cmp)
            };
            let floor = nearest(Vec3::new(0.0, -1.0, 0.0)).map(|distance| distance - START_ABOVE);
            let cover = nearest(Vec3::new(0.0, 1.0, 0.0)).map(|distance| distance + START_ABOVE);
            let metres = |value: Option<f32>| {
                value.map_or_else(|| "-".to_owned(), |value| format!("{value:.3}"))
            };
            println!(
                "{project}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}",
                place.kind,
                place.name,
                place.at.x,
                place.at.y,
                place.at.z,
                metres(floor),
                metres(cover),
            );
        }
    }
    Ok(())
}

/// The project's own places. An artefact container's is its zone's (`artefact_zone`, the use shape's centre): the
/// container object itself is a pivot several containers share.
fn project_places(map: &MapData) -> Vec<Place> {
    let place = |kind: &str, name: String, at: Vec3| Place {
        kind: kind.to_owned(),
        name,
        at,
    };
    let mut places = Vec::new();
    places.extend(map.spawns.iter().map(|spawn| {
        place(
            "spawn",
            format!("team {} point {}", spawn.team, spawn.point_id),
            spawn.position,
        )
    }));
    places.extend(
        map.battery_spawners
            .iter()
            .enumerate()
            .map(|(index, spawner)| place("battery", index.to_string(), spawner.item)),
    );
    places.extend(map.containers.iter().map(|container| {
        place(
            "container_use",
            format!("team {}", container.team),
            container.use_point(),
        )
    }));
    places.extend(
        map.stations
            .iter()
            .enumerate()
            .map(|(index, station)| place("station", index.to_string(), station.position)),
    );
    for zone in map
        .zones
        .iter()
        .filter(|zone| zone.kind == ZoneKind::ArtefactContainer)
    {
        places.extend(
            zone.shapes
                .iter()
                .map(|shape| place("artefact_zone", zone.name.clone(), shape.center)),
        );
    }
    places
}

fn given_places(text: &str) -> Result<Vec<(String, Place)>, Box<dyn std::error::Error>> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [project, kind, name, x, y, z] = fields[..] else {
                return Err(format!("not project, kind, name, x, y, z: {line}").into());
            };
            let at = Vec3::new(x.parse()?, y.parse()?, z.parse()?);
            Ok((
                project.to_owned(),
                Place {
                    kind: kind.to_owned(),
                    name: name.to_owned(),
                    at,
                },
            ))
        })
        .collect()
}
