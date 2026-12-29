//! What other players ask, and still waits for an answer. Nobody takes one
//! back and none runs out, in the game or in our server. Of what the player
//! asks others nothing comes back but what it leads to: a longer list of
//! friends, a squad.
use super::super::action::{Action, Sound};
use super::super::clan::message::Standing as ClanStanding;
use super::super::ids::MessageId;
use super::super::squad::message::Lead;
use super::super::squad::state::Squad;
use super::action::Action as Call;
use super::message::{Group, Invite, Kind, Message, Request};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// The buttons of a request's row, or of an invite's box. The box can be
    /// put away without either: the invite waits on.
    Answer {
        id: MessageId,
        accept: bool,
    },
}

/// Each the newest first.
#[derive(Default, Debug)]
pub(crate) struct Invitations {
    requests: Vec<Request>,
    invites: Vec<Invite>,
}

impl Invitations {
    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Told(Message::Asked(request)) => {
                self.requests.insert(0, request);
                vec![Action::Sound(Sound::Invitation)]
            }
            Event::Told(Message::Invited(invite)) => {
                self.invites.insert(0, invite);
                vec![Action::Sound(Sound::Invitation)]
            }
            Event::Told(Message::Gone(id)) => {
                self.requests.retain(|request| request.id != id);
                self.invites.retain(|invite| invite.id != id);
                Vec::new()
            }
            // It goes when the game says so, as the call is made.
            Event::Answer { id, accept } => {
                let answer = |kind| Action::Invitations(Call::Answer { id, kind, accept });
                self.kind(id).map(answer).into_iter().collect()
            }
        }
    }

    fn kind(&self, id: MessageId) -> Option<Kind> {
        if self.requests.iter().any(|request| request.id == id) {
            return Some(Kind::Friend);
        }
        let invite = self.invites.iter().find(|invite| invite.id == id)?;
        Some(Kind::Group(invite.group))
    }

    /// For the friends list, and the number beside the friends online.
    pub fn requests(&self) -> &[Request] {
        &self.requests
    }

    pub fn invites(&self) -> &[Invite] {
        &self.invites
    }
}

/// Whether the player can go into such a group now: the box's button is grey
/// when not. `team` is who leads the player's team of the clan.
pub(crate) fn may_accept(
    group: Group,
    squad: &Squad,
    team: Option<Lead>,
    clan: ClanStanding,
) -> bool {
    match group {
        Group::Squad => squad.lead().is_none() && team.is_none(),
        Group::ClanTeam => squad.lead().is_none(),
        Group::Clan => clan == ClanStanding::None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::message::Message as Told;
    use super::super::super::squad::state::tests::squad;
    use super::super::super::wire::tests::object;
    use super::*;
    use crate::Value;

    fn told(invitations: &mut Invitations, path: &str, argument: Value) -> Vec<Action> {
        match Told::parse(path, &[argument]) {
            Ok(Told::Invitations(message)) => invitations.apply(Event::Told(message)),
            other => panic!("{other:?}"),
        }
    }

    fn asked(invitations: &mut Invitations, id: u32, kind: u32) {
        let row = object([
            ("type", kind.into()),
            ("id", id.into()),
            ("sender_name", "[VG] New".into()),
            ("message_body", "asks".into()),
        ]);
        let sound = told(invitations, "add_important_message", row);
        assert_eq!(sound, [Action::Sound(Sound::Invitation)]);
    }

    /// A request, an invite of each kind, and another request.
    fn waiting() -> Invitations {
        let mut invitations = Invitations::default();
        for (id, kind) in [(3, 0), (4, 1), (5, 3), (6, 4), (8, 0)] {
            asked(&mut invitations, id, kind);
        }
        invitations
    }

    fn ids(invitations: &Invitations) -> (Vec<u32>, Vec<u32>) {
        (
            invitations.requests().iter().map(|one| one.id.0).collect(),
            invitations.invites().iter().map(|one| one.id.0).collect(),
        )
    }

    #[test]
    fn the_newest_stands_first_until_it_is_answered() {
        let mut invitations = waiting();
        assert_eq!(ids(&invitations), (vec![8, 3], vec![6, 5, 4]));
        for (id, accept, kind) in [
            (3, true, 0u32),
            (4, false, 1),
            (5, true, 3),
            (6, false, 4),
            (8, false, 0),
        ] {
            let answer = Event::Answer {
                id: MessageId(id),
                accept,
            };
            let actions = invitations.apply(answer.clone());
            let [Action::Invitations(action)] = &actions[..] else {
                panic!("{actions:?}")
            };
            let call = action.call();
            let args = [id, u32::from(!accept), kind].map(Value::from).to_vec();
            assert_eq!((call.name, call.args), ("important_message_read", args));
            // The game takes it away within that call. A box still open on
            // it has nothing left to answer.
            let gone = told(&mut invitations, "remove_important_message", id.into());
            assert_eq!(gone, []);
            assert_eq!(invitations.apply(answer), []);
        }
        assert_eq!(ids(&invitations), (vec![], vec![]));
    }

    #[test]
    fn one_who_is_in_a_group_does_not_go_into_another() {
        use Group::{Clan, ClanTeam, Squad};
        let in_none = ClanStanding::None;
        let member = ClanStanding::Member;
        for (group, in_squad, team, clan, may) in [
            (Squad, None, None, member, true),
            (Squad, Some(Lead::Mine), None, member, false),
            (Squad, None, Some(Lead::Anothers), member, false),
            (ClanTeam, None, Some(Lead::Mine), member, true),
            (ClanTeam, Some(Lead::Anothers), None, member, false),
            (Clan, Some(Lead::Mine), None, in_none, true),
            (Clan, None, None, member, false),
            (Clan, None, None, ClanStanding::Founder, false),
        ] {
            assert_eq!(
                may_accept(group, &squad(in_squad), team, clan),
                may,
                "{group:?} {in_squad:?} {team:?} {clan:?}"
            );
        }
    }
}
