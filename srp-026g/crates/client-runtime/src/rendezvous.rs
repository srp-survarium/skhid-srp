//! Bounded P2P rendezvous owner. Socket and engine effects happen after a
//! transition, guarded by the native runtime's captured lifecycle epoch.
//!
//! Login credentials/request sequence outlive match resets. A reset retires
//! peer keys, control replay state, challenge and endpoints together. No socket,
//! native pointer, allocation or substitute cryptographic implementation lives
//! here. The adapter supplies an owned key and authenticated introductions.

use crate::{
    peer::{ConfirmedInput, Frame, Identity, MacKey, Outcome, Pair, Status, WIRE_SIZE},
    peer_bank::{Bank, Introduction as Admission},
};
use net_protocol::{input::PlayerId, time::GameTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallTime(u32);
impl WallTime {
    pub const fn from_millis(value: u32) -> Self {
        Self(value)
    }
    pub const fn millis(self) -> u32 {
        self.0
    }
    fn since(self, earlier: Self) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }
}

/// IPv4 endpoint. Ports are host-order here and converted only at the socket
/// boundary. Server addresses need not obey the stricter introduction policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    ip: [u8; 4],
    port: core::num::NonZeroU16,
}
impl Endpoint {
    pub const fn new(ip: [u8; 4], port: u16) -> Option<Self> {
        match core::num::NonZeroU16::new(port) {
            Some(port) => Some(Self { ip, port }),
            None => None,
        }
    }
    pub const fn ip(self) -> [u8; 4] {
        self.ip
    }
    pub const fn port(self) -> u16 {
        self.port.get()
    }
}

/// An authenticated, context-validated introduction. The crypto adapter holds
/// decrypted storage in an erasing owner and invokes `parse` before releasing it.
pub struct Introduction<K> {
    identity: Identity<K>,
    endpoint: Endpoint,
}
impl<K: MacKey> Introduction<K> {
    pub fn parse(
        plain: &mut [u8; 64],
        id: MatchId,
        local: PlayerId,
        take_key: impl FnOnce(&mut [u8; 32]) -> Option<K>,
    ) -> Option<Self> {
        if plain[..4] != id.0.to_le_bytes()
            || plain[4] != local.index()
            || plain[6] != 0
            || plain[7] != 0
            || plain[14] != 0
            || plain[15] != 0
            || plain[8] == 0
            || plain[8] >= 224
        {
            return None;
        }
        let pair = Pair::new(plain[5], plain[4])?;
        let endpoint = Endpoint::new(
            plain[8..12].try_into().unwrap(),
            u16::from_be_bytes(plain[12..14].try_into().unwrap()),
        )?;
        let epoch = plain[16..32].try_into().unwrap();
        let key = take_key((&mut plain[32..]).try_into().unwrap())?;
        Some(Self {
            identity: Identity::new(pair, epoch, key),
            endpoint,
        })
    }
}

/// Native implementations authenticate/decrypt into erasing storage, then call
/// Introduction::parse with these exact context arguments. Provider callbacks
/// must run through the surrounding runtime's epoch/reentry gate.
pub trait ControlKey: MacKey {
    type PeerKey: MacKey;
    fn open(
        &self,
        packet: &[u8; 112],
        id: MatchId,
        local: PlayerId,
    ) -> Option<Introduction<Self::PeerKey>>;
}
pub struct Credentials<K> {
    session: SessionId,
    key: K,
}
impl<K> Credentials<K> {
    pub fn new(session: SessionId, key: K) -> Self {
        Self { session, key }
    }
}
/// The atomic TLS mailbox is owned by the adapter. A busy/empty mailbox produces
/// Unchanged; malformed login replies produce Clear. Consume only on Connect.
pub enum CredentialUpdate<K> {
    Unchanged,
    Clear,
    Replace(Credentials<K>),
}
pub struct Login<K> {
    credentials: Credentials<K>,
    next: Option<u64>,
}
impl<K> Login<K> {
    pub fn new(credentials: Credentials<K>) -> Self {
        Self {
            credentials,
            next: Some(0),
        }
    }
    pub fn session(&self) -> SessionId {
        self.credentials.session
    }
    pub fn key(&self) -> &K {
        &self.credentials.key
    }
    pub fn reserve(&mut self) -> Option<u64> {
        let value = self.next?;
        self.next = value.checked_add(1);
        Some(value)
    }
}
#[derive(Clone, Copy)]
struct Connection {
    id: MatchId,
    server: Endpoint,
}
struct PeerEndpoint {
    endpoint: Endpoint,
    introduced: WallTime,
}
/// Identifies one admitted send batch within its match owner. Native code must
/// also retain the match epoch; tickets from different rounds can have equal bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchId(u64);
impl DispatchId {
    pub const fn from_raw(value: u64) -> Self {
        Self(value)
    }
    pub const fn raw(self) -> u64 {
        self.0
    }
}
struct Dispatch {
    id: DispatchId,
    remaining: u32,
}
impl Dispatch {
    fn take(&mut self, id: DispatchId, player: PlayerId) -> bool {
        let bit = 1 << player.index();
        if self.id != id || self.remaining & bit == 0 {
            return false;
        }
        self.remaining &= !bit;
        true
    }
}
struct Publication {
    input: ConfirmedInput,
    dispatch: Dispatch,
}
struct Pump {
    wall: WallTime,
    packets: u8,
    controls: u8,
}
pub struct Round<K: ControlKey> {
    session: SessionId,
    connection: Connection,
    local: PlayerId,
    instance: [u8; 16],
    hello_at: WallTime,
    hello: Option<[u8; 88]>,
    control: Option<u64>,
    controls_at: WallTime,
    credit: u32,
    pump: Option<Pump>,
    sent_at: WallTime,
    published: Option<Publication>,
    probes: Option<Dispatch>,
    next_dispatch: Option<u64>,
    peers: Bank<K::PeerKey>,
    endpoints: [Option<PeerEndpoint>; 20],
}
enum State<K: ControlKey> {
    Off,
    Connecting(Connection),
    Running(Round<K>),
}
pub struct Rendezvous<K: ControlKey> {
    login: Option<Login<K>>,
    state: State<K>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Off,
    Connecting,
    Running,
}

pub enum Event<'a, K: ControlKey> {
    Connect {
        credentials: CredentialUpdate<K>,
        session: SessionId,
        id: MatchId,
        server: Endpoint,
    },
    Ready {
        local: PlayerId,
        instance: [u8; 16],
        wall: WallTime,
    },
    Reset,
    Disconnect,
    BeginPump(WallTime),
    /// A malformed socket address is None and still consumes a receive slot.
    Datagram {
        source: Option<Endpoint>,
        bytes: &'a [u8],
        game: GameTime,
    },
    Probe {
        dispatch: DispatchId,
        player: PlayerId,
        wall: WallTime,
    },
    /// Admission reserves publication time before per-peer engine eligibility
    /// queries and signing. Emit Encode only for native-active players.
    Publish {
        input: ConfirmedInput,
        player: PlayerId,
        precise: bool,
        wall: WallTime,
    },
    Encode {
        player: PlayerId,
        dispatch: DispatchId,
        wall: WallTime,
    },
    Confirm {
        player: PlayerId,
        input: ConfirmedInput,
    },
    Frame {
        player: PlayerId,
        floor: GameTime,
        now: GameTime,
    },
}
/// Operations on a live match. Lifecycle events cannot be sent to this type;
/// resetting it means retiring this owner and constructing another Round.
pub enum RoundEvent<'a, K: ControlKey> {
    BeginPump {
        login: &'a mut Login<K>,
        wall: WallTime,
    },
    /// A malformed socket address is None and still consumes a receive slot.
    Datagram {
        login: &'a mut Login<K>,
        source: Option<Endpoint>,
        bytes: &'a [u8],
        game: GameTime,
    },
    Probe {
        dispatch: DispatchId,
        player: PlayerId,
        wall: WallTime,
    },
    /// Admission reserves publication time before per-peer engine eligibility
    /// queries and signing. Emit Encode only for native-active players.
    Publish {
        input: ConfirmedInput,
        player: PlayerId,
        precise: bool,
        wall: WallTime,
    },
    Encode {
        player: PlayerId,
        dispatch: DispatchId,
        wall: WallTime,
    },
    Confirm {
        player: PlayerId,
        input: ConfirmedInput,
    },
    Frame {
        player: PlayerId,
        floor: GameTime,
        now: GameTime,
    },
}
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Connecting,
    Ready,
    Pump {
        hello: Option<[u8; 88]>,
        probe: Option<DispatchId>,
    },
    Reply([u8; 88]),
    Introduced {
        player: PlayerId,
        refreshed: bool,
    },
    SendPeer {
        endpoint: Endpoint,
        bytes: [u8; WIRE_SIZE],
    },
    Publish(DispatchId),
    Confirmed(Outcome),
    Frame(Frame),
    /// A peer datagram from an introduced endpoint and what its link made of
    /// it (the last link, when several share the endpoint): a report only.
    Direct {
        player: PlayerId,
        outcome: Outcome,
    },
}
impl<K: ControlKey> Default for Rendezvous<K> {
    fn default() -> Self {
        Self::new()
    }
}
impl<K: ControlKey> Rendezvous<K> {
    pub const fn new() -> Self {
        Self {
            login: None,
            state: State::Off,
        }
    }
    pub fn phase(&self) -> Phase {
        match self.state {
            State::Off => Phase::Off,
            State::Connecting(_) => Phase::Connecting,
            State::Running(_) => Phase::Running,
        }
    }
    pub fn endpoint(&self, player: PlayerId, wall: WallTime) -> Option<Endpoint> {
        match &self.state {
            State::Running(run) => run.endpoint(player, wall),
            _ => None,
        }
    }
    pub fn peer_status(&self, player: PlayerId, wall: WallTime) -> Status {
        match &self.state {
            State::Running(run) if run.endpoint(player, wall).is_some() => run.peers.status(player),
            _ => Status::Closed,
        }
    }
    /// The hints pending for `player`, as they are (nothing expired, nothing
    /// changed): a read for reports.
    pub fn pending(&self, player: PlayerId) -> Frame {
        match &self.state {
            State::Running(run) => run.peers.pending(player),
            _ => Frame::default(),
        }
    }
    /// Sole mutation API. The adapter checks captured epochs before applying
    /// effects, including after provider calls; no native resource is retained.
    pub fn transition(&mut self, event: Event<'_, K>) -> Effect {
        match event {
            Event::Connect {
                credentials,
                session,
                id,
                server,
            } => {
                self.state = State::Off;
                match credentials {
                    CredentialUpdate::Unchanged => (),
                    CredentialUpdate::Clear => self.login = None,
                    CredentialUpdate::Replace(credentials) => {
                        self.login = Some(Login {
                            credentials,
                            next: Some(0),
                        })
                    }
                }
                if self
                    .login
                    .as_ref()
                    .is_some_and(|login| login.credentials.session == session)
                {
                    self.state = State::Connecting(Connection { id, server });
                    Effect::Connecting
                } else {
                    Effect::None
                }
            }
            Event::Disconnect => {
                self.state = State::Off;
                Effect::None
            }
            Event::Reset => {
                self.state = match &self.state {
                    State::Running(run) => State::Connecting(run.connection),
                    State::Connecting(connection) => State::Connecting(*connection),
                    State::Off => State::Off,
                };
                Effect::None
            }
            Event::Ready {
                local,
                instance,
                wall,
            } => {
                let State::Connecting(connection) = self.state else {
                    return Effect::None;
                };
                let session = self.login.as_ref().unwrap().session();
                self.state = State::Running(Round::new(
                    session,
                    connection.id,
                    connection.server,
                    local,
                    instance,
                    wall,
                ));
                Effect::Ready
            }
            event => {
                let (Some(login), State::Running(run)) = (&mut self.login, &mut self.state) else {
                    return Effect::None;
                };
                let event = match event {
                    Event::BeginPump(wall) => RoundEvent::BeginPump { login, wall },
                    Event::Datagram {
                        source,
                        bytes,
                        game,
                    } => RoundEvent::Datagram {
                        login,
                        source,
                        bytes,
                        game,
                    },
                    Event::Probe {
                        dispatch,
                        player,
                        wall,
                    } => RoundEvent::Probe {
                        dispatch,
                        player,
                        wall,
                    },
                    Event::Publish {
                        input,
                        player,
                        precise,
                        wall,
                    } => RoundEvent::Publish {
                        input,
                        player,
                        precise,
                        wall,
                    },
                    Event::Encode {
                        dispatch,
                        player,
                        wall,
                    } => RoundEvent::Encode {
                        dispatch,
                        player,
                        wall,
                    },
                    Event::Confirm { player, input } => RoundEvent::Confirm { player, input },
                    Event::Frame { player, floor, now } => RoundEvent::Frame { player, floor, now },
                    Event::Connect { .. }
                    | Event::Ready { .. }
                    | Event::Reset
                    | Event::Disconnect => unreachable!("handled above"),
                };
                run.transition(event)
            }
        }
    }
}
impl<K: ControlKey> Round<K> {
    pub fn new(
        session: SessionId,
        id: MatchId,
        server: Endpoint,
        local: PlayerId,
        instance: [u8; 16],
        wall: WallTime,
    ) -> Self {
        Self {
            session,
            connection: Connection { id, server },
            local,
            instance,
            hello_at: WallTime(wall.0.wrapping_sub(1000)),
            hello: None,
            control: None,
            controls_at: wall,
            credit: 32000,
            pump: None,
            sent_at: WallTime(0),
            published: None,
            probes: None,
            next_dispatch: Some(0),
            peers: Bank::new(),
            endpoints: [const { None }; 20],
        }
    }
    pub fn peer_status(&self, player: PlayerId, wall: WallTime) -> Status {
        if self.endpoint(player, wall).is_some() {
            self.peers.status(player)
        } else {
            Status::Closed
        }
    }
    fn issue(&mut self) -> Option<Dispatch> {
        let id = self.next_dispatch?;
        self.next_dispatch = id.checked_add(1);
        Some(Dispatch {
            id: DispatchId(id),
            remaining: (1 << 20) - 1,
        })
    }
    pub fn endpoint(&self, player: PlayerId, wall: WallTime) -> Option<Endpoint> {
        let peer = self.endpoints[usize::from(player.index())].as_ref()?;
        (wall.since(peer.introduced) < 10000).then_some(peer.endpoint)
    }
    /// Sole match mutation API. Login loans exist only in control operations.
    /// The native adapter must bind these events and returned tickets to its
    /// captured match epoch before applying any socket/engine effect.
    pub fn transition(&mut self, event: RoundEvent<'_, K>) -> Effect {
        match event {
            RoundEvent::BeginPump { login, wall } => {
                if login.session() != self.session {
                    return Effect::None;
                }
                self.probes = None;
                let elapsed = wall.since(self.controls_at);
                self.controls_at = wall;
                self.credit = if elapsed >= 500 {
                    32000
                } else {
                    (self.credit + elapsed * 64).min(32000)
                };
                self.pump = Some(Pump {
                    wall,
                    packets: 0,
                    controls: 0,
                });
                let probe = wall.since(self.hello_at) >= 1000;
                let mut sent = None;
                if probe {
                    self.hello_at = wall;
                    if let Some(sequence) = login.reserve() {
                        let mut hello = [0; 88];
                        hello[..4].copy_from_slice(b"SPH1");
                        hello[4..8].copy_from_slice(&login.credentials.session.0.to_le_bytes());
                        hello[8..12].copy_from_slice(&self.connection.id.0.to_le_bytes());
                        hello[12..28].copy_from_slice(&self.instance);
                        hello[28..36].copy_from_slice(&sequence.to_le_bytes());
                        if let Some(tag) = login.credentials.key.sign(&hello[..56]) {
                            hello[56..].copy_from_slice(&tag);
                            sent = Some(hello);
                        }
                        // Even a failed sign replaces the cached hello, as C.
                        self.hello = Some(hello);
                    }
                }
                if probe {
                    self.probes = self.issue();
                }
                Effect::Pump {
                    hello: sent,
                    probe: self.probes.as_ref().map(|dispatch| dispatch.id),
                }
            }
            RoundEvent::Datagram {
                login,
                source,
                bytes,
                game,
            } => {
                if login.session() != self.session {
                    return Effect::None;
                }
                let Some(pump) = &mut self.pump else {
                    return Effect::None;
                };
                if pump.packets == 32 {
                    return Effect::None;
                }
                pump.packets += 1;
                let wall = pump.wall;
                if source == Some(self.connection.server) {
                    let admitted = pump.controls < 2;
                    pump.controls = pump.controls.saturating_add(1);
                    if admitted && self.credit >= 1000 {
                        self.credit -= 1000;
                        return self.control(&login.credentials, bytes, wall, game);
                    }
                } else if let Some(source) = source
                    && bytes.len() == WIRE_SIZE
                {
                    // Multiple endpoint-bound peers may share an endpoint; C
                    // tries all of them, never lets packet player bytes route it.
                    let mut direct = Effect::None;
                    for index in 0..20 {
                        let player = net_protocol::input::Roster::new(20)
                            .unwrap()
                            .player(index)
                            .unwrap();
                        if self.endpoint(player, wall) == Some(source) {
                            let outcome = self.peers.receive(player, bytes, game);
                            direct = Effect::Direct { player, outcome };
                        }
                    }
                    return direct;
                }
                Effect::None
            }
            RoundEvent::Probe {
                dispatch,
                player,
                wall,
            } => {
                let Some(endpoint) = self.endpoint(player, wall) else {
                    return Effect::None;
                };
                if !self
                    .probes
                    .as_mut()
                    .is_some_and(|batch| batch.take(dispatch, player))
                {
                    return Effect::None;
                }
                self.peers
                    .encode(player, None)
                    .map_or(Effect::None, |bytes| Effect::SendPeer { endpoint, bytes })
            }
            RoundEvent::Publish {
                input,
                player,
                precise,
                wall,
            } => {
                if precise
                    || player != self.local
                    || input.time.millis() % 50 != 0
                    || wall.since(self.sent_at) < 25
                    || self
                        .published
                        .as_ref()
                        .is_some_and(|old| !input.time.is_after(old.input.time))
                {
                    return Effect::None;
                }
                let Some(dispatch) = self.issue() else {
                    return Effect::None;
                };
                let id = dispatch.id;
                self.published = Some(Publication { input, dispatch });
                self.sent_at = wall;
                Effect::Publish(id)
            }
            RoundEvent::Encode {
                player,
                dispatch,
                wall,
            } => {
                let Some(endpoint) = self.endpoint(player, wall) else {
                    return Effect::None;
                };
                let Some(publication) = &mut self.published else {
                    return Effect::None;
                };
                if !publication.dispatch.take(dispatch, player) {
                    return Effect::None;
                }
                self.peers
                    .encode(player, Some(publication.input))
                    .map_or(Effect::None, |bytes| Effect::SendPeer { endpoint, bytes })
            }
            RoundEvent::Confirm { player, input } => {
                Effect::Confirmed(self.peers.confirm(player, input))
            }
            RoundEvent::Frame { player, floor, now } => {
                Effect::Frame(self.peers.frame(player, floor, now))
            }
        }
    }
    fn control(
        &mut self,
        credentials: &Credentials<K>,
        bytes: &[u8],
        wall: WallTime,
        game: GameTime,
    ) -> Effect {
        if bytes.len() == 88 && bytes[..4] == *b"SPQ1" {
            let Some(mut hello) = self.hello else {
                return Effect::None;
            };
            if bytes[4..36] != hello[4..36]
                || !credentials
                    .key
                    .verify(&bytes[..56], bytes[56..].try_into().unwrap())
            {
                return Effect::None;
            }
            hello[36..56].copy_from_slice(&bytes[36..56]);
            if let Some(tag) = credentials.key.sign(&hello[..56]) {
                hello[56..].copy_from_slice(&tag);
                self.hello = Some(hello);
                return Effect::Reply(hello);
            }
        } else if bytes.len() == 112
            && bytes[..4] == *b"SPC1"
            && bytes[4..8] == credentials.session.0.to_le_bytes()
            && bytes[16..32] == self.instance
        {
            let sequence = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
            if self.control.is_some_and(|old| sequence <= old) {
                return Effect::None;
            }
            if let Some(intro) =
                credentials
                    .key
                    .open(bytes.try_into().unwrap(), self.connection.id, self.local)
            {
                let player = net_protocol::input::Roster::new(20)
                    .unwrap()
                    .player(intro.identity.pair().sender())
                    .unwrap();
                let admission = self.peers.introduce(
                    intro.identity,
                    GameTime::from_millis(game.millis().wrapping_sub(150)),
                    game,
                );
                if admission != Admission::Rejected {
                    self.endpoints[usize::from(player.index())] = Some(PeerEndpoint {
                        endpoint: intro.endpoint,
                        introduced: wall,
                    });
                    self.control = Some(sequence);
                    return Effect::Introduced {
                        player,
                        refreshed: admission == Admission::Refreshed,
                    };
                }
            }
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests;
