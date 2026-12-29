//! A blocked pipe cannot be closed by the thread blocked in ReadFile.
//! A separate owner waits for cancellation or lack of progress. Only it
//! can stop and reap the child. No game thread waits for that cleanup.
#![forbid(unsafe_code)]

use std::{
    io,
    process::Child,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

pub(in crate::screen) const STARTUP: Duration = Duration::from_secs(120);
const FRAME: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(2);

#[derive(Default, Debug, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Waiting(Instant),
    Closing(Instant),
    Finished,
}

impl State {
    fn transition(&mut self, next: State) {
        match (&self, &next) {
            (Self::Finished, _) => (),
            (_, Self::Finished) => *self = next,
            // Neither late replies nor a new batch can cancel a close.
            (Self::Closing(_), _) => (),
            (Self::Waiting(active), Self::Closing(end)) => {
                *self = Self::Closing((*active).min(*end))
            }
            _ => *self = next,
        }
    }
}

#[derive(Default)]
struct Timer {
    state: Mutex<State>,
    changed: Condvar,
}

impl Timer {
    fn set(&self, next: State) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.transition(next);
        self.changed.notify_one();
    }

    fn wait(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            state = match *state {
                State::Finished => return,
                State::Idle => self.changed.wait(state).unwrap_or_else(|e| e.into_inner()),
                State::Waiting(end) | State::Closing(end) => {
                    let Some(remaining) = end.checked_duration_since(Instant::now()) else {
                        *state = State::Finished;
                        return;
                    };
                    self.changed
                        .wait_timeout(state, remaining)
                        .unwrap_or_else(|e| e.into_inner())
                        .0
                }
            };
        }
    }
}

// Screen owns Lease, the blocking pipe thread owns Relay. Dropping
// either endpoint must make the supervisor leave its wait.
pub(in crate::screen) struct Lease(Arc<Timer>);
pub(in crate::screen) struct Relay(Arc<Timer>);

pub(in crate::screen) fn pair() -> (Lease, Relay) {
    let timer = Arc::default();
    (Lease(Arc::clone(&timer)), Relay(timer))
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.0.set(State::Closing(Instant::now() + GRACE));
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.0.set(State::Finished);
    }
}

pub(super) struct Worker(pub Child);

impl Drop for Worker {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

impl Relay {
    pub(super) fn monitor(&self, child: Worker) -> io::Result<()> {
        self.busy(STARTUP);
        let timer = self.0.clone();
        std::thread::Builder::new()
            .name("ui-lobby-watch".into())
            .spawn(move || {
                timer.wait();
                drop(child);
            })?;
        Ok(())
    }

    pub(super) fn idle(&self) {
        self.0.set(State::Idle);
    }

    fn busy(&self, limit: Duration) {
        self.0.set(State::Waiting(Instant::now() + limit));
    }

    pub(super) fn batch(&self, first: bool) {
        self.busy(if first { STARTUP } else { FRAME });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_traffic_cannot_prolong_close_or_reopen_a_finished_session() {
        let now = Instant::now();
        let mut state = State::Waiting(now);
        state.transition(State::Closing(now + GRACE));
        state.transition(State::Idle);
        state.transition(State::Waiting(now + STARTUP));
        assert_eq!(state, State::Closing(now));
        state.transition(State::Finished);
        state.transition(State::Idle);
        assert_eq!(state, State::Finished);

        let (lease, relay) = pair();
        drop(lease);
        relay.batch(true);
        relay.idle();
        assert!(matches!(*relay.0.state.lock().unwrap(), State::Closing(_)));
    }

    #[cfg(unix)]
    #[test]
    fn stalled_pipe_is_unblocked_without_a_final_reply_or_close() {
        use std::{
            io::Read,
            process::{Command, Stdio},
            sync::mpsc,
        };
        // Keep the write end open so an idle echo process cannot see
        // EOF. Only the supervisor can make this read finish.
        let mut child = Worker(
            Command::new("cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let input = child.0.stdin.take().unwrap();
        let mut output = child.0.stdout.take().unwrap();
        let (_lease, relay) = pair();
        relay.monitor(child).unwrap();
        let (done, reader) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            done.send(output.read(&mut [0])).unwrap();
        });
        relay.idle();
        assert!(reader.try_recv().is_err());
        relay.busy(Duration::ZERO);
        let result = reader.recv_timeout(Duration::from_secs(5));
        drop(input);
        handle.join().unwrap();
        assert_eq!(result.unwrap().unwrap(), 0);
    }
}
