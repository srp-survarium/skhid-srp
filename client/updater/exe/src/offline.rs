//! OFFLINE (launcher patch 19): `srp_offline.exe` and the game against it,
//! in the order of `updater_logic::offline`'s machine. Here are only its
//! child processes and the launcher's progress pipe. PLAY also syncs
//! offline rewards and refreshes previously prepared range data in the background.
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use updater_logic::bot_data::{self as bot_data_logic, Left, LeftEvent};
use updater_logic::offline::{self as logic, Action, Ended, Event, Offline, Outcome, Phase};
use updater_logic::pipe::{FromLauncher, ToLauncher, state};
use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

use crate::bot_data::Files;
use crate::http::{self, HttpError};
use crate::install::Layout;
use crate::log::log;
use crate::pipe::Pipe;
use crate::{exit, leftover, patches, play, route, text, win};

pub fn run(arguments: &[String]) -> u32 {
    let (play_arguments, pipe) = logic::launch(arguments);
    let launcher = match pipe.map(Pipe::connect).transpose() {
        Ok(pipe) => pipe.map(Launcher::new),
        Err(_) => return exit::NO_PIPE,
    };
    let layout = match Layout::find() {
        Ok(layout) => layout,
        Err(path) => {
            crate::message_box(&text::wrong_folder(&path));
            return exit::FAILED;
        }
    };
    crate::log::start(&layout);
    log!("---- updater {} offline in {}", env!("CARGO_PKG_VERSION"), layout.exe_dir);
    let language = win::game_language(&layout.user_dir).unwrap_or(0);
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
    if let Some(code) = to_download(&layout, language) {
        return code;
    }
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
        launcher,
    };
    let (mut state, first) = Offline::start(run.real.is_some());
    run.act(first);
    let outcome = loop {
        if let Offline::Done(outcome) = state {
            break outcome;
        }
        let event = match (&mut run.launcher, state.phase()) {
            (Some(launcher), Some(phase)) => launcher.wait(phase, &run.events.1),
            _ => run.events.1.recv().expect("run holds a sender"),
        };
        log!("offline: {event:?}");
        let (next, action) = state.on(event);
        state = next;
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

/// OFFLINE clicked with files of the bots' left to download, or none that
/// work: the click is noted, and the launcher starts its updater again once
/// this one ends, which downloads them. Says what stands in the way. `None`:
/// offline mode starts, with the files there are.
fn to_download(layout: &Layout, language: u32) -> Option<u32> {
    let mut files = Files::read(layout);
    let usable = files.usable(&mut || true);
    if usable && files.left == Left::Nothing {
        return None;
    }
    let answer = crate::server(layout).and_then(|server| {
        http::get_briefly(&route::decide("offline"), &server, "/bot-data", bot_data_logic::MAX_LIST, &mut |_, _| true)
            .map_or_else(
                |error| if matches!(error, HttpError::Status(404)) { Ok(None) } else { Err(format!("{error:?}")) },
                |bytes| bot_data_logic::parse_list(&bytes).map(Some).map_err(|error| format!("{error:?}")),
            )
    });
    let list = match answer {
        Ok(Some(list)) => list,
        Ok(None) => return None,
        Err(why) => {
            log!("offline: the server's list of the bots' files cannot be had ({why}); the files in place work: {usable}");
            if usable {
                return None;
            }
            files.on(LeftEvent::Clicked { left: files.left.bytes() });
            crate::message_box(bot_data_logic::needs_server(language));
            return Some(exit::FAILED);
        }
    };
    let left = list.missing(&files.ledger);
    if left == 0 {
        return None;
    }
    files.on(LeftEvent::Clicked { left });
    let free = win::free_space(&layout.game_dir).unwrap_or(u64::MAX);
    if let Some(message) = bot_data_logic::too_little_space(language, &layout.game_dir, left, free) {
        log!("offline: {message}");
        crate::message_box(&message);
        return Some(exit::FAILED);
    }
    log!("offline: {left} bytes of the bots' files to download first, by the launcher's updater");
    Some(exit::OK)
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

/// Start only after PLAY created the game. A folder that has never prepared the range
/// should not read gigabytes on behalf of someone who may never open it. The host checks
/// freshness and shares the build with the next range even if PLAY is still loading.
pub fn prepare_range_beside_play(layout: &Layout) {
    if !std::path::Path::new(&layout.game_dir).join("offline").join("made-of-game-data.txt").is_file() {
        return;
    }
    let server = format!("{}\\{}", layout.exe_dir, logic::SERVER);
    match server_command(&server, layout, "prepare-range", None)
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .spawn()
    {
        Ok(_) => log!("play: {} prepare-range started", logic::SERVER),
        Err(e) => log!("play: {} prepare-range not started: {e}", logic::SERVER),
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
    launcher: Option<Launcher>,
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
                    .env(logic::MARKER, "1")
                    .current_dir(&self.layout.exe_dir)
                    .spawn();
                match game {
                    Ok(mut game) => {
                        if let Some(launcher) = self.launcher.take() {
                            launcher.finish();
                        }
                        std::thread::spawn(move || {
                            let status = game.wait();
                            log!("offline: the game ended: {status:?}");
                            let _ = events.send(Event::GameEnded);
                        });
                    }
                    Err(e) => {
                        log!("offline: the game not started: {e}");
                        crate::message_box(&format!("Cannot start the game: {e}"));
                        let _ = events.send(Event::GameNotStarted);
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

/// The launcher owns the window until the game starts. Its close button
/// sends Abort and closes the pipe. A startup failure drops the pipe without
/// the quit message, so the launcher can resume updating and accept a retry.
struct Launcher {
    pipe: Pipe,
    started: Instant,
    last: Option<(Phase, u32)>,
}

impl Launcher {
    fn new(pipe: Pipe) -> Self {
        Self { pipe, started: Instant::now(), last: None }
    }

    fn report(&mut self, phase: Phase) {
        let seconds = self.started.elapsed().as_secs() as u32;
        if self.last != Some((phase, seconds)) {
            self.last = Some((phase, seconds));
            self.pipe.send(ToLauncher::Offline { phase, seconds });
        }
    }

    fn wait(&mut self, phase: Phase, events: &mpsc::Receiver<Event>) -> Event {
        loop {
            self.report(phase);
            let event = events.recv_timeout(Duration::from_millis(100));
            // Check even when ready arrived during the wait. Closing the
            // launcher before readiness must never start a game afterwards.
            if self.pipe.receive().contains(&FromLauncher::Abort) || !self.pipe.is_open() {
                return Event::Cancelled;
            }
            match event {
                Ok(event) => return event,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => unreachable!("run holds a sender"),
            }
        }
    }

    fn finish(mut self) {
        self.pipe.send(ToLauncher::State(state::ABORTED));
        self.pipe.close();
    }
}
