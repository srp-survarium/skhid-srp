//! Hash and, when requested, send the running executable, then the game's
//! code that is no module (`vostok::executable`). The executable is hashed
//! and offered whatever its size; only a [`Sent`] one's bytes ever go.
//! Ownership lasts one match connection; close/error/completion all drop
//! it. Hashing and transfer are bounded per frame, with no catch-up burst
//! after a stall.
//! [`Hashing`] alone also reads the exe files of the windows over the game's
//! (`vostok::modules`): those are never offered or sent.
#![forbid(unsafe_code)]
use sign_in_cipher::Sha256;
use srp_validate::executable::{Answer, Carrier, Identity, Reply, Sent, Upload, CHUNK, MAX_CODE};
use crate::vostok::{Context, Flow, NoExit};

pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::executable::loaded(ctx);
    Flow::Continue
}
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::executable::frame(ctx);
    Flow::Continue
}
pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::executable::close(ctx);
    Flow::Continue
}

pub trait Source {
    /// The file's size in bytes, the file left at its start; `None`: it
    /// cannot be told.
    fn size(&mut self) -> Option<u64>;
    fn read(&mut self, into: &mut [u8]) -> Option<usize>;
    fn seek(&mut self, offset: u32) -> bool;
}

/// A file of at most `most` bytes being hashed from its start, at most
/// 8 KiB a step (a frame).
pub struct Hashing<F> { file: F, hash: Sha256, size: u32, most: u32 }
/// What a step of [`Hashing`] gave.
pub enum Hashed<F> {
    /// The file is not at its end yet.
    More(Hashing<F>),
    /// The whole file's size and SHA-256, and the file.
    Whole(F, Identity),
    /// Larger than the most asked for: not read.
    TooBig,
    /// Its size cannot be told, a read failed, or the file is empty.
    Unread,
}
impl<F: Source> Hashing<F> {
    /// `file`, just opened, asked its size before any read: one larger than
    /// `most` is too big at once, one that is empty or cannot tell its
    /// size is unread, any other is read from its start.
    pub fn start(mut file: F, most: u32) -> Hashed<F> {
        match file.size() {
            None | Some(0) => Hashed::Unread,
            Some(size) if size > u64::from(most) => Hashed::TooBig,
            Some(_) => Hashed::More(Self { file, hash: Sha256::new(), size: 0, most }),
        }
    }
    pub fn step(mut self) -> Hashed<F> {
        let mut bytes = [0; 8192];
        match self.file.read(&mut bytes).filter(|&n| n <= bytes.len()) {
            Some(0) => match Identity::new(self.size, self.hash.finish()) {
                Some(identity) => Hashed::Whole(self.file, identity),
                None => Hashed::Unread,
            },
            Some(n) if self.size <= self.most.saturating_sub(n as u32) => {
                self.hash.update(&bytes[..n]); self.size += n as u32;
                Hashed::More(self)
            }
            Some(_) => Hashed::TooBig,
            None => Hashed::Unread,
        }
    }
}

enum State<F> {
    Hashing(Hashing<F>),
    Offering { file: F, identity: Identity, last: Option<u32> },
    Sending { file: F, sent: Sent, offset: u32, end: u32, last: Option<u32> },
    Done,
}
impl<F> State<F> {
    /// After the file's opening or a step of its hashing: hashing on, the
    /// whole file's offer, or nothing of one too big or unread.
    fn hashed(hashed: Hashed<F>) -> Self {
        match hashed {
            Hashed::More(hashing) => State::Hashing(hashing),
            Hashed::Whole(file, identity) => State::Offering { file, identity, last: None },
            Hashed::TooBig | Hashed::Unread => State::Done,
        }
    }
}
pub struct Client<F> { state: State<F>, offer: fn(Identity) -> Upload<'static> }
impl<F: Source> Client<F> {
    /// The running executable's file, whatever its size.
    pub fn new(file: F) -> Self { Self { state: State::hashed(Hashing::start(file, u32::MAX)), offer: Upload::Offer } }
    /// A code allocation's bytes, at most [`MAX_CODE`]
    /// (`vostok::modules::Blocks` holds no larger one).
    pub fn code(block: F) -> Self { Self { state: State::hashed(Hashing::start(block, MAX_CODE)), offer: Upload::Code } }
    /// Stored, refused, unread or failed: nothing more to send.
    pub fn done(&self) -> bool { matches!(self.state, State::Done) }
    pub fn reply(&mut self, reply: Reply) {
        let old = core::mem::replace(&mut self.state, State::Done);
        self.state = match old {
            State::Offering { mut file, identity, last } if reply.sha256 == identity.sha256 => match reply.answer {
                Answer::Need(offset) => match identity.sent().and_then(|sent| sent.window_end(offset).map(|end| (sent, end))) {
                    Some((sent, end)) if file.seek(offset) => State::Sending { file, sent, offset, end, last },
                    _ => State::Done,
                },
                Answer::Stored | Answer::Refused => State::Done,
            },
            // Requests are retried in answer to an offer. A delayed request
            // cannot rewind a window while its packets are being queued.
            State::Sending { sent, .. } if reply.sha256 == sent.identity().sha256 && matches!(reply.answer, Answer::Stored | Answer::Refused) => State::Done,
            state => state,
        };
    }
    pub fn tick(&mut self, now: u32, match_id: u32, mut send: impl FnMut(Carrier<'_>) -> bool) {
        let old = core::mem::replace(&mut self.state, State::Done);
        self.state = match old {
            State::Hashing(hashing) => State::hashed(hashing.step()),
            State::Offering { file, identity, last } => {
                if last.is_none_or(|last| now.wrapping_sub(last) >= 1000)
                    && send(Carrier { match_id, upload: (self.offer)(identity) }) {
                    State::Offering { file, identity, last: Some(now) }
                } else { State::Offering { file, identity, last } }
            }
            State::Sending { mut file, sent, mut offset, end, last } => {
                if last.is_some_and(|last| now.wrapping_sub(last) < 25) {
                    State::Sending { file, sent, offset, end, last }
                } else {
                    // Four chunks per 25 ms: at most 64 kB/s of file data,
                    // and only one 6.4 kB window outstanding at a time.
                    let mut ok = true;
                    for _ in 0..4 {
                        if offset == end { break; }
                        let mut bytes = [0; CHUNK];
                        let wanted = sent.chunk_len(offset).unwrap_or(0);
                        if !file.seek(offset) { ok = false; break; }
                        let mut got = 0;
                        while got < wanted {
                            match file.read(&mut bytes[got..wanted]) {
                                Some(n) if n > 0 && n <= wanted - got => got += n,
                                _ => { ok = false; break; }
                            }
                        }
                        if !ok { break; }
                        if !send(Carrier { match_id, upload: Upload::Data { sha256: sent.identity().sha256, offset, bytes: &bytes[..wanted] } }) { break; }
                        offset += wanted as u32;
                    }
                    if !ok { State::Done }
                    else if offset == end { State::Offering { file, identity: sent.identity(), last: Some(now) } }
                    else { State::Sending { file, sent, offset, end, last: Some(now) } }
                }
            }
            State::Done => State::Done,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{rc::Rc, cell::Cell, vec::Vec};
    struct File { bytes: Vec<u8>, at: usize, dropped: Rc<Cell<bool>> }
    impl Source for File {
        fn size(&mut self) -> Option<u64> { Some(self.bytes.len() as u64) }
        fn read(&mut self, into: &mut [u8]) -> Option<usize> {
            let n = into.len().min(self.bytes.len() - self.at).min(137); // short reads
            into[..n].copy_from_slice(&self.bytes[self.at..self.at+n]); self.at += n; Some(n)
        }
        fn seek(&mut self, offset: u32) -> bool { self.at = offset as usize; self.at <= self.bytes.len() }
    }
    impl Drop for File { fn drop(&mut self) { self.dropped.set(true); } }
    #[test]
    fn hash_offer_paced_upload_backpressure_and_completion() {
        let bytes: Vec<_> = (0..9000).map(|n| n as u8).collect();
        let dropped = Rc::new(Cell::new(false));
        let mut client = Client::new(File { bytes: bytes.clone(), at: 0, dropped: dropped.clone() });
        let mut identity = None;
        for now in 0..100 { client.tick(now, 7, |c| { if let Upload::Offer(i) = c.upload { identity = Some(i); } true }); }
        let identity = identity.unwrap();
        let mut hash = Sha256::new(); hash.update(&bytes); assert_eq!(identity.sha256, hash.finish());
        let mut received = Vec::new();
        let mut now = u32::MAX - 50;
        for start in [0, srp_validate::executable::WINDOW] {
            client.reply(Reply { match_id: 7, sha256: identity.sha256, answer: Answer::Need(start) });
            client.tick(now, 7, |_| false); // no packet room: no skipped bytes
            let end = identity.sent().unwrap().window_end(start).unwrap();
            while received.len() < end as usize {
                now = now.wrapping_add(25);
                let mut count = 0;
                client.tick(now, 7, |c| { if let Upload::Data { offset, bytes, .. } = c.upload {
                    assert_eq!(offset as usize, received.len()); received.extend_from_slice(bytes); count += 1;
                } true });
                assert!(count <= 4);
                client.tick(now, 7, |_| panic!("no same-frame burst"));
            }
        }
        assert_eq!(received, bytes);
        client.reply(Reply { match_id: 7, sha256: identity.sha256, answer: Answer::Stored });
        assert!(dropped.get());
        client.tick(now.wrapping_add(9999), 7, |_| panic!("done"));
    }
    #[test]
    fn a_code_block_is_offered_as_code_and_done_when_refused() {
        let mut client = Client::code(File { bytes: std::vec![0xcc; 5000], at: 0, dropped: Rc::default() });
        let mut offered = None;
        for now in 0..100 { client.tick(now, 7, |c| { if let Upload::Code(i) = c.upload { offered = Some(i); } true }); }
        let identity = offered.expect("offered as code");
        assert_eq!(identity.size(), 5000);
        assert!(!client.done());
        client.reply(Reply { match_id: 7, sha256: identity.sha256, answer: Answer::Refused });
        assert!(client.done());
    }
}
