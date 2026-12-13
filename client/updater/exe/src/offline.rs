//! OFFLINE (launcher patch 19): `srp_offline.exe` and the game against it,
//! in the order of `updater_logic::offline`'s machine. Here are only its
//! processes and the waiting box; every choice is the machine's. Also
//! PLAY's sync in the background ([`sync_beside_play`]).
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

use updater_logic::offline::{self as logic, Action, Ended, Event, Offline, Outcome, Phase};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, IDOK, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
    MessageBoxW, PostMessageW, SetDlgItemTextW, WM_COMMAND,
};

use crate::install::Layout;
use crate::log::log;
use crate::{exit, leftover, patches, play, route, text, win};

/// The waiting box's title: the box is found by it.
const BOX_TITLE: &str = "Skhid offline";

pub fn run(play_arguments: &[String]) -> u32 {
    let layout = match Layout::find() {
        Ok(layout) => layout,
        Err(path) => {
            crate::message_box(&text::wrong_folder(&path));
            return exit::FAILED;
        }
    };
    crate::log::start(&layout);
    log!("---- updater {} offline in {}", env!("CARGO_PKG_VERSION"), layout.exe_dir);
    let language = win::documents().as_deref().and_then(win::game_language).unwrap_or(0);
    // The folders PLAY refuses, with its words; and the server of its own.
    if let Err(message) = patches::ready(&layout) {
        crate::message_box(&message);
        return exit::FAILED;
    }
    let server = format!("{}\\{}", layout.exe_dir, logic::SERVER);
    if !win::exists(&server) {
        log!("offline: {server} is missing");
        crate::message_box(&logic::missing(language, "game\\binaries\\x86\\srp_offline.exe"));
        return exit::FAILED;
    }
    let real = match real_server(play_arguments) {
        Ok(real) => real,
        Err(message) => {
            log!("offline: {message}");
            crate::message_box(message);
            return exit::FAILED;
        }
    };
    let game = format!("{}\\survarium_skhid.exe", layout.exe_dir);
    while !leftover::close(&game) {
        if !crate::retry_box(text::TITLE, updater_logic::leftover::cannot_close(Some(language))) {
            log!("offline: an earlier game of this folder still runs: not started");
            return exit::FAILED;
        }
    }
    match &real {
        Some(address) => log!("offline: the real server {address}"),
        None => log!("offline: no real server known: signs in locally only, no sync"),
    }
    let mut run = Running {
        layout: &layout,
        server: &server,
        game: &game,
        real,
        game_arguments: logic::game_arguments(play_arguments),
        language,
        events: mpsc::channel(),
        input: None,
    };
    let waiting = WaitingBox::show(language, run.events.0.clone());
    let (mut state, first) = Offline::start(run.real.is_some());
    waiting.set(state.phase());
    run.act(first);
    let outcome = loop {
        if let Offline::Done(outcome) = &state {
            break outcome.clone();
        }
        let event = run.events.1.recv().expect("`run` holds a sender");
        log!("offline: {event:?}");
        let (next, action) = state.on(event);
        state = next;
        waiting.set(state.phase());
        if let Some(action) = action {
            run.act(action);
        }
    };
    log!("offline: {outcome:?}");
    match outcome {
        Outcome::Played | Outcome::Cancelled => exit::OK,
        Outcome::Failed => exit::FAILED,
    }
}

/// The real server's address: the route PLAY would take (a relay build),
/// else the one PLAY's arguments name. `Err`: the relay's file PLAY refuses.
fn real_server(play_arguments: &[String]) -> Result<Option<String>, &'static str> {
    Ok(match play::config()? {
        Some(config) => Some(
            logic::real_server(route::choice(), route::played(), &config.direct.address(), &config.relay.address())
                .to_string(),
        ),
        None => logic::named_server(play_arguments).map(String::from),
    })
}

/// PLAY: the offline rewards waiting go to `real` in the background, never
/// holding the game up (`srp_offline.exe` serialises its runs itself).
pub fn sync_beside_play(layout: &Layout, real: &str) {
    let server = format!("{}\\{}", layout.exe_dir, logic::SERVER);
    match server_command(&server, layout, "sync", Some(real)).spawn() {
        Ok(_) => log!("play: {} sync --real {real} started", logic::SERVER),
        Err(e) => log!("play: {} sync not started: {e}", logic::SERVER),
    }
}

fn server_command(server: &str, layout: &Layout, action: &str, real: Option<&str>) -> Command {
    let mut command = Command::new(server);
    command.arg(action);
    if let Some(real) = real {
        command.args(["--real", real]);
    }
    command
        .current_dir(&layout.exe_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

struct Running<'a> {
    layout: &'a Layout,
    server: &'a str,
    game: &'a str,
    real: Option<String>,
    game_arguments: Vec<String>,
    language: u32,
    events: (Sender<Event>, mpsc::Receiver<Event>),
    /// The server's standard input: closed, the server stops and saves.
    input: Option<ChildStdin>,
}

impl Running<'_> {
    fn act(&mut self, action: Action) {
        log!("offline: {action:?}");
        let events = self.events.0.clone();
        match action {
            Action::StartSync => {
                let command = server_command(self.server, self.layout, "sync", self.real.as_deref()).spawn();
                match command {
                    Ok(mut child) => {
                        std::thread::spawn(move || {
                            let status = child.wait();
                            log!("offline: sync ended: {status:?}");
                            let _ = events.send(Event::SyncEnded);
                        });
                    }
                    Err(e) => {
                        log!("offline: sync not started: {e}");
                        let _ = events.send(Event::SyncEnded);
                    }
                }
            }
            Action::StartServer => {
                let mut command = server_command(self.server, self.layout, "serve", self.real.as_deref());
                match command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() {
                    Ok(mut child) => {
                        self.input = child.stdin.take();
                        let said = child.stdout.take().expect("its standard output, piped");
                        // It says `ready` once it listens; its output ends
                        // as it exits.
                        std::thread::spawn(move || {
                            for line in BufReader::new(said).lines().map_while(Result::ok) {
                                if line.trim_end() == logic::READY {
                                    let _ = events.send(Event::Listening);
                                }
                            }
                            let status = child.wait().expect("a child of this process");
                            let _ = events.send(Event::ServerEnded(Ended::of_code(status.code().unwrap_or(-1))));
                        });
                    }
                    Err(e) => {
                        let _ = events.send(Event::ServerEnded(Ended::NotRun(e.to_string())));
                    }
                }
            }
            Action::StartGame => {
                let game = Command::new(self.game)
                    .args(&self.game_arguments)
                    .current_dir(&self.layout.exe_dir)
                    .spawn();
                match game {
                    Ok(mut game) => {
                        std::thread::spawn(move || {
                            let status = game.wait();
                            log!("offline: the game ended: {status:?}");
                            let _ = events.send(Event::GameEnded);
                        });
                    }
                    Err(e) => {
                        log!("offline: the game not started: {e}");
                        crate::message_box(&format!("Cannot start the game: {e}"));
                        let _ = events.send(Event::GameEnded);
                    }
                }
            }
            Action::StopServer => self.input = None,
            Action::Tell(failure) => {
                crate::message_box(&logic::failure(self.language, &failure));
            }
        }
    }
}

/// "Starting the offline server..." with the time it has taken and one
/// button, Cancel, on a thread of its own while the machine says
/// ([`Offline::phase`]). Closed by the player: [`Event::Cancelled`].
struct WaitingBox {
    /// 0: closed; else 1 + the phase.
    phase: Arc<AtomicU8>,
}

impl WaitingBox {
    fn show(language: u32, events: Sender<Event>) -> Self {
        let phase = Arc::new(AtomicU8::new(1));
        let shared = phase.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let words = move |phase: Phase| logic::waiting(language, phase, started.elapsed().as_secs());
            let title = win::wide(BOX_TITLE);
            // SAFETY: the box's thread asks for its own id.
            let owner = unsafe { GetCurrentThreadId() };
            let closed = AtomicBool::new(false);
            let ours = AtomicBool::new(false);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let shown = || {
                        // SAFETY: both strings are zero-ended UTF-16 that outlive the calls.
                        let window = unsafe { FindWindowW(win::wide("#32770").as_ptr(), title.as_ptr()) };
                        // SAFETY: a window handle FindWindowW gave, no out pointer.
                        let mine = !window.is_null()
                            && unsafe { GetWindowThreadProcessId(window, core::ptr::null_mut()) } == owner;
                        mine.then_some(window)
                    };
                    let mut named = false;
                    while !closed.load(Ordering::Relaxed) {
                        if let Some(window) = shown() {
                            match phase_of(shared.load(Ordering::Relaxed)) {
                                Some(phase) => {
                                    let body = win::wide(&words(phase));
                                    // SAFETY: the box's window; the text outlives the call.
                                    unsafe { SetDlgItemTextW(window, 0xFFFF, body.as_ptr()) };
                                    if !named {
                                        let cancel = win::wide(logic::cancel(language));
                                        // SAFETY: as above, its OK button.
                                        unsafe { SetDlgItemTextW(window, IDOK, cancel.as_ptr()) };
                                        named = true;
                                    }
                                }
                                None => {
                                    ours.store(true, Ordering::Relaxed);
                                    // SAFETY: the box's window; a command with no pointers.
                                    unsafe { PostMessageW(window, WM_COMMAND, IDOK as usize, 0) };
                                    return;
                                }
                            }
                        }
                        win::sleep(250);
                    }
                });
                let first = phase_of(shared.load(Ordering::Relaxed)).map_or_else(String::new, &words);
                let body = win::wide(&first);
                // SAFETY: both strings are zero-ended UTF-16 that outlive the call.
                unsafe {
                    MessageBoxW(
                        core::ptr::null_mut(),
                        body.as_ptr(),
                        title.as_ptr(),
                        MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST,
                    )
                };
                closed.store(true, Ordering::Relaxed);
            });
            if !ours.load(Ordering::Relaxed) {
                let _ = events.send(Event::Cancelled);
            }
        });
        Self { phase }
    }

    fn set(&self, phase: Option<Phase>) {
        let value = match phase {
            None => 0,
            Some(Phase::Syncing) => 1,
            Some(Phase::Starting) => 2,
        };
        self.phase.store(value, Ordering::Relaxed);
    }
}

fn phase_of(value: u8) -> Option<Phase> {
    match value {
        1 => Some(Phase::Syncing),
        2 => Some(Phase::Starting),
        _ => None,
    }
}
