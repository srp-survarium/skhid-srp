//! Every action through the host's own gate, `Game::call`, which takes only
//! the names, counts and types the game's readers take.
use super::super::ids::tests::{dict, item};
use super::super::ids::{AccountId, BranchId, BundleId, Faction, KitId, MatchId, MessageId};
use super::super::ids::{ModifierId, Silver, SkillId};
use super::super::inventory::message::Side;
use super::super::kits::loadouts::{Build as SkillBuild, Choice, Loadout};
use super::super::kits::loadouts::{PerkSwitch, QuickKeys, SlotPerk};
use super::super::message::Message;
use super::super::workshop::message::Build;
use super::*;
use crate::Movie;
use crate::game::{self, Channel, Game, TabId};
use std::collections::BTreeSet;
use ui_model::kit::Index;
use ui_model::slots::Slot;

/// What the game's handler gets.
fn delivered(action: &Action) -> game::Action {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let game = Game::new(Movie::LobbyMenu, sender, Default::default());
    let call = action.call();
    std::thread::scope(|scope| {
        let asked = scope.spawn(|| game.call(call.name, &call.args));
        let request = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap_or_else(|_| panic!("the host refused {call:?}"));
        let mut got = None;
        request.dispatch(|action| {
            got = Some(action);
            Value::Undefined
        });
        asked.join().unwrap();
        got.unwrap()
    })
}

fn build() -> Build {
    Build {
        gun: dict(363),
        scope: Some(dict(69)),
        muzzle: None,
        grip: None,
        second_sight: Some(dict(2206)),
        side: Side::Right,
        parts: 5,
        round: Some(dict(369)),
    }
}

fn numbers(args: &[u32]) -> Vec<Value> {
    args.iter().map(|&n| n.into()).collect()
}

/// Every action with the call the movie makes of it: the names and the
/// order of the arguments are those of `flash/lobby_menu/src`.
fn table() -> Vec<(Action, &'static str, Vec<Value>)> {
    use super::super::{
        cards::message as card, clan::action as clan, friends::action as friend,
        friends::message::Muted, invitations::message::Kind, matchmaking::action::Mode,
        rooms::action as room, shell::message::Subsystem, skills::action as skill,
        workshop::action as shop,
    };
    let name = || "Stalker".to_owned();
    let said = || Value::from("Stalker");
    let mark = shop::Mark {
        pattern: 1,
        size: 0,
        colour: 2,
        brightness: 5,
    };
    let build_numbers = [363u32, 69, 0, 0, 2206, 1, 5, 369];
    let ask = |address: u32| numbers(&[address, 1]);
    let seat = room::Seat::new(3, 497).unwrap();
    let Message::Cards(card::Message::Faces { faces, .. }) =
        Message::parse("srp_faces", &numbers(&[0, 5])).unwrap()
    else {
        panic!()
    };
    let Message::Friends(super::super::friends::message::Message::Ignored(ignored)) =
        Message::parse(
            "set_ignored_list",
            &[Value::List(vec![super::super::wire::tests::object([
                ("id", 0x8000_0009u32.into()),
                ("name", said()),
            ])])],
        )
        .unwrap()
    else {
        panic!()
    };
    let Message::Players(super::super::players::message::Message::Own(own)) = Message::parse(
        "ranking_set_player",
        &[super::super::wire::tests::object([
            ("place", 17u32.into()),
            ("nickname", said()),
            ("ranking", 0u32.into()),
            ("ranking_diff", 0.into()),
        ])],
    )
    .unwrap() else {
        panic!()
    };
    let grant = |right| {
        Action::Clan(clan::Action::Grant {
            rank: super::super::clan::message::RankId(3),
            right,
            on: true,
        })
    };
    let granted = || vec![3u32.into(), true.into()];
    vec![
        (Action::Sound(Sound::SignedIn), "sound_play", numbers(&[18])),
        (
            Action::Cursor(Cursor::Wait),
            "set_mouse_cursor",
            numbers(&[12]),
        ),
        (
            Action::Shell(shell::action::Action::Opened(Subsystem::Players)),
            "subsystem_activated",
            vec!["Rating".into()],
        ),
        (
            Action::TopBar(top_bar::action::Action::Settings),
            "show_settings",
            vec![],
        ),
        (
            Action::TopBar(top_bar::action::Action::Quit),
            "power_off_button_click",
            vec![],
        ),
        (
            Action::TopBar(top_bar::action::Action::KnowledgeBase),
            "go_to_knowledge_base",
            vec![],
        ),
        (
            Action::TopBar(top_bar::action::Action::OpenReplayLink),
            "video_tutorial_link_clicked",
            vec![],
        ),
        (
            Action::TopBar(top_bar::action::Action::HideReplayLink),
            "video_tutorial_hide_clicked",
            vec![],
        ),
        (
            Action::Matchmaking(matchmaking::action::Action::Choose(Mode::ClanMatch)),
            "checkbox_tournament_match_clicked",
            vec![true.into()],
        ),
        (
            Action::Dialogs(dialogs::action::Action::CheckName(name())),
            "request_nickname_validation",
            vec![said()],
        ),
        (
            Action::Dialogs(dialogs::action::Action::ChangeName(name())),
            "change_player_nickname",
            vec![said(), 0u32.into()],
        ),
        (
            Action::Dialogs(dialogs::action::Action::Answer {
                id: MessageId(216),
                yes: false,
            }),
            "system_message_clicked",
            vec![216u32.into(), false.into()],
        ),
        (
            Action::Dialogs(dialogs::action::Action::Seen(MessageId(4))),
            "system_message_ok_clicked",
            numbers(&[4]),
        ),
        (
            Action::Notifications(notifications::action::Action::AskReplay(MatchId(42))),
            "victory_screen_request_player_data",
            numbers(&[0xFFFF_FF01, 42]),
        ),
        (
            Action::Notifications(notifications::action::Action::PollReplay),
            "request_players_range",
            ask(2_200_000_000),
        ),
        (
            Action::Notifications(notifications::action::Action::Download),
            "video_tutorial_link_clicked",
            vec![],
        ),
        (
            Action::Invitations(invitations::action::Action::Answer {
                id: MessageId(9),
                kind: Kind::Clan,
                accept: false,
            }),
            "important_message_read",
            numbers(&[9, 1, 3]),
        ),
        (
            Action::Results(results::action::Action::Close),
            "close_victory_screen",
            vec![],
        ),
        (
            Action::Results(results::action::Action::UseCard {
                id: MatchId(42),
                card: item(13),
            }),
            "use_drop_card",
            numbers(&[42, 13]),
        ),
        (
            Action::Results(results::action::Action::AskKits {
                id: MatchId(42),
                player: 7,
            }),
            "victory_screen_request_player_data",
            numbers(&[7, 42]),
        ),
        (
            Action::Missions(missions::action::Action::Join(Faction::Border)),
            "change_quest_faction",
            numbers(&[4]),
        ),
        (
            Action::Missions(missions::action::Action::Looked),
            "quest_faction_selected",
            vec![],
        ),
        (
            Action::Players(players::action::Action::Ask {
                from: 0,
                count: 100,
            }),
            "request_players_range",
            numbers(&[0, 100]),
        ),
        (
            Action::PlayerInfo(player_info::action::Action::Ranked(own.place)),
            "victory_screen_request_player_data",
            numbers(&[0xFFFF_FF03, 17]),
        ),
        (
            Action::PlayerInfo(player_info::action::Action::Member(AccountId(77))),
            "victory_screen_request_player_data",
            numbers(&[0xFFFF_FF02, 77]),
        ),
        (
            Action::PlayerInfo(player_info::action::Action::RoomMate(seat)),
            "victory_screen_request_player_data",
            numbers(&[0xFFFF_FF04, 43]),
        ),
        (
            Action::Cards(cards::action::Action::PickScene(card::Scene::Chapel)),
            "request_players_range",
            ask(2_095_000_005),
        ),
        (
            Action::Cards(cards::action::Action::PickFace(faces.all().last().unwrap())),
            "request_players_range",
            ask(2_097_000_014),
        ),
        (
            Action::Chat(chat::action::Action::Enter),
            "chat_enter_start",
            vec![],
        ),
        (
            Action::Chat(chat::action::Action::Leave),
            "chat_enter_cancel",
            vec![],
        ),
        (
            Action::Chat(chat::action::Action::Close(TabId(37))),
            "chat_tab_close",
            numbers(&[37]),
        ),
        (
            Action::Friends(friend::Action::Search(name())),
            "find_players",
            vec![said()],
        ),
        (
            Action::Friends(friend::Action::Add(AccountId(77))),
            "add_friend",
            numbers(&[77]),
        ),
        (
            Action::Friends(friend::Action::AddNamed(name())),
            "add_friend_name",
            vec![said()],
        ),
        (
            Action::Friends(friend::Action::Remove(AccountId(77))),
            "remove_friend",
            numbers(&[77]),
        ),
        (
            Action::Friends(friend::Action::Ignore(AccountId(77))),
            "add_ignore",
            numbers(&[77]),
        ),
        (
            Action::Friends(friend::Action::IgnoreNamed(name())),
            "add_ignore_name",
            vec![said()],
        ),
        (
            Action::Friends(friend::Action::StopIgnoring(ignored[0].id)),
            "remove_ignored",
            numbers(&[0x8000_0009]),
        ),
        (
            Action::Friends(friend::Action::Talk(name())),
            "start_friend_message",
            vec![said()],
        ),
        (
            Action::Friends(friend::Action::Say {
                of: name(),
                opinion: friend::Opinion::SoldAccount,
            }),
            "comment_about_user",
            vec![said(), 1u32.into(), 4u32.into()],
        ),
        (
            Action::Friends(friend::Action::Mute {
                name: name(),
                how: Some(Muted::Masked),
            }),
            "comment_about_user",
            vec![said(), 254u32.into(), 2u32.into()],
        ),
        (
            Action::Squad(squad::action::Action::Invite(name())),
            "invite_to_squad",
            vec![said()],
        ),
        (
            Action::Squad(squad::action::Action::Remove(AccountId(77))),
            "remove_from_squad",
            numbers(&[77]),
        ),
        (
            Action::Squad(squad::action::Action::Disband),
            "disband_squad",
            vec![],
        ),
        (
            Action::Squad(squad::action::Action::Leave),
            "leave_squad",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Opened),
            "clan_window_opened",
            vec![],
        ),
        (
            Action::Clan(clan::Action::MembersOpened),
            "clan_members_tab_opened",
            vec![],
        ),
        (
            Action::Clan(clan::Action::CheckName(name())),
            "request_clan_name_validation",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::CheckTag(name())),
            "request_clan_abbreviation_validation",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::Reserve {
                name: name(),
                tag: "VG".into(),
            }),
            "reserve_clan_name",
            vec![said(), "VG".into()],
        ),
        (
            Action::Clan(clan::Action::Pay(Silver(500))),
            "buy_clan_registration",
            numbers(&[500]),
        ),
        (Action::Clan(clan::Action::Register), "create_clan", vec![]),
        (
            Action::Clan(clan::Action::CancelRegistration),
            "cancel_clan_registration",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Invite(name())),
            "invite_player_to_clan",
            vec![said()],
        ),
        (Action::Clan(clan::Action::Leave), "leave_clan", vec![]),
        (Action::Clan(clan::Action::Disband), "disband_clan", vec![]),
        (
            Action::Clan(clan::Action::Kick {
                member: AccountId(77),
                name: name(),
            }),
            "kick_member",
            vec![77u32.into(), said()],
        ),
        (
            Action::Clan(clan::Action::Promote(AccountId(77))),
            "rank_up_member",
            numbers(&[77]),
        ),
        (
            Action::Clan(clan::Action::Demote(AccountId(77))),
            "rank_down_member",
            numbers(&[77]),
        ),
        (
            Action::Clan(clan::Action::AddRank(name())),
            "clan_create_rank",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::RemoveRank(2)),
            "clan_remove_rank",
            numbers(&[2]),
        ),
        (
            grant(clan::Right::Invite),
            "update_invite_permission",
            granted(),
        ),
        (
            grant(clan::Right::Kick),
            "update_kick_permission",
            granted(),
        ),
        (
            grant(clan::Right::ChangeRanks),
            "update_change_rank_permission",
            granted(),
        ),
        (
            grant(clan::Right::DailyMessage),
            "update_daily_message_permission",
            granted(),
        ),
        (
            grant(clan::Right::LeadTeam),
            "update_battle_commander_permission",
            granted(),
        ),
        (
            Action::Clan(clan::Action::SetDailyMessage(name())),
            "update_daily_message",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Opened)),
            "clan_team_window_opened",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Closed)),
            "clan_match_closed",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Create)),
            "create_clan_team",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Disband)),
            "disband_clan_team",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::AskToJoin)),
            "request_to_join_clan_team",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Leave)),
            "leave_clan_team",
            vec![],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Invite(name()))),
            "invite_player_to_clan_team",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Place(
                name(),
                clan::Line::Reserve,
            ))),
            "change_status_clan_team_member",
            vec![said(), 2u32.into()],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Remove(name()))),
            "remove_team_member",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::Lead(name()))),
            "set_another_clan_team_commander",
            vec![said()],
        ),
        (
            Action::Clan(clan::Action::Team(clan::Team::StepDown)),
            "oust_commander",
            vec![],
        ),
        (
            Action::Rooms(room::Action::AskList),
            "request_players_range",
            numbers(&[2_060_000_000, 32]),
        ),
        (
            Action::Rooms(room::Action::AskPool(room::PoolPage::new(1).unwrap())),
            "request_players_range",
            numbers(&[2_060_000_011, 255]),
        ),
        (
            Action::Range(range::action::Action::Start(
                "SR1;363;13;0;0;0;0;0;369;".into(),
            )),
            "find_players",
            vec!["SR1;363;13;0;0;0;0;0;369;".into()],
        ),
        (
            Action::Range(range::action::Action::Poll),
            "request_players_range",
            ask(2_085_000_000),
        ),
        (
            Action::Range(range::action::Action::StartHost),
            "video_tutorial_link_clicked",
            vec![],
        ),
        (
            Action::Inventory(inventory::action::Action::Near(
                Few::new(vec![(Slot::Head, item(20)), (Slot::Weapon1, item(13))]).unwrap(),
            )),
            "srp_near_items",
            numbers(&[0, 20, 7, 13]),
        ),
        (
            Action::Inventory(inventory::action::Action::Rename {
                item: item(13),
                name: name(),
            }),
            "srp_rename_item",
            vec![13u32.into(), said()],
        ),
        (
            Action::Inventory(inventory::action::Action::SwitchForm(item(20))),
            "srp_switch_form",
            numbers(&[20]),
        ),
        (
            Action::Shop(super::super::shop::action::Action::Buy {
                dict: dict(42),
                count: 1,
                seller: None,
            }),
            "buy_ok_clicked",
            vec![42u32.into(), 1u32.into(), 0u32.into(), false.into()],
        ),
        (
            Action::Shop(super::super::shop::action::Action::BuyBundle(BundleId(4))),
            "buy_shop_item",
            numbers(&[4]),
        ),
        (
            Action::Shop(super::super::shop::action::Action::Sell {
                item: item(13),
                count: 1,
            }),
            "sell_ok_clicked",
            numbers(&[13, 1]),
        ),
        (
            Action::Shop(super::super::shop::action::Action::AskHideOwned),
            "request_players_range",
            ask(2_096_000_000),
        ),
        (
            Action::Shop(super::super::shop::action::Action::HideOwned(true)),
            "request_players_range",
            ask(2_096_000_002),
        ),
        (
            Action::Kits(kits::action::Action::Select(Index::Third)),
            "profile_changed",
            numbers(&[2]),
        ),
        (
            Action::Kits(kits::action::Action::Rename {
                kit: Index::First,
                name: name(),
            }),
            "profile_rename",
            vec![0u32.into(), said()],
        ),
        (
            Action::Kits(kits::action::Action::DrawerOpened),
            "ammo_container_showed",
            vec![],
        ),
        (
            Action::Kits(kits::action::Action::DrawerCount {
                value: 30,
                total: 90,
            }),
            "ammo_count_updated",
            numbers(&[30, 90]),
        ),
        (
            Action::Kits(kits::action::Action::DragStart(dict(363))),
            "handle_drag_start",
            numbers(&[363]),
        ),
        (
            Action::Kits(kits::action::Action::DragEnd(dict(363))),
            "handle_drag_end",
            numbers(&[363]),
        ),
        (
            Action::Kits(kits::action::Action::Shown {
                kit: KitId(7),
                worn: Few::new(vec![(Slot::Weapon1, Some(item(13))), (Slot::Ammo1, None)]).unwrap(),
            }),
            "srp_shown_kit",
            numbers(&[7, 7, 13, 8, 0]),
        ),
        (
            Action::Kits(kits::action::Action::AskLoadouts),
            "request_players_range",
            ask(2_090_000_000),
        ),
        (
            Action::Kits(kits::action::Action::ChooseLoadout(
                Loadout::numbered(5).unwrap(),
            )),
            "request_players_range",
            ask(2_090_000_015),
        ),
        (
            Action::Kits(kits::action::Action::SwitchPerk(PerkSwitch {
                kit: Index::Third,
                perk: SlotPerk::DeepPockets,
                choice: Choice::Declined,
            })),
            "request_players_range",
            ask(2_090_000_044),
        ),
        (
            Action::Kits(kits::action::Action::SetQuickKeys {
                kit: Index::Second,
                keys: QuickKeys::of_code(5).unwrap(),
            }),
            "request_players_range",
            ask(2_105_529_541),
        ),
        (
            Action::Kits(kits::action::Action::RenameLoadout {
                loadout: Loadout::numbered(2).unwrap(),
                name: name(),
            }),
            "srp_rename_loadout",
            vec![2u32.into(), said()],
        ),
        (
            Action::Kits(kits::action::Action::Mark),
            "request_players_range",
            ask(2_097_500_000),
        ),
        (
            Action::Skills(skill::Action::Reset(BranchId(2))),
            "reroll_ok_clicked",
            numbers(&[2, 0]),
        ),
        (
            Action::Skills(skill::Action::Choose(SkillBuild::numbered(3).unwrap())),
            "request_players_range",
            ask(2_090_000_053),
        ),
        (
            Action::Skills(skill::Action::Icon {
                build: SkillBuild::numbered(3).unwrap(),
                skill: Some(SkillId(501)),
            }),
            "request_players_range",
            ask(2_090_103_501),
        ),
        (
            Action::Workshop(shop::Action::Open(item(13))),
            "start_item_upgrade",
            numbers(&[13]),
        ),
        (
            Action::Workshop(shop::Action::Close(item(13))),
            "exit_item_upgrade",
            numbers(&[13]),
        ),
        (
            Action::Workshop(shop::Action::Fit {
                host: item(13),
                item: item(20),
                slot: shop::Slot::new(3).unwrap(),
            }),
            "relocate_upgrade_item",
            numbers(&[13, 20, 3]),
        ),
        (
            Action::Workshop(shop::Action::Remove {
                host: item(13),
                item: item(20),
            }),
            "drop_upgrade_item",
            numbers(&[13, 20]),
        ),
        (
            Action::Workshop(shop::Action::EditDecal {
                host: item(13),
                decal: item(20),
            }),
            "start_decal_edit",
            numbers(&[13, 20]),
        ),
        (
            Action::Workshop(shop::Action::CancelDecalEdit {
                host: item(13),
                decal: item(20),
            }),
            "cancel_decal_edit",
            numbers(&[13, 20]),
        ),
        (
            Action::Workshop(shop::Action::PlaceSight {
                host: item(13),
                sight: item(20),
                side: Side::Right,
            }),
            "srp_set_upgrade_value",
            numbers(&[13, 20, 1]),
        ),
        (
            Action::Workshop(shop::Action::Near {
                weapon: item(13),
                modules: Few::new(vec![(item(20), shop::Slot::new(4).unwrap())]).unwrap(),
            }),
            "srp_near_modules",
            numbers(&[13, 20, 4]),
        ),
        (
            Action::Workshop(shop::Action::OpenChange(item(13))),
            "item_reroll_opened",
            numbers(&[13]),
        ),
        (
            Action::Workshop(shop::Action::Change {
                item: item(13),
                old: ModifierId(9),
            }),
            "reroll_item_modifier",
            numbers(&[13, 0x8000_0009, 0]),
        ),
        (
            Action::Workshop(shop::Action::Choose {
                item: item(13),
                old: ModifierId(9),
                choice: shop::Choice::Keep,
            }),
            "modifier_choosed",
            numbers(&[13, 0x8000_0009, 3]),
        ),
        (
            Action::Workshop(shop::Action::Upgrade {
                item: item(13),
                donor: item(20),
                shown: true,
            }),
            "craft_item",
            numbers(&[13, 20, 0, 1]),
        ),
        (
            Action::Workshop(shop::Action::AskRolls),
            "request_players_range",
            ask(2_097_500_001),
        ),
        (
            Action::Workshop(shop::Action::BenchReticles {
                gun: dict(363),
                scope: Some(item(20)),
                second: None,
            }),
            "srp_bench_reticles",
            numbers(&[363, 20, 0]),
        ),
        (
            Action::Workshop(shop::Action::Inspect(item(20))),
            "srp_inspect_reticle",
            numbers(&[20]),
        ),
        (
            Action::Workshop(shop::Action::InspectOffer {
                dict: dict(2207),
                mark,
            }),
            "srp_inspect_offer",
            numbers(&[2207, 1, 0, 2, 5]),
        ),
        (
            Action::Workshop(shop::Action::InspectBrightness {
                item: item(20),
                level: Some(3),
            }),
            "srp_inspect_brightness",
            numbers(&[20, 3]),
        ),
        (
            Action::Workshop(shop::Action::InspectBrightness {
                item: item(20),
                level: None,
            }),
            "srp_inspect_brightness",
            numbers(&[20]),
        ),
        (
            Action::Workshop(shop::Action::SaveReticle {
                item: item(20),
                mark,
            }),
            "srp_set_reticle",
            numbers(&[20, 1, 0, 2, 5]),
        ),
        (
            Action::Workshop(shop::Action::ResetInspection),
            "srp_inspect_reset",
            vec![],
        ),
        (
            Action::Workshop(shop::Action::EndInspection),
            "srp_end_inspection",
            vec![],
        ),
        (
            Action::Workshop(shop::Action::Preview(shop::Preview {
                build: build(),
                own: Some(item(13)),
            })),
            "srp_range_preview",
            numbers(&[363, 69, 0, 0, 2206, 1, 5, 13]),
        ),
        (
            Action::Workshop(shop::Action::EndPreview),
            "srp_range_preview_exit",
            vec![],
        ),
        (
            Action::Workshop(shop::Action::DeskView(310)),
            "srp_desk_view",
            numbers(&[310]),
        ),
        (
            Action::Workshop(shop::Action::DeskPreview(build())),
            "srp_desk_preview",
            numbers(&build_numbers),
        ),
        (
            Action::Workshop(shop::Action::DeskTake(build())),
            "srp_desk_pick",
            numbers(&build_numbers),
        ),
        (
            Action::Workshop(shop::Action::CloseDesk),
            "srp_desk_close",
            vec![],
        ),
    ]
}

#[test]
fn every_action_is_the_call_the_game_takes() {
    for (action, name, args) in table() {
        let call = action.call();
        assert_eq!((call.name, &call.args), (name, &args), "{action:?}");
        let game::Action::Notify(note) = delivered(&action) else {
            panic!("{name} is a notice")
        };
        assert_eq!(note.name.to_str(), Ok(name));
        assert_eq!(note.args.len(), args.len(), "{name}");
    }
}

/// Names the host still lets through and nobody in the game reads, and Play,
/// which Rooms answers.
const UNSENT: [&str; 11] = [
    "accept_changes",
    "accept_decal_edit",
    "announce_ok_clicked",
    "ask_join_game",
    "cancel_changes",
    "cancel_player_clan_ivite",
    "hide_chat_button",
    "leave_queue",
    "play_button_clicked",
    "show_match_result",
    "subsystem_deactivated",
];

#[test]
fn nothing_the_game_reads_from_the_lobby_is_left_out() {
    let mut sent: BTreeSet<_> = table().into_iter().map(|(_, name, _)| name).collect();
    // The ones with rows and the conversation's line, below.
    sent.extend(["skhidMove", "apply_profile_items", "apply_skills"]);
    let known: BTreeSet<_> = game::lobby_names().collect();
    let unsent: Vec<_> = known.difference(&sent).copied().collect();
    assert_eq!(unsent, UNSENT);
    assert_eq!(sent.difference(&known).count(), 0);
}

#[test]
fn rows_reach_the_games_reader_as_whole_numbers() {
    let moved = kits::action::Move {
        kit: KitId(1),
        item: Some(item(65_538)),
        dict: dict(255),
        from: kits::action::Place::Inventory,
        to: kits::action::Place::Slot(Slot::Ammo5),
        count: 27,
    };
    let game::Action::Invoke(game::Function::Relocate(moves)) = delivered(&Action::Kits(
        kits::action::Action::Move(Few::new(vec![moved]).unwrap()),
    )) else {
        panic!()
    };
    // The row of the host's own test.
    let row = game::Row::Move(moves[0]);
    for (name, number) in [
        ("profile", 1),
        ("id", 65_538),
        ("dict_id", 255),
        ("sourceSlot", 100),
        ("targetSlot", 19),
        ("count", 27),
    ] {
        assert_eq!(row.member(name), Some(number), "{name}");
    }
    let bought = kits::action::Move {
        item: None,
        from: kits::action::Place::Shop,
        ..moved
    };
    let refill = kits::action::Refill {
        what: bought,
        left: 951,
    };
    let game::Action::Notify(note) = delivered(&Action::Kits(kits::action::Action::Refill(
        Few::new(vec![refill]).unwrap(),
    ))) else {
        panic!()
    };
    let [game::Parameter::Rows(refills)] = note.args.as_slice() else {
        panic!()
    };
    assert_eq!(refills[0].member("id"), Some(0));
    assert_eq!(refills[0].member("sourceSlot"), Some(200));
    assert_eq!(refills[0].member("count_in_inventory"), Some(951));

    use skills::action::{Points, Ranks};
    let ranks = |with| Ranks {
        skill: SkillId(501),
        ranks: 2,
        with,
    };
    let game::Action::Notify(note) = delivered(&Action::Skills(skills::action::Action::Apply(
        Few::new(vec![ranks(Points::Own), ranks(Points::Set)]).unwrap(),
    ))) else {
        panic!()
    };
    let [game::Parameter::Rows(rows)] = note.args.as_slice() else {
        panic!()
    };
    assert_eq!(rows[0].member("id"), Some(501));
    assert_eq!(rows[1].member("id"), Some(1501));
    assert_eq!(rows[1].member("value"), Some(2));
}

#[test]
fn a_call_carries_no_more_than_the_game_takes() {
    assert!(Few::<u8, 1, 255>::new(vec![]).is_none());
    assert!(Few::<u8, 1, 255>::new(vec![0; 255]).is_some());
    assert!(Few::<u8, 1, 255>::new(vec![0; 256]).is_none());
}

#[test]
fn a_private_line_names_its_conversation() {
    let say = |channel| {
        Action::Chat(chat::action::Action::Say {
            text: "Кіт".into(),
            channel,
        })
    };
    for channel in [Channel::Private(TabId(37)), Channel::General, Channel::Room] {
        let game::Action::Invoke(sent) = delivered(&say(channel)) else {
            panic!()
        };
        assert_eq!(
            sent,
            game::Function::Chat {
                text: c"Кіт".to_owned(),
                channel
            }
        );
    }
}

/// Every step of the requests' machine is an address of the rooms, and the
/// texts are those `lobby_rooms` and the server's test have.
#[test]
fn the_rooms_ask_at_their_addresses() {
    use rooms::action::{Action as Room, Card, Crowd, NewRoom, Seat};
    use ui_model::rooms::{self as model, Command, Event, Key, Pin};
    let ask = |action: Room| {
        let call = Action::Rooms(action.clone()).call();
        assert!(matches!(
            delivered(&Action::Rooms(action)),
            game::Action::Notify(_)
        ));
        call.args
    };
    let at = |address: u32| numbers(&[address, 1]);
    assert_eq!(ask(Room::AskState), at(2_060_000_001));
    assert_eq!(ask(Room::AskForm), at(2_060_000_009));
    assert_eq!(ask(Room::ListenToChat), at(2_060_000_030));
    assert_eq!(ask(Room::AskFriendRooms), at(2_060_000_040));
    assert_eq!(ask(Room::Vote(Card::new(7).unwrap())), at(2_060_000_057));
    assert!(Card::new(8).is_none());
    let seat = Seat::new(3, 497).unwrap();
    assert_eq!(ask(Room::Remove(seat)), at(2_060_000_143));
    assert_eq!(ask(Room::MoveToOtherTeam(seat)), at(2_060_020_043));
    assert!(Seat::new(20, 0).is_none());
    let room = Key::new(13).unwrap();
    assert_eq!(ask(Room::AskMembers(room)), at(2_060_300_013));

    let requests = model::Requests::default();
    let step = requests.dispatch(Event::Command(Command::Leave), Default::default());
    assert_eq!(ask(Room::step(step).unwrap()), at(2_060_000_002));
    assert_eq!(Room::step(model::Action::Refresh), None);

    let pin = Pin::parse("0042").unwrap();
    let create = |crowd, maps: Vec<u16>| ask(Room::Create(NewRoom { crowd, maps }));
    let maps = std::iter::once(0).chain(5..=16).collect();
    assert_eq!(
        create(Crowd::Players(Pin::parse("1234").unwrap()), maps),
        [Value::from("S1C;P1234;1eff1")]
    );
    let bots = |pin, version| Crowd::WithBots {
        pin,
        size: 8,
        version,
    };
    assert_eq!(
        create(bots(None, Some(20)), vec![0]),
        [Value::from("S1C;B;1;8;20")]
    );
    assert_eq!(
        create(bots(Some(pin), None), vec![1]),
        [Value::from("S1C;B0042;2;8")]
    );
    let shown = format!(
        "{:?}",
        Room::Create(NewRoom {
            crowd: Crowd::Players(pin),
            maps: vec![]
        })
    );
    assert!(!shown.contains("42"), "{shown}");
}
