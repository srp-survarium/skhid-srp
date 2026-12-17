// SPDX-License-Identifier: GPL-3.0-or-later
//! `srp-game-data`: the server's game data ([`resources_db::server`]), the
//! files `srp` reads of `resources.db` with its patches over it, as the
//! players' game mounts them, and what it was made of: `resources.db`, and
//! each patch with the URLs the players download it from.
//!
//! ```text
//! srp-game-data build <archives> --out <file>
//! srp-game-data info <file>
//! srp-game-data check <file> <archives>
//! srp-game-data pack --dir <folder> --out <file>
//! srp-game-data files <layers>
//! srp-game-data get <layers> --out <folder> [--paths <file>] [<path>...]
//! srp-game-data compare <layers> --dir <folder>
//! srp-game-data same <layers> [--leave-out <file>] --as <archive>
//!
//! <archives>: --dir <game folder> [--patch-url <base URL>] [--game <row>]
//!           | --db <resources.db> [--patch <file>[=<URL>[ <URL>]...]]... [--patch-url <base URL>]
//!             [--game <row>]
//! <layers>:   --db <resources.db> [--patch <resources.db.patch_<n>>]...
//! ```
//!
//! See [`USAGE`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "srp-game-data/fresh.rs"]
mod fresh;
#[path = "srp-game-data/same.rs"]
mod same;

use resources_db::Archive;
use resources_db::server::{
    Data, GameArchive, LAST_PATCH, PATCH_PREFIX, PROJECTS, PatchFile, Provenance, RESOURCES_DB,
    archives_in, build, is_read, objects_of, patch_number, read, url_in,
};

const USAGE: &str = "usage:
  srp-game-data build <archives> --out <file>
  srp-game-data info <file>
  srp-game-data check <file> <archives>
  srp-game-data pack --dir <folder> --out <resources.db.patch_<n>>
  srp-game-data files <layers>
  srp-game-data get <layers> --out <folder> [--paths <file>] [<path>...]
  srp-game-data compare <layers> --dir <folder>
  srp-game-data same <layers> [--leave-out <file>] --as <archive>
  srp-game-data fresh <layers> --as <resources.db.patch_<n>>

<archives> is one of
  --dir <game folder> [--patch-url <base URL>] [--game <row>]
  --db <resources.db> [--patch <file>[=<URL>[ <URL>]...]]... [--patch-url <base URL>]
       [--game <row>]

--dir takes what the game mounts from that folder: resources.db, then every
resources.db.patch_<n> there, n from 1 to 255 (a missing n is skipped, other
names are not mounted). --db and --patch name the files; a patch must be
called resources.db.patch_<n>, and the patches are laid over resources.db in
ascending n, as the game mounts them, whatever their order here.

Every patch needs the URLs the players' updater downloads it from, 1 to 8,
tried in their order (the patches server first, then mirrors), each one the
updater takes (http:// or https://, a host name or a bare IPv4 address, an
optional port, a path; no credentials, no #, no spaces, quotes or
backslashes; at most 1024 bytes), none twice: <file>=<URL>, or
<file>=<URL> <URL>... as one argument, the URLs one space apart (a URL has
no space; the url column of release/patches.tsv is the same), or
--patch-url <base URL>, which gives a patch without any the URL
<base URL>/<its file name>.

--game names the game's archive the release pins, which the server offers
the players' updater at /game: <row> is one argument, its name, sha256,
size and URLs (1 to 8, as a patch's) one space apart, as its row of
release/game.tsv. The data is not made of it.

build writes the server's game data; info reads it and says what it was made
of; check builds it again of the archives given and says whether <file> is
those bytes (exit status 1 if not).

pack makes a patch of every file under <folder>, at its path there
(<folder>/gameplay/x is gameplay/x of the archive), reads it back and checks
every file against the folder. --out must be called resources.db.patch_<n>
(or resources.db), the names the game mounts.

<layers> is --db <resources.db> [--patch <resources.db.patch_<n>>]...: the
archives as the game mounts them (the patches in ascending n), no URLs.
files lists every file they give, one a line: <path> TAB <size> TAB <CRC-32,
8 hex digits> TAB <the archive's name>. get writes the files named (each
path once, as an argument or a line of --paths) at their paths under --out,
a new folder; a path no archive has is refused. compare reads every file
under --dir (at its path there, as pack takes it) and says, one a line,
`same <path> <archive>`, `differs <path> <archive>` or `new <path>`: the
same bytes as the archives give there, other bytes, or a file they lack; a
`differs` or `new` line ends in ` server` when the server's game data would
change with it (a file the server reads; of a project, its server cut).
same says whether --as, one archive, is what the game sees of the layers:
every path with the same bytes, no other path, the same empty folders, and
no byte after its table that is no file's (exit status 1 if not): the check
of a compacted resources.db (release/build-base). --leave-out names a file of
paths (a folder: with its /) the archive leaves out, a line each. fresh says
whether --as, a patch, carries only what the layers (players' files) lack:
no file with the bytes they give at its path, no bytes stored twice (exit
status 1 if not).

build and pack never overwrite --out, nor get its folder.";

/// The archives the options name: `resources.db`, its patches with their
/// URLs; the game's archive; and `--out`.
#[derive(Debug)]
struct Archives {
    db: PathBuf,
    patches: Vec<PatchFile>,
    game: Option<GameArchive>,
    out: Option<PathBuf>,
}

fn archives(options: &[String]) -> Result<Archives, String> {
    let mut dir = None;
    let mut db = None;
    let mut base = None;
    let mut out = None;
    let mut game = None;
    let mut patches: Vec<(PathBuf, Option<Vec<String>>)> = Vec::new();
    let mut rest = options.iter();
    while let Some(key) = rest.next() {
        if !matches!(
            key.as_str(),
            "--dir" | "--db" | "--patch-url" | "--out" | "--patch" | "--game"
        ) {
            return Err(format!("unknown option {key}\n{USAGE}"));
        }
        let value = rest
            .next()
            .ok_or_else(|| format!("{key} needs a value\n{USAGE}"))?;
        let once = |slot: &mut Option<String>| match slot.replace(value.clone()) {
            None => Ok(()),
            Some(_) => Err(format!("{key} is given twice")),
        };
        match key.as_str() {
            "--dir" => once(&mut dir)?,
            "--db" => once(&mut db)?,
            "--patch-url" => once(&mut base)?,
            "--out" => once(&mut out)?,
            "--game" => once(&mut game)?,
            // `<file>=<URL> <URL>...`: the URLs one space apart.
            "--patch" => patches.push(match value.split_once('=') {
                Some((path, urls)) => (
                    path.into(),
                    Some(urls.split(' ').map(str::to_owned).collect()),
                ),
                None => (value.into(), None),
            }),
            _ => unreachable!("an option above"),
        }
    }
    let db = match (dir, db) {
        (Some(dir), None) if patches.is_empty() => {
            let (db, found) = archives_in(Path::new(&dir)).map_err(|e| e.to_string())?;
            patches = found.into_iter().map(|path| (path, None)).collect();
            db
        }
        (None, Some(db)) => PathBuf::from(db),
        _ => return Err(format!("either --dir, or --db with any --patch\n{USAGE}")),
    };
    let patches = patches
        .into_iter()
        .map(|(path, urls)| {
            let urls = match (urls, &base) {
                (Some(urls), _) => urls,
                (None, Some(base)) => {
                    let name = path.file_name().and_then(|name| name.to_str());
                    vec![url_in(base, name.unwrap_or_default())]
                }
                (None, None) => {
                    return Err(format!(
                        "{}: no URL (<file>=<URL> or --patch-url)",
                        path.display()
                    ));
                }
            };
            Ok(PatchFile { path, urls })
        })
        .collect::<Result<_, String>>()?;
    let game = game
        .map(|row| GameArchive::parse_row(&row).map_err(|why| format!("--game: {why}")))
        .transpose()?;
    Ok(Archives {
        db,
        patches,
        game,
        out: out.map(PathBuf::from),
    })
}

fn open(data: &Path) -> Result<Data, String> {
    let file = std::fs::File::open(data).map_err(|cause| format!("{}: {cause}", data.display()))?;
    let mut archive = Archive::new(file).map_err(|e| format!("{}: {e}", data.display()))?;
    read(&mut archive).map_err(|e| format!("{}: {e}", data.display()))
}

fn print(provenance: &Provenance) {
    let db = &provenance.db;
    println!("  {} {} bytes sha256 {}", db.name, db.size, db.sha256);
    if let Some(game) = &provenance.game {
        let input = &game.input;
        println!(
            "  game {} {} bytes sha256 {} urls {}",
            input.name,
            input.size,
            input.sha256,
            game.urls.join(" ")
        );
    }
    for patch in &provenance.patches {
        let input = &patch.input;
        println!(
            "  {} {} bytes sha256 {} urls {}",
            input.name,
            input.size,
            input.sha256,
            patch.urls.join(" ")
        );
    }
}

/// Refuses `out` if something is there: it is never overwritten.
fn is_new(out: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(out) {
        Ok(_) => Err(format!(
            "{}: already there; never overwritten",
            out.display()
        )),
        Err(_) => Ok(()),
    }
}

/// Writes `bytes` to `out`, which must not be there yet: to `<out>.part`,
/// which `check` reads back, then renamed to `out`. If any of it fails,
/// `<out>.part` is removed.
fn write_new(
    out: &Path,
    bytes: &[u8],
    check: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    is_new(out)?;
    let mut temporary = out.as_os_str().to_owned();
    temporary.push(".part");
    let temporary = PathBuf::from(temporary);
    let at = |cause: std::io::Error| format!("{}: {cause}", temporary.display());
    let written = std::fs::write(&temporary, bytes)
        .map_err(at)
        .and_then(|()| check(&temporary))
        .and_then(|()| is_new(out))
        .and_then(|()| std::fs::rename(&temporary, out).map_err(at));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

fn run(args: &[String]) -> Result<(), String> {
    let (command, options) = args.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "build" => {
            let Archives {
                db,
                patches,
                game,
                out,
            } = archives(options)?;
            let out = out.ok_or_else(|| format!("build needs --out\n{USAGE}"))?;
            is_new(&out)?;
            let built = build(&db, &patches, game.as_ref()).map_err(|e| e.to_string())?;
            let names = std::iter::once(&built.provenance.db)
                .chain(built.provenance.patches.iter().map(|patch| &patch.input));
            for (input, given) in names.zip(&built.given) {
                println!(
                    "{}: {} of the server's files, {} of them over a file below",
                    input.name, given.files, given.replaced
                );
            }
            write_new(&out, &built.bytes, |written| {
                let found = open(written)?;
                (found.provenance == built.provenance)
                    .then_some(())
                    .ok_or_else(|| format!("{}: another provenance read back", written.display()))
            })?;
            let made = resources_db::server::Input::of(&out).map_err(|e| e.to_string())?;
            println!(
                "{}: {} bytes, sha256 {}, {} gameplay files, {} projects, {} clip lengths ({} clips unread), {} checked files, made of:",
                out.display(),
                made.size,
                made.sha256,
                built.gameplay,
                built.projects,
                built.clips,
                built.clips_unread,
                built.checked,
            );
            print(&built.provenance);
            Ok(())
        }
        "info" => {
            let [data] = options else {
                return Err(USAGE.into());
            };
            let data = PathBuf::from(data);
            let found = open(&data)?;
            println!(
                "{}: {} gameplay files, {} projects, made of:",
                data.display(),
                found.gameplay,
                found.projects
            );
            print(&found.provenance);
            Ok(())
        }
        "check" => {
            let (data, options) = options.split_first().ok_or(USAGE)?;
            let data = PathBuf::from(data);
            let archives = archives(options)?;
            if archives.out.is_some() {
                return Err(format!("check takes no --out\n{USAGE}"));
            }
            check(&data, &archives)
        }
        "pack" => pack(options),
        "files" => {
            let (overlay, names, rest) = layers(options, &[])?;
            if !rest.paths.is_empty() {
                return Err(format!("files takes no paths\n{USAGE}"));
            }
            use std::io::{BufWriter, Write};
            let mut out = BufWriter::new(std::io::stdout().lock());
            for (path, index, entry) in overlay.files_under("") {
                writeln!(
                    out,
                    "{path}\t{}\t{:08x}\t{}",
                    entry.size, entry.hash, names[index]
                )
                .map_err(|e| e.to_string())?;
            }
            out.flush().map_err(|e| e.to_string())
        }
        "get" => get(options),
        "same" => same::same(options),
        "fresh" => fresh::fresh(options),
        "compare" => {
            for line in compare(options)? {
                println!("{line}");
            }
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

/// What `files`, `get` and `compare` are given besides the archives.
#[derive(Debug, Default)]
struct Rest {
    /// `--out`, `--dir`, `--paths`: those the command takes.
    named: std::collections::BTreeMap<String, String>,
    /// The words that are no option.
    paths: Vec<String>,
}

/// `<layers>`: `--db <resources.db> [--patch <resources.db.patch_<n>>]...`,
/// in the game's order (the patches by ascending n, whatever their order
/// here), and the options of `takes`, each once.
fn layered(options: &[String], takes: &[&str]) -> Result<(Vec<PathBuf>, Rest), String> {
    let mut db = None;
    let mut patches: Vec<(u32, PathBuf)> = Vec::new();
    let mut rest = Rest::default();
    let mut words = options.iter();
    while let Some(word) = words.next() {
        if !word.starts_with("--") {
            rest.paths.push(word.clone());
            continue;
        }
        let value = words
            .next()
            .ok_or_else(|| format!("{word} needs a value\n{USAGE}"))?;
        match word.as_str() {
            "--db" if db.is_none() => db = Some(PathBuf::from(value)),
            "--patch" => {
                let path = PathBuf::from(value);
                let number = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(patch_number)
                    .ok_or_else(|| {
                        format!(
                            "{value}: the game mounts a patch only by the name \
                             {PATCH_PREFIX}<n>, n from 1 to {LAST_PATCH}"
                        )
                    })?;
                if patches.iter().any(|(seen, _)| *seen == number) {
                    return Err(format!("{value}: two patches of one number"));
                }
                patches.push((number, path));
            }
            key if takes.contains(&key) && !rest.named.contains_key(key) => {
                rest.named.insert(key.to_owned(), value.clone());
            }
            key => {
                return Err(format!(
                    "{key}: not an option here, or given twice\n{USAGE}"
                ));
            }
        }
    }
    let db = db.ok_or_else(|| format!("--db <resources.db> is needed\n{USAGE}"))?;
    patches.sort_by_key(|(number, _)| *number);
    let archives = std::iter::once(db)
        .chain(patches.into_iter().map(|(_, path)| path))
        .collect();
    Ok((archives, rest))
}

type Layers = resources_db::overlay::Overlay<std::fs::File>;

/// The archives of `<layers>` over one another, and their names.
fn layers(options: &[String], takes: &[&str]) -> Result<(Layers, Vec<String>, Rest), String> {
    let (paths, rest) = layered(options, takes)?;
    let mut archives = Vec::new();
    let mut names = Vec::new();
    for path in &paths {
        let at = |cause: &dyn std::fmt::Display| format!("{}: {cause}", path.display());
        let file = std::fs::File::open(path).map_err(|cause| at(&cause))?;
        archives.push(Archive::new(file).map_err(|cause| at(&cause))?);
        names.push(path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into(),
        ));
    }
    let overlay =
        resources_db::overlay::Overlay::new(archives, &names).map_err(|e| e.to_string())?;
    Ok((overlay, names, rest))
}

/// `get <layers> --out <folder> [--paths <file>] [<path>...]`.
fn get(options: &[String]) -> Result<(), String> {
    let (mut overlay, _, rest) = layers(options, &["--out", "--paths"])?;
    let out = PathBuf::from(
        rest.named
            .get("--out")
            .ok_or_else(|| format!("get needs --out <folder>\n{USAGE}"))?,
    );
    let mut paths = rest.paths.clone();
    if let Some(list) = rest.named.get("--paths") {
        let text = std::fs::read_to_string(list).map_err(|cause| format!("{list}: {cause}"))?;
        paths.extend(
            text.lines()
                .filter(|line| !line.is_empty())
                .map(str::to_owned),
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for path in &paths {
        if !seen.insert(path.as_str()) {
            return Err(format!("{path}: named twice"));
        }
        if overlay.entry(path).is_none() {
            return Err(format!("{path}: no archive has this file"));
        }
    }
    is_new(&out)?;
    std::fs::create_dir_all(&out).map_err(|cause| format!("{}: {cause}", out.display()))?;
    for path in &paths {
        let bytes = overlay
            .read(path)
            .map_err(|e| format!("{path}: {e}"))?
            .ok_or_else(|| format!("{path}: no archive has this file"))?;
        let target = out.join(path);
        let at = |cause: std::io::Error| format!("{}: {cause}", target.display());
        if let Some(folder) = target.parent() {
            std::fs::create_dir_all(folder).map_err(at)?;
        }
        std::fs::write(&target, bytes).map_err(at)?;
    }
    println!("{}: {} file(s)", out.display(), paths.len());
    Ok(())
}

/// `compare <layers> --dir <folder>`: its lines.
fn compare(options: &[String]) -> Result<Vec<String>, String> {
    let (mut overlay, names, rest) = layers(options, &["--dir"])?;
    if !rest.paths.is_empty() {
        return Err(format!("compare takes no paths\n{USAGE}"));
    }
    let dir = rest
        .named
        .get("--dir")
        .ok_or_else(|| format!("compare needs --dir <folder>\n{USAGE}"))?;
    // One file at a time: a content build compares more than memory holds.
    let files = resources_db::pack::paths_of(Path::new(dir)).map_err(|e| e.to_string())?;
    let mut lines = Vec::new();
    for (path, file) in &files {
        let bytes = &resources_db::pack::read(file).map_err(|e| e.to_string())?;
        let server = |live: Option<&[u8]>| {
            if server_sees(path, live, bytes) {
                " server"
            } else {
                ""
            }
        };
        let Some((index, _)) = overlay.entry(path) else {
            lines.push(format!("new {path}{}", server(None)));
            continue;
        };
        let name = &names[index];
        let live = overlay
            .read(path)
            .map_err(|e| format!("{path}: {e}"))?
            .unwrap_or_default();
        if &live == bytes {
            lines.push(format!("same {path} {name}"));
        } else {
            lines.push(format!("differs {path} {name}{}", server(Some(&live))));
        }
    }
    Ok(lines)
}

/// Whether the server's game data changes with `new` at `path` over `live`: a
/// file it reads, and of a project only its cut ([`objects_of`]; one that does
/// not parse counts as changed: the server would refuse it).
fn server_sees(path: &str, live: Option<&[u8]>, new: &[u8]) -> bool {
    if !is_read(path) {
        return false;
    }
    if !path.starts_with(PROJECTS) {
        return true;
    }
    match (live.map(objects_of), objects_of(new)) {
        (Some(Ok(was)), Ok(now)) => was != now,
        _ => true,
    }
}

/// `check <file> <archives>`: whether `data` is, byte for byte, what
/// `build` makes of the archives now.
fn check(data: &Path, archives: &Archives) -> Result<(), String> {
    let found = std::fs::read(data).map_err(|cause| format!("{}: {cause}", data.display()))?;
    let built = build(&archives.db, &archives.patches, archives.game.as_ref())
        .map_err(|e| e.to_string())?;
    if found == built.bytes {
        println!(
            "{}: the bytes these archives give, made of:",
            data.display()
        );
        print(&built.provenance);
        return Ok(());
    }
    match open(data) {
        Ok(read) if read.provenance != built.provenance => {
            println!("{} was made of:", data.display());
            print(&read.provenance);
            println!("what is given:");
            print(&built.provenance);
            Err(format!("{} was made of something else", data.display()))
        }
        Ok(_) => Err(format!(
            "{}: made of these archives, but not the bytes they give now ({} bytes, not {}): \
             another srp-game-data's, or changed",
            data.display(),
            found.len(),
            built.bytes.len()
        )),
        Err(cause) => Err(format!("{cause}; not the bytes these archives give")),
    }
}

/// Verify the temporary archive against the complete, checked in-memory image.
fn check_written(path: &Path, expected: &[u8]) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Read};
    let mut file = std::fs::File::open(path)?;
    let mut buffer = vec![0; 64 * 1024];
    for chunk in expected.chunks(buffer.len()) {
        let read = &mut buffer[..chunk.len()];
        file.read_exact(read)?;
        if read != chunk {
            return Err(Error::new(ErrorKind::InvalidData, "other archive bytes"));
        }
    }
    if file.read(&mut buffer[..1])? != 0 {
        return Err(Error::new(ErrorKind::InvalidData, "extra archive bytes"));
    }
    Ok(())
}

/// `pack --dir <folder> --out <file>`.
fn pack(options: &[String]) -> Result<(), String> {
    let (dir, out) = match options {
        [a, dir, b, out] if a == "--dir" && b == "--out" => (dir, out),
        [b, out, a, dir] if a == "--dir" && b == "--out" => (dir, out),
        _ => return Err(format!("pack needs --dir <folder> --out <file>\n{USAGE}")),
    };
    let out = PathBuf::from(out);
    let name = out.file_name().and_then(|name| name.to_str());
    if !name.is_some_and(|name| name == RESOURCES_DB || patch_number(name).is_some()) {
        return Err(format!(
            "{}: the game mounts an archive only by the name {PATCH_PREFIX}<n>, n from 1 to \
             {LAST_PATCH} (or {RESOURCES_DB})",
            out.display()
        ));
    }
    is_new(&out)?;
    let (bytes, files) = resources_db::pack::pack(Path::new(dir)).map_err(|e| e.to_string())?;
    for (path, content) in &files {
        println!("  {path} {} bytes", content.len());
    }
    let count = files.len();
    drop(files);
    // pack() parsed these bytes and compared every file to the input.
    // Check the whole on-disk image against them, including table and padding.
    write_new(&out, &bytes, |written| {
        check_written(written, &bytes).map_err(|e| format!("{} read back: {e}", out.display()))
    })?;
    let made = resources_db::server::Input::of(&out).map_err(|e| e.to_string())?;
    println!(
        "{}: {} files, {} bytes, sha256 {}, read back: the same files",
        out.display(),
        count,
        made.size,
        made.sha256
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("srp-game-data: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[path = "srp-game-data/tests.rs"]
mod tests;
