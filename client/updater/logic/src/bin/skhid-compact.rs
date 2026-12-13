//! The release's run of the updater's own compaction (`updater_logic::compact`):
//! one `resources.db` of the game's archives, the bytes a player's updater
//! makes of the same archives.
//!
//! ```text
//! skhid-compact <resources.db> [<resources.db.patch_<n>>...] [--leave-out <file>] [--out <new file>]
//! ```
//!
//! The patches are laid over the db by their number, whatever their order
//! here. `--leave-out`: a file of rules, one a line (`compact::LeaveOut`:
//! a path, or a folder with its `/`), whose paths the archive leaves out.
//! Without `--out` only the tables are read and the archive's size is
//! printed. With it the archive is written to `<file>.part`, renamed
//! when it is whole, and its SHA-256 printed; an existing file is never
//! written over. `release/build-base` runs it and checks the result.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use updater_logic::compact::{self, Error, LeaveOut, Read, Write};
use updater_logic::patches::file_number;
use updater_logic::sha256::{Sha256, to_hex};

struct Source(File);

impl Read<io::Error> for Source {
    fn size(&mut self) -> io::Result<u64> {
        Ok(self.0.metadata()?.len())
    }

    fn read_at(&mut self, at: u64, into: &mut [u8]) -> io::Result<()> {
        self.0.seek(SeekFrom::Start(at))?;
        self.0.read_exact(into)
    }
}

struct Out {
    file: File,
    sha256: Sha256,
}

impl Write<io::Error> for Out {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.sha256.update(bytes);
        self.file.write_all(bytes)
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let mut out = None;
    let mut leave_out = LeaveOut::default();
    let mut db = None;
    let mut patches: Vec<(u8, PathBuf)> = Vec::new();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if argument == "--out" {
            out = Some(PathBuf::from(arguments.next().ok_or("--out needs a file")?));
            continue;
        }
        if argument == "--leave-out" {
            let file = arguments.next().ok_or("--leave-out needs a file")?;
            let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
            leave_out = LeaveOut::new(text.lines().map(String::from).collect()).map_err(|why| format!("{file}: {why}"))?;
            continue;
        }
        let path = PathBuf::from(argument);
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        match file_number(name) {
            Some(number) if patches.iter().any(|(seen, _)| *seen == number) => {
                return Err(format!("{argument}: patch {number} twice"));
            }
            Some(number) => patches.push((number, path)),
            None if db.is_none() => db = Some(path),
            None => return Err(format!("{argument}: not a resources.db.patch_<n> (the db is given already)")),
        }
    }
    let db = db.ok_or("usage: skhid-compact <resources.db> [<resources.db.patch_<n>>...] [--leave-out <file>] [--out <new file>]")?;
    patches.sort();
    let paths: Vec<PathBuf> = std::iter::once(db).chain(patches.into_iter().map(|(_, path)| path)).collect();
    let name = |index: usize| paths[index].display();
    let mut sources = Vec::new();
    for path in &paths {
        sources.push(Source(File::open(path).map_err(|error| format!("{}: {error}", path.display()))?));
    }
    let explain = |error: Error<io::Error>| match error {
        Error::Read(index, error) => format!("{}: {error}", name(index)),
        Error::Source(index, why) => format!("{}: {why}", name(index)),
        Error::Write(error) => format!("the archive cannot be written: {error}"),
        Error::Whole(why) => why,
        Error::Stopped => "stopped".into(),
    };
    let mut listings = Vec::new();
    for (index, source) in sources.iter_mut().enumerate() {
        listings.push(compact::list(index, source).map_err(explain)?);
    }
    let plan = compact::plan(listings, &leave_out)?;
    println!("sources {}", paths.len());
    println!("files {}", plan.files);
    println!("stored {}", plan.stored);
    println!("size {}", plan.size);
    let Some(out) = out else {
        return Ok(());
    };
    if out.exists() {
        return Err(format!("{}: there already (never written over)", out.display()));
    }
    let part = PathBuf::from(format!("{}.part", out.display()));
    let at = |path: &Path, error: io::Error| format!("{}: {error}", path.display());
    let mut writer = Out {
        file: File::create(&part).map_err(|error| at(&part, error))?,
        sha256: Sha256::default(),
    };
    let mut sources: Vec<&mut dyn Read<io::Error>> =
        sources.iter_mut().map(|source| source as &mut dyn Read<io::Error>).collect();
    let written = plan.write(&mut sources, &mut writer, |_| true).map_err(explain).and_then(|()| {
        writer.file.sync_all().map_err(|error| at(&part, error))?;
        std::fs::rename(&part, &out).map_err(|error| at(&out, error))
    });
    if let Err(why) = written {
        let _ = std::fs::remove_file(&part);
        return Err(why);
    }
    let sha256 = to_hex(&writer.sha256.finish());
    println!("sha256 {}", std::str::from_utf8(&sha256).expect("hex"));
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("skhid-compact: {why}");
            ExitCode::FAILURE
        }
    }
}
