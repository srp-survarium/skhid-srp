use super::*;
use crate::native::hud::read::testing::{numbers, refused, row, with};
use std::collections::BTreeSet;

fn s(text: &str) -> Value {
    text.into()
}

fn n(number: f64) -> Value {
    number.into()
}

fn b(flag: bool) -> Value {
    flag.into()
}

fn parse(path: &str, args: &[Value]) -> Message {
    Message::parse(path, args).unwrap_or_else(|fault| panic!("{path} {args:?}: {fault:?}"))
}

fn quick_item() -> Value {
    row(&[
        ("slot_id", n(2.)),
        ("icon_row", n(4.)),
        ("icon_column", n(1.)),
        ("count", n(3.)),
        ("cooldown", n(40.)),
        ("timer", n(12.)),
        ("is_artefact", n(0.)),
        ("enabled", b(true)),
        ("hotkey", s("3")),
    ])
}

fn map_player() -> Value {
    row(&[
        ("player_id", n(11.)),
        ("team", n(1.)),
        ("player_pos_x", n(-38.)),
        ("player_pos_y", n(18.25)),
        ("player_rotation_in_rad", n(0.6)),
        ("is_local_player", b(false)),
        ("is_carrying_item", b(true)),
        ("is_squad_player", b(false)),
    ])
}

fn map_object() -> Value {
    row(&[
        ("id", n(0.)),
        ("type", s("base_highlighted")),
        ("pos_x", n(-1.5)),
        ("pos_y", n(2.)),
    ])
}

fn list_player() -> Value {
    row(&[
        ("id", n(17.)),
        ("team", n(2.)),
        ("name", s("[ABC] Ворон")),
        ("ping", n(66.)),
        ("rank", n(0.)),
        ("artifacts", n(0.)),
        ("squad_state", n(1.)),
        ("squad_id", n(3.)),
    ])
}

fn scores() -> Value {
    row(&[
        ("id", n(17.)),
        ("kills", n(3.)),
        ("deaths", n(2.)),
        ("ping", n(66.)),
        ("rank", n(-20.)),
        ("artifacts", n(0.)),
    ])
}

fn item() -> Value {
    row(&[
        ("dictId", n(363.)),
        ("name", s("SpecterDR")),
        ("category", n(8.)),
        ("icon_row", n(3.)),
        ("icon_column", n(5.)),
        ("is_stack", b(false)),
        ("additional_slots", vec![n(1.), n(0.)].into()),
        ("weight", n(0.4)),
    ])
}

fn kit() -> Value {
    let worn = row(&[
        ("dictId", n(363.)),
        ("slotId", n(7.)),
        ("condition_or_stack", n(100.)),
        ("enabled", b(true)),
    ]);
    row(&[
        ("name", s("First")),
        ("level", n(1.)),
        ("state", n(0.)),
        ("items", vec![worn].into()),
        ("item_slots", n(2.)),
        ("artifact_slots", n(1.)),
    ])
}

/// A match's, 0x2095BE, with the channels of 0xA74A78.
fn tab() -> Value {
    row(&[
        ("id", n(4.)),
        ("name", s("Team")),
        ("icon", n(0.)),
        ("channel_to_send", n(6.)),
        ("channels", numbers(&[6., 5., 8., 2.]).into()),
        ("closable", b(false)),
        ("save_history", b(true)),
    ])
}

fn death() -> Value {
    row(&[
        ("action_id", n(1.)),
        ("who_name", s("Wolf")),
        ("who_team", n(2.)),
        ("victim_name", s("Fox")),
        ("victim_team", n(1.)),
        ("object_icon", n(200.)),
        ("extra_icon", n(1.)),
        ("penetration_icon", n(1.)),
        ("ricochet_icon", n(0.)),
        ("pain_icon", n(0.)),
        ("mastery_icon", n(0.)),
    ])
}

fn task() -> Value {
    row(&[
        ("faction_id", n(1.)),
        ("quest_icon", n(4.)),
        ("current_progress", n(0.25)),
        ("required", n(1.)),
        ("is_ratio", b(true)),
        ("tasks", vec![row(&[("text", s("Kill"))])].into()),
    ])
}

/// One good call of every method, as its sender makes it. The modes' are
/// their own tests'.
fn calls() -> Vec<(&'static str, Vec<Value>)> {
    let one = |value: Value| vec![value];
    let rows = |value: Value| vec![Value::List(vec![value])];
    let kinds = row(&[("icon", n(3.)), ("name", s("5.45")), ("count", n(90.))]);
    let mut calls = vec![
        ("reset", vec![]),
        ("set_localization_data", one(row(&[("key", s("Text"))]))),
        ("hide_interface", one(b(true))),
        ("interface_hidden", vec![]),
        ("srp_hud_options", numbers(&[1., 0., 1., 0., 1.])),
        ("set_local_player", one(s("Wolf"))),
        ("show_tutorial_slide", vec![b(false), n(0.)]),
        (
            "damage_fill_names",
            rows(row(&[("index", n(0.)), ("name", s("arm"))])),
        ),
        (
            "set_game_stats",
            vec![n(2.), n(143.), n(38.), b(false), b(false)],
        ),
        ("show_warning_indicator", vec![]),
        ("set_body_part_hp", numbers(&[5., 0.4, 0.5])),
        ("reset_damage_indicator", vec![]),
        ("hit_player", numbers(&[-1.2, 1.])),
        ("show_stamina", one(b(true))),
        ("set_stamina", one(n(0.75))),
        (
            "update_current_player_weapon_stats",
            vec![
                vec![kinds].into(),
                n(0.),
                n(3.),
                b(true),
                n(30.),
                b(false),
                n(2.5),
                n(1.),
            ],
        ),
        (
            "crosshair_enemy_hit",
            vec![n(0.6), n(200.), b(true), b(false)],
        ),
        ("srp_hold_charge", numbers(&[6., 999.])),
        ("add_effect", numbers(&[4., 1.])),
        ("update_effect", numbers(&[2., 65.])),
        ("remove_effect", numbers(&[0.])),
        ("set_dead_black", one(b(true))),
        ("show_slots", one(b(true))),
        ("fill_slot", one(quick_item())),
        (
            "set_quick_slot_activity",
            numbers(&[6., 5., 2., 9., 800_000.]),
        ),
        ("set_minimap_position", numbers(&[0.])),
        ("set_minimap_props", one(row(&[("map", s("level_01"))]))),
        ("set_rotable", one(b(true))),
        ("update_local_player", numbers(&[-20., 0., 0.6, 2.])),
        ("update_players", rows(map_player())),
        ("update_objects", rows(map_object())),
        ("show_map_names", one(b(true))),
        ("list_set_players", rows(list_player())),
        ("list_update_player", one(scores())),
        ("set_online_player", vec![s("[ABC] Ворон"), b(false)]),
        ("show_player_list", one(b(true))),
        ("srp_player_menu", numbers(&[17., 1., 1., 2.])),
        ("srp_voice_menu", numbers(&[17., 1., 0.])),
        ("srp_friend_request", numbers(&[17., 1.])),
        ("srp_chat_mute", numbers(&[17., 0.])),
        ("srp_voice_mute", numbers(&[17., 1.])),
        (
            "srp_voice_talking",
            vec![s("Wolf"), s("mate"), s("Fox"), s("opponent")],
        ),
        ("itemDescriptor.setItemsDictionary", rows(item())),
        ("setup_player_profiles", rows(kit())),
        ("select_player_profile", numbers(&[2.])),
        ("show_profiles_selector", one(b(true))),
        ("select_kit_key", numbers(&[0.])),
        (
            "srp_kit_preview",
            numbers(&[0., 3., 1., 1., 760., 0., 0., 0., 0., 0.]),
        ),
        (
            "set_channels",
            rows(row(&[("id", n(2.)), ("color", s("Red"))])),
        ),
        ("add_tab", one(tab())),
        ("remove_tab", numbers(&[4.])),
        (
            "add_chat_message",
            one(row(&[("type", n(6.)), ("text", s("Привіт"))])),
        ),
        ("focus_chat", one(b(true))),
        ("next_tab", vec![]),
        ("previous_tab", vec![]),
        ("finish_typing_message", vec![]),
        ("active_tab_id", vec![]),
        ("add_log_message", one(death())),
        ("set_context", vec![s("Using"), n(40.), n(500.)]),
        ("show_artefact_offer", one(s("st_pickup_item"))),
        ("set_warning_message", vec![s("Lost"), n(1000.)]),
        (
            "srp_perf_readout",
            numbers(&[143., 70., 21., 48., 63., 31., 40., 3., 2970., 4096.]),
        ),
        ("show_quests_progress", one(b(true))),
        ("set_quests_alpha", one(n(0.8))),
        ("set_quests_progress", rows(task())),
    ];
    calls.extend(modes::tests::calls());
    calls
}

#[test]
fn every_call_belongs_to_one_part_and_no_other() {
    let calls = calls();
    let names: BTreeSet<_> = calls.iter().map(|(name, _)| *name).collect();
    assert_eq!((names.len(), calls.len()), (90, 90));
    for (name, args) in &calls {
        let known = PARTS
            .iter()
            .filter(|parse| !matches!(parse(name, args), Err(Fault::UnknownMethod)));
        assert_eq!(known.count(), 1, "{name}");
        parse(name, args);
    }
}

#[test]
fn a_call_with_other_arguments_is_the_senders_fault() {
    for (name, args) in calls() {
        // One argument more, one less, and each of another kind.
        let mut wrong = vec![[args.clone(), vec![Value::Null]].concat()];
        if let Some((_, fewer)) = args.split_last() {
            wrong.push(fewer.to_vec());
        }
        for at in 0..args.len() {
            let mut other = args.clone();
            other[at] = Value::Undefined;
            wrong.push(other);
        }
        refused(Message::parse, name, &wrong);
    }
}

#[test]
fn a_name_the_game_never_calls_is_no_method() {
    for name in [
        // Functions of the old movie nothing calls.
        "set_fps_stats",
        "show_context",
        "set_teams_names",
        "focus_tab",
        "show_chat",
        // Sent to every movie, and to the lobby.
        "set_viewport",
        "_itemDescriptor.setItemsDictionary",
        "",
    ] {
        assert_eq!(Message::parse(name, &[]), Err(Fault::UnknownMethod));
    }
    assert_eq!(
        Message::parse_field("player_list.players.team1.textColor", &n(0.)),
        Err(Fault::Target)
    );
}

#[test]
fn the_games_rows_refuse_a_field_missing_or_of_another_kind() {
    // (call, its row, whether the row is one of a list, optional fields)
    let rows: [(&str, Value, bool, &[&str]); 12] = [
        ("fill_slot", quick_item(), false, &["hotkey"]),
        ("update_players", map_player(), true, &[]),
        ("update_objects", map_object(), true, &[]),
        (
            "list_set_players",
            list_player(),
            true,
            // Always the same or said twice: not read.
            &["ping", "rank", "artifacts", "squad_state"],
        ),
        (
            "list_update_player",
            scores(),
            false,
            &["ping", "artifacts"],
        ),
        (
            "itemDescriptor.setItemsDictionary",
            item(),
            true,
            &["weight"],
        ),
        ("setup_player_profiles", kit(), true, &[]),
        ("add_tab", tab(), false, &[]),
        ("add_log_message", death(), false, &["mastery_icon"]),
        ("set_quests_progress", task(), true, &["faction_id"]),
        (
            "add_chat_message",
            row(&[("type", n(6.)), ("text", s("x"))]),
            false,
            &[],
        ),
        (
            "set_channels",
            row(&[("id", n(9.)), ("color", s("White"))]),
            true,
            &[],
        ),
    ];
    for (name, good, listed, unread) in rows {
        let call = |row: Value| vec![if listed { vec![row].into() } else { row }];
        let Value::Object(fields) = &good else {
            unreachable!()
        };
        for field in fields.keys() {
            let missing = call(with(&good, field, None));
            if unread.contains(&field.as_str()) {
                parse(name, &missing);
            } else {
                let other = call(with(&good, field, Some(Value::Null)));
                refused(Message::parse, name, &[missing, other]);
            }
        }
    }
}

#[test]
fn a_number_outside_a_closed_set_is_refused() {
    for (name, args) in [
        ("srp_hud_options", numbers(&[3., 0., 0., 0., 0.])),
        ("srp_hud_options", numbers(&[0., 2., 0., 0., 0.])),
        (
            "set_game_stats",
            vec![n(4.), n(60.), n(10.), b(false), b(false)],
        ),
        (
            "set_game_stats",
            vec![n(1.), n(60.), n(10.), b(true), b(false)],
        ),
        ("set_body_part_hp", numbers(&[0., 1., 0.5])),
        ("set_body_part_hp", numbers(&[7., 1., 0.5])),
        (
            "crosshair_enemy_hit",
            vec![n(1.), n(200.), b(true), b(true)],
        ),
        ("srp_hold_charge", numbers(&[7., 1.])),
        ("srp_hold_charge", numbers(&[0., 1001.])),
        ("add_effect", numbers(&[5., 0.])),
        ("add_effect", numbers(&[4., 256.])),
        ("set_quick_slot_activity", numbers(&[0., 8., 0., 0.])),
        ("set_quick_slot_activity", numbers(&[0., 5., 1., 1.])),
        ("set_quick_slot_activity", numbers(&[0., 2., 1., 1., 1.])),
        ("update_local_player", numbers(&[0., 0., 0., 4.])),
        ("srp_player_menu", numbers(&[20., 0., 0., 0.])),
        ("srp_player_menu", numbers(&[0., 0., 0., 3.])),
        ("srp_voice_talking", vec![s("Wolf"), s("enemy")]),
        ("select_kit_key", numbers(&[3.])),
        (
            "srp_perf_readout",
            numbers(&[1., 1., 1., 1., 1., 1., 1., 1., 1.]),
        ),
        ("show_artefact_offer", vec![]),
        ("show_artefact_offer", vec![s("a"), s("b"), s("c")]),
    ] {
        refused(Message::parse, name, &[args]);
    }
    for (name, row, field, value) in [
        ("fill_slot", quick_item(), "slot_id", n(7.)),
        ("fill_slot", quick_item(), "enabled", b(false)),
        ("fill_slot", quick_item(), "count", n(0.)),
        ("add_log_message", death(), "action_id", n(6.)),
        ("add_log_message", death(), "who_team", n(3.)),
        ("add_tab", tab(), "channel_to_send", n(11.)),
    ] {
        refused(
            Message::parse,
            name,
            &[vec![with(&row, field, Some(value))]],
        );
    }
    for (name, row, field, value) in [
        ("update_players", map_player(), "player_id", n(20.)),
        ("update_objects", map_object(), "type", s("flag")),
        ("list_set_players", list_player(), "team", n(0.)),
        ("setup_player_profiles", kit(), "state", n(3.)),
        ("itemDescriptor.setItemsDictionary", item(), "dictId", n(0.)),
    ] {
        let rows = Value::List(vec![with(&row, field, Some(value))]);
        refused(Message::parse, name, &[vec![rows]]);
    }
    refused(
        Message::parse,
        "setup_player_profiles",
        &[vec![vec![kit(); 4].into()]],
    );
}

#[test]
fn an_empty_text_or_a_zero_that_means_none_is_none() {
    assert_eq!(
        parse("show_artefact_offer", &[s("")]),
        Message::Prompt(prompt::Message::Offer(None))
    );
    assert_eq!(
        parse(
            "show_artefact_offer",
            &[s("st_weapon_pick_up"), s("АКС-74")]
        ),
        Message::Prompt(prompt::Message::Offer(Some(prompt::Offer {
            key: "st_weapon_pick_up".into(),
            value: Some("АКС-74".into()),
        })))
    );
    assert_eq!(
        parse("set_context", &[s(""), n(0.), n(1000.)]),
        Message::Prompt(prompt::Message::Use(prompt::Line::default()))
    );
    assert_eq!(
        parse("srp_hold_charge", &numbers(&[6., 0.])),
        Message::Crosshair(crosshair::Message::Charge(crosshair::Charge::None))
    );
    assert_eq!(
        parse("srp_perf_readout", &[]),
        Message::Readout(readout::Message(None))
    );
    assert_eq!(
        parse("srp_voice_talking", &[]),
        Message::Speakers(speakers::Message(vec![]))
    );
    let used_up = with(&quick_item(), "enabled", Some(b(false)));
    let used_up = with(&used_up, "count", Some(n(0.)));
    let Message::QuickSlots(quick_slots::Message::Fill(_, item)) = parse("fill_slot", &[used_up])
    else {
        panic!("not a cell")
    };
    assert_eq!((item.kind, item.count), (quick_slots::Kind::Stack, 0));
    let Message::TabList(tab_list::Message::Players(players)) = parse(
        "list_set_players",
        &[vec![with(&list_player(), "squad_id", Some(n(0.)))].into()],
    ) else {
        panic!("not the list")
    };
    assert_eq!(players[0].squad, None);
}

#[test]
fn a_batterys_news_has_neither_victim_nor_death() {
    let found = ["victim_name", "penetration_icon", "ricochet_icon"]
        .iter()
        .fold(with(&death(), "action_id", Some(n(3.))), |row, field| {
            with(&row, field, None)
        });
    assert_eq!(
        parse("add_log_message", &[found]),
        Message::Feed(feed::Message::Battery {
            who: feed::Name {
                name: "Wolf".into(),
                whose: feed::Whose::Own,
            },
            what: feed::Battery::Found,
        })
    );
}

#[test]
fn the_games_three_fields_are_the_tab_lists() {
    use ids::Side;
    use tab_list::Message as List;
    let field = |path: &str, value: Value| {
        Message::parse_field(&format!("player_list.players.{path}"), &value)
    };
    assert_eq!(
        field("team1.text", s("Ours")),
        Ok(Message::TabList(List::TeamName(Side::Ally, "Ours".into())))
    );
    assert_eq!(
        field("team2.text", s("Theirs")),
        Ok(Message::TabList(List::TeamName(
            Side::Enemy,
            "Theirs".into()
        )))
    );
    assert_eq!(
        field("team2.textColor", n(16_711_680.)),
        Ok(Message::TabList(List::EnemyColour(0xFF0000)))
    );
    assert_eq!(field("team1.text", n(1.)), Err(Fault::Argument));
    assert_eq!(field("team2.textColor", s("Red")), Err(Fault::Argument));
}
