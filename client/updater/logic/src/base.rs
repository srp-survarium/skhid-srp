//! The base: the one `resources.db` a release's game mounts in the place of
//! the game's own db with a long row of patches over it
//! (`client/updater/README.md`, "The base").
//!
//! A release may name a base (`release/base.tsv`): one archive that holds
//! what the game's own `resources.db` and the patches up to a revision
//! show together, each file once ([`crate::compact`]). The players' ZIP
//! then brings `updater_skhid.base` beside the updater, which says what
//! the base is and what it is made of:
//!
//! ```text
//! skhid-base 2
//! revision 88
//! from 6285533906
//! {"sha256": "<64 hex>", "size": 17331619829, "urls": ["http://203.0.113.5/resources.db.base_88"]}
//! {"patch_12": {"sha256": "<64 hex>", "urls": ["http://203.0.113.5/resources.db.patch_12"]}, ...}
//! {"patch_12": {"sha256": "<64 hex>", "size": 86199749}, ...}
//! leave-out projects/v069d_level_01/
//! leave-out textures/v069d_rudnya/
//! ```
//!
//! `revision`: the last patch revision whose files the base holds; the
//! patches the server lists go over it and have higher numbers. `from`:
//! the size of the game's own `resources.db`. Then the base's file as
//! `GET /game` gives the game's archive ([`crate::patches::parse_game`]),
//! the patches it is made of as `GET /patches` lists patches
//! ([`crate::patches::parse_list`]) and their sizes as `GET /patch-sizes`
//! gives them ([`crate::patches::parse_sizes`]), a line each.
//! Then a `leave-out` line for each rule of what the base leaves out of
//! them ([`LeaveOut`]: a path, or a folder with its `/`), none or more:
//! the same rules make the same file of the same archives.
//!
//! A player who has the game's own db is not sent the base: the updater
//! makes it of the files in the folder ([`Way::Compact`]), and takes it
//! only with the SHA-256 named here. A folder without the db (a new
//! player's) downloads it ([`Way::Download`]).
//!
//! Without the file there is no base: the game's own db with its patches,
//! as before (a local build).

use alloc::string::String;
use alloc::vec::Vec;

use crate::checked::{Identity, RECHECK_AFTER};
use crate::compact::LeaveOut;
use crate::patches::{Download, List, ListError, Sizes, parse_game, parse_list, parse_sizes};
use crate::sha256::{from_hex, to_hex};

/// Beside the updater, a file of the players' ZIP.
pub const FILE: &str = "updater_skhid.base";
/// The longest file taken: three lists and the most leave-out rules.
pub const MAX_FILE: usize =
    3 * crate::patches::MAX_LIST + crate::compact::LeaveOut::MOST * (LEAVE_OUT.len() + crate::compact::MAX_PATH + 2);
/// The line of a leave-out rule: this, then the rule.
const LEAVE_OUT: &str = "leave-out ";
const HEADER: &str = "skhid-base 2";

/// The base a release names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    /// The last patch revision whose files it holds.
    pub revision: u8,
    /// Its file: checksum, size and addresses.
    pub file: Download,
    /// What it is made of: the game's own db, told by its size, ...
    pub db_size: u64,
    /// ... and these patches over it, each with its size.
    pub patches: List,
    pub sizes: Sizes,
    /// What it leaves out of them although they have it: the files no game
    /// loads any more (`release/content.tsv`'s `drop` rows).
    pub leave_out: LeaveOut,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BaseError {
    /// Not the six lines above, then the leave-out lines.
    Form,
    /// A leave-out rule that is none, or one twice.
    LeaveOut,
    /// A revision that is no patch revision, or a size that is none.
    Number,
    /// One of the three lists, by its line (4 to 6).
    List(usize, ListError),
    /// A patch above the base's revision, or one without its size.
    Patch(u8),
}

impl Base {
    /// The base while it is made or downloaded, in the game folder:
    /// `.skhid-base.<sha256>.part`, a name the game does not mount. The
    /// SHA-256 ties its bytes to this one base.
    pub fn part_name(&self) -> String {
        let hex = to_hex(&self.file.sha256);
        alloc::format!("{PART_PREFIX}{}{PART_SUFFIX}", core::str::from_utf8(&hex).expect("hex"))
    }

    /// The bytes of the patches it is made of.
    pub fn patches_size(&self) -> u64 {
        self.patches.patches.iter().filter_map(|patch| self.sizes.of(patch)).sum()
    }
}

/// The parts of bases in the game folder ([`Base::part_name`]).
pub const PART_PATTERN: &str = ".skhid-base.*";
const PART_PREFIX: &str = ".skhid-base.";
const PART_SUFFIX: &str = ".part";

fn number(line: &str, word: &str) -> Result<u64, BaseError> {
    let digits = line
        .strip_prefix(word)
        .and_then(|rest| rest.strip_prefix(' '))
        .ok_or(BaseError::Form)?;
    if digits.is_empty() || digits.len() > 19 || digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BaseError::Number);
    }
    digits.parse().map_err(|_| BaseError::Number)
}

/// Reads `updater_skhid.base`. Anything but the whole form is no base.
pub fn parse(bytes: &[u8]) -> Result<Base, BaseError> {
    if bytes.len() > MAX_FILE {
        return Err(BaseError::Form);
    }
    let text = core::str::from_utf8(bytes).map_err(|_| BaseError::Form)?;
    let lines: Vec<&str> = text
        .strip_suffix('\n')
        .ok_or(BaseError::Form)?
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let [header, revision, from, file, patches, sizes, ref rules @ ..] = lines[..] else {
        return Err(BaseError::Form);
    };
    let rules: Vec<String> = rules
        .iter()
        .map(|line| line.strip_prefix(LEAVE_OUT).map(String::from).ok_or(BaseError::Form))
        .collect::<Result<_, _>>()?;
    if header != HEADER {
        return Err(BaseError::Form);
    }
    let revision = u8::try_from(number(revision, "revision")?).map_err(|_| BaseError::Number)?;
    let base = Base {
        revision,
        db_size: number(from, "from")?,
        file: parse_game(file.as_bytes()).map_err(|error| BaseError::List(4, error))?,
        patches: parse_list(patches.as_bytes()).map_err(|error| BaseError::List(5, error))?,
        sizes: parse_sizes(sizes.as_bytes()).map_err(|error| BaseError::List(6, error))?,
        leave_out: LeaveOut::new(rules).map_err(|_| BaseError::LeaveOut)?,
    };
    match base
        .patches
        .patches
        .iter()
        .find(|patch| patch.number > revision || base.sizes.of(patch).is_none())
    {
        Some(patch) => Err(BaseError::Patch(patch.number)),
        None => Ok(base),
    }
}

/// What `game\resources.db` is, as the step found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Db {
    /// No such file.
    Missing,
    /// The base: by the record of its hash, or hashed now.
    Base,
    /// Another file, of this size.
    Other(u64),
}

/// How the base gets into its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It is there.
    InPlace,
    /// The folder has the game's own db: the patches the base is made of
    /// are completed, and the base is made of them here.
    Compact,
    /// It is downloaded: there is nothing to make it of, more of that
    /// would have to be downloaded than the base itself, or a patch of it
    /// that is not here is no longer offered.
    Download,
}

/// What the folder lacks of the patches the base is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lacks {
    /// These bytes (their sizes), downloaded from their addresses before
    /// the base is made here; 0: every one is here.
    Bytes(u64),
    /// This patch, which is no longer offered (its row has no address: the
    /// release retired it): the base is downloaded whole, never made.
    Retired(u8),
}

impl Lacks {
    /// The bytes to download before the base is made here.
    pub fn bytes(self) -> u64 {
        match self {
            Self::Bytes(bytes) => bytes,
            Self::Retired(_) => 0,
        }
    }
}

/// What the folder lacks, `here` saying each patch's size in the folder
/// (none: not there).
pub fn lacks(base: &Base, here: impl Fn(&crate::patches::Patch) -> Option<u64>) -> Lacks {
    let mut bytes = 0u64;
    for patch in &base.patches.patches {
        let Some(size) = base.sizes.of(patch) else { continue };
        if here(patch) == Some(size) {
            continue;
        }
        if patch.addresses.is_empty() {
            return Lacks::Retired(patch.number);
        }
        bytes = bytes.saturating_add(size);
    }
    Lacks::Bytes(bytes)
}

/// The way: made here when the folder has the game's own db and less of
/// the patches is to be downloaded than the base, none of them retired.
pub fn way(db: Db, base: &Base, lacks: Lacks) -> Way {
    match (db, lacks) {
        (Db::Base, _) => Way::InPlace,
        (Db::Other(size), Lacks::Bytes(missing)) if size == base.db_size && missing < base.file.size => Way::Compact,
        (Db::Other(_) | Db::Missing, _) => Way::Download,
    }
}

/// Left free on the game's drive after the base is made or downloaded.
pub const MARGIN: u64 = 1 << 30;

/// The game's drive as the step finds it, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disk {
    pub free: u64,
    /// The base's part an earlier run left: a compaction writes over it, a
    /// download goes on from it (a compaction's bytes are the base's).
    pub part: u64,
    /// The patches the base is made of that the folder lacks: downloaded
    /// before it is made here.
    pub missing: u64,
    /// The old resources: `resources.db` and every `resources.db.patch_<n>`
    /// in the folder.
    pub old: u64,
}

/// Whether the way the base takes fits on the drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    Fits,
    /// `more` bytes are to be freed for it. `download`: the base's bytes
    /// still to download, when deleting the old resources makes room for
    /// that download; the player chooses.
    Short { more: u64, download: Option<u64> },
}

/// Made here, the base needs its size, the missing patches and the margin
/// beside what is there (the part is written over). Downloaded, its size
/// less the part's bytes and the margin. A player of the release before has
/// the stock db and every patch (28.1 GB at revision 87 for a base of 17.3
/// GB), so deleting them always makes room for the download; a folder with
/// fewer patches (releases skipped, a deletion broken off) may not have
/// that much: then it is to be freed by the player alone.
pub fn room(way: Way, base: &Base, disk: Disk) -> Room {
    let download = base.file.size.saturating_sub(disk.part).saturating_add(MARGIN);
    let needed = match way {
        Way::InPlace => return Room::Fits,
        Way::Compact => base
            .file
            .size
            .saturating_add(disk.missing)
            .saturating_add(MARGIN)
            .saturating_sub(disk.part),
        Way::Download => download,
    };
    if disk.free >= needed {
        return Room::Fits;
    }
    Room::Short {
        more: needed - disk.free,
        download: (disk.free.saturating_add(disk.old) >= download)
            .then(|| base.file.size.saturating_sub(disk.part)),
    }
}

/// `bytes` in GB with one decimal, rounded up, with the language's mark.
fn gigabytes(bytes: u64, comma: bool) -> String {
    let tenths = (u128::from(bytes) * 10).div_ceil(1 << 30);
    alloc::format!("{}{}{}", tenths / 10, if comma { ',' } else { '.' }, tenths % 10)
}

/// The box of [`Room::Short`] in the game's language, every one the
/// launcher has (`crate::replay::LANGUAGES` order; English for an unknown
/// one), for the drive of the game folder. With `download` (the old
/// resources' bytes, the download's) its buttons are Windows' Cancel, Try
/// Again and Continue: free the space and try again, or continue to delete
/// and download; else Retry and Cancel.
pub fn short_words(language: Option<u32>, folder: &str, more: u64, download: Option<(u64, u64)>) -> String {
    let drive = crate::disk::drive(folder);
    let language = language.filter(|&n| (n as usize) < crate::replay::LANGUAGES.len()).unwrap_or(0);
    let more = gigabytes(more, language != 0);
    let Some((old, size)) = download else {
        return match language {
            1 => alloc::format!("Для подготовки ресурсов игры на диске {drive} нужно ещё {more} ГБ свободного места. Освободите его и повторите попытку. До этого игра не запустится."),
            2 => alloc::format!("Для підготовки ресурсів гри на диску {drive} потрібно ще {more} ГБ вільного місця. Звільніть його і повторіть спробу. Доти гра не запуститься."),
            3 => alloc::format!("Für die Ressourcen des Spiels fehlen auf Laufwerk {drive} noch {more} GB freier Speicherplatz. Gib ihn frei und versuche es erneut. Bis dahin startet das Spiel nicht."),
            4 => alloc::format!("Do przygotowania zasobów gry brakuje {more} GB wolnego miejsca na dysku {drive}. Zwolnij je i spróbuj ponownie. Do tego czasu gra się nie uruchomi."),
            5 => alloc::format!("Za pripremu resursa igre potrebno je još {more} GB slobodnog prostora na disku {drive}. Oslobodite ga i pokušajte ponovo. Do tada se igra neće pokrenuti."),
            6 => alloc::format!("Pro přípravu herních prostředků je na disku {drive} potřeba ještě {more} GB volného místa. Uvolněte je a zkuste to znovu. Do té doby se hra nespustí."),
            7 => alloc::format!("A játék erőforrásainak előkészítéséhez még {more} GB szabad hely kell a(z) {drive} meghajtón. Szabadítsa fel, majd próbálja újra. Addig a játék nem indul el."),
            8 => alloc::format!("Pelin resurssien valmisteluun tarvitaan vielä {more} Gt vapaata tilaa asemalla {drive}. Vapauta sitä ja yritä uudelleen. Siihen asti peli ei käynnisty."),
            9 => alloc::format!("Для падрыхтоўкі рэсурсаў гульні на дыску {drive} патрэбна яшчэ {more} ГБ вольнага месца. Вызваліце яго і паспрабуйце зноў. Да гэтага гульня не запусціцца."),
            10 => alloc::format!("Za pripremu resursa igre potrebno je još {more} GB slobodnog prostora na disku {drive}. Oslobodite ga i pokušajte ponovno. Do tada se igra neće pokrenuti."),
            11 => alloc::format!("Para preparar os recursos do jogo, são necessários mais {more} GB de espaço livre na unidade {drive}. Libere-o e tente novamente. Até lá, o jogo não será iniciado."),
            _ => alloc::format!("Preparing the game's resources needs {more} GB more free space on drive {drive}. Free it, then try again. PLAY stays off until then."),
        };
    };
    let (old, size) = (gigabytes(old, language != 0), gigabytes(size, language != 0));
    match language {
        1 => alloc::format!("Для подготовки ресурсов игры на диске {drive} нужно ещё {more} ГБ свободного места. Освободите его и повторите попытку, или продолжите: старые ресурсы (game\\resources.db и патчи, {old} ГБ) будут удалены и вместо этого скачано {size} ГБ. До этого игра не запустится."),
        2 => alloc::format!("Для підготовки ресурсів гри на диску {drive} потрібно ще {more} ГБ вільного місця. Звільніть його і повторіть спробу, або продовжте: старі ресурси (game\\resources.db і патчі, {old} ГБ) буде видалено, а натомість завантажено {size} ГБ. Доти гра не запуститься."),
        3 => alloc::format!("Für die Ressourcen des Spiels fehlen auf Laufwerk {drive} noch {more} GB freier Speicherplatz. Gib ihn frei und versuche es erneut, oder fahre fort: Die alten Ressourcen (game\\resources.db und Patches, {old} GB) werden gelöscht und stattdessen {size} GB heruntergeladen. Bis dahin startet das Spiel nicht."),
        4 => alloc::format!("Do przygotowania zasobów gry brakuje {more} GB wolnego miejsca na dysku {drive}. Zwolnij je i spróbuj ponownie albo kontynuuj: stare zasoby (game\\resources.db i łatki, {old} GB) zostaną usunięte, a zamiast tego zostanie pobrane {size} GB. Do tego czasu gra się nie uruchomi."),
        5 => alloc::format!("Za pripremu resursa igre potrebno je još {more} GB slobodnog prostora na disku {drive}. Oslobodite ga i pokušajte ponovo, ili nastavite: stari resursi (game\\resources.db i zakrpe, {old} GB) biće obrisani, a umesto toga biće preuzeto {size} GB. Do tada se igra neće pokrenuti."),
        6 => alloc::format!("Pro přípravu herních prostředků je na disku {drive} potřeba ještě {more} GB volného místa. Uvolněte je a zkuste to znovu, nebo pokračujte: staré prostředky (game\\resources.db a záplaty, {old} GB) budou smazány a místo toho se stáhne {size} GB. Do té doby se hra nespustí."),
        7 => alloc::format!("A játék erőforrásainak előkészítéséhez még {more} GB szabad hely kell a(z) {drive} meghajtón. Szabadítsa fel, majd próbálja újra, vagy folytassa: a régi erőforrások (game\\resources.db és a javítások, {old} GB) törlődnek, és helyettük {size} GB töltődik le. Addig a játék nem indul el."),
        8 => alloc::format!("Pelin resurssien valmisteluun tarvitaan vielä {more} Gt vapaata tilaa asemalla {drive}. Vapauta sitä ja yritä uudelleen, tai jatka: vanhat resurssit (game\\resources.db ja korjaukset, {old} Gt) poistetaan ja niiden sijaan ladataan {size} Gt. Siihen asti peli ei käynnisty."),
        9 => alloc::format!("Для падрыхтоўкі рэсурсаў гульні на дыску {drive} патрэбна яшчэ {more} ГБ вольнага месца. Вызваліце яго і паспрабуйце зноў, або працягніце: старыя рэсурсы (game\\resources.db і патчы, {old} ГБ) будуць выдалены, а замест іх спампавана {size} ГБ. Да гэтага гульня не запусціцца."),
        10 => alloc::format!("Za pripremu resursa igre potrebno je još {more} GB slobodnog prostora na disku {drive}. Oslobodite ga i pokušajte ponovno ili nastavite: stari resursi (game\\resources.db i zakrpe, {old} GB) bit će izbrisani, a umjesto toga preuzet će se {size} GB. Do tada se igra neće pokrenuti."),
        11 => alloc::format!("Para preparar os recursos do jogo, são necessários mais {more} GB de espaço livre na unidade {drive}. Libere-o e tente novamente, ou continue: os recursos antigos (game\\resources.db e seus patches, {old} GB) serão excluídos e, em vez disso, {size} GB serão baixados. Até lá, o jogo não será iniciado."),
        _ => alloc::format!("Preparing the game's resources needs {more} GB more free space on drive {drive}. Free it, then try again; or continue: the old resources (game\\resources.db and its patches, {old} GB) are deleted and {size} GB downloaded instead. PLAY stays off until then."),
    }
}

/// The record of the base's last hash, `updater_skhid.base.checked` beside
/// the updater: the quick check of [`crate::checked`], for the one file.
///
/// ```text
/// skhid-base-checked 1 <sha256> <size> <written> <volume> <index> <hashed>
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub sha256: [u8; 32],
    pub identity: Identity,
    /// When it was hashed (100 ns since 1601).
    pub hashed: u64,
}

pub const CHECKED_FILE: &str = "updater_skhid.base.checked";
const CHECKED_HEADER: &str = "skhid-base-checked 1";

impl Checked {
    /// Whether the file counts as the base `sha256` without a read: it is
    /// `identity` as when it was hashed, with that SHA-256 then, less than
    /// a week ago.
    pub fn still(&self, sha256: &[u8; 32], identity: &Identity, now: u64) -> bool {
        identity.usable()
            && self.identity == *identity
            && self.sha256 == *sha256
            && self.hashed <= now
            && now - self.hashed < RECHECK_AFTER
    }

    pub fn write(&self) -> Vec<u8> {
        let id = &self.identity;
        alloc::format!(
            "{CHECKED_HEADER} {} {} {} {} {} {}\r\n",
            String::from_utf8_lossy(&to_hex(&self.sha256)),
            id.size,
            id.written,
            id.volume,
            id.index,
            self.hashed
        )
        .into_bytes()
    }

    /// Anything but a whole record is none.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut words = text.trim_end_matches(['\r', '\n']).strip_prefix(CHECKED_HEADER)?.split(' ');
        let decimal = |word: Option<&str>| {
            let word = word?;
            (!word.is_empty() && word.len() <= 20 && word.bytes().all(|c| c.is_ascii_digit()))
                .then(|| word.parse::<u64>().ok())
                .flatten()
        };
        if words.next() != Some("") {
            return None;
        }
        let checked = Self {
            sha256: from_hex(words.next()?.as_bytes())?,
            identity: Identity {
                size: decimal(words.next())?,
                written: decimal(words.next())?,
                volume: u32::try_from(decimal(words.next())?).ok()?,
                index: decimal(words.next())?,
            },
            hashed: decimal(words.next())?,
        };
        words.next().is_none().then_some(checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checked::SECOND;

    const SHA: &str = "2b771e4b2040707434bb17aa27b1965aacba2ca355eb38634f504b61d6c8fab3";
    const OTHER: &str = "60a69dcc6b661d09c3143fb74d6806f6f1ba6d465af3c29bfa669a58ce9a404c";

    fn file(patches: &str, sizes: &str) -> String {
        alloc::format!(
            "skhid-base 2\nrevision 88\nfrom 6285533906\n\
             {{\"sha256\": \"{SHA}\", \"size\": 17331619829, \"urls\": [\"http://203.0.113.5/resources.db.base_88\"]}}\n\
             {patches}\n{sizes}\n"
        )
    }

    fn good() -> String {
        file(
            &alloc::format!(
                "{{\"patch_12\": {{\"sha256\": \"{SHA}\", \"urls\": [\"http://203.0.113.5/p12\"]}}, \
                 \"patch_88\": {{\"sha256\": \"{OTHER}\", \"urls\": [\"http://203.0.113.5/p88\", \"https://mirror.example/p88\"]}}}}"
            ),
            &alloc::format!(
                "{{\"patch_12\": {{\"sha256\": \"{SHA}\", \"size\": 86199749}}, \
                 \"patch_88\": {{\"sha256\": \"{OTHER}\", \"size\": 1570000000}}}}"
            ),
        )
    }

    #[test]
    fn the_file_names_the_base_and_what_it_is_made_of() {
        let base = parse(good().as_bytes()).unwrap();
        assert_eq!(base.revision, 88);
        assert_eq!(base.db_size, 6_285_533_906);
        assert_eq!(base.file.size, 17_331_619_829);
        assert_eq!(base.file.sha256, from_hex(SHA.as_bytes()).unwrap());
        assert_eq!(base.file.addresses.len(), 1);
        let numbers: Vec<u8> = base.patches.patches.iter().map(|patch| patch.number).collect();
        assert_eq!(numbers, [12, 88]);
        assert_eq!(base.patches.patches[1].addresses.len(), 2);
        assert_eq!(base.patches_size(), 86_199_749 + 1_570_000_000);
        assert_eq!(base.part_name(), alloc::format!(".skhid-base.{SHA}.part"));
        // Windows line ends read the same.
        assert_eq!(parse(good().replace('\n', "\r\n").as_bytes()).unwrap(), base);
    }

    #[test]
    fn the_file_as_the_release_writes_it_is_read() {
        // release/lib.sh base_file_text, of a base of two patches (jq's
        // lists: no spaces) and two leave-out rules.
        let base = parse(include_bytes!("../tests/data/updater_skhid.base")).unwrap();
        assert_eq!((base.revision, base.db_size, base.file.size), (202, 4000, 5000));
        assert_eq!(base.file.addresses.len(), 2);
        assert_eq!(base.patches_size(), 300);
        assert_eq!(base.patches.patches[1].addresses[1].text, "https://m/p202");
        assert_eq!(base.leave_out.rules(), ["projects/v069d_level_01/", "a b/c.material"]);
    }

    #[test]
    fn anything_else_is_no_base() {
        let good = good();
        assert_eq!(parse(b""), Err(BaseError::Form));
        assert_eq!(parse(good.trim_end().as_bytes()), Err(BaseError::Form));
        assert_eq!(parse(alloc::format!("{good}more\n").as_bytes()), Err(BaseError::Form));
        assert_eq!(parse(good.replace("skhid-base 2", "skhid-base 3").as_bytes()), Err(BaseError::Form));
        for (from, to) in [
            ("revision 88", "revision 0"),
            ("revision 88", "revision 256"),
            ("revision 88", "revision 088"),
            ("from 6285533906", "from 0"),
            ("from 6285533906", "from -1"),
        ] {
            assert_eq!(parse(good.replace(from, to).as_bytes()), Err(BaseError::Number), "{to}");
        }
        assert_eq!(parse(good.replace("from ", "of ").as_bytes()), Err(BaseError::Form));
        // A patch above the base's revision, and one without its size.
        assert_eq!(parse(good.replace("revision 88", "revision 87").as_bytes()), Err(BaseError::Patch(88)));
        let unsized_patch =
            good.replace(&alloc::format!(", \"patch_88\": {{\"sha256\": \"{OTHER}\", \"size\": 1570000000}}"), "");
        assert_eq!(parse(unsized_patch.as_bytes()), Err(BaseError::Patch(88)));
        // Each list is read by its own strict reader.
        assert!(matches!(parse(good.replace("\"urls\": [\"http://203.0.113.5/resources.db.base_88\"]", "\"urls\": []").as_bytes()), Err(BaseError::List(4, _))));
        assert!(matches!(parse(good.replace("\"patch_12\": {\"sha256\"", "\"patch_0\": {\"sha256\"").as_bytes()), Err(BaseError::List(5, _))));
    }

    #[test]
    fn the_way_follows_what_the_db_is() {
        let base = parse(good().as_bytes()).unwrap();
        assert_eq!(way(Db::Base, &base, Lacks::Bytes(0)), Way::InPlace);
        // A player of the release before, and one who skipped a release.
        assert_eq!(way(Db::Other(6_285_533_906), &base, Lacks::Bytes(0)), Way::Compact);
        assert_eq!(way(Db::Other(6_285_533_906), &base, Lacks::Bytes(1_570_000_000)), Way::Compact);
        // The game's own db and none of the patches: more to download than the base.
        assert_eq!(way(Db::Other(6_285_533_906), &base, Lacks::Bytes(23_000_000_000)), Way::Download);
        assert_eq!(way(Db::Other(17_331_619_829), &base, Lacks::Bytes(0)), Way::Download);
        assert_eq!(way(Db::Other(1), &base, Lacks::Bytes(0)), Way::Download);
        assert_eq!(way(Db::Missing, &base, Lacks::Bytes(0)), Way::Download);
    }

    #[test]
    fn a_retired_patch_not_here_means_the_download() {
        // patch_12 no longer offered (no address), patch_88 offered.
        let retired = good().replace("\"urls\": [\"http://203.0.113.5/p12\"]", "\"urls\": []");
        let base = parse(retired.as_bytes()).unwrap();
        let both = |patch: &crate::patches::Patch| base.sizes.of(patch);
        assert_eq!(lacks(&base, both), Lacks::Bytes(0));
        let no_88 = |patch: &crate::patches::Patch| (patch.number == 12).then(|| base.sizes.of(patch)).flatten();
        assert_eq!(lacks(&base, no_88), Lacks::Bytes(1_570_000_000));
        let no_12 = |patch: &crate::patches::Patch| (patch.number == 88).then(|| base.sizes.of(patch)).flatten();
        assert_eq!(lacks(&base, no_12), Lacks::Retired(12));
        // A damaged one (another size) is not here either.
        let short_12 = |patch: &crate::patches::Patch| Some(base.sizes.of(patch).unwrap() - 1);
        assert_eq!(lacks(&base, short_12), Lacks::Retired(12));
        let stock = Db::Other(6_285_533_906);
        assert_eq!(way(stock, &base, lacks(&base, both)), Way::Compact);
        assert_eq!(way(stock, &base, lacks(&base, no_88)), Way::Compact);
        assert_eq!(way(stock, &base, lacks(&base, no_12)), Way::Download);
    }

    #[test]
    fn the_leave_out_lines_are_its_rules() {
        let with = alloc::format!("{}leave-out projects/v069d_level_01/\nleave-out a b/c d.material\n", good());
        let base = parse(with.as_bytes()).unwrap();
        assert_eq!(base.leave_out.rules(), ["projects/v069d_level_01/", "a b/c d.material"]);
        assert!(parse(good().as_bytes()).unwrap().leave_out.rules().is_empty());
        let twice = alloc::format!("{}leave-out a/\nleave-out a/\n", good());
        assert_eq!(parse(twice.as_bytes()), Err(BaseError::LeaveOut));
        assert_eq!(parse(alloc::format!("{}leave-out ../a\n", good()).as_bytes()), Err(BaseError::LeaveOut));
        assert_eq!(parse(alloc::format!("{}leave a/\n", good()).as_bytes()), Err(BaseError::Form));
        assert_eq!(parse(good().replace("skhid-base 2", "skhid-base 1").as_bytes()), Err(BaseError::Form));
    }

    #[test]
    fn too_little_room_to_make_it_offers_the_download_when_deleting_makes_room() {
        const GB: u64 = 1 << 30;
        let base = parse(good().as_bytes()).unwrap();
        let size = base.file.size;
        // Revision 87's players: the stock db and every patch, 28.1 GB.
        let release_before = 28_144_603_447;
        let disk = |free, part, missing, old| Disk { free, part, missing, old };
        // Room: made here, nothing asked.
        assert_eq!(room(Way::Compact, &base, disk(size + MARGIN, 0, 0, release_before)), Room::Fits);
        assert_eq!(room(Way::InPlace, &base, disk(0, 0, 0, 0)), Room::Fits);
        // Too little: the bytes to free, and the download.
        assert_eq!(
            room(Way::Compact, &base, disk(size, 0, 0, release_before)),
            Room::Short { more: MARGIN, download: Some(size) }
        );
        // A player of the release before always has room once the old
        // files go, however little is free.
        for free in [0, GB, 10 * GB, size] {
            assert!(matches!(
                room(Way::Compact, &base, disk(free, 0, 0, release_before)),
                Room::Short { download: Some(_), .. }
            ));
        }
        // A release skipped: its patch is downloaded first, and counted.
        let missing = 1_570_000_000;
        assert_eq!(
            room(Way::Compact, &base, disk(size + MARGIN, 0, missing, release_before - missing)),
            Room::Short { more: missing, download: Some(size) }
        );
        // A part an earlier run left: written over, or gone on from.
        let part = 5 * GB;
        assert_eq!(room(Way::Compact, &base, disk(size + MARGIN - part, part, 0, release_before)), Room::Fits);
        assert_eq!(
            room(Way::Download, &base, disk(MARGIN, part, 0, 0)),
            Room::Short { more: size - part, download: None }
        );
        assert_eq!(room(Way::Download, &base, disk(size - part + MARGIN, part, 0, 0)), Room::Fits);
        // The stock db and two patches, a nearly full drive: deleting them
        // is not room enough; the player frees it.
        assert_eq!(
            room(Way::Download, &base, disk(GB, 0, 0, 6_285_533_906 + 2 * GB)),
            Room::Short { more: size + MARGIN - GB, download: None }
        );
        // A deletion broken off: what is left of the old files still counts.
        assert_eq!(
            room(Way::Download, &base, disk(size, 0, 0, MARGIN)),
            Room::Short { more: MARGIN, download: Some(size) }
        );
    }

    #[test]
    fn the_words_say_the_drive_and_the_gigabytes_in_every_language() {
        const GB: u64 = 1 << 30;
        let english = short_words(None, "D:\\Games\\Survarium\\game", GB + 1, Some((28 * GB, 17 * GB + GB / 2)));
        assert!(english.starts_with("Preparing the game's resources needs 1.1 GB more free space on drive D:."), "{english}");
        assert!(english.contains("(game\\resources.db and its patches, 28.0 GB) are deleted and 17.5 GB downloaded"), "{english}");
        assert_eq!(short_words(Some(12), "D:\\x", GB + 1, Some((28 * GB, 17 * GB + GB / 2))), english);
        let alone = short_words(None, "D:\\x", 3 * GB, None);
        assert_eq!(
            alone,
            "Preparing the game's resources needs 3.0 GB more free space on drive D:. Free it, then try again. PLAY stays off until then."
        );
        let mut seen = alloc::vec::Vec::new();
        for language in 1..12 {
            let text = short_words(Some(language), "D:\\x", GB + 1, Some((28 * GB, 17 * GB + GB / 2)));
            assert!(text.contains("D:") && text.contains("1,1") && text.contains("28,0") && text.contains("17,5"), "{text}");
            let alone = short_words(Some(language), "D:\\x", 3 * GB, None);
            assert!(alone.contains("D:") && alone.contains("3,0") && !alone.contains("resources.db"), "{alone}");
            // Each language its own words (Serbian and Croatian differ in a word or two).
            assert!(!seen.contains(&text), "{text}");
            seen.push(text);
        }
    }

    #[test]
    fn the_record_of_its_hash_stands_a_week() {
        const NOW: u64 = 134_050_000_000_000_000;
        const DAY: u64 = 24 * 3600 * SECOND;
        let sha256 = from_hex(SHA.as_bytes()).unwrap();
        let identity = Identity {
            size: 17_331_619_829,
            written: NOW - 3 * DAY,
            volume: 0x1234_abcd,
            index: 77,
        };
        let checked = Checked {
            sha256,
            identity,
            hashed: NOW - DAY,
        };
        assert_eq!(Checked::parse(&checked.write()), Some(checked));
        assert!(checked.still(&sha256, &identity, NOW));
        assert!(!checked.still(&from_hex(OTHER.as_bytes()).unwrap(), &identity, NOW));
        assert!(!checked.still(&sha256, &Identity { written: NOW, ..identity }, NOW));
        assert!(!checked.still(&sha256, &Identity { index: 0, ..identity }, NOW));
        assert!(!checked.still(&sha256, &identity, NOW + 7 * DAY));
        assert!(!checked.still(&sha256, &identity, NOW - 2 * DAY));
        for damaged in [&b""[..], b"skhid-base-checked 1\r\n", b"skhid-base-checked 2 x 1 2 3 4 5\r\n"] {
            assert_eq!(Checked::parse(damaged), None);
        }
        let mut more = checked.write();
        more.truncate(more.len() - 2);
        more.extend_from_slice(b" 9\r\n");
        assert_eq!(Checked::parse(&more), None);
    }
}
