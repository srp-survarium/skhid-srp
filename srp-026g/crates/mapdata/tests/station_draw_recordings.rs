//! The stations' draw ([`mapdata::stations::draw`]) against real Timed batteries matches: for each recorded match, its
//! map's stations (their `spawners_weight` and how many spawners each has, in the project's order), the match id its
//! games were given, and what the games' worlds showed: the rule's generator in the first world (before any battery was
//! due) and, for each battery seen lying, the station and the station's own spawner it lay at. Made from the live
//! recordings by `srp-station-draw` and `scripts/bot-refactor/station_draw_table.py`; no player is named in it.
//!
//! Columns of `data/station-draws.tsv`: project, weights (by station), spawners (by station), stations in play, match
//! id, the first world's generator (empty for a recording begun after a battery came), the stations the batteries lay at
//! (by station, 1 or 0), and the batteries seen as `battery:station.spawner` (each from 0).

use mapdata::math::Vec3;
use mapdata::project::{Station, StationDraw};
use mapdata::stations;

fn list(field: &str) -> Vec<u32> {
    field.split(',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect()
}

fn hex(field: &str) -> u32 {
    u32::from_str_radix(field.trim_start_matches("0x"), 16).unwrap()
}

#[test]
fn the_draw_is_the_games_on_every_recorded_match() {
    let table = include_str!("data/station-draws.tsv");
    let (mut matches, mut batteries, mut generators) = (0, 0, 0);
    let mut projects = std::collections::BTreeSet::new();
    for (row, line) in table.lines().enumerate().filter(|(_, l)| !l.starts_with('#') && !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let (project, weights, spawners, count, match_id) = (f[0], list(f[1]), list(f[2]), f[3].parse::<u32>().unwrap(), hex(f[4]));
        // Empty when the first world came after a battery (a recording begun late).
        let generator = (!f[5].is_empty()).then(|| hex(f[5]));
        let mut first = 0;
        let map: Vec<Station> = weights
            .iter()
            .zip(&spawners)
            .enumerate()
            .map(|(i, (&weight, &n))| {
                let ids = (first..first + n).collect();
                first += n;
                Station { position: Vec3::new(i as f32, 0.0, 0.0), draw: Some(StationDraw { weight, spawners: ids }) }
            })
            .collect();
        let starts: Vec<u32> = spawners.iter().scan(0, |at, &n| { let s = *at; *at += n; Some(s) }).collect();
        let drawn = stations::draw(&map, match_id, count, 10).unwrap_or_else(|| panic!("row {row}: no draw"));
        if let Some(generator) = generator {
            assert_eq!(drawn.generator.state(), generator, "row {row} {project} {match_id:#x}: the first world's generator");
            generators += 1;
        }
        let lay_at: Vec<bool> = f[6].split(',').map(|s| s == "1").collect();
        for (station, &lay) in lay_at.iter().enumerate() {
            assert!(!lay || drawn.in_play[station], "row {row} {project} {match_id:#x}: a battery by station {station}, not drawn");
        }
        for seen in f[7].split(',').filter(|s| !s.is_empty()) {
            let (battery, at) = seen.split_once(':').unwrap();
            let (station, spawner) = at.split_once('.').unwrap();
            let (battery, station, spawner): (usize, usize, u32) =
                (battery.parse().unwrap(), station.parse().unwrap(), spawner.parse().unwrap());
            assert_eq!(
                drawn.spawners[battery],
                starts[station] + spawner,
                "row {row} {project} {match_id:#x}: battery {battery}'s spawner"
            );
            batteries += 1;
        }
        matches += 1;
        projects.insert(project);
    }
    eprintln!("{matches} matches on {} projects, {generators} first-world generators, {batteries} batteries", projects.len());
    assert!(matches >= 100, "the table holds {matches} matches");
}
