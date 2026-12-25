// SPDX-License-Identifier: GPL-3.0-or-later
//! The server's game data: the files `srp` reads of the archive the players'
//! game mounts, `resources.db` with its patches over it, in an archive of
//! their own ([`crate::write`]) that names what it was made of.
//!
//! [`build`] lays the patches over `resources.db` in the game's order
//! ([`crate::overlay`]): by their number n, `resources.db.patch_<n>`, the
//! lowest first. It takes the files the server reads ([`is_read`]): every
//! file under `gameplay/`, the game's texts in the languages of srp's web
//! page ([`LOCALIZATIONS`]), how loud a sound is at a distance
//! ([`SOUND_OPTIONS`], [`SOUND_MATERIALS`]: the options of every sound, not
//! their recordings), and each project's `client_project` cut to its
//! `server_objects` and the objects a world saves ([`objects_of`]): srp
//! reads a map's respawn points and battery containers there, and checks a
//! world's game objects against the others; the rest of a project, its
//! world (0.6 to 1.2 MB each, 60 MB for 0.26g's 73), is the client's. Each
//! file is read from the archive whose file is seen, and checked against
//! that archive's table: its size, and the table's CRC-32 of its bytes
//! ([`crate::crc32`]).
//!
//! [`PROVENANCE`] names what it was made of ([`Provenance`]): `resources.db`
//! (its file name, size and sha256) and every patch (its file name, size,
//! sha256 and the URLs the players download it from, in the order they try
//! them: the patches server, and mirrors). The server tells the players'
//! updater which patches to fetch from it ([`Provenance::offered`]): it can
//! only offer the patches it runs on. It may name the game's archive too
//! ([`GameArchive`]): not made of, and not read, but pinned with the
//! release, which the server offers at `GET /game`. The same inputs give the
//! same bytes.
//!
//! [`CLIP_LENGTHS`] holds the length in frames of every animation clip the
//! archives seen together have ([`ClipLengths`], [`crate::clips`]): the clips
//! are the client's, but a few lengths say how long the game's actions last
//! (a reload from empty against a reload with a round left), which the
//! server cannot know without them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::checked::{CHECKED, Checked};
use crate::overlay::Overlay;
use crate::{Archive, Error, crc32};

/// The files of `gameplay/` are read whole.
pub const GAMEPLAY: &str = "gameplay/";
/// The options of the game's sounds, read whole, by folder and file kind: the
/// distance curves (`spl`), the composite sounds' layers, the collections and
/// each recording's options (its curve's name): how far the others hear a
/// step or a shot (`survarium::v026g::sounds`).
pub const SOUND_OPTIONS: [(&str, &str); 4] = [
    ("sounds/spl/", ".spl"),
    ("sounds/composite/", ".composite_sound"),
    ("sounds/collections/", ".sound_collection"),
    ("sounds/single/", ".raw_options"),
];
/// The materials and their pairs, read whole: which sound a foot plays on a
/// ground.
pub const SOUND_MATERIALS: [&str; 2] = ["game_materials/game.materials", "game_materials/material.pairs"];
/// A project is there when `projects/<project>/client_project` is; the
/// data keeps its `server_objects` and its world's objects ([`objects_of`]).
pub const PROJECTS: &str = "projects/";
pub const PROJECT_MARKER: &str = "/client_project";
/// The table of a project the data keeps.
pub const SERVER_OBJECTS: &str = "server_objects";
/// The list of a project's client objects, of which the data keeps those a
/// world saves ([`WORLD_OBJECTS`]).
pub const CLIENT_OBJECTS: &str = "client_objects";
/// The `game_object_type`s of the client objects a world saves in its game
/// objects (`simple_game_project::insert` 0x285750; effect zones save
/// nothing): srp reads a world's game objects with them.
pub const WORLD_OBJECTS: [&str; 3] = ["damage_zone", "resupply_zone", "generic_anomaly_core"];
/// The other `game_object_type`s of the players' projects (stock 0.26g and
/// every live patch, 116 projects, 2026-11-07): these save nothing in a
/// world's game objects. Every upload of 118 live recordings of rev 50 (over
/// 50,000 worlds of 40 maps, every type here but `lpv_occluder` and `track`
/// on them) reads exactly with [`WORLD_OBJECTS`] alone; `track` is the lobby
/// scene's camera, `lpv_occluder` lighting (LIKELY, by its name). A type of
/// neither list stops the data ([`objects_of`]): whether the game saves it
/// is not known, and if it does, srp would refuse every world of the map.
pub const UNSAVED_OBJECTS: [&str; 17] = [
    "ambient_light",
    "artefact_container",
    "collision_geometry",
    "decal",
    "effect_zone",
    "environment",
    "environment_probe",
    "light",
    "lpv_occluder",
    "object_sound",
    "particle",
    "skeleton_visual",
    "track",
    "vegetation",
    "victory_items_spawn_box",
    "volume_fog",
    "wire_set",
];
/// The game's texts in the languages of srp's web page, which are the
/// game's own twelve (its names of the maps, modes and items), read whole;
/// in the order of the game's language list (`localization_026g.py`
/// `LANGUAGES`). Data made before a language was listed has no file of it:
/// its texts are then the English ones.
pub const LOCALIZATIONS: [&str; 12] = [
    "localization/english/localization",
    "localization/ukrainian/localization",
    "localization/russian/localization",
    "localization/german/localization",
    "localization/polish/localization",
    "localization/serbian/localization",
    "localization/czech/localization",
    "localization/hungarian/localization",
    "localization/finnish/localization",
    "localization/belarusian/localization",
    "localization/croatian/localization",
    "localization/portuguese/localization",
];
/// What the data was made of ([`Provenance`]).
pub const PROVENANCE: &str = "srp/provenance";
/// The length of every animation clip ([`ClipLengths`]). A file added to
/// data 3 (and kept in data 4): data made without it has no lengths.
pub const CLIP_LENGTHS: &str = "srp/clip_lengths";
/// The first line of [`PROVENANCE`]. Data 4 keeps each project's
/// `server_objects` and its [`WORLD_OBJECTS`], and the [`LOCALIZATIONS`];
/// data 3 had the server objects alone, data 2 the projects empty: both are
/// refused by name.
pub const FORMAT: &str = "skhid server game data 4";

/// The game's archive, in its game folder.
pub const RESOURCES_DB: &str = "resources.db";
/// What the game's patch `n` is called: `resources.db.patch_<n>`.
pub const PATCH_PREFIX: &str = "resources.db.patch_";
/// The patches' numbers the game looks for: 1 to this.
pub const LAST_PATCH: u32 = 255;

/// Whether the server reads `path` of the players' archive.
pub fn is_read(path: &str) -> bool {
    path.starts_with(GAMEPLAY)
        || LOCALIZATIONS.contains(&path)
        || SOUND_MATERIALS.contains(&path)
        || SOUND_OPTIONS
            .iter()
            .any(|(folder, kind)| path.starts_with(folder) && path.ends_with(kind))
        || (path.starts_with(PROJECTS) && path.ends_with(PROJECT_MARKER))
}

/// The `client_project` `bytes`, a binary config, cut to its
/// `server_objects` as they are (its respawn points, battery containers,
/// spawners and stations), its `client_objects` of the
/// [`WORLD_OBJECTS`] types, each as it is, in their order, and its parts
/// ([`part::PARTS`]): a config of those tables, or of what the project has of them (`lobby_scene/day` has
/// neither). A project that is not a config is refused: the game could not
/// load it either.
pub fn objects_of(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use binary_config_parser::part;
    use binary_config_parser::tree::ConfigValue;
    let project = ConfigValue::parse(bytes).map_err(|cause| cause.to_string())?;
    if !matches!(project, ConfigValue::Named(_)) {
        return Err("not a binary config of named values".into());
    }
    let mut objects = project.get(CLIENT_OBJECTS).map(ConfigValue::children).unwrap_or_default();
    // What a part adds is in its matches' worlds as the project's own.
    let parts = project.get(part::PARTS).map(ConfigValue::children).unwrap_or_default();
    for added in parts.iter().filter_map(|part| part.get("add")?.get(CLIENT_OBJECTS)) {
        objects.extend(added.children());
    }
    for object in &objects {
        match object.get("game_object_type").and_then(ConfigValue::as_str) {
            Some(kind) if WORLD_OBJECTS.contains(&kind) || UNSAVED_OBJECTS.contains(&kind) => {}
            kind => {
                return Err(format!(
                    "a client object of type {kind:?}, which srp does not know: whether a world \
                     saves it in its game objects is not known (resources_db::server::\
                     WORLD_OBJECTS, UNSAVED_OBJECTS)"
                ));
            }
        }
    }
    let saved = |object: &&ConfigValue| {
        object
            .get("game_object_type")
            .and_then(ConfigValue::as_str)
            .is_some_and(|kind| WORLD_OBJECTS.contains(&kind))
    };
    let kept = project
        .entries()
        .iter()
        .filter_map(|(name, value)| match name.as_str() {
            SERVER_OBJECTS => Some((name.clone(), value.clone())),
            CLIENT_OBJECTS => Some((
                name.clone(),
                ConfigValue::Indexed(value.children().into_iter().filter(saved).cloned().collect()),
            )),
            // Whole: a part is small, and composing it here would give its matches' map alone.
            part::PARTS => Some((name.clone(), value.clone())),
            _ => None,
        })
        .collect();
    ConfigValue::Named(kept)
        .to_bytes()
        .map_err(|cause| cause.to_string())
}

fn content(what: impl Into<String>) -> Error {
    Error::Content(what.into())
}

/// The number of the game's patch called `name`, `resources.db.patch_<n>`
/// with n from 1 to 255 written as the game writes it (`%u`: no sign, no
/// leading zero); `None` for any other name, which the game does not mount.
pub fn patch_number(name: &str) -> Option<u32> {
    let digits = name.strip_prefix(PATCH_PREFIX)?;
    let n: u32 = digits.parse().ok()?;
    (n.to_string() == digits && (1..=LAST_PATCH).contains(&n)).then_some(n)
}

/// What a base's file is called before its revision: a base is one archive
/// of what `resources.db` and the patches up to that revision showed
/// (`release/build-base`), which players' games mount as their
/// `resources.db`. Server data made of one names it by this name.
pub const BASE_PREFIX: &str = "resources.db.base_";

/// The revision of the base called `name` (`resources.db.base_<n>`, n as a
/// patch's); `None` for any other name: the game's own `resources.db`.
pub fn base_revision(name: &str) -> Option<u32> {
    let digits = name.strip_prefix(BASE_PREFIX)?;
    let n: u32 = digits.parse().ok()?;
    (n.to_string() == digits && (1..=LAST_PATCH).contains(&n)).then_some(n)
}

/// The archives the game in the folder `game` (the one with
/// `resources.db`) mounts, in its order: `resources.db`, and every
/// `resources.db.patch_<n>` there from n = 1 to 255, a missing number
/// skipped. A file of another name is not mounted, nor is it here.
pub fn archives_in(game: &Path) -> Result<(PathBuf, Vec<PathBuf>), Error> {
    let db = game.join(RESOURCES_DB);
    if !db.is_file() {
        return Err(content(format!("{}: no such file", db.display())));
    }
    let patches = (1..=LAST_PATCH)
        .map(|n| game.join(format!("{PATCH_PREFIX}{n}")))
        .filter(|patch| patch.is_file())
        .collect();
    Ok((db, patches))
}

/// The longest URL of a patch the players' updater takes.
pub const MAX_URL: usize = 1024;
/// The most URLs a patch may have: the players' updater takes up to this
/// many (client/updater/logic/src/patches.rs, `MAX_URLS`).
pub const MAX_URLS: usize = 8;

/// Whether the players' updater takes `url` as a patch's address: exactly
/// the URLs its `url::patch` takes (client/updater/logic/src/url.rs), rule
/// for rule, so that a URL it would refuse, and with it PLAY, is refused
/// here when the server's data is built. Both are tested with
/// client/updater/logic/tests/data/patch_urls.txt: change the two and that
/// file together.
///
/// At most [`MAX_URL`] bytes of printable ASCII (no space, no control
/// byte), without `"`, `\` or `#` (no fragment; and it is one word of
/// [`PROVENANCE`] and a JSON string without escapes); `http://` or
/// `https://`, lowercase; a host: a name or a bare IPv4 address, of
/// letters, digits, `.` and `-`, neither first nor last, up to 253 (so no
/// credentials and no `[IPv6]`); an optional port, 1 to 65535 in up to 5
/// digits; and a path of `/` and at least one more byte.
pub fn is_url(url: &str) -> bool {
    if url.len() > MAX_URL
        || !url
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\' | b'#'))
    {
        return false;
    }
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    let Some((authority, path)) = rest.find('/').map(|at| rest.split_at(at)) else {
        return false;
    };
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if is_port(port) => host,
        Some(_) => return false,
        None => authority,
    };
    path.len() >= 2 && is_host(host)
}

/// A port of a URL [`is_url`] takes: 1 to 65535, up to 5 digits.
fn is_port(port: &str) -> bool {
    (1..=5).contains(&port.len())
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port
            .parse::<u32>()
            .is_ok_and(|port| (1..=65535).contains(&port))
}

/// A host of a URL [`is_url`] takes: a name or a bare IPv4 address.
fn is_host(host: &str) -> bool {
    (1..=253).contains(&host.len())
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
}

/// Whether the players' updater takes `urls` as a patch's addresses: 1 to
/// [`MAX_URLS`] of them, each one it takes ([`is_url`]), none twice.
/// `Err` says what is wrong.
pub fn check_urls(urls: &[String]) -> Result<(), String> {
    if urls.is_empty() {
        return Err("no URL".into());
    }
    if urls.len() > MAX_URLS {
        return Err(format!(
            "{} URLs; the players' updater takes at most {MAX_URLS}",
            urls.len()
        ));
    }
    if let Some(url) = urls.iter().find(|url| !is_url(url)) {
        return Err(format!(
            "{url:?} is not a URL the players' updater takes for a patch (http:// or https://, \
             a host name or a bare IPv4 address, an optional port, a path; no credentials, no #, \
             no spaces, quotes or backslashes; printable ASCII, at most {MAX_URL} bytes)"
        ));
    }
    if let Some((at, url)) = urls
        .iter()
        .enumerate()
        .find(|(at, url)| urls[..*at].contains(url))
    {
        return Err(format!(
            "{url} is given twice (URL {} of {})",
            at + 1,
            urls.len()
        ));
    }
    Ok(())
}

/// The URL of the file `name` in the folder `base` of the patches server:
/// `base`, a `/` unless it ends with one, and `name`.
pub fn url_in(base: &str, name: &str) -> String {
    if base.ends_with('/') {
        format!("{base}{name}")
    } else {
        format!("{base}/{name}")
    }
}

/// A file the data was made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    /// Its file name.
    pub name: String,
    pub size: u64,
    /// The sha256 of the whole file, lowercase hex.
    pub sha256: String,
}

impl Input {
    /// The file at `path`: its name, its size and its sha256, read through
    /// once.
    pub fn of(path: &Path) -> Result<Self, Error> {
        let name = Self::name_of(path)?;
        let at = |cause: std::io::Error| content(format!("{}: {cause}", path.display()));
        let mut file = File::open(path).map_err(at)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 1 << 20];
        let mut size = 0;
        loop {
            let read = file.read(&mut buffer).map_err(at)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            size += read as u64;
        }
        let sha256 = hex(&hasher.finalize());
        Ok(Self { name, size, sha256 })
    }

    /// [`Self::of`], the file not read when `known` gives its sum for the
    /// size the file has.
    fn knowing(path: &Path, known: &KnownSums<'_>) -> Result<Self, Error> {
        match known(path) {
            Some(sum) if std::fs::metadata(path).is_ok_and(|file| file.len() == sum.size) => Ok(Self {
                name: Self::name_of(path)?,
                size: sum.size,
                sha256: hex(&sum.sha256),
            }),
            _ => Self::of(path),
        }
    }

    fn name_of(path: &Path) -> Result<String, Error> {
        path.file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty() && !name.chars().any(char::is_whitespace))
            .map(str::to_owned)
            .ok_or_else(|| {
                content(format!(
                    "{}: a file name of UTF-8 without spaces is needed",
                    path.display()
                ))
            })
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The size and sha256 of a whole archive, known without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownSum {
    pub size: u64,
    pub sha256: [u8; 32],
}

/// What is known of the archive at a path as it is now ([`build_knowing`]):
/// none, and it is read through to hash it.
pub type KnownSums<'a> = dyn Fn(&Path) -> Option<KnownSum> + 'a;

/// The game's archive, from which the players' updater installs the
/// original game (`client/updater/README.md`, "Mirrors"): its file name,
/// size and sha256, pinned with the release (`release/game.tsv`), and the
/// URLs it is downloaded from, in their order. The data is not made of it:
/// it is named so that the server offers it (`GET /game`) as it offers the
/// patches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameArchive {
    pub input: Input,
    /// 1 to [`MAX_URLS`], each one the updater takes ([`check_urls`]).
    pub urls: Vec<String>,
}

impl GameArchive {
    /// A row of the release's list as one argument: `<name> <sha256>
    /// <size> <url> [<url>...]`, one space apart. The name is of letters,
    /// digits, `.`, `_` and `-`, and not one the game mounts.
    pub fn parse_row(row: &str) -> Result<Self, String> {
        let words: Vec<&str> = row.split(' ').collect();
        let [name, sha256, size, urls @ ..] = &words[..] else {
            return Err(format!("{row:?} is not <name> <sha256> <size> <url>..."));
        };
        let urls: Vec<String> = urls.iter().map(|url| (*url).to_owned()).collect();
        let archive = Self::of(name, size, sha256, urls)?;
        Ok(archive)
    }

    fn of(name: &str, size: &str, sha256: &str, urls: Vec<String>) -> Result<Self, String> {
        if name.is_empty()
            || name == RESOURCES_DB
            || name.starts_with(PATCH_PREFIX)
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(format!(
                "{name:?}: the game's archive is named of letters, digits, . _ -, and not as an \
                 archive the game mounts"
            ));
        }
        let size = size_of(size)
            .filter(|&size| size > 0)
            .ok_or_else(|| format!("{name}: {size:?} is not a size"))?;
        if !is_sha256(sha256) {
            return Err(format!(
                "{name}: {sha256:?} is not a sha256 (64 lowercase hex)"
            ));
        }
        check_urls(&urls).map_err(|why| format!("{name}: {why}"))?;
        Ok(Self {
            input: Input {
                name: name.to_owned(),
                size,
                sha256: sha256.to_owned(),
            },
            urls,
        })
    }
}

/// A patch the data was made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// Its n, of its name `resources.db.patch_<n>`.
    pub number: u32,
    pub input: Input,
    /// Where the players' updater downloads it: 1 to [`MAX_URLS`] URLs,
    /// tried in this order.
    pub urls: Vec<String>,
}

impl Patch {
    /// What the server calls it to the players' updater: `patch_<n>`.
    pub fn key(&self) -> String {
        format!("patch_{}", self.number)
    }
}

/// What server game data was made of: `resources.db`, and the patches over
/// it in the game's order (ascending n); and the game's archive the release
/// pins, when it names one.
///
/// As text ([`PROVENANCE`]), the [`FORMAT`] line, a line for `resources.db`,
/// one for the game's archive when there is one, and a line for each patch,
/// fields by one space, the URLs last (a URL has no space):
///
/// ```text
/// skhid server game data 3
/// db resources.db 6285533906 <sha256>
/// game survarium-026g.7z 2906544103 <sha256> http://203.0.113.5/survarium-026g.7z https://mirror.example/g
/// patch resources.db.patch_14 43691157 <sha256> http://203.0.113.5/resources.db.patch_14
/// patch resources.db.patch_15 1048576 <sha256> http://203.0.113.5/resources.db.patch_15 https://mirror.example/p15
/// ```
///
/// A patch of one URL is written as before mirrors were (the data of a
/// patch with one URL is the same bytes); an srp before them refuses a
/// line of more (loudly: "a wrong line"), as an srp before the game's line
/// refuses that line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub db: Input,
    pub game: Option<GameArchive>,
    pub patches: Vec<Patch>,
}

/// A size as [`Provenance::text`] writes it: decimal digits, no sign, no
/// leading zero.
fn size_of(text: &str) -> Option<u64> {
    let size: u64 = text.parse().ok()?;
    (size.to_string() == text).then_some(size)
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl Provenance {
    pub fn text(&self) -> String {
        let db = &self.db;
        let mut text = format!("{FORMAT}\ndb {} {} {}\n", db.name, db.size, db.sha256);
        if let Some(game) = &self.game {
            let input = &game.input;
            text.push_str(&format!(
                "game {} {} {} {}\n",
                input.name,
                input.size,
                input.sha256,
                game.urls.join(" ")
            ));
        }
        for patch in &self.patches {
            let input = &patch.input;
            text.push_str(&format!(
                "patch {} {} {} {}\n",
                input.name,
                input.size,
                input.sha256,
                patch.urls.join(" ")
            ));
        }
        text
    }

    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        if lines.next() != Some(FORMAT) {
            return Err(content(format!(
                "{PROVENANCE} does not start {FORMAT:?}: data of another srp-game-data (data 3 kept \
                 no world objects, data 2 the projects empty: build it again with this srp's \
                 srp-game-data)"
            )));
        }
        let wrong = |line: &str| content(format!("{PROVENANCE}: a wrong line: {line:?}"));
        let input = |name: &str, size: &str, sha256: &str| {
            Some(Input {
                name: name.to_owned(),
                size: size_of(size)?,
                sha256: is_sha256(sha256).then(|| sha256.to_owned())?,
            })
        };
        let line = lines.next().unwrap_or_default();
        let db = match line.split(' ').collect::<Vec<_>>()[..] {
            ["db", name, size, sha256] if !name.is_empty() => input(name, size, sha256),
            _ => None,
        }
        .ok_or_else(|| wrong(line))?;
        let mut lines = lines.peekable();
        let game = match lines
            .peek()
            .copied()
            .map(|line| line.split(' ').collect::<Vec<_>>())
        {
            Some(words) if words.first() == Some(&"game") => {
                let line = lines.next().unwrap_or_default();
                let [_, name, size, sha256, ref urls @ ..] = words[..] else {
                    return Err(wrong(line));
                };
                let urls = urls.iter().map(|url| (*url).to_owned()).collect();
                Some(GameArchive::of(name, size, sha256, urls).map_err(|_| wrong(line))?)
            }
            _ => None,
        };
        let mut patches: Vec<Patch> = Vec::new();
        for line in lines {
            let patch = match line.split(' ').collect::<Vec<_>>()[..] {
                ["patch", name, size, sha256, ref urls @ ..] => {
                    let urls: Vec<String> = urls.iter().map(|url| (*url).to_owned()).collect();
                    patch_number(name)
                        .zip(input(name, size, sha256))
                        .filter(|_| check_urls(&urls).is_ok())
                        .map(|(number, input)| Patch {
                            number,
                            input,
                            urls,
                        })
                }
                _ => None,
            }
            .filter(|patch| patches.last().is_none_or(|last| last.number < patch.number))
            .ok_or_else(|| wrong(line))?;
            patches.push(patch);
        }
        Ok(Self { db, game, patches })
    }

    /// What the server offers the players' updater: each patch, in the
    /// game's order, as `patch_<n>` ([`Patch::key`]) with its sha256 and
    /// URLs.
    pub fn offered(&self) -> impl Iterator<Item = (String, &str, &[String])> {
        self.patches.iter().map(|patch| {
            (
                patch.key(),
                patch.input.sha256.as_str(),
                patch.urls.as_slice(),
            )
        })
    }
}

/// A patch to build with: its file and the URLs players download it from,
/// in the order they try them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchFile {
    pub path: PathBuf,
    pub urls: Vec<String>,
}

/// The first line of [`CLIP_LENGTHS`].
const CLIP_LENGTHS_HEADER: &str = "skhid clip lengths 1";
/// A clip is a file of this extension in the archive; the configs name it
/// without, under [`CLIP_ROOT`].
const CLIP_EXTENSION: &str = ".b-spline";
/// The configs name a clip by its path in the archive, under this.
const CLIP_ROOT: &str = "resources/";

/// The length in frames (30 a second) of the animation clips, by the name
/// the game's configs give them (`resources/animations/.../reload`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipLengths(BTreeMap<String, f32>);

impl ClipLengths {
    /// The name the configs give the clip in the archive file `path`, if it
    /// is one.
    pub fn name_of(path: &str) -> Option<String> {
        let name = path.strip_suffix(CLIP_EXTENSION)?;
        Some(format!("{CLIP_ROOT}{name}"))
    }

    pub fn insert(&mut self, name: String, frames: f32) {
        self.0.insert(name, frames);
    }

    /// The length of the clip `name` in frames.
    pub fn get(&self, name: &str) -> Option<f32> {
        self.0.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The file's text: the header, then a line `<name>TAB<frames>` per
    /// clip, by name.
    pub fn text(&self) -> String {
        let mut text = format!("{CLIP_LENGTHS_HEADER}\n");
        for (name, frames) in &self.0 {
            text.push_str(&format!("{name}\t{frames}\n"));
        }
        text
    }

    /// The lengths [`text`](Self::text) wrote; anything else is refused.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut lines = text.lines();
        if lines.next() != Some(CLIP_LENGTHS_HEADER) {
            return Err(content(format!(
                "{CLIP_LENGTHS}: not a clip length list (it starts with `{CLIP_LENGTHS_HEADER}`)"
            )));
        }
        let mut clips = Self::default();
        for line in lines {
            let (name, frames) = line.split_once('\t').ok_or_else(|| {
                content(format!("{CLIP_LENGTHS}: `{line}` is not `name<TAB>frames`"))
            })?;
            let frames: f32 = frames
                .parse()
                .ok()
                .filter(|frames: &f32| frames.is_finite() && *frames >= 0.0)
                .ok_or_else(|| {
                    content(format!("{CLIP_LENGTHS}: `{line}`: frames are not a length"))
                })?;
            if clips.0.insert(name.to_owned(), frames).is_some() {
                return Err(content(format!("{CLIP_LENGTHS}: `{name}` is twice in it")));
            }
        }
        Ok(clips)
    }
}

/// What one archive gave the server's data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// Files the server reads that it has.
    pub files: usize,
    /// Of those, the ones an archive below it has too: this one's is kept.
    pub replaced: usize,
}

/// What [`build`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The server's game data.
    pub bytes: Vec<u8>,
    pub provenance: Provenance,
    /// The files of `gameplay/`.
    pub gameplay: usize,
    /// The projects.
    pub projects: usize,
    /// The clips [`CLIP_LENGTHS`] has a length of, and the ones that could
    /// not be read (they have none).
    pub clips: usize,
    pub clips_unread: usize,
    /// What each archive gave: `resources.db`, then the patches in order.
    pub given: Vec<Given>,
    /// The files a match asks the players' games to hash
    /// ([`crate::checked`]), each once.
    pub checked: usize,
}

/// `patches` in the game's order, by their n. A patch must be called as the
/// game calls one (`resources.db.patch_<n>`, [`patch_number`]), once each
/// n, with 1 to [`MAX_URLS`] URLs ([`check_urls`]).
fn in_order(patches: &[PatchFile]) -> Result<Vec<(u32, &PatchFile)>, Error> {
    let mut numbered = Vec::new();
    for patch in patches {
        let name = patch.path.file_name().and_then(|name| name.to_str());
        let number = name.and_then(patch_number).ok_or_else(|| {
            content(format!(
                "{}: the game mounts a patch only by the name {PATCH_PREFIX}<n>, n from 1 to \
                 {LAST_PATCH}",
                patch.path.display()
            ))
        })?;
        if let Err(why) = check_urls(&patch.urls) {
            return Err(content(format!("{}: {why}", patch.path.display())));
        }
        numbered.push((number, patch));
    }
    numbered.sort_by_key(|(number, _)| *number);
    if let Some(pair) = numbered.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(content(format!(
            "{} and {}: two patches of one number",
            pair[0].1.path.display(),
            pair[1].1.path.display()
        )));
    }
    Ok(numbered)
}

/// What the data of `db` and `patches` (and the game's archive `game`) says
/// it was made of: the patches in the game's order. Each file is read
/// through once, to hash it.
pub fn provenance_of(
    db: &Path,
    patches: &[PatchFile],
    game: Option<&GameArchive>,
) -> Result<Provenance, Error> {
    provenance_in_order(db, &in_order(patches)?, game, &|_| None)
}

fn provenance_in_order(
    db: &Path,
    patches: &[(u32, &PatchFile)],
    game: Option<&GameArchive>,
    known: &KnownSums<'_>,
) -> Result<Provenance, Error> {
    Ok(Provenance {
        db: Input::knowing(db, known)?,
        game: game.cloned(),
        patches: patches
            .iter()
            .map(|&(number, patch)| {
                Ok(Patch {
                    number,
                    input: Input::knowing(&patch.path, known)?,
                    urls: patch.urls.clone(),
                })
            })
            .collect::<Result<_, Error>>()?,
    })
}

/// The server's game data of `db` with `patches` over it in the game's
/// order ([`provenance_of`]), naming the game's archive `game` when given.
/// Only the archives' tables and the server's files are read from them, and
/// each file once more to hash it.
pub fn build(db: &Path, patches: &[PatchFile], game: Option<&GameArchive>) -> Result<Built, Error> {
    build_knowing(db, patches, game, &|_| None)
}

/// [`build`], the same bytes, without hashing an archive whose sum `known`
/// gives: the caller answers for that sum being the file's as it is now.
pub fn build_knowing(
    db: &Path,
    patches: &[PatchFile],
    game: Option<&GameArchive>,
    known: &KnownSums<'_>,
) -> Result<Built, Error> {
    let patches = in_order(patches)?;
    let provenance = provenance_in_order(db, &patches, game, known)?;
    let paths: Vec<&Path> = std::iter::once(db)
        .chain(patches.iter().map(|(_, patch)| patch.path.as_path()))
        .collect();
    let names: Vec<String> = std::iter::once(&provenance.db)
        .chain(provenance.patches.iter().map(|patch| &patch.input))
        .map(|input| input.name.clone())
        .collect();

    let mut opened = Vec::new();
    let mut given = Vec::new();
    let mut seen = BTreeSet::new();
    let mut tables = BTreeMap::new();
    for (path, name) in paths.into_iter().zip(&names) {
        let at = |cause: &dyn std::fmt::Display| content(format!("{}: {cause}", path.display()));
        let file = File::open(path).map_err(|cause| at(&cause))?;
        let (archive, table) = Archive::with_table(file).map_err(|cause| at(&cause))?;
        tables.insert(format!("@table/{name}"), crate::checked::Sum::of(&table).map_err(|cause| at(&cause))?);
        let mut files = 0;
        let mut replaced = 0;
        for (file, _) in archive.files_under("").filter(|(file, _)| is_read(file)) {
            files += 1;
            if !seen.insert(file.to_owned()) {
                replaced += 1;
            }
        }
        given.push(Given { files, replaced });
        opened.push(archive);
    }
    let mut overlay = Overlay::new(opened, &names)?;

    let read: Vec<(String, usize, crate::Entry)> = overlay
        .files_under("")
        .filter(|(path, _, _)| is_read(path))
        .map(|(path, index, entry)| (path.to_owned(), index, *entry))
        .collect();
    let mut files = BTreeMap::new();
    for (path, index, entry) in read {
        let bytes = overlay
            .read(&path)
            .map_err(|cause| content(format!("{}: {cause}", names[index])))?
            .expect("a listed file");
        if bytes.len() != entry.size as usize || crc32(&bytes) != entry.hash {
            return Err(content(format!(
                "{}: {path}: its bytes are not those its table says (size {}, CRC-32 {:08x})",
                names[index], entry.size, entry.hash
            )));
        }
        let kept = if path.starts_with(PROJECTS) {
            objects_of(&bytes)
                .map_err(|why| content(format!("{}: {path}: {why}", names[index])))?
        } else {
            bytes
        };
        files.insert(path, kept);
    }
    let gameplay = files
        .keys()
        .filter(|path| path.starts_with(GAMEPLAY))
        .count();
    let projects = files
        .keys()
        .filter(|path| path.starts_with(PROJECTS))
        .count();
    if gameplay == 0 {
        return Err(content(format!("{} has no {GAMEPLAY}", names.join(" + "))));
    }
    let (lengths, clips_unread) = clip_lengths(&mut overlay, &names)?;
    let clips = lengths.len();
    files.insert(CLIP_LENGTHS.to_owned(), lengths.text().into_bytes());
    let mut checked = Checked::of(&mut overlay)?;
    checked.always.extend(tables.keys().cloned());
    checked.files.extend(tables);
    files.insert(CHECKED.to_owned(), checked.text().into_bytes());
    files.insert(PROVENANCE.to_owned(), provenance.text().into_bytes());
    Ok(Built {
        bytes: crate::write::write(&files)?,
        provenance,
        gameplay,
        projects,
        clips,
        clips_unread,
        given,
        checked: checked.files.len(),
    })
}

/// The length of every clip the archives seen together have, and how many
/// could not be read (a clip of a shape this reader does not know has no
/// length, and the server goes on without it).
fn clip_lengths<R: Read + Seek>(
    overlay: &mut Overlay<R>,
    names: &[String],
) -> Result<(ClipLengths, usize), Error> {
    let clips: Vec<(String, String, usize, crate::Entry)> = overlay
        .files_under("")
        .filter_map(|(path, index, entry)| {
            Some((path.to_owned(), ClipLengths::name_of(path)?, index, *entry))
        })
        .collect();
    let mut lengths = ClipLengths::default();
    let mut unread = 0;
    for (path, name, index, entry) in clips {
        let bytes = overlay
            .read(&path)
            .map_err(|cause| content(format!("{}: {cause}", names[index])))?
            .expect("a listed file");
        if bytes.len() != entry.size as usize || crc32(&bytes) != entry.hash {
            return Err(content(format!(
                "{}: {path}: its bytes are not those its table says (size {}, CRC-32 {:08x})",
                names[index], entry.size, entry.hash
            )));
        }
        match crate::clips::length_in_frames(&bytes) {
            Ok(frames) => lengths.insert(name, frames),
            Err(_) => unread += 1,
        }
    }
    Ok((lengths, unread))
}

/// What [`read`] found in server game data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    pub provenance: Provenance,
    pub gameplay: usize,
    pub projects: usize,
}

/// The [`PROVENANCE`] of server game data `archive`, every file of it
/// checked against its table.
pub fn read<R: Read + Seek>(archive: &mut Archive<R>) -> Result<Data, Error> {
    let text = archive.read(PROVENANCE)?.ok_or_else(|| {
        content(format!(
            "no {PROVENANCE}: not server game data (srp-game-data build)"
        ))
    })?;
    let provenance = Provenance::parse(&String::from_utf8_lossy(&text))?;
    let paths: Vec<(String, crate::Entry)> = archive
        .files_under("")
        .map(|(path, entry)| (path.to_owned(), *entry))
        .collect();
    for (path, entry) in &paths {
        let bytes = archive.read(path)?.expect("a listed file");
        if crc32(&bytes) != entry.hash {
            return Err(content(format!(
                "{path}: its bytes are not those its table says"
            )));
        }
    }
    let count = |prefix: &str| {
        paths
            .iter()
            .filter(|(path, _)| path.starts_with(prefix))
            .count()
    };
    Ok(Data {
        provenance,
        gameplay: count(GAMEPLAY),
        projects: count(PROJECTS),
    })
}

#[cfg(test)]
mod tests;
