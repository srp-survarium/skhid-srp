//! Who waits for the answer to a search.
use super::super::action::Action as Call;
use super::super::friends::action::Action as Friends;
use super::super::friends::message::Player;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Asker {
    /// The friends list, by its `friends::action::Action::Search`.
    Friends,
    Squad,
    /// Who founds a clan.
    Founding,
    Clan,
    /// The clan's team.
    Team,
}

/// Of three letters at least: the game sends no shorter one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ask {
    pub by: Asker,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    Ask(Ask),
    /// `friends::message::Message::Found`.
    Found(Vec<Player>),
    /// The end of a sign-in, `kits::message::Mark::Reset`: nothing asked
    /// before it is answered any more.
    SignedIn,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    /// A call of the game.
    Call(Call),
    Found {
        by: Asker,
        players: Vec<Player>,
    },
}

/// The server answers every search, in their order (`social.rs`,
/// `FindPlayers`).
#[derive(Default, Debug)]
pub(crate) struct Searches {
    /// The oldest first.
    asked: VecDeque<Asker>,
}

impl Searches {
    pub fn apply(&mut self, event: Event) -> Option<Action> {
        match event {
            Event::Ask(Ask { by, text }) => {
                self.asked.push_back(by);
                Some(Action::Call(Call::Friends(Friends::Search(text))))
            }
            Event::Found(players) => {
                let by = self.asked.pop_front()?;
                // One that has asked again waits for that answer.
                let is_last = !self.asked.contains(&by);
                is_last.then_some(Action::Found { by, players })
            }
            Event::SignedIn => {
                self.asked.clear();
                None
            }
        }
    }
}
