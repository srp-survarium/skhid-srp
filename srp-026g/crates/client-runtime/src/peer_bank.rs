//! One owner for all peer identities, receive histories and outbound sequences.
use crate::peer::{
    ConfirmedInput, Event, Frame, Hint, Identity, Link, MacKey, Outcome, Status, WIRE_SIZE,
};
use net_protocol::{input::PlayerId, time::GameTime};

enum Sequence {
    Next(u64),
    Exhausted,
}
impl Sequence {
    fn reserve(&mut self) -> Option<u64> {
        let Self::Next(value) = *self else {
            return None;
        };
        *self = value.checked_add(1).map_or(Self::Exhausted, Self::Next);
        Some(value)
    }
}
enum Peer<K> {
    Empty,
    Known { receive: Link<K>, send: Sequence },
}
pub struct Bank<K> {
    peers: [Peer<K>; 20],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Introduction {
    Replaced,
    Refreshed,
    Rejected,
}
impl<K: MacKey> Default for Bank<K> {
    fn default() -> Self {
        Self::new()
    }
}
impl<K: MacKey> Bank<K> {
    pub const fn new() -> Self {
        Self {
            peers: [const { Peer::Empty }; 20],
        }
    }
    /// The validated incoming identity selects its own remote slot. Refreshes
    /// preserve replay/rate state, quarantine and the outbound sequence.
    pub fn introduce(
        &mut self,
        identity: Identity<K>,
        floor: GameTime,
        now: GameTime,
    ) -> Introduction {
        let slot = &mut self.peers[usize::from(identity.pair().sender())];
        if let Peer::Known { receive, .. } = slot
            && receive.has_identity(&identity)
        {
            return Introduction::Refreshed;
        }
        let mut receive = Link::new();
        if receive.transition(Event::Introduce {
            identity,
            floor,
            now,
        }) != Outcome::Changed
        {
            return Introduction::Rejected;
        }
        *slot = Peer::Known {
            receive,
            send: Sequence::Next(0),
        };
        Introduction::Replaced
    }
    pub fn status(&self, player: PlayerId) -> Status {
        match &self.peers[usize::from(player.index())] {
            Peer::Empty => Status::Closed,
            Peer::Known { receive, .. } => receive.status(),
        }
    }
    /// The hints pending for `player`, unchanged (a read for reports).
    pub fn pending(&self, player: PlayerId) -> Frame {
        match &self.peers[usize::from(player.index())] {
            Peer::Empty => Frame::default(),
            Peer::Known { receive, .. } => receive.pending(),
        }
    }
    pub fn receive(&mut self, player: PlayerId, bytes: &[u8], now: GameTime) -> Outcome {
        match &mut self.peers[usize::from(player.index())] {
            Peer::Empty => Outcome::Rejected,
            Peer::Known { receive, .. } => receive.transition(Event::Receive { bytes, now }),
        }
    }
    pub fn confirm(&mut self, player: PlayerId, input: ConfirmedInput) -> Outcome {
        match &mut self.peers[usize::from(player.index())] {
            Peer::Empty => Outcome::Ignored,
            Peer::Known { receive, .. } => receive.transition(Event::Confirm(input)),
        }
    }
    pub fn frame(&mut self, player: PlayerId, floor: GameTime, now: GameTime) -> Frame {
        match &mut self.peers[usize::from(player.index())] {
            Peer::Empty => Frame::default(),
            Peer::Known { receive, .. } => receive.frame(floor, now),
        }
    }
    /// Reserve before admission/signing, including failed encodes, as native C.
    pub fn encode(
        &mut self,
        player: PlayerId,
        input: Option<ConfirmedInput>,
    ) -> Option<[u8; WIRE_SIZE]> {
        let Peer::Known { receive, send } = &mut self.peers[usize::from(player.index())] else {
            return None;
        };
        if receive.status() != Status::Open {
            return None;
        }
        let sequence = send.reserve()?;
        match input {
            Some(input) => receive.encode_to_peer(sequence, Hint::new(input.time, input.value)?),
            None => receive.probe_to_peer(sequence),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sequence;

    #[test]
    fn last_sequence_is_reserved_once_without_wrapping() {
        let mut sequence = Sequence::Next(u64::MAX - 1);
        assert_eq!(sequence.reserve(), Some(u64::MAX - 1));
        assert_eq!(sequence.reserve(), Some(u64::MAX));
        assert_eq!(sequence.reserve(), None);
        assert_eq!(sequence.reserve(), None);
    }
}
