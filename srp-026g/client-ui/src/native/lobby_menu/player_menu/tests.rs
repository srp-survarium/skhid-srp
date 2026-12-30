//! What each menu holds is read from the old movie: `FriendListRender.as`,
//! `LobbyChat.as`, `LobbyMenu.showPlayerInfoMenu` with `ChatMute.as`,
//! `SquadListRender.as`, `TournamentWindow.as` and `VictoryScreen.as`, by the
//! keys of its texts.
use super::super::friends::message::Message as FriendsMessage;
use super::super::friends::state::Event as ToFriends;
use super::super::player_info::action::Action as Kits;
use super::super::players::message::Place;
use super::super::rooms::barred::{Loadouts, tests::loadouts};
use super::super::rooms::event::{Event, Lobby};
use super::super::rooms::terms::TeamSize;
use super::super::squad::state::tests::squad;
use super::super::wire::tests::object;
use super::*;
use crate::Value;
use std::num::NonZeroU32;
use std::time::Duration;
use ui_model::rooms::Key;

fn player(name: &str, account: u32) -> Player {
    Player {
        account: AccountId(account),
        name: name.to_owned(),
        tag: Some("VG".to_owned()),
    }
}

fn friend(name: &str, account: u32, presence: Presence) -> Friend {
    Friend {
        player: player(name, account),
        presence,
    }
}

/// Ally and Muted are friends. Muted is hidden in the chat, Masked shown as
/// "<muted>".
struct Lists {
    friends: FriendsList,
    ignored: Vec<Ignored>,
    alone: OwnSquad,
    leading: OwnSquad,
}

impl Lists {
    fn new() -> Self {
        let row = |(id, name): (u32, &str)| object([("id", id.into()), ("name", name.into())]);
        let rows = [(6, "Muted"), (0x8000_0007, "Masked")].map(row).to_vec();
        let Ok(FriendsMessage::Ignored(ignored)) =
            FriendsMessage::parse("set_ignored_list", &[Value::List(rows)])
        else {
            panic!()
        };
        let list = vec![
            friend("Ally", 5, Presence::Lobby),
            friend("Muted", 6, Presence::Match),
        ];
        let mut friends = FriendsList::new();
        friends.apply(ToFriends::Told(FriendsMessage::Friends(list)));
        friends.apply(ToFriends::Told(FriendsMessage::Ignored(ignored.clone())));
        Self {
            friends,
            ignored,
            alone: squad(None),
            leading: squad(Some(Lead::Mine)),
        }
    }

    /// Nobody can be asked into the full squad, nor into a clan.
    fn plain(&self) -> Standing<'_> {
        Standing {
            me: "Me",
            friends: &self.friends,
            squad: &self.leading,
            clan: ClanInvites::NotAllowed,
        }
    }

    /// Both can be asked.
    fn open(&self) -> Standing<'_> {
        Standing {
            squad: &self.alone,
            clan: ClanInvites::Allowed,
            ..self.plain()
        }
    }
}

fn speaker(name: &str, heard: Heard) -> Who {
    let name = name.to_owned();
    Who::Speaker { name, heard }
}

fn ranked(name: &str) -> Who {
    Who::Listed(Listed {
        name: name.to_owned(),
        kits: Kits::Ranked(Place(NonZeroU32::new(17).unwrap())),
    })
}

fn mate(lead: Lead) -> Who {
    Who::SquadMate {
        account: AccountId(8),
        name: "Mate".to_owned(),
        lead,
    }
}

fn teammate(role: Role, lead: Lead) -> Who {
    Who::Teammate {
        name: "Mate".to_owned(),
        role,
        lead,
    }
}

fn asking() -> Who {
    Who::Asking {
        sender: "[VG] New".to_owned(),
    }
}

fn reported(name: &str) -> Who {
    Who::Reported {
        name: name.to_owned(),
    }
}

fn texts(entries: &[Entry]) -> Vec<&'static str> {
    entries.iter().map(Entry::text).collect()
}

const ADD: &str = "add_to_friends";
const REMOVE: &str = "remove_from_friends";
const IGNORE: &str = "add_to_ignore";
const TALK: &str = "send_message";
const CLAIM: &str = "claim_player";
const SQUAD: &str = "invite_to_squad";
const CLAN: &str = "invite_to_clan";
const INFORMATION: &str = "show_player_info_button_hint";
const HIDE: &str = "st_srp_hud_mute_hide";
const MASK: &str = "st_srp_hud_mute_mask";
const HEAR: &str = "st_srp_hud_unmute";

#[test]
fn each_place_has_the_entries_of_the_old_movie() {
    let lists = Lists::new();
    let (open, plain) = (lists.open(), lists.plain());
    let ally = |presence| Who::Friend(friend("Ally", 5, presence));
    let muted = Who::Friend(friend("Muted", 6, Presence::Match));
    let found = |name, account| Who::Found(player(name, account));
    let table: &[(Who, Standing<'_>, &[&str])] = &[
        // FriendListRender.showContextMenu
        (
            ally(Presence::Lobby),
            open,
            &[TALK, REMOVE, IGNORE, CLAIM, SQUAD, CLAN],
        ),
        (
            ally(Presence::Match),
            open,
            &[TALK, REMOVE, IGNORE, CLAIM, SQUAD, CLAN],
        ),
        (
            ally(Presence::Offline),
            open,
            &[REMOVE, IGNORE, CLAIM, CLAN],
        ),
        (ally(Presence::Lobby), plain, &[TALK, REMOVE, IGNORE, CLAIM]),
        (muted, open, &[TALK, REMOVE, CLAIM, SQUAD, CLAN]),
        (asking(), open, &[TALK, CLAN]),
        (asking(), plain, &[TALK]),
        (found("New", 9), open, &[ADD, IGNORE, SQUAD, CLAN]),
        (found("New", 9), plain, &[ADD, IGNORE]),
        // Named as a friend is: they are told apart by the name alone.
        (found("Ally", 9), open, &[IGNORE, SQUAD, CLAN]),
        (found("Masked", 7), open, &[ADD, SQUAD, CLAN]),
        (
            Who::Ignored(lists.ignored[0].clone()),
            open,
            &["remove_from_ignore"],
        ),
        // LobbyChat.clickLinkHandler: one ignored already may be again.
        (
            speaker("New", Heard::InChannel),
            open,
            &[ADD, IGNORE, TALK, SQUAD, CLAIM],
        ),
        (
            speaker("Muted", Heard::InChannel),
            plain,
            &[IGNORE, TALK, CLAIM],
        ),
        (
            speaker("New", Heard::InTalk),
            open,
            &[ADD, IGNORE, SQUAD, CLAIM],
        ),
        (speaker("Me", Heard::InChannel), open, &[]),
        // LobbyMenu.showPlayerInfoMenu
        (
            ranked("New"),
            open,
            &[INFORMATION, ADD, HIDE, MASK, TALK, SQUAD],
        ),
        (
            ranked("Ally"),
            plain,
            &[INFORMATION, REMOVE, HIDE, MASK, TALK],
        ),
        (
            ranked("Muted"),
            plain,
            &[INFORMATION, REMOVE, MASK, HEAR, TALK],
        ),
        (
            ranked("Masked"),
            plain,
            &[INFORMATION, ADD, HIDE, HEAR, TALK],
        ),
        (ranked("Me"), open, &[INFORMATION]),
        // SquadListRender.onClick
        (Who::OwnPlace(Lead::Mine), plain, &["disband_squad"]),
        (Who::OwnPlace(Lead::Anothers), plain, &["leave_squad"]),
        (
            mate(Lead::Mine),
            plain,
            &[TALK, "disband_squad", "remove_from_squad"],
        ),
        (mate(Lead::Anothers), plain, &[TALK, "leave_squad"]),
        // TournamentWindow.showContextMenu
        (
            teammate(Role::Commander, Lead::Anothers),
            plain,
            &["oust_commander"],
        ),
        (
            teammate(Role::Commander, Lead::Mine),
            plain,
            &["oust_commander"],
        ),
        (
            teammate(Role::Soldier, Lead::Mine),
            plain,
            &["move_to_reserve", "remove_from_team"],
        ),
        (
            teammate(Role::Reserve, Lead::Mine),
            plain,
            &["move_to_team", "remove_from_team"],
        ),
        (
            teammate(Role::Applicant, Lead::Mine),
            plain,
            &["move_to_reserve"],
        ),
        (teammate(Role::Soldier, Lead::Anothers), plain, &[]),
        (teammate(Role::Reserve, Lead::Anothers), plain, &[]),
        (teammate(Role::Applicant, Lead::Anothers), plain, &[]),
        // VictoryScreen.showContextMenu, which looks nobody up.
        (
            reported("Muted"),
            plain,
            &[ADD, IGNORE, CLAIM, "compliment_player"],
        ),
        (reported("Me"), plain, &[]),
    ];
    for (who, standing, expected) in table {
        let entries = entries(who, standing);
        assert_eq!(texts(&entries), *expected, "{who:?} {standing:?}");
        assert_eq!(Menu::open(who, standing).is_none(), expected.is_empty());
    }
}

/// Either thing missing takes its own entry away, and no other.
#[test]
fn a_squad_or_a_clan_is_offered_by_what_the_player_is() {
    let lists = Lists::new();
    let ally = Who::Friend(friend("Ally", 5, Presence::Lobby));
    let offered = |standing: Standing<'_>| {
        let entries = entries(&ally, &standing);
        [SQUAD, CLAN].map(|text| texts(&entries).contains(&text))
    };
    for (lead, offers) in [
        (None, true),
        (Some(Lead::Mine), false),
        (Some(Lead::Anothers), false),
    ] {
        let standing = Standing {
            squad: &squad(lead),
            ..lists.open()
        };
        assert_eq!(offered(standing), [offers, true], "{lead:?}");
    }
    let rights = |invite| {
        Some(Rights {
            invite,
            kick: true,
            change_ranks: true,
            daily_message: true,
            lead_team: true,
        })
    };
    for (standing, rights, offers) in [
        (ClanStanding::None, None, false),
        // Those of the clan that was left.
        (ClanStanding::None, rights(true), false),
        (ClanStanding::Founder, None, true),
        (ClanStanding::Invited, None, false),
        (ClanStanding::Member, None, false),
        (ClanStanding::Member, rights(false), false),
        (ClanStanding::Member, rights(true), true),
        (ClanStanding::Commander, rights(true), true),
    ] {
        let clan = ClanInvites::of(standing, rights);
        let open = lists.open();
        assert_eq!(offered(Standing { clan, ..open }), [true, offers]);
    }
}

/// The choice of that text, in the menu or in a list it opens.
fn choice(entries: Vec<Entry>, text: &str) -> Choice {
    let choices = entries.into_iter().flat_map(|entry| match entry {
        Entry::Choice(choice) => vec![choice],
        Entry::Claims(claims) => claims.to_vec(),
        Entry::Compliments(compliments) => compliments.to_vec(),
    });
    let mut those = choices.filter(|choice| choice.text() == text);
    those.next().unwrap_or_else(|| panic!("no {text}"))
}

#[test]
fn a_chosen_entry_is_the_call_of_the_old_movie() {
    let lists = Lists::new();
    let ally = || Who::Friend(friend("Ally", 5, Presence::Lobby));
    let found = || Who::Found(player("New", 9));
    let heard = || speaker("New", Heard::InChannel);
    let text = |text: &str| Value::from(text);
    let number = |number: u32| Value::from(number);
    let comment = |name, kind, value| vec![text(name), number(kind), number(value)];
    let table = [
        (ally(), TALK, "start_friend_message", vec![text("Ally")]),
        (ally(), REMOVE, "remove_friend", vec![number(5)]),
        (ally(), IGNORE, "add_ignore", vec![number(5)]),
        (
            ally(),
            "bot_or_cheater_claim",
            "comment_about_user",
            comment("Ally", 1, 1),
        ),
        (
            ally(),
            "swearing_claim",
            "comment_about_user",
            comment("Ally", 1, 2),
        ),
        (
            ally(),
            "non_sport_behavior_claim",
            "comment_about_user",
            comment("Ally", 1, 3),
        ),
        (
            heard(),
            "account_trading_claim",
            "comment_about_user",
            comment("New", 1, 4),
        ),
        (ally(), SQUAD, "invite_to_squad", vec![text("Ally")]),
        (ally(), CLAN, "invite_player_to_clan", vec![text("Ally")]),
        // As the request names them, the tag with it.
        (
            asking(),
            TALK,
            "start_friend_message",
            vec![text("[VG] New")],
        ),
        (
            asking(),
            CLAN,
            "invite_player_to_clan",
            vec![text("[VG] New")],
        ),
        (found(), ADD, "add_friend", vec![number(9)]),
        (found(), IGNORE, "add_ignore", vec![number(9)]),
        // Its mark goes back with the id.
        (
            Who::Ignored(lists.ignored[1].clone()),
            "remove_from_ignore",
            "remove_ignored",
            vec![number(0x8000_0007)],
        ),
        (heard(), ADD, "add_friend_name", vec![text("New")]),
        (heard(), IGNORE, "add_ignore_name", vec![text("New")]),
        (ranked("New"), ADD, "add_friend_name", vec![text("New")]),
        // By the account of the friends list, not the place clicked.
        (ranked("Ally"), REMOVE, "remove_friend", vec![number(5)]),
        (
            ranked("New"),
            HIDE,
            "comment_about_user",
            comment("New", 254, 1),
        ),
        (
            ranked("New"),
            MASK,
            "comment_about_user",
            comment("New", 254, 2),
        ),
        (
            ranked("Muted"),
            HEAR,
            "comment_about_user",
            comment("Muted", 254, 0),
        ),
        (mate(Lead::Mine), "disband_squad", "disband_squad", vec![]),
        (
            mate(Lead::Mine),
            "remove_from_squad",
            "remove_from_squad",
            vec![number(8)],
        ),
        (mate(Lead::Anothers), "leave_squad", "leave_squad", vec![]),
        (
            teammate(Role::Commander, Lead::Anothers),
            "oust_commander",
            "oust_commander",
            vec![],
        ),
        (
            teammate(Role::Soldier, Lead::Mine),
            "move_to_reserve",
            "change_status_clan_team_member",
            vec![text("Mate"), number(2)],
        ),
        (
            teammate(Role::Reserve, Lead::Mine),
            "move_to_team",
            "change_status_clan_team_member",
            vec![text("Mate"), number(1)],
        ),
        (
            teammate(Role::Reserve, Lead::Mine),
            "remove_from_team",
            "remove_team_member",
            vec![text("Mate")],
        ),
        (
            reported("Foe"),
            "friendly_user_compliment",
            "comment_about_user",
            comment("Foe", 2, 1),
        ),
        (
            reported("Foe"),
            "good_player_compliment",
            "comment_about_user",
            comment("Foe", 2, 2),
        ),
        (
            reported("Foe"),
            "born_leader_compliment",
            "comment_about_user",
            comment("Foe", 2, 3),
        ),
    ];
    for (who, text, name, args) in table {
        let choice = choice(entries(&who, &lists.open()), text);
        let Chosen::Call(action) = chosen(choice) else {
            panic!("{text}")
        };
        let call = action.call();
        assert_eq!((call.name, call.args), (name, args), "{who:?} {text}");
    }
    let Who::Listed(listed) = ranked("New") else {
        panic!()
    };
    let choice = choice(entries(&ranked("New"), &lists.open()), INFORMATION);
    assert_eq!(chosen(choice), Chosen::Information(listed));
}

fn room(account: u32, key: u32, players: u8) -> FriendRoom {
    FriendRoom {
        account: AccountId(account),
        key: Key::new(key).unwrap(),
        players,
        a_side: TeamSize::new(8),
        has_pin: false,
    }
}

fn rooms(loadouts: Loadouts) -> Rooms {
    let mut rooms = Rooms::new();
    rooms.apply(Event::Lobby(Lobby::Loadouts(loadouts)), Duration::ZERO);
    rooms
}

#[test]
fn a_friends_room_comes_to_the_end_of_the_open_menu() {
    let lists = Lists::new();
    let ready = rooms(Loadouts::Ready);
    let open = |name, account| {
        let who = Who::Friend(friend(name, account, Presence::Lobby));
        Menu::open(&who, &lists.open()).unwrap()
    };
    let told = [room(5, 11, 3), room(6, 12, 16)];
    let last = |menu: &Menu| match menu.entries().last() {
        Some(Entry::Choice(choice)) => (choice.text(), chosen(choice.clone())),
        other => panic!("{other:?}"),
    };

    // Ally's menu asks, and Muted's takes its place before the answer: that
    // is Muted's room, and Ally's is nowhere to be pressed.
    let ally = open("Ally", 5);
    assert_eq!(ally.asks(), Some(Input::AskFriends));
    let mut menu = open("Muted", 6);
    let before = menu.entries().len();
    menu.told(&told, &ready);
    assert_eq!(
        last(&menu),
        ("st_srp_rooms_queue_room", Chosen::JoinRoom(told[1]))
    );
    // The answer to its own question then adds nothing.
    menu.told(&told, &ready);
    assert_eq!(menu.entries().len(), before + 1);
    assert_eq!(menu.asks(), None);

    let mut menu = ally;
    menu.told(&told, &ready);
    assert_eq!(
        last(&menu),
        ("st_srp_rooms_join_room", Chosen::JoinRoom(told[0]))
    );
}

#[test]
fn a_room_is_offered_to_who_may_play_in_a_friends_menu_alone() {
    let lists = Lists::new();
    let told = [room(5, 11, 3)];
    let grown = |who: &Who, loadouts| {
        let mut menu = Menu::open(who, &lists.open()).unwrap();
        let before = menu.entries().len();
        menu.told(&told, &rooms(loadouts));
        menu.entries().len() - before
    };
    let ally = Who::Friend(friend("Ally", 5, Presence::Offline));
    assert_eq!(grown(&ally, Loadouts::Ready), 1);
    for barred in [
        Loadouts::Unknown,
        loadouts(32, 12, &[1]),
        loadouts(8, -1, &[]),
    ] {
        assert_eq!(grown(&ally, barred), 0);
    }
    // A friend in no room.
    let muted = Who::Friend(friend("Muted", 6, Presence::Match));
    assert_eq!(grown(&muted, Loadouts::Ready), 0);
    for who in [
        Who::Found(player("New", 9)),
        asking(),
        Who::Ignored(lists.ignored[0].clone()),
        speaker("Ally", Heard::InChannel),
        ranked("Ally"),
        mate(Lead::Mine),
    ] {
        let menu = Menu::open(&who, &lists.open()).unwrap();
        assert_eq!(menu.asks(), None, "{who:?}");
        assert_eq!(grown(&who, Loadouts::Ready), 0, "{who:?}");
    }
}
