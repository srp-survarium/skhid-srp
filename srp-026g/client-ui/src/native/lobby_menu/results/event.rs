//! What happens to the results, and what they want done then.
use super::super::ids::MatchId;
use super::super::item::Prize;
use super::super::notifications::notice::PastMatch;
use super::super::player_menu::Who;
use super::super::rooms::event::Who as Listed;
use super::super::rooms::state::Rooms;
use super::action::CardUse;
use super::card::Cards;
use super::listing::PlayerId;
use super::message::{Message, Report, Spent};
use chrono::NaiveTime;

/// What the player did. Any may come at any time: what cannot be done then
/// does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The window's Close, Esc, or another tab of the top menu.
    Close,
    /// The card's slot.
    Card,
    /// The button beside it, which buys cards to keep.
    BuyCards,
    Row(PlayerId),
    /// The second press of a pair on a row.
    Look(PlayerId),
    /// A right click on a row.
    Menu(PlayerId),
}

/// What became of `Action::UseCard`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardCall {
    Sent,
    /// The buy that brought the card made none, or a sign-in came first.
    Dropped,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    /// The match is over, and its report is on the way.
    Over,
    /// The same of the shooting range, which makes no report.
    RangeOver,
    Report {
        report: Box<Report>,
        /// Whether the server takes a card for it: `Rooms::takes_drop_card`.
        takes_card: bool,
        at: NaiveTime,
    },
    /// Told with every inventory. Only the last before a report is of its
    /// match.
    Spent(Vec<Spent>),
    /// A press on the match's line, in History or as it came up.
    Reopen(MatchId),
    /// The inventory changed: the cards in it as it is shown, one that is
    /// bought and not answered yet among them.
    Cards(Option<Cards>),
    /// The buy dialog's yes to `CardFor::Match`.
    CardBought(MatchId),
    CardCall(CardCall),
    /// The game's box with a text. It does not say what is refused.
    Refused,
    /// What the card used gave.
    Card(Prize),
    /// The end of a sign-in, `kits::message::Mark::Reset`: nothing asked
    /// before it is answered any more.
    SignedIn,
    Input(Input),
}

impl Event {
    /// A call of the game, with what the lobby knows as it comes.
    pub fn told(message: Message, rooms: &Rooms, at: NaiveTime) -> Self {
        match message {
            Message::Open => Self::Over,
            Message::Report(report) => Self::Report {
                report,
                takes_card: rooms.takes_drop_card(),
                at,
            },
            Message::Spent(spent) => Self::Spent(spent),
            Message::Card(prize) => Self::Card(prize),
        }
    }
}

/// What a card is bought for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardFor {
    Keeping,
    /// To be used on this match as soon as it comes. Its yes is
    /// `Event::CardBought`; a no is told to nobody.
    Match(MatchId),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// `close_victory_screen`.
    Close,
    /// `use_drop_card`. A card just bought has no number of the server's
    /// yet, so this goes the way of every call that names an item of the
    /// account (`docs/notes/lobby-prediction.md`): sent now, held until the
    /// buy's answer, or dropped. `Event::CardCall` says which it was.
    UseCard(CardUse),
    /// The buy dialog, for one drop card.
    BuyCard(CardFor),
    /// The window of that player's kits. It asks for one player at a time.
    Information(Listed),
    /// The menu on that player.
    Menu(Who),
    /// A line for the notifications: their `Event::Match`.
    Match(PastMatch),
    /// Over every window: the notifications' `Event::ResultsOpened`. Dialogs
    /// wait, but the game's box with a text is drawn over them.
    Opened,
    /// Their `Event::ResultsClosed`.
    Closed,
}
