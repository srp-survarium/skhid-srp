//! Shooting-range requests share the ranking channel with other pages.
//! The launch belongs to the lobby view, including the short interval
//! when the lobby may have disappeared before the results arrive.

use std::{cell::Cell, time::Duration};

pub const PAGE: u32 = 2_085_000_000;
const POLLS: u8 = 210;
const TRANSFER_LIMIT: Duration = Duration::from_secs(300);

#[derive(Default)]
pub struct Launch(Cell<State>);

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum State {
    #[default]
    Idle,
    Waiting {
        remaining: u8,
        progress: Progress,
    },
    // The box closed after the handoff was announced. We can still
    // receive the lobby teardown or the results for this range.
    Transferring(Duration),
    Playing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Progress {
    Requested,
    LinkSent,
    Starting(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Prepare,
    Starting,
    Refused(&'static str),
    Gone,
}

impl Answer {
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.strip_prefix("R1;")?.split(';');
        Some(match fields.next()? {
            "prepare" => Self::Prepare,
            "starting" => Self::Starting,
            "none" => Self::Gone,
            "no" => Self::Refused(match fields.next() {
                Some("2") => "st_srp_range_refused_bad",
                Some("3") => "st_srp_range_refused_busy",
                Some("4") => "st_srp_range_refused_old_game",
                Some("5") => "st_srp_range_refused_host",
                Some("6") => "st_srp_range_refused_no_map",
                Some("7") => "st_srp_range_refused_timed_out",
                Some("8") => "st_srp_range_refused_off",
                _ => "st_srp_range_failed",
            }),
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a>(&'a str);

impl<'a> Request<'a> {
    pub fn parse(line: &'a str) -> Option<Self> {
        (line.starts_with("SR1;") && line.encode_utf16().take(256).count() <= 255)
            .then_some(Self(line))
    }

    pub fn text(self) -> &'a str {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event<'a> {
    Start(Request<'a>),
    Tick,
    Reply(Answer),
    Cancel,
    LobbyGone,
    Results,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action<'a> {
    Ignore,
    Ask(Request<'a>),
    Poll,
    OpenLink,
    Close,
    Explain(&'static str),
    TakeResults,
}

impl State {
    fn transfer(self) -> Option<Duration> {
        match self {
            Self::Waiting {
                progress: Progress::Starting(at),
                ..
            }
            | Self::Transferring(at) => Some(at),
            _ => None,
        }
    }

    fn dismissed(self) -> Self {
        self.transfer().map_or(Self::Idle, Self::Transferring)
    }

    fn step(self, event: Event<'_>, now: Duration) -> (Self, Action<'_>) {
        use Action::*;
        use Event::*;
        use Progress::*;
        use State::*;
        match (self, event) {
            (Waiting { .. }, Start(_)) => (self, Ignore),
            (_, Start(request)) => (
                Waiting {
                    remaining: POLLS,
                    progress: Requested,
                },
                Ask(request),
            ),
            (Waiting { remaining: 0, .. }, Tick) => {
                (self.dismissed(), Explain("st_srp_range_no_answer"))
            }
            (
                Waiting {
                    remaining,
                    progress,
                },
                Tick,
            ) => (
                Waiting {
                    remaining: remaining - 1,
                    progress,
                },
                Poll,
            ),
            (
                Waiting {
                    remaining,
                    progress: Requested,
                },
                Reply(Answer::Prepare),
            ) => (
                Waiting {
                    remaining,
                    progress: LinkSent,
                },
                OpenLink,
            ),
            (
                Waiting {
                    remaining,
                    progress: Requested | LinkSent,
                },
                Reply(Answer::Starting),
            ) => (
                Waiting {
                    remaining,
                    progress: Starting(now),
                },
                Ignore,
            ),
            (Waiting { .. }, Reply(Answer::Refused(key))) => (Idle, Explain(key)),
            (Waiting { .. }, Reply(Answer::Gone) | Cancel) => (self.dismissed(), Close),
            (_, Tick | Reply(_) | Cancel) => (self, Ignore),
            (_, LobbyGone) => {
                let next = if self
                    .transfer()
                    .is_some_and(|at| now.saturating_sub(at) <= TRANSFER_LIMIT)
                {
                    Playing
                } else {
                    Idle
                };
                (next, Close)
            }
            (Playing, Results) => (Idle, TakeResults),
            (_, Results) if self.transfer().is_some() => (Idle, TakeResults),
            (_, Results) => (self, Ignore),
        }
    }
}

impl Launch {
    pub fn running(&self) -> bool {
        matches!(self.0.get(), State::Waiting { .. })
    }

    /// Commit the new phase before calling the game. It can respond
    /// synchronously, including while handling the first request.
    pub fn dispatch<'a>(&self, event: Event<'a>, now: Duration) -> Action<'a> {
        let (state, action) = self.0.get().step(event, now);
        self.0.set(state);
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use Event::*;
    const REQUEST: Request<'static> = Request("SR1;363;13");
    const NOW: Duration = Duration::from_secs(31);

    #[test]
    fn short_and_sandbox_requests_fit_the_channel() {
        assert_eq!(Request::parse(REQUEST.text()), Some(REQUEST));
        assert!(Request::parse("S1;room").is_none());
        let mut largest = format!("SR1;{}", "1".repeat(251));
        assert!(Request::parse(&largest).is_some());
        largest.push('2');
        assert!(Request::parse(&largest).is_none());
    }

    #[test]
    fn only_a_current_request_can_open_the_link_once() {
        let launch = Launch::default();
        let process = |event| launch.dispatch(event, NOW);
        assert_eq!(process(Reply(Answer::Prepare)), Ignore);
        assert_eq!(process(Start(REQUEST)), Ask(REQUEST));
        assert_eq!(process(Start(REQUEST)), Ignore);
        assert_eq!(process(Reply(Answer::Prepare)), OpenLink);
        assert_eq!(process(Reply(Answer::Prepare)), Ignore);
        assert_eq!(process(Cancel), Close);
        assert_eq!(process(Tick), Ignore);
        assert_eq!(process(Reply(Answer::Starting)), Ignore);
        assert_eq!(process(LobbyGone), Close);
        assert_eq!(process(Results), Ignore);
        assert_eq!(process(Start(REQUEST)), Ask(REQUEST));
        assert_eq!(process(Reply(Answer::Prepare)), OpenLink);
    }

    #[test]
    fn timeout_and_refusal_make_the_next_request_possible() {
        let launch = Launch::default();
        let process = |event| launch.dispatch(event, NOW);
        assert_eq!(process(Start(REQUEST)), Ask(REQUEST));
        for _ in 0..210 {
            assert_eq!(process(Tick), Poll);
        }
        assert_eq!(process(Tick), Explain("st_srp_range_no_answer"));
        assert!(!launch.running());
        assert_eq!(process(Tick), Ignore);
        assert_eq!(process(Start(REQUEST)), Ask(REQUEST));
        assert_eq!(process(Reply(Answer::Starting)), Ignore);
        let refused = Answer::parse("R1;no;5").unwrap();
        assert_eq!(
            process(Reply(refused)),
            Explain("st_srp_range_refused_host")
        );
        assert!(!launch.running());
        assert_eq!(process(Results), Ignore);
        assert_eq!(process(Start(REQUEST)), Ask(REQUEST));
        assert_eq!(process(Reply(Answer::Gone)), Close);
        assert_eq!(process(Tick), Ignore);
        assert!(Answer::parse("R1;ready;0000002a;1").is_none());
        assert!(Answer::parse("S1;prepare").is_none());
        assert_eq!(
            Answer::parse("R1;no;99"),
            Some(Answer::Refused("st_srp_range_failed"))
        );
    }

    #[test]
    fn duplicate_handoffs_never_extend_the_lifetime_of_the_next_results() {
        for (delay, action) in [(300, TakeResults), (301, Ignore)] {
            let launch = Launch::default();
            let later = NOW + Duration::from_secs(delay);
            launch.dispatch(Start(REQUEST), NOW);
            launch.dispatch(Reply(Answer::Starting), NOW);
            launch.dispatch(Reply(Answer::Starting), later);
            launch.dispatch(Cancel, later);
            assert_eq!(launch.dispatch(LobbyGone, later), Close);
            assert!(!launch.running());
            assert_eq!(launch.dispatch(Results, later), action);
            assert_eq!(launch.dispatch(Results, later), Ignore);
        }
    }
}
