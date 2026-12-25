//! The unified server for the **0.26g** client: the 0.26g login server (TLS
//! sign-in, TCP 1234), lobby (UDP 1235) and match server (UDP 1236) of
//! `srp::v026g`, and the web page (HTTP 8088), in **one process** sharing a
//! single [`SessionStore`], so a client signed in at the login server is
//! recognised by the lobby and the match server. The 0.26g client is
//! started with `-server=<host>:1234`. The web page is the 0.26g one
//! (`web_server::run_026g`): its admin acts on the 0.26g accounts and
//! tells the lobby.
//!
//! The 0.21d servers (login, presence, lobby, match) are in `srp-021d/`,
//! a workspace of their own.
//!
//! Each server runs on its own supervised thread: a panic or error in one is
//! logged and the server is restarted, so no single server can take down the
//! whole process. Accounts are kept in `<SRP_DATA_DIR>/srp.db` (see
//! `session::persist` and `session::v026g::persist`); saver threads write
//! changes every 2 s, and Ctrl+C (or closing the console) writes the rest
//! before exiting.

mod logger;

use std::backtrace::{Backtrace, BacktraceStatus};
use std::panic::AssertUnwindSafe;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use log::LevelFilter;
use logger::LogEnd;
use session::SessionStore;
use session::v026g::GameAccounts;
use srp::v026g::settling::Settling;
use srp::v026g::{Options, Stack};

/// Delay before restarting a server that exited, to avoid a hot crash loop.
const RESTART_DELAY: Duration = Duration::from_secs(1);

type Run = Box<dyn Fn(Arc<SessionStore>) -> std::io::Result<()> + Send>;

fn main() -> ExitCode {
    // A single level from RUST_LOG (e.g. `RUST_LOG=debug`), defaulting to info.
    let level = std::env::var("RUST_LOG")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(LevelFilter::Info);
    // Dropped last: the log is whole however this function is left, by a return or by a panic.
    let log_end = logger::init(level).expect("failed to install logger");
    log_panics();
    match serve(&log_end) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("srp: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Start the servers and keep them running. `Err`: why the process cannot serve.
fn serve(log_end: &LogEnd) -> Result<(), String> {
    // Before any server: a bad setting would restart it forever.
    vostok::config::load().map_err(|error| error.to_string())?;
    // A minimum revision it can't read stops it, rather than let older games in.
    let min_patch_revision =
        lobby_server::v026g::min_patch_revision_from_env().map_err(|error| error.to_string())?;
    // The players' game files, before anything reads an item or a map:
    // the accounts are checked against their dictionary when they load,
    // the code's items and the minimum revision here.
    let data = survarium::v026g::game_data::init().map_err(|error| error.to_string())?;
    srp::v026g::check_game_data(min_patch_revision, data).map_err(|error| error.to_string())?;

    // Accounts are loaded before any server can sign one in. (The store's
    // queue is the 0.21d lobby's, which srp does not run: its window is
    // the default.)
    let store = SessionStore::from_env(session::DEFAULT_GATHER_WINDOW)
        .map(Arc::new)
        .map_err(|error| format!("cannot load the accounts: {error}"))?;
    store.spawn_saver();
    // What a 0.26g account owns: the `g26_*` tables of the same database.
    let accounts = GameAccounts::from_env()
        .map(Arc::new)
        .map_err(|error| format!("cannot load the 0.26g accounts: {error}"))?;
    store.restore_026g_names(&accounts);
    accounts.spawn_saver();
    // Set once the servers run: the matches' ends still to be written.
    let settling = Arc::new(OnceLock::<Arc<Settling>>::new());
    let on_exit = (store.clone(), accounts.clone());
    let ends = settling.clone();
    let at_stop = log_end.clone();
    let stop = ctrlc::set_handler(move || {
        log::info!("srp: stopping; saving the accounts");
        if let Some(settling) = ends.get() {
            settling.finish_to_stop();
        }
        on_exit.0.flush();
        on_exit.1.flush();
        log::info!("srp: stopped");
        // `exit` drops nothing.
        at_stop.write_out();
        std::process::exit(0);
    });
    if let Err(error) = stop {
        log::warn!("srp: no Ctrl+C handler ({error}); changes of the last seconds may be lost");
    }

    // The 0.26g login server, lobby and match server. An address in use
    // stops srp here: nothing would restart into a free one.
    let stack = Stack::start(store.clone(), accounts, Options::from_env()).map_err(|error| {
        format!(
            "cannot start the 0.26g servers: {error} (if it is not about SRP_BOT_TUNING: is another \
             srp running, or a port of SRP_LOGIN_PORT / SRP_LOBBY_PORT / SRP_MATCH_PORT or the \
             voice port, the match port + 1, taken?)"
        )
    })?;
    // Only this server starts them: it is set once.
    let _ = settling.set(stack.settling.clone());

    // The web page over the 0.26g accounts; it tells the lobby what it
    // changes.
    let game = stack.web_game();
    let servers: [(&str, Run); 1] = [(
        "web",
        Box::new(move |store| web_server::run_026g(store, game.clone())),
    )];

    let handles: Vec<_> = servers
        .into_iter()
        .map(|(name, run)| {
            let store = store.clone();
            thread::Builder::new()
                .name(name.to_string())
                .spawn(move || supervise(name, store, run))
                .expect("failed to spawn server thread")
        })
        .collect();

    log::info!(
        "srp: started the 0.26g login ({}), lobby ({}) and match ({}) servers and the web page",
        stack.login_addr,
        stack.lobby_addr,
        stack.match_addr
    );

    for handle in handles {
        let _ = handle.join();
    }
    Ok(())
}

/// Record every panic's message and location in the originating server's log.
/// Connection handlers and the supervisor contain panics with `catch_unwind`,
/// which otherwise leaves only a "panicked" line and loses the reason to stderr.
fn log_panics() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = thread::current();
        let thread = thread.name().unwrap_or("<unnamed>");
        // What goes wrong on the log's own writer cannot go through it: stderr is what is left.
        if thread == logger::WRITER_THREAD {
            return default_hook(info);
        }
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");
        let location = info
            .location()
            .map(|location| location.to_string())
            .unwrap_or_default();
        // Route by the source crate, since connection threads are unnamed.
        let target = [
            ("login-server", "login_server"),
            ("lobby-server", "lobby_server"),
            ("match-server", "match_server"),
        ]
        .into_iter()
        .find(|(directory, _)| location.contains(directory))
        .map_or("srp", |(_, target)| target);
        // In the log when `RUST_BACKTRACE` asks for it. The default hook would write to stderr here, on the thread that
        // panicked, and that write can stand still like any other.
        let backtrace = Backtrace::capture();
        let backtrace = match backtrace.status() {
            BacktraceStatus::Captured => format!("\n{backtrace}"),
            _ => String::new(),
        };
        log::error!(target: target, "panic in thread '{thread}' at {location}: {message}{backtrace}");
    }));
}

/// Run one server forever, restarting it (after a short delay) if it returns or
/// panics. Keeps a crashing server from bringing down the others.
fn supervise(name: &str, store: Arc<SessionStore>, run: Run) {
    loop {
        let store = store.clone();
        match std::panic::catch_unwind(AssertUnwindSafe(|| (*run)(store))) {
            Ok(Ok(())) => log::warn!("{name} server exited; restarting"),
            Ok(Err(error)) => log::error!("{name} server failed: {error}; restarting"),
            Err(_) => log::error!("{name} server panicked; restarting"),
        }
        thread::sleep(RESTART_DELAY);
    }
}
