//! Whether the map file the bots read has the objectives of a match where the match has them.
//!
//! Several projects read one file (`session::v026g::pvb::bot_project`), while the match plays its own project. A bot takes a
//! container's place from the file, by the container's id, and its team from the match (`bots`' `containers_by_id`). Where the two
//! projects differ it carries its battery beside the container, or to the other team's: Chemical Plant v0.21 numbers its two
//! containers the other way round than 0.26's does, and School v0.21 has them a metre away.
//!
//! [`check`] holds every project a file serves against it: the containers (their ids, teams and places), the batteries' spawners
//! and Timed Batteries' stations. `srp-build-maps --files` runs it with a release's game data, so that `release/build-server` stops
//! at a map that fails. Research's units are the match's own config's, never the file's.

use binary_config_parser::{ConfigError, ConfigValue};
use mapdata::{Container, MapData, Vec3};
use session::v026g::pvb::{bot_project, offered_maps};
use survarium::v026g::game_data::{self, GameData};

/// How far an object of the match may be from the same one of the file's project, m.
const NEAR_M: f32 = 0.05;
/// How far a container's use box in the file may stand from its model in the game data, along the ground, m: 0.24 at the most on
/// the offered maps (2026-12-22). The server's game data has the model's place and not the box.
const BOX_M: f32 = 0.5;

/// Holds the file `file` of the project `source` against every offered project with batteries that reads it, by this process's
/// game data ([`game_data::shared`]). The projects checked, none for a file no such map reads; else what is wrong, a project each.
pub fn check(source: &str, file: &MapData) -> Result<Vec<&'static str>, String> {
    let data = game_data::shared();
    let mut projects: Vec<&'static str> = offered_maps()
        .filter(|map| map.container_teams.is_some() && bot_project(map) == source)
        .map(|map| map.project)
        .collect();
    projects.sort_unstable();
    projects.dedup();
    if projects.is_empty() {
        return Ok(projects);
    }
    let made_of = Objectives::of(source, data)?;
    let wrong: Vec<String> = projects
        .iter()
        .filter_map(|project| {
            let agree = || Objectives::of(project, data)?.agree(&made_of, file);
            agree().err().map(|why| format!("{project}: {why}"))
        })
        .collect();
    if wrong.is_empty() { Ok(projects) } else { Err(wrong.join("; ")) }
}

/// A container as the server's game data has it.
#[derive(Debug)]
struct Held {
    id: i32,
    team: i32,
    /// Its model, which stands at the use box; the container's own `position` may be far from both.
    model: Vec3,
}

/// A project's objectives, by the server's game data.
struct Objectives {
    containers: Vec<Held>,
    /// The spawners and the stations, read as `mapdata-dump` reads them.
    map: MapData,
}

impl Objectives {
    fn of(project: &str, data: &GameData) -> Result<Self, String> {
        let bytes = data.project(project).ok_or("the game data has no such project")?;
        Self::read(project, &ConfigValue::parse(bytes).map_err(|why| why.0)?)
    }

    fn read(project: &str, root: &ConfigValue) -> Result<Self, String> {
        let held = |container: &ConfigValue| {
            let [x, y, z] = container.req("visual_geometry")?.float3_at("position")?;
            Ok(Held { id: container.i32_at("id")?, team: container.i32_at("team")?, model: Vec3::new(x, y, z) })
        };
        let containers = root
            .get("server_objects")
            .and_then(|objects| objects.get("victory_items_containers"))
            .map(ConfigValue::children)
            .unwrap_or_default()
            .into_iter()
            .map(held)
            .collect::<Result<Vec<_>, ConfigError>>()
            .map_err(|why| format!("a container: {}", why.0))?;
        Ok(Self { containers, map: MapData::from_config(project, root).map_err(|why| why.to_string())? })
    }

    /// Whether these stand where `file` has them, which was made of the project of `made_of`; else the first that does not.
    fn agree(&self, made_of: &Self, file: &MapData) -> Result<(), String> {
        same_count("containers", self.containers.len(), file.containers.len())?;
        for held in &self.containers {
            let there = made_of.containers.iter().find(|there| there.id == held.id);
            held.agrees(there, file.containers.iter().find(|read| read.id == held.id))?;
        }
        let spawners = (&self.map.battery_spawners, &file.battery_spawners);
        same_count("batteries' spawners", spawners.0.len(), spawners.1.len())?;
        for (n, (own, read)) in spawners.0.iter().zip(spawners.1).enumerate() {
            near(&format!("the battery of spawner {n}"), own.item, read.item)?;
        }
        same_count("stations", self.map.stations.len(), file.stations.len())?;
        for (n, (own, read)) in self.map.stations.iter().zip(&file.stations).enumerate() {
            near(&format!("station {n}"), own.position, read.position)?;
            if own.draw != read.draw {
                return Err(format!("station {n}'s weight or spawners are not the file's"));
            }
        }
        Ok(())
    }
}

impl Held {
    /// `there`: the container of its id in the project the file was made of; `read`: in the file.
    fn agrees(&self, there: Option<&Self>, read: Option<&Container>) -> Result<(), String> {
        let id = self.id;
        let (Some(there), Some(read)) = (there, read) else {
            return Err(format!("the file has no container {id}"));
        };
        if self.team != read.team {
            return Err(format!("container {id} is team {}'s, and team {}'s in the file", self.team, read.team));
        }
        near(&format!("container {id}"), self.model, there.model)?;
        let off = self.model.distance_xz(read.use_point());
        if off > BOX_M {
            return Err(format!("container {id} stands {off:.2} m from its use box in the file"));
        }
        Ok(())
    }
}

fn same_count(what: &str, own: usize, read: usize) -> Result<(), String> {
    if own == read { Ok(()) } else { Err(format!("{own} {what}, and {read} in the file")) }
}

fn near(what: &str, own: Vec3, read: Vec3) -> Result<(), String> {
    let off = (own - read).length();
    if off <= NEAR_M { Ok(()) } else { Err(format!("{what} stands {off:.2} m from where the file has it")) }
}

#[cfg(test)]
mod tests;
