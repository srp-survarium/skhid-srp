//! The clan the player is a member of, or leads.
use super::action::{Action as Call, Right};
use super::edit::Daily;
use super::event::{Deed, Input, Refusal};
use super::message::{Member, Message, People, Progress, Rights};
use super::ranks::{Office, Ranks};
use super::roster::Roster;
use super::settings::Settings;
use super::team::{Asker, Team};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Post {
    #[default]
    Member,
    /// Alone changes the ranks, and ends the clan by leaving it.
    Leader(Settings),
}

/// It is empty for as long as the game tells it, which it does in one
/// breath, before a frame is drawn.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Clan {
    pub name: String,
    pub tag: String,
    pub post: Post,
    /// Those of the player's own rank.
    pub rights: Rights,
    pub roster: Roster,
    pub ranks: Ranks,
    pub progress: Option<Progress>,
    pub daily: Daily,
    pub team: Team,
}

impl Clan {
    /// What the player holds against others. None in between two calls:
    /// ranks change before the members' do.
    pub fn office(&self) -> Option<Office> {
        let own = self.roster.own()?;
        Some(Office {
            rank: self.ranks.named(&own.rank)?.id,
            rights: self.rights,
            lowest: self.ranks.lowest()?,
        })
    }

    /// Whether it may be done to that member. The buttons are about the
    /// chosen one.
    pub fn may(&self, deed: Deed, member: &Member) -> Result<(), Refusal> {
        let own = self.roster.own();
        if own.is_some_and(|own| own.account == member.account) {
            return Err(Refusal::Oneself);
        }
        let theirs = self.ranks.named(&member.rank).ok_or(Refusal::Nothing)?;
        let office = self.office().ok_or(Refusal::Nothing)?;
        office.may(deed, theirs.id)
    }

    /// `None` for a member who does not lead.
    pub fn settings(&self) -> Option<&Settings> {
        match &self.post {
            Post::Member => None,
            Post::Leader(settings) => Some(settings),
        }
    }

    fn is_full(&self) -> bool {
        let members = self.roster.members().len();
        self.progress
            .is_some_and(|progress| members >= progress.most_members as usize)
    }

    /// The player's standing in it.
    pub(super) fn leads(&mut self, leads: bool) {
        self.post = match (leads, std::mem::take(&mut self.post)) {
            (false, _) => Post::Member,
            (true, Post::Member) => Post::Leader(Settings::default()),
            (true, leader) => leader,
        };
    }

    pub(super) fn told(&mut self, message: Message, me: &str) {
        match message {
            Message::Name { name, tag } => {
                self.name = name;
                self.tag = tag;
            }
            Message::People(People::Members(members)) => self.roster.told(members, me),
            Message::Progress(progress) => self.progress = Some(progress),
            Message::Rights(rights) => {
                self.rights = rights;
                if !rights.daily_message {
                    self.daily.cancel();
                }
            }
            Message::Ranks { ranks, room } => {
                let ranks = Ranks { list: ranks, room };
                if let Post::Leader(settings) = &mut self.post {
                    settings.follow(&self.ranks, &ranks);
                }
                self.ranks = ranks;
            }
            Message::Daily(text) => self.daily.told(text),
            Message::Team(mates) => self.team = Team { mates },
            // Of a clan being founded, or in none.
            _ => {}
        }
    }

    pub(super) fn refused(&mut self) {
        self.daily.refused();
        if let Post::Leader(settings) = &mut self.post {
            settings.refused();
        }
    }

    /// The calls to make for it, or why the server would refuse.
    pub(super) fn calls(&self, input: &Input, me: &str) -> Result<Vec<Call>, Refusal> {
        match input {
            Input::Invite(name) => {
                self.rights.need(Right::Invite)?;
                if name.eq_ignore_ascii_case(me) {
                    Err(Refusal::Oneself)
                } else if self.roster.named(name).is_some() {
                    Err(Refusal::AlreadyIn)
                } else if self.is_full() {
                    Err(Refusal::Full)
                } else {
                    Ok(vec![Call::Invite(name.clone())])
                }
            }
            Input::Leave => Ok(vec![match self.post {
                Post::Member => Call::Leave,
                Post::Leader(_) => Call::Disband,
            }]),
            Input::Choose(account) => {
                let member = self.roster.get(*account);
                member.map(|_| vec![]).ok_or(Refusal::Nothing)
            }
            Input::Do(deed) => {
                let member = self.roster.chosen().ok_or(Refusal::Nothing)?;
                self.may(*deed, member)?;
                Ok(vec![match deed {
                    Deed::Promote => Call::Promote(member.account),
                    Deed::Demote => Call::Demote(member.account),
                    Deed::Kick => Call::Kick {
                        member: member.account,
                        name: member.name.clone(),
                    },
                }])
            }
            Input::Daily(_) => self.rights.need(Right::DailyMessage).map(|()| vec![]),
            Input::Team(act) => {
                let asker = Asker {
                    me,
                    leads_clan: matches!(self.post, Post::Leader(_)),
                    rights: self.rights,
                    roster: &self.roster,
                };
                self.team.may(act, asker)?;
                Ok(vec![Call::Team(act.clone())])
            }
            Input::Confirm => {
                let settings = self.settings();
                if !self.daily.is_open() && !settings.is_some_and(Settings::is_open) {
                    return Err(Refusal::Nothing);
                }
                let daily = self.daily.typed().cloned().map(Call::SetDailyMessage);
                let settings = settings.map(|settings| settings.confirmed(&self.ranks));
                Ok(daily
                    .into_iter()
                    .chain(settings.into_iter().flatten())
                    .collect())
            }
            Input::Cancel => Ok(vec![]),
            Input::Page(_)
            | Input::Rank(_)
            | Input::Toggle(_)
            | Input::NewRank
            | Input::RankName(_)
            | Input::RemoveRank => {
                let settings = self.settings().ok_or(Refusal::NotLeader)?;
                settings.calls(input, &self.ranks)
            }
            Input::Open
            | Input::Name(_)
            | Input::Tag(_)
            | Input::Reserve
            | Input::Pay(_)
            | Input::Register => Err(Refusal::OutOfPlace),
        }
    }

    /// What `calls` took.
    pub(super) fn used(&mut self, input: Input) {
        match input {
            Input::Choose(account) => self.roster.choose(account),
            Input::Daily(text) => self.daily.change(text),
            Input::Confirm => {
                self.daily.send();
                if let Post::Leader(settings) = &mut self.post {
                    settings.send();
                }
            }
            Input::Cancel => {
                self.daily.cancel();
                if let Post::Leader(settings) = &mut self.post {
                    settings.cancel();
                }
            }
            input => {
                if let Post::Leader(settings) = &mut self.post {
                    settings.used(input, &self.ranks);
                }
            }
        }
    }
}
