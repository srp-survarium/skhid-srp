//! Squads, as the 0.21d client forms them (`../srp-021d/docs/notes/lobby_spec.md`
//! §2.7, §5.3):
//! - A player invites another through the chat (important message type 2).
//! - The invited player accepts, and its client tells the inviter
//!   (type 3, "membership accepted").
//! - The inviter's client then asks the lobby to add that player (`2A 02 name`).
//!
//! The first member is the commander. A squad is a pair (the owner's of
//! 2026-10-31, `srp-026g/docs/notes/squads.md`): two at most, and one is
//! none. The 0.26g lobby's rooms keep no ready: its squad info says who is
//! free to come along with a Play (`lobby-server` `rooms::squad_ready`).
//!
//! The squads change only through [`Squads::apply`], one [`Event`] at a
//! time; each change names the accounts whose games show the squad
//! ([`Action::Tell`]), and the lobby sends each its squad as it is now
//! (`squads.md`, "States"). A member whose game is gone during a match stays
//! in its squad until that match ends; one gone outside a match ends it (the
//! owner's of 2026-11-29).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use crate::LockExt;

/// A squad's most members: two (the owner's of 2026-10-31). The clients
/// keep up to three (`read_squad_info`, spec R7); the server adds no third.
pub const MAX_SQUAD_MEMBERS: usize = 2;

/// Where a member's game is, as its squad sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Its game is there: in the lobby, or in a match.
    Here,
    /// Its game is gone, and its seat in the match being played is kept
    /// for it: it stays in the squad until that match ends. Gone with no
    /// such seat, it leaves the squad at once.
    SeatHeld { match_id: u32 },
}

/// What a member's own game does to its place in the squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GameEvent {
    /// Gone; `seat`: the match being played whose seat it keeps.
    Gone {
        seat: Option<u32>,
    },
    Back,
    MatchEnded {
        match_id: u32,
    },
}

impl Presence {
    /// The member's presence after `event`; `None`: it leaves the squad.
    fn next(self, event: GameEvent) -> Option<Self> {
        match (self, event) {
            (
                Self::Here,
                GameEvent::Gone {
                    seat: Some(match_id),
                },
            ) => Some(Self::SeatHeld { match_id }),
            (Self::Here, GameEvent::Gone { seat: None }) => None,
            // Found gone once; nothing new.
            (held @ Self::SeatHeld { .. }, GameEvent::Gone { .. }) => Some(held),
            (_, GameEvent::Back) => Some(Self::Here),
            (Self::SeatHeld { match_id }, GameEvent::MatchEnded { match_id: ended })
                if match_id == ended =>
            {
                None
            }
            (presence, GameEvent::MatchEnded { .. }) => Some(presence),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub account_id: u32,
    pub presence: Presence,
}

impl Member {
    fn here(account_id: u32) -> Self {
        Self {
            account_id,
            presence: Presence::Here,
        }
    }
}

/// A squad: its commander and its soldier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squad {
    pub id: u32,
    pub commander: Member,
    pub soldier: Member,
    /// Bumped on every change, the squad info's revision.
    pub revision: u32,
}

impl Squad {
    pub fn commander(&self) -> u32 {
        self.commander.account_id
    }

    /// Its two accounts, the commander first.
    pub fn members(&self) -> [u32; 2] {
        [self.commander.account_id, self.soldier.account_id]
    }

    pub fn contains(&self, account_id: u32) -> bool {
        self.members().contains(&account_id)
    }

    /// The other member of `account_id`'s squad.
    pub fn mate_of(&self, account_id: u32) -> Option<u32> {
        match self.members() {
            [commander, soldier] if commander == account_id => Some(soldier),
            [commander, soldier] if soldier == account_id => Some(commander),
            _ => None,
        }
    }

    fn member_mut(&mut self, account_id: u32) -> Option<&mut Member> {
        [&mut self.commander, &mut self.soldier]
            .into_iter()
            .find(|member| member.account_id == account_id)
    }
}

/// A change to the squads: everything that can change one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// `invited` accepted `inviter`'s invite (the chat's type 3): `inviter`
    /// may add it.
    InviteAccepted { inviter: u32, invited: u32 },
    /// `4A 02`: `commander` adds `member`, who accepted its invite. A
    /// player in no squad starts one and commands it.
    Add { commander: u32, member: u32 },
    /// `4A 04`: the player leaves its squad.
    Leave { account_id: u32 },
    /// `4A 03`: the commander drops its mate.
    Drop { commander: u32, member: u32 },
    /// `4A 01`: the commander disbands its squad.
    Disband { commander: u32 },
    /// The account's game signed out by its own word, or an operator ended
    /// its session (a kick, a ban), and no other game of it is there.
    SignedOut { account_id: u32 },
    /// The player left its match by its own word (its game's 0xE0, or
    /// removed as idle: `Matchmaking::leave_match`): its seat given up, it
    /// would come back as a new place, so it leaves its squad too (the
    /// owner's of 2026-11-29).
    LeftMatch { account_id: u32 },
    /// Nothing was heard of the account's games for a while
    /// (`SessionStore::drop_gone_players`); `seat`: the match being played
    /// whose seat it keeps, if any. With none the squad ends (the owner's of
    /// 2026-11-29).
    Gone { account_id: u32, seat: Option<u32> },
    /// A game of the account is there: a sign-in, a lobby or chat
    /// connection.
    Back { account_id: u32 },
    /// The match is over.
    MatchEnded { match_id: u32 },
}

/// What a change asks of the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The account's squad, as its game shows it, changed: the game is
    /// sent it as it is now (the lobby's 0xA1).
    Tell(u32),
    /// The squad ended: `by` left it, or was taken out (the event says
    /// why), and its mate with it, a squad of one being none.
    Ended { squad: u32, by: u32 },
}

/// Why a squad change was refused. The client has no answer for 0x4A, so
/// these only go to the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadError {
    /// The player did not accept an invite from this commander.
    NotInvited,
    Full,
    /// The player is already in a squad.
    InASquad,
    NotCommander,
    NotInASquad,
}

#[derive(Default)]
pub struct Squads {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    next_id: u32,
    squads: HashMap<u32, Squad>,
    /// Which squad each member is in.
    squad_of: HashMap<u32, u32>,
    /// Accepted invites not used yet, as (inviter, invited).
    accepted: HashSet<(u32, u32)>,
    /// The accounts of [`Action::Tell`] not yet taken by the lobby.
    to_tell: HashSet<u32>,
}

impl Inner {
    fn squad_mut(&mut self, account_id: u32) -> Option<&mut Squad> {
        let id = *self.squad_of.get(&account_id)?;
        self.squads.get_mut(&id)
    }

    /// The transition: `event` applied, and what it asks of the others.
    fn apply(&mut self, event: Event) -> Result<Vec<Action>, SquadError> {
        match event {
            Event::InviteAccepted { inviter, invited } => {
                self.accepted.insert((inviter, invited));
                Ok(Vec::new())
            }
            Event::Add { commander, member } => self.add(commander, member),
            Event::Leave { account_id }
            | Event::SignedOut { account_id }
            | Event::LeftMatch { account_id } => {
                let id = *self
                    .squad_of
                    .get(&account_id)
                    .ok_or(SquadError::NotInASquad)?;
                Ok(self.end(id, account_id))
            }
            Event::Drop { commander, member } => {
                let squad = self.commanded(commander)?;
                if squad.soldier.account_id != member {
                    return Err(SquadError::NotInASquad);
                }
                let id = squad.id;
                Ok(self.end(id, member))
            }
            Event::Disband { commander } => {
                let id = self.commanded(commander)?.id;
                Ok(self.end(id, commander))
            }
            Event::Gone { account_id, seat } => {
                self.game_event(account_id, GameEvent::Gone { seat })
            }
            Event::Back { account_id } => self.game_event(account_id, GameEvent::Back),
            Event::MatchEnded { match_id } => {
                let ended: Vec<(u32, u32)> = self
                    .squads
                    .values()
                    .flat_map(|squad| {
                        [squad.commander, squad.soldier]
                            .into_iter()
                            .filter(|member| {
                                member
                                    .presence
                                    .next(GameEvent::MatchEnded { match_id })
                                    .is_none()
                            })
                            .map(|member| (squad.id, member.account_id))
                    })
                    .collect();
                let mut actions = Vec::new();
                for (id, by) in ended {
                    if self.squads.contains_key(&id) {
                        actions.extend(self.end(id, by));
                    }
                }
                Ok(actions)
            }
        }
    }

    /// The squad `commander` commands.
    fn commanded(&mut self, commander: u32) -> Result<&mut Squad, SquadError> {
        let squad = self.squad_mut(commander).ok_or(SquadError::NotInASquad)?;
        if squad.commander() != commander {
            return Err(SquadError::NotCommander);
        }
        Ok(squad)
    }

    fn add(&mut self, commander: u32, member: u32) -> Result<Vec<Action>, SquadError> {
        if !self.accepted.contains(&(commander, member)) {
            return Err(SquadError::NotInvited);
        }
        if self.squad_of.contains_key(&member) {
            return Err(SquadError::InASquad);
        }
        if let Some(squad) = self.squad_mut(commander) {
            let not_commander = squad.commander() != commander;
            // A squad is a pair, full. Of two invites accepted at once only
            // the first is added; the other is used up: its place is gone.
            if not_commander {
                return Err(SquadError::NotCommander);
            }
            self.accepted.remove(&(commander, member));
            return Err(SquadError::Full);
        }
        self.accepted.remove(&(commander, member));
        self.next_id += 1;
        let id = self.next_id;
        self.squads.insert(
            id,
            Squad {
                id,
                commander: Member::here(commander),
                soldier: Member::here(member),
                revision: 1,
            },
        );
        self.squad_of.insert(commander, id);
        self.squad_of.insert(member, id);
        Ok(vec![Action::Tell(commander), Action::Tell(member)])
    }

    /// The squad ends, `by` leaving it or taken out: both its members are in
    /// none, and both games are told.
    fn end(&mut self, id: u32, by: u32) -> Vec<Action> {
        let Some(squad) = self.squads.remove(&id) else {
            return Vec::new();
        };
        let mut actions = vec![Action::Ended { squad: id, by }];
        for account_id in squad.members() {
            self.squad_of.remove(&account_id);
            actions.push(Action::Tell(account_id));
        }
        actions
    }

    /// A member's own game moved: its presence, or it leaves.
    fn game_event(&mut self, account_id: u32, event: GameEvent) -> Result<Vec<Action>, SquadError> {
        let squad = self.squad_mut(account_id).ok_or(SquadError::NotInASquad)?;
        let id = squad.id;
        let member = squad
            .member_mut(account_id)
            .expect("a squad has the members that point to it");
        match member.presence.next(event) {
            None => Ok(self.end(id, account_id)),
            Some(presence) if presence == member.presence => Ok(Vec::new()),
            Some(presence) => {
                member.presence = presence;
                squad.revision += 1;
                Ok(squad.members().map(Action::Tell).to_vec())
            }
        }
    }
}

impl Squads {
    /// The one way the squads change. The accounts it tells are kept until
    /// the lobby takes them ([`Self::take_to_tell`]).
    pub(crate) fn apply(&self, event: Event) -> Result<Vec<Action>, SquadError> {
        let mut inner = self.inner.locked();
        let actions = inner.apply(event)?;
        for action in &actions {
            if let Action::Tell(account_id) = action {
                inner.to_tell.insert(*account_id);
            }
        }
        Ok(actions)
    }

    /// The accounts whose squad changed since the last call: each one's
    /// game, if it is in the lobby, is sent its squad as it is now.
    pub fn take_to_tell(&self) -> HashSet<u32> {
        std::mem::take(&mut self.inner.locked().to_tell)
    }

    /// Whether `invited` accepted an invite from `inviter` that is not used yet.
    pub fn has_accepted(&self, inviter: u32, invited: u32) -> bool {
        self.inner.locked().accepted.contains(&(inviter, invited))
    }

    /// The player's squad as it is now.
    pub fn of(&self, account_id: u32) -> Option<Squad> {
        let mut inner = self.inner.locked();
        inner.squad_mut(account_id).map(|squad| squad.clone())
    }

    /// The player's squad mate: the other of its pair.
    pub fn mate_of(&self, account_id: u32) -> Option<u32> {
        self.of(account_id)?.mate_of(account_id)
    }

    /// Whether the player's squad takes nobody more: it is in one (a pair).
    /// A player in no squad would start one.
    pub fn is_full(&self, account_id: u32) -> bool {
        self.inner.locked().squad_of.contains_key(&account_id)
    }

    /// Whether there is no squad at all.
    pub fn is_empty(&self) -> bool {
        self.inner.locked().squads.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u32 = 10;
    const B: u32 = 20;
    const C: u32 = 30;
    const D: u32 = 40;
    const M: u32 = 0x123;

    fn pair(squads: &Squads, commander: u32, member: u32) -> Squad {
        let invite = Event::InviteAccepted {
            inviter: commander,
            invited: member,
        };
        squads.apply(invite).unwrap();
        squads.apply(Event::Add { commander, member }).unwrap();
        squads.of(commander).unwrap()
    }

    fn presence(squads: &Squads, account_id: u32) -> Presence {
        let squad = squads.of(account_id).unwrap();
        [squad.commander, squad.soldier]
            .into_iter()
            .find(|member| member.account_id == account_id)
            .unwrap()
            .presence
    }

    /// Every presence under every game event of its own member.
    #[test]
    fn a_members_presence_under_each_event() {
        use GameEvent::*;
        use Presence::*;
        let other = M + 1;
        let table = [
            (Here, Gone { seat: Some(M) }, Some(SeatHeld { match_id: M })),
            (Here, Gone { seat: None }, None),
            (Here, Back, Some(Here)),
            (Here, MatchEnded { match_id: M }, Some(Here)),
            (
                SeatHeld { match_id: M },
                Gone { seat: None },
                Some(SeatHeld { match_id: M }),
            ),
            (
                SeatHeld { match_id: M },
                Gone { seat: Some(M) },
                Some(SeatHeld { match_id: M }),
            ),
            (SeatHeld { match_id: M }, Back, Some(Here)),
            (
                SeatHeld { match_id: M },
                MatchEnded { match_id: other },
                Some(SeatHeld { match_id: M }),
            ),
            (SeatHeld { match_id: M }, MatchEnded { match_id: M }, None),
        ];
        for (from, event, to) in table {
            assert_eq!(from.next(event), to, "{from:?} on {event:?}");
        }
    }

    #[test]
    fn only_an_accepted_invite_adds_a_player() {
        let squads = Squads::default();
        let add = Event::Add {
            commander: A,
            member: B,
        };
        assert_eq!(squads.apply(add), Err(SquadError::NotInvited));
        let squad = pair(&squads, A, B);
        assert_eq!(squad.members(), [A, B]);
        assert_eq!(squads.of(B).unwrap().commander(), A);
        // The invite is used up, and both games are told.
        assert!(!squads.has_accepted(A, B));
        assert_eq!(squads.take_to_tell(), HashSet::from([A, B]));
        assert!(squads.take_to_tell().is_empty());
    }

    #[test]
    fn a_squad_holds_two() {
        let squads = Squads::default();
        assert!(!squads.is_full(A));
        // Two invites accepted at once: the first added gets the place.
        for invited in [B, C] {
            let invite = Event::InviteAccepted {
                inviter: A,
                invited,
            };
            squads.apply(invite).unwrap();
        }
        let add = |member| {
            squads.apply(Event::Add {
                commander: A,
                member,
            })
        };
        add(B).unwrap();
        assert!(squads.is_full(A) && squads.is_full(B));
        assert_eq!(squads.mate_of(A), Some(B));
        assert_eq!(squads.mate_of(B), Some(A));
        assert_eq!(add(C), Err(SquadError::Full));
        assert_eq!(squads.of(C), None);
        // That invite is used up: a place freed later does not take C.
        assert!(!squads.has_accepted(A, C));
        squads.apply(Event::Leave { account_id: B }).unwrap();
        assert_eq!(add(C), Err(SquadError::NotInvited));
        assert!(squads.is_empty());
    }

    #[test]
    fn two_invites_added_from_two_threads_make_one_squad_of_two() {
        let squads = std::sync::Arc::new(Squads::default());
        for invited in [B, C] {
            let invite = Event::InviteAccepted {
                inviter: A,
                invited,
            };
            squads.apply(invite).unwrap();
        }
        let adds: Vec<_> = [B, C]
            .into_iter()
            .map(|member| {
                let squads = squads.clone();
                std::thread::spawn(move || {
                    squads.apply(Event::Add {
                        commander: A,
                        member,
                    })
                })
            })
            .collect();
        let results: Vec<_> = adds.into_iter().map(|add| add.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(results.contains(&Err(SquadError::Full)));
        assert!(squads.of(A).is_some());
    }

    #[test]
    fn only_the_commander_adds_drops_and_disbands() {
        let squads = Squads::default();
        pair(&squads, A, B);
        let invite = Event::InviteAccepted {
            inviter: B,
            invited: C,
        };
        squads.apply(invite).unwrap();
        let refused = [
            (
                Event::Add {
                    commander: B,
                    member: C,
                },
                SquadError::NotCommander,
            ),
            (
                Event::Drop {
                    commander: B,
                    member: A,
                },
                SquadError::NotCommander,
            ),
            (Event::Disband { commander: B }, SquadError::NotCommander),
            (
                Event::Drop {
                    commander: A,
                    member: A,
                },
                SquadError::NotInASquad,
            ),
            (
                Event::Drop {
                    commander: A,
                    member: C,
                },
                SquadError::NotInASquad,
            ),
        ];
        for (event, error) in refused {
            assert_eq!(squads.apply(event), Err(error), "{event:?}");
        }
        let invite = Event::InviteAccepted {
            inviter: D,
            invited: B,
        };
        squads.apply(invite).unwrap();
        let add = Event::Add {
            commander: D,
            member: B,
        };
        assert_eq!(squads.apply(add), Err(SquadError::InASquad));
        assert_eq!(squads.of(A).unwrap().members(), [A, B]);
    }

    /// Each way a squad ends ends it for both, and tells both games.
    #[test]
    fn a_squad_ends_for_both_and_both_are_told() {
        let ends = [
            Event::Leave { account_id: B },
            Event::Leave { account_id: A },
            Event::SignedOut { account_id: B },
            Event::LeftMatch { account_id: B },
            Event::Drop {
                commander: A,
                member: B,
            },
            Event::Disband { commander: A },
            // Gone outside a match (the owner's of 2026-11-29).
            Event::Gone {
                account_id: A,
                seat: None,
            },
        ];
        for event in ends {
            let squads = Squads::default();
            let id = pair(&squads, A, B).id;
            squads.take_to_tell();
            let actions = squads.apply(event).unwrap();
            assert!(matches!(actions[0], Action::Ended { squad, .. } if squad == id));
            assert_eq!(squads.of(A), None, "{event:?}");
            assert_eq!(squads.of(B), None, "{event:?}");
            assert_eq!(squads.take_to_tell(), HashSet::from([A, B]), "{event:?}");
        }
    }

    /// Events of a player in no squad change nothing.
    #[test]
    fn a_player_in_no_squad_is_refused_or_left_alone() {
        let squads = Squads::default();
        pair(&squads, A, B);
        squads.take_to_tell();
        let events = [
            Event::Leave { account_id: C },
            Event::SignedOut { account_id: C },
            Event::LeftMatch { account_id: C },
            Event::Disband { commander: C },
            Event::Drop {
                commander: C,
                member: A,
            },
            Event::Gone {
                account_id: C,
                seat: None,
            },
            Event::Back { account_id: C },
        ];
        for event in events {
            assert_eq!(
                squads.apply(event),
                Err(SquadError::NotInASquad),
                "{event:?}"
            );
        }
        assert_eq!(
            squads.apply(Event::MatchEnded { match_id: M }),
            Ok(Vec::new())
        );
        assert_eq!(squads.of(A).unwrap().members(), [A, B]);
        assert!(squads.take_to_tell().is_empty());
    }

    /// The owner's of 2026-11-29: a game gone from its match stays in its
    /// squad, and its mate's game is told it is gone; it leaves only when
    /// that match ends.
    #[test]
    fn a_game_gone_stays_until_the_match_it_was_gone_from_ends() {
        let squads = Squads::default();
        pair(&squads, A, B);
        squads.take_to_tell();
        let gone = Event::Gone {
            account_id: A,
            seat: Some(M),
        };
        squads.apply(gone).unwrap();
        assert_eq!(presence(&squads, A), Presence::SeatHeld { match_id: M });
        assert_eq!(squads.take_to_tell(), HashSet::from([A, B]));
        // Found gone again: nothing new to tell.
        assert_eq!(squads.apply(gone), Ok(Vec::new()));
        // Another match's end is not its.
        squads.apply(Event::MatchEnded { match_id: M + 1 }).unwrap();
        assert!(squads.of(B).is_some());
        let actions = squads.apply(Event::MatchEnded { match_id: M }).unwrap();
        assert!(actions.contains(&Action::Ended { squad: 1, by: A }));
        assert_eq!(squads.of(B), None);
        assert_eq!(squads.take_to_tell(), HashSet::from([A, B]));
    }

    #[test]
    fn a_game_back_before_the_end_keeps_its_squad() {
        let squads = Squads::default();
        pair(&squads, A, B);
        let gone = Event::Gone {
            account_id: B,
            seat: Some(M),
        };
        squads.apply(gone).unwrap();
        squads.apply(Event::Back { account_id: B }).unwrap();
        assert_eq!(presence(&squads, B), Presence::Here);
        squads.apply(Event::MatchEnded { match_id: M }).unwrap();
        assert_eq!(squads.of(A).unwrap().members(), [A, B]);
    }

    /// Both gone from one match: the squad ends once, at its end.
    #[test]
    fn both_gone_from_one_match_end_it_once() {
        let squads = Squads::default();
        pair(&squads, A, B);
        for account_id in [A, B] {
            squads
                .apply(Event::Gone {
                    account_id,
                    seat: Some(M),
                })
                .unwrap();
        }
        let actions = squads.apply(Event::MatchEnded { match_id: M }).unwrap();
        let ended = actions
            .iter()
            .filter(|action| matches!(action, Action::Ended { .. }))
            .count();
        assert_eq!(ended, 1);
        assert!(squads.is_empty());
    }
}
