//! A box by its kind: what it carries, its buttons and what each does.
use super::super::ids::{DictId, MessageId};
use super::super::invitations::message::Invite;
use super::super::invitations::state::may_accept;
use super::super::notifications::notice::{NewLevel, NewRank};
use super::super::notifications::replay::Prompt;
use super::action::Action as Call;
use super::event::{Action, Around, Goods, Guest, Hold, Input, Press, Question, Range, Request};
use super::field::{ChangeName, Rename, Renamed};
use super::message::DailyBonus;
use super::words::{self, Button, Buttons, Label, Words};
use std::time::Duration;

/// A faction's new rank and what it opens in the shop.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Rank {
    pub rank: NewRank,
    /// Counted under them: `new_items_unlocked`.
    pub goods: Vec<DictId>,
    chosen: usize,
}

impl Rank {
    /// The one that is lit, and that the shop opens at.
    pub fn chosen(&self) -> Option<DictId> {
        self.goods.get(self.chosen).copied()
    }

    fn choose(&mut self, goods: Goods) {
        let place = match goods {
            Goods::Previous => self.chosen.checked_sub(1),
            Goods::Next => Some(self.chosen + 1),
            Goods::At(place) => Some(place),
        };
        if let Some(place) = place.filter(|&place| place < self.goods.len()) {
            self.chosen = place;
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Body<T> {
    /// The game's text. It hears of the OK when it gave an id: that of the
    /// maintenance (666) ends the game (0x28CC70).
    Told {
        id: Option<MessageId>,
        text: String,
    },
    /// The lobby's own.
    Notice(Words),
    /// The game's question. It acts on a yes alone (0x2A2BA0).
    Asked {
        id: MessageId,
        text: String,
    },
    Question(Question<T>),
    Rename(Rename),
    ChangeName(ChangeName),
    /// Its only button is the cross.
    DailyBonus(DailyBonus),
    /// A squad's text stands over the sender, a clan's and a team's under it.
    Invite(Invite),
    Rank(Rank),
    Level(NewLevel),
    Replay(Prompt),
    Range(Range),
    Guest {
        guest: Guest,
        hold: Hold,
    },
}

/// When a box asked for comes up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Manner {
    InTurn,
    /// Over the one that is up, which comes back.
    AtOnce,
}

impl<T> From<Request<T>> for Body<T> {
    fn from(request: Request<T>) -> Self {
        match request {
            Request::Notice(words) => Self::Notice(words),
            Request::Question(question) => Self::Question(question),
            Request::Rename { what, name } => Self::Rename(Rename::new(what, name)),
            Request::ChangeName { name, price } => Self::ChangeName(ChangeName::new(name, price)),
            Request::Invite(invite) => Self::Invite(invite),
            Request::Rank { rank, goods } => Self::Rank(Rank {
                rank,
                goods,
                chosen: 0,
            }),
            Request::Level(level) => Self::Level(level),
            Request::Guest(guest) => Self::Guest {
                guest,
                hold: Hold::Free,
            },
        }
    }
}

fn opens(invite: &Invite, around: Around<'_>) -> bool {
    may_accept(invite.group, around.squad, around.team, around.clan)
}

impl<T> Body<T> {
    /// What the player asked for by a press comes at once.
    pub(super) fn manner(&self) -> Manner {
        match self {
            Self::Question(_)
            | Self::Invite(_)
            | Self::Replay(_)
            | Self::Range(_)
            | Self::Guest { .. } => Manner::AtOnce,
            Self::Told { .. }
            | Self::Notice(_)
            | Self::Asked { .. }
            | Self::Rename(_)
            | Self::ChangeName(_)
            | Self::DailyBonus(_)
            | Self::Rank(_)
            | Self::Level(_) => Manner::InTurn,
        }
    }

    /// It is heard as it is asked for, also when it has to wait. A plain
    /// text makes no sound.
    pub(super) fn is_heard(&self) -> bool {
        !matches!(self, Self::Told { .. } | Self::Notice(_))
    }

    /// The box after it, `None` when it closed, and what is to be done.
    pub(super) fn used(
        mut self,
        input: Input,
        around: Around<'_>,
    ) -> (Option<Self>, Vec<Action<T>>) {
        match input {
            Input::Press(press) => return self.pressed(press, around),
            Input::Enter => return self.pressed(Press::Accept, around),
            Input::Escape => {
                let press = self.escape();
                return self.pressed(press, around);
            }
            Input::Text(text) => match &mut self {
                Self::Rename(rename) => rename.typed(text),
                Self::ChangeName(change) => change.typed(text, around.now),
                _ => {}
            },
            Input::Goods(goods) => {
                if let Self::Rank(rank) = &mut self {
                    rank.choose(goods);
                }
            }
        }
        (Some(self), vec![])
    }

    /// Esc is the box's own close, and the only button of a plain text.
    fn escape(&self) -> Press {
        match self {
            Self::Told { .. } | Self::Notice(_) => Press::Accept,
            Self::Invite(_) => Press::PutAway,
            _ => Press::Cancel,
        }
    }

    fn pressed(self, press: Press, around: Around<'_>) -> (Option<Self>, Vec<Action<T>>) {
        use Press::{Accept, Cancel, PutAway};
        let done = match (self, press) {
            (Self::Told { id, .. }, Accept) => {
                Vec::from_iter(id.map(|id| Action::Call(Call::Seen(id))))
            }
            (Self::Asked { id, .. }, Accept | Cancel) => {
                let yes = press == Accept;
                vec![Action::Call(Call::Answer { id, yes })]
            }
            (Self::Question(question), Accept) => vec![Action::Answer(question.on_yes)],
            (Self::Question(question), Cancel) => {
                Vec::from_iter(question.on_no.map(Action::Answer))
            }
            (Self::Rename(rename), Accept) if rename.is_good() => vec![Action::Rename {
                name: rename.text().to_owned(),
                what: rename.what,
            }],
            (Self::ChangeName(change), Accept) if change.is_good(around.silver) => {
                vec![Action::Call(Call::ChangeName(change.text().to_owned()))]
            }
            (Self::Invite(invite), Accept) if opens(&invite, around) => {
                let id = invite.id;
                vec![Action::AnswerInvite { id, accept: true }]
            }
            (Self::Invite(invite), Cancel) => {
                let id = invite.id;
                vec![Action::AnswerInvite { id, accept: false }]
            }
            (Self::Rank(rank), Accept) => vec![Action::Shop {
                faction: rank.rank.faction,
                item: rank.chosen(),
            }],
            (Self::Level(_), Accept) => vec![Action::Character],
            // The prompt that follows is the notifications' to tell.
            (Self::Replay(prompt), Accept) => {
                return (Some(Self::Replay(prompt)), vec![Action::AcceptReplay]);
            }
            (Self::Replay(_), Cancel) => vec![Action::CloseReplay],
            // It has no other button, so Enter is this one too.
            (Self::Range(_), Accept | Cancel) => vec![Action::CancelRange],
            (Self::Guest { guest, hold }, Accept) => {
                return (
                    Some(Self::Guest { guest, hold }),
                    vec![Action::Enter(guest)],
                );
            }
            (
                Self::Guest {
                    guest,
                    hold: Hold::Free,
                },
                Cancel,
            ) => vec![Action::Closed(guest)],
            (Self::Notice(_) | Self::DailyBonus(_), Accept)
            | (
                Self::Rename(_)
                | Self::ChangeName(_)
                | Self::DailyBonus(_)
                | Self::Rank(_)
                | Self::Level(_),
                Cancel,
            )
            | (Self::Invite(_), PutAway) => vec![],
            // It has no such button, or a grey one.
            (body, _) => return (Some(body), vec![]),
        };
        (None, done)
    }

    /// A match closes it. Nothing is answered, but another part's box is
    /// gone for that part too.
    pub(super) fn interrupted(self, around: Around<'_>) -> (Option<Self>, Vec<Action<T>>) {
        match self {
            Self::Replay(_) | Self::Range(_) | Self::Guest { .. } => {
                self.pressed(Press::Cancel, around)
            }
            _ => (None, vec![]),
        }
    }

    /// The text of the box, or its first line. The rest is in what it
    /// carries. `None` when the text is a guest's.
    pub(super) fn words(&self, now: Duration) -> Option<Words> {
        Some(match self {
            Self::Told { text, .. } | Self::Asked { text, .. } => Words::Said(text.clone()),
            Self::Notice(words) => words.clone(),
            Self::Question(question) => question.text.clone(),
            Self::Rename(rename) => Words::Key(match rename.what {
                Renamed::Kit(_) => "profile_rename_label",
                Renamed::Item { .. } | Renamed::Loadout(_) => "change",
            }),
            Self::ChangeName(_) => Words::Key("change_name_label"),
            Self::DailyBonus(_) => Words::Key("daily_bonus_label"),
            Self::Invite(invite) => Words::Said(invite.text.clone()),
            Self::Rank(rank) => Words::Said(rank.rank.text.clone()),
            Self::Level(_) => Words::Key("new_level_reached"),
            Self::Replay(prompt) => words::replay(*prompt, now),
            Self::Range(Range::Preparing) => Words::Key("st_srp_range_preparing"),
            Self::Range(Range::Ended(why)) => Words::Key(why),
            Self::Guest { .. } => return None,
        })
    }

    pub(super) fn buttons(&self, around: Around<'_>) -> Buttons {
        let (accept, lit, cancel) = match self {
            Self::Told { .. } | Self::Notice(_) => (Some(Label::Ok), true, None),
            Self::Asked { .. } => (
                Some(Label::Capitals("ok")),
                true,
                Some(Label::Capitals("cancel")),
            ),
            Self::Question(question) => (Some(question.yes), true, Some(question.no)),
            Self::Rename(rename) => (
                Some(Label::Key("ok")),
                rename.is_good(),
                Some(Label::Key("cancel")),
            ),
            Self::ChangeName(change) => (
                Some(Label::Key("change")),
                change.is_good(around.silver),
                Some(Label::Key("cancel")),
            ),
            Self::Invite(invite) => (
                Some(Label::Key("confirm")),
                opens(invite, around),
                Some(Label::Key("cancel")),
            ),
            Self::Rank(_) => (
                Some(Label::Key("goto_shop")),
                true,
                Some(Label::Key("close")),
            ),
            Self::Level(_) => (
                Some(Label::Open("character")),
                true,
                Some(Label::Key("close")),
            ),
            Self::Replay(prompt) => (
                matches!(prompt, Prompt::Ready { .. })
                    .then_some(Label::Key("st_srp_replay_download")),
                true,
                Some(Label::Key("st_srp_replay_close")),
            ),
            Self::Range(Range::Preparing) => (None, true, Some(Label::Capitals("cancel"))),
            Self::Range(Range::Ended(_)) => (None, true, Some(Label::Key("close"))),
            Self::DailyBonus(_) | Self::Guest { .. } => (None, true, None),
        };
        Buttons {
            accept: accept.map(|label| Button { label, lit }),
            cancel: cancel.map(|label| Button { label, lit: true }),
        }
    }
}

impl<T: PartialEq> Body<T> {
    /// It is the older box anew, which goes.
    pub(super) fn replaces(&self, old: &Self) -> bool {
        match (self, old) {
            (
                Self::Told { id: Some(new), .. } | Self::Asked { id: new, .. },
                Self::Told { id: Some(old), .. } | Self::Asked { id: old, .. },
            ) => new == old,
            (Self::Question(new), Self::Question(old)) => new == old,
            (Self::Invite(new), Self::Invite(old)) => new.id == old.id,
            (Self::Rank(new), Self::Rank(old)) => new.rank == old.rank,
            (Self::Guest { guest: new, .. }, Self::Guest { guest: old, .. }) => new == old,
            (Self::ChangeName(_), Self::ChangeName(_))
            | (Self::DailyBonus(_), Self::DailyBonus(_))
            | (Self::Replay(_), Self::Replay(_))
            | (Self::Range(_), Self::Range(_)) => true,
            _ => false,
        }
    }
}
