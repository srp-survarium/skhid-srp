//! The clan's team for a match of clans, as the clan's members see it, and
//! what each may do to it.
use super::action::{Right, Team as Act};
use super::event::Refusal;
use super::message::{Rights, Role, Teammate};
use super::roster::Roster;

/// The commander first, then the line-up, the reserve and who asks to be
/// let in. Nobody: there is no team.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Team {
    pub mates: Vec<Teammate>,
}

/// The player in the clan, as the server judges who asks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asker<'a> {
    pub me: &'a str,
    pub leads_clan: bool,
    pub rights: Rights,
    pub roster: &'a Roster,
}

impl Team {
    pub fn get(&self, name: &str) -> Option<&Teammate> {
        self.mates
            .iter()
            .find(|mate| mate.name.eq_ignore_ascii_case(name))
    }

    pub fn commander(&self) -> Option<&Teammate> {
        self.mates.iter().find(|mate| mate.role == Role::Commander)
    }

    pub fn is_led_by(&self, name: &str) -> bool {
        self.commander().is_some_and(|mate| mate.name == name)
    }

    /// The server also refuses who is in a squad, and one more in a full
    /// line-up: this state knows neither.
    pub(super) fn may(&self, act: &Act, asker: Asker<'_>) -> Result<(), Refusal> {
        let Asker {
            me,
            leads_clan,
            rights,
            roster,
        } = asker;
        let need = |holds: bool, refusal| holds.then_some(()).ok_or(refusal);
        let commands = self.is_led_by(me);
        let is_mine = need(commands, Refusal::NotLeader);
        let is_there = need(!self.mates.is_empty(), Refusal::Nothing);
        let on_another = |name: &str| {
            is_mine?;
            need(!name.eq_ignore_ascii_case(me), Refusal::Oneself)
        };
        let is_mate = |name: &str| need(self.get(name).is_some(), Refusal::Nothing);
        match act {
            Act::Opened | Act::Closed => Ok(()),
            Act::Create => {
                rights.need(Right::LeadTeam)?;
                need(self.commander().is_none(), Refusal::Led)
            }
            Act::AskToJoin => {
                is_there?;
                need(self.get(me).is_none(), Refusal::AlreadyIn)
            }
            Act::Leave => is_mate(me),
            Act::Disband => {
                is_there?;
                need(commands || leads_clan, Refusal::NotLeader)
            }
            Act::Invite(name) => {
                on_another(name)?;
                let here = roster.named(name).is_some_and(|member| member.online);
                need(here, Refusal::Nothing)?;
                let mate = self.get(name);
                let taken = mate.is_some_and(|mate| mate.role != Role::Applicant);
                need(!taken, Refusal::AlreadyIn)
            }
            // An application is taken by the first, turned down by the second.
            Act::Place(name, _) | Act::Remove(name) => {
                on_another(name)?;
                is_mate(name)
            }
            Act::Lead(name) => {
                need(leads_clan, Refusal::NotLeader)?;
                is_mate(name)
            }
            Act::StepDown => {
                need(self.commander().is_some(), Refusal::Nothing)?;
                need(commands || leads_clan, Refusal::NotLeader)
            }
        }
    }
}
