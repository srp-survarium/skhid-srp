//! Optional introductions for direct paths between players (peer prediction,
//! `SRP_DIRECT_PATHS`). Only endpoint proofs and encrypted keys go through
//! here; no player input is relayed. Nothing of it enters a match, its
//! recording or its replay. See docs/notes/peer_prediction.md for the wire
//! format and the trust boundary.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use openssl::{hash::MessageDigest, pkey::PKey, rand::rand_bytes, sign::Signer, symm};
use session::{DirectPaths, SessionStore};
use udp_transport::relay::{Peer, Route};

const HELLO_SIZE: usize = 88;
const LIFETIME: Duration = Duration::from_secs(10);
const RETRY: Duration = Duration::from_millis(500);

/// A live member of a match, as its game's roster has it: never from a packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Member {
    pub match_id: u32,
    pub session: u32,
    pub place: u8,
    pub generation: u8,
    /// Its game connection's IP and route: a request must come by both.
    pub ip: Ipv4Addr,
    pub route: Route,
}

/// An IPv4 address and port a datagram came from, and its route.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Endpoint {
    address: SocketAddrV4,
    route: Route,
}

impl Endpoint {
    fn of(peer: Peer) -> Option<Self> {
        let SocketAddr::V4(address) = peer.address() else {
            return None;
        };
        (address.port() != 0).then_some(Self {
            address,
            route: peer.route(),
        })
    }

    /// Its route, for a MAC: 0 direct, else 1 and the relay's public IPv4.
    fn route_bytes(self, bytes: &mut Vec<u8>) {
        match self.route {
            Route::Direct => bytes.push(0),
            Route::Relay(relay) => {
                bytes.push(1);
                bytes.extend(relay.public().octets());
            }
        }
    }

    /// Where an answer goes: by the route the request came.
    fn peer(self) -> Peer {
        match self.route {
            Route::Direct => Peer::direct(self.address.into()),
            Route::Relay(relay) => Peer::relayed(self.address, relay),
        }
    }
}

struct Registration {
    member: Member,
    instance: [u8; 16],
    endpoint: Endpoint,
    expires: Instant,
    next_request: Instant,
    next_introduction: Instant,
}

/// Off (`SRP_DIRECT_PATHS` unset or off, or no entropy for the secret): the
/// reserved datagrams are dropped unread.
pub(super) enum Rendezvous {
    Off,
    On(Service),
}

pub(super) struct Service {
    secret: [u8; 32],
    started: Instant,
    registrations: HashMap<u32, Registration>,
    budget_time: Instant,
    budget: u32,
    output: Vec<(Peer, Vec<u8>)>,
}

fn mac(key: &[u8; 32], bytes: &[u8]) -> Option<[u8; 32]> {
    let key = PKey::hmac(key).ok()?;
    let mut signer = Signer::new(MessageDigest::sha256(), &key).ok()?;
    signer.update(bytes).ok()?;
    signer.sign_to_vec().ok()?.try_into().ok()
}

impl Rendezvous {
    pub fn new(direct_paths: DirectPaths, now: Instant) -> Self {
        if direct_paths == DirectPaths::Off {
            return Self::Off;
        }
        let mut secret = [0; 32];
        if rand_bytes(&mut secret).is_err() {
            log::error!("Direct paths: no entropy for the rendezvous secret; they stay off");
            return Self::Off;
        }
        Self::On(Service {
            secret,
            started: now,
            registrations: HashMap::new(),
            budget_time: now,
            budget: 64,
            output: Vec::new(),
        })
    }

    /// The prefixes of the rendezvous and of the players' direct datagrams:
    /// no match message starts so, and none of them is the match's.
    pub fn reserved(bytes: &[u8]) -> bool {
        bytes.starts_with(b"SPH1")
            || bytes.starts_with(b"SPQ1")
            || bytes.starts_with(b"SPC1")
            || bytes.starts_with(b"SPP\x01")
    }

    /// A reserved datagram from `source`. `roster(match_id, session)` is
    /// the member a running match's roster has live for that session.
    pub fn receive(
        &mut self,
        store: &SessionStore,
        source: Peer,
        bytes: &[u8],
        now: Instant,
        roster: impl Fn(u32, u32) -> Option<Member>,
    ) {
        let Self::On(service) = self else { return };
        if bytes.len() != HELLO_SIZE || !bytes.starts_with(b"SPH1") {
            return;
        }
        let session = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let match_id = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let Some(member) = roster(match_id, session) else {
            return;
        };
        service.receive(store, member, source, bytes, now, &roster);
    }

    /// What to send; the registrations of members no longer live, or not
    /// heard from for `LIFETIME`, are forgotten.
    pub fn poll(
        &mut self,
        now: Instant,
        roster: impl Fn(u32, u32) -> Option<Member>,
    ) -> Vec<(Peer, Vec<u8>)> {
        let Self::On(service) = self else {
            return Vec::new();
        };
        service
            .registrations
            .retain(|_, entry| now < entry.expires && is_live(&roster, entry.member));
        std::mem::take(&mut service.output)
    }
}

fn is_live(roster: &impl Fn(u32, u32) -> Option<Member>, member: Member) -> bool {
    roster(member.match_id, member.session) == Some(member)
}

impl Service {
    fn receive(
        &mut self,
        store: &SessionStore,
        member: Member,
        source: Peer,
        bytes: &[u8],
        now: Instant,
        roster: &impl Fn(u32, u32) -> Option<Member>,
    ) {
        let Some(source) = Endpoint::of(source) else {
            return;
        };
        if bytes.len() != HELLO_SIZE
            || &bytes[..4] != b"SPH1"
            || *source.address.ip() != member.ip
            || source.route != member.route
            || member.place >= 20
            || bytes[4..8] != member.session.to_le_bytes()
            || bytes[8..12] != member.match_id.to_le_bytes()
        {
            return;
        }
        // Global work and output bound, including authenticated floods.
        let elapsed = now.saturating_duration_since(self.budget_time).as_millis();
        let refill = (elapsed / 4).min(64) as u32;
        if refill != 0 {
            self.budget = (self.budget + refill).min(64);
            self.budget_time = now;
        }
        if self.budget == 0 || self.output.len() >= 128 {
            return;
        }
        self.budget -= 1;
        if self
            .registrations
            .get(&member.session)
            .is_some_and(|r| now < r.next_request)
        {
            return;
        }
        let Some(key) = store.prediction_key(member.session) else {
            return;
        };
        let Some(expected) = mac(&key, &bytes[..56]) else {
            return;
        };
        if !openssl::memcmp::eq(&expected, &bytes[56..]) {
            return;
        }
        let instance: [u8; 16] = bytes[12..28].try_into().unwrap();
        let sequence = u64::from_le_bytes(bytes[28..36].try_into().unwrap());
        let bucket = u32::from_le_bytes(bytes[36..40].try_into().unwrap());
        let current_bucket = (now.saturating_duration_since(self.started).as_secs() / 5) as u32;
        let cookie = self.cookie(member, source, &instance, sequence, bucket);
        let proven = current_bucket.wrapping_sub(bucket) <= 1
            && cookie.is_some_and(|cookie| openssl::memcmp::eq(&cookie[..16], &bytes[40..56]));
        if !proven {
            // Stateless, no amplification: the response is the request's size.
            let Some(cookie) = self.cookie(member, source, &instance, sequence, current_bucket)
            else {
                return;
            };
            let mut reply = bytes.to_vec();
            reply[..4].copy_from_slice(b"SPQ1");
            reply[36..40].copy_from_slice(&current_bucket.to_le_bytes());
            reply[40..56].copy_from_slice(&cookie[..16]);
            let Some(tag) = mac(&key, &reply[..56]) else {
                return;
            };
            reply[56..].copy_from_slice(&tag);
            self.output.push((source.peer(), reply));
            return;
        }
        if !store.accept_prediction_request(member.session, sequence) {
            return;
        }
        if let Some(existing) = self.registrations.get_mut(&member.session)
            && existing.member == member
            && existing.instance == instance
            && existing.endpoint == source
            && now < existing.next_introduction
        {
            existing.expires = now + LIFETIME;
            existing.next_request = now + RETRY;
            return;
        }
        let registration = Registration {
            member,
            instance,
            endpoint: source,
            expires: now + LIFETIME,
            next_request: now + RETRY,
            next_introduction: now + Duration::from_secs(5),
        };
        // Introduce only players registered for this match that its roster
        // still has live as they registered.
        for peer in self.registrations.values() {
            if peer.member.match_id != member.match_id
                || peer.member.session == member.session
                || now >= peer.expires
                || !is_live(roster, peer.member)
            {
                continue;
            }
            if self.output.len() > 124 {
                break;
            }
            let Some((epoch, pair_key)) = self.pair(&registration, peer) else {
                continue;
            };
            for (recipient, sender) in [(&registration, peer), (peer, &registration)] {
                if let Some(packet) = introduction(store, recipient, sender, epoch, pair_key) {
                    self.output.push((recipient.endpoint.peer(), packet));
                }
            }
        }
        self.registrations.insert(member.session, registration);
    }

    fn cookie(
        &self,
        member: Member,
        source: Endpoint,
        instance: &[u8; 16],
        sequence: u64,
        bucket: u32,
    ) -> Option<[u8; 32]> {
        let mut bytes = b"endpoint-proof-v1".to_vec();
        bytes.extend(member.session.to_le_bytes());
        bytes.extend(member.match_id.to_le_bytes());
        bytes.extend(instance);
        bytes.extend(sequence.to_le_bytes());
        bytes.extend(source.address.ip().octets());
        bytes.extend(source.address.port().to_be_bytes());
        source.route_bytes(&mut bytes);
        bytes.extend(bucket.to_le_bytes());
        mac(&self.secret, &bytes)
    }

    fn pair(&self, a: &Registration, b: &Registration) -> Option<([u8; 16], [u8; 32])> {
        let (a, b) = if a.member.session < b.member.session {
            (a, b)
        } else {
            (b, a)
        };
        let mut bytes = b"pair-key-v1".to_vec();
        bytes.extend(a.member.match_id.to_le_bytes());
        for r in [a, b] {
            bytes.extend(r.member.session.to_le_bytes());
            bytes.extend([r.member.place, r.member.generation]);
            bytes.extend(r.instance);
            bytes.extend(r.endpoint.address.ip().octets());
            bytes.extend(r.endpoint.address.port().to_be_bytes());
        }
        let key = mac(&self.secret, &bytes)?;
        bytes[..11].copy_from_slice(b"pair-tag-v1");
        let epoch = mac(&self.secret, &bytes)?[..16].try_into().ok()?;
        Some((epoch, key))
    }
}

fn introduction(
    store: &SessionStore,
    recipient: &Registration,
    sender: &Registration,
    epoch: [u8; 16],
    pair_key: [u8; 32],
) -> Option<Vec<u8>> {
    let (key, sequence) = store.prediction_control_key(recipient.member.session)?;
    let encryption_key = mac(&key, b"peer-control-aead-v1")?;
    let mut nonce = *b"SPC1\0\0\0\0\0\0\0\0";
    nonce[4..].copy_from_slice(&sequence.to_le_bytes());
    let mut header = b"SPC1".to_vec();
    header.extend(recipient.member.session.to_le_bytes());
    header.extend(sequence.to_le_bytes());
    header.extend(recipient.instance);
    let mut plain = Vec::with_capacity(64);
    plain.extend(recipient.member.match_id.to_le_bytes());
    plain.extend([recipient.member.place, sender.member.place, 0, 0]);
    plain.extend(sender.endpoint.address.ip().octets());
    plain.extend(sender.endpoint.address.port().to_be_bytes());
    plain.extend([0, 0]);
    plain.extend(epoch);
    plain.extend(pair_key);
    let mut tag = [0; 16];
    let encrypted = symm::encrypt_aead(
        symm::Cipher::aes_256_gcm(),
        &encryption_key,
        Some(&nonce),
        &header,
        &plain,
        &mut tag,
    )
    .ok()?;
    header.extend(encrypted);
    header.extend(tag);
    Some(header)
}

/// A game's side of the wire, for the tests here and the server's.
#[cfg(test)]
pub(super) mod wire {
    use super::*;

    /// A first hello: no bucket or cookie yet. Its instance is `instance`
    /// in every byte.
    pub fn hello(
        session: u32,
        match_id: u32,
        instance: u8,
        key: &[u8; 32],
        sequence: u64,
    ) -> Vec<u8> {
        let mut bytes = vec![0; HELLO_SIZE];
        bytes[..4].copy_from_slice(b"SPH1");
        bytes[4..8].copy_from_slice(&session.to_le_bytes());
        bytes[8..12].copy_from_slice(&match_id.to_le_bytes());
        bytes[12..28].fill(instance);
        bytes[28..36].copy_from_slice(&sequence.to_le_bytes());
        let tag = mac(key, &bytes[..56]).unwrap();
        bytes[56..].copy_from_slice(&tag);
        bytes
    }

    /// The challenge checked and answered: the proof, a hello with its cookie.
    pub fn prove(challenge: &[u8], key: &[u8; 32]) -> Vec<u8> {
        assert_eq!(&challenge[..4], b"SPQ1");
        assert_eq!(challenge.len(), HELLO_SIZE);
        assert_eq!(mac(key, &challenge[..56]).unwrap(), challenge[56..]);
        let mut proof = challenge.to_vec();
        proof[..4].copy_from_slice(b"SPH1");
        let tag = mac(key, &proof[..56]).unwrap();
        proof[56..].copy_from_slice(&tag);
        proof
    }

    /// An introduction's plaintext.
    pub fn decrypt(key: &[u8; 32], bytes: &[u8]) -> Vec<u8> {
        assert_eq!(bytes.len(), 112);
        assert_eq!(&bytes[..4], b"SPC1");
        let mut nonce = [0; 12];
        nonce[..4].copy_from_slice(b"SPC1");
        nonce[4..].copy_from_slice(&bytes[8..16]);
        let encryption_key = mac(key, b"peer-control-aead-v1").unwrap();
        symm::decrypt_aead(
            symm::Cipher::aes_256_gcm(),
            &encryption_key,
            Some(&nonce),
            &bytes[..32],
            &bytes[32..96],
            &bytes[96..],
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::wire::{decrypt, hello, prove};
    use super::*;

    fn member(store: &SessionStore, name: &str, place: u8) -> (Member, [u8; 32]) {
        let account = store.get_or_create_account(Ipv4Addr::LOCALHOST.into(), name);
        let session = store.create_session(account);
        let key = store.issue_prediction_credentials(session).unwrap();
        (
            Member {
                match_id: 42,
                session,
                place,
                generation: 1,
                ip: Ipv4Addr::LOCALHOST,
                route: Route::Direct,
            },
            key,
        )
    }

    fn roster(members: &[Member]) -> impl Fn(u32, u32) -> Option<Member> + '_ {
        |match_id, session| {
            members
                .iter()
                .find(|m| m.match_id == match_id && m.session == session)
                .copied()
        }
    }

    fn direct(address: &str) -> Peer {
        Peer::direct(address.parse().unwrap())
    }

    fn on(now: Instant) -> Rendezvous {
        Rendezvous::new(DirectPaths::On, now)
    }

    fn first_hello(member: Member, key: &[u8; 32]) -> Vec<u8> {
        hello(member.session, member.match_id, member.place + 1, key, 0)
    }

    /// The challenge of a first hello from `endpoint`, answered.
    fn proof(
        service: &mut Rendezvous,
        store: &SessionStore,
        members: &[Member],
        member: Member,
        key: &[u8; 32],
        endpoint: Peer,
        now: Instant,
    ) -> Vec<u8> {
        service.receive(
            store,
            endpoint,
            &first_hello(member, key),
            now,
            roster(members),
        );
        let mut replies = service.poll(now, roster(members));
        assert_eq!(replies.len(), 1);
        let (destination, challenge) = replies.pop().unwrap();
        assert_eq!(destination, endpoint);
        prove(&challenge, key)
    }

    #[test]
    fn proof_binds_endpoint_and_keys_are_only_shared_with_live_match_peers() {
        let now = Instant::now();
        let store = SessionStore::new();
        let (a, ak) = member(&store, "alice-peer", 0);
        let (b, bk) = member(&store, "bob-peer", 1);
        let members = [a, b];
        let aa = direct("127.0.0.1:12001");
        let ba = direct("127.0.0.1:12002");
        let mut service = on(now);
        let a_proof = proof(&mut service, &store, &members, a, &ak, aa, now);
        service.receive(&store, aa, &a_proof, now, roster(&members));
        assert!(service.poll(now, roster(&members)).is_empty());
        let b_proof = proof(&mut service, &store, &members, b, &bk, ba, now);
        // A stolen proof sent from another port is only challenged again.
        service.receive(
            &store,
            direct("127.0.0.1:12003"),
            &b_proof,
            now,
            roster(&members),
        );
        let challenge = service.poll(now, roster(&members));
        assert_eq!(challenge.len(), 1);
        assert_eq!(&challenge[0].1[..4], b"SPQ1");
        service.receive(&store, ba, &b_proof, now, roster(&members));
        let introductions = service.poll(now, roster(&members));
        assert_eq!(introductions.len(), 2);
        let to = |peer: Peer| &introductions.iter().find(|(to, _)| *to == peer).unwrap().1;
        let a_plain = decrypt(&ak, to(aa));
        let b_plain = decrypt(&bk, to(ba));
        assert_eq!(&a_plain[..4], &42u32.to_le_bytes());
        assert_eq!(&a_plain[4..6], &[0, 1]);
        assert_eq!(&b_plain[4..6], &[1, 0]);
        assert_eq!(&a_plain[8..14], &[127, 0, 0, 1, 0x2e, 0xe2]);
        assert_eq!(&b_plain[8..14], &[127, 0, 0, 1, 0x2e, 0xe1]);
        assert_eq!(&a_plain[16..], &b_plain[16..]); // same pair epoch and key
        service.receive(&store, ba, &b_proof, now + RETRY, roster(&members));
        assert!(service.poll(now + RETRY, roster(&members)).is_empty()); // replay
        // A member the roster no longer has live is forgotten.
        service.poll(now, roster(&[b]));
        if let Rendezvous::On(state) = &service {
            assert!(!state.registrations.contains_key(&a.session));
            assert!(state.registrations.contains_key(&b.session));
        }
        service.poll(now + LIFETIME, roster(&members));
        if let Rendezvous::On(state) = &service {
            assert!(state.registrations.is_empty());
        }
        // Expiry does not reset the session-owned replay counter.
        assert!(!store.accept_prediction_request(b.session, 0));
    }

    #[test]
    fn a_member_whose_generation_changed_is_not_introduced() {
        let now = Instant::now();
        let store = SessionStore::new();
        let (a, ak) = member(&store, "alice-peer", 0);
        let (b, bk) = member(&store, "bob-peer", 1);
        let (aa, ba) = (direct("127.0.0.1:12001"), direct("127.0.0.1:12002"));
        let mut service = on(now);
        let a_proof = proof(&mut service, &store, &[a, b], a, &ak, aa, now);
        service.receive(&store, aa, &a_proof, now, roster(&[a, b]));
        // A resynced since it registered: its registration is not its live self.
        let resynced = Member { generation: 2, ..a };
        let b_proof = proof(&mut service, &store, &[resynced, b], b, &bk, ba, now);
        service.receive(&store, ba, &b_proof, now, roster(&[resynced, b]));
        assert!(service.poll(now, roster(&[resynced, b])).is_empty());
    }

    #[test]
    fn a_request_by_another_route_than_the_game_is_dropped() {
        let now = Instant::now();
        let store = SessionStore::new();
        let (a, ak) = member(&store, "alice-peer", 0);
        let relay = udp_transport::relay::Relays::parse("10.77.0.2=203.0.113.8")
            .unwrap()
            .relay("10.77.0.2".parse().unwrap())
            .unwrap();
        let relayed = Peer::relayed("127.0.0.1:12001".parse().unwrap(), relay);
        let mut service = on(now);
        service.receive(&store, relayed, &first_hello(a, &ak), now, roster(&[a]));
        assert!(service.poll(now, roster(&[a])).is_empty());
        // The same game behind that relay is answered through it.
        let behind = Member {
            route: Route::Relay(relay),
            ..a
        };
        service.receive(
            &store,
            relayed,
            &first_hello(behind, &ak),
            now,
            roster(&[behind]),
        );
        let replies = service.poll(now, roster(&[behind]));
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].0, relayed);
        // A game behind the relay whose hello comes directly: dropped.
        let straight = direct("127.0.0.1:12001");
        service.receive(
            &store,
            straight,
            &first_hello(behind, &ak),
            now + RETRY,
            roster(&[behind]),
        );
        assert!(service.poll(now + RETRY, roster(&[behind])).is_empty());
        // The endpoint proof is bound to the route too, not the address alone.
        if let Rendezvous::On(state) = &service {
            let instance = [1; 16];
            let by =
                |peer: Peer| state.cookie(behind, Endpoint::of(peer).unwrap(), &instance, 0, 0);
            assert_ne!(by(relayed), by(straight));
        }
    }

    #[test]
    fn unauthenticated_requests_do_not_allocate_registration_or_send_keys() {
        let now = Instant::now();
        let store = SessionStore::new();
        let (member, key) = member(&store, "bad-peer", 0);
        let members = [member];
        let endpoint = direct("127.0.0.1:12001");
        let good = first_hello(member, &key);
        for index in 0..good.len() {
            let mut service = on(now);
            let mut bad = good.clone();
            bad[index] ^= 1;
            service.receive(&store, endpoint, &bad, now, roster(&members));
            assert!(service.poll(now, roster(&members)).is_empty());
        }
        let mut service = on(now);
        service.receive(
            &store,
            direct("127.0.0.2:12001"),
            &good,
            now,
            roster(&members),
        );
        assert!(service.poll(now, roster(&members)).is_empty());
        for _ in 0..1000 {
            service.receive(&store, endpoint, &good, now, roster(&members));
        }
        let replies = service.poll(now, roster(&members));
        assert_eq!(replies.len(), 64);
        assert!(replies.iter().all(|(_, bytes)| bytes.len() == HELLO_SIZE));
        if let Rendezvous::On(state) = &service {
            assert!(state.registrations.is_empty());
        }
    }

    #[test]
    fn switched_off_it_answers_nothing() {
        let now = Instant::now();
        let store = SessionStore::new();
        let (member, key) = member(&store, "off-peer", 0);
        let mut service = Rendezvous::new(DirectPaths::Off, now);
        assert!(matches!(service, Rendezvous::Off));
        let endpoint = direct("127.0.0.1:12001");
        service.receive(
            &store,
            endpoint,
            &first_hello(member, &key),
            now,
            roster(&[member]),
        );
        assert!(service.poll(now, roster(&[member])).is_empty());
    }
}
