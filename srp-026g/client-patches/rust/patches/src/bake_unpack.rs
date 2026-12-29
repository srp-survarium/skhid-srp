//! Patch 446: the packed bundles of a map's bake unpacked piece by piece on threads of the patch's own
//! (`ao_grid::packed`, docs/notes/baked-ao.md, 3), never on the game's or the render thread.
//!
//! This is the queue the threads take pieces from, over buffers of any kind; `vostok::unpacking` owns the one there is, its
//! threads and the decoder's call. A thread copies a packed piece out of the queue, unpacks it into room of its own with
//! nothing locked, and copies the result in: a bundle that is let go meanwhile is simply not there any more.

#![forbid(unsafe_code)]

use ao_grid::packed::{Packed, crc32};

/// The most bundles in the queue: as many as a loading map asks for at a time.
pub const MOST: usize = 4;
/// The bundles being unpacked, or unpacked and not yet taken, hold no more than this, but for one alone that is larger.
pub const HELD: usize = 32 << 20;

/// Which bundle: a number of its own, never used again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u32);

/// Why a bundle is not unpacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A piece does not unpack to its bytes.
    Damaged,
    /// No memory, or no thread to unpack it on.
    Memory,
}

/// A piece a thread has taken: its packed bytes are the first `packed` of the thread's room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    ticket: Ticket,
    start: usize,
    pub packed: usize,
    pub len: usize,
    crc: u32,
}

impl Work {
    /// Whether `plain` is what the piece was packed from.
    pub fn sound(&self, plain: &[u8]) -> bool {
        plain.len() == self.len && crc32(plain) == self.crc
    }
}

enum Slot<B> {
    Free,
    Working {
        ticket: Ticket,
        file: B,
        bundle: B,
        /// The next piece no thread has taken, and how many are not in the bundle yet.
        next: usize,
        left: usize,
    },
    Whole(Ticket, B),
    Refused(Ticket, Refused),
}

impl<B: AsRef<[u8]>> Slot<B> {
    fn ticket(&self) -> Option<Ticket> {
        match self {
            Slot::Free => None,
            Slot::Working { ticket, .. } | Slot::Whole(ticket, _) | Slot::Refused(ticket, _) => Some(*ticket),
        }
    }

    fn held(&self) -> usize {
        match self {
            Slot::Free | Slot::Refused(..) => 0,
            Slot::Working { bundle, .. } | Slot::Whole(_, bundle) => bundle.as_ref().len(),
        }
    }
}

/// What a bundle came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Taken<B> {
    Coming,
    Whole(B),
    Refused(Refused),
}

pub struct Queue<B> {
    slots: [Slot<B>; MOST],
    /// The threads that take pieces: one ends when it finds none, in the same look.
    threads: u32,
    tickets: u32,
}

impl<B: AsRef<[u8]> + AsMut<[u8]>> Queue<B> {
    pub const fn new() -> Self {
        Queue { slots: [const { Slot::Free }; MOST], threads: 0, tickets: 0 }
    }

    /// Whether a bundle of `len` bytes may be unpacked now.
    pub fn room_for(&self, len: usize) -> bool {
        let held: usize = self.slots.iter().map(Slot::held).sum();
        let free = self.slots.iter().any(|slot| matches!(slot, Slot::Free));
        free && (held == 0 || held + len <= HELD)
    }

    /// Bundle `file`, to be unpacked into `bundle`, a buffer of its unpacked length; behind those before it. `None` with no
    /// slot free, or for a file that is none.
    pub fn add(&mut self, file: B, bundle: B) -> Option<Ticket> {
        let left = Packed::parse(file.as_ref()).ok().filter(|packed| packed.unpacked() == bundle.as_ref().len())?.pieces();
        let slot = self.slots.iter_mut().find(|slot| matches!(slot, Slot::Free))?;
        self.tickets = self.tickets.wrapping_add(1);
        let ticket = Ticket(self.tickets);
        *slot = Slot::Working { ticket, file, bundle, next: 0, left };
        Some(ticket)
    }

    /// How many threads to start for the pieces no thread has taken, `most` running at once; they count as running.
    pub fn threads_wanted(&mut self, most: u32) -> u32 {
        let pieces: usize = (self.slots.iter())
            .map(|slot| match slot {
                Slot::Working { bundle, next, .. } => bundle.as_ref().len().div_ceil(ao_grid::packed::PIECE) - next,
                _ => 0,
            })
            .sum();
        let wanted = most.min(pieces as u32).saturating_sub(self.threads);
        self.threads += wanted;
        wanted
    }

    /// `count` of the running threads are none: they did not start, or have no room. With none left nothing is unpacked.
    pub fn threads_lost(&mut self, count: u32) {
        self.threads -= count;
        if self.threads > 0 {
            return;
        }
        for slot in &mut self.slots {
            if let Slot::Working { ticket, .. } = *slot {
                *slot = Slot::Refused(ticket, Refused::Memory);
            }
        }
    }

    /// The next piece of the bundle that waits longest, its packed bytes copied into `room`; `None`: the thread that asks
    /// ends.
    pub fn next(&mut self, room: &mut [u8]) -> Option<Work> {
        let oldest = (self.slots.iter_mut())
            .filter_map(|slot| match slot {
                Slot::Working { ticket, file, next, .. } => {
                    let piece = Packed::parse((*file).as_ref()).ok()?.piece(*next)?;
                    Some((*ticket, piece, next))
                }
                _ => None,
            })
            // The numbers wrap; those in the queue are near each other.
            .min_by_key(|(ticket, ..)| ticket.0.wrapping_sub(self.tickets.wrapping_sub(u32::MAX / 2)));
        let Some((ticket, piece, next)) = oldest else {
            self.threads -= 1;
            return None;
        };
        *next += 1;
        let packed = piece.packed.len();
        room[..packed].copy_from_slice(piece.packed);
        Some(Work { ticket, start: piece.start, packed, len: piece.len, crc: piece.crc })
    }

    /// What a thread made of `work`: its unpacked bytes, or none for a piece that is damaged. Of a bundle that is not in the
    /// queue any more nothing is kept.
    pub fn done(&mut self, work: Work, plain: Option<&[u8]>) {
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.ticket() == Some(work.ticket)) else { return };
        let Slot::Working { bundle, left, .. } = slot else { return };
        let Some(plain) = plain else {
            *slot = Slot::Refused(work.ticket, Refused::Damaged);
            return;
        };
        bundle.as_mut()[work.start..work.start + work.len].copy_from_slice(plain);
        *left -= 1;
        if *left == 0
            && let Slot::Working { bundle, .. } = core::mem::replace(slot, Slot::Free)
        {
            *slot = Slot::Whole(work.ticket, bundle);
        }
    }

    /// The bundle, once it is whole or refused; it is then no longer in the queue.
    pub fn take(&mut self, ticket: Ticket) -> Taken<B> {
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.ticket() == Some(ticket)) else { return Taken::Refused(Refused::Memory) };
        match core::mem::replace(slot, Slot::Free) {
            Slot::Whole(_, bundle) => Taken::Whole(bundle),
            Slot::Refused(_, refused) => Taken::Refused(refused),
            working => {
                *slot = working;
                Taken::Coming
            }
        }
    }

    /// The bundle is not wanted any more.
    pub fn let_go(&mut self, ticket: Ticket) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.ticket() == Some(ticket)) {
            *slot = Slot::Free;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ao_grid::packed::{MOST_PACKED, PIECE, head};

    /// A file whose pieces are "packed" as their first 20 bytes, a repeated byte: piece `at` is all `seed + at`.
    fn file(seed: u8, len: usize) -> (Vec<u8>, Vec<u8>) {
        let bundle: Vec<u8> = (0..len).map(|at| seed + (at / PIECE) as u8).collect();
        let pieces: Vec<&[u8]> = bundle.chunks(PIECE).collect();
        let mut file: Vec<u8> = head(len, pieces.iter().map(|piece| (20, crc32(piece)))).unwrap().collect();
        pieces.iter().for_each(|piece| file.extend([piece[0]; 20]));
        (file, bundle)
    }

    fn unpacked(work: &Work, room: &[u8]) -> Vec<u8> {
        vec![room[work.packed - 1]; work.len]
    }

    fn queue() -> (Queue<Vec<u8>>, Vec<u8>) {
        (Queue::new(), vec![0; MOST_PACKED])
    }

    #[test]
    fn bundles_come_whole_in_any_order_of_their_pieces() {
        let (mut queue, mut room) = queue();
        let (first, second) = (file(1, 2 * PIECE + 5), file(9, 100));
        let one = queue.add(first.0, vec![0; first.1.len()]).unwrap();
        let two = queue.add(second.0, vec![0; second.1.len()]).unwrap();
        assert_eq!(queue.threads_wanted(3), 3);
        assert_eq!(queue.threads_wanted(3), 0, "they run already");
        let works: Vec<(Work, Vec<u8>)> = core::iter::from_fn(|| {
            let work = queue.next(&mut room)?;
            let plain = unpacked(&work, &room);
            Some((work, plain))
        })
        .collect();
        assert_eq!(works.iter().map(|(work, _)| work.ticket).collect::<Vec<_>>(), [one, one, one, two], "the first bundle first");
        for (work, plain) in works.iter().rev() {
            assert!(work.sound(plain));
            assert_eq!(queue.take(one), Taken::Coming);
            queue.done(*work, Some(plain));
        }
        assert_eq!(queue.take(two), Taken::Whole(second.1));
        assert_eq!(queue.take(one), Taken::Whole(first.1));
        assert!(queue.room_for(usize::MAX), "the queue is empty");
    }

    #[test]
    fn a_damaged_piece_refuses_its_bundle_alone() {
        let (mut queue, mut room) = queue();
        let (bad, good) = (file(1, 2 * PIECE), file(5, 40));
        let one = queue.add(bad.0, vec![0; bad.1.len()]).unwrap();
        let two = queue.add(good.0, vec![0; good.1.len()]).unwrap();
        let (a, _) = (queue.next(&mut room).unwrap(), queue.next(&mut room).unwrap());
        assert!(!a.sound(&vec![0; a.len]) && !a.sound(&vec![1; a.len - 1]));
        queue.done(a, None);
        assert_eq!(queue.take(one), Taken::Refused(Refused::Damaged));
        let last = queue.next(&mut room).unwrap();
        let plain = unpacked(&last, &room);
        queue.done(last, Some(&plain));
        assert_eq!(queue.take(two), Taken::Whole(good.1));
    }

    #[test]
    fn what_was_let_go_or_has_no_thread_is_never_waited_for() {
        let (mut queue, mut room) = queue();
        let (packed, plain) = file(3, 50);
        let gone = queue.add(packed.clone(), vec![0; 50]).unwrap();
        assert_eq!(queue.threads_wanted(3), 1, "one piece, one thread");
        let work = queue.next(&mut room).unwrap();
        queue.let_go(gone);
        let next = queue.add(packed, vec![0; 50]).unwrap();
        queue.done(work, Some(&plain));
        assert_eq!(queue.take(next), Taken::Coming, "the piece was the other's");
        queue.threads_lost(1);
        assert_eq!(queue.take(next), Taken::Refused(Refused::Memory));
        assert_eq!(queue.take(gone), Taken::Refused(Refused::Memory));
    }

    #[test]
    fn the_unpacked_bundles_are_bounded() {
        let (mut queue, _) = queue();
        let large = file(0, HELD + 1);
        assert!(queue.room_for(HELD + 1), "alone");
        let one = queue.add(large.0, large.1).unwrap();
        assert!(!queue.room_for(1));
        queue.let_go(one);
        for _ in 0..MOST {
            let (packed, plain) = file(0, 50);
            assert!(queue.room_for(50) && !queue.room_for(HELD) || queue.room_for(HELD));
            queue.add(packed, plain).unwrap();
        }
        assert!(!queue.room_for(50), "no slot");
        assert_eq!(queue.add(vec![0; 50], vec![0; 50]), None);
    }
}
