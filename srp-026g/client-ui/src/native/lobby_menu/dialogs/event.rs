//! What happens to the boxes, and what they want done then.
//!
//! `T` is what the lobby does at an answer to a question of its own: the
//! event of the part that asked. The shell has one type for all of them.
use super::super::action::Sound;
use super::super::clan::message::Standing;
use super::super::ids::{DictId, Faction, MessageId, Silver};
use super::super::invitations::message::Invite;
use super::super::notifications::notice::{NewLevel, NewRank};
use super::super::notifications::replay::Prompt;
use super::super::squad::message::Lead;
use super::super::squad::state::Squad;
use super::action;
use super::field::Renamed;
use super::message::Message;
use super::words::{Label, Words};
use std::time::Duration;

/// What the boxes read of the lobby around them.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    /// As the top bar shows it, with what is bought and not answered yet.
    /// `None` before the sign-in.
    pub silver: Option<Silver>,
    pub squad: &'a Squad,
    /// Who leads the player's team of the clan.
    pub team: Option<Lead>,
    pub clan: Standing,
    /// The movie's clock.
    pub now: Duration,
}

/// A button of a box. One it does not have, or that is grey, does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Press {
    /// The left one: OK, Yes, Accept, Download.
    Accept,
    /// The right one, or the cross.
    Cancel,
    /// An invitation's own: it waits on in the list.
    PutAway,
}

/// Among the goods a new rank opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Goods {
    Previous,
    Next,
    At(usize),
}

/// What the player did to the box that is up.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    Press(Press),
    /// Enter was let go, and no button had the focus to take it. Not its
    /// press: a held key repeats that, and would answer the next box too.
    Enter,
    /// `shell::message::Message::Escape`, when no menu, transient window or
    /// text field took it. The key itself comes to the movie too, while a
    /// text field has the keys, whose it is, and over and over while it is
    /// held (0x26CB80). None of those is this: one press closes one box.
    Escape,
    /// The box's field holds this now.
    Text(String),
    Goods(Goods),
}

/// The box of the shooting range's launch, of `ui_model::range::Action`:
/// `Ask` is `Preparing`, `Explain` is `Ended`, `Close` is none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Range {
    Preparing,
    /// Why, by its key.
    Ended(&'static str),
}

/// A box with another part's state inside.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Guest {
    Buy,
    Sell,
    /// A stack put into a slot.
    MoveStack,
    /// Another modification for an item.
    Modification,
    /// A player's kits.
    Player,
}

/// Whether a guest's box can be left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hold {
    Free,
    /// A modification is paid for and not chosen: neither Esc nor a match
    /// closes it.
    Held,
}

/// Asked before it is done.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Question<T> {
    pub text: Words,
    /// Under the text: what a yes gives or takes.
    pub silver: Option<Silver>,
    pub yes: Label,
    pub no: Label,
    pub on_yes: T,
    /// Mostly nobody waits for a no.
    pub on_no: Option<T>,
}

/// A box that a part of the lobby wants.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Request<T> {
    /// With an OK.
    Notice(Words),
    Question(Question<T>),
    Rename {
        what: Renamed,
        /// The own name, empty when it has the stock one.
        name: String,
    },
    /// `top_bar::event::Action::ChangeName`, with `Account::name`.
    ChangeName {
        name: String,
        price: Silver,
    },
    /// An invite of the strip was pressed.
    Invite(Invite),
    /// `notifications::event::Action::Rank`, once the shop knows its goods.
    Rank {
        rank: NewRank,
        goods: Vec<DictId>,
    },
    /// `notifications::event::Action::Level`.
    Level(NewLevel),
    Guest(Guest),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event<T> {
    /// The game's own boxes. A `Tell` may be a refusal of something asked,
    /// and does not say of what: the clan (`Event::Notice`) and the results
    /// (`Event::Refused`) hear of it too.
    Told(Message),
    Ask(Request<T>),
    /// `Notifications::prompt`, whenever it may have changed.
    Replay(Option<Prompt>),
    Range(Option<Range>),
    Hold(Guest, Hold),
    /// The guest's part is done with its box.
    Done(Guest),
    /// The results are up. Boxes wait, but for what is asked over them and
    /// the game's own texts.
    ResultsOpened,
    ResultsClosed,
    /// A match is found, or loads: the box that is up closes without an
    /// answer, and the next one comes.
    Match,
    /// The movie's clock moved.
    Clock,
    Input(Input),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action<T> {
    /// A call of the game.
    Call(action::Action),
    Sound(Sound),
    /// A box came up: the transient windows close, and it has the keys.
    Opened,
    /// Of a `Question`, for the part that asked.
    Answer(T),
    /// For the kits' part or the items'. An empty name is the stock one
    /// again.
    Rename {
        what: Renamed,
        name: String,
    },
    /// `invitations::state::Event::Answer`.
    AnswerInvite {
        id: MessageId,
        accept: bool,
    },
    /// The shop's window, at this of the faction's goods.
    Shop {
        faction: Faction,
        item: Option<DictId>,
    },
    /// The character's window.
    Character,
    /// `notifications::event::Input::Accept`. What the prompt is then comes
    /// back by `Event::Replay`.
    AcceptReplay,
    /// Their `Input::ClosePrompt`.
    CloseReplay,
    /// `ui_model::range::Event::Cancel`.
    CancelRange,
    /// Enter in a guest's box, whose part says when it is `Done`.
    Enter(Guest),
    /// A guest's box was left.
    Closed(Guest),
}
