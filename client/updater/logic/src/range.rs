//! The shooting range (`updater_skhid.exe range <token>`): what needs no
//! Windows. The patched game starts the updater with the link the lobby sent
//! (`replay_link_026g.asm`, the link's second shape). The updater fetches the
//! range's setup from the site (`GET <site>/range/<token>`), writes it to
//! `<game>\offline\range-<token>.setup`, starts the local host
//! (`srp_offline.exe range --setup <file> --game <game>`), reads its one line
//! `ready <port>` and tells the site the port (`/range/<token>/ready`); on any
//! failure it tells the site why (`/range/<token>/failed`), as best it can.
//! Then it exits; the host runs on without it.
//!
//! Never a window or a message box: what goes wrong goes to the run's log and
//! to the `failed` call. The token comes from a server and is treated as
//! hostile: exactly 32 lower-case hex digits, or nothing is done.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::num::NonZeroU16;

/// The word after the program's name.
pub const ACTION: &str = "range";
/// The local host, beside the updater (`offline::SERVER`).
pub const HOST: &str = crate::offline::SERVER;
/// The folder of the game (`<game>`) the setup is written into.
pub const FOLDER: &str = "offline";
/// The most bytes a setup may have (the site's limit is the same).
pub const MAX_SETUP: usize = 65_536;
/// How long the host has to say `ready <port>`, from its start: its first
/// one after an update makes the server's game data, minutes on a hard disk.
/// Less than the lobby's wait for it (200 s from the ask, `PREPARE_WAIT`,
/// srp-026g/servers/lobby-server/src/v026g/range.rs), which tells the player.
pub const READY_WAIT_MS: u32 = 180_000;
/// The longest line the host's first one may be, its line end included;
/// `ready 65535\r\n` is 13 bytes.
pub const MAX_READY_LINE: usize = 64;

/// A range link's token, checked: 32 lower-case hex digits.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

/// Never the token itself in a log or a panic: its first 6 digits.
impl core::fmt::Debug for Token {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Token({}...)", self.hint())
    }
}

/// Why the arguments were refused. It never holds the arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentError {
    /// Not one argument after `range`.
    Count(usize),
    Token,
}

/// The range command in a whole command line (the program first): the
/// arguments after `range`. `None` when the action is not exactly `range`.
pub fn command<S: AsRef<str>>(line: &[S]) -> Option<&[S]> {
    match line {
        [_, action, rest @ ..] if action.as_ref() == ACTION => Some(rest),
        _ => None,
    }
}

/// The arguments after `range`: exactly one, 32 lower-case hex digits.
pub fn parse<S: AsRef<str>>(arguments: &[S]) -> Result<Token, ArgumentError> {
    let [token] = arguments else {
        return Err(ArgumentError::Count(arguments.len()));
    };
    let token = token.as_ref();
    if token.len() == 32 && token.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
        Ok(Token(token.into()))
    } else {
        Err(ArgumentError::Token)
    }
}

impl Token {
    /// What the log may say of the token: its first 6 hex digits.
    pub fn hint(&self) -> &str {
        &self.0[..6]
    }

    /// The setup's path on the site.
    pub fn setup_route(&self) -> String {
        format!("/range/{}", self.0)
    }

    /// The call that tells the site the host's port.
    pub fn ready_route(&self, port: Port) -> String {
        format!("/range/{}/ready?port={}", self.0, port.get())
    }

    /// The call that tells the site the range did not start, and why.
    pub fn failed_route(&self, failure: Failure) -> String {
        format!("/range/{}/failed?code={}", self.0, failure.code())
    }

    /// `range-<token>.setup`, in [`FOLDER`].
    pub fn setup_name(&self) -> String {
        format!("range-{}.setup", self.0)
    }
}

/// A setup as the site sent it, checked for its size: 1 to [`MAX_SETUP`]
/// bytes. What it holds is the host's to read.
pub fn setup_fits(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.len() <= MAX_SETUP
}

/// The host's arguments after its program: `range --setup <file> --game
/// <game folder>`.
pub fn host_arguments(setup: &str, game: &str) -> [String; 5] {
    [ACTION.into(), "--setup".into(), setup.into(), "--game".into(), game.into()]
}

/// The host's port, from its `ready` line: never 0.
pub type Port = NonZeroU16;

/// The host's first line: exactly `ready <port>` and its line end (`\n` or
/// `\r\n`), the port 1 to 65535 in decimal without a leading zero. `None`
/// for anything else.
pub fn ready_port(line: &[u8]) -> Option<Port> {
    let line = line.strip_suffix(b"\n")?;
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let digits = line.strip_prefix(b"ready ")?;
    if digits.is_empty() || digits.len() > 5 || digits[0] == b'0' || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let value = digits.iter().fold(0_u32, |n, &c| n * 10 + u32::from(c - b'0'));
    u16::try_from(value).ok().and_then(NonZeroU16::new)
}

/// Why the range did not start: the code the site is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// No `srp_offline.exe` beside the updater.
    NoHost,
    /// It did not say `ready <port>` in time (it ended, said something else,
    /// or said nothing).
    NotReady,
    /// Anything else: the setup could not be fetched or written, the host
    /// could not be started, the site did not take the port.
    Other,
}

impl Failure {
    pub fn code(self) -> u8 {
        match self {
            Self::NoHost => 1,
            Self::NotReady => 2,
            Self::Other => 3,
        }
    }
}

/// Why the host's line did not come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// Its output ended: it exited.
    Ended,
    /// Its first line was not `ready <port>`.
    Other,
    /// Nothing in [`READY_WAIT_MS`]: it still works.
    TimedOut,
}

/// What happened, as the updater sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The site gave the setup, of a size that fits.
    Fetched,
    /// The site did not give it (unknown or used token, the network, a size
    /// that does not fit).
    NotFetched,
    Written,
    NotWritten,
    /// The host is not beside the updater.
    NoHost,
    /// Windows started the host.
    HostStarted,
    /// Windows could not start it.
    HostNotStarted,
    Ready(Port),
    NoReady(Silence),
    /// The site took the port (200).
    Reported,
    /// It did not.
    NotReported,
}

/// What the updater does on a transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    FetchSetup,
    WriteSetup,
    StartHost,
    /// Wait for the host's first line.
    AwaitReady,
    ReportReady(Port),
    /// End the host, which will not be used: it did not say `ready`, or the
    /// site did not take its port (nothing when it has ended already).
    StopHost,
    /// Delete the setup file the host did not take (it deletes it once read).
    DeleteSetup,
    /// `/range/<token>/failed?code=<n>`, best effort.
    ReportFailure(Failure),
}

/// How the run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The host runs and the site has its port.
    Ready(Port),
    Failed(Failure),
}

/// The range's run: one state at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Range {
    Fetching,
    Writing,
    Starting,
    /// The host runs; its line is awaited.
    Waiting,
    /// The site is told the port.
    Reporting(Port),
    Done(Outcome),
}

impl Range {
    pub fn start() -> (Self, Vec<Action>) {
        (Self::Fetching, alloc::vec![Action::FetchSetup])
    }

    /// The next state and what to do, for every state and event. An event
    /// that cannot come in a state (the run's own order makes it impossible)
    /// ends the run as a failure, never a panic: the updater shows nothing.
    pub fn on(self, event: Event) -> (Self, Vec<Action>) {
        use Action as A;
        use Event as E;
        use Range as R;
        let failed = |failure: Failure, mut first: Vec<Action>| {
            first.push(A::ReportFailure(failure));
            (R::Done(Outcome::Failed(failure)), first)
        };
        match (self, event) {
            (R::Fetching, E::Fetched) => (R::Writing, alloc::vec![A::WriteSetup]),
            (R::Fetching, E::NotFetched) => failed(Failure::Other, Vec::new()),
            (R::Writing, E::Written) => (R::Starting, alloc::vec![A::StartHost]),
            (R::Writing, E::NotWritten) => failed(Failure::Other, alloc::vec![A::DeleteSetup]),
            (R::Starting, E::HostStarted) => (R::Waiting, alloc::vec![A::AwaitReady]),
            (R::Starting, E::NoHost) => failed(Failure::NoHost, alloc::vec![A::DeleteSetup]),
            (R::Starting, E::HostNotStarted) => failed(Failure::Other, alloc::vec![A::DeleteSetup]),
            (R::Waiting, E::Ready(port)) => (R::Reporting(port), alloc::vec![A::ReportReady(port)]),
            // Late: it makes the game data (its first start after an update)
            // and is left to finish and keep it, so that the next try finds
            // it made. Its `ready` then finds no reader, and it exits.
            (R::Waiting, E::NoReady(Silence::TimedOut)) => failed(Failure::NotReady, alloc::vec![A::DeleteSetup]),
            // Its output ended (it closed it, or exited), or its first line
            // was something else: it is not used, and ended.
            (R::Waiting, E::NoReady(Silence::Ended | Silence::Other)) => failed(Failure::NotReady, alloc::vec![A::StopHost, A::DeleteSetup]),
            (R::Reporting(port), E::Reported) => (R::Done(Outcome::Ready(port)), Vec::new()),
            (R::Reporting(_), E::NotReported) => failed(Failure::Other, alloc::vec![A::StopHost]),
            (done @ R::Done(_), _) => (done, Vec::new()),
            (R::Fetching | R::Writing | R::Starting | R::Waiting | R::Reporting(_), _) => {
                failed(Failure::Other, alloc::vec![A::StopHost, A::DeleteSetup])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    const TOKEN: &str = "9f8e7d6c5b4a39281706f5e4d3c2b1a0";

    fn line(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| String::from(*w)).collect()
    }

    fn port(n: u16) -> Port {
        Port::new(n).unwrap()
    }

    #[test]
    fn the_command_is_exactly_range() {
        let full = line(&["u.exe", "range", TOKEN]);
        assert_eq!(command(&full), Some(&full[2..]));
        assert_eq!(command(&line(&["u.exe", "range"])).map(<[String]>::len), Some(0));
        for words in [&["u.exe"][..], &[], &["u.exe", "Range", TOKEN], &["u.exe", "RANGE"], &["u.exe", "range "],
                      &["u.exe", "replay", TOKEN], &["range", TOKEN], &["u.exe", "ranges", TOKEN]] {
            assert!(command(&line(words)).is_none(), "{words:?}");
        }
        // The program's own name is never taken for the action.
        assert_eq!(command(&line(&["range", "range"])).map(<[String]>::len), Some(0));
    }

    #[test]
    fn a_range_link_is_read() {
        let token = parse(&[TOKEN]).unwrap();
        assert_eq!(token.hint(), "9f8e7d");
        assert_eq!(token.setup_route(), format!("/range/{TOKEN}"));
        assert_eq!(token.ready_route(port(51234)), format!("/range/{TOKEN}/ready?port=51234"));
        assert_eq!(token.failed_route(Failure::NoHost), format!("/range/{TOKEN}/failed?code=1"));
        assert_eq!(token.failed_route(Failure::NotReady), format!("/range/{TOKEN}/failed?code=2"));
        assert_eq!(token.failed_route(Failure::Other), format!("/range/{TOKEN}/failed?code=3"));
        assert_eq!(token.setup_name(), format!("range-{TOKEN}.setup"));
        for digits in ["0123456789abcdef", "fedcba9876543210", "0000000000000000", "ffffffffffffffff"] {
            assert!(parse(&[digits.repeat(2)]).is_ok(), "{digits}");
        }
        // A log or a panic never shows the token.
        let shown = format!("{token:?} {:?}", Some(token.clone()));
        assert!(!shown.contains(TOKEN) && shown.contains("9f8e7d"), "{shown}");
    }

    #[test]
    fn hostile_arguments_are_refused() {
        use ArgumentError::*;
        let upper = TOKEN.to_uppercase();
        let upper = upper.as_str();
        let long = TOKEN.to_string() + "0";
        let long = long.as_str();
        let spaced = TOKEN.to_string() + " ";
        let spaced = spaced.as_str();
        let cases: Vec<(Vec<&str>, ArgumentError)> = vec![
            (vec![], Count(0)),
            (vec![TOKEN, TOKEN], Count(2)),
            (vec![TOKEN, "quiet"], Count(2)),
            (vec![&TOKEN[1..]], Token),
            (vec![long], Token),
            (vec![upper], Token),
            (vec![spaced], Token),
            (vec![""], Token),
            (vec!["9f8e7d6c5b4a39281706f5e4d3c2b1aG"], Token),
            (vec!["9f8e7d6c5b4a39281706f5e4d3c2b1a\u{e9}"], Token),
            (vec!["..\\..\\..\\..\\windows\\system32\\x"], Token),
            (vec!["9f8e7d6c5b4a39281706f5e4d3c2/../"], Token),
            (vec!["9f8e7d6c5b4a39281706f5e4d3c2?=&#"], Token),
            (vec!["\u{661}f8e7d6c5b4a39281706f5e4d3c2b1a"], Token),
        ];
        for (arguments, expected) in cases {
            assert_eq!(parse(&arguments), Err(expected), "{arguments:?}");
        }
        assert!(!format!("{:?}", parse(&["x"])).contains('x'));
    }

    #[test]
    fn the_hosts_line_is_ready_and_a_port() {
        let good: [(&[u8], u16); 5] = [
            (b"ready 51234\n", 51234), (b"ready 51234\r\n", 51234), (b"ready 1\n", 1),
            (b"ready 65535\n", 65535), (b"ready 9\r\n", 9),
        ];
        for (text, expected) in good {
            assert_eq!(ready_port(text), Some(port(expected)), "{text:?}");
        }
        let bad: &[&[u8]] = &[
            b"ready 51234", b"ready 0\n", b"ready 65536\n", b"ready 99999\n", b"ready 123456\n",
            b"ready 051234\n", b"ready -1\n", b"ready +1\n", b"ready \n", b"ready\n", b"ready  51234\n",
            b"ready 51234 \n", b"ready\t51234\n", b"Ready 51234\n", b"READY 51234\n", b" ready 51234\n",
            b"ready 5123x\n", b"ready 0x10\n", b"ready 51234\r\r\n", b"ready 51234\n\n", b"listening 51234\n",
            b"ready\n51234\n", b"", b"\n", b"ready 5\xd9\xa1\n",
        ];
        for text in bad {
            assert_eq!(ready_port(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_setup_fits_or_is_refused() {
        assert!(setup_fits(&[0]));
        assert!(setup_fits(&vec![7; MAX_SETUP]));
        assert!(!setup_fits(&[]));
        assert!(!setup_fits(&vec![7; MAX_SETUP + 1]));
    }

    #[test]
    fn the_host_is_started_with_the_setup_and_the_game() {
        assert_eq!(HOST, "srp_offline.exe");
        let setup = format!(r"D:\My Games\Survarium\game\offline\range-{TOKEN}.setup");
        assert_eq!(
            host_arguments(&setup, r"D:\My Games\Survarium\game"),
            ["range", "--setup", setup.as_str(), "--game", r"D:\My Games\Survarium\game"]
        );
    }

    fn run(events: &[Event]) -> (Range, Vec<Action>) {
        let (mut state, mut actions) = Range::start();
        for event in events {
            let (next, more) = state.on(event.clone());
            state = next;
            actions.extend(more);
        }
        (state, actions)
    }

    #[test]
    fn a_range_that_starts() {
        use Action::*;
        let events = [Event::Fetched, Event::Written, Event::HostStarted, Event::Ready(port(4000)), Event::Reported];
        assert_eq!(
            run(&events),
            (
                Range::Done(Outcome::Ready(port(4000))),
                vec![FetchSetup, WriteSetup, StartHost, AwaitReady, ReportReady(port(4000))]
            )
        );
    }

    #[test]
    fn every_failure_tells_the_site_its_code() {
        use Action::*;
        use Event as E;
        let failed = |f| Range::Done(Outcome::Failed(f));
        assert_eq!(run(&[E::NotFetched]), (failed(Failure::Other), vec![FetchSetup, ReportFailure(Failure::Other)]));
        assert_eq!(
            run(&[E::Fetched, E::NotWritten]),
            (failed(Failure::Other), vec![FetchSetup, WriteSetup, DeleteSetup, ReportFailure(Failure::Other)])
        );
        assert_eq!(
            run(&[E::Fetched, E::Written, E::NoHost]),
            (
                failed(Failure::NoHost),
                vec![FetchSetup, WriteSetup, StartHost, DeleteSetup, ReportFailure(Failure::NoHost)]
            )
        );
        assert_eq!(
            run(&[E::Fetched, E::Written, E::HostNotStarted]).1.last(),
            Some(&ReportFailure(Failure::Other))
        );
        let started = [E::Fetched, E::Written, E::HostStarted];
        // Its output ended, or another line: it is stopped.
        for silence in [Silence::Ended, Silence::Other] {
            let (state, actions) = run(&[&started[..], &[E::NoReady(silence)][..]].concat());
            assert_eq!(state, failed(Failure::NotReady));
            assert_eq!(actions[4..], [StopHost, DeleteSetup, ReportFailure(Failure::NotReady)]);
        }
        // None in time: it is left to finish the game data it makes.
        let (state, actions) = run(&[&started[..], &[E::NoReady(Silence::TimedOut)][..]].concat());
        assert_eq!(state, failed(Failure::NotReady));
        assert_eq!(actions[4..], [DeleteSetup, ReportFailure(Failure::NotReady)]);
        // The site did not take the port: the host is not used.
        let (state, actions) = run(&[&started[..], &[E::Ready(port(4000)), E::NotReported][..]].concat());
        assert_eq!(state, failed(Failure::Other));
        assert_eq!(actions[5..], [StopHost, ReportFailure(Failure::Other)]);
    }

    #[test]
    fn an_event_out_of_order_fails_the_run_and_one_after_the_end_does_nothing() {
        use Event as E;
        let (state, actions) = Range::Fetching.on(E::Ready(port(1)));
        assert_eq!(state, Range::Done(Outcome::Failed(Failure::Other)));
        assert_eq!(actions.last(), Some(&Action::ReportFailure(Failure::Other)));
        for state in [Range::Done(Outcome::Ready(port(2))), Range::Done(Outcome::Failed(Failure::NoHost))] {
            for event in [E::Fetched, E::Reported, E::NoHost, E::NoReady(Silence::Ended)] {
                assert_eq!(state.clone().on(event), (state.clone(), Vec::new()));
            }
        }
    }
}
