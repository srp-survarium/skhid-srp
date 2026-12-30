//! Calls made by the lobby document and its child windows. The native
//! handler reads individual fields by name and in some cases ignores
//! the tag and takes the low word. In particular a floating-point
//! quantity would silently remove an item instead of equipping it.
#![forbid(unsafe_code)]

use super::{Action, CStr, CString, Function, Notification, Parameter, Value, uint};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    profile: u32,
    id: u32,
    dictionary: u16,
    from: u8,
    to: u8,
    count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Skill { id: u32, value: u32 },
    Move(Move),
    Stack { item: Move, total: u32 },
}

impl Row {
    /// This is the entire read interface for arrays passed to the game.
    pub fn member(self, name: &str) -> Option<u32> {
        let item = match self {
            Self::Skill { id, value } => {
                return match name {
                    "id" => Some(id),
                    "value" => Some(value),
                    _ => None,
                };
            }
            Self::Stack { total, .. } if name == "count_in_inventory" => return Some(total),
            Self::Move(item) | Self::Stack { item, .. } => item,
        };
        Some(match name {
            "profile" => item.profile,
            "id" => item.id,
            "dict_id" => u32::from(item.dictionary),
            "sourceSlot" => u32::from(item.from),
            "targetSlot" => u32::from(item.to),
            "count" => item.count,
            _ => return None,
        })
    }
}

fn word(value: &Value) -> Option<u32> {
    let Value::Number(n) = value else { return None };
    uint(*n)
}

fn field(row: &Value, name: &str) -> Option<u32> {
    let Value::Object(members) = row else {
        return None;
    };
    word(members.get(name)?)
}

fn movement(row: &Value) -> Option<Move> {
    let slot = |name| match field(row, name)? {
        // ProfileSlot.HEAD through AMMO_8, inventory, shop.
        n @ (0..=22 | 100 | 200) => Some(n as u8),
        _ => None,
    };
    Some(Move {
        profile: field(row, "profile")?,
        id: field(row, "id")?,
        dictionary: field(row, "dict_id")?.try_into().ok()?,
        from: slot("sourceSlot")?,
        to: slot("targetSlot")?,
        count: field(row, "count")?,
    })
}

fn stack(row: &Value) -> Option<Row> {
    Some(Row::Stack {
        item: movement(row)?,
        total: field(row, "count_in_inventory")?,
    })
}

fn skill(row: &Value) -> Option<Row> {
    Some(Row::Skill {
        id: field(row, "id")?,
        value: field(row, "value")?,
    })
}

#[derive(Clone, Copy)]
enum Kind {
    Uint,
    Text,
    Flag,
    Sound,
    Cursor,
    Profile,
}

impl Kind {
    fn parse(self, value: &Value) -> Option<Parameter> {
        match (self, value) {
            (Self::Text, Value::String(s)) if s.len() <= 4096 => {
                Some(Parameter::Text(CString::new(s.as_str()).ok()?))
            }
            (Self::Flag, Value::Bool(v)) => Some(Parameter::Flag(*v)),
            (Self::Sound, _) => Some(Parameter::Uint(
                word(value).filter(|n| matches!(*n,0..=6 | 8..=10 | 13..=18))?,
            )),
            (Self::Cursor, _) => Some(Parameter::Uint(
                word(value).filter(|n| (1..=13).contains(n))?,
            )),
            (Self::Profile, _) => Some(Parameter::Uint(word(value).filter(|n| *n < 3)?)),
            (Self::Uint, _) => Some(Parameter::Uint(word(value)?)),
            _ => None,
        }
    }
}

// One row per fixed signature in flash/lobby_menu, including the
// dynamic calls in LocalPlayerProfile.ITEM_ARGS. Do not pass an
// arbitrary method, argument count or tag to the native dispatcher.
use Kind::{Cursor, Flag as B, Profile, Sound, Text as T, Uint as U};

const METHODS: &[(&CStr, &[Kind])] = &[
    (c"accept_changes", &[U]),
    (c"accept_decal_edit", &[U, U]),
    (c"add_friend", &[U]),
    (c"add_friend_name", &[T]),
    (c"add_ignore", &[U]),
    (c"add_ignore_name", &[T]),
    (c"ammo_container_showed", &[]),
    (c"ammo_count_updated", &[U, U]),
    (c"announce_ok_clicked", &[]),
    (c"ask_join_game", &[U]),
    (c"buy_clan_registration", &[U]),
    (c"buy_ok_clicked", &[U, U, U, B]),
    (c"buy_shop_item", &[U]),
    (c"cancel_changes", &[U]),
    (c"cancel_clan_registration", &[]),
    (c"cancel_decal_edit", &[U, U]),
    (c"cancel_player_clan_ivite", &[U]),
    (c"change_player_nickname", &[T, U]),
    (c"change_quest_faction", &[U]),
    (c"change_status_clan_team_member", &[T, U]),
    (c"chat_enter_cancel", &[]),
    (c"chat_enter_start", &[]),
    (c"chat_tab_close", &[U]),
    (c"checkbox_tournament_match_clicked", &[B]),
    (c"clan_create_rank", &[T]),
    (c"clan_match_closed", &[]),
    (c"clan_members_tab_opened", &[]),
    (c"clan_remove_rank", &[U]),
    (c"clan_team_window_opened", &[]),
    (c"clan_window_opened", &[]),
    (c"close_victory_screen", &[]),
    (c"comment_about_user", &[T, U, U]),
    (c"craft_item", &[U, U, U, U]),
    (c"create_clan", &[]),
    (c"create_clan_team", &[]),
    (c"disband_clan", &[]),
    (c"disband_clan_team", &[]),
    (c"disband_squad", &[]),
    (c"drop_upgrade_item", &[U, U]),
    (c"exit_item_upgrade", &[U]),
    (c"find_players", &[T]),
    (c"go_to_knowledge_base", &[]),
    (c"handle_drag_end", &[U]),
    (c"handle_drag_start", &[U]),
    (c"hide_chat_button", &[]),
    (c"important_message_read", &[U, U, U]),
    (c"invite_player_to_clan", &[T]),
    (c"invite_player_to_clan_team", &[T]),
    (c"invite_to_squad", &[T]),
    (c"item_reroll_opened", &[U]),
    (c"kick_member", &[U, T]),
    (c"leave_clan", &[]),
    (c"leave_clan_team", &[]),
    (c"leave_queue", &[]),
    (c"leave_squad", &[]),
    (c"modifier_choosed", &[U, U, U]),
    (c"oust_commander", &[]),
    (c"play_button_clicked", &[]),
    (c"power_off_button_click", &[]),
    (c"profile_changed", &[Profile]),
    (c"profile_rename", &[U, T]),
    (c"quest_faction_selected", &[]),
    (c"rank_down_member", &[U]),
    (c"rank_up_member", &[U]),
    (c"relocate_upgrade_item", &[U, U, U]),
    (c"remove_friend", &[U]),
    (c"remove_from_squad", &[U]),
    (c"remove_ignored", &[U]),
    (c"remove_team_member", &[T]),
    (c"request_clan_abbreviation_validation", &[T]),
    (c"request_clan_name_validation", &[T]),
    (c"request_nickname_validation", &[T]),
    (c"request_players_range", &[U, U]),
    (c"request_to_join_clan_team", &[]),
    (c"reroll_item_modifier", &[U, U, U]),
    (c"reroll_ok_clicked", &[U, U]),
    (c"reserve_clan_name", &[T, T]),
    (c"sell_ok_clicked", &[U, U]),
    (c"set_another_clan_team_commander", &[T]),
    (c"set_mouse_cursor", &[Cursor]),
    (c"show_match_result", &[U]),
    (c"show_settings", &[]),
    (c"sound_play", &[Sound]),
    (c"srp_bench_reticles", &[U, U, U]),
    (c"srp_desk_close", &[]),
    (c"srp_desk_pick", &[U, U, U, U, U, U, U, U]),
    (c"srp_desk_preview", &[U, U, U, U, U, U, U, U]),
    (c"srp_desk_view", &[U]),
    (c"srp_end_inspection", &[]),
    (c"srp_inspect_brightness", &[U, U]),
    (c"srp_inspect_brightness", &[U]),
    (c"srp_inspect_offer", &[U, U, U, U, U]),
    (c"srp_inspect_reset", &[]),
    (c"srp_inspect_reticle", &[U]),
    (c"srp_range_preview", &[U, U, U, U, U, U, U, U]),
    (c"srp_range_preview_exit", &[]),
    (c"srp_rename_item", &[U, T]),
    (c"srp_rename_loadout", &[U, T]),
    (c"srp_set_reticle", &[U, U, U, U, U]),
    (c"srp_set_upgrade_value", &[U, U, U]),
    (c"srp_switch_form", &[U]),
    (c"start_decal_edit", &[U, U]),
    (c"start_friend_message", &[T]),
    (c"start_item_upgrade", &[U]),
    (c"subsystem_activated", &[T]),
    (c"subsystem_deactivated", &[T]),
    (c"system_message_clicked", &[U, B]),
    (c"system_message_ok_clicked", &[U]),
    (c"update_battle_commander_permission", &[U, B]),
    (c"update_change_rank_permission", &[U, B]),
    (c"update_daily_message", &[T]),
    (c"update_daily_message_permission", &[U, B]),
    (c"update_invite_permission", &[U, B]),
    (c"update_kick_permission", &[U, B]),
    (c"use_drop_card", &[U, U]),
    (c"victory_screen_request_player_data", &[U, U]),
    (c"video_tutorial_hide_clicked", &[]),
    (c"video_tutorial_link_clicked", &[]),
];

/// Every name taken, for a screen's own tests to compare with.
#[cfg(test)]
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    const WITH_ROWS: [&str; 6] = [
        "skhidMove",
        "apply_profile_items",
        "apply_skills",
        "srp_near_items",
        "srp_near_modules",
        "srp_shown_kit",
    ];
    METHODS
        .iter()
        .filter_map(|(name, _)| name.to_str().ok())
        .chain(WITH_ROWS)
}

pub(super) fn parse(name: &str, values: &[Value]) -> Option<Action> {
    let (name, args) = match (name, values) {
        ("skhidMove", [Value::List(rows)]) if (1..=255).contains(&rows.len()) => {
            let moves = rows.iter().map(movement).collect::<Option<_>>()?;
            return Some(Action::Invoke(Function::Relocate(moves)));
        }
        // The game prepends the fourteen ammo/pocket slots to the
        // list and writes its length in one byte (0x2A5850).
        ("apply_profile_items", [Value::List(rows)]) if rows.len() <= 255 - 14 => {
            let items = rows.iter().map(stack).collect::<Option<_>>()?;
            (c"apply_profile_items", vec![Parameter::Rows(items)])
        }
        ("apply_skills" | "on_skills_tree_selection_changed", [Value::List(rows)])
            if rows.len() <= 255 =>
        {
            let method = if name == "apply_skills" {
                c"apply_skills"
            } else {
                c"on_skills_tree_selection_changed"
            };
            let skills = rows.iter().map(skill).collect::<Option<_>>()?;
            (method, vec![Parameter::Rows(skills)])
        }
        // InventoryList.tellNear supplies at most 256 pairs. When a
        // weapon is open its ID comes first. The kit has 23 slots.
        ("srp_near_items" | "srp_near_modules" | "srp_shown_kit", _) => {
            let (method, header, pairs) = match name {
                "srp_near_items" => (c"srp_near_items", 0, 256),
                "srp_near_modules" => (c"srp_near_modules", 1, 256),
                _ => (c"srp_shown_kit", 1, 23),
            };
            let rest = values.len().checked_sub(header)?;
            if rest > 2 * pairs || !rest.is_multiple_of(2) {
                return None;
            }
            (
                method,
                values
                    .iter()
                    .map(|value| U.parse(value))
                    .collect::<Option<_>>()?,
            )
        }
        _ => {
            let &(method, fields) = METHODS.iter().find(|(method, fields)| {
                fields.len() == values.len() && method.to_bytes() == name.as_bytes()
            })?;
            let args = fields
                .iter()
                .zip(values)
                .map(|(field, value)| field.parse(value))
                .collect::<Option<_>>()?;
            (method, args)
        }
    };
    Some(Action::Notify(Notification { name, args }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{List, Number, Object};

    fn movement_row(count: f64) -> Value {
        Object(
            [
                ("profile", 1.),
                ("id", 65538.),
                ("dict_id", 255.),
                ("sourceSlot", 100.),
                ("targetSlot", 19.),
                ("count", count),
                ("count_in_inventory", 951.),
            ]
            .map(|(key, n)| (key.to_owned(), Number(n)))
            .into(),
        )
    }

    #[test]
    fn kit_rows_reach_the_native_reader_as_exact_integers() {
        let moves = [List(vec![movement_row(27.)])];
        let Action::Invoke(Function::Relocate(items)) = parse("skhidMove", &moves).unwrap() else {
            panic!()
        };
        let row = Row::Move(items[0]);
        assert_eq!(row.member("count"), Some(27));
        assert_eq!(row.member("id"), Some(65538));
        assert_eq!(row.member("count_in_inventory"), None);
        let Action::Notify(action) = parse("apply_profile_items", &moves).unwrap() else {
            panic!()
        };
        let [Parameter::Rows(stack)] = action.args.as_slice() else {
            panic!()
        };
        assert_eq!(stack[0].member("count_in_inventory"), Some(951));
        assert_eq!(stack[0].member("targetSlot"), Some(19));
        assert_eq!(stack[0].member("value"), None);
        assert!(
            parse(
                "skhidMove",
                &[List(vec![movement_row(21.), movement_row(-2.)])]
            )
            .is_none()
        );
        assert!(parse("skhidMove", &[List(vec![movement_row(2.5)])]).is_none());
        assert!(parse("skhidMove", &[List(vec![])]).is_none());
        assert!(parse("apply_profile_items", &[List(vec![movement_row(1.); 242])]).is_none());
    }

    #[test]
    fn one_fixed_signature_per_name_and_arity() {
        let mut seen = std::collections::BTreeSet::new();
        for &(name, args) in METHODS {
            let name = name.to_str().unwrap();
            assert!(seen.insert((name, args.len())));
            let values: Vec<_> = args
                .iter()
                .map(|field| match field {
                    T => Value::String("Кіт".into()),
                    B => Value::Bool(false),
                    _ => Number(1.),
                })
                .collect();
            let Action::Notify(note) = parse(name, &values).unwrap() else {
                panic!()
            };
            assert_eq!(note.name.to_str().unwrap(), name);
            assert_eq!(note.args.len(), args.len());
        }
    }

    #[test]
    fn only_known_routes_and_correct_shapes_reach_the_handler() {
        assert!(parse("set_mouse_cursor", &[Number(0.)]).is_none());
        assert!(parse("sound_play", &[Number(7.)]).is_none());
        assert!(parse("profile_changed", &[Number(3.)]).is_none());
        assert!(
            parse(
                "srp_rename_item",
                &[Number(1.), Value::String("bad\0name".into())]
            )
            .is_none()
        );
        assert!(parse("srp_unknown", &[]).is_none());
        assert!(parse("srp_near_items", &vec![Number(1.); 512]).is_some());
        assert!(parse("srp_near_items", &vec![Number(1.); 514]).is_none());
        assert!(parse("srp_near_modules", &[]).is_none());
        assert!(parse("srp_shown_kit", &[Number(0.), Number(3.)]).is_none());
        assert!(parse("srp_shown_kit", &[Number(0.), Number(3.), Number(8.)]).is_some());
        assert!(
            parse(
                "buy_ok_clicked",
                &[Number(42.), Number(1.), Number(0.), Number(1.)]
            )
            .is_none()
        );
        assert!(
            parse(
                "buy_ok_clicked",
                &[Number(42.), Number(1.), Number(0.), Value::Bool(false)]
            )
            .is_some()
        );
    }
}
