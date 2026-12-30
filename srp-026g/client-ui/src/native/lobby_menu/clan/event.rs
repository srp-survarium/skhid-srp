//! What happens to the player's clan, and what is wanted then.
use super::super::ids::{AccountId, Silver};
use super::action::{self, Right, Team};
use super::message::{Message, RankId};

/// What is done to the chosen member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Deed {
    /// A rank up. The leader's deputy becomes the leader by it: the game
    /// asks first.
    Promote,
    Demote,
    /// The game asks first.
    Kick,
}

/// The two pages of a leader's window. A member has the first alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Page {
    #[default]
    Members,
    Settings,
}

/// What the player did. Any may come at any time: what cannot be done then
/// changes nothing and is answered with its `Refusal`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The clan's window opened.
    Open,

    // In no clan.
    /// The name's field holds this now. Every change is told.
    Name(String),
    /// The same of the short name.
    Tag(String),
    /// "Open an account": the two names are the player's from then on.
    Reserve,

    // While a clan is founded.
    Pay(Silver),
    Register,

    // There and in a clan.
    Invite(String),
    /// Out of the clan. Its leader or founder ends it. The game asks first.
    Leave,

    // In a clan.
    /// A member's row.
    Choose(AccountId),
    /// To the member chosen.
    Do(Deed),
    /// The daily message's field holds this now.
    Daily(String),
    Team(Team),

    // Its leader's settings.
    Page(Page),
    /// A rank's row.
    Rank(RankId),
    /// A right's check box, of the rank chosen.
    Toggle(Right),
    /// "Add rank": its name is typed next.
    NewRank,
    RankName(String),
    /// The rank chosen.
    RemoveRank,

    /// Sends all that is typed and ticked.
    Confirm,
    /// Drops it.
    Cancel,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Game(Message),
    /// `set_account_name`.
    Account(String),
    /// The game showed a text with OK and no id (`Tell` of `dialogs`). So
    /// it tells that the server refused, and it does not say what
    /// (0x21DD6F).
    Notice,
    Input(Input),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// A call of the game.
    Call(action::Action),
    /// Nothing is sent: the server would refuse it.
    Refused(Refusal),
    /// An invite to the clan's team was accepted: the clan match is chosen
    /// under Play, and the team's window opens.
    ShowTeam,
}

/// Why something cannot be done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refusal {
    /// The player is in another place: only who is in no clan founds one.
    OutOfPlace,
    /// Something is `missing` to found the clan.
    Incomplete,
    /// It is the clan's leader's, its founder's or its team's commander's.
    NotLeader,
    /// The own rank has not this right.
    NoRight(Right),
    /// It is the player.
    Oneself,
    /// Of the player's rank, or above.
    NotBelow,
    /// It would make them the player's equal.
    Equal,
    /// Of the lowest rank already.
    Lowest,
    /// The leader's rank has every right, and a default rank stays.
    Fixed,
    /// There is no room for one more.
    Full,
    /// Of the clan already, or of its team.
    AlreadyIn,
    /// The team has its commander.
    Led,
    /// Nothing is chosen, typed or owed, or there is no such one.
    Nothing,
}
