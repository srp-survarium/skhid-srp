//! A room's invitation (`docs/notes/rooms.md`, "Invitations"): a member of a mission's room that waits asks a friend or
//! its squad mate who is in the lobby to come, and the asked one is shown the mission with Accept and Decline. Accepting
//! takes them into the room past its PIN. An invitation ends after a minute; between two players one is out at a time,
//! answered or not; a player who ignores the asker is never offered to it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use session::LockExt;
use session::v026g::matchmaking;
use session::v026g::quests;
use session::v026g::rooms::{self as model, Stage};
use survarium::v026g::lobby::missions::{self as wire_missions, Invitee};
use survarium::v026g::lobby::rooms::{self as wire, Invitation, RoomCode};

use crate::v026g::core::{Core, Who};

/// How long an invitation lasts.
pub(in crate::v026g) const LASTS: Duration = Duration::from_secs(60);

/// The invitations out, one between two players, each for [`LASTS`].
#[derive(Debug, Default)]
pub(in crate::v026g) struct Invitations {
    /// By who asks and who is asked.
    out: BTreeMap<(u32, u32), Out>,
    last_number: u16,
}

#[derive(Clone, Copy, Debug)]
struct Out {
    /// The key of the room it asks into.
    room: u32,
    /// Names it in its answer.
    number: u16,
    ends: Instant,
    /// Answered: shown no more, but the two have it until it ends.
    answered: bool,
}

/// An invitation as the asked one is shown it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::v026g) struct Open {
    pub from: u32,
    pub room: u32,
    pub number: u16,
    pub left: Duration,
}

impl Invitations {
    /// `from` asks `to` into `room`: whether it went out, which it does not while one is out between the two.
    pub(in crate::v026g) fn ask(&mut self, from: u32, to: u32, room: u32, now: Instant) -> bool {
        self.out.retain(|_, out| out.ends > now);
        if self.out.contains_key(&(from, to)) {
            return false;
        }
        self.last_number = (self.last_number + 1) % wire::INVITATION_NUMBERS;
        let out = Out { room, number: self.last_number, ends: now + LASTS, answered: false };
        self.out.insert((from, to), out);
        true
    }

    /// Whether one is out from `from` to `to`.
    pub(in crate::v026g) fn is_out(&self, from: u32, to: u32, now: Instant) -> bool {
        self.out.get(&(from, to)).is_some_and(|out| out.ends > now)
    }

    /// The invitations that `to` has not answered, the oldest first.
    pub(in crate::v026g) fn open(&self, to: u32, now: Instant) -> Vec<Open> {
        let mine = self.out.iter().filter(|((_, asked), out)| *asked == to && !out.answered && out.ends > now);
        let mut open: Vec<Open> = mine
            .map(|(&(from, _), out)| Open { from, room: out.room, number: out.number, left: out.ends - now })
            .collect();
        open.sort_by_key(|open| open.left);
        open
    }

    /// `to` answers the invitation numbered `number`, if it is open.
    pub(in crate::v026g) fn answer(&mut self, to: u32, number: u16, now: Instant) -> Option<Open> {
        let found = self.open(to, now).into_iter().find(|open| open.number == number)?;
        self.out.get_mut(&(found.from, to))?.answered = true;
        Some(found)
    }
}

impl Core<'_> {
    /// The key and map of the mission's room that `account_id` is in, while it waits and has a place.
    fn invites_into(&self, account_id: u32) -> Option<&model::Room> {
        let room = self.rooms.of(account_id)?;
        (room.is_mission() && room.stage == Stage::Waiting && room.free_places() > 0).then_some(room)
    }

    /// Whom `who` may ask into its room: its friends and squad mate who are in the lobby, not in the room already, and
    /// do not ignore it. None out of a mission's room that waits with a place.
    fn invitees(&self, who: &Who, now: Instant) -> Vec<Invitee> {
        let Some(room) = self.invites_into(who.account_id) else {
            return Vec::new();
        };
        let account = self.store.account(who.account_id);
        let mut asked = account.map(|account| account.locked().friends.clone()).unwrap_or_default();
        asked.extend(self.store.squads().mate_of(who.account_id));
        asked.sort_unstable();
        asked.dedup();
        asked
            .into_iter()
            .filter(|&account_id| {
                account_id != who.account_id
                    && !room.members.contains(&account_id)
                    && self.room_free(account_id).is_some()
                    && !self.ignores(account_id, who.account_id)
            })
            .map(|account_id| Invitee {
                account_id,
                name: self.name_of(account_id).unwrap_or_default(),
                invited: self.invitations.is_out(who.account_id, account_id, now),
            })
            .collect()
    }

    pub(super) fn send_invitees(&mut self, who: &Who, now: Instant) {
        let invitees = self.invitees(who, now);
        self.send_made(who.addr, wire_missions::invitee_list(&invitees));
    }

    /// `who` asks `account_id` into its room, if it may ([`Self::invitees`]); answered with the list again.
    pub(super) fn room_invite(&mut self, who: &Who, account_id: u32, now: Instant) {
        let may = self.invitees(who, now).iter().any(|each| each.account_id == account_id);
        if let Some(key) = self.invites_into(who.account_id).map(|room| room.key)
            && may
            && self.invitations.ask(who.account_id, account_id, key, now)
        {
            let asked = self.name_of(account_id).unwrap_or_default();
            log::info!("{}: asked {asked} into room {key}", who.name);
        }
        self.send_invitees(who, now);
    }

    /// The invitation that `who`'s state shows: the oldest open one whose room still takes it.
    pub(super) fn invitation_to(&self, who: &Who, now: Instant) -> Option<Invitation> {
        self.invitations.open(who.account_id, now).into_iter().find_map(|open| {
            let room = self.invites_into(open.from).filter(|room| room.key == open.room)?;
            if room.members.contains(&who.account_id) {
                return None;
            }
            Some(Invitation {
                number: open.number,
                secs: u32::try_from(open.left.as_secs()).unwrap_or(u32::MAX),
                map: *room.pool.first()?,
                name: self.name_of(open.from).unwrap_or_default(),
            })
        })
    }

    /// `who` accepts or declines the invitation numbered `number`; accepting takes it into the room, past its PIN, as a
    /// join does.
    pub(super) fn answer_invitation(&mut self, who: &Who, number: u16, accept: bool, now: Instant) {
        let open = self.invitations.answer(who.account_id, number, now);
        let room = open.and_then(|open| self.invites_into(open.from).filter(|room| room.key == open.room));
        match room.map(|room| (room.key, room.spec.door.pin())) {
            Some((key, pin)) if accept => {
                if let Some(pin) = pin {
                    self.rooms.give_pin(who.account_id, pin, now);
                }
                let gear = matchmaking::gear_level(&who.account.locked(), quests::now());
                log::info!("{}: accepted an invitation into room {key}, gear {gear}", who.name);
                self.room_join(who, key, now);
            }
            None if accept => self.send_room_state(who, RoomCode::Unknown, now),
            _ => self.send_room_state(who, RoomCode::None, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_out_between_two_players_for_a_minute_answered_or_not() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut out = Invitations::default();
        assert!(out.ask(1, 2, 7000, at(0)));
        assert!(!out.ask(1, 2, 7001, at(1)), "one at a time");
        assert!(out.ask(3, 2, 7002, at(5)), "another's");
        let [first, second] = out.open(2, at(10)).try_into().expect("two open");
        assert_eq!((first.from, first.left, second.from), (1, Duration::from_secs(50), 3));
        assert_eq!(out.answer(2, first.number, at(10)).map(|open| open.room), Some(7000));
        assert_eq!(out.answer(2, first.number, at(11)), None, "answered once");
        assert!(!out.ask(1, 2, 7000, at(59)), "no other until its minute is over");
        assert!(out.ask(1, 2, 7000, at(61)));
        assert_eq!(out.open(2, at(66)).len(), 1, "the other's is over");
    }
}
