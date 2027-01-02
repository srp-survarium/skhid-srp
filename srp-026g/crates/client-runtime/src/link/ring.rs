//! A one-way ring of datagrams between two threads: the link's thread and the one that owns the socket.
//!
//! One side writes, the other reads, each by its own handle, which only one thread can hold. A slot is filled
//! where it lies and read where it lies (the socket's call writes into it, the link parses it in place), so what
//! crosses the threads is two counters. Each counter and each slot has cache lines of its own, and a side keeps
//! what it last saw of the other's counter, so it reads the other's line only when the ring looks full (or empty)
//! to it. Nobody waits: a full ring and an empty one are answers.
//!
//! The speed rule's exception to the crate's ban on `unsafe`: three small blocks, without which every datagram
//! would be copied twice more, word by word.
#![allow(unsafe_code)]

use super::MAX_DATAGRAM;
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering};

/// How many datagrams a ring holds: one more than a side may have under way (127 each way, and the server at
/// most 100 past the newest acked), to a power of two.
pub const RING: usize = 128;

/// A datagram and what is said of it.
#[repr(C, align(64))]
pub struct Entry<H> {
    pub head: H,
    /// Room for a datagram and a little over, so that one too long is seen to be.
    pub bytes: [u8; MAX_DATAGRAM + 4],
}

#[repr(align(64))]
struct Counter(AtomicU32);

struct Ring<H: 'static> {
    /// How many entries were ever written, and how many were ever released: both wrap.
    written: Counter,
    released: Counter,
    entries: Box<[UnsafeCell<Entry<H>>]>,
}

// SAFETY: an entry is the writer's from its release until it is published and the reader's from then until it is
// released (the two counters, stored with Release and read with Acquire), and there is one writer and one reader.
unsafe impl<H: Send> Sync for Ring<H> {}

/// A new ring, which is never freed: a program has two, one each way. `head` is what an entry says before it is written.
pub fn ring<H: Copy + Send>(head: H) -> (Writer<H>, Reader<H>) {
    let entry = || UnsafeCell::new(Entry { head, bytes: [0; MAX_DATAGRAM + 4] });
    let ring: &'static Ring<H> = Box::leak(Box::new(Ring {
        written: Counter(AtomicU32::new(0)),
        released: Counter(AtomicU32::new(0)),
        entries: (0..RING).map(|_| entry()).collect::<Vec<_>>().into_boxed_slice(),
    }));
    (Writer { ring, written: 0, released: 0 }, Reader { ring, written: 0, released: 0 })
}

/// The side that writes.
pub struct Writer<H: 'static> {
    ring: &'static Ring<H>,
    written: u32,
    /// The reader's counter as it was last seen.
    released: u32,
}

/// The side that reads.
pub struct Reader<H: 'static> {
    ring: &'static Ring<H>,
    /// The writer's counter as it was last seen.
    written: u32,
    released: u32,
}

impl<H> Writer<H> {
    /// How many entries may be written now, `least` at least if there are so many (the reader's counter is asked
    /// only when the last one seen does not say so).
    pub fn room(&mut self, least: usize) -> usize {
        let room = |released: u32| RING - self.written.wrapping_sub(released) as usize;
        if room(self.released) < least {
            self.released = self.ring.released.0.load(Ordering::Acquire);
        }
        RING - self.written.wrapping_sub(self.released) as usize
    }

    /// The next entry, to be filled and then published; what it holds is what it held last. `None`: the ring is
    /// full.
    pub fn next(&mut self) -> Option<&mut Entry<H>> {
        if self.room(1) == 0 {
            return None;
        }
        // SAFETY: the entry at `written` is released (there is room) and not published, so it is the writer's, and
        // this borrow of the one writer is its only one.
        Some(unsafe { &mut *self.ring.entries[self.written as usize % RING].get() })
    }

    /// Hands on the entry [`Writer::next`] gave.
    pub fn publish(&mut self) {
        debug_assert!(self.room(1) != 0);
        self.written = self.written.wrapping_add(1);
        self.ring.written.0.store(self.written, Ordering::Release);
    }
}

impl<H> Reader<H> {
    /// The oldest entry not released. `None`: there is none.
    pub fn front(&mut self) -> Option<&Entry<H>> {
        if self.written == self.released {
            self.written = self.ring.written.0.load(Ordering::Acquire);
            if self.written == self.released {
                return None;
            }
        }
        // SAFETY: the entry at `released` is published and not released, so it is the reader's, and the writer does
        // not touch it until the release, which needs this borrow over.
        Some(unsafe { &*self.ring.entries[self.released as usize % RING].get() })
    }

    /// Gives the entry [`Reader::front`] gave back to the writer.
    pub fn release(&mut self) {
        debug_assert!(self.written != self.released);
        self.released = self.released.wrapping_add(1);
        self.ring.released.0.store(self.released, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_shares_no_cache_line() {
        assert_eq!((align_of::<Entry<[u32; 3]>>(), size_of::<Entry<[u32; 3]>>() % 64), (64, 0));
        assert_eq!(size_of::<Counter>(), 64);
    }

    #[test]
    fn a_ring_is_full_at_its_bound_and_empty_when_all_is_released() {
        let (mut writer, mut reader) = ring(0u32);
        assert!(reader.front().is_none());
        for round in 0..3u32 {
            for at in 0..RING as u32 {
                writer.next().unwrap().head = round << 16 | at;
                writer.publish();
            }
            assert!(writer.next().is_none());
            assert_eq!(writer.room(1), 0);
            for at in 0..RING as u32 {
                assert_eq!(reader.front().unwrap().head, round << 16 | at);
                reader.release();
            }
            assert!(reader.front().is_none());
            assert_eq!(writer.room(RING), RING);
        }
    }

    /// Two threads: what one writes the other reads, whole and in order.
    #[test]
    fn two_threads_see_every_entry_whole_and_in_order() {
        const COUNT: u32 = 200_000;
        let (mut writer, mut reader) = ring((0u32, 0u16));
        let writes = std::thread::spawn(move || {
            let mut at = 0u32;
            while at != COUNT {
                let Some(entry) = writer.next() else {
                    std::thread::yield_now();
                    continue;
                };
                let len = (at.wrapping_mul(2_654_435_761) >> 16) as usize % (MAX_DATAGRAM + 1);
                entry.head = (at, len as u16);
                entry.bytes[..len].fill(at as u8);
                writer.publish();
                at += 1;
            }
        });
        let mut at = 0u32;
        while at != COUNT {
            let Some(entry) = reader.front() else {
                std::thread::yield_now();
                continue;
            };
            let (number, len) = entry.head;
            assert_eq!(number, at);
            assert!(entry.bytes[..usize::from(len)].iter().all(|byte| *byte == at as u8), "{at}");
            reader.release();
            at += 1;
        }
        writes.join().unwrap();
    }
}
