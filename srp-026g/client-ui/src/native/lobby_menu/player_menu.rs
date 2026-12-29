//! The menu of a right click on a player, without its picture: whom it is
//! on (`Who`), what the lobby knows then (`Standing`), the entries that
//! gives, and what a chosen one asks for. The old movie wrote it once for
//! each place that opens one.
//!
//! What cannot be done is not in the menu: none of its entries was ever
//! grey. A `Choice` holds all that its call needs, so it is about the
//! player its menu was opened on, whichever menu is open by then.
use super::action::Action;
use super::clan::action::{Action as Clan, Line, Team};
use super::clan::message::{Rights, Role, Standing as ClanStanding};
use super::friends::action::{Action as Friends, Opinion};
use super::friends::message::{Friend, Ignored, IgnoredId, Muted, Player, Presence};
use super::ids::AccountId;
use super::rooms::event::{Input, Who as Listed};
use super::rooms::list::FriendRoom;
use super::rooms::state::Rooms;
use super::squad::action::Action as Squad;

#[cfg(test)]
mod tests;

/// Who leads the squad, or the clan's team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lead {
    Mine,
    Anothers,
}

/// The tab a line of the chat was clicked in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heard {
    InChannel,
    /// It is a talk with that player already.
    InTalk,
}

/// Whom the menu is on, as the place that was clicked knows them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Who {
    /// A row of the friends list.
    Friend(Friend),
    /// Who asks to be a friend, as the request names them: with the clan's
    /// tag, `[VG] name`.
    Asking { sender: String },
    /// A row of the answer to a search. The server leaves the player out.
    Found(Player),
    /// A row of the ignored.
    Ignored(Ignored),
    /// The name of a line in the chat, without the tag.
    Speaker { name: String, heard: Heard },
    /// A row of the Players page, or a member of a room as the rooms'
    /// `Action::Menu` has it.
    Listed(Listed),
    /// The player's own place in the squad.
    OwnPlace(Lead),
    /// The other one's.
    SquadMate {
        account: AccountId,
        name: String,
        lead: Lead,
    },
    /// A row of the clan's team.
    Teammate {
        name: String,
        role: Role,
        lead: Lead,
    },
    /// A row of a match's results.
    Reported { name: String },
}

/// Whether the player may ask others into a clan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ClanInvites {
    Allowed,
    NotAllowed,
}

impl ClanInvites {
    /// The rights are told to a clan's members alone.
    pub fn of(standing: ClanStanding, rights: Option<Rights>) -> Self {
        match standing {
            ClanStanding::Founder => Self::Allowed,
            ClanStanding::Member | ClanStanding::Commander
                if rights.is_some_and(|rights| rights.invite) =>
            {
                Self::Allowed
            }
            _ => Self::NotAllowed,
        }
    }
}

/// What the lobby knows as a menu opens. The friends', the squad's and the
/// clan's parts have no state yet: whoever holds these makes this of them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Standing<'a> {
    /// The player's own name.
    pub me: &'a str,
    pub friends: &'a [Friend],
    pub ignored: &'a [Ignored],
    /// `None` in no squad. One of two has no place left for a third.
    pub squad: Option<Lead>,
    pub clan: ClanInvites,
}

impl Standing<'_> {
    /// By the name, all that most places know, as the old movie did.
    fn friend(&self, name: &str) -> Option<AccountId> {
        let mut friends = self.friends.iter().map(|friend| &friend.player);
        friends
            .find(|player| player.name == name)
            .map(|player| player.account)
    }

    fn muted(&self, name: &str) -> Option<Muted> {
        let ignored = self.ignored.iter().find(|ignored| ignored.name == name)?;
        Some(ignored.id.muted())
    }

    fn squad_invite(&self, name: &str) -> Option<Entry> {
        let alone = self.squad.is_none();
        alone.then(|| Choice::InviteToSquad(name.to_owned()).into())
    }

    fn clan_invite(&self, name: &str) -> Option<Entry> {
        let allowed = self.clan == ClanInvites::Allowed;
        allowed.then(|| Choice::InviteToClan(name.to_owned()).into())
    }
}

/// How a player is named to the game: by the account where it is known.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Handle {
    Account(AccountId),
    Name(String),
}

/// What can be pressed, with whom it is done to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    /// The player's kits and skills.
    Information(Listed),
    AddFriend(Handle),
    RemoveFriend(AccountId),
    Ignore(Handle),
    StopIgnoring(IgnoredId),
    /// In the chat. `None` to hear them again.
    Mute {
        name: String,
        how: Option<Muted>,
    },
    Talk(String),
    Say {
        of: String,
        opinion: Opinion,
    },
    InviteToSquad(String),
    RemoveFromSquad(AccountId),
    DisbandSquad,
    LeaveSquad,
    InviteToClan(String),
    /// Into the friend's room, or its queue.
    JoinRoom(FriendRoom),
    /// The clan's team is without its commander then.
    OustTeamCommander,
    MoveInTeam {
        name: String,
        to: Line,
    },
    RemoveFromTeam(String),
}

/// What a chosen entry asks for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Chosen {
    /// A call of the game.
    Call(Action),
    /// The window of that player's kits. It asks for one player at a time.
    Information(Listed),
    /// The rooms' window: its `Input::JoinFriend`.
    JoinRoom(FriendRoom),
}

pub(crate) fn chosen(choice: Choice) -> Chosen {
    let team = |team| Action::Clan(Clan::Team(team));
    Chosen::Call(match choice {
        Choice::Information(listed) => return Chosen::Information(listed),
        Choice::JoinRoom(room) => return Chosen::JoinRoom(room),
        Choice::AddFriend(Handle::Account(account)) => Action::Friends(Friends::Add(account)),
        Choice::AddFriend(Handle::Name(name)) => Action::Friends(Friends::AddNamed(name)),
        Choice::RemoveFriend(account) => Action::Friends(Friends::Remove(account)),
        Choice::Ignore(Handle::Account(account)) => Action::Friends(Friends::Ignore(account)),
        Choice::Ignore(Handle::Name(name)) => Action::Friends(Friends::IgnoreNamed(name)),
        Choice::StopIgnoring(id) => Action::Friends(Friends::StopIgnoring(id)),
        Choice::Mute { name, how } => Action::Friends(Friends::Mute { name, how }),
        Choice::Talk(name) => Action::Friends(Friends::Talk(name)),
        Choice::Say { of, opinion } => Action::Friends(Friends::Say { of, opinion }),
        Choice::InviteToSquad(name) => Action::Squad(Squad::Invite(name)),
        Choice::RemoveFromSquad(account) => Action::Squad(Squad::Remove(account)),
        Choice::DisbandSquad => Action::Squad(Squad::Disband),
        Choice::LeaveSquad => Action::Squad(Squad::Leave),
        Choice::InviteToClan(name) => Action::Clan(Clan::Invite(name)),
        Choice::OustTeamCommander => team(Team::StepDown),
        Choice::MoveInTeam { name, to } => team(Team::Place(name, to)),
        Choice::RemoveFromTeam(name) => team(Team::Remove(name)),
    })
}

impl Choice {
    /// The key of its text.
    pub fn text(&self) -> &'static str {
        match self {
            Self::Information(_) => "show_player_info_button_hint",
            Self::AddFriend(_) => "add_to_friends",
            Self::RemoveFriend(_) => "remove_from_friends",
            Self::Ignore(_) => "add_to_ignore",
            Self::StopIgnoring(_) => "remove_from_ignore",
            Self::Mute { how, .. } => match how {
                Some(Muted::Hidden) => "st_srp_hud_mute_hide",
                Some(Muted::Masked) => "st_srp_hud_mute_mask",
                None => "st_srp_hud_unmute",
            },
            Self::Talk(_) => "send_message",
            Self::Say { opinion, .. } => match opinion {
                Opinion::Cheater => "bot_or_cheater_claim",
                Opinion::Swearing => "swearing_claim",
                Opinion::Unsporting => "non_sport_behavior_claim",
                Opinion::SoldAccount => "account_trading_claim",
                Opinion::Friendly => "friendly_user_compliment",
                Opinion::Good => "good_player_compliment",
                Opinion::Leader => "born_leader_compliment",
            },
            Self::InviteToSquad(_) => "invite_to_squad",
            Self::RemoveFromSquad(_) => "remove_from_squad",
            Self::DisbandSquad => "disband_squad",
            Self::LeaveSquad => "leave_squad",
            Self::InviteToClan(_) => "invite_to_clan",
            Self::JoinRoom(room) if room.is_full() => "st_srp_rooms_queue_room",
            Self::JoinRoom(_) => "st_srp_rooms_join_room",
            Self::OustTeamCommander => "oust_commander",
            Self::MoveInTeam { to, .. } => match to {
                Line::First => "move_to_team",
                Line::Reserve => "move_to_reserve",
            },
            Self::RemoveFromTeam(_) => "remove_from_team",
        }
    }
}

/// A row of the menu.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Entry {
    Choice(Choice),
    /// These two open a list of their own beside the menu, and a press on
    /// them does nothing.
    Claims([Choice; 4]),
    Compliments([Choice; 3]),
}

impl From<Choice> for Entry {
    fn from(choice: Choice) -> Self {
        Self::Choice(choice)
    }
}

impl Entry {
    fn claims(of: &str) -> Self {
        let claims = [
            Opinion::Cheater,
            Opinion::Swearing,
            Opinion::Unsporting,
            Opinion::SoldAccount,
        ];
        Self::Claims(say(of, claims))
    }

    fn compliments(of: &str) -> Self {
        let compliments = [Opinion::Friendly, Opinion::Good, Opinion::Leader];
        Self::Compliments(say(of, compliments))
    }

    /// The key of its text.
    pub fn text(&self) -> &'static str {
        match self {
            Self::Choice(choice) => choice.text(),
            Self::Claims(_) => "claim_player",
            Self::Compliments(_) => "compliment_player",
        }
    }
}

fn say<const N: usize>(of: &str, opinions: [Opinion; N]) -> [Choice; N] {
    opinions.map(|opinion| Choice::Say {
        of: of.to_owned(),
        opinion,
    })
}

fn talk(name: &str) -> Entry {
    Choice::Talk(name.to_owned()).into()
}

fn present<const N: usize>(entries: [Option<Entry>; N]) -> Vec<Entry> {
    entries.into_iter().flatten().collect()
}

/// The menu on that player, from its top. A friend's room comes later, at
/// its end (`Menu::told`). None at all: no menu opens.
pub(crate) fn entries(who: &Who, standing: &Standing<'_>) -> Vec<Entry> {
    match who {
        Who::Friend(Friend { player, presence }) => {
            let Player { account, name, .. } = player;
            let reads = matches!(presence, Presence::Lobby | Presence::Match);
            let ignored = standing.muted(name).is_some();
            present([
                reads.then(|| talk(name)),
                Some(Choice::RemoveFriend(*account).into()),
                (!ignored).then(|| Choice::Ignore(Handle::Account(*account)).into()),
                Some(Entry::claims(name)),
                standing
                    .squad_invite(name)
                    .filter(|_| *presence != Presence::Offline),
                standing.clan_invite(name),
            ])
        }
        Who::Asking { sender } => present([Some(talk(sender)), standing.clan_invite(sender)]),
        Who::Found(Player { account, name, .. }) => {
            let known = standing.friend(name).is_some();
            let ignored = standing.muted(name).is_some();
            present([
                (!known).then(|| Choice::AddFriend(Handle::Account(*account)).into()),
                (!ignored).then(|| Choice::Ignore(Handle::Account(*account)).into()),
                standing.squad_invite(name),
                standing.clan_invite(name),
            ])
        }
        Who::Ignored(ignored) => vec![Choice::StopIgnoring(ignored.id).into()],
        Who::Speaker { name, .. } | Who::Reported { name } if name == standing.me => vec![],
        Who::Speaker { name, heard } => {
            let known = standing.friend(name).is_some();
            present([
                (!known).then(|| Choice::AddFriend(Handle::Name(name.clone())).into()),
                Some(Choice::Ignore(Handle::Name(name.clone())).into()),
                (*heard == Heard::InChannel).then(|| talk(name)),
                standing.squad_invite(name),
                Some(Entry::claims(name)),
            ])
        }
        Who::Reported { name } => vec![
            Choice::AddFriend(Handle::Name(name.clone())).into(),
            Choice::Ignore(Handle::Name(name.clone())).into(),
            Entry::claims(name),
            Entry::compliments(name),
        ],
        Who::Listed(listed) if listed.name == standing.me => {
            vec![Choice::Information(listed.clone()).into()]
        }
        Who::Listed(listed) => {
            let name = &listed.name;
            let friendship = match standing.friend(name) {
                Some(account) => Choice::RemoveFriend(account),
                None => Choice::AddFriend(Handle::Name(name.clone())),
            };
            let now = standing.muted(name);
            let mute = |how| {
                let name = name.clone();
                (how != now).then(|| Choice::Mute { name, how }.into())
            };
            present([
                Some(Choice::Information(listed.clone()).into()),
                Some(friendship.into()),
                mute(Some(Muted::Hidden)),
                mute(Some(Muted::Masked)),
                mute(None),
                Some(talk(name)),
                standing.squad_invite(name),
            ])
        }
        Who::OwnPlace(Lead::Mine) => vec![Choice::DisbandSquad.into()],
        Who::OwnPlace(Lead::Anothers) => vec![Choice::LeaveSquad.into()],
        Who::SquadMate {
            account,
            name,
            lead,
        } => match lead {
            Lead::Mine => vec![
                talk(name),
                Choice::DisbandSquad.into(),
                Choice::RemoveFromSquad(*account).into(),
            ],
            Lead::Anothers => vec![talk(name), Choice::LeaveSquad.into()],
        },
        Who::Teammate { name, role, lead } => {
            let place = |to| {
                let name = name.clone();
                Choice::MoveInTeam { name, to }.into()
            };
            let remove = || Choice::RemoveFromTeam(name.clone()).into();
            match (role, lead) {
                // To anyone who looks: the server takes it from this
                // one and from the clan's commander.
                (Role::Commander, _) => vec![Choice::OustTeamCommander.into()],
                (_, Lead::Anothers) => vec![],
                (Role::Soldier, Lead::Mine) => vec![place(Line::Reserve), remove()],
                (Role::Reserve, Lead::Mine) => vec![place(Line::First), remove()],
                (Role::Applicant, Lead::Mine) => vec![place(Line::Reserve)],
            }
        }
    }
}

/// A menu that is open. Its entries stay as they were when it opened, but
/// for a friend's room, which is asked for then.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Menu {
    entries: Vec<Entry>,
    /// Whose room is asked for, until it is told.
    asked: Option<AccountId>,
}

impl Menu {
    /// `None`: nothing can be done with that player.
    pub fn open(who: &Who, standing: &Standing<'_>) -> Option<Self> {
        let entries = entries(who, standing);
        let asked = match who {
            Who::Friend(friend) => Some(friend.player.account),
            Who::Found(player) => standing.friend(&player.name).and(Some(player.account)),
            _ => None,
        };
        (!entries.is_empty()).then_some(Self { entries, asked })
    }

    /// What the rooms are to be told as it opens.
    pub fn asks(&self) -> Option<Input> {
        self.asked.map(|_| Input::AskFriends)
    }

    /// The rooms' `Action::Friends`: all friends who are in one, so the
    /// answer to a menu this one replaced is as good.
    pub fn told(&mut self, friends: &[FriendRoom], rooms: &Rooms) {
        let Some(friend) = self.asked.take() else {
            return;
        };
        if let Some(room) = friends.iter().find(|room| room.account == friend)
            && rooms.may_play()
        {
            self.entries.push(Choice::JoinRoom(*room).into());
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}
