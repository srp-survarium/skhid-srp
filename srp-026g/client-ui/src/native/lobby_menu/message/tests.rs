//! The parsers together: that every call the game makes has one part, and
//! that the calls and addresses which carry several things tell them apart.
use super::super::ids::tests::item;
use super::super::question::Question;
use super::super::ranking::Owner;
use super::super::wire::tests::{object, with};
use super::super::{cards, inventory, kits, notifications, player_info, players, range, rooms};
use super::*;

/// The executable's `root.` strings that the movie has a function for, read
/// from the 0.26g executable (138), without the four questions and the three
/// of the tutorial and the elements.
const STOCK: &[&str] = &[
    "add_chat_message",
    "add_important_message",
    "add_notification",
    "add_quest",
    "add_tab",
    "allow_match_making_settings",
    "allow_use_two_double_handed_weapons",
    "clean_highlight",
    "clear_quests",
    "close_active_window",
    "close_slide",
    "close_sync",
    "enable_second_weapon",
    "exit_decal_edit",
    "fill_char_info",
    "fill_clan_team",
    "fill_crafted_item",
    "fill_item_reroll_data",
    "fill_item_reroll_options",
    "fill_player_profile_items",
    "fill_players_search",
    "fill_skills",
    "fill_skills_progress",
    "fill_skills_properties",
    "fill_victory_screen",
    "fill_victory_screen_drop_item",
    "fill_victory_screen_player",
    "fill_victory_screen_spend_money_detailed",
    "finish_typing_message",
    "focus_chat",
    "focus_tab",
    "handle_clan_abbreviation_validation",
    "handle_clan_name_validation",
    "handle_nickname_validation",
    "next_tab",
    "on_item_sold",
    "previous_tab",
    "ranking_set_data",
    "ranking_set_player",
    "ranking_set_players_total_count",
    "remove_important_message",
    "remove_squad_player",
    "remove_tab",
    "select_player_profile",
    "set_account_money",
    "set_account_name",
    "set_active_faction",
    "set_admin_text",
    "set_ammo_bags_count",
    "set_autobuy",
    "set_change_name_cost",
    "set_channels",
    "set_clan_creation_cost",
    "set_clan_creation_enabled",
    "set_clan_creation_money_collected",
    "set_clan_daily_message",
    "set_clan_manage_permissions",
    "set_clan_name",
    "set_clan_players_list",
    "set_clan_progress",
    "set_clan_ranks",
    "set_clan_ready_players",
    "set_clan_registration_paid",
    "set_clan_reservation_enabled",
    "set_clan_window_state",
    "set_daily_bonus_data",
    "set_debug_items",
    "set_disk_query",
    "set_equipment_level",
    "set_friends_list",
    "set_games_online",
    "set_ignored_list",
    "set_items_compatibility",
    "set_loading_level",
    "set_localization_data",
    "set_local_player",
    "set_mm_current_time",
    "set_mm_description",
    "set_mm_level",
    "set_mm_percent",
    "set_mm_search_properties",
    "set_mm_search_range",
    "set_mm_sync_state",
    "set_play_button_enabled",
    "set_play_button_state",
    "set_player_region",
    "set_players_online",
    "set_premium_exchange_rate",
    "set_premium_state",
    "set_premium_store",
    "set_profile_cost",
    "set_profile_slots_restrictions",
    "set_props_data",
    "set_quest_active_faction",
    "set_quest_reward_multiplier",
    "set_quick_slot_size",
    "set_reroll_cost",
    "set_squad_commander_mode",
    "set_squad_player",
    "set_squad_player_type",
    "set_sybsystem_active",
    "set_sybsystem_enabled",
    "set_tutorial_rewards",
    "set_ui_element_lock_state",
    "setup_bundle_data",
    "setup_inventory_data",
    "setup_item_craft_chances",
    "setup_item_craft_prices_general",
    "setup_item_craft_prices_premium",
    "setup_level_data",
    "setup_player_profiles",
    "setup_player_progress",
    "setup_shop_items",
    "set_warning_text",
    "show_character_toggle",
    "show_clan_match_window",
    "show_daily_reward_window",
    "show_friends_toggle",
    "show_inventory_toggle",
    "show_loading_screen",
    "show_match_making",
    "show_notes_tutorial_link",
    "show_shop_toggle",
    "show_squad",
    "show_sync",
    "show_system_message",
    "show_victory_screen",
    "show_video_tutorial_link",
    "update_inventory_item",
    "update_player_items_weight",
    "update_profile_slots_count",
];

/// Two on children of the document, three the movie never had, and ours.
const MORE: &[&str] = &[
    "_itemDescriptor.setItemsDictionary",
    "shop_list.fillSellers",
    "add_chat_recent",
    "set_fps",
    "set_viewport",
    "set_kit_modifiers",
    "srp_desk_close",
    "srp_desk_open",
    "srp_faces",
    "srp_lobby_state",
    "srp_lobby_window",
    "srp_offline",
    "srp_scene_fade",
    "toggle_interface",
];

/// Functions of the old movie that nothing calls, a few of each part, the
/// tutorial's, and what the movie refused.
const NEVER: &[&str] = &[
    "add_mm_player",
    "add_report",
    "add_squad_invite",
    "apply_char_stats",
    "apply_mm_players",
    "clear_channel",
    "close_system_message",
    "create_perk_tree",
    "create_perk_trees",
    "fade_in",
    "fade_out",
    "fill_craft_data",
    "fill_player_data",
    "fill_victory_screen_match_bonus",
    "fill_victory_screen_spend_money",
    "handle_daily_message_validation",
    "highlight_element",
    "lock_paperdoll",
    "name_change_answer",
    "remove_highlight",
    "remove_mm_player",
    "remove_quest",
    "remove_report",
    "set_achievements",
    "set_add_profile_button_enabled",
    "set_add_profile_button_hint",
    "set_admin_message",
    "setBatteryEnabled",
    "set_change_name_properties",
    "set_char_stats",
    "set_clan_players_required",
    "set_craft_premium_cost",
    "set_craft_regular_cost",
    "set_drop_items_properties",
    "set_faction_bonus",
    "set_item_props_data",
    "set_item_props_min_max_values",
    "set_minimum_ammo",
    "set_mm_average_time",
    "set_mm_mode",
    "set_mm_place",
    "set_mm_players",
    "set_mm_progress",
    "set_mm_status",
    "set_mode",
    "set_ping",
    "setPlayerInfo",
    "set_player_speed",
    "set_status_message",
    "setTDMEnabled",
    "set_upgrade_slots_restrictions",
    "setup_shop_data",
    "set_vouchers_data",
    "show_chat",
    "show_choose_faction_message",
    "show_disk_query",
    "show_loading_wheels",
    "show_quest_selector",
    "srp_desk_refused",
    "start_message",
    "switch_mm_to_def",
    "switch_mm_to_loading",
    "update_profile_experience",
    "update_quest",
    "highlight_element",
    "highlight_inventory_items",
    "remove_items_filter",
    "questWindow.setControlsEnabled",
    "show_slide",
    "show_survival_notes",
    "show_tutorial_choose_name_message",
    "show_tutorial_complete_message",
    "set_premium_discount_store",
    "show_premium_discount",
    "show_premium_post_reward",
    "start_decal_edit",
    "itemDescriptor.setItemsDictionary",
    "",
    "set_fps ",
    "root.set_fps",
];

/// Arguments no call has: a known name refuses them as such.
const WRONG: &[Value] = &[Value::Undefined, Value::Null, Value::Undefined];

#[test]
fn every_call_of_the_game_has_exactly_one_part() {
    let mut seen = std::collections::BTreeSet::new();
    for name in STOCK.iter().chain(MORE) {
        assert!(seen.insert(name), "{name} twice");
        assert_eq!(Message::parse(name, WRONG), Err(Fault::Argument), "{name}");
        let parts = PARTS
            .iter()
            .filter(|parse| parse(name, WRONG) != Err(Fault::UnknownMethod))
            .count();
        let split = [
            "ranking_set_data",
            "add_important_message",
            "show_system_message",
        ]
        .contains(name);
        let nothing = NOTHING.iter().any(|(known, _)| known == name);
        assert_eq!(
            parts + usize::from(split) + usize::from(nothing),
            1,
            "{name}"
        );
        assert_eq!(Question::parse(name, &[]), None, "{name}");
    }
    assert_eq!(STOCK.len(), 131);
}

#[test]
fn a_name_the_game_never_calls_is_no_method() {
    for name in NEVER {
        assert_eq!(
            Message::parse(name, &[]),
            Err(Fault::UnknownMethod),
            "{name}"
        );
        assert_eq!(
            Message::parse(name, &[1u32.into()]),
            Err(Fault::UnknownMethod),
            "{name}"
        );
    }
}

#[test]
fn what_is_gone_is_taken_with_its_own_arguments() {
    let nothing = |name, args: &[Value]| Message::parse(name, args);
    for (name, args) in [
        ("clean_highlight", vec![]),
        ("set_fps", vec![60u32.into()]),
        ("set_viewport", vec![1280u32.into(), 720u32.into()]),
        ("set_reroll_cost", vec![0u32.into(), 0u32.into()]),
        ("set_premium_state", vec![0u32.into(), "".into()]),
        ("show_notes_tutorial_link", vec![false.into(), 0u32.into()]),
    ] {
        assert_eq!(nothing(name, &args), Ok(Message::Nothing), "{name}");
    }
    assert_eq!(
        nothing("clean_highlight", &[0u32.into()]),
        Err(Fault::Argument)
    );
    assert_eq!(nothing("set_fps", &["60".into()]), Err(Fault::Argument));
}

/// The six senders of `add_important_message`.
#[test]
fn an_important_message_goes_where_its_type_says() {
    let row = object([
        ("id", 9u32.into()),
        ("type", 0u32.into()),
        ("sender_name", "[VG] Stalker".into()),
        ("message_body", "wants to be friends".into()),
        ("level", 3u32.into()),
        ("faction_id", 2u32.into()),
        ("nickname", "Stalker".into()),
        ("reward", 500u32.into()),
        ("skill_level", 14u32.into()),
        ("reward_amount", 0u32.into()),
    ]);
    let parse = |kind: u32| {
        let row = with(&row, "type", Some(kind.into()));
        Message::parse("add_important_message", &[row])
    };
    use invitations::message::{Group, Kind, Message as Invitation};
    for (code, kind) in [
        (0, Kind::Friend),
        (1, Kind::Group(Group::Squad)),
        (3, Kind::Group(Group::Clan)),
        (4, Kind::Group(Group::ClanTeam)),
    ] {
        let (got, sender) = match parse(code) {
            Ok(Message::Invitations(Invitation::Asked(request))) => (Kind::Friend, request.sender),
            Ok(Message::Invitations(Invitation::Invited(invite))) => {
                (Kind::Group(invite.group), invite.sender)
            }
            other => panic!("{code}: {other:?}"),
        };
        assert_eq!((got, got.code()), (kind, code));
        assert_eq!(sender, "[VG] Stalker");
    }
    use notifications::message::Message as Notification;
    assert!(matches!(
        parse(2),
        Ok(Message::Notifications(Notification::Rank { rank: 3, .. }))
    ));
    assert!(matches!(
        parse(6),
        Ok(Message::Notifications(Notification::Referral {
            reward: 500,
            ..
        }))
    ));
    assert!(matches!(
        parse(8),
        Ok(Message::Notifications(Notification::Level {
            silver: None,
            ..
        }))
    ));
    assert_eq!(parse(7), Ok(Message::Nothing));
    assert_eq!(parse(5), Err(Fault::Argument));
    // The sender of the seventh writes nothing else.
    let bare = object([("type", 7u32.into())]);
    assert_eq!(
        Message::parse("add_important_message", &[bare]),
        Ok(Message::Nothing)
    );
}

#[test]
fn the_games_boxes_are_of_three_kinds() {
    use dialogs::message::Message as Dialog;
    let parse = |id: u32, kind: &str, body: Value| {
        Message::parse("show_system_message", &[id.into(), kind.into(), body])
    };
    assert_eq!(
        parse(0, "debug", "Not signed in".into()),
        Ok(Message::Dialogs(Dialog::Tell {
            id: None,
            text: "Not signed in".into()
        }))
    );
    assert_eq!(
        parse(216, "ask_system_message", "Promote?".into()),
        Ok(Message::Dialogs(Dialog::Ask {
            id: MessageId(216),
            text: "Promote?".into()
        }))
    );
    // Nobody could answer it.
    assert_eq!(
        parse(0, "ask_system_message", "Promote?".into()),
        Err(Fault::Argument)
    );
    let mission = missions::message::tests::mission_row();
    let ended = with(&mission, "status", Some(2u32.into()));
    assert!(matches!(
        parse(0, "quest_message", ended),
        Ok(Message::Notifications(
            notifications::message::Message::Mission { .. }
        ))
    ));
    assert_eq!(parse(0, "ok", "x".into()), Err(Fault::Argument));
    assert_eq!(parse(0, "debug", 1u32.into()), Err(Fault::Argument));
}

#[test]
fn an_address_has_one_owner_from_its_first_to_its_last() {
    use Owner::*;
    for (place, owner) in [
        (0, None),
        (1, Some(Players)),
        (1_999_999_999, Some(Players)),
        (2_000_000_000, None),
        (2_050_000_000, None),
        (2_051_008_061, None),
        (2_059_999_999, None),
        (2_060_000_000, Some(Rooms)),
        (2_079_999_999, Some(Rooms)),
        (2_080_000_000, None),
        (2_084_999_999, None),
        (2_085_000_000, Some(Range)),
        (2_085_000_001, None),
        (2_090_000_000, Some(Loadouts)),
        (2_090_000_001, None),
        (2_093_999_999, None),
        (2_094_000_000, Some(ItemNames)),
        (2_094_000_001, Some(KitNames)),
        (2_094_000_002, Some(LoadoutNames)),
        (2_094_000_003, None),
        (2_095_000_001, None),
        (2_096_000_000, Some(HideOwned)),
        (2_096_000_001, None),
        (2_097_000_000, Some(Faces)),
        (2_097_000_010, None),
        (2_097_499_999, None),
        (2_097_500_000, Some(Mark)),
        (2_097_500_001, Some(Rolls)),
        (2_097_500_002, None),
        (2_097_600_000, Some(PlayerSkills)),
        (2_098_000_000, None),
        (2_100_000_000, None),
        (2_199_999_999, None),
        (2_200_000_000, Some(Replay)),
        (2_200_000_001, None),
        (u32::MAX, None),
    ] {
        assert_eq!(Owner::of(place), owner, "{place}");
    }
}

/// Rows as the movie's own tests send them: a place and a line.
pub fn answer(first: u32, lines: &[&str]) -> Reply<Message> {
    let rows = (first..)
        .zip(lines)
        .map(|(place, &line)| object([("place", place.into()), ("nickname", line.into())]));
    Message::parse("ranking_set_data", &[Value::List(rows.collect())])
}

#[test]
fn each_answer_reaches_its_part() {
    assert!(matches!(
        answer(2_060_000_000, &["S1;L;1;0", "9;1;0;8;1;0;0;0;0;Open;0;15;;15"]),
        Ok(Message::Rooms(rooms::message::Answer::List(list))) if list.all().len() == 1
    ));
    assert_eq!(
        answer(2_085_000_000, &["R1;prepare"]),
        Ok(Message::Range(range::message::Message::Answer(
            ui_model::range::Answer::Prepare
        )))
    );
    // The same version at another address is a replay's.
    assert!(matches!(
        answer(2_200_000_000, &["R1;ready;0000002a;1"]),
        Ok(Message::Notifications(_))
    ));
    assert_eq!(
        answer(2_085_000_000, &["R1;ready;0000002a;1"]),
        Err(Fault::Argument)
    );
    assert!(matches!(
        answer(2_090_000_000, &["P2;L;0;0;1;0"]),
        Ok(Message::Kits(kits::message::Message::Loadouts(_)))
    ));
    assert_eq!(
        answer(2_097_500_000, &["K1;1"]),
        Ok(Message::Kits(kits::message::Message::Mark(
            kits::message::Mark::Done
        )))
    );
    assert!(matches!(
        answer(2_097_000_000, &["F1;0;0;1"]),
        Ok(Message::Cards(cards::message::Message::Faces { .. }))
    ));
    assert_eq!(
        answer(2_096_000_000, &["H1;1"]),
        Ok(Message::Shop(shop::message::Message::HideOwned(true)))
    );
    // An answer of one row brings no other.
    assert_eq!(
        answer(2_096_000_000, &["H1;1", "H1;1"]),
        Err(Fault::Argument)
    );
    // Every row of these stands at the address itself.
    let roll = |id: &str| {
        object([
            ("place", 2_097_500_001u32.into()),
            ("nickname", format!("S2{id}deadbeef000005dc0").into()),
        ])
    };
    let rolls = Value::List(vec![roll("0000000d"), roll("0000000e")]);
    assert!(matches!(
        Message::parse("ranking_set_data", &[rolls]),
        Ok(Message::Workshop(workshop::message::Message::Rolls(rolls))) if rolls.len() == 2
    ));
}

/// From the rows the server is held to, each as its own type.
#[test]
fn every_answer_of_the_rooms_reaches_them() {
    use rooms::message::tests::{cases, rows_of, server_rows};
    for case in cases() {
        let rows = rows_of(case);
        let lines: Vec<&str> = rows.iter().map(|row| &*row.line).collect();
        let routed = answer(rows[0].place, &lines);
        assert_eq!(routed, Ok(Message::Rooms(server_rows(case))), "{case}");
    }
}

/// A header's page, then rows whose places are the ids of what is named.
#[test]
fn names_come_with_the_ids_of_what_they_name() {
    let list = |head: (u32, &str), names: &[(u32, &str)]| {
        let rows = std::iter::once(&head)
            .chain(names)
            .map(|&(place, line)| object([("place", place.into()), ("nickname", line.into())]));
        Message::parse("ranking_set_data", &[Value::List(rows.collect())])
    };
    let Ok(Message::Inventory(inventory::message::Message::Names(names))) =
        list((2_094_000_000, "N1;1;0;1"), &[(13, "Old; faithful")])
    else {
        panic!()
    };
    assert_eq!(names.why, inventory::message::NamesFor::Rename);
    assert_eq!(names.names, [(item(13), "Old; faithful".to_owned())]);
    let Ok(Message::Kits(kits::message::Message::LoadoutNames(names))) =
        list((2_094_000_002, "N3;0;0;1"), &[(5, "Night")])
    else {
        panic!()
    };
    assert_eq!(names.names[0].0.number(), 5);
    let Ok(Message::PlayerInfo(player_info::message::Message::Names(names))) =
        list((2_094_000_001, "N2;0;1"), &[(2 << 8 | 7, "Mine")])
    else {
        panic!()
    };
    assert_eq!(
        names.names,
        [(2, ui_model::slots::Slot::Weapon1, "Mine".to_owned())]
    );
    for (head, names) in [
        ((2_094_000_000, "N3;1;0;1"), vec![]),
        ((2_094_000_000, "N1;3;0;1"), vec![]),
        ((2_094_000_000, "N1;1;0;1"), vec![(0, "x")]),
        ((2_094_000_002, "N3;0;0;1"), vec![(6, "x")]),
        ((2_094_000_001, "N2;0;1"), vec![(23, "x")]),
    ] {
        assert_eq!(list(head, &names), Err(Fault::Argument), "{head:?}");
    }
}

#[test]
fn a_players_skills_are_as_many_as_said() {
    use super::super::ids::SkillId;
    let skills = answer(2_097_600_000, &["G1;3", "101.5,203.2", "501.1"]);
    assert_eq!(
        skills,
        Ok(Message::PlayerInfo(player_info::message::Message::Skills(
            vec![(SkillId(101), 5), (SkillId(203), 2), (SkillId(501), 1)]
        )))
    );
    assert!(answer(2_097_600_000, &["G1;0"]).is_ok());
    assert_eq!(
        answer(2_097_600_000, &["G1;2", "101.5"]),
        Err(Fault::Argument)
    );
}

#[test]
fn a_page_of_players_may_be_empty_and_needs_every_member() {
    let empty = Message::parse("ranking_set_data", &[Value::List(vec![])]);
    let page = |players| Ok(Message::Players(players::message::Message::Page(players)));
    assert_eq!(empty, page(vec![]));
    let row = object([
        ("place", 1u32.into()),
        ("nickname", "Stalker".into()),
        ("ranking", 500u32.into()),
        ("ranking_diff", 137.into()),
    ]);
    let parse = |row: &Value| Message::parse("ranking_set_data", &[Value::List(vec![row.clone()])]);
    super::super::wire::tests::needs_every_member(&row, parse);
    // An answer among the players is nobody's.
    let odd = with(&row, "place", Some(2_050_000_000u32.into()));
    assert_eq!(parse(&odd), Err(Fault::Argument));
}
