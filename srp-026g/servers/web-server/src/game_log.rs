//! The game logs (`modules.log`) as the admin page shows them. The match
//! server writes a part of a game's report a line
//! (`client_report::modules_line`, and the two `sha256` lines of
//! `accept_executable`); here the lines are read back into their entries
//! and laid out a report a table, each entry in words, with how many
//! players of the read have the same one: an entry is read against
//! everyone else's, so the ones most players have are folded away. A line
//! or an entry of a form not known here is shown as it was written.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};

use crate::escape;

/// A word of an entry: a bare one, or a quoted one (a name, as `{:?}`
/// writes it).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Word {
    Bare(String),
    Quoted(String),
}

/// The words of a line's entries; `None` where a quote does not close.
fn words(text: &str) -> Option<Vec<Word>> {
    let mut words = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&first) = chars.peek() {
        if first == ' ' {
            chars.next();
        } else if first == '"' {
            chars.next();
            let mut quoted = String::new();
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => match chars.next()? {
                        'n' => quoted.push('\n'),
                        'r' => quoted.push('\r'),
                        't' => quoted.push('\t'),
                        '0' => quoted.push('\0'),
                        'u' => {
                            let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                            quoted.push(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)?);
                        }
                        other => quoted.push(other),
                    },
                    other => quoted.push(other),
                }
            }
            words.push(Word::Quoted(quoted));
        } else {
            let mut bare = String::new();
            while let Some(c) = chars.next_if(|c| *c != ' ') {
                bare.push(c);
            }
            words.push(Word::Bare(bare));
        }
    }
    Some(words)
}

/// An entry's words, read from its first on.
struct Reader<'a>(&'a [Word]);

impl<'a> Reader<'a> {
    fn bare(&mut self) -> Option<&'a str> {
        let (Word::Bare(word), rest) = self.0.split_first()? else {
            return None;
        };
        self.0 = rest;
        Some(word)
    }

    fn quoted(&mut self) -> Option<&'a str> {
        let (Word::Quoted(word), rest) = self.0.split_first()? else {
            return None;
        };
        self.0 = rest;
        Some(word)
    }

    /// The bare word `word`, if it is next.
    fn takes(&mut self, word: &str) -> bool {
        let next = matches!(self.0.first(), Some(Word::Bare(next)) if next == word);
        if next {
            self.0 = &self.0[1..];
        }
        next
    }

    fn word(&mut self, word: &str) -> Option<()> {
        self.takes(word).then_some(())
    }

    fn hex(&mut self) -> Option<u64> {
        u64::from_str_radix(self.bare()?, 16).ok()
    }

    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        self.bare()?.parse().ok()
    }

    /// A name, or the `?` of one Windows did not tell.
    fn name(&mut self) -> Option<Option<String>> {
        if self.takes("?") {
            return Some(None);
        }
        Some(Some(self.quoted()?.to_owned()))
    }

    fn place(&mut self) -> Option<Place> {
        let folder = match self.bare()? {
            "game" => Folder::Game,
            "temp" => Folder::Temp,
            "other" => Folder::Other,
            _ => return None,
        };
        let dir = if self.takes("in") { self.quoted()?.to_owned() } else { String::new() };
        Some(Place { folder, dir })
    }

    fn pe(&mut self) -> Option<Option<Pe>> {
        self.word("pe")?;
        let marks = self.bare()?;
        if marks == "-" {
            return Some(None);
        }
        let (stamp, checksum) = marks.split_once('/')?;
        Some(Some(Pe {
            stamp: u32::from_str_radix(stamp, 16).ok()?,
            checksum: u32::from_str_radix(checksum, 16).ok()?,
        }))
    }

    fn dll(&mut self) -> Option<Dll> {
        Some(Dll {
            place: self.place()?,
            name: self.quoted()?.to_owned(),
            image_size: self.hex()?,
            pe: self.pe()?,
        })
    }

    /// `sha256 <hex> size <bytes>`, the `sha256` read already.
    fn hashed(&mut self) -> Option<Hashed> {
        let sha256 = self.bare()?;
        (sha256.len() == 64 && sha256.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(())?;
        self.word("size")?;
        Some(Hashed { sha256: sha256.to_owned(), size: self.number()? })
    }

    fn end<T>(&self, read: T) -> Option<T> {
        self.0.is_empty().then_some(read)
    }
}

/// Where a file is: below the game's folder, below the temporary one, or
/// its path from the drive.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Place {
    folder: Folder,
    dir: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Folder {
    Game,
    Temp,
    Other,
}

/// A PE header's link time and checksum: a build of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Pe {
    stamp: u32,
    checksum: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Dll {
    place: Place,
    name: String,
    image_size: u64,
    pe: Option<Pe>,
}

/// A file told by what is in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Hashed {
    sha256: String,
    size: u64,
}

/// Where the program of a window over the game is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Home {
    Unknown,
    Windows,
    At(Place),
}

/// A program's file, read through or not.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum FileRead {
    Hashed(Hashed),
    TooBig,
    Unread,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    /// A DLL of the loader's list.
    Module(Dll),
    /// A DLL loaded `at` seconds after the game's start, in the loader's
    /// list still or not.
    Load { dll: Dll, at: u32, listed: bool },
    /// Executable memory that is no listed DLL.
    Code { memory: String, protect: String, exec_size: u64, size: u64, pe: Option<Pe> },
    /// Another program's always-on-top window over the game's.
    Over { exe: Option<String>, class: Option<String>, style: u64, width: u32, height: u32, home: Home },
    /// Why the windows over the game could not be told.
    Unseen(String),
    /// The file of such a window's program.
    File { name: String, place: Place, read: FileRead },
    /// The game's own executable.
    Executable(Hashed),
    /// The bytes of code that is no DLL, kept by the server.
    CodeBytes(Hashed),
    /// An entry of a form not known here, as written.
    Unread(String),
}

impl Entry {
    fn of(words: &[Word]) -> Self {
        Self::known(words).unwrap_or_else(|| {
            let written: Vec<String> = words
                .iter()
                .map(|word| match word {
                    Word::Bare(word) => word.clone(),
                    Word::Quoted(word) => format!("{word:?}"),
                })
                .collect();
            Self::Unread(written.join(" "))
        })
    }

    fn known(words: &[Word]) -> Option<Self> {
        let mut reader = Reader(words);
        if reader.takes("load") {
            let dll = reader.dll()?;
            reader.word("at")?;
            let at = reader.number()?;
            let listed = match reader.bare()? {
                "listed" => true,
                "unlisted" => false,
                _ => return None,
            };
            return reader.end(Self::Load { dll, at, listed });
        }
        if reader.takes("code") {
            let memory = reader.bare()?.to_owned();
            let protect = reader.bare()?.to_owned();
            let (exec_size, size) = reader.bare()?.split_once('/')?;
            reader.word("start")?;
            // What its first bytes hash to: other at every run for code made as the game runs.
            reader.bare()?;
            let pe = reader.pe()?;
            return reader.end(Self::Code {
                memory,
                protect,
                exec_size: u64::from_str_radix(exec_size, 16).ok()?,
                size: u64::from_str_radix(size, 16).ok()?,
                pe,
            });
        }
        if reader.takes("over") {
            if reader.takes("unknown:") {
                let why: Vec<&str> = std::iter::from_fn(|| reader.bare()).collect();
                return reader.end(Self::Unseen(why.join(" ")));
            }
            let exe = reader.name()?;
            reader.word("class")?;
            let class = reader.name()?;
            let style = reader.hex()?;
            let (width, height) = reader.bare()?.split_once('x')?;
            reader.word("from")?;
            let home = if reader.takes("?") {
                Home::Unknown
            } else if reader.takes("windows") {
                Home::Windows
            } else {
                Home::At(reader.place()?)
            };
            return reader.end(Self::Over { exe, class, style, width: width.parse().ok()?, height: height.parse().ok()?, home });
        }
        if reader.takes("exe") {
            let place = reader.place()?;
            let name = reader.quoted()?.to_owned();
            let read = match reader.bare()? {
                "sha256" => FileRead::Hashed(reader.hashed()?),
                "too" => reader.word("big").map(|()| FileRead::TooBig)?,
                "unread" => FileRead::Unread,
                _ => return None,
            };
            return reader.end(Self::File { name, place, read });
        }
        let dll = reader.dll()?;
        reader.end(Self::Module(dll))
    }

    /// What makes two players' entries the same one: not where on the
    /// disk, when, or what differs at every run (a window's size, the
    /// first bytes of code made as the game runs).
    fn same(&self) -> String {
        match self {
            Self::Module(dll) => format!("module {:?}", (dll.place.folder, &dll.name, dll.image_size, dll.pe)),
            Self::Load { dll, listed, .. } => format!("load {:?}", (dll.place.folder, &dll.name, dll.image_size, dll.pe, listed)),
            Self::Code { memory, protect, exec_size, size, pe, .. } => format!("code {:?}", (memory, protect, exec_size, size, pe)),
            Self::Over { exe, class, style, home, .. } => {
                let home = match home {
                    Home::Unknown => None,
                    Home::Windows => Some(None),
                    Home::At(place) => Some(Some(place.folder)),
                };
                format!("over {:?}", (exe, class, style, home))
            }
            Self::Unseen(why) => format!("unseen {why:?}"),
            Self::File { name, place, read } => format!("file {:?}", (place.folder, name, read)),
            Self::Executable(file) => format!("executable {file:?}"),
            Self::CodeBytes(file) => format!("code bytes {file:?}"),
            Self::Unread(written) => format!("unread {written:?}"),
        }
    }
}

/// When in a match a game told a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    Loaded,
    Ended,
    Minute(u32),
    /// The two `sha256` lines: as the game connected.
    Connected,
}

/// A line of the log: whose game told it, in which match, and what.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Told {
    name: String,
    account: u32,
    match_id: String,
    moment: Moment,
    /// Entries the game counted: more than are here when it had more than a
    /// report holds.
    seen: usize,
    entries: Vec<Entry>,
}

impl Told {
    /// `<name> (account <id>), match <id>, <moment>, part <n>/<of> of <seen>
    /// entries: <entry> | <entry>`, or `..., executable|code sha256 <hex>
    /// size <bytes>`.
    fn of(text: &str) -> Option<Self> {
        let (name, rest) = text.split_once(" (account ")?;
        let (account, rest) = rest.split_once("), match ")?;
        let (match_id, rest) = rest.split_once(", ")?;
        let account = account.parse().ok()?;
        let told = |moment, seen, entries| Some(Self { name: name.to_owned(), account, match_id: match_id.to_owned(), moment, seen, entries });
        for (kind, entry) in [("executable sha256 ", Entry::Executable as fn(Hashed) -> Entry), ("code sha256 ", Entry::CodeBytes)] {
            if let Some(file) = rest.strip_prefix(kind) {
                let words = words(file)?;
                let mut reader = Reader(&words);
                let file = reader.hashed()?;
                return told(Moment::Connected, 1, vec![entry(reader.end(file)?)]);
            }
        }
        let (moment, rest) = rest.split_once(", part ")?;
        let moment = match moment {
            "loaded" => Moment::Loaded,
            "ended" => Moment::Ended,
            minute => Moment::Minute(minute.strip_prefix("minute ")?.parse().ok()?),
        };
        let (_part, rest) = rest.split_once(" of ")?;
        let (seen, list) = rest.split_once(" entries:")?;
        let words = words(list)?;
        let entries = if words.is_empty() {
            Vec::new()
        } else {
            words.split(|word| matches!(word, Word::Bare(bar) if bar == "|")).map(Entry::of).collect()
        };
        told(moment, seen.parse().ok()?, entries)
    }
}

/// Which players of the read have each entry.
pub(crate) struct Holders {
    of_entry: HashMap<String, HashSet<u32>>,
    players: HashSet<u32>,
}

impl Holders {
    /// Of the log's lines.
    pub(crate) fn of<'a>(lines: impl Iterator<Item = &'a str>) -> Self {
        let mut holders = Self { of_entry: HashMap::new(), players: HashSet::new() };
        for told in lines.filter_map(Told::of) {
            holders.players.insert(told.account);
            for entry in &told.entries {
                holders.of_entry.entry(entry.same()).or_default().insert(told.account);
            }
        }
        holders
    }

    fn with(&self, entry: &Entry) -> usize {
        self.of_entry.get(&entry.same()).map_or(0, HashSet::len)
    }

    /// Whether most players of the read have the entry.
    fn usual(&self, entry: &Entry) -> bool {
        self.with(entry) * 2 > self.players.len()
    }
}

/// A report as the page shows it, or a line that is none.
pub(crate) enum Shown {
    Report { at: String, told: Told },
    Line { at: String, text: String },
}

/// The lines (`(time, text)`, the newest first) as the page shows them: the
/// parts of one report, next to each other in the log, as one.
pub(crate) fn shown<'a>(lines: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<Shown> {
    let mut shown: Vec<Shown> = Vec::new();
    for (at, text) in lines {
        let Some(mut told) = Told::of(text) else {
            shown.push(Shown::Line { at: at.to_owned(), text: text.to_owned() });
            continue;
        };
        match shown.last_mut() {
            // The newest first: this part is the one before the last's.
            Some(Shown::Report { told: last, .. })
                if (last.account, &last.match_id, last.moment) == (told.account, &told.match_id, told.moment)
                    && told.moment != Moment::Connected =>
            {
                told.entries.append(&mut last.entries);
                last.entries = told.entries;
            }
            _ => shown.push(Shown::Report { at: at.to_owned(), told }),
        }
    }
    shown
}

impl Shown {
    /// Whether it tells anything but what most players of the read have.
    pub(crate) fn stands_out(&self, holders: &Holders) -> bool {
        match self {
            Self::Line { .. } => true,
            Self::Report { told, .. } => told.entries.is_empty() || told.entries.iter().any(|entry| !holders.usual(entry)),
        }
    }

    pub(crate) fn html(&self, holders: &Holders) -> String {
        let (at, told) = match self {
            Self::Line { at, text } => {
                return format!("<div class=report><p class=told>{}</p><p class=line>{}</p></div>", escape(at), escape(text));
            }
            Self::Report { at, told } => (at, told),
        };
        let moment = match told.moment {
            Moment::Loaded => "match loaded".to_owned(),
            Moment::Ended => "match ended".to_owned(),
            Moment::Minute(minute) => format!("minute {minute} of the match"),
            Moment::Connected => "joined the match".to_owned(),
        };
        let count = match (told.entries.len(), told.seen) {
            (here, seen) if seen > here => format!(", {here} of {seen} entries"),
            _ => String::new(),
        };
        let head = format!(
            "<p class=told><a href=\"/admin?view=player&amp;who={}\">{}</a> <small>#{}</small> · {moment} · {} · match {}{count}</p>",
            told.account,
            escape(&told.name),
            told.account,
            escape(at),
            escape(&told.match_id),
        );
        if told.entries.is_empty() {
            // A minute's report tells the windows over the game alone.
            return format!("<div class=report>{head}<p class=empty>No window over the game any more.</p></div>");
        }
        // Each entry once, and a DLL's load says it is in the game too.
        let mut entries: Vec<(usize, &Entry)> = Vec::new();
        for entry in &told.entries {
            let loaded = |dll: &Dll| {
                told.entries.iter().any(|other| matches!(other, Entry::Load { dll: loaded, listed: true, .. } if loaded == dll))
            };
            let told_already =
                entries.iter().any(|(_, other)| *other == entry) || matches!(entry, Entry::Module(dll) if loaded(dll));
            if !told_already {
                entries.push((holders.with(entry), entry));
            }
        }
        entries.sort_by_key(|(with, _)| *with);
        let table = |entries: &[(usize, &Entry)]| {
            let rows: String = entries
                .iter()
                .map(|(with, entry)| {
                    let [what, name, place, details] = entry.cells();
                    format!(
                        "<tr><td>{what}</td><td class=name>{name}</td><td>{place}</td><td>{details}</td><td>{with} of {}</td></tr>",
                        holders.players.len()
                    )
                })
                .collect();
            format!(
                "<div class=scroll><table class=entries>\
                 <tr><th>What</th><th>Name</th><th>Where</th><th>Details</th><th>Players</th></tr>{rows}</table></div>"
            )
        };
        // What most players of the read have is folded away: the rest is
        // what the report is read for.
        let usual = entries.partition_point(|(_, entry)| !holders.usual(entry));
        let (rare, usual) = entries.split_at(usual);
        let rare = if rare.is_empty() { String::new() } else { table(rare) };
        let usual = match usual.len() {
            0 => String::new(),
            count => format!(
                "<details><summary>{count} {} most players have</summary>{}</details>",
                if count == 1 { "entry" } else { "entries" },
                table(usual)
            ),
        };
        format!("<div class=report>{head}{rare}{usual}</div>")
    }
}

impl Entry {
    /// The cells of its row: what it is, its name, where, and the rest.
    fn cells(&self) -> [String; 4] {
        let none = || "-".to_owned();
        match self {
            Self::Module(dll) => ["DLL loaded with the game".to_owned(), escape(&dll.name), dll.place.html(), dll.details()],
            Self::Load { dll, at, listed } => {
                let when = match at {
                    0 => "at the start".to_owned(),
                    at => format!("{}:{:02} after the start", at / 60, at % 60),
                };
                let gone = if *listed { "" } else { ", no longer in the game's list" };
                [format!("DLL loaded {when}{gone}"), escape(&dll.name), dll.place.html(), dll.details()]
            }
            Self::Code { memory, protect, exec_size, size, pe } => {
                let memory = match memory.as_str() {
                    "private" => "private memory",
                    "mapped" => "a mapped file",
                    "image" => "an image not in the game's list",
                    other => other,
                };
                let protect = match protect.as_str() {
                    "x" => "execute only",
                    "rx" => "read and execute",
                    "rwx" => "read, write and execute",
                    "wcx" => "copy on write, execute",
                    other => other,
                };
                let within = if exec_size == size { String::new() } else { format!(" in {}", bytes(*size)) };
                let mut details = format!("{} of code{within}, {}", bytes(*exec_size), escape(protect));
                if let Some(pe) = pe {
                    details += &format!(", starts with a program file's header (build {:08x})", pe.stamp);
                }
                ["Code outside any DLL".to_owned(), none(), escape(memory), details]
            }
            Self::Over { exe, class, style, width, height, home } => {
                let how: Vec<&str> = [(0x8_0000, "see-through"), (0x20, "click-through"), (0x800_0000, "never active"), (0x80, "tool window")]
                    .into_iter()
                    .filter(|(bit, _)| style & bit != 0)
                    .map(|(_, word)| word)
                    .collect();
                let home = match home {
                    Home::Unknown => "unknown".to_owned(),
                    Home::Windows => "Windows folder".to_owned(),
                    Home::At(place) => place.html(),
                };
                let class = class.as_deref().map_or_else(String::new, |class| format!("window class {}, ", escape(class)));
                let how = if how.is_empty() { String::new() } else { format!(", {}", how.join(", ")) };
                [
                    "Window over the game".to_owned(),
                    exe.as_deref().map_or_else(|| "unknown".to_owned(), escape),
                    home,
                    format!("{class}{width}×{height}{how}"),
                ]
            }
            Self::Unseen(why) => ["Windows over the game not seen".to_owned(), none(), none(), escape(why)],
            Self::File { name, place, read } => {
                let details = match read {
                    FileRead::Hashed(file) => file.html(),
                    FileRead::TooBig => "over 16 MB, not read".to_owned(),
                    FileRead::Unread => "could not be read".to_owned(),
                };
                ["File of a window's program".to_owned(), escape(name), place.html(), details]
            }
            Self::Executable(file) => ["Game executable".to_owned(), none(), none(), file.html()],
            Self::CodeBytes(file) => ["Code outside any DLL, its bytes kept".to_owned(), none(), none(), file.html()],
            Self::Unread(written) => [escape(written), none(), none(), none()],
        }
    }
}

impl Place {
    fn html(&self) -> String {
        let below = |folder: &str| match self.dir.as_str() {
            "" => folder.to_owned(),
            dir => format!("{folder}\\{}", escape(dir)),
        };
        match self.folder {
            Folder::Game => below("game folder"),
            Folder::Temp => below("temporary folder"),
            Folder::Other if self.dir.is_empty() => "unknown".to_owned(),
            Folder::Other => escape(&self.dir),
        }
    }
}

impl Dll {
    fn details(&self) -> String {
        match self.pe {
            Some(pe) => format!("{}, build {:08x}", bytes(self.image_size), pe.stamp),
            None => bytes(self.image_size),
        }
    }
}

impl Hashed {
    fn html(&self) -> String {
        format!("{}, SHA-256 <code>{}</code>", bytes(self.size), escape(&self.sha256))
    }
}

/// A size in the unit that reads shortest.
fn bytes(size: u64) -> String {
    match size {
        0..1024 => format!("{size} B"),
        1024..1_048_576 => format!("{} KB", size / 1024),
        _ => format!("{:.1} MB", size as f64 / 1_048_576.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The match server's own example of a line (`a_module_part_is_one_line`).
    const LINE: &str = "Ivan (account 7), match 0x80000001, ended, part 1/1 of 7 entries: \
        over \"overlay.exe\" class \"Overlay\" 800a8 1280x720 from other in \"C:\\\\Users\\\\*\\\\Downloads\" \
        | over \"explorer.exe\" class ? 88 1280x40 from windows \
        | over unknown: game window not in the order \
        | exe other in \"C:\\\\Users\\\\*\\\\Downloads\" \"overlay.exe\" sha256 abababababababababababababababababababababababababababababababab size 4321 \
        | exe game \"big.exe\" too big \
        | other in \"C:\\\\Users\\\\*\\\\Downloads\" \"extra.dll\" 12000 pe - \
        | load temp \"added.dll\" 7000 pe 4b4b4321/0 at 311 unlisted";

    #[test]
    fn a_line_reads_back_into_its_entries() {
        let downloads = Place { folder: Folder::Other, dir: "C:\\Users\\*\\Downloads".to_owned() };
        let told = Told::of(LINE).unwrap();
        assert_eq!((told.name.as_str(), told.account, told.match_id.as_str(), told.moment, told.seen), ("Ivan", 7, "0x80000001", Moment::Ended, 7));
        assert_eq!(
            told.entries,
            [
                Entry::Over { exe: Some("overlay.exe".to_owned()), class: Some("Overlay".to_owned()), style: 0x8_00a8, width: 1280, height: 720, home: Home::At(downloads.clone()) },
                Entry::Over { exe: Some("explorer.exe".to_owned()), class: None, style: 0x88, width: 1280, height: 40, home: Home::Windows },
                Entry::Unseen("game window not in the order".to_owned()),
                Entry::File { name: "overlay.exe".to_owned(), place: downloads.clone(), read: FileRead::Hashed(Hashed { sha256: "ab".repeat(32), size: 4321 }) },
                Entry::File { name: "big.exe".to_owned(), place: Place { folder: Folder::Game, dir: String::new() }, read: FileRead::TooBig },
                Entry::Module(Dll { place: downloads, name: "extra.dll".to_owned(), image_size: 0x1_2000, pe: None }),
                Entry::Load {
                    dll: Dll { place: Place { folder: Folder::Temp, dir: String::new() }, name: "added.dll".to_owned(), image_size: 0x7000, pe: Some(Pe { stamp: 0x4b4b_4321, checksum: 0 }) },
                    at: 311,
                    listed: false,
                },
            ]
        );
        // The other lines of the log, and what is none of them.
        let executable = Told::of(&format!("Ivan (account 7), match 0x1, executable sha256 {} size 9", "cd".repeat(32))).unwrap();
        assert_eq!(executable.entries, [Entry::Executable(Hashed { sha256: "cd".repeat(32), size: 9 })]);
        assert_eq!(Told::of("Ivan (account 7), match 0x1, minute 2, part 1/1 of 0 entries: ").unwrap().entries, []);
        assert_eq!(
            Told::of("Ivan (account 7), match 0x1, loaded, part 1/1 of 1 entries: something new 12").unwrap().entries,
            [Entry::Unread("something new 12".to_owned())]
        );
        assert!(Told::of("srp started").is_none());
    }

    #[test]
    fn a_reports_parts_are_one_report_with_what_most_players_have_folded_away() {
        let lines = [
            ("2026-12-09 23:32:29", "Ann (account 2), match 0x5, loaded, part 2/2 of 3 entries: load other in \"C:\\\\Tools\" \"rare.dll\" 1000 pe - at 75 listed"),
            ("2026-12-09 23:32:29", "Ann (account 2), match 0x5, loaded, part 1/2 of 3 entries: game \"voice.dll\" d4000 pe - | code private rx 1000/a000 start 348f7ee2 pe -"),
            ("2026-12-09 23:30:00", "Bob (account 3), match 0x5, loaded, part 1/1 of 2 entries: game \"voice.dll\" d4000 pe - | load game \"voice.dll\" d4000 pe - at 0 listed"),
            ("2026-12-09 23:29:00", "srp started"),
        ];
        let holders = Holders::of(lines.iter().map(|(_, text)| *text));
        let shown = shown(lines.iter().copied());
        assert_eq!(shown.len(), 3);
        // Ann's two parts: what she alone has, then what both have, folded.
        let ann = shown[0].html(&holders);
        let (rare, usual) = ann.split_once("<details><summary>1 entry most players have</summary>").expect(&ann);
        assert!(rare.contains("<td>DLL loaded 1:15 after the start</td><td class=name>rare.dll</td><td>C:\\Tools</td><td>4 KB</td><td>1 of 2</td>"), "{ann}");
        assert!(rare.contains("<td>4 KB of code in 40 KB, read and execute</td><td>1 of 2</td>"), "{ann}");
        assert!(usual.contains("<td>DLL loaded with the game</td><td class=name>voice.dll</td><td>game folder</td><td>848 KB</td><td>2 of 2</td>"), "{ann}");
        // Bob's DLL once: its load says it is in the game.
        let bob = shown[1].html(&holders);
        assert_eq!(bob.matches("voice.dll").count(), 1, "{bob}");
        assert!(bob.contains("<td>DLL loaded at the start</td>"), "{bob}");
        assert!(shown[2].html(&holders).contains("<p class=line>srp started</p>"));
        // A report of nothing else is one the page can leave out.
        let carl = super::shown([("2026-12-09 23:28:00", "Carl (account 4), match 0x5, loaded, part 1/1 of 1 entries: game \"voice.dll\" d4000 pe -")].into_iter());
        assert!(!carl[0].stands_out(&holders) && shown.iter().all(|shown| shown.stands_out(&holders)));
    }
}
