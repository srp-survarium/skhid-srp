//! The game's files srp takes its 0.26g data from: those of the archives
//! the players' game mounts, read once at start.
//!
//! The players' game mounts the stock `resources.db` and every
//! `resources.db.patch_<n>` beside it over it, n ascending, a later file
//! over an earlier one (client patch revision 14). `srp` reads the server's
//! game data (`SRP_GAME_DATA`): the files of exactly those archives it
//! needs, laid over one another as the game lays them, which
//! `srp-game-data build` makes ([`resources_db::server`]), each checked
//! against its archive's file table. It names what it was made of
//! ([`Provenance`]): `resources.db`, and each patch with its sha256 and the
//! URL the players' updater downloads it from. The web page hands that list
//! to the players' updater (`GET /patches`, [`Provenance::offered`]), so the
//! server offers exactly the patches it runs on: the dictionary, every
//! item's and map's config and the other `gameplay/` files are the players'
//! own, and the server cannot know an item, or a value of one, the players'
//! game does not. A missing or wrong file stops `srp` at start ([`init`]).
//!
//! The tables are derived from these files when first used, as the game
//! reads them: the dictionary ([`super::dictionary`]), each item's
//! parameters and the slots it covers ([`super::item_params`]), what it may
//! be modified with and the modifications ([`super::modifications`]), the
//! game modes and each map's respawn points and battery containers, read in
//! its project ([`super::maps`]), the names of the maps and modes in the
//! game's localizations ([`super::localization`]), drops, quests, skills,
//! awards and the test profiles. What the game's files do not say stays in
//! code: the bundles.
//!
//! Without [`init`] (tests, tools), the data is that of
//! `resources/game-026g/server-game-data.db`: 0.26g's `resources.db` with
//! the test patches 14 to 16 over it, as `srp-game-data build` makes it.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use binary_config_parser::part;
use binary_config_parser::tree::ConfigValue;
use resources_db::checked::{CHECKED, Checked};
use resources_db::Archive;
use resources_db::overlay::Overlay;
pub use resources_db::server::Provenance;
use resources_db::server::{
    CLIP_LENGTHS, ClipLengths, GAMEPLAY, LOCALIZATIONS, PROJECT_MARKER, PROJECTS, SOUND_OPTIONS,
    is_read,
};

/// The server's game data (`srp-game-data build`).
pub const GAME_DATA_ENV: &str = "SRP_GAME_DATA";

/// Where the test data is, for the log and the messages.
const TEST_ORIGIN: &str = "resources/game-026g/server-game-data.db";
/// The game data of tests and tools (`resources/game-026g/README.md`).
const TEST_ARCHIVE: &[u8] = include_bytes!("../../../../resources/game-026g/server-game-data.db");

/// How the data is made, for the messages.
const HOW_TO_MAKE: &str = "make it with srp-game-data build --dir <the game folder with \
                           resources.db and its patches> --patch-url <where the players \
                           download the patches> --out server-game-data.db \
                           (crates/resources-db/README.md)";

/// Why the game's files cannot be had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameDataError(pub String);

impl fmt::Display for GameDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the game's files: {}", self.0)
    }
}

impl std::error::Error for GameDataError {}

fn error(message: impl Into<String>) -> GameDataError {
    GameDataError(message.into())
}

/// The game's files srp reads, and what they were made of.
#[derive(Debug)]
pub struct GameData {
    /// Where they were read, for the log.
    pub origin: String,
    /// The archives they were made of: `resources.db` and the patches the
    /// players' updater is told to fetch ([`Provenance::offered`]).
    pub provenance: Provenance,
    /// Every file under `gameplay/`, the localizations ([`LOCALIZATIONS`])
    /// and the sounds' options ([`resources_db::server::SOUND_OPTIONS`]), by
    /// its path in the archive.
    files: BTreeMap<String, Vec<u8>>,
    /// The projects the archive has (`projects/<project>/client_project`),
    /// each its `client_project` cut to its `server_objects` and the client
    /// objects a world saves ([`resources_db::server::objects_of`]).
    projects: BTreeMap<String, Vec<u8>>,
    /// The length of every animation clip, if the data was made with them
    /// (`srp-game-data build` since the reload shares were read from the
    /// clips); older data has none, and what needs a length goes by its
    /// constant.
    clip_lengths: Option<ClipLengths>,
    /// The files a match asks the players' games to hash
    /// ([`resources_db::checked`]); none in data made before it had them.
    checked: Checked,
}

impl GameData {
    /// The server's game data in `archive`: every file checked against its
    /// table and the provenance read ([`resources_db::server::read`]), then
    /// the `gameplay/` files, the localizations and the projects taken.
    pub fn from_archive<R: Read + Seek>(
        archive: &mut Archive<R>,
        origin: String,
    ) -> Result<Self, GameDataError> {
        let data = resources_db::server::read(archive).map_err(|cause| error(cause.to_string()))?;
        let paths: Vec<String> = archive
            .files_under("")
            .map(|(path, _)| path)
            .filter(|path| is_read(path) && !path.starts_with(PROJECTS))
            .map(str::to_owned)
            .collect();
        let mut files = BTreeMap::new();
        for path in paths {
            let bytes = read(archive, &path)?;
            files.insert(path, bytes);
        }
        let project_paths: Vec<(String, String)> = archive
            .files_under(PROJECTS)
            .filter_map(|(path, _)| {
                let project = path.strip_prefix(PROJECTS)?.strip_suffix(PROJECT_MARKER)?;
                Some((project.to_owned(), path.to_owned()))
            })
            .collect();
        let mut projects = BTreeMap::new();
        for (project, path) in project_paths {
            projects.insert(project, read(archive, &path)?);
        }
        let clip_lengths = if archive.files_under("").any(|(path, _)| path == CLIP_LENGTHS) {
            let text = String::from_utf8(read(archive, CLIP_LENGTHS)?)
                .map_err(|_| error(format!("{CLIP_LENGTHS}: not UTF-8 text")))?;
            Some(ClipLengths::parse(&text).map_err(|cause| error(cause.to_string()))?)
        } else {
            None
        };
        let checked = match archive.read(CHECKED).map_err(|cause| error(cause.to_string()))? {
            Some(text) => Checked::parse(&String::from_utf8_lossy(&text))
                .map_err(|cause| error(cause.to_string()))?,
            None => Checked::default(),
        };
        Ok(Self {
            origin,
            provenance: data.provenance,
            files,
            projects,
            clip_lengths,
            checked,
        })
    }

    /// The data of tests and tools ([`TEST_ARCHIVE`]), with srp's own
    /// configs and keys made from the repository's tables
    /// ([`with_srp_tables`]), as a release's content patch has them.
    pub fn test_archive() -> Self {
        let mut archive =
            Archive::new(Cursor::new(TEST_ARCHIVE)).expect("the test archive is an archive");
        let mut data =
            Self::from_archive(&mut archive, TEST_ORIGIN.into()).expect("the test archive reads");
        with_srp_tables(&mut data.files);
        with_pocket_units(&mut data.files);
        with_removed_kinds(&mut data.files);
        with_test_rolls(&mut data.files);
        with_variant_maps(&mut data.files, BLACKOUT_EDITS);
        with_variant_maps(&mut data.files, FACTION_WARS_EDITS);
        with_free_for_all_maps(&mut data.files, &mut data.projects);
        with_mission_map(&mut data.files, &mut data.projects);
        with_mission_sets(&mut data.files);
        with_twists_only_map(&mut data.files);
        with_faces(&mut data.files);
        with_checks(&mut data);
        data
    }

    /// The server's game data in the file `data`.
    pub fn open(data: &Path) -> Result<Self, GameDataError> {
        let at = |cause: &dyn fmt::Display| {
            error(format!(
                "{}: {cause}; {GAME_DATA_ENV} must name the server's game data ({HOW_TO_MAKE})",
                data.display()
            ))
        };
        let file = std::fs::File::open(data).map_err(|cause| at(&cause))?;
        let mut archive = Archive::new(file).map_err(|cause| at(&cause))?;
        let origin = data.display().to_string();
        Self::from_archive(&mut archive, origin).map_err(|cause| at(&cause.0))
    }

    /// The bytes of the file at `path`, if the archive has it.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }

    /// The length of every animation clip, if the data has them.
    pub fn clip_lengths(&self) -> Option<&ClipLengths> {
        self.clip_lengths.as_ref()
    }

    /// Whether the archive has the project `project` (a game mode's
    /// `match_making_params.map_name`, e.g. `level_01/day_2`).
    pub fn has_project(&self, project: &str) -> bool {
        self.projects.contains_key(project)
    }

    /// What the data has of the project `project`: its `client_project`
    /// cut to its `server_objects`, a binary config.
    pub fn project(&self, project: &str) -> Option<&[u8]> {
        self.projects.get(project).map(Vec::as_slice)
    }

    /// The files a match asks the players' games to hash, and what each
    /// should be ([`resources_db::checked`]).
    pub fn checked(&self) -> &Checked {
        &self.checked
    }

    /// This data with `files` over it, as a patch lays its files: a file
    /// of `gameplay/` or a localization by its path, a project as
    /// `projects/<project>/client_project` (what the data keeps of one:
    /// [`resources_db::server::objects_of`]). Tests make up data so.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn laid_over(&self, origin: &str, files: Vec<(String, Vec<u8>)>) -> Self {
        let mut data = Self {
            origin: origin.to_owned(),
            provenance: self.provenance.clone(),
            files: self.files.clone(),
            projects: self.projects.clone(),
            clip_lengths: self.clip_lengths.clone(),
            checked: self.checked.clone(),
        };
        for (path, bytes) in files {
            let project = path
                .strip_prefix(PROJECTS)
                .and_then(|path| path.strip_suffix(PROJECT_MARKER));
            match project {
                Some(project) => data.projects.insert(project.to_owned(), bytes),
                None => data.files.insert(path, bytes),
            };
        }
        data
    }

    /// This data with the clip lengths `clips` (a test's).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn with_clip_lengths(mut self, clips: ClipLengths) -> Self {
        self.clip_lengths = Some(clips);
        self
    }

    /// How many files there are: of `gameplay/`, and the localizations.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The revision of the base it was made of (`resources.db.base_<n>`,
    /// `release/build-base`): the patches it names go over that base.
    /// `None`: made of the game's own `resources.db`.
    pub fn base_revision(&self) -> Option<u32> {
        resources_db::server::base_revision(&self.provenance.db.name)
    }

    /// What it was made of, in one line for the log: `resources.db` and
    /// each patch by its key and the start of its sha256.
    pub fn made_of(&self) -> String {
        let db = &self.provenance.db;
        let mut line = format!("{} {}", db.name, &db.sha256[..12]);
        for (key, sha256, _) in self.provenance.offered() {
            line.push_str(&format!(" + {key} {}", &sha256[..12]));
        }
        line
    }
}

/// The file at `path` of `archive`, which lists it.
fn read<R: Read + Seek>(archive: &mut Archive<R>, path: &str) -> Result<Vec<u8>, GameDataError> {
    archive
        .read(path)
        .map_err(|cause| error(format!("{path}: {cause}")))
        .map(|bytes| bytes.expect("a listed file"))
}

/// srp's own configs, each made by a key/value table of
/// `scripts/content-edit` (`content_edit.py` STATS) into the content patch:
/// the test data's are the repository's.
const SRP_TABLES: &[(&str, &str)] = &[
    (
        super::lobby::rooms::RULES_PATH,
        include_str!("../../../../scripts/content-edit/rooms.tsv"),
    ),
    (
        super::new_account::PATH,
        include_str!("../../../../scripts/content-edit/new-account.tsv"),
    ),
];

/// The test data's armour sets ([`super::armour_sets::PATH`]): the Zubr UM-4 with a bonus the
/// stock data has (weight limit 1124, movement speed 1113), the Keeper's and the OZK-18KB's with
/// their back pieces (the "Wanderer" container, the "UKV-1" cylinder), named by their vests' texts,
/// the OZK-18KB with a pocket depth of one unit (1170) as the Heavy armour's.
/// Not the repository's `sets.tsv`: its exoskeletons, ported pieces and srp's modifications are of
/// later patches, and a retune of it is no change of what the tests hold.
pub const TEST_SETS: &str = "key\tvalue\n\
    zubr_um4/name\tst_ren_torso_6_name\n\
    zubr_um4/pieces[0]\tren_helmet_6\n\
    zubr_um4/pieces[1]\tren_torso_6\n\
    zubr_um4/pieces[2]\tren_legs_6\n\
    zubr_um4/pieces[3]\tren_gloves_6\n\
    zubr_um4/pieces[4]\tren_boots_6\n\
    zubr_um4/bonus[0]\t1124\n\
    zubr_um4/bonus[1]\t1113\n\
    keeper/name\tst_edge_torso_5_name\n\
    keeper/pieces[0]\tedge_helmet_5\n\
    keeper/pieces[1]\tedge_torso_5\n\
    keeper/pieces[2]\tedge_back_5\n\
    keeper/pieces[3]\tedge_legs_5\n\
    keeper/pieces[4]\tedge_gloves_5\n\
    keeper/pieces[5]\tedge_boots_5\n\
    ozk_18kb/name\tst_ren_torso_5_name\n\
    ozk_18kb/pieces[0]\tren_helmet_5\n\
    ozk_18kb/pieces[1]\tren_torso_5\n\
    ozk_18kb/pieces[2]\tren_back_5\n\
    ozk_18kb/pieces[3]\tren_legs_5\n\
    ozk_18kb/pieces[4]\tren_gloves_5\n\
    ozk_18kb/pieces[5]\tren_boots_5\n\
    ozk_18kb/bonus[0]\t1170\n\
    survivor/name\tst_scav_torso_4_name\n\
    survivor/pieces[0]\tscav_torso_4\n\
    survivor/pieces[1]\tscav_legs_4\n\
    survivor/skill_points/tree\t1\n\
    survivor/skill_points/points\t5\n\
    thug/name\tst_bm_torso_2_name\n\
    thug/pieces[0]\tbm_torso_2\n\
    thug/pieces[1]\tbm_legs_2\n\
    scout/name\tst_ren_torso_3_name\n\
    scout/pieces[0]\tren_torso_3\n\
    scout/pieces[1]\tren_legs_3\n\
    explorer/name\tst_edge_torso_3_name\n\
    explorer/pieces[0]\tedge_torso_3\n\
    explorer/pieces[1]\tedge_legs_3\n\
    chemical/name\tst_scav_torso_2_name\n\
    chemical/pieces[0]\tscav_torso_2\n\
    chemical/pieces[1]\tscav_legs_2\n\
    marodeur/name\tst_bm_torso_5_name\n\
    marodeur/pieces[0]\tbm_torso_5\n\
    marodeur/pieces[1]\tbm_legs_5\n\
    shturm/name\tst_ren_torso_2_name\n\
    shturm/pieces[0]\tren_torso_2\n\
    shturm/pieces[1]\tren_legs_2\n\
    stalker/name\tst_edge_torso_2_name\n\
    stalker/pieces[0]\tedge_torso_2\n\
    stalker/pieces[1]\tedge_legs_2\n";

/// The dictionary's entries as `scripts/content-edit/items.tsv` writes them
/// into the content patch: their price.
const ITEMS_TABLE: &str = include_str!("../../../../scripts/content-edit/items.tsv");

/// The grenades' and the trap's stats; srp reads one of its columns, the
/// `pocket_units` the content patch adds to their configs.
const THROWABLES_TABLE: &str = include_str!("../../../../scripts/content-edit/throwables.tsv");

/// srp's shop rules, which name items ([`super::prices::SHOP_PATH`]).
const SHOP_TABLE: &str = include_str!("../../../../scripts/content-edit/shop.tsv");

/// Blackout's maps as the content patch makes them of the live configs
/// (`docs/notes/blackout.md`): the test data's are this edit list laid over
/// its own battery configs.
const BLACKOUT_EDITS: &str = include_str!("../../../../scripts/content-edit/blackout-mode-1.json");

const FACTION_WARS_EDITS: &str = include_str!("../../../../scripts/content-edit/faction-wars-maps-1.json");

/// What a match of the test data checks (`resources_db::checked`): every
/// project its `client_project` as the data has it, and a `startup.cfg` of
/// the tests' own; the test archive has no vegetation.
fn with_checks(data: &mut GameData) {
    use resources_db::checked::Sum;
    const STARTUP: &str = "startup.cfg";
    let mut checked = Checked::default();
    checked.files.insert(STARTUP.to_owned(), Sum::of(b"test startup.cfg\n").expect("small"));
    checked.always.insert(STARTUP.to_owned());
    for (project, bytes) in &data.projects {
        let path = format!("{PROJECTS}{project}{PROJECT_MARKER}");
        checked.files.insert(path.clone(), Sum::of(bytes).expect("small"));
        checked.projects.insert(project.clone(), [path].into());
    }
    data.checked = checked;
}

/// Apply each variant to the maps the test archive has, following its
/// copy sources, string replacements and added keys.
fn with_variant_maps(files: &mut BTreeMap<String, Vec<u8>>, source: &str) {
    fn text(value: &serde_json::Value) -> String {
        value.as_str().expect("a text").to_owned()
    }
    fn list<'a>(edits: &'a serde_json::Value, edit: &str) -> &'a [serde_json::Value] {
        edits[edit].as_array().map_or(&[], Vec::as_slice)
    }
    let edits: serde_json::Value =
        serde_json::from_str(source).expect("the edit list reads");
    let replaced = replaced_strings(&edits);
    let added: Vec<(String, String, String)> = list(&edits, "add_value")
        .iter()
        .map(|each| (text(&each["table"]), text(&each["key"]), text(&each["value"])))
        .collect();
    let path = super::dictionary::PATH;
    let mut dictionary = ConfigValue::parse(&files[path]).expect("the dictionary parses");
    let ConfigValue::Named(sections) = &mut dictionary else {
        panic!("the dictionary is a named table")
    };
    let Some((_, ConfigValue::Indexed(maps))) =
        sections.iter_mut().find(|(name, _)| name == "maps_dict")
    else {
        panic!("the dictionary has maps_dict")
    };
    for entry in list(&edits, "append_entry") {
        let name = text(&entry["value"]["cfg_mode_name"]);
        let target = format!("{}{name}", super::maps::GAME_MODES_DIR);
        let base = list(&edits, "copy")
            .iter()
            .find_map(|op| {
                let from = op["files"].as_str()?;
                let suffix = from.strip_prefix(op["from"].as_str()?)?;
                (format!("{}{suffix}", op["to"].as_str()?) == target).then_some(from)
            })
            .expect("a copy for each variant");
        let Some(bytes) = files.get(base) else {
            continue;
        };
        let mut config = ConfigValue::parse(bytes).expect("a battery config");
        replace_strings(&mut config, &replaced);
        let ConfigValue::Named(tables) = &mut config else {
            panic!("{base} is a named table")
        };
        for (table, key, value) in &added {
            let Some((_, ConfigValue::Named(entries))) =
                tables.iter_mut().find(|(name, _)| name == table)
            else {
                panic!("{base} has no table {table}")
            };
            entries.push((key.clone(), ConfigValue::String(value.clone())));
        }
        let config = config.to_bytes().expect("a config");
        files.insert(target, config);
        let id = entry["value"]["id"].as_i64().expect("an id");
        maps.push(ConfigValue::Named(vec![
            ("cfg_mode_name".into(), ConfigValue::String(name)),
            ("id".into(), ConfigValue::Integer(id as i32)),
        ]));
    }
    files.insert(path.to_owned(), dictionary.to_bytes().expect("a config"));
}

/// The strings an edit list replaces in its configs (`replace_string`), each with its new one.
fn replaced_strings(edits: &serde_json::Value) -> Vec<(String, String)> {
    let text = |value: &serde_json::Value| value.as_str().expect("a text").to_owned();
    let list = edits["replace_string"].as_array().map_or(&[][..], Vec::as_slice);
    list.iter().map(|each| (text(&each["from"]), text(&each["to"]))).collect()
}

/// Every string of `value` that is one of `replaced`, by its new one.
fn replace_strings(value: &mut ConfigValue, replaced: &[(String, String)]) {
    match value {
        ConfigValue::String(text) => {
            if let Some((_, to)) = replaced.iter().find(|(from, _)| from == text) {
                *text = to.clone();
            }
        }
        ConfigValue::Named(entries) => {
            entries.iter_mut().for_each(|(_, value)| replace_strings(value, replaced));
        }
        ConfigValue::Indexed(items) => {
            items.iter_mut().for_each(|value| replace_strings(value, replaced));
        }
        _ => {}
    }
}

/// The missions' Rudnya as the content patch makes it (`docs/notes/mission_maps.md`).
const MISSION_EDITS: &str = include_str!("../../../../scripts/content-edit/mission-rudnya-1.json");

/// [`MISSION_EDITS`]' map of the test data's own files: its config (the list's `copy`, `set`, `add_value` and
/// `replace_string`), its `maps_dict` row and the part it puts into the day's project. An edit that is none of those
/// stops the tests.
fn with_mission_map(files: &mut BTreeMap<String, Vec<u8>>, projects: &mut BTreeMap<String, Vec<u8>>) {
    use serde_json::Value;

    fn text(value: &Value) -> &str {
        value.as_str().expect("a text")
    }
    fn float(value: &Value) -> f32 {
        value.as_f64().expect("a number") as f32
    }
    fn number(value: &Value) -> ConfigValue {
        match value.as_i64() {
            Some(int) => ConfigValue::Integer(i32::try_from(int).expect("a config's int")),
            None => ConfigValue::Float(float(value)),
        }
    }
    /// `value` as the edit list's `vectors` writes it: a list of 2 to 4 numbers is a vector.
    fn config_of(value: &Value) -> ConfigValue {
        match value {
            Value::Bool(flag) => ConfigValue::Boolean(*flag),
            Value::Number(_) => number(value),
            Value::String(text) => ConfigValue::String(text.clone()),
            Value::Array(items) if items.iter().all(Value::is_number) => match items.as_slice() {
                [x, y] => ConfigValue::Float2([float(x), float(y)]),
                [x, y, z] => ConfigValue::Float3([float(x), float(y), float(z)]),
                [x, y, z, w] => ConfigValue::Float4([float(x), float(y), float(z), float(w)]),
                _ => ConfigValue::Indexed(items.iter().map(config_of).collect()),
            },
            Value::Array(items) => ConfigValue::Indexed(items.iter().map(config_of).collect()),
            Value::Object(entries) => {
                ConfigValue::Named(entries.iter().map(|(key, value)| (key.clone(), config_of(value))).collect())
            }
            Value::Null => panic!("a config has no null"),
        }
    }
    /// `path`'s value, its keys parted by `/`; `name[2]` is the third item of the list `name`.
    fn at<'a>(value: &'a mut ConfigValue, path: &str) -> &'a mut ConfigValue {
        path.split('/').fold(value, |value, key| {
            let (name, item) = match key.strip_suffix(']').and_then(|key| key.split_once('[')) {
                Some((name, item)) => (name, Some(item.parse::<usize>().expect("an item's number"))),
                None => (key, None),
            };
            let ConfigValue::Named(entries) = value else { panic!("no {path}") };
            let entry = entries.iter_mut().find(|(entry, _)| entry == name);
            let held = &mut entry.unwrap_or_else(|| panic!("no {path}")).1;
            match (item, held) {
                (None, held) => held,
                (Some(item), ConfigValue::Indexed(items)) => &mut items[item],
                (Some(_), _) => panic!("no {path}"),
            }
        })
    }

    let edits: Value = serde_json::from_str(MISSION_EDITS).expect("the edit list reads");
    let list = |edit: &str| edits[edit].as_array().expect("the list's edits");
    let [config] = list("copy").as_slice() else { panic!("a config") };
    let (parts, settings): (Vec<_>, Vec<_>) =
        list("add_value").iter().partition(|added| text(&added["key"]) == part::PARTS);
    let [parts] = parts.as_slice() else { panic!("one part of a project") };
    let in_config = list("set").iter().map(|set| &set["file"]);
    let in_config = in_config.chain(settings.iter().map(|added| &added["files"][0]));
    let in_config = in_config.chain(list("replace_string").iter().map(|replaced| &replaced["files"]));
    assert!(in_config.into_iter().all(|file| *file == config["to"]), "the config's edits change the config alone");
    let edited: std::collections::BTreeSet<_> =
        edits.as_object().expect("the edit list is a table").keys().map(String::as_str).collect();
    assert_eq!(
        edited.into_iter().collect::<Vec<_>>(),
        ["_about", "add_entry", "add_value", "copy", "replace_string", "set"],
        "the test data makes these edits of the missions' list"
    );
    let day = text(&parts["files"][0]).strip_prefix(PROJECTS).and_then(|path| path.strip_suffix(PROJECT_MARKER));
    let day = projects.get_mut(day.expect("a project")).expect("the test data has the day's project");
    let mut project = ConfigValue::parse(day).expect("the project parses");
    let ConfigValue::Named(entries) = &mut project else { panic!("a project is a table") };
    entries.push((part::PARTS.into(), config_of(&parts["value"])));
    *day = project.to_bytes().expect("a config");

    let mut mode = ConfigValue::parse(&files[text(&config["from"])]).expect("the config parses");
    for set in list("set") {
        let held = at(&mut mode, text(&set["path"]));
        assert_eq!(*held, number(&set["from"]), "a stale `from` in the missions' edit list");
        *held = number(&set["to"]);
    }
    for added in settings {
        let ConfigValue::Named(entries) = at(&mut mode, text(&added["table"])) else { panic!("a table") };
        entries.push((text(&added["key"]).to_owned(), number(&added["value"])));
    }
    replace_strings(&mut mode, &replaced_strings(&edits));
    files.insert(text(&config["to"]).to_owned(), mode.to_bytes().expect("a config"));

    let mut dictionary = ConfigValue::parse(&files[super::dictionary::PATH]).expect("the dictionary parses");
    let ConfigValue::Indexed(maps) = at(&mut dictionary, "maps_dict") else { panic!("maps_dict is a list") };
    let row = &list("add_entry")[0]["values"];
    maps.push(ConfigValue::Named(vec![
        ("cfg_mode_name".into(), ConfigValue::String(text(&row["cfg_mode_name"]).to_owned())),
        ("id".into(), number(&row["id"])),
    ]));
    files.insert(super::dictionary::PATH.to_owned(), dictionary.to_bytes().expect("a config"));
}

/// The clip sets of a mission's own, how its calm men walk, their motions and a fallen player's, as the content
/// patch makes them (`docs/notes/calm_walk.md`).
const MISSION_SET_EDITS: [&str; 4] = [
    include_str!("../../../../scripts/content-edit/calm-walk-1.json"),
    include_str!("../../../../scripts/content-edit/motions-1.json"),
    include_str!("../../../../scripts/content-edit/downed-1.json"),
    include_str!("../../../../scripts/content-edit/pistols-1.json"),
];

/// `files` with the sets of [`MISSION_SET_EDITS`].
fn with_mission_sets(files: &mut BTreeMap<String, Vec<u8>>) {
    for edits in MISSION_SET_EDITS {
        with_clip_sets(files, edits);
    }
}

/// `files` with the sets that `edits` make: copies of the rifles' with clips of their own (`<block>[<slot>]`).
fn with_clip_sets(files: &mut BTreeMap<String, Vec<u8>>, edits: &str) {
    #[derive(serde::Deserialize)]
    struct Edits {
        copy: Vec<Copied>,
        set_string: Vec<Set>,
    }
    #[derive(serde::Deserialize)]
    struct Copied {
        from: String,
        to: String,
    }
    #[derive(serde::Deserialize)]
    struct Set {
        file: String,
        path: String,
        from: String,
        to: String,
    }

    let Edits { copy, set_string } = serde_json::from_str(edits).expect("the edit list reads");
    let copied_to = |file: &str| copy.iter().any(|copied| copied.to == file);
    assert!(set_string.iter().all(|edit| copied_to(&edit.file)), "an edit of a set that is not the list's own");
    for copied in &copy {
        let mut set = ConfigValue::parse(&files[&copied.from]).expect("the rifles' set parses");
        let ConfigValue::Named(blocks) = &mut set else { panic!("a set is a named table") };
        for edit in set_string.iter().filter(|edit| edit.file == copied.to) {
            let (block, slot) = edit.path.strip_suffix(']').and_then(|path| path.split_once('[')).expect("a block's slot");
            let slot: usize = slot.parse().expect("a slot");
            let clip = blocks.iter_mut().find(|(name, _)| name == block).and_then(|(_, clips)| match clips {
                ConfigValue::Indexed(clips) => clips.get_mut(slot),
                _ => None,
            });
            let clip = clip.expect("a slot of the set");
            assert_eq!(clip.as_str(), Some(edit.from.as_str()), "a stale edit of {}", edit.path);
            *clip = ConfigValue::String(edit.to.clone());
        }
        files.insert(copied.to.clone(), set.to_bytes().expect("a config"));
    }
}

/// Free for all's maps as the content patch makes them of the live files
/// (`docs/notes/ffa.md`): the test data's are this edit list laid over its
/// own Team Deathmatch configs and its maps' own projects ([`FREE_FOR_ALL_PROJECTS`]).
const FREE_FOR_ALL_EDITS: &str = include_str!("../../../../scripts/content-edit/ffa-1.json");
/// Each free-for-all's own project, a copy of its Team Deathmatch map's
/// (`<weather>_4` -> `<weather>_8`), made before [`FREE_FOR_ALL_EDITS`].
const FREE_FOR_ALL_PROJECTS: &str = include_str!("../../../../scripts/content-edit/ffa-projects-1.json");
/// The free-for-all configs pointed at their own projects: this list's
/// `replace_string` of `match_making_params.map_name`, after
/// [`FREE_FOR_ALL_EDITS`] (its crates' removal is not the test data's).
const FREE_FOR_ALL_REPOINT: &str = include_str!("../../../../scripts/content-edit/no-ammo-crates-1.json");

/// The live data's maps played with a twist only (`MapMode::open_play`), each by its edit list:
/// Military Warehouses' Free for All (maps_dict 43, any twist) and Station's (maps_dict 31, Racket
/// alone). The test data lacks them, so [`with_twists_only_map`] lays each list's one value on a
/// test map's config instead: [`TEST_TWISTS_ONLY`]'s, [`TEST_RACKET_ONLY`]'s.
const TWISTS_ONLY_EDITS: [(&str, &str); 2] = [
    (
        include_str!("../../../../scripts/content-edit/ffa-twists-only-1.json"),
        "gameplay/game_modes/ffa/level_08_prerain_8.options",
    ),
    (
        include_str!("../../../../scripts/content-edit/ffa-station-racket-1.json"),
        "gameplay/game_modes/ffa/level_08_evn_8.options",
    ),
];
/// The test data's map played with a twist only: level 8's Free for All before rain.
pub const TEST_TWISTS_ONLY: super::dictionary::MapId = super::dictionary::MapId::new(162);
/// The test data's map played with Racket alone: level 8's Free for All in the evening.
pub const TEST_RACKET_ONLY: super::dictionary::MapId = super::dictionary::MapId::new(161);

/// `files` and `projects` with [`FREE_FOR_ALL_PROJECTS`]' copies, then
/// [`FREE_FOR_ALL_EDITS`], then [`FREE_FOR_ALL_REPOINT`]'s `replace_string`,
/// for each map of the list whose Team Deathmatch config and project the
/// data has: the list's `copy`, `set`, `replace_string`, `remove_item`,
/// `add_value` and `add_entry`, done on the configs' values as
/// `content_edit.py` does them on their bytes. An edit of a file the data
/// lacks is left out, and so is the `maps_dict` row of a config not made;
/// any other edit of the list's that this does not know stops the tests.
fn with_free_for_all_maps(
    files: &mut BTreeMap<String, Vec<u8>>,
    projects: &mut BTreeMap<String, Vec<u8>>,
) {
    use serde_json::Value;

    const KNOWN: [&str; 7] = [
        "copy",
        "set",
        "replace_string",
        "remove_item",
        "add_value",
        "append_entry",
        "add_entry",
    ];

    fn text(value: &Value) -> &str {
        value.as_str().expect("a text")
    }
    /// One game path, or a list of them.
    fn paths(value: &Value) -> Vec<&str> {
        match value {
            Value::Array(items) => items.iter().map(text).collect(),
            one => vec![text(one)],
        }
    }
    fn config(value: &Value) -> ConfigValue {
        let float = |value: &Value| value.as_f64().expect("a number") as f32;
        match value {
            Value::Bool(flag) => ConfigValue::Boolean(*flag),
            Value::Number(number) => match number.as_i64() {
                Some(int) => ConfigValue::Integer(i32::try_from(int).expect("an int")),
                None => ConfigValue::Float(float(value)),
            },
            Value::String(text) => ConfigValue::String(text.clone()),
            Value::Array(items) => match items.as_slice() {
                [a, b] => ConfigValue::Float2([float(a), float(b)]),
                [a, b, c] => ConfigValue::Float3([float(a), float(b), float(c)]),
                [a, b, c, d] => ConfigValue::Float4([float(a), float(b), float(c), float(d)]),
                _ => panic!("a vector of 2 to 4 numbers"),
            },
            other => panic!("no config value: {other}"),
        }
    }
    /// The value at `path` of `value` ("" the value itself).
    fn at<'a>(value: &'a mut ConfigValue, path: &str) -> Option<&'a mut ConfigValue> {
        path.split('/')
            .filter(|key| !key.is_empty())
            .try_fold(value, |value, key| match value {
                ConfigValue::Named(entries) => entries
                    .iter_mut()
                    .find(|(name, _)| name == key)
                    .map(|(_, value)| value),
                _ => None,
            })
    }
    fn put(value: &mut ConfigValue, key: &str, new: ConfigValue) {
        let (table, key) = key.rsplit_once('/').unwrap_or(("", key));
        let Some(ConfigValue::Named(entries)) = at(value, table) else {
            panic!("no table for {key}")
        };
        match entries.iter_mut().find(|(name, _)| name == key) {
            Some((_, old)) => *old = new,
            None => entries.push((key.to_owned(), new)),
        }
    }
    /// Whether `entry` has every key of `keys` with its value.
    fn matches(entry: &ConfigValue, keys: &Value) -> bool {
        let ConfigValue::Named(entries) = entry else {
            return false;
        };
        keys.as_object().expect("keys").iter().all(|(key, value)| {
            entries
                .iter()
                .any(|(name, held)| name == key && *held == config(value))
        })
    }
    fn replace(value: &mut ConfigValue, from: &str, to: &str) {
        match value {
            ConfigValue::String(text) if text == from => *text = to.to_owned(),
            ConfigValue::Named(entries) => {
                entries.iter_mut().for_each(|(_, value)| replace(value, from, to));
            }
            ConfigValue::Indexed(items) => {
                items.iter_mut().for_each(|value| replace(value, from, to));
            }
            _ => {}
        }
    }

    // Each map's own project first: the list's edits are of the copies.
    let copies: Value = serde_json::from_str(FREE_FOR_ALL_PROJECTS).expect("the copy list reads");
    for copy in copies["copy"].as_array().expect("its copies") {
        // A project's folder from and to, as Research's own project of Vostok v0.11.
        let (from, to) = (text(&copy["from"]), text(&copy["to"]));
        let project = |path: &str| {
            path.strip_prefix(PROJECTS)
                .and_then(|path| path.strip_suffix(PROJECT_MARKER))
                .expect("a project")
                .to_owned()
        };
        for path in paths(&copy["files"]) {
            let rest = path.strip_prefix(from).expect("the copy's folder");
            if let Some(bytes) = projects.get(&project(path)).cloned() {
                projects.insert(project(&format!("{to}{rest}")), bytes);
            }
        }
    }
    let edits: Value = serde_json::from_str(FREE_FOR_ALL_EDITS).expect("the edit list reads");
    let unknown: Vec<&String> = edits
        .as_object()
        .expect("the edit list is a table")
        .keys()
        .filter(|key| !key.starts_with('_') && !KNOWN.contains(&key.as_str()))
        .collect();
    assert!(unknown.is_empty(), "ffa-1.json has edits the test data does not make: {unknown:?}");
    let list = |edit: &str| edits[edit].as_array().map_or(&[][..], Vec::as_slice);

    // The copies first, as the list's other edits are of them.
    let mut made = std::collections::BTreeSet::new();
    for copy in list("copy") {
        let (from, to) = (text(&copy["from"]), text(&copy["to"]));
        for path in paths(&copy["files"]) {
            if let (Some(bytes), Some(rest)) = (files.get(path), path.strip_prefix(from)) {
                files.insert(format!("{to}{rest}"), bytes.clone());
                made.insert(format!("{to}{rest}"));
            }
        }
    }
    // Every file an edit names, read once: a project by its folder.
    let project_of = |path: &str| {
        path.strip_prefix(PROJECTS)
            .and_then(|path| path.strip_suffix(PROJECT_MARKER))
            .map(str::to_owned)
    };
    let mut open: BTreeMap<String, ConfigValue> = BTreeMap::new();
    let mut edit = |path: &str, change: &mut dyn FnMut(&mut ConfigValue)| {
        if !open.contains_key(path) {
            let bytes = match project_of(path) {
                Some(project) => projects.get(&project),
                None => files.get(path),
            };
            let Some(bytes) = bytes else {
                return false;
            };
            let value = ConfigValue::parse(bytes).unwrap_or_else(|cause| panic!("{path}: {cause}"));
            open.insert(path.to_owned(), value);
        }
        change(open.get_mut(path).expect("just opened"));
        true
    };
    for set in list("set") {
        edit(text(&set["file"]), &mut |value| {
            let held = at(value, text(&set["path"])).expect("the set's path");
            assert_eq!(*held, config(&set["from"]), "a stale `from` in ffa-1.json");
            *held = config(&set["to"]);
        });
    }
    for each in list("replace_string") {
        for path in paths(&each["files"]) {
            edit(path, &mut |value| replace(value, text(&each["from"]), text(&each["to"])));
        }
    }
    // The configs' projects, their maps' own (`no-ammo-crates-1.json`).
    let repoint: Value = serde_json::from_str(FREE_FOR_ALL_REPOINT).expect("the repoint list reads");
    for each in repoint["replace_string"].as_array().expect("its repoints") {
        for path in paths(&each["files"]) {
            edit(path, &mut |value| replace(value, text(&each["from"]), text(&each["to"])));
        }
    }
    for each in list("remove_item") {
        edit(text(&each["file"]), &mut |value| {
            let Some(ConfigValue::Indexed(items)) = at(value, text(&each["path"])) else {
                panic!("remove_item: no list")
            };
            let gone = config(&each["value"]);
            let index = items.iter().position(|item| *item == gone).expect("the item");
            items.remove(index);
        });
    }
    for each in list("add_value") {
        for path in paths(&each["files"]) {
            edit(path, &mut |value| {
                let Some(ConfigValue::Named(entries)) = at(value, text(&each["table"])) else {
                    panic!("add_value: no table")
                };
                entries.push((text(&each["key"]).to_owned(), config(&each["value"])));
            });
        }
    }
    for each in list("append_entry") {
        // A map's row only with its config.
        let name = text(&each["value"]["cfg_mode_name"]);
        if !made.contains(&format!("{}{name}", super::maps::GAME_MODES_DIR)) {
            continue;
        }
        edit(text(&each["file"]), &mut |value| {
            let Some(ConfigValue::Indexed(entries)) = at(value, text(&each["list"])) else {
                panic!("append_entry: no list {}", each["list"])
            };
            let entry = each["value"]
                .as_object()
                .expect("an entry")
                .iter()
                .map(|(key, value)| (key.clone(), config(value)))
                .collect();
            entries.push(ConfigValue::Named(entry));
        });
    }
    for each in list("add_entry") {
        for path in paths(&each["files"]) {
            edit(path, &mut |value| {
                let Some(ConfigValue::Indexed(entries)) = at(value, text(&each["list"])) else {
                    panic!("add_entry: no list {}", each["list"])
                };
                let mut entry = entries
                    .iter()
                    .find(|entry| matches(entry, &each["like"]))
                    .expect("the entry to make it like")
                    .clone();
                for (key, new) in each["values"].as_object().expect("values") {
                    put(&mut entry, key, config(new));
                }
                let after = entries.iter().position(|entry| matches(entry, &each["after"]));
                entries.insert(after.map_or(entries.len(), |index| index + 1), entry);
            });
        }
    }
    for (path, value) in open {
        let bytes = value.to_bytes().expect("a config");
        match project_of(&path) {
            Some(project) => projects.insert(project, bytes),
            None => files.insert(path, bytes),
        };
    }
}

/// Each of [`TWISTS_ONLY_EDITS`]' one `add_value` (`mode.srp_twists_only`, `true` or a twist's
/// name) on its test config, made by [`with_free_for_all_maps`].
fn with_twists_only_map(files: &mut BTreeMap<String, Vec<u8>>) {
    for (list, path) in TWISTS_ONLY_EDITS {
        let edits: serde_json::Value = serde_json::from_str(list).expect("the edit list reads");
        let [add] = edits["add_value"].as_array().expect("its add_value").as_slice() else {
            panic!("a twists-only list adds one value")
        };
        let text = |key: &str| add[key].as_str().expect("a text").to_owned();
        let mut config = ConfigValue::parse(&files[path]).expect("the config parses");
        let ConfigValue::Named(sections) = &mut config else {
            panic!("{path} is a named table")
        };
        let Some((_, ConfigValue::Named(table))) =
            sections.iter_mut().find(|(name, _)| *name == text("table"))
        else {
            panic!("{path} has its table")
        };
        let value = match &add["value"] {
            serde_json::Value::Bool(value) => ConfigValue::Boolean(*value),
            serde_json::Value::String(name) => ConfigValue::String(name.clone()),
            other => panic!("{path}: srp_twists_only {other}"),
        };
        table.push((text("key"), value));
        files.insert(path.to_owned(), config.to_bytes().expect("a config"));
    }
}

/// The faces the test data has: [`TEST_FACES`] entries of `body_parts.heads`,
/// each today's `body_parts.head` (until the faces pack ships, its form:
/// `face-choice.md`), so tests choose and send faces other than 0.
fn with_faces(files: &mut BTreeMap<String, Vec<u8>>) {
    let path = super::faces::PATH;
    let mut config = ConfigValue::parse(&files[path]).expect("the body parts parse");
    let ConfigValue::Named(sections) = &mut config else {
        panic!("{path} is a named table")
    };
    let Some((_, ConfigValue::Named(parts))) =
        sections.iter_mut().find(|(name, _)| name == "body_parts")
    else {
        panic!("{path} has body_parts")
    };
    let head = parts
        .iter()
        .find(|(name, _)| name == "head")
        .map(|(_, head)| head.clone())
        .expect("today's head");
    parts.push((
        "heads".into(),
        ConfigValue::Indexed(vec![head; TEST_FACES]),
    ));
    files.insert(path.to_owned(), config.to_bytes().expect("a config"));
}

/// The pay bonuses' kinds (types 35 to 40: silver, experience, and
/// reputation with each of the four factions; 1230 to 1280), which roll as
/// the content patch makes them (`docs/notes/built-in-bonuses.md`): their
/// rows' drop weights of `modifications.tsv` ([`MODIFICATIONS_TABLE`]), and
/// those characters of the masks of `weapon-stats.tsv` ([`WEAPONS_TABLE`])
/// and `armor.tsv` ([`ARMOUR_TABLE`]).
const PAY_KINDS: std::ops::RangeInclusive<usize> = 35..=40;

const MODIFICATIONS_TABLE: &str = include_str!("../../../../scripts/content-edit/modifications.tsv");
const WEAPONS_TABLE: &str = include_str!("../../../../scripts/content-edit/weapon-stats.tsv");
const ARMOUR_TABLE: &str = include_str!("../../../../scripts/content-edit/armor.tsv");

/// A table's rows (no comment lines) as cells, and the column `name`'s index.
fn table_rows<'a>(table: &'a str, name: &str) -> (usize, Vec<Vec<&'a str>>) {
    let mut lines = table.lines().filter(|line| !line.trim().is_empty() && !line.starts_with('#'));
    let head: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let column = head.iter().position(|c| *c == name).unwrap_or_else(|| panic!("{name}"));
    (column, lines.map(|line| line.split('\t').collect()).collect())
}

/// The test archive predates the armour bonuses on the starter boots.
/// Load each granted bonus together with the property its tooltip names.
/// Return the extra kinds to take from each item's live mask when loading a saved grant.
fn add_starter_rolls(rows: &mut Vec<ConfigValue>, files: &mut BTreeMap<String, Vec<u8>>) -> Vec<usize> {
    let mut kinds = Vec::new();
    let grant = super::new_account::NewAccount::parse(&files[super::new_account::PATH])
        .expect("the starter grant");
    let edits: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../scripts/content-edit/armour-bonuses-1.json"
    ))
    .expect("the armour bonus edits");
    let path = super::ui_properties::PATH;
    let mut params = ConfigValue::parse(&files[path]).expect("the static game parameters");
    let ConfigValue::Named(sections) = &mut params else {
        panic!("{path} is a named table")
    };
    let Some((_, ConfigValue::Indexed(properties))) =
        sections.iter_mut().find(|(name, _)| name == "ui_properties")
    else {
        panic!("{path} has ui_properties")
    };
    for edit in edits["append_entry"].as_array().expect("the new bonuses") {
        let row = &edit["value"];
        if edit["file"] == super::modifications::MODIFICATIONS_PATH
            && edit["list"] == "modifications"
            && grant.modifications.iter().any(|(_, id)| row["id"] == *id)
        {
            let config = binary_config_parser::BinaryConfig::parse_json(row);
            let kind = row["type_mask"].as_str().and_then(|mask| mask.find('1')).expect("a bonus kind");
            kinds.push(kind);
            rows.push(ConfigValue::parse(config.as_bytes()).expect("a starter bonus"));
            for prop in row["ui_desc"]["props_list"].as_array().expect("bonus properties") {
                let id = prop["prop_id"].as_i64().expect("property id");
                if properties.iter().any(|entry| entry.i32_at("prop_id").is_ok_and(|n| i64::from(n) == id)) {
                    continue;
                }
                let values = edits["add_entry"].as_array().expect("new properties").iter()
                    .find(|entry| entry["list"] == "ui_properties" && entry["values"]["prop_id"] == id)
                    .expect("the bonus's property");
                let config = binary_config_parser::BinaryConfig::parse_json(&values["values"]);
                properties.push(ConfigValue::parse(config.as_bytes()).expect("a bonus property"));
            }
        }
    }
    files.insert(path.to_owned(), params.to_bytes().expect("static game parameters"));
    kinds
}

/// The starter grant's armour bonuses and the live pay rolls ([`PAY_KINDS`]).
fn with_test_rolls(files: &mut BTreeMap<String, Vec<u8>>) {
    let (weight, rows) = table_rows(MODIFICATIONS_TABLE, "drop_weight");
    let weights: BTreeMap<i32, f32> = rows
        .iter()
        .map(|cells| (cells[0].parse().expect("an id"), cells[weight].parse().unwrap_or(0.0)))
        .collect();
    let path = super::modifications::MODIFICATIONS_PATH;
    let mut config = ConfigValue::parse(&files[path]).expect("the modifications parse");
    let ConfigValue::Named(sections) = &mut config else {
        panic!("{path} is a named table")
    };
    let Some((_, ConfigValue::Indexed(rows))) =
        sections.iter_mut().find(|(name, _)| name == "modifications")
    else {
        panic!("{path} has modifications")
    };
    let starter_kinds = add_starter_rolls(rows, files);
    for row in rows {
        let ConfigValue::Named(entries) = row else { panic!("a row") };
        let kind = entries
            .iter()
            .find_map(|(name, value)| (name == "type_mask").then(|| value.as_str()?.find('1')).flatten());
        if !kind.is_some_and(|kind| PAY_KINDS.contains(&kind)) {
            continue;
        }
        let id = entries.iter().find_map(|(name, value)| (name == "id").then(|| value.as_i32()).flatten());
        let weight = weights[&id.expect("an id")];
        for (name, value) in entries.iter_mut() {
            if name == "drop_weight" {
                *value = ConfigValue::Float(weight);
            }
        }
    }
    files.insert(path.to_owned(), config.to_bytes().expect("a config"));

    for (table, folder) in [(WEAPONS_TABLE, "weapons"), (ARMOUR_TABLE, "armour")] {
        let (column, rows) = table_rows(table, "mods");
        for cells in rows {
            let path = format!("gameplay/items/{folder}/{}.options", cells[0]);
            // A piece of a pack: not in the test data.
            let Some(bytes) = files.get(&path) else {
                continue;
            };
            let mut config = ConfigValue::parse(bytes).expect("an item's config");
            let ConfigValue::Named(sections) = &mut config else {
                panic!("{path} is a named table")
            };
            let Some((_, ConfigValue::Named(parameters))) =
                sections.iter_mut().find(|(name, _)| name == "parameters")
            else {
                panic!("{path} has parameters")
            };
            let Some((_, ConfigValue::String(mask))) = parameters
                .iter_mut()
                .find(|(name, _)| name == "available_modifications_mask")
            else {
                continue;
            };
            let mut bytes = mask.clone().into_bytes();
            let wanted = cells[column].as_bytes();
            for kind in PAY_KINDS.chain(starter_kinds.iter().copied()) {
                let at = kind - 1;
                let character = wanted.get(at).copied().unwrap_or(b'0');
                if at >= bytes.len() {
                    bytes.resize(at + 1, b'0');
                }
                bytes[at] = character;
            }
            *mask = String::from_utf8(bytes).expect("a mask");
            files.insert(path, config.to_bytes().expect("a config"));
        }
    }
}

/// `files` without the kinds the live data no longer has
/// ([`super::retired_rolls::REMOVED_KINDS`]), as the content patch makes
/// them (`no-reliability-1.json`, the masks of `armor.tsv` and
/// `weapon-stats.tsv`): no row of `modifications.options` of such a kind,
/// and no item config's `available_modifications_mask` takes one (its
/// character `kind - 1` is 0).
fn with_removed_kinds(files: &mut BTreeMap<String, Vec<u8>>) {
    use super::retired_rolls::REMOVED_KINDS;
    let path = super::modifications::MODIFICATIONS_PATH;
    let mut config = ConfigValue::parse(&files[path]).expect("the modifications parse");
    let ConfigValue::Named(sections) = &mut config else {
        panic!("{path} is a named table")
    };
    let Some((_, ConfigValue::Indexed(rows))) =
        sections.iter_mut().find(|(name, _)| name == "modifications")
    else {
        panic!("{path} has modifications")
    };
    rows.retain(|row| {
        let id = row.get("id").and_then(ConfigValue::as_i32).expect("an id");
        !REMOVED_KINDS
            .iter()
            .any(|(_, ids)| u32::try_from(id).is_ok_and(|id| ids.contains(&id)))
    });
    files.insert(path.to_owned(), config.to_bytes().expect("a config"));

    let items: Vec<String> = files
        .keys()
        .filter(|path| path.starts_with("gameplay/items/") && path.ends_with(".options"))
        .cloned()
        .collect();
    for path in items {
        let Ok(mut config) = ConfigValue::parse(&files[&path]) else {
            continue;
        };
        let ConfigValue::Named(sections) = &mut config else {
            continue;
        };
        let Some((_, ConfigValue::Named(parameters))) =
            sections.iter_mut().find(|(name, _)| name == "parameters")
        else {
            continue;
        };
        let Some((_, ConfigValue::String(mask))) = parameters
            .iter_mut()
            .find(|(name, _)| name == "available_modifications_mask")
        else {
            continue;
        };
        let mut bytes = mask.clone().into_bytes();
        for &(kind, _) in REMOVED_KINDS {
            if let Some(character) = bytes.get_mut(usize::from(kind) - 1) {
                *character = b'0';
            }
        }
        let cleared = String::from_utf8(bytes).expect("a mask");
        if cleared != *mask {
            *mask = cleared;
            files.insert(path, config.to_bytes().expect("a config"));
        }
    }
}

/// How many faces [`with_faces`] gives the test data.
pub const TEST_FACES: usize = 3;

/// `files` with `parameters.pocket_units` where [`THROWABLES_TABLE`] has
/// one: a float in the config of the row's name (`<name>.options` under
/// `gameplay/items/`), as `content_edit.py` adds a key of an `add` column.
fn with_pocket_units(files: &mut BTreeMap<String, Vec<u8>>) {
    let mut lines = THROWABLES_TABLE
        .lines()
        .filter(|line| !line.trim().is_empty());
    let head: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let column = head
        .iter()
        .position(|c| *c == "pocket_units")
        .expect("pocket_units");
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let Some(units) = cells.get(column).filter(|cell| !cell.is_empty()) else {
            continue;
        };
        let file = format!("/{}.options", cells[0]);
        let path = files
            .keys()
            .find(|path| path.starts_with("gameplay/items/") && path.ends_with(&file))
            .expect("the row's config")
            .clone();
        let mut config = ConfigValue::parse(&files[&path]).expect("the config parses");
        let ConfigValue::Named(sections) = &mut config else {
            panic!("{path} is a named table")
        };
        let Some((_, ConfigValue::Named(parameters))) =
            sections.iter_mut().find(|(name, _)| name == "parameters")
        else {
            panic!("{path} has parameters")
        };
        let value = ConfigValue::Float(units.parse().expect("a number"));
        parameters.push(("pocket_units".into(), value));
        files.insert(path, config.to_bytes().expect("a config"));
    }
}

/// `files` with srp's own configs ([`SRP_TABLES`], [`SHOP_TABLE`], [`TEST_SETS`]) and the
/// dictionary's entries as [`ITEMS_TABLE`] has them, for the items the
/// dictionary has, less those no longer in the game (`retired-items-1.json`).
fn with_srp_tables(files: &mut BTreeMap<String, Vec<u8>>) {
    for (path, table) in SRP_TABLES {
        // The small 0.26g archive predates all three coloured medkits.
        let stock;
        let table = if *path == super::lobby::rooms::RULES_PATH {
            // TEST_SETS predate the ported backpacks and the camouflage atlas.
            stock = table.lines().filter(|row| !row.starts_with("faction_wars/uniforms/")
                && !row.starts_with("faction_wars/camouflages/"))
                .collect::<Vec<_>>().join("\n").replace("military_medkit", "medkit")
                .replace("science_medkit", "medkit").replace("blackmarket_medkit", "medkit");
            &stock
        } else {
            *table
        };
        files.insert((*path).to_owned(), key_value_config(table));
    }
    files.insert(super::armour_sets::PATH.to_owned(), key_value_config(TEST_SETS));
    let mut lines = ITEMS_TABLE
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'));
    let head: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let column = |name| head.iter().position(|c| *c == name).expect(name);
    let cost = column("base_cost");
    let rows: BTreeMap<i32, Vec<&str>> = lines
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            (cells[0].parse().expect("a dict id"), cells)
        })
        .collect();
    let path = super::dictionary::PATH;
    let mut dictionary = ConfigValue::parse(&files[path]).expect("the dictionary parses");
    let ConfigValue::Named(sections) = &mut dictionary else {
        panic!("the dictionary is a named table")
    };
    // As the content takes them out (retired-items-1.json, -2.json): their entries and their pairs.
    let retired = |id: i32| u16::try_from(id).is_ok_and(super::retired_items::is_retired);
    let names_retired = |pair: &ConfigValue| {
        ["first_item", "second_item"].iter().any(|key| pair.get(key).and_then(ConfigValue::as_i32).is_some_and(retired))
    };
    for (name, section) in sections.iter_mut() {
        if let (true, ConfigValue::Named(pairs)) = (name == "items_compatibility", section) {
            pairs.retain(|(_, pair)| !names_retired(pair));
        }
    }
    let Some((_, ConfigValue::Indexed(entries))) =
        sections.iter_mut().find(|(name, _)| name == "items_dict")
    else {
        panic!("the dictionary has items_dict")
    };
    let id = |entry: &ConfigValue| entry.get("dict_id").and_then(ConfigValue::as_i32);
    entries.retain(|entry| !id(entry).is_some_and(retired));
    let names: Vec<String> = entries
        .iter()
        .filter_map(|entry| entry.get("name").and_then(ConfigValue::as_str).map(str::to_owned))
        .collect();
    for entry in entries {
        let (Some(row), ConfigValue::Named(keys)) = (id(entry).and_then(|id| rows.get(&id)), entry) else {
            continue;
        };
        for (_, value) in keys.iter_mut().filter(|(key, _)| key == "base_cost") {
            *value = ConfigValue::Integer(row[cost].parse().expect("a price"));
        }
    }
    files.insert(path.to_owned(), dictionary.to_bytes().expect("a config"));
    let shop: String = SHOP_TABLE
        .lines()
        .filter(|line| {
            line.split_once('/')
                .is_none_or(|(item, _)| names.iter().any(|n| n == item))
        })
        .map(|line| format!("{line}\n"))
        .collect();
    files.insert(super::prices::SHOP_PATH.to_owned(), key_value_config(&shop));
}

/// A key/value table's config, as `content_edit.py`'s `new_config` makes it:
/// in a key, `/` goes into a named table and `[i]` to an item of an indexed
/// one; a cell is a whole number, a number with a point, true/false or a text.
pub(super) fn key_value_config(table: &str) -> Vec<u8> {
    enum Node {
        Leaf(ConfigValue),
        Table(Vec<(String, Node)>),
    }
    fn into_value(node: Node) -> ConfigValue {
        match node {
            Node::Leaf(value) => value,
            Node::Table(entries) if entries.iter().all(|(step, _)| step.starts_with('[')) => {
                ConfigValue::Indexed(
                    entries
                        .into_iter()
                        .map(|(_, node)| into_value(node))
                        .collect(),
                )
            }
            Node::Table(entries) => ConfigValue::Named(
                entries
                    .into_iter()
                    .map(|(step, node)| (step, into_value(node)))
                    .collect(),
            ),
        }
    }
    let mut root = Vec::new();
    let rows = table
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'));
    for row in rows.skip(1) {
        let (key, cell) = row
            .split_once('\t')
            .expect("a key/value table's row: key, value");
        let value = match cell {
            "true" | "false" => ConfigValue::Boolean(cell == "true"),
            _ => cell.parse().map(ConfigValue::Integer).unwrap_or_else(|_| {
                cell.parse()
                    .map_or_else(|_| ConfigValue::String(cell.to_owned()), ConfigValue::Float)
            }),
        };
        // `pvb/sizes[0]`: pvb, sizes, [0]
        let steps: Vec<String> = key
            .split('/')
            .flat_map(|part| {
                let (name, items) = part.split_once('[').unwrap_or((part, ""));
                let items = items
                    .split('[')
                    .filter(|i| !i.is_empty())
                    .map(|i| format!("[{i}"));
                std::iter::once(name.to_owned())
                    .filter(|n| !n.is_empty())
                    .chain(items)
            })
            .collect();
        let (last, path) = steps.split_last().expect("a key");
        let mut table = &mut root;
        for step in path {
            let at = match table.iter().position(|(name, _)| name == step) {
                Some(at) => at,
                None => {
                    table.push((step.clone(), Node::Table(Vec::new())));
                    table.len() - 1
                }
            };
            let Node::Table(inner) = &mut table[at].1 else {
                panic!("{key}: under a value")
            };
            table = inner;
        }
        table.push((last.clone(), Node::Leaf(value)));
    }
    into_value(Node::Table(root)).to_bytes().expect("a config")
}

static SHARED: OnceLock<GameData> = OnceLock::new();

/// The game's files of this process: those [`init`] read, else those of
/// the test archive.
pub fn shared() -> &'static GameData {
    SHARED.get_or_init(GameData::test_archive)
}

/// The file at `path` of [`shared`]. Panics without it: [`init`] checks
/// every file the tables read first.
pub fn file(path: &str) -> &'static [u8] {
    shared()
        .file(path)
        .unwrap_or_else(|| panic!("{}: no {path}", shared().origin))
}

/// The game's files `srp` runs with: the file `SRP_GAME_DATA` names.
pub fn from_env() -> Result<GameData, GameDataError> {
    let data = std::env::var_os(GAME_DATA_ENV)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            error(format!(
                "{GAME_DATA_ENV} is unset: it names the server's game data, the files srp reads \
                 of resources.db and the patches the players' game mounts \
                 (server-game-data.db, in the download folder); {HOW_TO_MAKE}"
            ))
        })?;
    GameData::open(&data)
}

/// Reads the game's files ([`from_env`]), makes them this process's, and
/// derives every table from them and checks it ([`super::tables::check`]),
/// and that no item has an id of one no longer in the game
/// ([`super::retired_items::check`]).
/// `srp` calls it before anything else: whatever is wrong stops it here.
/// The files are the process's before the check, so that a table one
/// parser takes from another ([`super::item_params::all`] and the like) is
/// built from them and no other.
pub fn init() -> Result<&'static GameData, GameDataError> {
    init_with(from_env()?)
}

/// [`init`] with the server's game data in the file `data`, not
/// `SRP_GAME_DATA`: what `srp-check-game-data` runs on data a release
/// builds, so that data `srp` would refuse is refused before it ships.
pub fn init_from(data: &Path) -> Result<&'static GameData, GameDataError> {
    init_with(GameData::open(data)?)
}

fn init_with(data: GameData) -> Result<&'static GameData, GameDataError> {
    if SHARED.set(data).is_err() {
        return Err(error(
            "a table was used before the game's files were read; srp reads them first",
        ));
    }
    let data = shared();
    super::tables::check(data)?;
    super::new_account::check_data(data)?;
    super::retired_items::check(super::dictionary::Dictionary::shared())?;
    super::retired_rolls::check(data)?;
    super::keeper::check(data)?;
    super::racket::check(data)?;
    super::cowboy::check(data)?;
    super::roulette::check(data)?;
    super::faction_wars::check(data)?;
    super::pistols::check(data)?;
    super::arms_race::check(data)?;
    super::weapons::check(data)?;
    super::sounds::check(data)?;
    super::animation_registry::check(data)?;
    log::info!(
        "game data: {} ({} game files, {} projects; made of {}; {} patch(es) offered at \
         /patches)",
        data.origin,
        data.len(),
        data.projects.len(),
        data.made_of(),
        data.provenance.patches.len()
    );
    // The modules table and its scope pairs, in the log at start.
    super::weapon_modules::Modules::shared();
    super::scopes::log_shared();
    Ok(data)
}

/// What a table is derived from: the game's files by path. The server's
/// game data ([`GameData`]), or the files of a build before any is made
/// ([`LaidFiles`]).
pub trait GameFiles {
    fn file(&self, path: &str) -> Option<&[u8]>;
    /// Whether the players' game has the project (`level_01/day_2`).
    fn has_project(&self, project: &str) -> bool;
}

impl GameFiles for GameData {
    fn file(&self, path: &str) -> Option<&[u8]> {
        GameData::file(self, path)
    }

    fn has_project(&self, project: &str) -> bool {
        GameData::has_project(self, project)
    }
}

/// The `gameplay/` files, the localizations, the walls' materials and the sounds' options as the players' game sees them
/// through archives laid over one another (`resources.db`, then its patches in
/// ascending n), and last the files of a folder (`<folder>/gameplay/...`,
/// `<folder>/localization/...`, `<folder>/game_materials/...`, `<folder>/sounds/...`: what a content build makes before it packs them), and
/// the names of the projects (`<folder>/projects/<project>/client_project`, empty there: the build's own). What the
/// lobby's tables are derived from when the lobby is built ([`super::modifications::lobby_rolls`]); no
/// server data, so no provenance.
pub struct LaidFiles {
    files: BTreeMap<String, Vec<u8>>,
    projects: std::collections::BTreeSet<String>,
}

impl LaidFiles {
    /// `archives` the game mounts, in order, then `folder`'s files.
    pub fn read(archives: &[PathBuf], folder: Option<&Path>) -> Result<Self, GameDataError> {
        let mut opened = Vec::new();
        let mut names = Vec::new();
        for path in archives {
            let file = std::fs::File::open(path)
                .map_err(|cause| error(format!("{}: {cause}", path.display())))?;
            opened.push(
                Archive::new(file).map_err(|cause| error(format!("{}: {cause}", path.display())))?,
            );
            names.push(path.display().to_string());
        }
        let mut overlay =
            Overlay::new(opened, &names).map_err(|cause| error(cause.to_string()))?;
        // the sounds' options: how far a weapon's shot is heard (`super::sounds::lobby_shot_reach`)
        let sounds = SOUND_OPTIONS.iter().flat_map(|&(folder, kind)| {
            overlay.files_under(folder).filter(move |(path, _, _)| path.ends_with(kind))
        });
        let paths: Vec<String> = overlay
            .files_under(GAMEPLAY)
            .chain(sounds)
            .map(|(path, _, _)| path.to_owned())
            .collect();
        let mut files = BTreeMap::new();
        for path in paths {
            let bytes = overlay
                .read(&path)
                .map_err(|cause| error(format!("{path}: {cause}")))?
                .ok_or_else(|| error(format!("{path}: not read")))?;
            files.insert(path, bytes);
        }
        // the shown names (an armour set's name is a text: `super::armour_sets`) and the walls'
        // materials (`super::damage::lobby_pierce`)
        for path in LOCALIZATIONS.into_iter().chain([super::damage::GAME_MATERIALS]) {
            if let Some(bytes) = overlay
                .read(path)
                .map_err(|cause| error(format!("{path}: {cause}")))?
            {
                files.insert(path.to_owned(), bytes);
            }
        }
        if let Some(folder) = folder {
            add_folder(&mut files, folder, &folder.join(GAMEPLAY.trim_end_matches('/')))?;
            add_folder(&mut files, folder, &folder.join("localization"))?;
            add_folder(&mut files, folder, &folder.join("game_materials"))?;
            add_folder(&mut files, folder, &folder.join("sounds"))?;
            add_folder(&mut files, folder, &folder.join(PROJECTS.trim_end_matches('/')))?;
        }
        let project_of = |path: &str| path.strip_prefix(PROJECTS)?.strip_suffix(PROJECT_MARKER).map(str::to_owned);
        let mut projects: std::collections::BTreeSet<String> =
            overlay.files_under(PROJECTS).filter_map(|(path, _, _)| project_of(path)).collect();
        let built: Vec<String> = files.keys().filter(|path| path.starts_with(PROJECTS)).cloned().collect();
        for path in built {
            files.remove(&path);
            projects.extend(project_of(&path));
        }
        Ok(Self { files, projects })
    }
}

/// Every file under `at` into `files`, by its path from `root`.
fn add_folder(
    files: &mut BTreeMap<String, Vec<u8>>,
    root: &Path,
    at: &Path,
) -> Result<(), GameDataError> {
    let Ok(entries) = std::fs::read_dir(at) else {
        return Ok(());
    };
    for entry in entries {
        let path = entry
            .map_err(|cause| error(format!("{}: {cause}", at.display())))?
            .path();
        if path.is_dir() {
            add_folder(files, root, &path)?;
        } else {
            let bytes = std::fs::read(&path)
                .map_err(|cause| error(format!("{}: {cause}", path.display())))?;
            let name = path
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| error(format!("{}: not a path of the archive", path.display())))?;
            files.insert(name.replace('\\', "/"), bytes);
        }
    }
    Ok(())
}

impl GameFiles for LaidFiles {
    fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }

    fn has_project(&self, project: &str) -> bool {
        self.projects.contains(project)
    }
}

/// A config of the game's files, parsed.
pub fn config<F: GameFiles + ?Sized>(
    data: &F,
    path: &str,
) -> Result<Option<ConfigValue>, GameDataError> {
    data.file(path)
        .map(|bytes| {
            ConfigValue::parse(bytes).map_err(|cause| error(format!("{path}: {}", cause.0)))
        })
        .transpose()
}

#[cfg(test)]
mod tests;
