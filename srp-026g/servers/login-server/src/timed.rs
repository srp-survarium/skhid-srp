//! A connection let in ([`Admitted`]) with deadlines for the whole of it:
//! [`FIRST_BYTES_TIME`] from its accept for what a client sends at once,
//! [`CONNECTION_TIME`] for all of it. Each read and write waits at most for
//! the time left, so a client that sends a byte now and then holds its
//! connection no longer than one that sends nothing.

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use super::admission::Admitted;

/// How long a connection has from its accept for its first bytes: the
/// request byte and the sign-in message, or a route check's prefix, which
/// a game sends as soon as it is connected.
pub const FIRST_BYTES_TIME: Duration = Duration::from_secs(5);

/// How long a login connection may last from its accept: a sign-in takes a
/// few round trips and a password hash, a route check its 64 KiB each way
/// (`udp_transport::relay::PROBE_BYTES`), which the updater gives 5 s.
pub const CONNECTION_TIME: Duration = Duration::from_secs(30);

/// Which deadline holds.
enum Phase {
    /// Its first bytes are not all in: it may be closed for a new one.
    FirstBytes,
    Heard,
}

pub struct Timed {
    stream: TcpStream,
    admitted: Admitted,
    accepted: Instant,
    phase: Phase,
}

impl Timed {
    pub fn new(stream: TcpStream, admitted: Admitted, accepted: Instant) -> Self {
        Self {
            stream,
            admitted,
            accepted,
            phase: Phase::FirstBytes,
        }
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.stream.local_addr()
    }

    /// Its first bytes are in: [`CONNECTION_TIME`] from now on, and it is
    /// let finish.
    pub fn heard(&mut self) {
        self.phase = Phase::Heard;
        self.admitted.heard();
    }

    /// The time left, or a timed-out error once there is none.
    fn left(&self) -> io::Result<Duration> {
        let deadline = self.accepted
            + match self.phase {
                Phase::FirstBytes => FIRST_BYTES_TIME,
                Phase::Heard => CONNECTION_TIME,
            };
        Some(deadline.saturating_duration_since(Instant::now()))
            .filter(|left| !left.is_zero())
            .ok_or_else(|| io::ErrorKind::TimedOut.into())
    }
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.left()?))?;
        self.stream.read(buffer)
    }
}

impl Write for Timed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.left()?))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::admission::Admission;
    use std::net::TcpListener;

    /// A connection to read from at `accepted`, and its client's end.
    fn connection(accepted: Instant) -> (Timed, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, peer) = listener.accept().unwrap();
        let admission = Admission::new();
        let admitted = Admitted::new(
            admission.enter(&server, accepted).unwrap(),
            admission.address(peer.ip(), accepted).unwrap(),
        );
        (Timed::new(server, admitted, accepted), client)
    }

    /// Reads all it can until `timed` fails: how long it took.
    fn read_until_cut(timed: &mut Timed, mut client: TcpStream) -> Duration {
        let start = Instant::now();
        let trickle = std::thread::spawn(move || {
            for _ in 0..100 {
                if client.write_all(b"x").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let mut buffer = [0; 1];
        let error = loop {
            if let Err(error) = io::Read::read_exact(timed, &mut buffer) {
                break error;
            }
        };
        assert!(
            matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock),
            "{error}"
        );
        let took = start.elapsed();
        drop(trickle);
        took
    }

    #[test]
    fn a_trickle_ends_at_the_first_bytes_deadline() {
        let accepted = Instant::now();
        let (mut timed, client) = connection(accepted);
        let took = read_until_cut(&mut timed, client);
        assert!(took >= FIRST_BYTES_TIME - Duration::from_millis(50), "{took:?}");
        assert!(took < FIRST_BYTES_TIME + Duration::from_millis(500), "{took:?}");
    }

    #[test]
    fn a_heard_connection_ends_at_the_connection_deadline() {
        // Accepted long enough ago that only a little of its time is left.
        let accepted = Instant::now() - CONNECTION_TIME + Duration::from_millis(700);
        let (mut timed, client) = connection(accepted);
        // Past the first bytes' deadline already: cut at once.
        let mut byte = [0; 1];
        assert!(io::Read::read(&mut timed, &mut byte).is_err());
        timed.heard();
        let took = read_until_cut(&mut timed, client);
        assert!(took >= Duration::from_millis(600) && took < Duration::from_millis(1200), "{took:?}");
    }
}
