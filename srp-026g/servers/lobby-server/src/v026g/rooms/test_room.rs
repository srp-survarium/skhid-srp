//! TEST ONLY (cargo feature `client-test`): a room that makes, fills and starts itself, so that games on a local server play
//! match after match with nobody at their keyboards (`docs/notes/test_room.md`).
//!
//! `SRP_TEST_ROOM=<players>:<map>:<size>:<matches>[:<rest>]` asks for it. The first game in the lobby makes a private room with bots on
//! that map, the others join it, and a rest ([`REST`] unless `<rest>` says other seconds) after all of them can play its owner starts it; again after each match. All of it
//! is done by what the Rooms window calls for a player, and no game is sent anything of its own.

use std::time::{Duration, Instant};

use session::LockExt;
use session::v026g::match_kind::MissionLevel;
use session::v026g::rooms::{Door, PrivatePlayers, Refused, Stage};
use session::v026g::{matchmaking, quests};
use survarium::v026g::lobby::rooms::{self as wire, RoomSpec};
use survarium::v026g::maps::MapId;

use super::Made;
use crate::v026g::core::{Core, Who};

/// How long all players can play before the match begins: the games close the results of the last one meanwhile.
const REST: Duration = Duration::from_secs(20);
/// The PIN of a mission's room, on a server where one needs it.
const PIN: u16 = 1;

/// The room that is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    players: usize,
    map: MapId,
    size: u8,
    matches: u32,
    rest: Duration,
}

impl Wanted {
    /// The room of `SRP_TEST_ROOM`. None: the setting is none.
    pub(in crate::v026g) fn parse(setting: &str) -> Option<Self> {
        let mut fields = setting.trim().split(':');
        let mut wanted = Self {
            players: fields.next()?.parse().ok()?,
            map: MapId::new(fields.next()?.parse().ok()?),
            size: fields.next()?.parse().ok()?,
            matches: fields.next()?.parse().ok()?,
            rest: REST,
        };
        if let Some(rest) = fields.next() {
            wanted.rest = Duration::from_secs(rest.parse().ok()?);
        }
        let fits = (1..=2 * usize::from(wanted.size)).contains(&wanted.players) && wanted.matches > 0;
        (fits && fields.next().is_none()).then_some(wanted)
    }
}

/// The test room of a lobby.
#[derive(Debug)]
pub(in crate::v026g) struct TestRoom {
    wanted: Wanted,
    /// The room it made last.
    key: Option<u32>,
    begun: u32,
    state: State,
    /// Why the last step was refused: the log says it once.
    refused: Option<Refused>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Somebody is missing, or not back in the lobby.
    Gathering,
    /// Every player can play since then.
    Resting(Instant),
    Playing,
    /// All its matches were begun, and the last is over.
    Done,
}

/// What the lobby has at a tick.
struct Seen {
    /// The room, while it is there.
    room: Option<RoomSeen>,
    /// The first account that is free in the lobby and in no room.
    free: Option<u32>,
}

struct RoomSeen {
    owner: u32,
    members: usize,
    /// Its members whom a match would take now.
    ready: usize,
    playing: bool,
}

/// What an account is to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Make,
    Join,
    Start,
}

impl TestRoom {
    pub(in crate::v026g) fn new(wanted: Wanted) -> Self {
        Self { wanted, key: None, begun: 0, state: State::Gathering, refused: None }
    }

    /// One tick: at most one step, so that the next tick sees what came of it.
    fn next(&mut self, seen: &Seen, now: Instant) -> Option<(u32, Step)> {
        let is_last_begun = self.begun >= self.wanted.matches;
        let Some(room) = &seen.room else {
            self.state = if is_last_begun { State::Done } else { State::Gathering };
            return seen.free.filter(|_| !is_last_begun).map(|account| (account, Step::Make));
        };
        let mut starts = false;
        self.state = match self.state {
            State::Playing if room.playing => State::Playing,
            _ if room.playing => {
                self.begun += 1;
                State::Playing
            }
            _ if is_last_begun => State::Done,
            _ if room.ready < self.wanted.players => State::Gathering,
            State::Resting(since) if now.saturating_duration_since(since) < self.wanted.rest => State::Resting(since),
            // A start that makes no match is pressed again after another rest.
            State::Resting(_) => {
                starts = true;
                State::Gathering
            }
            State::Gathering | State::Playing | State::Done => State::Resting(now),
        };
        if starts {
            return Some((room.owner, Step::Start));
        }
        let has_place = room.members < self.wanted.players;
        seen.free.filter(|_| has_place).map(|account| (account, Step::Join))
    }
}

impl Core<'_> {
    /// The test room's tick, after the rooms' own.
    pub(in crate::v026g) fn test_room_tick(&mut self, now: Instant) {
        let Some(mut test) = self.test_room.take() else {
            return;
        };
        let (begun, state) = (test.begun, test.state);
        let step = test.next(&self.seen_by(&test), now);
        if test.begun != begun {
            log::info!("TEST_ROOM: match {} of {} begins", test.begun, test.wanted.matches);
        }
        if test.state == State::Done && state != State::Done {
            log::info!("TEST_ROOM: done, {} matches begun", test.begun);
        }
        if let Some((account, step)) = step
            && let Some(who) = self.who_is(account)
        {
            let refused = self.test_room_step(&mut test, &who, step, now).err();
            match refused {
                None => log::info!("TEST_ROOM: {}: {step:?}", who.name),
                Some(why) if test.refused != refused => log::error!("TEST_ROOM: {}: {step:?} is refused: {why:?}", who.name),
                Some(_) => {}
            }
            test.refused = refused;
        }
        self.test_room = Some(test);
    }

    fn seen_by(&self, test: &TestRoom) -> Seen {
        let is_ready = |account: u32| self.room_ready(account).is_some();
        let is_free = |&account: &u32| self.rooms.of(account).is_none() && is_ready(account);
        let room = test.key.and_then(|key| self.rooms.get(key));
        Seen {
            free: self.by_account.keys().copied().filter(is_free).min(),
            room: room.and_then(|room| {
                Some(RoomSeen {
                    owner: room.owner()?,
                    members: room.members.len(),
                    ready: room.members.iter().filter(|&&account| is_ready(account)).count(),
                    playing: matches!(room.stage, Stage::InMatch { .. }),
                })
            }),
        }
    }

    fn test_room_step(&mut self, test: &mut TestRoom, who: &Who, step: Step, now: Instant) -> Result<(), Refused> {
        match step {
            Step::Make => {
                let Wanted { map, size, .. } = test.wanted;
                let mission = self.settings.rooms.missions.get(&map);
                let (door, size) = match mission {
                    Some(offered) => {
                        let pin = self.settings.rooms.mission_needs_pin.then_some(PIN);
                        let players = PrivatePlayers::Mission { level: MissionLevel::default() };
                        (Door::Private { pin, players }, offered.most())
                    }
                    None => (Door::Private { pin: None, players: PrivatePlayers::WithBots { version: None } }, size),
                };
                let default = wire::rules().default;
                let spec = RoomSpec { size, max_level: default.max_level, wait: default.wait, min_side: default.min_side };
                test.key = Some(self.room_create(who, spec, Made::InRequest { door, pool: vec![map] }, now)?);
            }
            Step::Join => {
                let key = test.key.ok_or(Refused::Unknown)?;
                if let Some(pin) = self.rooms.get(key).and_then(|room| room.spec.door.pin()) {
                    self.rooms.give_pin(who.account_id, pin, now);
                }
                let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
                self.rooms.join_with(who.account_id, gear, None, key, now)?;
            }
            Step::Start => self.room_start_pressed(who, now),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WANTED: Wanted = Wanted { players: 3, map: MapId::new(117), size: 10, matches: 2, rest: REST };

    fn room(members: usize, ready: usize, playing: bool) -> Option<RoomSeen> {
        Some(RoomSeen { owner: 1, members, ready, playing })
    }

    #[test]
    fn the_setting_is_read_whole_or_not_at_all() {
        assert_eq!(Wanted::parse(" 3:117:10:2 "), Some(WANTED));
        assert_eq!(Wanted::parse("3:117:10:2:3"), Some(Wanted { rest: Duration::from_secs(3), ..WANTED }));
        for bad in ["", "3", "3:117:10", "3:117:10:0", "0:117:10:1", "21:117:10:1", "3:x:10:1", "3:117:10:1:x", "3:117:10:1:3:1"] {
            assert_eq!(Wanted::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn it_begins_a_match_once_all_have_rested_and_stops_after_the_last() {
        let begun = Instant::now();
        let at = |seconds| begun + Duration::from_secs(seconds);
        let mut test = TestRoom::new(WANTED);
        let mut next = |room, free, seconds| test.next(&Seen { room, free }, at(seconds));

        assert_eq!(next(None, None, 0), None);
        assert_eq!(next(None, Some(1), 1), Some((1, Step::Make)));
        assert_eq!(next(room(1, 1, false), Some(2), 2), Some((2, Step::Join)));
        assert_eq!(next(room(2, 2, false), Some(3), 60), Some((3, Step::Join)));
        assert_eq!(next(room(3, 3, false), None, 61), None);
        assert_eq!(next(room(3, 3, false), None, 80), None);
        assert_eq!(next(room(3, 3, false), None, 81), Some((1, Step::Start)));
        // No match came of it: another rest, another start.
        assert_eq!(next(room(3, 3, false), None, 82), None);
        assert_eq!(next(room(3, 3, false), None, 102), Some((1, Step::Start)));
        for second in 103..200 {
            assert_eq!(next(room(3, 0, true), None, second), None);
        }
        // One is not back in the lobby yet.
        assert_eq!(next(room(3, 2, false), None, 201), None);
        assert_eq!(next(room(3, 3, false), None, 210), None);
        assert_eq!(next(room(3, 3, false), None, 230), Some((1, Step::Start)));
        assert_eq!(next(room(3, 0, true), None, 231), None);
        for second in 300..400 {
            assert_eq!(next(room(3, 3, false), None, second), None);
        }
        assert_eq!(next(None, Some(1), 401), None, "nor is a new room made");
        assert_eq!((test.begun, test.state), (2, State::Done));
    }

    #[test]
    fn who_lost_the_place_joins_again_while_the_match_is_played() {
        let now = Instant::now();
        let mut test = TestRoom::new(WANTED);
        assert_eq!(test.next(&Seen { room: room(2, 0, true), free: Some(9) }, now), Some((9, Step::Join)));
        assert_eq!(test.next(&Seen { room: room(3, 0, true), free: Some(9) }, now), None, "one too many");
    }
}
