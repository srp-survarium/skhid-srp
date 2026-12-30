//! The friends list without its picture: whom our server lists, and what
//! the list's window makes of them by its switches and its search field.
//!
//! The server sends a whole list at every change of it, so what the player
//! does to a friend changes nothing here until then. That is the menu's
//! (`player_menu`), on the row clicked.
use super::super::action::Action;
use super::super::invitations::message::Request;
use super::super::player_menu::Who;
use super::action::Action as Call;
use super::message::{Friend, Ignored, Message, Muted, Player, Presence};

/// What the window lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum List {
    Friends,
    Ignored,
}

/// The friends who are offline, in their list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Offline {
    Listed,
    Hidden,
}

/// What the field's text does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Search {
    /// It narrows the list. The glass is beside it.
    Narrows,
    /// The server looks for players by it. The list stays until they come.
    /// The cross is beside it from here on.
    Asked,
    /// These were found by it, and are what is listed.
    Found(Vec<Player>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The field holds this now.
    Text(String),
    /// Enter in the field, or the glass.
    Search,
    /// The cross.
    Cancel,
    List(List),
    Offline(Offline),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    /// Of players found only the answer to a search of this window: the
    /// call does not say whose it is. The squad's and the clan's boxes ask
    /// by the same one.
    Told(Message),
    Input(Input),
}

/// What stands over the rows below it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heading<'a> {
    /// The game's words of the first request.
    Requests(&'a str),
    Friends(Presence),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Row<'a> {
    Heading(Heading<'a>),
    Request(&'a Request),
    Friend(&'a Friend),
    Found(&'a Player),
    Ignored(&'a Ignored),
}

impl Row<'_> {
    /// Whom a right click on it opens the menu on.
    pub fn who(self) -> Option<Who> {
        Some(match self {
            Self::Heading(_) => return None,
            Self::Request(request) => Who::Asking {
                sender: request.sender.clone(),
            },
            Self::Friend(friend) => Who::Friend(friend.clone()),
            Self::Found(player) => Who::Found(player.clone()),
            Self::Ignored(ignored) => Who::Ignored(ignored.clone()),
        })
    }
}

#[derive(Debug)]
pub(crate) struct Friends {
    /// By where they are, then by name, capitals first.
    friends: Vec<Friend>,
    ignored: Vec<Ignored>,
    list: List,
    offline: Offline,
    text: String,
    search: Search,
}

impl Friends {
    pub fn new() -> Self {
        Self {
            friends: Vec::new(),
            ignored: Vec::new(),
            list: List::Friends,
            offline: Offline::Listed,
            text: String::new(),
            search: Search::Narrows,
        }
    }

    pub fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Told(message) => {
                self.told(message);
                Vec::new()
            }
            Event::Input(input) => self.used(input),
        }
    }

    fn told(&mut self, message: Message) {
        match message {
            Message::Friends(mut friends) => {
                friends.sort_by(|a, b| {
                    (a.presence, &a.player.name).cmp(&(b.presence, &b.player.name))
                });
                self.friends = friends;
            }
            Message::Ignored(ignored) => self.ignored = ignored,
            Message::Found(players) => match self.search {
                // The search was given up before its answer.
                Search::Narrows => {}
                Search::Asked | Search::Found(_) => self.search = Search::Found(players),
            },
        }
    }

    fn used(&mut self, input: Input) -> Vec<Action> {
        match input {
            Input::Text(text) => {
                self.text = text;
                self.search = Search::Narrows;
            }
            Input::Search => {
                if self.text.chars().count() < 3 {
                    return Vec::new();
                }
                if self.search == Search::Narrows {
                    self.search = Search::Asked;
                }
                return vec![Action::Friends(Call::Search(self.text.clone()))];
            }
            Input::Cancel => {
                self.text.clear();
                self.search = Search::Narrows;
            }
            Input::List(list) => {
                self.list = list;
                self.search = Search::Narrows;
            }
            Input::Offline(offline) => {
                self.offline = offline;
                self.search = Search::Narrows;
            }
        }
        Vec::new()
    }

    pub fn rows<'a>(&'a self, requests: &'a [Request]) -> Vec<Row<'a>> {
        let text = self.text.to_lowercase();
        let is_meant = |name: &str| name.to_lowercase().contains(&text);
        match (&self.search, self.list) {
            (Search::Found(players), _) => {
                let row = |player: &'a Player| {
                    let mut friends = self.friends.iter();
                    friends
                        .find(|friend| friend.player.account == player.account)
                        .map_or(Row::Found(player), Row::Friend)
                };
                players.iter().map(row).collect()
            }
            (Search::Narrows | Search::Asked, List::Ignored) => {
                let ignored = self.ignored.iter();
                ignored
                    .filter(|ignored| is_meant(&ignored.name))
                    .map(Row::Ignored)
                    .collect()
            }
            (Search::Narrows | Search::Asked, List::Friends) => {
                let mut rows = Vec::new();
                for request in requests.iter().filter(|request| is_meant(&request.sender)) {
                    if rows.is_empty() {
                        rows.push(Row::Heading(Heading::Requests(&request.text)));
                    }
                    rows.push(Row::Request(request));
                }
                let mut above = None;
                for friend in &self.friends {
                    let is_hidden =
                        self.offline == Offline::Hidden && friend.presence == Presence::Offline;
                    if is_hidden || !is_meant(&friend.player.name) {
                        continue;
                    }
                    if above != Some(friend.presence) {
                        above = Some(friend.presence);
                        rows.push(Row::Heading(Heading::Friends(friend.presence)));
                    }
                    rows.push(Row::Friend(friend));
                }
                rows
            }
        }
    }

    /// In the list's order.
    pub fn all(&self) -> &[Friend] {
        &self.friends
    }

    /// Those in the lobby or a match: the number on the bottom bar's button.
    pub fn online(&self) -> usize {
        let friends = self.friends.iter();
        friends
            .filter(|friend| friend.presence != Presence::Offline)
            .count()
    }

    /// By the name, which is all that a line of the chat, the ranking and a
    /// room give. Two players may have the same one.
    pub fn named(&self, name: &str) -> Option<&Friend> {
        self.friends
            .iter()
            .find(|friend| friend.player.name == name)
    }

    /// By the name, as `named`.
    pub fn muted(&self, name: &str) -> Option<Muted> {
        let ignored = self.ignored.iter().find(|ignored| ignored.name == name)?;
        Some(ignored.id.muted())
    }

    pub fn list(&self) -> List {
        self.list
    }

    pub fn offline(&self) -> Offline {
        self.offline
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn search(&self) -> &Search {
        &self.search
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::{AccountId, MessageId};
    use super::super::super::wire::tests::object;
    use super::*;
    use crate::Value;

    fn told(friends: &mut Friends, call: &str, rows: Vec<Value>) {
        let message = Message::parse(call, &[Value::List(rows)]).unwrap();
        assert_eq!(friends.apply(Event::Told(message)), []);
    }

    fn friend(account: u32, name: &str, status: u32) -> Value {
        object([
            ("id", account.into()),
            ("abbr", "".into()),
            ("name", name.into()),
            ("icon", 3u32.into()),
            ("status", status.into()),
        ])
    }

    fn found(account: u32, name: &str) -> Value {
        object([
            ("id", account.into()),
            ("name", name.into()),
            ("abbr", "VG".into()),
        ])
    }

    fn ignored(id: u32, name: &str) -> Value {
        object([
            ("id", id.into()),
            ("name", name.into()),
            ("icon", 3u32.into()),
        ])
    }

    /// The server's order: the oldest friend first.
    fn listed() -> Friends {
        let mut friends = Friends::new();
        let rows = [
            (1, "borderer", 2),
            (2, "Ally", 0),
            (3, "Мирный", 1),
            (4, "Zone", 0),
            (5, "ally of old", 0),
        ];
        let rows = rows.map(|(account, name, status)| friend(account, name, status));
        told(&mut friends, "set_friends_list", rows.to_vec());
        let rows = vec![ignored(6, "Muted"), ignored(0x8000_0007, "Masked")];
        told(&mut friends, "set_ignored_list", rows);
        friends
    }

    fn requests() -> Vec<Request> {
        let request = |id, sender: &str| Request {
            id: MessageId(id),
            sender: sender.to_owned(),
            text: "wants to be friends".to_owned(),
        };
        vec![request(12, "[VG] New"), request(9, "Allan")]
    }

    fn input(friends: &mut Friends, input: Input) -> Vec<Action> {
        friends.apply(Event::Input(input))
    }

    fn text(friends: &mut Friends, text: &str) {
        assert_eq!(input(friends, Input::Text(text.to_owned())), []);
    }

    fn search(text: &str) -> [Action; 1] {
        [Action::Friends(Call::Search(text.to_owned()))]
    }

    /// Headings by the key of their text, or the game's words.
    fn shown(friends: &Friends, requests: &[Request]) -> Vec<String> {
        let row = |row| match row {
            Row::Heading(Heading::Requests(text)) => format!("- {text}"),
            Row::Heading(Heading::Friends(presence)) => format!("- {}", presence.text()),
            Row::Request(request) => format!("{}?", request.sender),
            Row::Friend(friend) => friend.player.name.clone(),
            Row::Found(player) => format!("+{}", player.name),
            Row::Ignored(ignored) => format!("x{}", ignored.name),
        };
        friends.rows(requests).into_iter().map(row).collect()
    }

    #[test]
    fn friends_stand_by_where_they_are_and_requests_over_them() {
        let mut friends = listed();
        assert_eq!(
            shown(&friends, &requests()),
            [
                "- wants to be friends",
                "[VG] New?",
                "Allan?",
                "- friend_state_lobby",
                "Ally",
                "Zone",
                "ally of old",
                "- friend_state_game",
                "Мирный",
                "- friend_state_offline",
                "borderer",
            ]
        );
        assert_eq!(friends.online(), 4);
        input(&mut friends, Input::Offline(Offline::Hidden));
        assert_eq!(
            shown(&friends, &[]),
            [
                "- friend_state_lobby",
                "Ally",
                "Zone",
                "ally of old",
                "- friend_state_game",
                "Мирный",
            ]
        );
        // The switch is of the friends alone, and stays as it is.
        input(&mut friends, Input::List(List::Ignored));
        assert_eq!(shown(&friends, &requests()), ["xMuted", "xMasked"]);
        input(&mut friends, Input::List(List::Friends));
        assert_eq!(friends.offline(), Offline::Hidden);
        // The next list is the whole of it.
        told(&mut friends, "set_friends_list", vec![friend(4, "Zone", 1)]);
        assert_eq!(shown(&friends, &[]), ["- friend_state_game", "Zone"]);
    }

    #[test]
    fn a_text_narrows_whatever_is_listed() {
        let mut friends = listed();
        text(&mut friends, "aLL");
        let narrowed = [
            "- wants to be friends",
            "Allan?",
            "- friend_state_lobby",
            "Ally",
            "ally of old",
        ];
        assert_eq!(shown(&friends, &requests()), narrowed);
        text(&mut friends, "мир");
        assert_eq!(
            shown(&friends, &requests()),
            ["- friend_state_game", "Мирный"]
        );
        text(&mut friends, "mas");
        input(&mut friends, Input::List(List::Ignored));
        assert_eq!(shown(&friends, &requests()), ["xMasked"]);
        text(&mut friends, "");
        assert_eq!(shown(&friends, &requests()), ["xMuted", "xMasked"]);
    }

    #[test]
    fn players_found_stay_until_the_search_ends() {
        let mut friends = listed();
        text(&mut friends, "al");
        assert_eq!(input(&mut friends, Input::Search), []);
        assert_eq!(friends.search(), &Search::Narrows);

        text(&mut friends, "all");
        let narrowed = shown(&friends, &[]);
        assert_eq!(input(&mut friends, Input::Search), search("all"));
        assert_eq!(friends.search(), &Search::Asked);
        assert_eq!(shown(&friends, &[]), narrowed);
        // It may be asked again.
        assert_eq!(input(&mut friends, Input::Search), search("all"));
        let answer = || {
            [(21, "Tall"), (5, "ally of old"), (2, "Ally")]
                .map(|(account, name)| found(account, name))
                .to_vec()
        };
        told(&mut friends, "fill_players_search", answer());
        assert_eq!(
            shown(&friends, &requests()),
            ["+Tall", "ally of old", "Ally"]
        );

        // Ally goes offline and the found stay, Ally's row as it is now.
        let rows = vec![friend(2, "Ally", 2)];
        told(&mut friends, "set_friends_list", rows);
        assert_eq!(shown(&friends, &[]), ["+Tall", "+ally of old", "Ally"]);
        assert!(matches!(
            friends.rows(&[])[2],
            Row::Friend(friend) if friend.presence == Presence::Offline
        ));
        // Asked once more, they stay until the next ones come.
        assert_eq!(input(&mut friends, Input::Search), search("all"));
        assert_eq!(shown(&friends, &[]).len(), 3);
        told(&mut friends, "fill_players_search", vec![]);
        assert_eq!(shown(&friends, &[]), [""; 0]);

        for (end, left) in [
            (Input::Text("ally".to_owned()), "ally"),
            (Input::Cancel, ""),
            (Input::List(List::Friends), "all"),
            (Input::Offline(Offline::Listed), "all"),
        ] {
            text(&mut friends, "all");
            input(&mut friends, Input::Search);
            input(&mut friends, end);
            assert_eq!((friends.search(), friends.text()), (&Search::Narrows, left));
            // Its answer comes too late.
            told(&mut friends, "fill_players_search", answer());
            assert_eq!(shown(&friends, &[]), ["- friend_state_offline", "Ally"]);
        }
    }

    #[test]
    fn a_row_opens_the_menu_on_its_player() {
        let mut friends = listed();
        let waiting = &requests()[..1];
        let whose = |friends: &Friends| -> Vec<Option<Who>> {
            let rows = friends.rows(waiting);
            rows.into_iter().map(Row::who).collect()
        };
        text(&mut friends, "e");
        let rows = whose(&friends);
        assert_eq!(rows[0], None);
        let sender = "[VG] New".to_owned();
        assert_eq!(rows[1], Some(Who::Asking { sender }));
        assert_eq!(rows[2], None);
        assert!(matches!(&rows[3], Some(Who::Friend(zone)) if zone.player.account == AccountId(4)));
        input(&mut friends, Input::List(List::Ignored));
        text(&mut friends, "masked");
        assert!(matches!(
            &whose(&friends)[..],
            [Some(Who::Ignored(masked))] if masked.id.get() == 0x8000_0007
        ));
        input(&mut friends, Input::Search);
        told(
            &mut friends,
            "fill_players_search",
            vec![found(7, "Masked")],
        );
        assert!(matches!(
            &whose(&friends)[..],
            [Some(Who::Found(masked))] if masked.account == AccountId(7)
        ));
    }

    #[test]
    fn a_player_known_by_the_name_alone_is_looked_up() {
        let friends = listed();
        let account = |name| friends.named(name).map(|friend| friend.player.account);
        assert_eq!(account("Ally"), Some(AccountId(2)));
        assert_eq!(account("ally"), None);
        assert_eq!(friends.muted("Muted"), Some(Muted::Hidden));
        assert_eq!(friends.muted("Masked"), Some(Muted::Masked));
        assert_eq!(friends.muted("Ally"), None);
    }
}
