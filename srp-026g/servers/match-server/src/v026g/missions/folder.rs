//! The missions a server has: a folder of compiled ones (`srp-missions check --out`), which `SRP_MISSIONS` names. A
//! server without it, or with an empty one, has none and plays none. A map can have one mission, the one that a room
//! which chooses the map gets.
//!
//! A mission with a fault never keeps the server from starting: it is not offered, and the fault is kept with its reason
//! ([`Folder::faults`]). Here alone is it decided which missions of a folder a server offers.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fmt, fs, io};

use mission::bodies::NoBody;
use mission::{ForMatch, Humans, Mission, Name, Proof, Unloadable};
use survarium::v026g::maps::{self, MapId};

use super::bots;
use crate::v026g::server::panic_message;
use super::motions::unlisted;
use super::tables::{self, Unfit};
use super::unmet::{Unmet, first_unmet, without_effect};

/// The missions that can be played, by their maps. The default: none.
#[derive(Clone, Debug, Default)]
pub struct Missions {
    by_map: BTreeMap<MapId, Arc<Mission>>,
}

/// What a server has of a folder of missions: those that it offers, and why it does not offer the others.
#[derive(Debug, Default)]
pub struct Folder {
    pub missions: Missions,
    pub faults: Vec<Refused>,
    /// The folder of a server that tries missions out: its matches read it again ([`super::Shelf`]).
    pub(super) trial: Option<PathBuf>,
}

/// Why a server does not offer a mission of its folder.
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
    /// A respawn group of its map has no point: whoever begins there would have nowhere to stand.
    EmptyGroup { mission: Name, group: Name },
    /// It asks for something that no match of this server has.
    Unmet { mission: Name, what: Unmet },
    /// These of its motions name clips that the game's list lacks: its men would stand and do nothing.
    NoClips { mission: Name, lacks: BTreeSet<(String, String)> },
    /// In its match of so many players at this level one of its people can never have a body.
    NoBody { mission: Name, level: Name, players: u8, why: Box<NoBody> },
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
    /// The server's parts outside its matches cannot take it: its rooms, or its map's files. Their words name the mission.
    Elsewhere(String),
    /// Judging it panicked: a fault of the server's own, which must not keep it from starting.
    Panicked { path: PathBuf, why: String },
    /// A room chooses a map and gets its mission: nobody could choose between two on one.
    OneMap {
        map: MapId,
        missions: [Name; 2],
    },
}

impl Folder {
    /// That of `SRP_MISSIONS`, with each fault and each map without a mission in the log. `also`: as for [`Self::read`].
    pub fn from_env(also: impl FnMut(MapId, &Mission) -> Result<(), String>) -> Folder {
        let folder = std::env::var_os("SRP_MISSIONS").filter(|folder| !folder.is_empty());
        let Some(folder) = folder else {
            return Folder::default();
        };
        // A server that tries a mission out takes one whose win nothing proved: never a server that players are on.
        let trial = std::env::var_os("SRP_MISSIONS_TRIAL").is_some_and(|set| set == "1");
        let accepts = if trial {
            log::warn!("SRP_MISSIONS_TRIAL: missions that are NOT PROVEN WINNABLE are offered too, for a trial only");
            Proof::ForTrial
        } else {
            Proof::Won
        };
        let folder = Folder {
            trial: trial.then(|| PathBuf::from(&folder)),
            ..Folder::read_as(Path::new(&folder), accepts, also)
        };
        for fault in &folder.faults {
            log::error!("A mission is not offered: {fault}");
        }
        for map in maps::missions() {
            match folder.missions.on_map(map.id) {
                Some(mission) => {
                    log::info!("Map {}: the mission '{}'", map.id, mission.head.name)
                }
                None => log::warn!(
                    "Map {}: no mission of the folder is made for it, so no room can play it",
                    map.id
                ),
            }
        }
        folder
    }

    /// Every `.json` file of the folder, in the order of their names, for the missions' maps of the game data. `also`: what
    /// the server's parts outside its matches ask of a mission on its map; the error says why one of them cannot take it, and
    /// names it. It is asked
    /// of a mission that a match can have, the last thing before the mission is offered.
    pub fn read(folder: &Path, also: impl FnMut(MapId, &Mission) -> Result<(), String>) -> Folder {
        Folder::read_as(folder, Proof::Won, also)
    }

    /// The same for a server that `accepts` that much of a proof.
    pub fn read_as(folder: &Path, accepts: Proof, mut also: impl FnMut(MapId, &Mission) -> Result<(), String>) -> Folder {
        let unreadable = |path: &Path| {
            let path = path.to_owned();
            move |why| Refused::Unreadable { path, why }
        };
        let mut read = Folder::default();
        let files = fs::read_dir(folder).and_then(|files| files.map(|file| Ok(file?.path())).collect::<io::Result<Vec<_>>>());
        let mut files = match files {
            Ok(files) => files,
            Err(why) => {
                read.faults.push(unreadable(folder)(why));
                return read;
            }
        };
        files.retain(|path| path.extension().is_some_and(|ending| ending == "json"));
        files.sort();
        let maps: BTreeMap<&str, MapId> = maps::missions().map(|map| (map.project, map.id)).collect();
        for path in files {
            let judged = catch_unwind(AssertUnwindSafe(|| {
                let text = fs::read_to_string(&path).map_err(unreadable(&path))?;
                let mission = Mission::load_as(&text, accepts).map_err(|why| Refused::Unloadable { path: path.clone(), why })?;
                read.missions.take(mission, &maps, &mut also)
            }));
            let refused = judged.unwrap_or_else(|panic| {
                let why = panic_message(&*panic).to_owned();
                Err(Refused::Panicked { path: path.clone(), why })
            });
            read.faults.extend(refused.err());
        }
        read
    }
}

impl Missions {
    /// Takes this mission onto the map of its project, if a server can offer it. `maps`: the missions' maps, by their
    /// projects.
    fn take(
        &mut self,
        mission: Mission,
        maps: &BTreeMap<&str, MapId>,
        also: &mut impl FnMut(MapId, &Mission) -> Result<(), String>,
    ) -> Result<(), Refused> {
        let name = mission.head.name.clone();
        // First, for this names the clips: what is unmet says of a pose or a pair only that the game cannot show it.
        let lacks = unlisted(&mission);
        if !lacks.is_empty() {
            return Err(Refused::NoClips { mission: name, lacks });
        }
        if let Some(what) = first_unmet(&mission) {
            return Err(Refused::Unmet { mission: name, what });
        }
        for what in without_effect(&mission) {
            log::warn!("The mission '{name}': nobody on this server goes by {what} yet");
        }
        let Some(&map) = maps.get(mission.map.project.as_str()) else {
            return Err(Refused::NoMap {
                mission: name,
                project: mission.map.project,
            });
        };
        check(&mission)?;
        if let Some(before) = self.by_map.get(&map) {
            let missions = [before.head.name.clone(), name];
            return Err(Refused::OneMap { map, missions });
        }
        also(map, &mission).map_err(Refused::Elsewhere)?;
        self.by_map.insert(map, Arc::new(mission));
        Ok(())
    }

    /// This mission alone, on this map, which its project need not be: for the tests of what a match does with it.
    #[cfg(test)]
    pub(crate) fn one(map: MapId, mission: Mission) -> Missions {
        check(&mission).expect("a mission that a server takes");
        Missions {
            by_map: [(map, Arc::new(mission))].into(),
        }
    }

    /// This mission on this map with nothing judged: what a match makes of one that judging let through.
    #[cfg(test)]
    pub(crate) fn unjudged(map: MapId, mission: Mission) -> Missions {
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

    /// Takes the place of the map's mission.
    pub(super) fn put(&mut self, map: MapId, mission: Arc<Mission>) {
        self.by_map.insert(map, mission);
    }
}

/// Whether a match can have this mission: bodies for its people, the numbers of its levels and its profiles, and its tables.
fn check(mission: &Mission) -> Result<(), Refused> {
    let name = || mission.head.name.clone();
    if let Some((group, _)) = mission.map.respawn_groups.iter().find(|(_, points)| points.is_empty()) {
        return Err(Refused::EmptyGroup { mission: name(), group: group.clone() });
    }
    for (level, players, of_match) in matches_of(mission) {
        if of_match.cast.men().is_empty() {
            return Err(Refused::Nobody {
                mission: name(),
                level: level.clone(),
            });
        }
        of_match.wardrobe().map_err(|why| Refused::NoBody {
            mission: name(),
            level: level.clone(),
            players,
            why: Box::new(why),
        })?;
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
    let wardrobe = first.wardrobe().expect("dealt above");
    let tables = tables::tables_of(&first.draw(&mut |_, _| 0), &wardrobe);
    tables.map(|_| ()).map_err(|why| Refused::Unfit { mission: name(), why })
}

/// Every match that the mission offers, with its level and the number of its players.
fn matches_of(mission: &Mission) -> impl Iterator<Item = (&Name, u8, ForMatch)> {
    let Humans { least, most } = mission.head.humans;
    let players = (least..=most).map(|players| u8::try_from(players).unwrap_or(u8::MAX));
    let levels = mission.head.difficulties.iter();
    let matches = levels.flat_map(move |level| players.clone().map(move |players| (level, players)));
    matches.map(move |(level, players)| {
        let of_match = mission.clone().for_match(level, players);
        (level, players, of_match.expect("a level that the mission offers"))
    })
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
            Refused::EmptyGroup { mission, group } => {
                write!(f, "the mission '{mission}': the respawn group '{group}' of its map has no point")
            }
            Refused::Unmet { mission, what } => write!(f, "the mission '{mission}': {what}"),
            Refused::NoClips { mission, lacks } => {
                let lacks: Vec<_> = lacks.iter().map(|(motion, clip)| format!("the {motion} asks for '{clip}'")).collect();
                write!(f, "the mission '{mission}' names clips that the game has not (no row in clips.tsv): {}", lacks.join(", "))
            }
            Refused::Nobody { mission, level } => {
                write!(f, "the mission '{mission}' has nobody at the level '{level}'")
            }
            Refused::NoBody { mission, level, players, why } => {
                write!(f, "the mission '{mission}' at its level '{level}' with {players} players: {why}")
            }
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
            Refused::Elsewhere(why) => f.write_str(why),
            Refused::Panicked { path, why } => write!(f, "{}: judging it panicked: {why}", path.display()),
            Refused::OneMap {
                map,
                missions: [first, second],
            } => write!(
                f,
                "the missions '{first}' and '{second}' are both on map {map}, and a map can have one: '{second}' is left out"
            ),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use mission::cast::People;
    use mission::map::Leg;
    use mission::story::Step;
    use mission::words::Base;
    use mission::{Humans, Seconds};
    use survarium::v026g::maps::MapMode;

    use super::*;

    pub(in super::super) fn mission(name: &str, project: &str) -> Mission {
        let mut mission = kept_as_offered();
        mission.head.name = Name::new(name).expect("a name");
        mission.map.project = project.to_owned();
        mission
    }

    /// The kept mission has everything that a mission can have: here without what no server plays yet, and with clips that the
    /// game has, so that it is offered.
    fn kept_as_offered() -> Mission {
        let mut mission = mission::kept_mission();
        let people = mission.cast.groups.values_mut().flat_map(|group| &mut group.people);
        for person in people {
            if let People::Character(character) = person {
                character.needed = None;
            }
        }
        // Nor do the players' friends fight by a plan yet.
        mission.encounters.clear();
        // Its calm men's poses are no clips of the game's, and no man of it can raise his gun at a stop.
        for pastime in mission.shared.pastimes.values_mut() {
            pastime.each = None;
        }
        for leg in mission.map.routes.values_mut().flat_map(|route| &mut route.way) {
            match leg {
                Leg::Stop(stop) => stop.gun = None,
                Leg::Fork(ways) => ways.values_mut().flatten().for_each(|stop| stop.gun = None),
            }
        }
        let rules = mission.stages.values_mut().flat_map(|stage| &mut stage.rules);
        for rule in rules {
            rule.steps.retain(|step| !matches!(step, Step::Encounter(_)));
        }
        let motions = &mut mission.shared.motions;
        let has = |clip: &mut String, listed: &str| listed.clone_into(clip);
        motions.poses.values_mut().filter_map(|pose| pose.clip.as_mut()).for_each(|clip| has(clip, "sit_ground_idle"));
        motions.acts.values_mut().filter_map(|act| act.clip.as_mut()).for_each(|clip| has(clip, "sit_ground_in"));
        motions.gestures.values_mut().filter_map(|gesture| gesture.clip.as_mut()).for_each(|clip| has(clip, "srp_nod"));
        motions.openings.values_mut().filter_map(|opening| opening.clip.as_mut()).for_each(|clip| has(clip, "doors/door_03_open_front"));
        for work in motions.works.values_mut() {
            has(&mut work.clip, if work.base == Base::Crouch { "srp_fire_hold" } else { "srp_talk_long" });
        }
        for pair in motions.pairs.values_mut() {
            pair.clips = ["srp_give_flat", "srp_take_flat"].map(str::to_owned);
        }
        mission
    }

    /// These missions taken one after the other, as from a folder, or why the first that is refused is.
    fn on(missions: Vec<Mission>, maps: impl Iterator<Item = &'static MapMode>) -> Result<Missions, Refused> {
        let maps = maps.map(|map| (map.project, map.id)).collect();
        let mut taken = Missions::default();
        for mission in missions {
            taken.take(mission, &maps, &mut |_, _| Ok(()))?;
        }
        Ok(taken)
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
        let missions = on(missions, two_maps().into_iter()).expect("one mission");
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
        match on(missions, two_maps().into_iter()) {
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
    fn a_mission_that_names_a_clip_that_the_game_has_not_is_refused_with_the_clips_name() {
        let [here, _] = two_maps();
        let told = |change: fn(&mut mission::motions::Motions)| {
            let mut yard = mission("yard", here.project);
            change(&mut yard.shared.motions);
            refused(vec![yard])
        };
        let of = |name: &str| Name::new(name).expect("a name");
        let gesture = told(|motions| motions.gestures.values_mut().for_each(|gesture| gesture.clip = Some("man_dances".to_owned())));
        assert!(gesture.contains("'yard'") && gesture.contains("the gesture 'wave' asks for 'man_dances'"), "{gesture}");
        // One of its people goes into this pose by the act, which no step names.
        let way = told(|motions| motions.acts.values_mut().filter(|act| act.clip.is_some()).for_each(|act| act.clip = Some("man_falls".to_owned())));
        assert!(way.contains("the act 'sit_down' asks for 'man_falls'"), "{way}");
        // What the table has and the mission does not ask for keeps nobody from playing it.
        let mut yard = mission("yard", here.project);
        let mut unused = yard.shared.motions.gestures[&of("wave")].clone();
        unused.clip = Some("man_dances".to_owned());
        yard.shared.motions.gestures.insert(of("dance"), unused);
        assert!(on(vec![yard], two_maps().into_iter()).is_ok());
    }

    #[test]
    fn a_mission_with_a_respawn_group_that_has_no_point_is_refused() {
        let [here, _] = two_maps();
        let mut yard = mission("yard", here.project);
        let start = yard.head.start.clone();
        yard.map.respawn_groups.get_mut(&start).expect("the start's group").clear();
        let told = format!("the mission 'yard': the respawn group '{start}' of its map has no point");
        assert_eq!(refused(vec![yard]), told);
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

    /// The kept mission has a wave of four and four other people, two of them without a name. A match of one player has 19 bodies: a
    /// man of the wave can come after another one, and who is there from the start cannot.
    #[test]
    fn a_mission_with_a_man_who_can_never_have_a_body_is_refused() {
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
        assert!(on(vec![with_unnamed(14)], two_maps().into_iter()).is_ok());
        let crowded = with_unnamed(18);
        let level = crowded.head.difficulties[0].clone();
        let told = refused(vec![crowded]);
        assert!(told.starts_with(&format!("the mission 'yard' at its level '{level}' with 1 players: ")), "{told}");
        assert!(told.contains("there from its start"), "{told}");
    }

    /// A folder of its own for one test, with these files.
    pub(in super::super) fn folder_of(test: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("srp-missions-{test}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        for (name, text) in files {
            fs::write(folder.join(name), text).expect("a file");
        }
        folder
    }

    fn told(folder: &Folder) -> Vec<String> {
        folder.faults.iter().map(Refused::to_string).collect()
    }

    fn offered(folder: &Folder) -> Vec<&str> {
        folder.missions.by_map().map(|(_, mission)| mission.head.name.as_str()).collect()
    }

    #[test]
    fn a_faulty_mission_is_not_offered_and_the_others_are() {
        let project = maps::missions().next().expect("a map of the missions").project;
        let good = mission("yard", project).save();
        let mut empty = mission("barn", project);
        empty.cast.groups.values_mut().for_each(|group| group.people.clear());
        empty.stages.values_mut().for_each(|stage| stage.rules.clear());
        // Nor anything else that asks for one of them by name: the file would not load.
        empty.talks.clear();
        empty.encounters.clear();
        empty.trials.clear();
        empty.traps.clear();
        empty.carried.clear();
        empty.remarks.clear();
        empty.scenes.clear();
        let level = empty.head.difficulties[0].clone();
        let files = [("a-empty.json", empty.save()), ("b-broken.json", "{".to_owned()), ("c-good.json", good), ("notes.txt", "no mission".to_owned())];
        let files = files.iter().map(|(name, text)| (*name, text.as_str())).collect::<Vec<_>>();
        let folder = folder_of("faulty", &files);
        let read = Folder::read(&folder, |_, _| Ok(()));
        fs::remove_dir_all(&folder).expect("the folder goes");
        assert_eq!(offered(&read), ["yard"]);
        let faults = told(&read);
        assert_eq!(faults[0], format!("the mission 'barn' has nobody at the level '{level}'"));
        assert!(faults[1].contains("b-broken.json"), "{faults:?}");
        assert_eq!(faults.len(), 2, "{faults:?}");
    }

    /// What is asked outside the matches, and a panic of the server's own at it, refuse a mission like any other fault. A
    /// mission that is refused does not hold its map against the next one.
    #[test]
    fn a_mission_that_the_rest_of_the_server_cannot_take_is_not_offered() {
        let project = maps::missions().next().expect("a map of the missions").project;
        let [first, second, third] = ["first", "second", "third"].map(|name| mission(name, project).save());
        let folder = folder_of("elsewhere", &[("1.json", first.as_str()), ("2.json", &second), ("3.json", &third)]);
        let read = Folder::read(&folder, |_, mission| match mission.head.name.as_str() {
            "first" => Err("the mission 'first': no room can have it".to_owned()),
            "second" => panic!("a fault of the server's own"),
            _ => Ok(()),
        });
        fs::remove_dir_all(&folder).expect("the folder goes");
        assert_eq!(offered(&read), ["third"]);
        let faults = told(&read);
        assert_eq!(faults[0], "the mission 'first': no room can have it");
        assert!(faults[1].contains("2.json: judging it panicked: a fault of the server's own"), "{faults:?}");
        assert_eq!(faults.len(), 2, "{faults:?}");
    }

    #[test]
    fn a_folder_that_is_not_there_is_a_fault_and_offers_nothing() {
        let folder = folder_of("gone", &[]);
        let empty = Folder::read(&folder, |_, _| Ok(()));
        fs::remove_dir_all(&folder).expect("the folder goes");
        let gone = Folder::read(&folder, |_, _| Ok(()));
        assert!(offered(&empty).is_empty() && empty.faults.is_empty(), "{:?}", empty.faults);
        assert!(matches!(gone.faults[..], [Refused::Unreadable { .. }]), "{:?}", gone.faults);
        assert!(offered(&gone).is_empty());
    }
}
