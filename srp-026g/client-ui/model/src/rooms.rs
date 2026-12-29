//! Room actions share a callback with ranking pages, background polls and
//! popups. Resolve the wire address once. A click captures its own room and
//! PIN. No follow-up request reads a possibly different focused widget.
#![forbid(unsafe_code)]

mod offer;
mod schedule;
pub use offer::{Alternative, Offer, Recommendation, Suggestion};
pub use schedule::{Need, Page, Poll, Schedule};

use std::cell::Cell;
use std::time::Duration;

pub const FIRST: u32 = 2_060_000_000;
pub const LAST: u32 = FIRST + 19_999_999;
pub const STATE: u32 = FIRST + 1;
pub const FORM: u32 = FIRST + 9;
pub const POOL: u32 = FIRST + 10;
pub const MEMBERS: u32 = FIRST + 300_000;
const PIN: u32 = FIRST + 10_000;
const JOIN: u32 = FIRST + 100_000;
const QUEUE: u32 = FIRST + 200_000;
const OFFER: u32 = FIRST + 400_000;
const PRESET: u32 = FIRST + 500_000;
const PLAY: u32 = FIRST + 6;
const TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key(u32);

impl Key {
    pub fn new(value: u32) -> Option<Self> {
        (1..=99_999).contains(&value).then_some(Self(value))
    }
    pub fn get(self) -> u32 {
        self.0
    }
}

// PINs and the wire addresses that encode them deliberately have no Debug.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pin(u16);

impl Pin {
    pub fn parse(digits: &str) -> Option<Self> {
        if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Self(digits.parse().ok()?))
    }

    /// As it is typed and sent.
    pub fn digits(self) -> String {
        format!("{:04}", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Join,
    Queue,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Join {
    pub key: Key,
    pub seat: Seat,
    pub pin: Option<Pin>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Play,
    Leave,
    LeaveQueue,
    Start,
    JoinMatch,
    Switch(Key),
}

impl Command {
    fn address(self) -> u32 {
        match self {
            Self::Play => PLAY,
            Self::Leave => FIRST + 2,
            Self::LeaveQueue => FIRST + 7,
            Self::JoinMatch => FIRST + 8,
            Self::Start => FIRST + 41,
            Self::Switch(key) => JOIN + key.0,
        }
    }

    fn leaving(self) -> bool {
        matches!(self, Self::Leave | Self::LeaveQueue)
    }
}

/// A quick play button which opened Rooms may close it again on a prompt
/// kit refusal. A player already browsing the list stays there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Browsing,
    OpenedByPlay,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Intent {
    Play(Option<Duration>),
    Listed(Join),
}

impl Intent {
    fn key(self) -> Option<Key> {
        match self {
            Self::Play(_) => None,
            Self::Listed(join) => Some(join.key),
        }
    }

    fn submit<F: Copy + PartialEq>(
        self,
        now: Duration,
        switch: Option<(offer::Preset, Option<Key>)>,
    ) -> (Phase<F>, Action<F>) {
        let address = match (self, switch) {
            (_, Some((preset, target))) => {
                PRESET + preset.offset() + self.key().or(target).map_or(0, Key::get)
            }
            (Self::Play(_), None) => PLAY,
            (Self::Listed(join), None) => {
                join.key.0
                    + match join.seat {
                        Seat::Join => JOIN,
                        Seat::Queue => QUEUE,
                    }
            }
        };
        match self {
            Self::Play(opened) => Phase::send(now, Goal::Play(opened), address),
            Self::Listed(Join { pin: Some(pin), .. }) => (
                Phase::Pin {
                    after: address,
                    since: now,
                },
                Action::Send(PIN + u32::from(pin.0)),
            ),
            Self::Listed(_) => Phase::send(now, Goal::Enter, address),
        }
    }
}

/// `F` is what the room is made with, kept until the server has made it:
/// the panels' object, a screen's typed settings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Creation<F = crate::Id> {
    Open(F),
    Start(F),
}

impl<F> Creation<F> {
    pub fn form(self) -> F {
        match self {
            Self::Open(form) | Self::Start(form) => form,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Goal<F> {
    Play(Option<Duration>),
    Enter,
    Create(Creation<F>),
    Command(Command),
}

/// What a pressed button still waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Play,
    /// Into a listed room, or its queue.
    Enter,
    Create,
    Command(Command),
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Phase<F> {
    #[default]
    Ready,
    Offering {
        intent: Intent,
        since: Duration,
    },
    Choosing {
        intent: Intent,
        suggestion: Suggestion,
    },
    Pin {
        after: u32,
        since: Duration,
    },
    Sent {
        goal: Goal<F>,
        since: Duration,
    },
}

/// The server answers create, join, leave and the regular poll at STATE.
/// An unchanged poll can arrive between any two steps of a join.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Unchanged,
    MembershipChanged,
    NewOwner,
    Refused,
    KitRefused,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event<F = crate::Id> {
    Join(Join),
    Play(Origin),
    Create(Creation<F>),
    Command(Command),
    Offer(Offer),
    Acknowledged(PinReceipt),
    AsIs,
    Switch,
    State(Report),
    Cancel,
    Tick,
}

/// A bits receipt (B) has no connection to a PIN receipt (K).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PinReceipt(());

impl PinReceipt {
    pub fn parse(place: u32, row: &str) -> Option<Self> {
        (place == PIN && row == "S1;K;1").then_some(Self(()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action<F = crate::Id> {
    Ignore,
    Send(u32),
    Create,
    Created(Creation<F>),
    Show(Suggestion),
    Close,
    Refresh,
}

impl<F: Copy + PartialEq> Phase<F> {
    fn expired(self, now: Duration) -> bool {
        match self {
            Self::Ready | Self::Choosing { .. } => false,
            Self::Offering { since, .. } | Self::Pin { since, .. } | Self::Sent { since, .. } => {
                now.saturating_sub(since) >= TIMEOUT
            }
        }
    }

    fn offer(since: Duration, intent: Intent) -> (Self, Action<F>) {
        (
            Self::Offering { intent, since },
            Action::Send(OFFER + intent.key().map_or(0, Key::get)),
        )
    }

    fn send(since: Duration, goal: Goal<F>, address: u32) -> (Self, Action<F>) {
        (Self::Sent { goal, since }, Action::Send(address))
    }

    fn step(self, event: Event<F>, now: Duration) -> (Self, Action<F>) {
        use Event::*;
        use Phase::*;
        if self.expired(now) {
            let (next, action) = Ready.step(event, now);
            return (
                next,
                if action == Action::Ignore {
                    Action::Refresh
                } else {
                    action
                },
            );
        }
        match (self, event) {
            (Ready, Join(join)) => Self::offer(now, Intent::Listed(join)),
            (Ready, Play(origin)) => Self::offer(
                now,
                Intent::Play((origin == Origin::OpenedByPlay).then_some(now)),
            ),
            (Ready, Create(form)) => (
                Sent {
                    goal: Goal::Create(form),
                    since: now,
                },
                Action::Create,
            ),
            (
                Sent {
                    goal: Goal::Create(form),
                    ..
                },
                State(Report::NewOwner),
            ) => (Ready, Action::Created(form)),
            (Ready, Command(cmd)) => Self::send(now, Goal::Command(cmd), cmd.address()),
            // Leaving is still possible while Start, Join match, etc. are
            // pending. A second press of Leave has no further effect.
            (
                Sent {
                    goal: Goal::Command(old),
                    ..
                },
                Command(cmd),
            ) if old.leaving() && old == cmd => (self, Action::Ignore),
            (_, Command(cmd)) if cmd.leaving() => {
                Self::send(now, Goal::Command(cmd), cmd.address())
            }

            (Offering { intent, .. }, Offer(reply)) if reply.asked == intent.key() => {
                match reply.suggestion {
                    None => intent.submit(now, None),
                    Some(suggestion) => {
                        let suggestion = suggestion.for_intent(intent);
                        (Choosing { intent, suggestion }, Action::Show(suggestion))
                    }
                }
            }
            (Choosing { intent, suggestion }, AsIs) if suggestion.can_continue() => {
                intent.submit(now, None)
            }
            (Choosing { intent, suggestion }, Switch) => match suggestion.recommendation.preset() {
                Some(preset) => intent.submit(now, Some((preset, suggestion.alternative.target()))),
                None => (Ready, Action::Close),
            },
            (Pin { after, .. }, Acknowledged(_)) => Self::send(now, Goal::Enter, after),

            (
                Sent {
                    goal: Goal::Play(Some(opened)),
                    ..
                },
                State(Report::KitRefused),
            ) if now.saturating_sub(opened) < TIMEOUT => (Ready, Action::Close),
            (
                Sent {
                    goal: Goal::Command(_),
                    ..
                },
                State(_),
            )
            | (
                Sent { .. },
                State(
                    Report::NewOwner
                    | Report::MembershipChanged
                    | Report::Refused
                    | Report::KitRefused,
                ),
            ) => (Ready, Action::Refresh),
            // Once the final action was sent the server owns membership.
            // Back can only cancel work which has yet to be issued.
            (
                Offering { .. } | Choosing { .. } | Pin { .. },
                Cancel | State(Report::NewOwner | Report::MembershipChanged),
            ) => (Ready, Action::Refresh),
            _ => (self, Action::Ignore),
        }
    }
}

pub struct Requests<F = crate::Id> {
    phase: Cell<Phase<F>>,
    pub schedule: Schedule,
}

impl<F> Default for Requests<F> {
    fn default() -> Self {
        Self {
            phase: Cell::new(Phase::Ready),
            schedule: Schedule::default(),
        }
    }
}

impl Requests {
    pub fn trace(&self, pending: &mut Vec<crate::Value>) {
        if let Phase::Sent {
            goal: Goal::Create(form),
            ..
        } = self.phase.get()
        {
            pending.push(crate::Value::Object(form.form()));
        }
    }
}

impl<F: Copy + PartialEq> Requests<F> {
    /// A callback may run before the external call returns. Commit first.
    pub fn dispatch(&self, event: Event<F>, now: Duration) -> Action<F> {
        let (next, action) = self.phase.get().step(event, now);
        self.phase.set(next);
        if matches!(action, Action::Create | Action::Send(_)) {
            if self.asking_play(now)
                && !matches!(event, Event::Command(Command::Leave | Command::LeaveQueue))
            {
                self.schedule.watch(now, Duration::from_secs(10));
            } else if !matches!(event, Event::Join(_)) {
                self.schedule.watch(now, Duration::from_secs(5));
            }
        }
        action
    }

    pub fn suggestion(&self) -> Option<Suggestion> {
        match self.phase.get() {
            Phase::Choosing { suggestion, .. } => Some(suggestion),
            _ => None,
        }
    }

    pub fn waiting_for_pin(&self) -> bool {
        matches!(self.phase.get(), Phase::Pin { .. })
    }

    pub fn pending(&self, now: Duration) -> Option<Pending> {
        let phase = self.phase.get();
        if phase.expired(now) {
            return None;
        }
        match phase {
            Phase::Ready | Phase::Choosing { .. } => None,
            Phase::Offering {
                intent: Intent::Play(_),
                ..
            }
            | Phase::Sent {
                goal: Goal::Play(_),
                ..
            } => Some(Pending::Play),
            Phase::Offering {
                intent: Intent::Listed(_),
                ..
            }
            | Phase::Pin { .. }
            | Phase::Sent {
                goal: Goal::Enter, ..
            } => Some(Pending::Enter),
            Phase::Sent {
                goal: Goal::Create(_),
                ..
            } => Some(Pending::Create),
            Phase::Sent {
                goal: Goal::Command(command),
                ..
            } => Some(Pending::Command(command)),
        }
    }

    pub fn asking_play(&self, now: Duration) -> bool {
        matches!(
            self.pending(now),
            Some(
                Pending::Play
                    | Pending::Command(Command::Play | Command::Leave | Command::LeaveQueue)
            )
        )
    }

    pub fn reset(&self) {
        self.phase.set(Phase::Ready);
        self.schedule.reset_account();
    }
}

#[cfg(test)]
mod tests;
