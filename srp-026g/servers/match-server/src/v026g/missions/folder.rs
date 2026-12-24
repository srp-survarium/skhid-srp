//! The missions a server has: a folder of compiled ones (`srp-missions check --out`), which `SRP_MISSIONS` names. A
//! server without it, or with an empty one, has none and plays none. A map can have one mission.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fmt, fs, io};

use mission::{Mission, Name, Unloadable};
use mission_rule::Tables;
use survarium::v026g::maps::{self, MapId, MapMode};

use super::tables::{self, Unfit};

/// The missions that can be played, by their maps. The default: none.
#[derive(Clone, Debug, Default)]
pub struct Missions {
    by_map: BTreeMap<MapId, OnMap>,
}

#[derive(Clone, Debug)]
struct OnMap {
    mission: Name,
    tables: Arc<Tables>,
}

/// Why a server does not start with a folder of missions.
#[derive(Debug)]
pub enum Refused {
    Unreadable {
        path: PathBuf,
        why: io::Error,
    },
    Unloadable {
        path: PathBuf,
        why: Unloadable,
    },
    /// Its points were measured in this project, which no map of the missions has.
    NoMap {
        mission: Name,
        project: String,
    },
    Unfit {
        mission: Name,
        why: Unfit,
    },
    /// Nobody could choose between them.
    OneMap {
        map: MapId,
        missions: [Name; 2],
    },
}

impl Missions {
    /// Those of `SRP_MISSIONS`.
    pub fn from_env() -> Result<Missions, Refused> {
        let folder = std::env::var_os("SRP_MISSIONS").filter(|folder| !folder.is_empty());
        let Some(folder) = folder else {
            return Ok(Missions::default());
        };
        let missions = Missions::read(Path::new(&folder))?;
        for map in maps::missions() {
            match missions.by_map.get(&map.id) {
                Some(on_map) => log::info!("Map {}: the mission '{}'", map.id, on_map.mission),
                None => log::warn!(
                    "Map {}: no mission of the folder is made for it, so no room can play it",
                    map.id
                ),
            }
        }
        Ok(missions)
    }

    /// Every `.json` file of the folder, for the missions' maps of the game data.
    pub fn read(folder: &Path) -> Result<Missions, Refused> {
        let unreadable = |path: &Path| {
            let path = path.to_owned();
            move |why| Refused::Unreadable { path, why }
        };
        let mut missions = Vec::new();
        for file in fs::read_dir(folder).map_err(unreadable(folder))? {
            let path = file.map_err(unreadable(folder))?.path();
            if path.extension().is_none_or(|ending| ending != "json") {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(unreadable(&path))?;
            missions.push(Mission::load(&text).map_err(|why| Refused::Unloadable { path, why })?);
        }
        Missions::on(missions, maps::missions())
    }

    fn on(
        missions: Vec<Mission>,
        maps: impl Iterator<Item = &'static MapMode>,
    ) -> Result<Missions, Refused> {
        let maps: BTreeMap<&str, MapId> = maps.map(|map| (map.project, map.id)).collect();
        let mut by_map: BTreeMap<MapId, OnMap> = BTreeMap::new();
        for Mission { head, map, .. } in missions {
            let mission = head.name;
            let Some(&id) = maps.get(map.project.as_str()) else {
                let project = map.project;
                return Err(Refused::NoMap { mission, project });
            };
            let tables = match tables::tables_of(&map) {
                Ok(tables) => Arc::new(tables),
                Err(why) => return Err(Refused::Unfit { mission, why }),
            };
            let before = by_map.insert(
                id,
                OnMap {
                    mission: mission.clone(),
                    tables,
                },
            );
            if let Some(before) = before {
                let missions = [before.mission, mission];
                return Err(Refused::OneMap { map: id, missions });
            }
        }
        Ok(Missions { by_map })
    }

    /// The maps that have a mission, with its name.
    pub fn maps(&self) -> impl Iterator<Item = (MapId, &Name)> {
        self.by_map
            .iter()
            .map(|(&map, on_map)| (map, &on_map.mission))
    }

    /// One mission with these tables, for the tests of what a match does with them.
    #[cfg(test)]
    pub(crate) fn one(map: MapId, mission: &str, tables: Tables) -> Missions {
        let mission = Name::new(mission).expect("a name");
        let on_map = OnMap {
            mission,
            tables: Arc::new(tables),
        };
        Missions {
            by_map: [(map, on_map)].into(),
        }
    }

    /// The tables of the mission on this map.
    pub(crate) fn tables(&self, map: MapId) -> Option<Arc<Tables>> {
        self.by_map.get(&map).map(|on_map| on_map.tables.clone())
    }
}

impl std::error::Error for Refused {}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Unreadable { path, why } => {
                write!(f, "{} cannot be read: {why}", path.display())
            }
            Refused::Unloadable { path, why } => write!(f, "{}: {why}", path.display()),
            Refused::NoMap { mission, project } => write!(
                f,
                "the mission '{mission}' is made for the map project '{project}', and no map of the missions has it"
            ),
            Refused::Unfit { mission, why } => write!(f, "the mission '{mission}': {why}"),
            Refused::OneMap {
                map,
                missions: [first, second],
            } => write!(
                f,
                "the missions '{first}' and '{second}' are both on map {map}, and a map can have one"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A compiled mission as the tool writes it.
    const COMPILED: &str =
        include_str!("../../../../../crates/mission-content/src/compile/first.json");

    fn mission(name: &str, project: &str) -> Mission {
        let mut mission = Mission::load(COMPILED).expect("the kept mission loads");
        mission.head.name = Name::new(name).expect("a name");
        mission.map.project = project.to_owned();
        mission
    }

    /// Two maps of the game, in the place of the missions' own.
    fn two_maps() -> [&'static MapMode; 2] {
        let mut maps = maps::playable();
        let first = maps.next().expect("a map");
        let second = maps
            .find(|map| map.project != first.project)
            .expect("a map");
        [first, second]
    }

    #[test]
    fn a_mission_stands_on_the_map_of_its_project() {
        let [here, elsewhere] = two_maps();
        let missions = vec![mission("yard", elsewhere.project)];
        let missions = Missions::on(missions, two_maps().into_iter()).expect("one mission");
        let yard = Name::new("yard").expect("a name");
        assert_eq!(missions.maps().collect::<Vec<_>>(), [(elsewhere.id, &yard)]);
        assert!(missions.tables(elsewhere.id).is_some());
        assert!(missions.tables(here.id).is_none());
    }

    #[test]
    fn a_mission_of_no_map_and_a_second_one_on_a_map_are_refused_by_their_names() {
        let refused = |missions| match Missions::on(missions, two_maps().into_iter()) {
            Ok(_) => panic!("taken"),
            Err(refused) => refused.to_string(),
        };
        let [here, _] = two_maps();
        let nowhere = refused(vec![mission("yard", "valley/night")]);
        assert!(
            nowhere.contains("'yard'") && nowhere.contains("'valley/night'"),
            "{nowhere}"
        );
        let two = refused(vec![
            mission("yard", here.project),
            mission("barn", here.project),
        ]);
        assert!(two.contains("'yard'") && two.contains("'barn'"), "{two}");
    }

    /// A server that was given a mission it cannot read does not start as if it had none.
    #[test]
    fn a_folder_is_read_whole_or_refused() {
        let folder = std::env::temp_dir().join(format!("srp-missions-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("notes.txt"), "no mission").expect("a file");
        let empty = Missions::read(&folder);
        fs::write(folder.join("broken.json"), "{").expect("a file");
        let broken = Missions::read(&folder);
        fs::remove_dir_all(&folder).expect("the folder goes");
        let gone = Missions::read(&folder);
        assert_eq!(empty.expect("no mission in it").maps().count(), 0);
        assert!(
            matches!(broken, Err(Refused::Unloadable { .. })),
            "{broken:?}"
        );
        assert!(matches!(gone, Err(Refused::Unreadable { .. })), "{gone:?}");
    }
}
