//! `updater_skhid.exe offline <PLAY's game arguments>`: the launcher's
//! OFFLINE (launcher patch 19, `srp-026g/docs/notes/offline-mode.md`). The
//! updater runs the local server, `srp_offline.exe`, and the game against it:
//! the rewards waiting are sent first (`sync`, when the real server is
//! known), then `serve` until it says it listens, then the game; when the
//! game ends the server's input is closed and it stops, saving.
//!
//! Never a download, never the install lock: a folder that cannot run the
//! game is refused, nothing else.
use alloc::{format, string::String, vec::Vec};

use crate::diagnosis::Via;
use crate::route::Choice;

/// The local server, beside the updater.
pub const SERVER: &str = "srp_offline.exe";
/// Its login port, on this computer only.
pub const LOGIN: &str = "127.0.0.1:47234";
/// The line `serve` writes to its standard output once it listens.
pub const READY: &str = "ready";
/// The game's switch to the offline sign-in (patch 139).
pub const FLAG: &str = "-skhid_offline";
const SERVER_ARGUMENT: &str = "-server=";

/// The offline command's game arguments, or `None` for another command.
pub fn command<S: AsRef<str>>(line: &[S]) -> Option<&[S]> {
    match line {
        [_, action, rest @ ..] if action.as_ref() == "offline" => Some(rest),
        _ => None,
    }
}

/// The server PLAY's arguments name (a build without the relay's file).
pub fn named_server<S: AsRef<str>>(play: &[S]) -> Option<&str> {
    play.iter().find_map(|argument| argument.as_ref().strip_prefix(SERVER_ARGUMENT))
}

/// The game's arguments: PLAY's without a server of their own, then the
/// local server and the offline sign-in.
pub fn game_arguments<S: AsRef<str>>(play: &[S]) -> Vec<String> {
    let mut arguments: Vec<String> = play
        .iter()
        .map(AsRef::as_ref)
        .filter(|argument| !argument.starts_with(SERVER_ARGUMENT) && *argument != FLAG)
        .map(String::from)
        .collect();
    arguments.push(format!("{SERVER_ARGUMENT}{LOGIN}"));
    arguments.push(FLAG.into());
    arguments
}

/// The real server's address the rewards go to: the route PLAY would take,
/// without its check (the relay when chosen, or when PLAY last went
/// through it on Automatic; else direct).
pub fn real_server<'a>(choice: Choice, played: Option<Via>, direct: &'a str, relay: &'a str) -> &'a str {
    match (choice, played) {
        (Choice::Relay, _) | (Choice::Automatic, Some(Via::Relay)) => relay,
        _ => direct,
    }
}

/// How the server's process ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Exit code 0: stopped, everything saved.
    Clean,
    /// Another exit code (2: it could not start).
    Code(i32),
    /// It could not be started: Windows' reason.
    NotRun(String),
}

impl Ended {
    pub fn of_code(code: i32) -> Self {
        if code == 0 { Self::Clean } else { Self::Code(code) }
    }
}

/// What the updater waits on. Each comes once at most from each process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// `sync` ended, however (its rewards wait for the next one otherwise).
    SyncEnded,
    /// `serve` said [`READY`].
    Listening,
    ServerEnded(Ended),
    GameEnded,
    /// The player closed the waiting box.
    Cancelled,
}

/// What the updater does on a transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    StartSync,
    StartServer,
    StartGame,
    /// Close the server's input: it stops and saves.
    StopServer,
    /// A box: the server failed.
    Tell(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It ended before it listened.
    NotStarted(Ended),
    /// It ended while the game played.
    Lost(Ended),
    /// It ended with an error when asked to stop.
    Unclean(Ended),
}

/// Why the server is being stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Played,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Played,
    Cancelled,
    Failed,
}

/// What the waiting box says while the game is not started yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Syncing,
    Starting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offline {
    /// `srp_offline.exe sync`: the rewards waiting go to the real server.
    Syncing,
    /// `srp_offline.exe serve`, until it says [`READY`] (behind another
    /// run's hold of the data, it waits for that first).
    Starting,
    /// The game against the local server.
    Playing,
    /// The server's input is closed: until it exits.
    Stopping(Reason),
    Done(Outcome),
}

impl Offline {
    /// With the real server known the rewards waiting are sent first.
    pub fn start(real_known: bool) -> (Self, Action) {
        if real_known {
            (Self::Syncing, Action::StartSync)
        } else {
            (Self::Starting, Action::StartServer)
        }
    }

    pub fn on(self, event: Event) -> (Self, Option<Action>) {
        use Event as E;
        use Offline as O;
        match (self, event) {
            (O::Syncing, E::SyncEnded) => (O::Starting, Some(Action::StartServer)),
            (O::Syncing, E::Cancelled) => (O::Done(Outcome::Cancelled), None),
            (O::Starting, E::Listening) => (O::Playing, Some(Action::StartGame)),
            (O::Starting, E::Cancelled) => (O::Stopping(Reason::Cancelled), Some(Action::StopServer)),
            (O::Starting, E::ServerEnded(ended)) => {
                (O::Done(Outcome::Failed), Some(Action::Tell(Failure::NotStarted(ended))))
            }
            (O::Playing, E::GameEnded) => (O::Stopping(Reason::Played), Some(Action::StopServer)),
            // The game sees its server gone; the updater has nothing left to run.
            (O::Playing, E::ServerEnded(ended)) => {
                (O::Done(Outcome::Failed), Some(Action::Tell(Failure::Lost(ended))))
            }
            (O::Stopping(reason), E::ServerEnded(Ended::Clean)) => (
                O::Done(match reason {
                    Reason::Played => Outcome::Played,
                    Reason::Cancelled => Outcome::Cancelled,
                }),
                None,
            ),
            (O::Stopping(_), E::ServerEnded(ended)) => {
                (O::Done(Outcome::Failed), Some(Action::Tell(Failure::Unclean(ended))))
            }
            // Late: the player's Cancel as the box closed for the game,
            // `ready` after a cancel, anything after the end (a sync that
            // ends after a cancel).
            (state @ (O::Playing | O::Stopping(_)), E::Cancelled)
            | (state @ O::Stopping(Reason::Cancelled), E::Listening)
            | (state @ O::Done(_), _) => (state, None),
            (state, event) => unreachable!("offline: {event:?} while {state:?}"),
        }
    }

    /// The waiting box's text while it is shown, `None`: no box.
    pub fn phase(&self) -> Option<Phase> {
        match self {
            Self::Syncing => Some(Phase::Syncing),
            Self::Starting => Some(Phase::Starting),
            Self::Playing | Self::Stopping(_) | Self::Done(_) => None,
        }
    }
}

/// The languages of `diagnosis::next_try`: 0 English, 1 Russian, 2
/// Ukrainian, 3 German, 4 Polish.
pub fn waiting(language: u32, phase: Phase, seconds: u64) -> String {
    let elapsed = format!("{}:{:02}", seconds / 60, seconds % 60);
    let (syncing, starting) = match language {
        1 => (
            "Награды за матчи с ботами офлайн отправляются на сервер...",
            "Запускается офлайн-сервер на этом компьютере. Первый запуск готовит данные игры и может занять несколько минут.",
        ),
        2 => (
            "Нагороди за матчі з ботами офлайн надсилаються на сервер...",
            "Запускається офлайн-сервер на цьому комп'ютері. Перший запуск готує дані гри й може тривати кілька хвилин.",
        ),
        3 => (
            "Die Belohnungen der Offline-Botmatches werden an den Server gesendet...",
            "Der Offline-Server auf diesem Computer startet. Der erste Start bereitet die Spieldaten vor und kann einige Minuten dauern.",
        ),
        4 => (
            "Nagrody z meczów offline z botami są wysyłane na serwer...",
            "Uruchamia się serwer offline na tym komputerze. Pierwsze uruchomienie przygotowuje dane gry i może potrwać kilka minut.",
        ),
        _ => (
            "Sending the rewards of your offline bot matches to the server...",
            "Starting the offline server on this computer. The first start prepares the game's data and can take a few minutes.",
        ),
    };
    let text = match phase {
        Phase::Syncing => syncing,
        Phase::Starting => starting,
    };
    format!("{text}\n\n{elapsed}")
}

/// The waiting box's one button.
pub fn cancel(language: u32) -> &'static str {
    match language {
        1 => "Отмена",
        2 => "Скасувати",
        3 => "Abbrechen",
        4 => "Anuluj",
        _ => "Cancel",
    }
}

fn ended(language: u32, ended: &Ended) -> String {
    match (language, ended) {
        (1, Ended::Code(code)) => format!("код выхода {code}"),
        (2, Ended::Code(code)) => format!("код виходу {code}"),
        (3, Ended::Code(code)) => format!("Exit-Code {code}"),
        (4, Ended::Code(code)) => format!("kod wyjścia {code}"),
        (_, Ended::Code(code)) => format!("exit code {code}"),
        (_, Ended::NotRun(reason)) => reason.clone(),
        (_, Ended::Clean) => "0".into(),
    }
}

/// The box of a server that failed.
pub fn failure(language: u32, failure: &Failure) -> String {
    let log = "game\\logs\\srp_offline.<date>.log";
    match (language, failure) {
        (1, Failure::NotStarted(how)) => format!("Офлайн-сервер не запустился ({}). Подробности: {log}.", ended(1, how)),
        (1, Failure::Lost(how)) => format!("Офлайн-сервер остановился во время игры ({}). Подробности: {log}.", ended(1, how)),
        (1, Failure::Unclean(how)) => format!("Офлайн-сервер завершился с ошибкой ({}); последний матч мог не сохраниться. Подробности: {log}.", ended(1, how)),
        (2, Failure::NotStarted(how)) => format!("Офлайн-сервер не запустився ({}). Подробиці: {log}.", ended(2, how)),
        (2, Failure::Lost(how)) => format!("Офлайн-сервер зупинився під час гри ({}). Подробиці: {log}.", ended(2, how)),
        (2, Failure::Unclean(how)) => format!("Офлайн-сервер завершився з помилкою ({}); останній матч міг не зберегтися. Подробиці: {log}.", ended(2, how)),
        (3, Failure::NotStarted(how)) => format!("Der Offline-Server ist nicht gestartet ({}). Details: {log}.", ended(3, how)),
        (3, Failure::Lost(how)) => format!("Der Offline-Server hat sich während des Spiels beendet ({}). Details: {log}.", ended(3, how)),
        (3, Failure::Unclean(how)) => format!("Der Offline-Server endete mit einem Fehler ({}); das letzte Match ist vielleicht nicht gespeichert. Details: {log}.", ended(3, how)),
        (4, Failure::NotStarted(how)) => format!("Serwer offline się nie uruchomił ({}). Szczegóły: {log}.", ended(4, how)),
        (4, Failure::Lost(how)) => format!("Serwer offline zatrzymał się w trakcie gry ({}). Szczegóły: {log}.", ended(4, how)),
        (4, Failure::Unclean(how)) => format!("Serwer offline zakończył się błędem ({}); ostatni mecz mógł się nie zapisać. Szczegóły: {log}.", ended(4, how)),
        (_, Failure::NotStarted(how)) => format!("The offline server did not start ({}). Details: {log}.", ended(0, how)),
        (_, Failure::Lost(how)) => format!("The offline server stopped during the game ({}). Details: {log}.", ended(0, how)),
        (_, Failure::Unclean(how)) => format!("The offline server ended with an error ({}); the last match may not be saved. Details: {log}.", ended(0, how)),
    }
}

/// The box of a folder that cannot play offline: `file` is missing.
pub fn missing(language: u32, file: &str) -> String {
    match language {
        1 => format!("Офлайн-игра невозможна: нет файла {file}. Скопируйте файлы Skhid снова."),
        2 => format!("Офлайн-гра неможлива: немає файлу {file}. Скопіюйте файли Skhid знову."),
        3 => format!("Offline-Spiel nicht möglich: {file} fehlt. Kopiere die Skhid-Dateien erneut."),
        4 => format!("Gra offline niemożliwa: brak pliku {file}. Skopiuj pliki Skhid ponownie."),
        _ => format!("Cannot play offline: {file} is missing. Copy the Skhid files again."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_and_its_arguments() {
        assert_eq!(command(&["u.exe", "offline", "-a"]), Some(&["-a"][..]));
        assert_eq!(command(&["u.exe", "offline"]), Some(&[][..] as &[&str]));
        assert_eq!(command(&["u.exe", "play", "-a"]), None);
        assert_eq!(command(&["u.exe"]), None);
        let play = ["-server=skhid.link:47234", "-minimum_resources_memory_size=768", FLAG];
        assert_eq!(named_server(&play), Some("skhid.link:47234"));
        assert_eq!(named_server(&["-x"]), None);
        assert_eq!(
            game_arguments(&play),
            ["-minimum_resources_memory_size=768", "-server=127.0.0.1:47234", FLAG]
        );
    }

    #[test]
    fn the_real_server_is_plays_route() {
        let (d, r) = ("direct:1", "relay:1");
        assert_eq!(real_server(Choice::Relay, None, d, r), r);
        assert_eq!(real_server(Choice::Relay, Some(Via::Direct), d, r), r);
        assert_eq!(real_server(Choice::Automatic, Some(Via::Relay), d, r), r);
        assert_eq!(real_server(Choice::Automatic, Some(Via::Direct), d, r), d);
        assert_eq!(real_server(Choice::Automatic, None, d, r), d);
        assert_eq!(real_server(Choice::Direct, Some(Via::Relay), d, r), d);
    }

    fn run(real: bool, events: &[Event]) -> (Offline, Vec<Action>) {
        let (mut state, first) = Offline::start(real);
        let mut actions = alloc::vec![first];
        for event in events {
            let (next, action) = state.on(event.clone());
            state = next;
            actions.extend(action);
        }
        (state, actions)
    }

    #[test]
    fn a_played_game() {
        use Action::*;
        let events = [Event::SyncEnded, Event::Listening, Event::GameEnded, Event::ServerEnded(Ended::Clean)];
        assert_eq!(
            run(true, &events),
            (Offline::Done(Outcome::Played), alloc::vec![StartSync, StartServer, StartGame, StopServer])
        );
        assert_eq!(
            run(false, &events[1..]),
            (Offline::Done(Outcome::Played), alloc::vec![StartServer, StartGame, StopServer])
        );
    }

    #[test]
    fn cancelled_and_failed() {
        use Action::*;
        assert_eq!(run(true, &[Event::Cancelled]), (Offline::Done(Outcome::Cancelled), alloc::vec![StartSync]));
        assert_eq!(
            run(false, &[Event::Cancelled, Event::Listening, Event::ServerEnded(Ended::Clean)]),
            (Offline::Done(Outcome::Cancelled), alloc::vec![StartServer, StopServer])
        );
        let two = Ended::of_code(2);
        assert_eq!(
            run(false, &[Event::ServerEnded(two.clone())]),
            (Offline::Done(Outcome::Failed), alloc::vec![StartServer, Tell(Failure::NotStarted(two.clone()))])
        );
        assert_eq!(
            run(false, &[Event::Listening, Event::ServerEnded(two.clone())]),
            (Offline::Done(Outcome::Failed), alloc::vec![StartServer, StartGame, Tell(Failure::Lost(two.clone()))])
        );
        assert_eq!(
            run(false, &[Event::Listening, Event::GameEnded, Event::ServerEnded(two.clone())]),
            (
                Offline::Done(Outcome::Failed),
                alloc::vec![StartServer, StartGame, StopServer, Tell(Failure::Unclean(two))]
            )
        );
    }

    #[test]
    fn late_events_change_nothing() {
        // The player's Cancel as the box closed for the game.
        let (state, actions) = run(false, &[Event::Listening, Event::Cancelled]);
        assert_eq!((state, actions.len()), (Offline::Playing, 2));
        let (state, _) = run(false, &[Event::Listening, Event::GameEnded, Event::Cancelled]);
        assert_eq!(state, Offline::Stopping(Reason::Played));
        // `ready` after a cancel; the sync's end after one.
        let (state, actions) = run(false, &[Event::Cancelled, Event::Listening]);
        assert_eq!((state, actions.len()), (Offline::Stopping(Reason::Cancelled), 2));
        assert_eq!(run(true, &[Event::Cancelled, Event::SyncEnded]).0, Offline::Done(Outcome::Cancelled));
    }

    #[test]
    #[should_panic(expected = "offline: GameEnded while Starting")]
    fn an_event_that_cannot_come_is_a_bug() {
        let _ = Offline::Starting.on(Event::GameEnded);
    }

    #[test]
    fn the_box_shows_while_the_game_is_not_started() {
        assert_eq!(Offline::Syncing.phase(), Some(Phase::Syncing));
        assert_eq!(Offline::Starting.phase(), Some(Phase::Starting));
        assert_eq!(Offline::Playing.phase(), None);
        assert!(waiting(0, Phase::Starting, 125).ends_with("\n\n2:05"));
        for language in 0..6 {
            assert!(!failure(language, &Failure::Lost(Ended::Code(2))).is_empty());
            assert!(missing(language, SERVER).contains(SERVER));
        }
    }
}
