//! The missions a server has: a folder of compiled ones (`srp-missions check --out`), which `SRP_MISSIONS` names. A
//! server without it, or with an empty one, has none and plays none. A map can have one mission, the one that a room
//! which chooses the map gets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fmt, fs, io};

use mission::{Mission, Name, Unloadable};
use mission_rule::Tables;
use srp_validate::MAX_PLAYERS;
use survarium::v026g::maps::{self, MapId, MapMode};

use super::tables::{self, Unfit};
use super::unmet::{Unmet, first_unmet};

/// The missions that can be played, by their maps. The default: none.
#[derive(Clone, Debug, Default)]
pub struct Missions {
    by_map: BTreeMap<MapId, OnMap>,
}

/// The mission of a map.
#[derive(Clone, Debug)]
pub struct OnMap {
    pub mission: Arc<Mission>,
    /// Of each of its matches.
    pub tables: Arc<Tables>,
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
    /// Its story asks for something that no match of this server has.
    Unmet {
        mission: Name,
        what: Unmet,
    },
    /// It has more people than a match has bodies beside the most players it takes.
    Crowded {
        mission: Name,
        people: usize,
        bodies: usize,
    },
    /// A room chooses a map and gets its mission: nobody could choose between two on one.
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
                Some(OnMap { mission, .. }) => {
                    log::info!("Map {}: the mission '{}'", map.id, mission.head.name)
                }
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
            let mission = Mission::load(&text).map_err(|why| Refused::Unloadable { path, why })?;
            if let Some(what) = first_unmet(&mission) {
                let mission = mission.head.name;
                return Err(Refused::Unmet { mission, what });
            }
            missions.push(mission);
        }
        Missions::on(missions, maps::missions())
    }

    fn on(
        missions: Vec<Mission>,
        maps: impl Iterator<Item = &'static MapMode>,
    ) -> Result<Missions, Refused> {
        let maps: BTreeMap<&str, MapId> = maps.map(|map| (map.project, map.id)).collect();
        let mut by_map: BTreeMap<MapId, OnMap> = BTreeMap::new();
        for mission in missions {
            let name = mission.head.name.clone();
            let Some(&map) = maps.get(mission.map.project.as_str()) else {
                return Err(Refused::NoMap {
                    mission: name,
                    project: mission.map.project,
                });
            };
            let on_map = OnMap::of(mission)?;
            if let Some(before) = by_map.insert(map, on_map) {
                let missions = [before.mission.head.name.clone(), name];
                return Err(Refused::OneMap { map, missions });
            }
        }
        Ok(Missions { by_map })
    }

    /// This mission alone, on this map, which its project need not be: for the tests of what a match does with it.
    #[cfg(test)]
    pub(crate) fn one(map: MapId, mission: Mission) -> Missions {
        let on_map = OnMap::of(mission).expect("a mission that a server takes");
        Missions {
            by_map: [(map, on_map)].into(),
        }
    }

    /// Each mission with its map.
    pub fn by_map(&self) -> impl Iterator<Item = (MapId, &Arc<Mission>)> {
        let by_map = self.by_map.iter();
        by_map.map(|(&map, on_map)| (map, &on_map.mission))
    }

    pub fn on_map(&self, map: MapId) -> Option<&OnMap> {
        self.by_map.get(&map)
    }
}

impl OnMap {
    fn of(mission: Mission) -> Result<OnMap, Refused> {
        let name = || mission.head.name.clone();
        let people = mission.cast.men().len();
        let players = usize::try_from(mission.head.humans.most).unwrap_or(MAX_PLAYERS);
        let bodies = MAX_PLAYERS.saturating_sub(players);
        if people > bodies {
            return Err(Refused::Crowded {
                mission: name(),
                people,
                bodies,
            });
        }
        let tables = tables::tables_of(&mission.map).map_err(|why| Refused::Unfit {
            mission: name(),
            why,
        })?;
        Ok(OnMap {
            tables: Arc::new(tables),
            mission: Arc::new(mission),
        })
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
            Refused::Unmet { mission, what } => write!(f, "the mission '{mission}': {what}"),
            Refused::Crowded {
                mission,
                people,
                bodies,
            } => write!(
                f,
                "the mission '{mission}' has {people} people, and a match with the most players it takes has {bodies} bodies for them"
            ),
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
    use mission::cast::People;

    use super::*;

    fn mission(name: &str, project: &str) -> Mission {
        let mut mission = mission_content::kept_mission();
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
        let by_map = missions.by_map();
        let told: Vec<_> = by_map
            .map(|(map, mission)| (map, mission.head.name.as_str()))
            .collect();
        assert_eq!(told, [(elsewhere.id, "yard")]);
        assert!(missions.on_map(elsewhere.id).is_some());
        assert!(missions.on_map(here.id).is_none());
    }

    /// What the server says of missions that it does not take.
    fn refused(missions: Vec<Mission>) -> String {
        match Missions::on(missions, two_maps().into_iter()) {
            Ok(_) => panic!("taken"),
            Err(refused) => refused.to_string(),
        }
    }

    #[test]
    fn a_mission_of_no_map_and_a_second_one_on_a_map_are_refused_by_their_names() {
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

    /// The kept mission has four people, two of them without a name, and is for one player.
    #[test]
    fn a_mission_with_a_man_too_many_is_refused_with_both_numbers() {
        let [here, _] = two_maps();
        let with_unnamed = |unnamed: i64| {
            let mut mission = mission("yard", here.project);
            let groups = mission.cast.groups.values_mut();
            for people in groups.flat_map(|group| &mut group.people) {
                if let People::Unnamed { count, .. } = people {
                    *count = unnamed;
                }
            }
            mission
        };
        assert!(Missions::on(vec![with_unnamed(17)], two_maps().into_iter()).is_ok());
        let crowd = refused(vec![with_unnamed(18)]);
        assert!(
            crowd.contains("'yard' has 20 people") && crowd.contains("has 19 bodies"),
            "{crowd}"
        );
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
        assert_eq!(empty.expect("no mission in it").by_map().count(), 0);
        assert!(
            matches!(broken, Err(Refused::Unloadable { .. })),
            "{broken:?}"
        );
        assert!(matches!(gone, Err(Refused::Unreadable { .. })), "{gone:?}");
    }
}
