//! BitTorrent, when the launcher allows it: the release-signed torrent as an
//! extra source of the game's files and missing patches, and sharing of what
//! this folder has. Engine: libtorrent in `skhid_torrent.dll`
//! (`crate::libtorrent`); without it, HTTPS only. [`Torrents`] owns the
//! session. Spec: `srp-026g/docs/notes/torrent-downloads.md`.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use updater_logic::checked::Identity;
use updater_logic::newest::{self, Item, Newest};
use updater_logic::pipe::{FromLauncher, ToLauncher, Torrenting, Work};
use updater_logic::shared::{self, Record, Standing};
use updater_logic::torrent::{self, MAX_TORRENT, Root, Torrent};
use updater_logic::upload;

use crate::install::Layout;
use crate::libtorrent::{self, Event, FileSpec, Role, TorrentId};
use crate::log::log;
use crate::{Session, win};

/// A torrent download falls back to HTTPS with no peer this long after its
/// check, or no piece for this long.
const NO_PEER_MS: u64 = 20_000;
const STALL_MS: u64 = 60_000;
/// Discovery: how long the DHT is asked, then the swarm for the info.
const NEWEST_MS: u64 = 20_000;
const METADATA_MS: u64 = 60_000;
/// The DHT is asked again this often; after an item, a higher one is
/// waited for this long.
const ASK_AGAIN_MS: u64 = 5_000;
const HIGHER_MS: u64 = 3_000;
/// DHT nodes forget an item in about two hours.
const PUT_AGAIN_MS: u64 = 30 * 60_000;
const PUT_RETRY_MS: u64 = 30_000;
const DHT_BOOTSTRAP: &str =
    "dht.libtorrent.org:25401,router.bittorrent.com:6881,router.utorrent.com:6881,dht.transmissionbt.com:6881";

/// In `game\torrent`: the check record ([`updater_logic::shared`]), and an
/// empty folder for the files a session neither fetches nor shares, so none
/// of them is read.
const CHECKED: &str = "checked";
const NOWHERE: &str = "none";

/// Where an earlier build kept its torrent state, beside the updater.
const OLD_FILES: [&str; 4] = [
    "updater_skhid.torrent.checked",
    "updater_skhid.port",
    "updater_skhid.found.torrent",
    "updater_skhid.torrent.revision",
];
const OLD_FOLDERS: [&str; 2] = ["updater_skhid.torrent-none", "updater_skhid.bootstrap"];

/// Built for `tests/test_torrent.py`: loopback peers only.
fn test_build() -> bool {
    option_env!("SKHID_TEST_TRACKERS").is_some()
}

fn dht_bootstrap() -> &'static str {
    match option_env!("SKHID_TEST_DHT") {
        Some(nodes) => nodes,
        None if test_build() => "127.0.0.1:1", // no DHT
        None => DHT_BOOTSTRAP,
    }
}

/// Same as TRACKERS in `release/build_torrent.py`.
const TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "http://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
];

/// Never a torrent's own: those are outside the signature, so whoever
/// handed it over could name trackers that list only itself.
fn trackers() -> Vec<String> {
    match option_env!("SKHID_TEST_TRACKERS") {
        Some(list) => list.split_whitespace().map(String::from).collect(),
        None => TRACKERS.iter().map(|text| String::from(*text)).collect(),
    }
}

/// A torrent signed by the release; `bytes` are canonical, as signed.
pub struct Signed {
    pub torrent: Torrent,
    pub revision: u64,
    bytes: Vec<u8>,
}

/// The revision's torrent as this run knows it.
enum Offered {
    /// Not read yet, or stale since the overlay changed the folder.
    Unread,
    Read(Arc<Signed>),
    /// None this updater takes: HTTPS only this run.
    None,
}

/// The launcher's torrent settings and the session that runs them.
pub struct Torrents {
    mode: Mode,
    /// The updater's folder: the DLL.
    dir: String,
    /// `game\torrent`: the record, the empty folder.
    state: String,
    /// Path of [`PORT_FILE`].
    kept_port: String,
    /// Bytes a second, all sharing together.
    rate: u64,
    offered: Offered,
    /// Banned for the whole run, across sessions.
    banned: Vec<String>,
    /// Uploaded by this run's torrents already removed.
    sent: u64,
}

enum Mode {
    /// `port`: the launcher's, for when it allows torrent.
    Off { port: Option<u16> },
    On { port: Option<u16>, engine: Box<Engine> },
    /// For good: another updater takes the port.
    Closed,
}

struct Engine {
    session: libtorrent::Session,
    listen: Listen,
    job: Job,
}

enum Listen {
    /// `answer`: the launcher waits for it (`21`).
    Asked { want: Want, answer: bool },
    Listening(u16),
    Busy(Option<u16>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    /// The launcher's; if busy, reported busy.
    Named(u16),
    /// From [`PORT_FILE`]; if busy, any.
    Kept(u16),
    /// The one picked is kept.
    Any,
}

impl Want {
    fn port(self) -> Option<u16> {
        match self {
            Self::Named(port) | Self::Kept(port) => Some(port),
            Self::Any => None,
        }
    }
}

/// The port picked the first time, used when the launcher names none, so
/// peers that knew it find it again.
const PORT_FILE: &str = "port";

fn kept_port_number(kept: &str) -> Option<u16> {
    let text = win::read_file(kept, 16).ok()?;
    updater_logic::pipe::port_number(core::str::from_utf8(&text).ok()?.trim())
}

/// What the session does: one thing at a time.
enum Job {
    Idle,
    Fetching(Fetch),
    /// Whether files are whole, nothing more: `whole` by the record, the
    /// others hashed (`None`: there are none).
    Checking { whole: Vec<Whole>, hashing: Option<Hashing> },
    /// The newest release, from the DHT and its swarm.
    Discovering(Discovery),
    /// The folder's files of the run's torrent, the bootstrap's kept copies,
    /// and the signed item on the DHT.
    Sharing {
        swarm: Option<Swarm>,
        bootstrap: Option<TorrentId>,
        put: Option<Put>,
    },
}

/// The run's torrent in a sharing session. A torrent is in a session once,
/// and one whose files are partly had is hashed from the first file to
/// check on, had or not ([`Role`]): so the files the record does not vouch
/// for are hashed alone first, and all that are whole are shared then.
enum Swarm {
    /// `whole`: by the record; shared when the others are hashed.
    Checking { signed: Arc<Signed>, whole: Vec<Whole>, hashing: Hashing },
    Shared(TorrentId),
}

impl Swarm {
    fn id(&self) -> TorrentId {
        match self {
            Swarm::Checking { hashing, .. } => hashing.id,
            Swarm::Shared(id) => *id,
        }
    }
}

/// Parts being fetched (`sizes`: their files'); what is in them is checked
/// first.
struct Fetch {
    id: TorrentId,
    piece_length: u32,
    sizes: Vec<u64>,
    check: Check<()>,
}

/// Files being hashed; done, those found whole.
struct Hashing {
    id: TorrentId,
    files: Vec<Unchecked>,
    check: Check<Vec<Whole>>,
}

/// Read from the torrent's status, not alerts: an alert can be dropped, and
/// a failed check posts none.
enum Check<T> {
    /// `moved`: when `ppm` last changed.
    Running { ppm: u32, moved: u64 },
    Done(T),
    /// An unreadable file, or no progress for [`CHECK_STALL_MS`].
    Failed,
}

const CHECK_STALL_MS: u64 = 60_000;

/// A file of a torrent (`index`) the record does not vouch for: to be
/// hashed. `before`: as it is when its check starts, to see it change
/// meanwhile; `None`: it cannot be opened, so it is not found whole.
struct Unchecked {
    index: usize,
    path: String,
    size: u64,
    root: Option<Root>,
    before: Option<Identity>,
}

/// A file of a torrent (`index`) found whole in its place, by the record or
/// by this run's check, and what Windows said of it then: shared only while
/// it is still that ([`Torrents::share_whole`]).
#[derive(Clone)]
struct Whole {
    index: usize,
    path: String,
    identity: Identity,
}

/// The signed item this updater puts on the DHT.
struct Put {
    item: Item,
    state: PutState,
}

enum PutState {
    /// Not put yet in this sharing.
    Due,
    /// Stored on no node yet (the DHT may not have been found): retried
    /// after [`PUT_RETRY_MS`].
    Sent(u64),
    /// Put again after [`PUT_AGAIN_MS`].
    Stored(u64),
}

enum Discovery {
    /// `best`: the highest verified item of `floor` or higher, and when it
    /// came; `have`: the revision of the run's torrent.
    Asking {
        floor: u64,
        have: u64,
        asked: u64,
        best: Option<(Newest, Item, u64)>,
    },
    /// Its torrent's info from the swarm.
    Fetching { newest: Newest, item: Item, id: TorrentId },
    /// The newest revision the release signed, and its signed torrent when
    /// it is newer than the run's and came from its swarm (rebuilt from the
    /// item and the info).
    Named { revision: u64, torrent: Option<Vec<u8>> },
}

/// `copies`: the kept copies found whole.
struct Bootstrap {
    bytes: Vec<u8>,
    torrent: Torrent,
    copies: Vec<Whole>,
}

/// The files of a check: read still, or the whole ones of them.
enum Checked {
    Running { done: u64, total: u64 },
    Whole(Vec<Whole>),
}

enum Progress {
    Checking { done: u64, total: u64 },
    Running { done: u64, total: u64, peers: u32 },
    Failed(String),
}

impl Engine {
    /// The launcher's answer, when it waits for one.
    fn listening(&mut self, port: u16, kept_port: &str) -> Option<ToLauncher<'static>> {
        let answer = matches!(self.listen, Listen::Asked { answer: true, .. });
        if !matches!(self.listen, Listen::Listening(at) if at == port) {
            log!("torrent: listening on port {port}");
        }
        if let Listen::Asked { want: Want::Any, .. } = self.listen {
            match win::write_file(kept_port, format!("{port}\r\n").as_bytes()) {
                Ok(()) => log!("torrent: port {port} picked, kept in torrent\\{PORT_FILE}"),
                Err(code) => log!("torrent: port {port} picked; torrent\\{PORT_FILE}: {}", win::error_text(code)),
            }
        }
        self.listen = Listen::Listening(port);
        answer.then_some(ToLauncher::PortOk)
    }

    fn listen_failed(&mut self, port: u16, why: &str) -> Option<ToLauncher<'static>> {
        log!("torrent: port {port} cannot be listened on ({why})");
        // Each interface reports its own failure: one for a port no longer asked
        // (the kept one, after the switch to any) is old news.
        if let Listen::Asked { want, .. } = self.listen
            && want.port() != Some(port)
        {
            return None;
        }
        let (asked, answer) = match self.listen {
            // The kept port is taken: any, and keep that one.
            Listen::Asked { want: Want::Kept(_), answer } => {
                self.session.listen(None);
                self.listen = Listen::Asked { want: Want::Any, answer };
                return None;
            }
            Listen::Asked { want, answer } => (want.port(), answer),
            Listen::Listening(port) => (Some(port), false),
            Listen::Busy(port) => (port, false),
        };
        self.listen = Listen::Busy(asked);
        answer.then_some(ToLauncher::PortBusy)
    }

    /// Advances the job's running check from its status; hashed files
    /// found whole are recorded (`dir`: the record's folder).
    fn follow_check(&mut self, dir: &str) {
        let session = &mut self.session;
        match &mut self.job {
            Job::Fetching(Fetch { id, piece_length, sizes, check }) => {
                follow(session, *id, sizes.len(), check, |done| in_parts(sizes, done, *piece_length));
            }
            Job::Checking { hashing: Some(hashing), .. }
            | Job::Sharing { swarm: Some(Swarm::Checking { hashing, .. }), .. } => {
                let Hashing { id, files, check } = hashing;
                follow(session, *id, files.len(), check, |done| found_whole(files, done, dir));
            }
            Job::Idle | Job::Checking { hashing: None, .. } | Job::Discovering(_) | Job::Sharing { .. } => {}
        }
    }

    /// Rebuilds the signed torrent from the discovered item and the swarm's
    /// info.
    fn metadata(&mut self, id: TorrentId) {
        let Job::Discovering(Discovery::Fetching { newest, item, id: of }) = &self.job else { return };
        if *of != id {
            return;
        }
        let (newest, signature) = (*newest, item.signature);
        let made = self
            .session
            .info(id)
            .and_then(|info| newest::torrent(&info, &newest, &signature))
            .filter(|bytes| torrent::parse(bytes).is_ok());
        let Some(bytes) = made else {
            log!("torrent: revision {}'s info from its swarm is not one this updater reads", newest.revision);
            return;
        };
        log!("torrent: revision {}'s info came from its swarm", newest.revision);
        self.session.remove(id);
        self.job = Job::Discovering(Discovery::Named { revision: u64::from(newest.revision), torrent: Some(bytes) });
    }

    /// Kept when the release signed it, of the floor or higher, and the
    /// highest yet.
    fn dht_item(&mut self, item: Item) {
        let Job::Discovering(Discovery::Asking { floor, best, .. }) = &mut self.job else { return };
        let Some(key) = crate::signed::key() else { return };
        let Some(newest) = newest::verify(&item, &key) else {
            log!("torrent: a DHT item not signed by the release: ignored");
            return;
        };
        if u64::from(newest.revision) >= *floor && best.as_ref().is_none_or(|(had, _, _)| had.revision < newest.revision) {
            log!("torrent: the DHT names revision {}, signed by the release", newest.revision);
            *best = Some((newest, item, win::ticks()));
        }
    }

    fn dht_stored(&mut self, nodes: i64) {
        if let Job::Sharing { put: Some(put), .. } = &mut self.job
            && nodes > 0
        {
            put.state = PutState::Stored(win::ticks());
        }
        log!("torrent: the newest release's item stored on {nodes} DHT nodes");
    }
}

impl Torrents {
    pub fn new(settings: Torrenting, layout: &Layout) -> Self {
        let (port, on) = match settings {
            Torrenting::Off { port } => (port, false),
            Torrenting::On { port } => (port, true),
        };
        let _ = win::create_folders(&layout.torrent_dir);
        // An earlier build's state, beside the updater, goes.
        for name in OLD_FILES {
            let _ = win::delete(&format!("{}\\{name}", layout.exe_dir));
        }
        for name in OLD_FOLDERS {
            let _ = std::fs::remove_dir_all(format!("{}\\{name}", layout.exe_dir));
        }
        let mut torrents = Self {
            mode: Mode::Off { port },
            dir: layout.exe_dir.clone(),
            state: layout.torrent_dir.clone(),
            kept_port: format!("{}\\{PORT_FILE}", layout.torrent_dir),
            rate: upload::CAP,
            offered: Offered::Unread,
            banned: Vec::new(),
            sent: 0,
        };
        if on {
            torrents.turn_on(port);
        }
        torrents
    }

    /// The launcher's port; else the kept one; else any (then kept).
    fn want(&self, port: Option<u16>) -> Want {
        match port {
            Some(port) => Want::Named(port),
            None => kept_port_number(&self.kept_port).map_or(Want::Any, Want::Kept),
        }
    }

    /// The DLL not loaded, or no session made: torrent stays off.
    fn turn_on(&mut self, port: Option<u16>) {
        let want = self.want(port);
        let config = libtorrent::Config {
            port: want.port(),
            upload_limit: self.rate,
            dht_bootstrap: dht_bootstrap(),
            loopback: test_build(),
        };
        match libtorrent::Session::new(&self.dir, &config) {
            Ok(mut session) => {
                log!("torrent: allowed (libtorrent {}), port {want:?}", session.version());
                for ip in &self.banned {
                    session.ban(ip);
                }
                self.mode = Mode::On {
                    port,
                    engine: Box::new(Engine {
                        session,
                        listen: Listen::Asked { want, answer: false },
                        job: Job::Idle,
                    }),
                };
            }
            Err(why) => {
                log!("torrent: {why}: HTTPS only");
                self.mode = Mode::Off { port };
            }
        }
    }

    /// After the overlay changed the folder: the torrent is read again.
    pub fn forget(&mut self) {
        self.offered = Offered::Unread;
    }

    fn engine(&mut self) -> Option<&mut Engine> {
        match &mut self.mode {
            Mode::On { engine, .. } => Some(engine),
            Mode::Off { .. } | Mode::Closed => None,
        }
    }

    /// The answer due now; a port asked while on is answered by [`service`]
    /// once listened on.
    pub fn on_message(&mut self, message: FromLauncher) -> Option<ToLauncher<'static>> {
        match message {
            FromLauncher::AllowTorrent(true) => {
                if let Mode::Off { port } = self.mode {
                    log!("torrent: allowed by the launcher");
                    self.turn_on(port);
                }
                None
            }
            FromLauncher::AllowTorrent(false) => {
                if let Mode::On { port, .. } = self.mode {
                    log!("torrent: not allowed by the launcher: stopped");
                    self.stop();
                    self.mode = Mode::Off { port };
                }
                None
            }
            FromLauncher::Port(number) => {
                let wanted = updater_logic::pipe::port_number(&format!("{number}"));
                let want = self.want(wanted);
                match &mut self.mode {
                    Mode::On { port, engine } => {
                        *port = wanted;
                        // The same port again: libtorrent says nothing.
                        match engine.listen {
                            Listen::Listening(at) if want.port().is_none_or(|wanted| wanted == at) => {
                                return Some(ToLauncher::PortOk);
                            }
                            Listen::Busy(at) if want.port().is_some() && want.port() == at => {
                                return Some(ToLauncher::PortBusy);
                            }
                            _ => {}
                        }
                        engine.session.listen(want.port());
                        engine.listen = Listen::Asked { want, answer: true };
                        None
                    }
                    // Nothing listens until torrent is allowed.
                    Mode::Off { port } => {
                        *port = wanted;
                        Some(ToLauncher::PortOk)
                    }
                    Mode::Closed => None,
                }
            }
            FromLauncher::UploadLimit(limit) => {
                // The cap is fixed: the launcher's limit may only lower it.
                self.rate = upload::rate(limit);
                log!("torrent: upload limit {limit:?} bytes a second asked: {} allowed", self.rate);
                let rate = self.rate;
                if let Some(engine) = self.engine() {
                    engine.session.set_upload_limit(rate);
                }
                None
            }
            _ => None,
        }
    }

    pub fn allowed(&self) -> bool {
        matches!(self.mode, Mode::On { .. })
    }

    pub fn sharing(&self) -> bool {
        matches!(&self.mode, Mode::On { engine, .. } if matches!(engine.job, Job::Sharing { .. }))
    }

    /// Stops what the session does (its port stays).
    pub fn stop(&mut self) {
        self.set_job(Job::Idle);
    }

    /// Lets go of the port for good, before another updater listens on it.
    pub fn close(&mut self) {
        self.stop();
        self.mode = Mode::Closed;
    }

    /// The old job's torrents are removed, their upload counted.
    fn set_job(&mut self, job: Job) {
        let Mode::On { engine, .. } = &mut self.mode else { return };
        let old = core::mem::replace(&mut engine.job, job);
        let mut gone: Vec<TorrentId> = Vec::new();
        match old {
            Job::Idle
            | Job::Checking { hashing: None, .. }
            | Job::Discovering(Discovery::Asking { .. } | Discovery::Named { .. }) => {}
            Job::Fetching(Fetch { id, .. })
            | Job::Checking { hashing: Some(Hashing { id, .. }), .. }
            | Job::Discovering(Discovery::Fetching { id, .. }) => gone.push(id),
            Job::Sharing { swarm, bootstrap, .. } => gone.extend(swarm.iter().map(Swarm::id).chain(bootstrap)),
        }
        for id in gone {
            self.sent += engine.session.status(id).map_or(0, |status| status.uploaded);
            engine.session.remove(id);
        }
    }

    /// Handles the session's events; returns the port answer if one is due.
    /// Called at every look at the pipe.
    pub fn service(&mut self) -> Option<ToLauncher<'static>> {
        let events = self.engine().map(|engine| engine.session.poll(0))?;
        let mut answer = None;
        for event in events {
            answer = self.on(event).or(answer);
        }
        if let Mode::On { engine, .. } = &mut self.mode {
            engine.follow_check(&self.state);
        }
        self.share_checked();
        self.put_due();
        answer
    }

    /// The run's torrent, the check of its files over: those found whole
    /// are shared with the ones the record had.
    fn share_checked(&mut self) {
        let Some(engine) = self.engine() else { return };
        let Job::Sharing { swarm, .. } = &mut engine.job else { return };
        if !matches!(swarm, Some(Swarm::Checking { hashing, .. }) if !matches!(hashing.check, Check::Running { .. })) {
            return;
        }
        let Some(Swarm::Checking { signed, mut whole, hashing }) = swarm.take() else { return };
        engine.session.remove(hashing.id);
        if let Check::Done(found) = hashing.check {
            whole.extend(found);
        }
        let shared = self
            .share_whole(&signed.bytes, &signed.torrent, &whole)
            .map_err(|why| log!("torrent: cannot share it: {why}"))
            .ok();
        if let Some(Engine { job: Job::Sharing { swarm, .. }, .. }) = self.engine() {
            *swarm = shared.map(Swarm::Shared);
        }
    }

    fn on(&mut self, event: Event) -> Option<ToLauncher<'static>> {
        let Mode::On { engine, .. } = &mut self.mode else { return None };
        match event {
            Event::Listening(port) => return engine.listening(port, &self.kept_port),
            Event::ListenFailed { port, why } => return engine.listen_failed(port, &why),
            Event::HashFailed { piece } => log!("torrent: piece {piece} failed its hash: fetched again"),
            Event::Banned { ip } => {
                if !self.banned.contains(&ip) {
                    log!("torrent: {ip} sent a piece that failed: banned for this run");
                    engine.session.ban(&ip);
                    self.banned.push(ip);
                }
            }
            Event::Metadata(id) => engine.metadata(id),
            Event::Error { text } => log!("torrent: {text}"),
            Event::DhtItem(item) => engine.dht_item(item),
            Event::DhtPut { nodes } => engine.dht_stored(nodes),
        }
        None
    }

    fn put_due(&mut self) {
        let Some(key) = crate::signed::key() else { return };
        let Some(engine) = self.engine() else { return };
        let Job::Sharing { put: Some(put), .. } = &mut engine.job else { return };
        let now = win::ticks();
        let due = match put.state {
            PutState::Due => true,
            PutState::Sent(at) => now.saturating_sub(at) >= PUT_RETRY_MS,
            PutState::Stored(at) => now.saturating_sub(at) >= PUT_AGAIN_MS,
        };
        if !due {
            return;
        }
        put.state = PutState::Sent(now);
        log!("torrent: the item of revision {} put on the DHT", put.item.seq);
        engine.session.dht_put(&key, newest::SALT, &put.item);
    }

    /// The run's torrent ([`trusted`]) while torrent is allowed; read once a
    /// run.
    pub fn offered(&mut self, layout: &Layout) -> Option<Arc<Signed>> {
        if !self.allowed() {
            return None;
        }
        match &self.offered {
            Offered::Read(torrent) => return Some(torrent.clone()),
            Offered::None => return None,
            Offered::Unread => {}
        }
        match trusted(layout) {
            Ok(signed) => {
                let torrent = &signed.torrent;
                log!(
                    "torrent: revision {}: {} files, {} pieces of {} bytes",
                    signed.revision,
                    torrent.files.len(),
                    torrent.pieces,
                    torrent.piece_length
                );
                crate::signed::taken(layout, signed.revision);
                let torrent = Arc::new(signed);
                self.offered = Offered::Read(torrent.clone());
                Some(torrent)
            }
            Err(why) => {
                log!("torrent: {why}: HTTPS only this run");
                self.offered = Offered::None;
                None
            }
        }
    }

    /// The one way a torrent goes into the session: its `files` (index,
    /// path) alone are fetched, hashed or shared.
    fn add(&mut self, bytes: &[u8], torrent: &Torrent, role: Role, files: &[(usize, &str)]) -> Result<TorrentId, String> {
        let nowhere = format!("{}\\{NOWHERE}", self.state);
        let Some(engine) = self.engine() else {
            return Err("torrent is not allowed".into());
        };
        let specs: Vec<FileSpec> = files
            .iter()
            .map(|&(index, path)| FileSpec { name: &torrent.files[index].path, path })
            .collect();
        engine.session.add(bytes, &nowhere, role, &specs, &trackers())
    }

    /// The files the record vouches for, whichever torrent they were
    /// checked in (not hashed again), and the others.
    fn sort(&self, torrent: &Torrent, files: &[(usize, String)]) -> (Vec<Whole>, Vec<Unchecked>) {
        let record = read_record(&self.state);
        let (mut whole, mut unchecked) = (Vec::new(), Vec::new());
        for (index, path) in files {
            let file = &torrent.files[*index];
            let now = win::identity(path).ok();
            match record.standing(file.root.as_ref(), path, now.as_ref()) {
                Standing::Trusted(identity) => whole.push(Whole { index: *index, path: path.clone(), identity }),
                Standing::Unchecked => unchecked.push(Unchecked {
                    index: *index,
                    path: path.clone(),
                    size: file.size,
                    root: file.root,
                    before: now,
                }),
            }
        }
        (whole, unchecked)
    }

    /// Every piece of `files` hashed, and of no other file.
    fn hash(&mut self, bytes: &[u8], torrent: &Torrent, files: Vec<Unchecked>) -> Result<Hashing, String> {
        let id = {
            let places: Vec<(usize, &str)> = files.iter().map(|file| (file.index, file.path.as_str())).collect();
            self.add(bytes, torrent, Role::Check, &places)?
        };
        Ok(Hashing { id, files, check: Check::Running { ppm: 0, moved: win::ticks() } })
    }

    /// Shares files found whole, each only if it is still the file that
    /// was: none of them is hashed or written.
    fn share_whole(&mut self, bytes: &[u8], torrent: &Torrent, whole: &[Whole]) -> Result<TorrentId, String> {
        let places: Vec<(usize, &str)> = whole
            .iter()
            .filter(|file| win::identity(&file.path).ok() == Some(file.identity))
            .map(|file| (file.index, file.path.as_str()))
            .collect();
        self.add(bytes, torrent, Role::Share, &places)
    }

    /// [`Torrents::checked_files`] gives the result.
    fn start_check(&mut self, bytes: &[u8], torrent: &Torrent, files: &[(usize, String)]) -> bool {
        let (whole, unchecked) = self.sort(torrent, files);
        self.stop();
        let hashing = if unchecked.is_empty() {
            None
        } else {
            match self.hash(bytes, torrent, unchecked) {
                Ok(hashing) => Some(hashing),
                Err(why) => {
                    log!("torrent: cannot check its files: {why}");
                    return false;
                }
            }
        };
        self.set_job(Job::Checking { whole, hashing });
        true
    }

    /// `Err`: not checking any more (torrent turned off, the check failed).
    fn checked_files(&mut self) -> Result<Checked, ()> {
        let Some(engine) = self.engine() else { return Err(()) };
        let Job::Checking { whole, hashing } = &engine.job else { return Err(()) };
        let mut whole = whole.clone();
        match hashing {
            None => {}
            Some(Hashing { files, check: Check::Running { ppm, .. }, .. }) => {
                let total = files.iter().map(|file| file.size).sum();
                return Ok(Checked::Running { done: part_of(total, *ppm), total });
            }
            Some(Hashing { check: Check::Done(found), .. }) => whole.extend(found.iter().cloned()),
            Some(Hashing { check: Check::Failed, .. }) => {
                self.stop();
                return Err(());
            }
        }
        self.stop();
        Ok(Checked::Whole(whole))
    }

    /// The whole ones of `files`, as [`whole`] but waiting on `alive`
    /// instead of the pipe: for the bootstrap's few small files.
    fn whole_now(
        &mut self,
        bytes: &[u8],
        torrent: &Torrent,
        files: Vec<(usize, String)>,
        alive: &mut dyn FnMut() -> bool,
    ) -> Option<Vec<Whole>> {
        if files.is_empty() {
            return Some(Vec::new());
        }
        if !self.start_check(bytes, torrent, &files) {
            return None;
        }
        loop {
            self.service();
            match self.checked_files() {
                Ok(Checked::Whole(whole)) => return Some(whole),
                Ok(Checked::Running { .. }) if alive() => win::sleep(50),
                Ok(Checked::Running { .. }) => {
                    self.stop();
                    return None;
                }
                Err(()) => return None,
            }
        }
    }

    /// `files`: (file index, part).
    fn start_fetch(&mut self, signed: &Signed, files: &[(usize, String)]) -> Result<(), String> {
        self.stop();
        for (index, part) in files {
            // A longer part (left by another torrent's file of that name) is
            // cut, so a finished part is the file byte for byte.
            let size = signed.torrent.files[*index].size;
            if win::file_size(part).is_ok_and(|had| had > size) {
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(part)
                    .and_then(|file| file.set_len(size))
                    .map_err(|error| format!("cannot cut {part} to its size: {error}"))?;
            }
        }
        let id = {
            let parts: Vec<(usize, &str)> = files.iter().map(|(index, part)| (*index, part.as_str())).collect();
            self.add(&signed.bytes, &signed.torrent, Role::Fetch, &parts)?
        };
        self.set_job(Job::Fetching(Fetch {
            id,
            piece_length: signed.torrent.piece_length,
            sizes: files.iter().map(|(index, _)| signed.torrent.files[*index].size).collect(),
            check: Check::Running { ppm: 0, moved: win::ticks() },
        }));
        Ok(())
    }

    /// The fetch at a look; `None`: not fetching any more.
    fn fetching(&mut self) -> Option<Progress> {
        let engine = self.engine()?;
        let Job::Fetching(fetch) = &engine.job else { return None };
        let total: u64 = fetch.sizes.iter().sum();
        let (id, count) = (fetch.id, fetch.sizes.len());
        if let Check::Failed = fetch.check {
            return Some(Progress::Failed("the parts could not be checked".into()));
        }
        let checked = matches!(fetch.check, Check::Done(()));
        let status = engine.session.status(id)?;
        // Whole pieces that passed their hash only: the status counts blocks
        // not yet hashed, which a lying peer can send.
        let hashed: u64 = engine.session.file_progress(id, count)?.iter().sum();
        Some(match status {
            libtorrent::Status { error: Some(error), .. } => Progress::Failed(error),
            libtorrent::Status { checking: Some(ppm), .. } => Progress::Checking { done: part_of(total, ppm), total },
            _ if !checked => Progress::Checking { done: 0, total },
            status => Progress::Running { done: hashed, total, peers: status.peers },
        })
    }

    /// Shares every file of the run's torrent present at its size, the
    /// bootstrap's kept copies, and the signed item on the DHT. `alive`: the
    /// launcher or the game is still there.
    pub fn share(&mut self, layout: &Layout, alive: &mut dyn FnMut() -> bool) {
        if self.sharing() || !self.allowed() {
            return;
        }
        let signed = self.offered(layout);
        let bootstrap = self.bootstrap(layout, alive);
        let mut swarm = None;
        let mut put = None;
        if let Some(signed) = &signed {
            let files: Vec<(usize, String)> = signed
                .torrent
                .files
                .iter()
                .enumerate()
                .map(|(index, file)| (index, layout.place(&file.path)))
                .filter(|(index, place)| {
                    let size = signed.torrent.files[*index].size;
                    size > 0 && win::file_size(place).ok() == Some(size)
                })
                .collect();
            let (whole, unchecked) = self.sort(&signed.torrent, &files);
            log!(
                "torrent: sharing {} of its {} files ({} checked before)",
                files.len(),
                signed.torrent.files.len(),
                whole.len()
            );
            let added = if unchecked.is_empty() {
                self.share_whole(&signed.bytes, &signed.torrent, &whole).map(Swarm::Shared)
            } else {
                self.hash(&signed.bytes, &signed.torrent, unchecked)
                    .map(|hashing| Swarm::Checking { signed: signed.clone(), whole, hashing })
            };
            swarm = added.map_err(|why| log!("torrent: cannot share it: {why}")).ok();
            put = crate::signed::key()
                .and_then(|key| newest::of_torrent(&signed.bytes).filter(|item| newest::verify(item, &key).is_some()))
                .map(|item| Put { item, state: PutState::Due });
        }
        let bootstrap = bootstrap.and_then(|Bootstrap { bytes, torrent, copies }| {
            log!("torrent: sharing the bootstrap's {} of {} files", copies.len(), torrent.files.len());
            self.share_whole(&bytes, &torrent, &copies)
                .map_err(|why| log!("torrent: cannot share the bootstrap: {why}"))
                .ok()
        });
        if swarm.is_none() && bootstrap.is_none() {
            return;
        }
        self.set_job(Job::Sharing { swarm, bootstrap, put });
        self.put_due();
    }

    /// Copies of `Skhid-get.bat`'s files are kept, made while the installed
    /// file still matches, because the updater replaces itself every release.
    fn bootstrap(&mut self, layout: &Layout, alive: &mut dyn FnMut() -> bool) -> Option<Bootstrap> {
        let (bytes, torrent) = installed_bootstrap(layout)?;
        let kept = format!("{}\\{KEPT}", layout.torrent_dir);
        let copy = |file: usize| {
            let name = torrent.files[file].path.rsplit('/').next().unwrap_or_default();
            format!("{kept}\\{name}")
        };
        // A copy of the right size can be anything: every piece checked.
        let copies = (0..torrent.files.len()).map(|file| (file, copy(file))).filter(|(_, path)| win::exists(path)).collect();
        let mut ready = self.whole_now(&bytes, &torrent, copies, alive)?;
        let lives = (0..torrent.files.len())
            .filter(|file| !ready.iter().any(|ready| ready.index == *file))
            .map(|file| (file, layout.place(&torrent.files[file].path)))
            .filter(|(file, path)| win::file_size(path).ok() == Some(torrent.files[*file].size))
            .collect();
        let mut made = Vec::new();
        for live in self.whole_now(&bytes, &torrent, lives, alive)? {
            let name = &torrent.files[live.index].path;
            match keep_copy(&live.path, &copy(live.index), &kept) {
                Ok(()) => {
                    log!("torrent: the bootstrap's {name} kept in torrent\\{KEPT}");
                    made.push((live.index, copy(live.index)));
                }
                Err(why) => log!("torrent: the bootstrap's {name} cannot be kept: {why}"),
            }
        }
        // A copy just made is checked as any: shared only found whole.
        ready.extend(self.whole_now(&bytes, &torrent, made, alive)?);
        ready.sort_by_key(|file| file.index);
        (!ready.is_empty()).then_some(Bootstrap { bytes, torrent, copies: ready })
    }

    fn sharing_now(&mut self) -> Sharing {
        let rate = self.rate;
        let mut sent = self.sent;
        let mut peers = 0;
        if let Some(engine) = self.engine()
            && let Job::Sharing { swarm, bootstrap, .. } = &engine.job
        {
            let ids: Vec<TorrentId> = swarm.iter().map(Swarm::id).chain(bootstrap.iter().copied()).collect();
            for id in ids {
                if let Some(status) = engine.session.status(id) {
                    sent += status.uploaded;
                    peers += status.peers as usize;
                }
            }
        }
        Sharing { sent, rate, peers }
    }

    fn start_discovery(&mut self, floor: u64, have: u64) {
        self.stop();
        self.set_job(Job::Discovering(Discovery::Asking { floor, have, asked: 0, best: None }));
    }

    /// `true` while it goes on; `until`: the current step's deadline.
    fn discovering(&mut self, until: &mut u64) -> bool {
        let Some(key) = crate::signed::key() else { return false };
        let nowhere = format!("{}\\{NOWHERE}", self.state);
        let Some(engine) = self.engine() else { return false };
        let now = win::ticks();
        let Job::Discovering(discovery) = &mut engine.job else { return false };
        match discovery {
            Discovery::Asking { best: Some((newest, item, at)), have, .. } if now.saturating_sub(*at) >= HIGHER_MS || now >= *until => {
                let (newest, item) = (*newest, item.clone());
                let revision = u64::from(newest.revision);
                if revision <= *have {
                    log!("torrent: revision {revision}, the newest the DHT names, is the run's torrent");
                    *discovery = Discovery::Named { revision, torrent: None };
                    return false;
                }
                match engine.session.add_magnet(&newest.v2, &nowhere, &trackers()) {
                    Ok(id) => {
                        log!("torrent: revision {}'s info asked of its swarm", newest.revision);
                        *discovery = Discovery::Fetching { newest, item, id };
                        *until = now + METADATA_MS;
                        true
                    }
                    Err(why) => {
                        log!("torrent: revision {}'s info cannot be asked for: {why}", newest.revision);
                        *discovery = Discovery::Named { revision, torrent: None };
                        false
                    }
                }
            }
            Discovery::Asking { .. } if now >= *until => {
                log!("torrent: the DHT named no newer release in {} s", NEWEST_MS / 1000);
                false
            }
            Discovery::Asking { asked, .. } => {
                if *asked == 0 || now.saturating_sub(*asked) >= ASK_AGAIN_MS {
                    *asked = now;
                    engine.session.dht_get(&key, newest::SALT);
                }
                true
            }
            Discovery::Fetching { newest, .. } if now >= *until => {
                log!("torrent: revision {}'s info did not come from its swarm in {} s", newest.revision, METADATA_MS / 1000);
                *discovery = Discovery::Named { revision: u64::from(newest.revision), torrent: None };
                false
            }
            Discovery::Fetching { .. } => true,
            Discovery::Named { .. } => false,
        }
    }

    fn discovered(&mut self) -> Option<(u64, Option<Vec<u8>>)> {
        let engine = self.engine()?;
        let Job::Discovering(Discovery::Named { revision, torrent }) = &mut engine.job else { return None };
        Some((*revision, torrent.take()))
    }
}

/// Advances a running check of a torrent's `files` from its status; `done`
/// takes the bytes checked of each when it ends.
fn follow<T>(
    session: &mut libtorrent::Session,
    id: TorrentId,
    files: usize,
    check: &mut Check<T>,
    done: impl FnOnce(&[u64]) -> T,
) {
    let Check::Running { ppm, moved } = *check else { return };
    let now = win::ticks();
    *check = match session.status(id) {
        Some(libtorrent::Status { error: Some(error), .. }) => {
            log!("torrent: its files cannot be checked: {error}");
            Check::Failed
        }
        Some(libtorrent::Status { checking: Some(at), .. }) if at != ppm => Check::Running { ppm: at, moved: now },
        Some(libtorrent::Status { checking: Some(_), .. }) if now.saturating_sub(moved) < CHECK_STALL_MS => return,
        Some(libtorrent::Status { checking: Some(_), .. }) | None => {
            log!("torrent: the check of its files stopped moving");
            Check::Failed
        }
        Some(_) => match session.file_progress(id, files) {
            Some(checked) => Check::Done(done(&checked)),
            None => Check::Failed,
        },
    };
}

/// Fetched parts are not recorded: checked against their pin and renamed,
/// they are checked again.
fn in_parts(sizes: &[u64], done: &[u64], piece_length: u32) {
    let pieces = |size: u64| size.div_ceil(u64::from(piece_length));
    let wanted: u64 = sizes.iter().map(|size| pieces(*size)).sum();
    let here: u64 = sizes
        .iter()
        .zip(done)
        .map(|(size, done)| if done == size { pieces(*size) } else { done / u64::from(piece_length) })
        .sum();
    log!("torrent: {here} of the {wanted} pieces to fetch are in the parts already, checked");
}

/// The hashed files found whole: every piece passed, and the file is as it
/// was when its check started. The record keeps them by their roots, for
/// every torrent that holds them; the others go from it.
fn found_whole(files: &[Unchecked], done: &[u64], dir: &str) -> Vec<Whole> {
    let mut record = read_record(dir);
    let mut whole = Vec::new();
    for (file, done) in files.iter().zip(done) {
        let identity = file.before.filter(|before| *done == file.size && win::identity(&file.path).ok() == Some(*before));
        if let Some(root) = &file.root {
            record.checked(root, &file.path, identity);
        }
        whole.extend(identity.map(|identity| Whole { index: file.index, path: file.path.clone(), identity }));
    }
    log!("torrent: {} of its {} files checked whole", whole.len(), files.len());
    // A file that is gone needs no line.
    record.files.retain(|file| win::exists(&file.path));
    let path = format!("{dir}\\{CHECKED}");
    let staged = format!("{path}.skhid-new");
    if let Err(code) = win::write_file(&staged, &shared::write_record(&record)).and_then(|()| win::rename(&staged, &path, true)) {
        log!("torrent: torrent\\{CHECKED} cannot be written: {}", win::error_text(code));
    }
    whole
}

fn read_record(dir: &str) -> Record {
    win::read_file(&format!("{dir}\\{CHECKED}"), 4 << 20)
        .ok()
        .and_then(|bytes| shared::parse_record(&bytes))
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy)]
pub struct Sharing {
    /// Bytes sent in the run, by every torrent.
    pub sent: u64,
    /// The run's upload cap, bytes a second.
    pub rate: u64,
    pub peers: usize,
}

/// Why [`share_while`] shared nothing.
#[derive(Debug)]
pub enum NotShared {
    /// Likely another updater that shares.
    PortBusy,
    /// No trusted torrent, no bootstrap, or no engine.
    Nothing,
}

/// A taken port is tried again this long: the updater sharing on it may be
/// closing.
const PORT_WAIT_MS: u64 = 10_000;
/// Sharing is started again this often, should it have stopped.
const RESHARE_MS: u64 = 10_000;

/// For `crate::seed`: shares on `port` until `go_on` says stop (asked ten
/// times a second); fetches and installs nothing.
pub fn share_while(layout: &Layout, port: Option<u16>, go_on: &mut dyn FnMut(&Sharing) -> bool) -> Result<(), NotShared> {
    // The launcher's updater's kept port, waited for: never a second one.
    let port = port.or_else(|| kept_port_number(&format!("{}\\{PORT_FILE}", layout.torrent_dir)));
    let until = win::ticks() + PORT_WAIT_MS;
    let mut torrents = loop {
        let torrents = Torrents::new(Torrenting::On { port }, layout);
        if !torrents.allowed() {
            return Err(NotShared::Nothing);
        }
        let mut torrents = torrents;
        let listening = loop {
            torrents.service();
            match torrents.engine().map(|engine| &engine.listen) {
                Some(Listen::Listening(_)) => break true,
                Some(Listen::Asked { .. }) if win::ticks() < until => win::sleep(50),
                Some(Listen::Asked { .. } | Listen::Busy(_)) | None => break false,
            }
        };
        if listening {
            break torrents;
        }
        drop(torrents);
        if win::ticks() >= until {
            return Err(NotShared::PortBusy);
        }
        win::sleep(1000);
    };
    let share = |torrents: &mut Torrents, go_on: &mut dyn FnMut(&Sharing) -> bool| {
        let before = torrents.sharing_now();
        torrents.share(layout, &mut || go_on(&before));
    };
    share(&mut torrents, go_on);
    if !torrents.sharing() {
        return Err(NotShared::Nothing);
    }
    let mut shared = win::ticks();
    loop {
        torrents.service();
        if !go_on(&torrents.sharing_now()) {
            break;
        }
        if win::ticks().saturating_sub(shared) >= RESHARE_MS {
            shared = win::ticks();
            share(&mut torrents, go_on);
        }
        win::sleep(100);
    }
    torrents.close();
    Ok(())
}

/// From the players' ZIP, in `game\torrent`.
const FILE: &str = "skhid.torrent";
/// The newest one the DHT named ([`discover`]).
const FOUND: &str = "found.torrent";

/// `name` in `game\torrent`, when the release signed it.
fn signed(layout: &Layout, name: &str) -> Result<Signed, String> {
    let path = format!("{}\\{name}", layout.torrent_dir);
    let bytes = win::read_file(&path, MAX_TORRENT).map_err(|code| {
        if win::is_missing(code) {
            format!("no {name}")
        } else {
            format!("{name}: {}", win::error_text(code))
        }
    })?;
    let bytes = torrent::canonical(&bytes).ok_or_else(|| format!("{name} is not bencoded"))?;
    let revision = crate::signed::check(&bytes, layout).map_err(|why| format!("{name}: {why}"))?;
    let torrent = torrent::parse(&bytes)
        .map_err(|error| format!("{name} is not one this updater reads ({error:?})"))?;
    log!("torrent: {name}: signed by the release, revision {revision}");
    Ok(Signed { torrent, revision, bytes })
}

/// The run's torrent: the higher revision of the ZIP's and the DHT's, each
/// trusted by its signature alone, whoever handed it over.
fn trusted(layout: &Layout) -> Result<Signed, String> {
    let zip = signed(layout, FILE);
    let found = signed(layout, FOUND);
    match (zip, found) {
        (Ok(zip), Ok(found)) => Ok(if found.revision > zip.revision { found } else { zip }),
        (Ok(one), Err(_)) | (Err(_), Ok(one)) => Ok(one),
        (Err(why), Err(_)) => Err(why),
    }
}

pub fn offered(session: &mut Session, layout: &Layout) -> Option<Arc<Signed>> {
    session.torrents.offered(layout)
}

pub enum Fetched {
    /// Every file is in its part, every piece checked.
    Done,
    /// No peer, a stall, torrent turned off, a file error: why.
    Not(String),
    Stopped,
}

/// `files`: (file index, part). Gives up, for HTTPS, when no peer comes or
/// pieces stop coming.
pub fn fetch(session: &mut Session, signed: &Signed, files: &[(usize, String)]) -> Fetched {
    if let Err(why) = session.torrents.start_fetch(signed, files) {
        return Fetched::Not(why);
    }
    let mut shown = None;
    // From the check's end: (started, last progress, bytes then).
    let mut running: Option<(u64, u64, u64)> = None;
    let outcome = loop {
        if !session.pump() {
            break Fetched::Stopped;
        }
        let Some(progress) = session.torrents.fetching() else {
            break Fetched::Not("torrent was turned off".into());
        };
        let now = win::ticks();
        match progress {
            Progress::Checking { done, total } => {
                if shown != Some(0) {
                    shown = Some(0);
                    session.begin(Work::CheckingFiles);
                }
                session.progress(Work::CheckingFiles, done, total);
            }
            Progress::Running { done, total, peers } => {
                if shown != Some(1) {
                    shown = Some(1);
                    session.begin(Work::Downloading);
                }
                session.progress(Work::Downloading, done, total);
                if done >= total {
                    break Fetched::Done;
                }
                let (started, progressed, had) = running.get_or_insert((now, now, done));
                if done > *had {
                    *had = done;
                    *progressed = now;
                }
                if peers == 0 && now.saturating_sub(*started) > NO_PEER_MS {
                    break Fetched::Not(format!("no peer in {} s", NO_PEER_MS / 1000));
                }
                if now.saturating_sub(*progressed) > STALL_MS {
                    break Fetched::Not(format!("no piece for {} s", STALL_MS / 1000));
                }
            }
            Progress::Failed(why) => break Fetched::Not(why),
        }
        win::sleep(100);
    };
    session.torrents.stop();
    outcome
}

fn part_of(total: u64, ppm: u32) -> u64 {
    (u128::from(total) * u128::from(ppm) / 1_000_000) as u64
}

/// Whether each of `files` (index, path) is whole: by the record, when it
/// was checked as it is now; else every piece of it hashed. `None`: torrent
/// off or stopped.
pub fn whole(session: &mut Session, signed: &Signed, files: &[(usize, String)]) -> Option<Vec<bool>> {
    if files.is_empty() {
        return Some(Vec::new());
    }
    if !session.torrents.start_check(&signed.bytes, &signed.torrent, files) {
        return None;
    }
    let mut reading = false;
    loop {
        if !session.pump() {
            session.torrents.stop();
            return None;
        }
        match session.torrents.checked_files() {
            Ok(Checked::Whole(whole)) => {
                return Some(files.iter().map(|(index, _)| whole.iter().any(|file| file.index == *index)).collect());
            }
            // From the first bytes read: files the record trusts have none.
            Ok(Checked::Running { done, total }) => {
                if done > 0 {
                    if !reading {
                        reading = true;
                        session.begin(Work::CheckingFiles);
                    }
                    session.progress(Work::CheckingFiles, done, total);
                }
                win::sleep(100);
            }
            Err(()) => return None,
        }
    }
}

/// From the ZIP, in `game\torrent`.
const BOOTSTRAP: &str = "skhid-bootstrap.torrent";

/// Unsigned, so taken only as the checked ZIP installed it; the script that
/// fetches its files pins them.
fn installed_bootstrap(layout: &Layout) -> Option<(Vec<u8>, Torrent)> {
    let name = format!("game/torrent/{BOOTSTRAP}");
    let installed = crate::read_installed(layout)?;
    let entry = installed.files.iter().find(|file| file.name == name)?;
    let bytes = win::read_file(&layout.place(&name), MAX_TORRENT).ok()?;
    if updater_logic::sha256::digest(&bytes) != entry.sha256 {
        return None;
    }
    let torrent = torrent::parse(&bytes).ok()?;
    Some((bytes, torrent))
}

fn keep_copy(live: &str, copy: &str, kept: &str) -> Result<(), String> {
    let staged = format!("{copy}.skhid-new");
    win::create_folders(kept).map_err(win::error_text)?;
    std::fs::copy(live, &staged).map_err(|error| format!("{error}"))?;
    win::rename(&staged, copy, true).map_err(win::error_text)
}

/// In `game\torrent`: the bootstrap's kept files.
const KEPT: &str = "bootstrap";

/// The update check's half beside the site's (`main.rs` `check`), asked
/// while `go_on` (the site has not answered): the newest revision the
/// release signed, from its DHT item (`updater_logic::newest`), never lower
/// than what this folder has. Its torrent, when newer than the run's, comes
/// from its swarm and is kept as [`FOUND`] for [`trusted`]. `None`: torrent
/// off, or nothing named.
pub fn discover(session: &mut Session, layout: &Layout, go_on: &mut dyn FnMut(&mut Session) -> bool) -> Option<u64> {
    if !session.torrents.allowed() || crate::signed::key().is_none() {
        return None;
    }
    let have = offered(session, layout).map_or(0, |signed| signed.revision);
    let floor = crate::signed::installed(layout).max(1);
    log!("torrent: the DHT asked for a release of revision {floor} or newer");
    session.torrents.start_discovery(floor, have);
    let mut until = win::ticks() + NEWEST_MS;
    while session.pump() && go_on(session) && session.torrents.discovering(&mut until) {
        win::sleep(100);
    }
    let named = session.torrents.discovered();
    session.torrents.stop();
    let (revision, torrent) = named?;
    if let Some(bytes) = torrent {
        keep(layout, revision, &bytes);
        session.torrents.forget();
    }
    Some(revision)
}

fn keep(layout: &Layout, revision: u64, bytes: &[u8]) {
    let path = format!("{}\\{FOUND}", layout.torrent_dir);
    if win::read_file(&path, MAX_TORRENT).is_ok_and(|kept| kept == bytes) {
        return;
    }
    let staged = format!("{path}.skhid-new");
    match win::write_file(&staged, bytes).and_then(|()| win::rename(&staged, &path, true)) {
        Ok(()) => log!("torrent: revision {revision} from the DHT and its swarm kept as {FOUND}"),
        Err(code) => log!("torrent: {FOUND} cannot be written: {}", win::error_text(code)),
    }
}

pub fn file_index(torrent: &Torrent, path: &str) -> Option<usize> {
    torrent.files.iter().position(|file| file.path == path)
}

/// The Skhid files of a torrent: every file but the original game's and
/// the patches.
pub fn skhid_files(torrent: &Torrent) -> Vec<usize> {
    (0..torrent.files.len())
        .filter(|&index| {
            let file = &torrent.files[index];
            let in_game = file.path.strip_prefix("game/");
            let patch = in_game.and_then(updater_logic::patches::file_number).is_some();
            // The db is the original's or a base (`crate::base`), never a
            // Skhid file, whatever its size.
            let original = in_game.is_some_and(|name| {
                name == "resources.db"
                    || updater_logic::game::FILES
                        .iter()
                        .any(|(path, pin)| *path == name && pin.size == file.size)
            });
            !patch && !original
        })
        .collect()
}

/// Where a Skhid file is fetched by torrent, beside its place.
pub fn skhid_part(layout: &Layout, path: &str) -> String {
    format!("{}.skhid-torrent", layout.place(path))
}

/// Once the server answers, its archive is installed: the Skhid files
/// fetched by torrent while it could not be reached go.
pub fn remove_skhid_parts(layout: &Layout) {
    let Ok(signed) = trusted(layout) else { return };
    for index in skhid_files(&signed.torrent) {
        let part = skhid_part(layout, &signed.torrent.files[index].path);
        if win::exists(&part) && win::delete(&part).is_ok() {
            log!("removed the left-over torrent download: {part}");
        }
    }
}
