//! The founding of a clan: the form of who is in none, and the clan until
//! it is registered.
use super::super::dialogs::message::NameCheck;
use super::super::ids::Silver;
use super::action::Action as Call;
use super::event::{Input, Refusal};
use super::message::Assent;

/// The word on a name as it is typed: the game's own on an empty or a
/// profane one, else the server's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Check {
    Asked,
    Good,
    /// And why, in the player's language.
    Bad(String),
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Field {
    /// Shows its hint.
    #[default]
    Untouched,
    Typed {
        text: String,
        check: Check,
    },
}

impl Field {
    pub(super) fn typed(text: String) -> Self {
        Self::Typed {
            text,
            check: Check::Asked,
        }
    }

    /// An answer about a text typed before this one says nothing of it.
    pub(super) fn checked(&mut self, answer: NameCheck) {
        if let Self::Typed { text, check } = self
            && *text == answer.name
        {
            *check = match answer.verdict {
                Ok(()) => Check::Good,
                Err(why) => Check::Bad(why),
            };
        }
    }

    fn good(&self) -> Option<&str> {
        match self {
            Self::Typed {
                text,
                check: Check::Good,
            } => Some(text),
            _ => None,
        }
    }
}

/// What founding waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Missing {
    /// A name that the server found good.
    Name,
    Tag,
    /// So much is still to be paid.
    Silver(Silver),
    /// So many more have to agree.
    Players(u32),
}

/// What it takes to found any clan. Told at the sign-in and with the first
/// word on the player's place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Terms {
    pub price: Silver,
    /// The founder is one of them.
    pub players: u32,
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            price: Silver(0),
            players: 0,
        }
    }
}

/// The names of a clan to be.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Form {
    pub name: Field,
    pub tag: Field,
}

impl Form {
    pub fn missing(&self) -> Vec<Missing> {
        let name = self.name.good().is_none().then_some(Missing::Name);
        let tag = self.tag.good().is_none().then_some(Missing::Tag);
        name.into_iter().chain(tag).collect()
    }

    pub(super) fn calls(&self, input: &Input) -> Result<Vec<Call>, Refusal> {
        match input {
            Input::Name(text) => Ok(vec![Call::CheckName(text.clone())]),
            Input::Tag(text) => Ok(vec![Call::CheckTag(text.clone())]),
            Input::Reserve => match (self.name.good(), self.tag.good()) {
                (Some(name), Some(tag)) => Ok(vec![Call::Reserve {
                    name: name.to_owned(),
                    tag: tag.to_owned(),
                }]),
                _ => Err(Refusal::Incomplete),
            },
            _ => Err(Refusal::OutOfPlace),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    /// Invites and registers.
    Founder,
    /// Agreed to be of the clan, and may pay for it.
    Helper,
}

/// A clan whose name is reserved and which is not registered.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Founding {
    pub part: Part,
    pub name: String,
    pub tag: String,
    /// Everyone in it by the server's order, the founder too, with what
    /// they answered. One who refused may be asked again.
    pub asked: Vec<(String, Assent)>,
    pub collected: Silver,
}

impl Founding {
    /// The rest is told in the same breath, before a frame is drawn.
    pub(super) fn new(part: Part) -> Self {
        Self {
            part,
            name: String::new(),
            tag: String::new(),
            asked: Vec::new(),
            collected: Silver(0),
        }
    }

    /// How many agreed, "n" of "n/m".
    pub fn ready(&self) -> u32 {
        let agreed = |(_, answer): &&(String, Assent)| *answer == Assent::Accepted;
        self.asked.iter().filter(agreed).count() as u32
    }

    pub fn due(&self, terms: Terms) -> Silver {
        Silver(terms.price.0.saturating_sub(self.collected.0))
    }

    /// Nothing: the founder can register it.
    pub fn missing(&self, terms: Terms) -> Vec<Missing> {
        let due = self.due(terms);
        let more = terms.players.saturating_sub(self.ready());
        let silver = (due.0 > 0).then_some(Missing::Silver(due));
        let players = (more > 0).then_some(Missing::Players(more));
        silver.into_iter().chain(players).collect()
    }

    pub(super) fn calls(
        &self,
        input: &Input,
        me: &str,
        terms: Terms,
    ) -> Result<Vec<Call>, Refusal> {
        let founder = match self.part {
            Part::Founder => Ok(()),
            Part::Helper => Err(Refusal::NotLeader),
        };
        let call = match input {
            // More than is due is not taken, by the server neither.
            Input::Pay(amount) => match (*amount).min(self.due(terms)) {
                Silver(0) => return Err(Refusal::Nothing),
                amount => Call::Pay(amount),
            },
            Input::Register => {
                founder?;
                if !self.missing(terms).is_empty() {
                    return Err(Refusal::Incomplete);
                }
                Call::Register
            }
            Input::Invite(name) => {
                founder?;
                if name.eq_ignore_ascii_case(me) {
                    return Err(Refusal::Oneself);
                }
                let agreed = |(asked, answer): &(String, Assent)| {
                    asked.eq_ignore_ascii_case(name) && *answer == Assent::Accepted
                };
                if self.asked.iter().any(agreed) {
                    return Err(Refusal::AlreadyIn);
                }
                Call::Invite(name.clone())
            }
            Input::Leave => match self.part {
                Part::Founder => Call::CancelRegistration,
                Part::Helper => Call::Leave,
            },
            _ => return Err(Refusal::OutOfPlace),
        };
        Ok(vec![call])
    }
}
