//! The games the bake makes way for: it does not use the graphics card while one of them runs.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often it is looked for a game, and for the end of one.
const EVERY: Duration = Duration::from_secs(1);

/// The programs named in a file, one a line: a program's file name, `*` for any end of it, `!` before one that does not
/// count after all. The file is read at every look, so that a game can be added while a bake runs.
pub struct Games {
    names: PathBuf,
    /// When it was last seen that none runs.
    clear: Mutex<Option<Instant>>,
}

impl Games {
    pub fn new(names: PathBuf) -> Self {
        Self {
            names,
            clear: Mutex::new(None),
        }
    }

    /// Returns when none of them runs.
    ///
    /// # Panics
    /// When the file cannot be read: a bake that does not know the games would run beside one.
    pub fn wait(&self) {
        let mut clear = self.clear.lock().unwrap();
        if clear.is_some_and(|clear| clear.elapsed() < EVERY) {
            return;
        }
        let mut said = None;
        while let Some(game) = self.running() {
            if said.as_ref() != Some(&game) {
                println!("  waiting: {game} runs");
                said = Some(game);
            }
            std::thread::sleep(EVERY);
        }
        if said.is_some() {
            println!("  going on");
        }
        *clear = Some(Instant::now());
    }

    fn running(&self) -> Option<String> {
        let names = std::fs::read_to_string(&self.names)
            .unwrap_or_else(|error| panic!("{}: {error}", self.names.display()));
        std::fs::read_dir("/proc")
            .expect("Linux lists its processes there")
            .flatten()
            .filter_map(|process| std::fs::File::open(process.path().join("cmdline")).ok())
            .flat_map(|line| {
                // A Windows program is its own first word or, while Wine starts it, the second.
                let words = std::io::BufReader::new(line).split(0);
                words.map_while(Result::ok).take(2)
            })
            .map(|word| {
                let word = String::from_utf8_lossy(&word);
                let name = word.rsplit(['/', '\\']).next();
                name.unwrap_or_default().to_owned()
            })
            .find(|program| counts(&names, program))
    }
}

/// Whether `program` is one of `names`: the last line that says something of it decides.
fn counts(names: &str, program: &str) -> bool {
    names
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let (name, counts) = match line.strip_prefix('!') {
                Some(name) => (name, false),
                None => (line, true),
            };
            let named = match name.strip_suffix('*') {
                Some(start) => program.starts_with(start),
                None => program == name,
            };
            named.then_some(counts)
        })
        .next_back()
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_are_those_the_file_names() {
        let names = "Other-Win64-Shipping.exe\n\nsurvarium_skhid*\n!survarium_skhid.capture.exe\n";
        for (program, game) in [
            ("Other-Win64-Shipping.exe", true),
            ("Other.exe", false),
            ("survarium_skhid.exe", true),
            ("survarium_skhid.test.exe", true),
            ("survarium_skhid.capture.exe", false),
            ("", false),
        ] {
            assert_eq!(counts(names, program), game, "{program}");
        }
    }
}
