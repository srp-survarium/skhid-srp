//! `updater_skhid.exe range <token>`: the shooting range.
//!
//! The patched game starts the updater with the lobby's link `range <token>`.
//! The run follows `updater_logic::range`'s machine; here are only its
//! Windows steps: the site (the replay download's rules: the configured
//! site, the run's route, HTTPS, no redirect, no cookie), the setup's file,
//! and the local host, `srp_offline.exe range`, started with no window, its
//! standard output a pipe for its one `ready <port>` line.
//!
//! Never a window or a message box, on any path: no install lock, no game
//! restart, no launcher. What goes wrong goes to the run's log (the token by
//! its first 6 digits) and to the site's `failed` call. The host is not tied
//! to the updater (no job object, its input and errors not ours): once it
//! said `ready` the updater exits and the host runs on.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use updater_logic::range::{self, Action, Event, Outcome, Range, Silence, Token};
use updater_logic::route::SiteRoute;
use updater_logic::url::Url;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::http::{self, HttpError};
use crate::install::Layout;
use crate::log::log;
use crate::{exit, win};

/// The most bytes a `ready` or `failed` answer may have: the site's answer
/// is read and dropped.
const ANSWER_LIMIT: usize = 4096;
/// How often the setup's GET is tried when the network broke it off, and
/// the pause between. The site answers a token once, so a try that reached
/// it is never repeated: only a request that did not get an answer.
const TRIES: u32 = 2;
const PAUSE_MS: u32 = 1000;

pub fn run(arguments: &[String]) -> u32 {
    // No folder of the game: nowhere to log, and no site to tell.
    let Ok(layout) = Layout::find() else {
        return exit::FAILED;
    };
    crate::log::start(&layout);
    log!("---- updater {} range started in {}", env!("CARGO_PKG_VERSION"), layout.exe_dir);
    let token = match range::parse(arguments) {
        Ok(token) => token,
        Err(error) => {
            log!("range: arguments refused ({error:?}): nothing done");
            return exit::FAILED;
        }
    };
    log!("range: token {}...", token.hint());
    let server = match crate::server(&layout) {
        Ok(server) => server,
        Err(message) => {
            log!("range: FAILED (server address): {message}");
            return exit::FAILED;
        }
    };
    let mut run = Running {
        site: crate::route::decide("range"),
        server,
        folder: format!("{}\\{}", layout.game_dir, range::FOLDER),
        setup_path: format!("{}\\{}\\{}", layout.game_dir, range::FOLDER, token.setup_name()),
        host_path: format!("{}\\{}", layout.exe_dir, range::HOST),
        layout,
        token,
        setup: Vec::new(),
        host: None,
        line: None,
    };
    let (mut state, mut actions) = Range::start();
    loop {
        let mut events = Vec::new();
        for action in actions {
            log!("range: {action:?}");
            events.extend(run.act(action));
        }
        // Each step yields one event at most; the machine makes the next.
        let Some(event) = events.pop() else { break };
        log!("range: {event:?}");
        (state, actions) = state.on(event);
    }
    match state {
        Range::Done(Outcome::Ready(port)) => {
            log!("range: the host listens on 127.0.0.1:{port}; the site has its port; exit 0");
            exit::OK
        }
        Range::Done(Outcome::Failed(failure)) => {
            log!("range: FAILED ({failure:?}, code {})", failure.code());
            exit::FAILED
        }
        other => {
            log!("range: stopped while {other:?}");
            exit::FAILED
        }
    }
}

struct Running {
    layout: Layout,
    site: SiteRoute,
    server: Url,
    token: Token,
    folder: String,
    setup_path: String,
    host_path: String,
    setup: Vec<u8>,
    host: Option<Child>,
    /// The host's first line, as the reader thread found it.
    line: Option<mpsc::Receiver<Result<Vec<u8>, Silence>>>,
}

impl Running {
    fn act(&mut self, action: Action) -> Option<Event> {
        match action {
            Action::FetchSetup => Some(self.fetch()),
            Action::WriteSetup => Some(self.write()),
            Action::StartHost => Some(self.start_host()),
            Action::AwaitReady => Some(self.await_ready()),
            Action::ReportReady(port) => Some(self.report(&self.token.ready_route(port))),
            Action::StopHost => {
                if let Some(mut host) = self.host.take() {
                    match host.kill() {
                        Ok(()) => log!("range: the host is stopped"),
                        Err(e) => log!("range: the host could not be stopped: {e}"),
                    }
                }
                None
            }
            Action::DeleteSetup => {
                match win::delete(&self.setup_path) {
                    Ok(()) => log!("range: the setup's file is deleted"),
                    Err(code) if win::is_missing(code) => {}
                    Err(code) => log!("range: the setup's file could not be deleted ({})", win::error_text(code)),
                }
                None
            }
            Action::ReportFailure(failure) => {
                // Best effort: its outcome changes nothing.
                let _ = self.report(&self.token.failed_route(failure));
                None
            }
        }
    }

    fn fetch(&mut self) -> Event {
        let route = self.token.setup_route();
        for attempt in 1..=TRIES {
            match http::get(&self.site, &self.server, &route, range::MAX_SETUP, &mut |_, _| true) {
                Ok(body) if range::setup_fits(&body) => {
                    log!("range: the setup came, {} bytes", body.len());
                    self.setup = body;
                    return Event::Fetched;
                }
                Ok(body) => {
                    log!("range: the setup came with {} bytes: refused", body.len());
                    return Event::NotFetched;
                }
                // The request never left (no connection, no TLS): the site
                // never saw the token. After WinHTTP's send it may have.
                Err(error @ HttpError::Network(step, _))
                    if !matches!(step, "receive" | "status" | "read") && attempt < TRIES =>
                {
                    log!("range: the setup's GET {attempt} of {TRIES} failed: {error:?}");
                    win::sleep(PAUSE_MS);
                }
                Err(error) => {
                    log!("range: the setup's GET failed: {error:?}");
                    return Event::NotFetched;
                }
            }
        }
        Event::NotFetched
    }

    fn write(&mut self) -> Event {
        let written = win::create_folders(&self.folder).and_then(|()| win::write_file(&self.setup_path, &self.setup));
        self.setup = Vec::new();
        match written {
            Ok(()) => Event::Written,
            Err(code) => {
                log!("range: {} could not be written ({})", self.setup_path, win::error_text(code));
                Event::NotWritten
            }
        }
    }

    fn start_host(&mut self) -> Event {
        if !win::exists(&self.host_path) {
            log!("range: {} is missing", self.host_path);
            return Event::NoHost;
        }
        let spawned = Command::new(&self.host_path)
            .args(range::host_arguments(&self.setup_path, &self.layout.game_dir))
            .current_dir(&self.layout.exe_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut host = match spawned {
            Ok(host) => host,
            Err(e) => {
                log!("range: {} not started: {e}", range::HOST);
                return Event::HostNotStarted;
            }
        };
        log!("range: {} started (process {})", range::HOST, host.id());
        let output = host.stdout.take().expect("its standard output, piped");
        let (said, line) = mpsc::channel();
        // Its first line, up to its line end; the rest is never read. The
        // thread ends with the updater, the pipe's end with it.
        std::thread::spawn(move || {
            let mut line = Vec::new();
            let mut first = BufReader::new(output).take(range::MAX_READY_LINE as u64);
            let found = match first.read_until(b'\n', &mut line) {
                Ok(_) if line.ends_with(b"\n") => Ok(line),
                Ok(_) if line.len() >= range::MAX_READY_LINE => Err(Silence::Other),
                _ => Err(Silence::Ended),
            };
            let _ = said.send(found);
        });
        self.host = Some(host);
        self.line = Some(line);
        Event::HostStarted
    }

    fn await_ready(&mut self) -> Event {
        let Some(line) = self.line.take() else {
            return Event::NoReady(Silence::Ended);
        };
        match line.recv_timeout(Duration::from_millis(u64::from(range::READY_WAIT_MS))) {
            Ok(Ok(text)) => match range::ready_port(&text) {
                Some(port) => Event::Ready(port),
                None => {
                    log!("range: the host's first line is not `ready <port>` ({} bytes)", text.len());
                    Event::NoReady(Silence::Other)
                }
            },
            Ok(Err(silence)) => {
                let status = self.host.as_mut().map(Child::try_wait);
                log!("range: the host said no `ready` ({silence:?}); its end: {status:?}");
                Event::NoReady(silence)
            }
            Err(_) => {
                log!(
                    "range: no `ready` in {} s: the host is left to finish the game data it makes, then it exits",
                    range::READY_WAIT_MS / 1000
                );
                Event::NoReady(Silence::TimedOut)
            }
        }
    }

    /// A GET whose answer is only its status: `ready` and `failed`.
    fn report(&self, route: &str) -> Event {
        let path = route.split('?').next().unwrap_or(route);
        match http::get_briefly(&self.site, &self.server, route, ANSWER_LIMIT, &mut |_, _| true) {
            Ok(_) => {
                log!("range: {} answered 200", hidden(path));
                Event::Reported
            }
            Err(error) => {
                log!("range: {} failed: {error:?}", hidden(path));
                Event::NotReported
            }
        }
    }
}

/// A site path with its token cut to 6 digits, for the log.
fn hidden(path: &str) -> String {
    path.split('/')
        .map(|part| if part.len() == 32 { format!("{}...", &part[..6]) } else { String::from(part) })
        .collect::<Vec<_>>()
        .join("/")
}
