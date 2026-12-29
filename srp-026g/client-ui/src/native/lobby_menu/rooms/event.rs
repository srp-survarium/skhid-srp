//! What happens to the rooms' window, and what it wants done then.
use super::super::ids::AccountId;
use super::form::{Change, Digits};
use super::list::{FriendRoom, Step};
use super::members::Place;
use super::message::Answer;
use super::own::CardPlace;
use super::terms::Grade;
use super::wire::{Ask, Create};
use ui_model::rooms::Key;

/// What the loadouts say of going into a room. The loadouts' part reads it
/// from the server's list (`docs/notes/presets.md`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) enum Loadouts {
    /// Not told yet: every button is grey, without a reason.
    #[default]
    Unknown,
    /// The kits can play.
    Ready,
    /// No room is entered or made shortly before one.
    Maintenance,
    /// The kits cannot play. These other loadouts can, and a room's cap may
    /// let one of them in.
    Unfit { others: Vec<Grade> },
}

/// Only a squad's leader goes into a room, and takes the other along.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Squad {
    #[default]
    NoneOrLeader,
    Soldier,
}

/// What the lobby around the window is told by the game.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Lobby {
    /// `set_account_name`, at every sign-in and more often.
    Account(String),
    /// `set_equipment_level`.
    Grade(Grade),
    /// `set_play_button_enabled`. From the first one on the game takes the
    /// movie's calls.
    Play(bool),
    Loadouts(Loadouts),
    Squad(Squad),
    /// `show_victory_screen`.
    MatchOver,
}

/// The two tabs of a member's window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    MyRoom,
    AllRooms,
}

/// Which match a room is made for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Make {
    Open,
    /// Its match starts as soon as it is made.
    PlayNow,
}

/// What the player did. A greyed control says nothing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The top menu's tab was chosen.
    Open,
    /// The cross, or another window of the lobby opened.
    Hide,
    /// Esc, or the game's own close: the offer's Exit, else the window's.
    Escape,
    /// The lobby's Play button, whatever it says now.
    Play,
    /// "Player vs Bots" of the match settings.
    NewWithBots,
    /// A friend's menu opened: which friends are in a room.
    AskFriends,
    /// Its "Join room" or "Queue for room".
    JoinFriend(FriendRoom),
    Tab(Tab),
    List(ListInput),
    Room(RoomInput),
    Create(CreateInput),
    Offer(OfferInput),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ListInput {
    /// A row pressed. The second press of a pair joins.
    Row(Key),
    /// Up or Down, while no other field has the keys.
    Step(Step),
    /// Enter, or the button: into the chosen room, or out of its queue.
    Join,
    New,
    /// The PIN's field holds this now.
    Pin(Digits),
    /// A right click on a member of the chosen room.
    Member(Place),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RoomInput {
    Leave,
    Start,
    JoinMatch,
    /// To the room of a lower cap.
    Switch,
    Vote(CardPlace),
    Kick(Place),
    /// To the other team.
    Move(Place),
    Member(Place),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CreateInput {
    Back,
    Make(Make),
    Change(Change),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OfferInput {
    /// Go on with the kits as they are.
    AsIs,
    /// Put the loadout on first. Without one: to the lobby, to change.
    Switch,
    Exit,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    Answer(Answer),
    Lobby(Lobby),
    Input(Input),
    /// The movie's clock moved.
    Clock,
}

/// Whose menu a right click opens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Who {
    pub name: String,
    pub asked: AskedBy,
}

/// How `victory_screen_request_player_data` names a player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AskedBy {
    /// 0xFFFFFF02.
    Account(AccountId),
    /// 0xFFFFFF04: a place of the own room, with its list's check.
    RoomPlace(u32),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Ask(Ask),
    Create(Create),
    /// A press on what is no button of the game's: those click themselves.
    Click,
    /// Ten seconds are left of the vote. Heard with the window hidden too.
    Alert,
    /// On top of the lobby, and its tab lit. Not under the results: they
    /// close when the top menu's tab changes, so it follows as they do.
    Opened,
    Closed,
    /// The chat's tab of the player's room. The chat asks for nothing: its
    /// lines are asked for right after.
    ChatOpened,
    ChatClosed,
    Friends(Vec<FriendRoom>),
    Menu(Who),
    /// The keys go to the PIN's field of the chosen room.
    TypePin,
    Scroll(Scroll),
    /// A second of the window's clock: the times it shows move on.
    Second,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Scroll {
    Top,
    /// As far as this room's row needs.
    To(Key),
}
