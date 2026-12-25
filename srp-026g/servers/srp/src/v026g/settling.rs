//! What is left of a match's end once its rewards are settled and the lobby knows it is over: the write of what they
//! changed, and after it what a player is shown of the match. A write takes seconds on a slow disk, and the match server's
//! thread, which plays every match, must not wait for it: games give a server up after 5 s of silence. So it is done here,
//! on a thread of its own, one match after another in the order the matches ended.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

/// How long a server that is stopping waits for the matches' ends still to be written. A disk that takes longer is taken
/// for dead: the restart goes on.
pub const FINISH_WITHIN: Duration = Duration::from_secs(10);

type Job = Box<dyn FnOnce() + Send>;

/// The thread. It ends once its last handle is gone and what was queued is done.
pub struct Settling {
    jobs: Sender<Job>,
}

impl Settling {
    pub fn start() -> io::Result<Arc<Self>> {
        let (jobs, queue) = mpsc::channel::<Job>();
        thread::Builder::new().name("settling-026g".to_owned()).spawn(move || {
            for job in queue {
                if catch_unwind(AssertUnwindSafe(job)).is_err() {
                    log::error!("A match's end was not written and told in full: see the panic above");
                }
            }
        })?;
        Ok(Arc::new(Self { jobs }))
    }

    /// Queues `job` behind those queued before it. Never waits.
    pub fn then(&self, job: impl FnOnce() + Send + 'static) {
        if let Err(mpsc::SendError(job)) = self.jobs.send(Box::new(job)) {
            log::error!("The settling thread is gone: a match's end is written by the caller's thread");
            job();
        }
    }

    /// Waits till what was queued before this call is done, `within` at most. False: it was not.
    pub fn finish(&self, within: Duration) -> bool {
        let (done, wait) = mpsc::sync_channel(1);
        self.then(move || {
            // Nobody listens once the wait is over.
            let _ = done.send(());
        });
        wait.recv_timeout(within).is_ok()
    }

    /// [`Settling::finish`] for a server that is stopping: [`FINISH_WITHIN`] at most, and the log says so when that is over.
    pub fn finish_to_stop(&self) {
        if !self.finish(FINISH_WITHIN) {
            log::error!(
                "Matches' ends are still not written after {} s: the server stops without them",
                FINISH_WITHIN.as_secs()
            );
        }
    }
}
