use super::super::action::Call;
use super::super::ids::{AccountId, Silver};
use super::message::RankId;

/// A right of a rank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Right {
    Invite,
    Kick,
    ChangeRanks,
    DailyMessage,
    LeadTeam,
}

/// Where the commander puts a player of the team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Line {
    First,
    Reserve,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Opened,
    MembersOpened,
    CheckName(String),
    CheckTag(String),
    Reserve {
        name: String,
        tag: String,
    },
    Pay(Silver),
    Register,
    CancelRegistration,
    Invite(String),
    Leave,
    Disband,
    Kick {
        member: AccountId,
        name: String,
    },
    Promote(AccountId),
    Demote(AccountId),
    AddRank(String),
    /// By its place in the list, which is its id too.
    RemoveRank(u32),
    Grant {
        rank: RankId,
        right: Right,
        on: bool,
    },
    SetDailyMessage(String),
    Team(Team),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Team {
    Opened,
    Closed,
    Create,
    Disband,
    AskToJoin,
    Leave,
    Invite(String),
    Place(String, Line),
    Remove(String),
    Lead(String),
    /// The commander gives the lead up.
    StepDown,
}

impl Action {
    pub fn call(&self) -> Call {
        match self {
            Self::Opened => Call::bare("clan_window_opened"),
            Self::MembersOpened => Call::bare("clan_members_tab_opened"),
            Self::CheckName(name) => {
                Call::new("request_clan_name_validation", [name.as_str().into()])
            }
            Self::CheckTag(tag) => Call::new(
                "request_clan_abbreviation_validation",
                [tag.as_str().into()],
            ),
            Self::Reserve { name, tag } => Call::new(
                "reserve_clan_name",
                [name.as_str().into(), tag.as_str().into()],
            ),
            Self::Pay(silver) => Call::new("buy_clan_registration", [silver.0.into()]),
            Self::Register => Call::bare("create_clan"),
            Self::CancelRegistration => Call::bare("cancel_clan_registration"),
            Self::Invite(name) => Call::new("invite_player_to_clan", [name.as_str().into()]),
            Self::Leave => Call::bare("leave_clan"),
            Self::Disband => Call::bare("disband_clan"),
            Self::Kick { member, name } => {
                Call::new("kick_member", [member.0.into(), name.as_str().into()])
            }
            Self::Promote(member) => Call::new("rank_up_member", [member.0.into()]),
            Self::Demote(member) => Call::new("rank_down_member", [member.0.into()]),
            Self::AddRank(name) => Call::new("clan_create_rank", [name.as_str().into()]),
            Self::RemoveRank(index) => Call::new("clan_remove_rank", [(*index).into()]),
            Self::Grant { rank, right, on } => Call::new(
                match right {
                    Right::Invite => "update_invite_permission",
                    Right::Kick => "update_kick_permission",
                    Right::ChangeRanks => "update_change_rank_permission",
                    Right::DailyMessage => "update_daily_message_permission",
                    Right::LeadTeam => "update_battle_commander_permission",
                },
                [rank.0.into(), (*on).into()],
            ),
            Self::SetDailyMessage(text) => {
                Call::new("update_daily_message", [text.as_str().into()])
            }
            Self::Team(team) => team.call(),
        }
    }
}

impl Team {
    fn call(&self) -> Call {
        let by_name = |call, name: &str| Call::new(call, [name.into()]);
        match self {
            Self::Opened => Call::bare("clan_team_window_opened"),
            Self::Closed => Call::bare("clan_match_closed"),
            Self::Create => Call::bare("create_clan_team"),
            Self::Disband => Call::bare("disband_clan_team"),
            Self::AskToJoin => Call::bare("request_to_join_clan_team"),
            Self::Leave => Call::bare("leave_clan_team"),
            Self::Invite(name) => by_name("invite_player_to_clan_team", name),
            Self::Place(name, line) => Call::new(
                "change_status_clan_team_member",
                [
                    name.as_str().into(),
                    match line {
                        Line::First => 1u32,
                        Line::Reserve => 2,
                    }
                    .into(),
                ],
            ),
            Self::Remove(name) => by_name("remove_team_member", name),
            Self::Lead(name) => by_name("set_another_clan_team_commander", name),
            Self::StepDown => Call::bare("oust_commander"),
        }
    }
}
