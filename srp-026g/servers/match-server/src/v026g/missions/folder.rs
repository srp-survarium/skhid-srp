//! The missions a server has: a folder of compiled ones (`srp-missions check --out`), which `SRP_MISSIONS` names. A
//! server without it, or with an empty one, has none and plays none. A map can have one mission, the one that a room
//! which chooses the map gets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fmt, fs, io};

use mission::{ForMatch, Humans, Mission, Name, Unloadable};
use srp_validate::MAX_PLAYERS;
use survarium::v026g::maps::{self, MapId, MapMode};

use super::bots;
use super::tables::{self, Unfit};
use super::unmet::{Unmet, first_unmet, without_effect};

/// The missions that can be played, by their maps. The default: none.
#[derive(Clone, Debug, Default)]
pub struct Missions {
    by_map: BTreeMap<MapId, Arc<Mission>>,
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
    /// It asks for something that no match of this server has.
    Unmet { mission: Name, what: Unmet },
    /// It has more people than a match has bodies beside its players.
    Crowded { mission: Name, seats: Seats },
    /// At this level it has nobody. The games are told what happens on the lines of its people alone, so nobody could be told
    /// how it ends.
    Nobody { mission: Name, level: Name },
    /// The server's bots cannot go by the times of a level that it offers.
    Level {
        mission: Name,
        level: Name,
        why: String,
    },
    /// The server's bots cannot go by a number of a kind of people that it has.
    Profile {
        mission: Name,
        profile: Name,
        why: String,
    },
    /// A room chooses a map and gets its mission: nobody could choose between two on one.
    OneMap {
        map: MapId,
        missions: [Name; 2],
    },
}

/// The people of a match that has too few bodies for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seats {
    level: Name,
    players: u8,
    people: usize,
    /// So many of the people come in waves.
    in_waves: usize,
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
                Some(mission) => {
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
            let name = &mission.head.name;
            if let Some(what) = first_unmet(&mission) {
                let mission = name.clone();
                return Err(Refused::Unmet { mission, what });
            }
            for what in without_effect(&mission) {
                log::warn!("The mission '{name}': nobody on this server goes by {what} yet");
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
        let mut by_map: BTreeMap<MapId, Arc<Mission>> = BTreeMap::new();
        for mission in missions {
            let name = mission.head.name.clone();
            let Some(&map) = maps.get(mission.map.project.as_str()) else {
                return Err(Refused::NoMap {
                    mission: name,
                    project: mission.map.project,
                });
            };
            check(&mission)?;
            if let Some(before) = by_map.insert(map, Arc::new(mission)) {
                let missions = [before.head.name.clone(), name];
                return Err(Refused::OneMap { map, missions });
            }
        }
        Ok(Missions { by_map })
    }

    /// This mission alone, on this map, which its project need not be: for the tests of what a match does with it.
    #[cfg(test)]
    pub(crate) fn one(map: MapId, mission: Mission) -> Missions {
        check(&mission).expect("a mission that a server takes");
        Missions {
            by_map: [(map, Arc::new(mission))].into(),
        }
    }

    /// Each mission with its map.
    pub fn by_map(&self) -> impl Iterator<Item = (MapId, &Arc<Mission>)> {
        self.by_map.iter().map(|(&map, mission)| (map, mission))
    }

    pub fn on_map(&self, map: MapId) -> Option<&Arc<Mission>> {
        self.by_map.get(&map)
    }
}

/// Whether a match can have this mission: bodies for its people, the numbers of its levels and its profiles, and its tables.
fn check(mission: &Mission) -> Result<(), Refused> {
    let name = || mission.head.name.clone();
    for (level, players, of_match) in matches_of(mission) {
        let men = of_match.cast.men();
        if men.is_empty() {
            return Err(Refused::Nobody {
                mission: name(),
                level: level.clone(),
            });
        }
        let seats = Seats {
            level: level.clone(),
            players,
            people: men.len(),
            in_waves: men.iter().filter(|man| man.wave.is_some()).count(),
        };
        if seats.people > seats.bodies() {
            return Err(Refused::Crowded {
                mission: name(),
                seats,
            });
        }
    }
    for level in &mission.head.difficulties {
        let times = &mission.shared.difficulties[level];
        bots::can_go_by(times).map_err(|why| Refused::Level {
            mission: name(),
            level: level.clone(),
            why,
        })?;
    }
    for (profile, says) in &mission.shared.profiles {
        bots::senses_of(says).and(bots::follow_of(says)).map_err(|why| Refused::Profile {
            mission: name(),
            profile: profile.clone(),
            why,
        })?;
    }
    // Its traps and their points are those of every match of it, so the first options of its first one show whether a
    // match can have its tables. A mission without a level makes no match.
    let Some((_, _, first)) = matches_of(mission).next() else {
        return Ok(());
    };
    let tables = tables::tables_of(&first.draw(&mut |_, _| 0));
    tables.map(|_| ()).map_err(|why| Refused::Unfit { mission: name(), why })
}

/// Every match that the mission offers, with its level and the number of its players.
pub(super) fn matches_of(mission: &Mission) -> impl Iterator<Item = (&Name, u8, ForMatch)> {
    let Humans { least, most } = mission.head.humans;
    let players = (least..=most).map(|players| u8::try_from(players).unwrap_or(u8::MAX));
    let levels = mission.head.difficulties.iter();
    let matches = levels.flat_map(move |level| players.clone().map(move |players| (level, players)));
    matches.map(move |(level, players)| {
        let of_match = mission.clone().for_match(level, players);
        (level, players, of_match.expect("a level that the mission offers"))
    })
}

impl Seats {
    fn bodies(&self) -> usize {
        MAX_PLAYERS.saturating_sub(self.players.into())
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
            Refused::Nobody { mission, level } => {
                write!(f, "the mission '{mission}' has nobody at the level '{level}'")
            }
            Refused::Crowded { mission, seats } => write!(
                f,
                "the mission '{mission}' has {} people with {} players at the level '{}', {} of them in its waves, and such a match has {} bodies for them",
                seats.people,
                seats.players,
                seats.level,
                seats.in_waves,
                seats.bodies()
            ),
            Refused::Level {
                mission,
                level,
                why,
            } => write!(f, "the mission '{mission}' at its level '{level}': {why}"),
            Refused::Profile {
                mission,
                profile,
                why,
            } => write!(f, "the mission '{mission}' has the profile '{profile}': {why}"),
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
    use mission::{Humans, Seconds};

    use super::*;

    fn mission(name: &str, project: &str) -> Mission {
        let mut mission = mission::kept_mission();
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

    #[test]
    fn a_mission_with_a_level_that_no_man_can_go_by_is_refused() {
        let [here, _] = two_maps();
        let mut yard = mission("yard", here.project);
        let level = yard.head.difficulties[0].clone();
        yard.shared.difficulties.get_mut(&level).expect("a level").search = Seconds(53.0);
        let told = refused(vec![yard]);
        assert!(told.starts_with(&format!("the mission 'yard' at its level '{level}': ")), "{told}");
        assert!(told.contains("search_s"), "{told}");
    }

    #[test]
    fn a_mission_with_a_profile_that_no_man_can_go_by_is_refused() {
        let [here, _] = two_maps();
        let told = |change: fn(&mut mission::shared::Profile)| {
            let mut yard = mission("yard", here.project);
            let profile = yard.shared.profiles.values_mut().next().expect("a profile");
            change(profile);
            refused(vec![yard])
        };
        let first = mission("yard", here.project).shared.profiles.into_keys().next();
        let says = |what: &str| format!("the mission 'yard' has the profile '{}': {what}", first.clone().expect("a profile"));
        assert_eq!(told(|his| his.notice = Some(0.0)), says("notice: 0 is not above nothing"));
        assert_eq!(told(|his| his.calm.turn = Some(0.0)), says("a calm turn: 0 is not above nothing"));
        assert_eq!(told(|his| his.sight = Some(mission::Metres(-1.0))), says("how far he sees: -1 m is below nothing"));
        assert_eq!(told(|his| his.follow.near = Some(mission::Metres(12.0))), says("he follows from 12 m on, and no further than 9 m"));
    }

    /// The wave of its story goes with the story.
    #[test]
    fn a_mission_with_nobody_in_it_is_refused() {
        let [here, _] = two_maps();
        let mut yard = mission("yard", here.project);
        let level = yard.head.difficulties[0].clone();
        yard.cast.groups.values_mut().for_each(|group| group.people.clear());
        yard.stages.values_mut().for_each(|stage| stage.rules.clear());
        assert_eq!(refused(vec![yard]), format!("the mission 'yard' has nobody at the level '{level}'"));
    }

    /// The kept mission has a wave of four and four other people, two of them without a name. It is asked for one player here.
    #[test]
    fn a_mission_with_a_man_too_many_is_refused_with_both_numbers() {
        let [here, _] = two_maps();
        let with_unnamed = |unnamed: i64| {
            let mut mission = mission("yard", here.project);
            mission.head.humans = Humans { least: 1, most: 1 };
            let groups = mission.cast.groups.values_mut();
            for people in groups.flat_map(|group| &mut group.people) {
                if let People::Unnamed { count, .. } = people {
                    *count = unnamed;
                }
            }
            mission
        };
        assert!(Missions::on(vec![with_unnamed(13)], two_maps().into_iter()).is_ok());
        let crowded = refused(vec![with_unnamed(14)]);
        assert!(
            crowded.contains("'yard' has 20 people with 1 players")
                && crowded.contains("4 of them in its waves")
                && crowded.contains("has 19 bodies"),
            "{crowded}"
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
