//! `/range/...`: the shooting range's hand-off to the player's own PC (`docs/notes/shooting-range.md`,
//! `session::v026g::range_desk`). The updater, given the link `range <token>` by the game, calls:
//!
//! - `GET /range/<token>`: the setup's bytes (`application/octet-stream`), once; a second `GET`, or
//!   any of an unknown or past token, is "not found";
//! - `GET /range/<token>/ready?port=<1-65535>`: the local host listens there; the lobby then sends
//!   the game to it;
//! - `GET /range/<token>/failed?code=<1-255>`: the host did not start (the lobby says so to the
//!   movie).
//!
//! Only a `GET` whose target, exactly as sent, is one of these (32 lower-case hex digits, the
//! number in decimal digits, nothing else) is looked up; everything under `/range` that is not
//! answered so is the replays' one "not found" ([`super::REPLAY_NOT_FOUND`]) and counts as a failed
//! lookup of its address, as `/replays/` lookups do (30 in a minute, then `429` for a minute). No
//! part of a request is ever a path: nothing is read from a disk.

use std::io::Write;
use std::net::TcpStream;
use std::time::Instant;

use super::{REPLAY_NOT_FOUND, Request, Web};

/// Where the range's calls are.
const RANGE: &str = "/range/";

/// A call of the updater's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call<'a> {
    Setup(&'a str),
    Ready(&'a str, u16),
    Failed(&'a str, u8),
}

/// Whether a request is the range's to answer: its path is `/range` or under `/range/`.
pub(crate) fn route(request: &Request) -> bool {
    request.path == "/range" || request.path.starts_with(RANGE)
}

/// The call a `GET` of `target` (exactly as sent) is, if any.
pub(crate) fn call<'a>(method: &str, target: &'a str) -> Option<Call<'a>> {
    if method != "GET" {
        return None;
    }
    let rest = target.strip_prefix(RANGE)?;
    let token = rest.get(..32).filter(|token| token.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')))?;
    let after = &rest[32..];
    let digits = |value: &str, most: usize| -> Option<u32> {
        (!value.is_empty() && value.len() <= most && value.bytes().all(|c| c.is_ascii_digit()))
            .then(|| value.parse().ok())
            .flatten()
    };
    if after.is_empty() {
        Some(Call::Setup(token))
    } else if let Some(port) = after.strip_prefix("/ready?port=") {
        let port = u16::try_from(digits(port, 5)?).ok().filter(|&port| port != 0)?;
        Some(Call::Ready(token, port))
    } else if let Some(code) = after.strip_prefix("/failed?code=") {
        let code = u8::try_from(digits(code, 3)?).ok().filter(|&code| code != 0)?;
        Some(Call::Failed(token, code))
    } else {
        None
    }
}

impl Web {
    /// `/range/...` ([`call`]): the setup once, the host's word once.
    pub(crate) fn range(&self, stream: &mut TcpStream, request: &Request, now: Instant) {
        if self.replay_blocked(request.client, now) {
            let _ = stream.write_all(
                b"HTTP/1.0 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: 0\r\n\
                  Connection: close\r\n\r\n",
            );
            return;
        }
        let desk = self.game.ranges.as_deref();
        let tag = |token: &str| session::v026g::replays::token_tag(token).to_owned();
        let answer: Option<Vec<u8>> = match (desk, call(&request.method, &request.target)) {
            (Some(desk), Some(Call::Setup(token))) => desk.take_setup(token, now).map(|bytes| {
                log::info!("Shooting range: setup of token {}… ({} bytes) handed out", tag(token), bytes.len());
                let mut answer = format!(
                    "HTTP/1.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n",
                    bytes.len()
                )
                .into_bytes();
                answer.extend(bytes);
                answer
            }),
            (Some(desk), Some(Call::Ready(token, port))) => desk.ready(token, port, now).ok().map(|()| {
                log::info!("Shooting range: token {}…'s local host is ready on port {port}", tag(token));
                ok()
            }),
            (Some(desk), Some(Call::Failed(token, code))) => desk.failed(token, code, now).ok().map(|()| {
                log::info!("Shooting range: token {}…'s local host failed, code {code}", tag(token));
                ok()
            }),
            _ => None,
        };
        match answer {
            Some(answer) => {
                let _ = stream.write_all(&answer);
            }
            None => {
                self.replay_failed(request.client, now);
                let _ = stream.write_all(REPLAY_NOT_FOUND);
            }
        }
    }
}

fn ok() -> Vec<u8> {
    b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use session::v026g::range_desk::{News, RangeDesk};

    use super::*;
    use crate::replay_tests::{get, web};

    #[test]
    fn only_the_three_exact_calls_are_read() {
        let token = "0123456789abcdef0123456789abcdef";
        assert_eq!(call("GET", &format!("/range/{token}")), Some(Call::Setup(token)));
        assert_eq!(call("GET", &format!("/range/{token}/ready?port=47300")), Some(Call::Ready(token, 47300)));
        assert_eq!(call("GET", &format!("/range/{token}/failed?code=2")), Some(Call::Failed(token, 2)));
        for bad in [
            "/range".to_owned(),
            "/range/".to_owned(),
            format!("/range/{}", &token[1..]),
            format!("/range/{token}0"),
            format!("/range/{}", token.to_ascii_uppercase()),
            format!("/range/{token}/"),
            format!("/range/{token}?"),
            format!("/range/{token}/ready"),
            format!("/range/{token}/ready?port="),
            format!("/range/{token}/ready?port=0"),
            format!("/range/{token}/ready?port=65536"),
            format!("/range/{token}/ready?port=+80"),
            format!("/range/{token}/ready?port=80&x=1"),
            format!("/range/{token}/failed?code=0"),
            format!("/range/{token}/failed?code=256"),
            format!("/range/{token}/failed?code=1#x"),
            format!("/range/../replays/{token}"),
            format!("/range/{token}/../{token}"),
        ] {
            assert_eq!(call("GET", &bad), None, "{bad}");
        }
        for method in ["HEAD", "POST", "get"] {
            assert_eq!(call(method, &format!("/range/{token}")), None, "{method}");
        }
    }

    fn body(answer: &[u8]) -> (String, Vec<u8>) {
        let at = answer.windows(4).position(|window| window == b"\r\n\r\n").expect("a head");
        let head = String::from_utf8(answer[..at].to_vec()).unwrap();
        (head.lines().next().unwrap().to_owned(), answer[at + 4..].to_vec())
    }

    /// Over a real connection: the setup once, then ready once; everything else the one "not found".
    #[test]
    fn the_setup_is_served_once_and_the_host_is_heard_once() {
        let desk = Arc::new(RangeDesk::new());
        let mut web = web(None);
        web.game.ranges = Some(desk.clone());
        let token = desk.offer(9, vec![1, 2, 3, 0xFF], Instant::now()).unwrap();
        let not_found = REPLAY_NOT_FOUND.to_vec();
        // Ready before the setup is fetched: refused.
        assert_eq!(get(&web, "GET", &format!("/range/{token}/ready?port=4000")), not_found);
        let (status, bytes) = body(&get(&web, "GET", &format!("/range/{token}")));
        assert_eq!((status.as_str(), bytes), ("HTTP/1.0 200 OK", vec![1, 2, 3, 0xFF]));
        assert_eq!(get(&web, "GET", &format!("/range/{token}")), not_found, "once");
        assert_eq!(get(&web, "HEAD", &format!("/range/{token}")), not_found);
        let (status, bytes) = body(&get(&web, "GET", &format!("/range/{token}/ready?port=4000")));
        assert_eq!((status.as_str(), bytes.len()), ("HTTP/1.0 200 OK", 0));
        assert_eq!(desk.news(&token, Instant::now()), Some(News::Ready { port: std::num::NonZeroU16::new(4000).unwrap() }));
        assert_eq!(get(&web, "GET", &format!("/range/{token}/failed?code=3")), not_found, "told once");
        // No desk (a server without the range): everything is "not found".
        let other = crate::replay_tests::web(None);
        assert_eq!(get(&other, "GET", &format!("/range/{token}")), not_found);
    }
}
