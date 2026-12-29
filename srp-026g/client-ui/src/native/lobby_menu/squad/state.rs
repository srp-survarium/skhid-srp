//! The player's squad without its picture. The game tells it (`message`),
//! and our server decides it: a refusal is the squad told again as it is.
use super::super::action::Action;
use super::super::ids::AccountId;
use super::super::player_menu::Who;
use super::super::rooms::event::Squad as InRooms;
use super::action::Action as Call;
use super::message::{Gear, Lead, Member, Message, Seat, Wearer};

#[derive(Clone, PartialEq, Eq, Debug)]
struct Pair {
    lead: Lead,
    leader: Member,
    soldier: Member,
}

impl Pair {
    fn seat(&self) -> Seat {
        match self.lead {
            Lead::Mine => Seat::Leader,
            Lead::Anothers => Seat::Soldier,
        }
    }

    fn mate(&self) -> &Member {
        match self.lead {
            Lead::Mine => &self.soldier,
            Lead::Anothers => &self.leader,
        }
    }
}

/// How much of a squad is told. No frame is drawn while the game tells one,
/// so the player is in none or in a whole one.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Told {
    /// Nobody, and who leads the squad that may follow.
    Nobody(Lead),
    Leader(Lead, Member),
    Pair(Pair),
}

impl Told {
    fn lead(&mut self) -> &mut Lead {
        match self {
            Self::Nobody(lead) | Self::Leader(lead, _) => lead,
            Self::Pair(pair) => &mut pair.lead,
        }
    }

    fn seated(self, seat: Seat, member: Member) -> Self {
        match (seat, self) {
            (Seat::Leader, mut told) => Self::Leader(*told.lead(), member),
            (Seat::Soldier, Self::Leader(lead, leader)) => Self::Pair(Pair {
                lead,
                leader,
                soldier: member,
            }),
            // The leader is told first.
            (Seat::Soldier, told) => told,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    Told(Message),
    /// From a menu or a search opened a while ago, so the squad may not
    /// allow it any more.
    Ask(Call),
}

/// A member in the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Shown<'a> {
    pub seat: Seat,
    pub member: &'a Member,
    /// `None` until the game tells it.
    pub gear: Option<Gear>,
}

#[derive(Debug)]
pub(crate) struct Squad {
    told: Told,
    /// The player's own, told with every change of the kit while it leads.
    own: Option<Gear>,
    /// The last mate's, and whose it is: a squad told again does not tell
    /// the gear again.
    mate: Option<(AccountId, Gear)>,
}

impl Squad {
    pub fn new() -> Self {
        Self {
            told: Told::Nobody(Lead::Mine),
            own: None,
            mate: None,
        }
    }

    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Told(message) => {
                self.told(message);
                Vec::new()
            }
            Event::Ask(call) if self.allows(&call) => vec![Action::Squad(call)],
            Event::Ask(_) => Vec::new(),
        }
    }

    fn told(&mut self, message: Message) {
        match message {
            Message::Emptied => self.told = Told::Nobody(*self.told.lead()),
            Message::Leads(lead) => *self.told.lead() = lead,
            Message::Seated(seat, member) => {
                let nobody = Told::Nobody(*self.told.lead());
                let told = std::mem::replace(&mut self.told, nobody);
                self.told = told.seated(seat, member);
            }
            Message::Gear(Wearer::Own, gear) => self.own = Some(gear),
            Message::Gear(Wearer::Mate, gear) => {
                if let Some(pair) = self.pair() {
                    self.mate = Some((pair.mate().account, gear));
                }
            }
            Message::Gear(Wearer::FormerMate, _) => {}
        }
    }

    fn pair(&self) -> Option<&Pair> {
        match &self.told {
            Told::Pair(pair) => Some(pair),
            Told::Nobody(_) | Told::Leader(..) => None,
        }
    }

    /// `None` in no squad.
    pub fn lead(&self) -> Option<Lead> {
        self.pair().map(|pair| pair.lead)
    }

    /// A squad of two is full, and one who is in none starts one.
    pub fn may_invite(&self) -> bool {
        self.pair().is_none()
    }

    pub fn allows(&self, call: &Call) -> bool {
        match (call, self.pair()) {
            (Call::Invite(_), _) => self.may_invite(),
            (Call::Remove(account), Some(pair)) => {
                pair.lead == Lead::Mine && pair.mate().account == *account
            }
            (Call::Disband, Some(pair)) => pair.lead == Lead::Mine,
            (Call::Leave, Some(pair)) => pair.lead == Lead::Anothers,
            (Call::Remove(_) | Call::Disband | Call::Leave, None) => false,
        }
    }

    /// What the rooms and Play go by: the leader starts for both.
    pub fn in_rooms(&self) -> InRooms {
        match self.lead() {
            None | Some(Lead::Mine) => InRooms::NoneOrLeader,
            Some(Lead::Anothers) => InRooms::Soldier,
        }
    }

    /// The panel's two members, or `None`: one free place, a press on which
    /// looks for a player to invite.
    pub fn members(&self) -> Option<[Shown<'_>; 2]> {
        let pair = self.pair()?;
        let mate = self.mate.filter(|(of, _)| *of == pair.mate().account);
        let mate = mate.map(|(_, gear)| gear);
        let (leader, soldier) = match pair.lead {
            Lead::Mine => (self.own, mate),
            // What the player wore when it led is old: the game does not
            // tell a soldier its own.
            Lead::Anothers => (mate, None),
        };
        Some([
            Shown {
                seat: Seat::Leader,
                member: &pair.leader,
                gear: leader,
            },
            Shown {
                seat: Seat::Soldier,
                member: &pair.soldier,
                gear: soldier,
            },
        ])
    }

    /// Whom a right click on a member opens the menu on.
    pub fn who(&self, seat: Seat) -> Option<Who> {
        let pair = self.pair()?;
        let lead = pair.lead;
        Some(if seat == pair.seat() {
            Who::OwnPlace(lead)
        } else {
            let mate = pair.mate();
            Who::SquadMate {
                account: mate.account,
                name: mate.name.clone(),
                lead,
            }
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Value;

    fn call(squad: &mut Squad, name: &str, args: &[Value]) {
        let message = Message::parse(name, args).unwrap();
        assert_eq!(squad.apply(Event::Told(message)), []);
    }

    /// `lobby_menu::fill_squad_info`, 0x2277C0, call by call. The leader's
    /// account and name, then the soldier's.
    fn fill(squad: &mut Squad, leads: bool, members: &[(u32, &str)], ready: bool) {
        for place in 0..3u32 {
            call(squad, "remove_squad_player", &[place.into()]);
        }
        call(squad, "set_squad_commander_mode", &[leads.into()]);
        for (seat, (account, name)) in (0u32..).zip(members) {
            let args = [
                seat.into(),
                (*name).into(),
                (*account).into(),
                (seat == 0 || ready).into(),
            ];
            call(squad, "set_squad_player", &args);
        }
    }

    /// The server's answer to one in no squad.
    fn fill_none(squad: &mut Squad) {
        fill(squad, true, &[], false);
    }

    const ME: (u32, &str) = (7, "Me");
    const MATE: (u32, &str) = (8, "Mate");
    const OTHER: (u32, &str) = (9, "Other");

    /// A squad of Me and Mate, or none.
    pub(crate) fn squad(lead: Option<Lead>) -> Squad {
        let mut squad = Squad::new();
        match lead {
            None => fill_none(&mut squad),
            Some(Lead::Mine) => fill(&mut squad, true, &[ME, MATE], true),
            Some(Lead::Anothers) => fill(&mut squad, false, &[MATE, ME], true),
        }
        squad
    }

    fn gear(squad: &mut Squad, index: u32, weapon: u16) {
        let args = [index.into(), 3u32.into(), u32::from(weapon).into()];
        call(squad, "set_squad_player_type", &args);
    }

    /// Each member's name and gun, the leader's first.
    fn guns(squad: &Squad) -> Vec<(&str, Option<u32>)> {
        let gun = |shown: Shown<'_>| {
            let weapon = shown.gear.and_then(|gear| gear.weapon);
            weapon.map(|weapon| weapon.get())
        };
        let members = squad.members().into_iter().flatten();
        members
            .map(|shown| (shown.member.name.as_str(), gun(shown)))
            .collect()
    }

    #[test]
    fn a_squad_is_none_or_a_pair_at_every_change() {
        let mut one = Squad::new();
        assert_eq!((one.lead(), one.members()), (None, None));
        fill_none(&mut one);
        assert_eq!((one.lead(), one.members()), (None, None));

        fill(&mut one, true, &[ME, MATE], false);
        assert_eq!(one.lead(), Some(Lead::Mine));
        let ready = |squad: &Squad| {
            let members = squad.members().unwrap();
            members.map(|shown| (shown.seat, shown.member.ready))
        };
        assert_eq!(ready(&one), [(Seat::Leader, true), (Seat::Soldier, false)]);
        fill(&mut one, true, &[ME, MATE], true);
        assert_eq!(ready(&one), [(Seat::Leader, true), (Seat::Soldier, true)]);

        // The mate left and made a squad with the player in it.
        fill_none(&mut one);
        assert_eq!((one.lead(), one.members()), (None, None));
        fill(&mut one, false, &[MATE, ME], true);
        assert_eq!(one.lead(), Some(Lead::Anothers));

        // The lobby comes up anew (0x221BF5): the squad itself is told after.
        call(&mut one, "set_squad_commander_mode", &[true.into()]);
        fill(&mut one, false, &[MATE, ME], true);
        assert_eq!(one.lead(), Some(Lead::Anothers));
    }

    #[test]
    fn each_gun_is_its_owners() {
        // Changed kits while leading: the gun is told before the squad is
        // told again (0x274B92), and the mate's once its kit has come.
        let mut mine = squad(Some(Lead::Mine));
        assert_eq!(guns(&mine), [("Me", None), ("Mate", None)]);
        gear(&mut mine, 0, 363);
        fill(&mut mine, true, &[ME, MATE], true);
        gear(&mut mine, 1, 69);
        fill(&mut mine, true, &[ME, MATE], false);
        assert_eq!(guns(&mine), [("Me", Some(363)), ("Mate", Some(69))]);
        // The next mate has none of the last one's.
        fill_none(&mut mine);
        gear(&mut mine, 1, 70);
        gear(&mut mine, 2, 70);
        fill(&mut mine, true, &[ME, OTHER], true);
        assert_eq!(guns(&mine), [("Me", Some(363)), ("Other", None)]);
        // Kits of a mate already gone.
        gear(&mut mine, 2, 69);
        assert_eq!(guns(&mine), [("Me", Some(363)), ("Other", None)]);

        // A soldier's mate is the leader.
        let mut anothers = mine;
        fill(&mut anothers, false, &[MATE, ME], true);
        gear(&mut anothers, 1, 71);
        assert_eq!(guns(&anothers), [("Mate", Some(71)), ("Me", None)]);
        gear(&mut anothers, 1, 0);
        let none = Gear {
            arrow: 3,
            weapon: None,
        };
        assert_eq!(anothers.members().unwrap()[0].gear, Some(none));
    }

    #[test]
    fn what_a_squad_does_not_allow_is_not_asked() {
        let calls = || {
            [
                Call::Invite("New".to_owned()),
                Call::Remove(AccountId(8)),
                Call::Remove(AccountId(9)),
                Call::Disband,
                Call::Leave,
            ]
        };
        for (lead, allowed, rooms) in [
            (
                None,
                [true, false, false, false, false],
                InRooms::NoneOrLeader,
            ),
            (
                Some(Lead::Mine),
                [false, true, false, true, false],
                InRooms::NoneOrLeader,
            ),
            (
                Some(Lead::Anothers),
                [false, false, false, false, true],
                InRooms::Soldier,
            ),
        ] {
            let mut squad = squad(lead);
            for (call, allowed) in calls().into_iter().zip(allowed) {
                let asked = squad.apply(Event::Ask(call.clone()));
                let expected = allowed.then(|| Action::Squad(call.clone()));
                assert_eq!(asked, Vec::from_iter(expected), "{lead:?} {call:?}");
            }
            assert_eq!(squad.in_rooms(), rooms);
        }
    }

    #[test]
    fn a_member_opens_the_menu_of_what_the_player_is_to_it() {
        let mate = |lead| Who::SquadMate {
            account: AccountId(8),
            name: "Mate".to_owned(),
            lead,
        };
        let whose = |lead| {
            let squad = squad(lead);
            [Seat::Leader, Seat::Soldier].map(|seat| squad.who(seat))
        };
        assert_eq!(whose(None), [None, None]);
        let lead = Lead::Mine;
        assert_eq!(
            whose(Some(lead)),
            [Some(Who::OwnPlace(lead)), Some(mate(lead))]
        );
        let lead = Lead::Anothers;
        assert_eq!(
            whose(Some(lead)),
            [Some(mate(lead)), Some(Who::OwnPlace(lead))]
        );
    }
}
