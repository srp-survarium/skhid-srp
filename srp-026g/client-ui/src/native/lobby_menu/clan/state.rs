//! The player's place in a clan: one state, changed by the game and the
//! player, and the calls it makes then.
use super::super::ids::Silver;
use super::super::player_menu::ClanInvites;
use super::action::{Action as Call, Right};
use super::event::{Action, Event, Input, Refusal};
use super::founding::{Field, Form, Founding, Missing, Part, Terms};
use super::member::Clan;
use super::message::{Message, People, Standing};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Place {
    /// The window is locked: it asks as it opens. The server says nothing
    /// at the sign-in to who is in no clan.
    #[default]
    Unknown,
    None(Form),
    /// Both names were sent to be reserved, and the server has not answered.
    /// The game drops that request while the player waits for a match
    /// (0x273150), so all of the form can still be used.
    Reserving(Form),
    Founding(Founding),
    In(Box<Clan>),
}

#[derive(Default)]
pub(crate) struct Membership {
    /// The player's name.
    me: String,
    terms: Terms,
    place: Place,
}

impl Membership {
    /// The new state, and what is to be done then, in order.
    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Game(Message::TeamJoined) => vec![Action::ShowTeam],
            Event::Game(message) => {
                self.told(message);
                vec![]
            }
            Event::Account(name) => {
                self.me = name;
                if let Place::In(clan) = &mut self.place {
                    clan.roster.find_own(&self.me);
                }
                vec![]
            }
            Event::Notice => {
                self.refused();
                vec![]
            }
            Event::Input(input) => match self.calls(&input) {
                Ok(calls) => {
                    self.used(input);
                    calls.into_iter().map(Action::Call).collect()
                }
                Err(refusal) => vec![Action::Refused(refusal)],
            },
        }
    }

    // The game.

    fn told(&mut self, message: Message) {
        match message {
            Message::Standing(standing) => self.stands(standing),
            Message::Cost(price) => self.terms.price = price,
            // The first is how many of those asked agreed, which they say.
            Message::Ready { needed, .. } => self.terms.players = needed,
            // What `missing` says: the game makes these of the same answers
            // and sums (0x273BF0, 0x2A0F90).
            Message::MayReserve(_) | Message::MayRegister(_) | Message::Paid(_) => {}
            message => match (&mut self.place, message) {
                (Place::None(form) | Place::Reserving(form), message) => match message {
                    Message::NameChecked(answer) => form.name.checked(answer),
                    Message::TagChecked(answer) => form.tag.checked(answer),
                    // With no clan its parts are told as empty.
                    _ => {}
                },
                (Place::Founding(founding), message) => match message {
                    Message::Name { name, tag } => {
                        founding.name = name;
                        founding.tag = tag;
                    }
                    Message::People(People::Asked(asked)) => founding.asked = asked,
                    Message::Collected(silver) => founding.collected = silver,
                    _ => {}
                },
                (Place::In(clan), message) => clan.told(message, &self.me),
                (Place::Unknown, _) => {}
            },
        }
    }

    /// The first word on a clan. What the place carries follows it at once.
    fn stands(&mut self, standing: Standing) {
        let founds = |part, place| match place {
            Place::Founding(founding) => Place::Founding(Founding { part, ..founding }),
            _ => Place::Founding(Founding::new(part)),
        };
        let member = |leads, place| {
            let mut clan = match place {
                Place::In(clan) => clan,
                _ => Box::default(),
            };
            clan.leads(leads);
            Place::In(clan)
        };
        let place = std::mem::take(&mut self.place);
        self.place = match standing {
            // The game forgets with it what it asked of the two names, so
            // the form starts over, also as the window opens.
            Standing::None => Place::None(Form::default()),
            Standing::Founder => founds(Part::Founder, place),
            Standing::Invited => founds(Part::Helper, place),
            Standing::Member => member(false, place),
            Standing::Commander => member(true, place),
        };
    }

    fn refused(&mut self) {
        self.place = match std::mem::take(&mut self.place) {
            Place::Reserving(form) => Place::None(form),
            Place::In(mut clan) => {
                clan.refused();
                Place::In(clan)
            }
            place => place,
        };
    }

    // The player.

    /// The calls of an input, or why the server would refuse it: the one
    /// place that knows.
    fn calls(&self, input: &Input) -> Result<Vec<Call>, Refusal> {
        match (&self.place, input) {
            (_, Input::Open) => Ok(vec![Call::Opened]),
            (Place::Unknown, _) => Err(Refusal::OutOfPlace),
            (Place::None(form) | Place::Reserving(form), _) => form.calls(input),
            (Place::Founding(founding), _) => founding.calls(input, &self.me, self.terms),
            (Place::In(clan), _) => clan.calls(input, &self.me),
        }
    }

    /// What `calls` took.
    fn used(&mut self, input: Input) {
        self.place = match (std::mem::take(&mut self.place), input) {
            (place, Input::Open) => place,
            (Place::None(form) | Place::Reserving(form), input) => match input {
                Input::Name(text) => Place::None(Form {
                    name: Field::typed(text),
                    ..form
                }),
                Input::Tag(text) => Place::None(Form {
                    tag: Field::typed(text),
                    ..form
                }),
                Input::Reserve => Place::Reserving(form),
                _ => Place::None(form),
            },
            (Place::In(mut clan), input) => {
                clan.used(input);
                Place::In(clan)
            }
            (place, _) => place,
        };
    }

    // What is shown.

    pub fn place(&self) -> &Place {
        &self.place
    }

    pub fn terms(&self) -> Terms {
        self.terms
    }

    /// Whether a button is lit, and why not.
    pub fn may(&self, input: &Input) -> Result<(), Refusal> {
        self.calls(input).map(drop)
    }

    /// What Reserve waits for, or Register.
    pub fn missing(&self) -> Vec<Missing> {
        match &self.place {
            Place::None(form) | Place::Reserving(form) => form.missing(),
            Place::Founding(founding) => founding.missing(self.terms),
            Place::Unknown | Place::In(_) => vec![],
        }
    }

    /// The most that the stepper offers to pay, of the silver owned.
    pub fn payable(&self, owned: Silver) -> Silver {
        match &self.place {
            Place::Founding(founding) => founding.due(self.terms).min(owned),
            _ => Silver(0),
        }
    }

    /// Before the player's name in the top bar: a registered clan's.
    pub fn tag(&self) -> Option<&str> {
        match &self.place {
            Place::In(clan) => Some(&clan.tag),
            _ => None,
        }
    }

    /// An invite to a clan can be accepted. One can be declined always.
    pub fn may_join(&self) -> bool {
        match &self.place {
            Place::Unknown | Place::None(_) | Place::Reserving(_) => true,
            Place::Founding(_) | Place::In(_) => false,
        }
    }

    /// What the menu on a player offers.
    pub fn invites(&self) -> ClanInvites {
        let may = match &self.place {
            Place::Unknown | Place::None(_) | Place::Reserving(_) => false,
            Place::Founding(founding) => founding.part == Part::Founder,
            Place::In(clan) => clan.rights.has(Right::Invite),
        };
        if may {
            ClanInvites::Allowed
        } else {
            ClanInvites::NotAllowed
        }
    }
}
