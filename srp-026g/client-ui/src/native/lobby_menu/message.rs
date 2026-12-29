//! The game's calls into the lobby, parsed once: a variant a part, whose
//! own file reads its calls. A part's package adds to that file alone.
use super::ids::MessageId;
use super::wire::{Fields, Kind, nonzero, one, text};
use super::{
    account, cards, catalogue, chat, clan, dialogs, factions, friends, inventory, invitations,
    kits, loading, matchmaking, missions, notifications, player_info, players, range, ranking,
    results, rooms, shell, shop, skills, squad, top_bar, workshop,
};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Shell(shell::message::Message),
    Account(account::message::Message),
    TopBar(top_bar::message::Message),
    Matchmaking(matchmaking::message::Message),
    Loading(loading::message::Message),
    Dialogs(dialogs::message::Message),
    Notifications(notifications::message::Message),
    Invitations(invitations::message::Message),
    Results(results::message::Message),
    Missions(missions::message::Message),
    Factions(factions::message::Message),
    Players(players::message::Message),
    PlayerInfo(player_info::message::Message),
    Cards(cards::message::Message),
    Chat(chat::message::Message),
    Friends(friends::message::Message),
    Squad(squad::message::Message),
    Clan(clan::message::Message),
    Rooms(rooms::message::Answer),
    Range(range::message::Message),
    Catalogue(catalogue::message::Message),
    Inventory(inventory::message::Message),
    Shop(shop::message::Message),
    Kits(kits::message::Message),
    Workshop(workshop::message::Message),
    Skills(skills::message::Message),
    /// Sent in a normal session, and nothing to do.
    Nothing,
}

type Parse = fn(&str, &[Value]) -> Reply<Message>;

/// The parts whose calls are told by their name.
const PARTS: [Parse; 24] = [
    |name, args| shell::message::Message::parse(name, args).map(Message::Shell),
    |name, args| account::message::Message::parse(name, args).map(Message::Account),
    |name, args| top_bar::message::Message::parse(name, args).map(Message::TopBar),
    |name, args| matchmaking::message::Message::parse(name, args).map(Message::Matchmaking),
    |name, args| loading::message::Message::parse(name, args).map(Message::Loading),
    |name, args| dialogs::message::Message::parse(name, args).map(Message::Dialogs),
    |name, args| notifications::message::Message::parse(name, args).map(Message::Notifications),
    |name, args| invitations::message::Message::parse(name, args).map(Message::Invitations),
    |name, args| results::message::Message::parse(name, args).map(Message::Results),
    |name, args| missions::message::Message::parse(name, args).map(Message::Missions),
    |name, args| factions::message::Message::parse(name, args).map(Message::Factions),
    |name, args| players::message::Message::parse(name, args).map(Message::Players),
    |name, args| player_info::message::Message::parse(name, args).map(Message::PlayerInfo),
    |name, args| cards::message::Message::parse(name, args).map(Message::Cards),
    |name, args| chat::message::Message::parse(name, args).map(Message::Chat),
    |name, args| friends::message::Message::parse(name, args).map(Message::Friends),
    |name, args| squad::message::Message::parse(name, args).map(Message::Squad),
    |name, args| clan::message::Message::parse(name, args).map(Message::Clan),
    |name, args| catalogue::message::Message::parse(name, args).map(Message::Catalogue),
    |name, args| inventory::message::Message::parse(name, args).map(Message::Inventory),
    |name, args| shop::message::Message::parse(name, args).map(Message::Shop),
    |name, args| kits::message::Message::parse(name, args).map(Message::Kits),
    |name, args| workshop::message::Message::parse(name, args).map(Message::Workshop),
    |name, args| skills::message::Message::parse(name, args).map(Message::Skills),
];

/// Calls of things that are gone: gold, premium, repair, the tutorial and
/// its highlights. The movie never had the last three functions, whose
/// calls the host lets pass.
const NOTHING: [(&str, &[Kind]); 15] = {
    use Kind::{Flag, List, Text, Uint};
    [
        ("clean_highlight", &[]),
        ("set_autobuy", &[Uint]),
        ("set_premium_exchange_rate", &[Uint]),
        ("set_premium_state", &[Uint, Text]),
        ("set_premium_store", &[List]),
        ("set_profile_cost", &[Uint]),
        ("set_reroll_cost", &[Uint, Uint]),
        ("set_tutorial_rewards", &[List]),
        ("setup_item_craft_chances", &[List]),
        ("setup_item_craft_prices_premium", &[List]),
        ("show_notes_tutorial_link", &[Flag, Uint]),
        ("show_squad", &[Flag]),
        ("add_chat_recent", &[Text]),
        ("set_fps", &[Uint]),
        ("set_viewport", &[Uint, Uint]),
    ]
};

impl Message {
    /// A call by its path under the root. A name the game never calls is no
    /// method of this screen, and a known one with other arguments is a
    /// fault of the sender.
    pub fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        match path {
            "ranking_set_data" => return ranking::route(args),
            "add_important_message" => return Self::important(&Fields::of(one(args)?)?),
            "show_system_message" => return Self::system(args),
            _ => {}
        }
        for parse in PARTS {
            match parse(path, args) {
                Err(Fault::UnknownMethod) => {}
                answer => return answer,
            }
        }
        match NOTHING.iter().find(|(name, _)| *name == path) {
            Some((_, kinds)) if Kind::are(kinds, args) => Ok(Self::Nothing),
            Some(_) => Err(Fault::Argument),
            None => Err(Fault::UnknownMethod),
        }
    }

    /// What the game and the players tell, by its type.
    fn important(row: &Fields<'_>) -> Reply<Self> {
        use invitations::message::{Invitation, Kind};
        use notifications::message::Message as Notification;
        let invitation = |kind| {
            Invitation::read(kind, row)
                .map(invitations::message::Message::Received)
                .map(Self::Invitations)
        };
        match row.uint("type")? {
            0 => invitation(Kind::Friend),
            1 => invitation(Kind::Squad),
            3 => invitation(Kind::Clan),
            4 => invitation(Kind::ClanTeam),
            2 => Notification::rank(row).map(Self::Notifications),
            6 => Notification::referral(row).map(Self::Notifications),
            8 => Notification::level(row).map(Self::Notifications),
            // A premium account began, 0x2767C7. There is none.
            7 => Ok(Self::Nothing),
            _ => Err(Fault::Argument),
        }
    }

    /// The game's own boxes, by their kind.
    fn system(args: &[Value]) -> Reply<Self> {
        let [id, kind, body] = args else {
            return Err(Fault::Argument);
        };
        let id = nonzero(id)?.map(|id| MessageId(id.get()));
        match text(kind)?.as_str() {
            "debug" => dialogs::message::Message::tell(id, body).map(Self::Dialogs),
            "ask_system_message" => dialogs::message::Message::ask(id, body).map(Self::Dialogs),
            "quest_message" => notifications::message::Message::mission(&Fields::of(body)?)
                .map(Self::Notifications),
            _ => Err(Fault::Argument),
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
