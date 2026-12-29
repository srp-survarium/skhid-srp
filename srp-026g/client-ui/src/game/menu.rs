//! The main menu's two callback protocols. The original options handler
//! reads numbers at +8 without consulting a type tag. Added settings
//! exchange UTF-8 strings through OptionsCall on the same thread.
#![forbid(unsafe_code)]

use super::{Action, Function, Notification, Parameter, uint};
use crate::Value;
use std::ffi::{CStr, CString};

const OPTIONS: &[&CStr] = &[
    c"srp_bind_hold",
    c"srp_bind_key",
    c"srp_borderless",
    c"srp_dxvk",
    c"srp_dxvk_dedicated_gpu",
    c"srp_dxvk_frame_limit",
    c"srp_dxvk_low_latency",
    c"srp_dxvk_overlay",
    c"srp_dxvk_tear_free",
    c"srp_hide_crosshair",
    c"srp_hide_hit_markers",
    c"srp_hide_scores",
    c"srp_hold_time",
    c"srp_hold_wait",
    c"srp_hud_texts",
    c"srp_keys",
    c"srp_language",
    c"srp_map_names",
    c"srp_mic_test",
    c"srp_microphone",
    c"srp_microphone_use",
    c"srp_minimap_names",
    c"srp_mouse_accel",
    c"srp_mouse_accel_limit",
    c"srp_mouse_accel_start",
    c"srp_mouse_aim",
    c"srp_mouse_scope",
    c"srp_mouse_vertical",
    c"srp_mouse_vertical_locked",
    c"srp_move_hold",
    c"srp_occlusion",
    c"srp_perf_readout",
    c"srp_render_scale",
    c"srp_sight_distance",
    c"srp_tank_autostart",
    c"srp_unbind_hold",
    c"srp_unbind_key",
    c"srp_weapon_fov",
    c"srp_weapon_fov_aimed",
    c"srp_weapon_fov_scope",
    c"srp_weapon_fov_world",
    c"srp_weapon_view_texts",
    c"uro_fov",
];

#[derive(Debug, PartialEq)]
pub enum Selection {
    Flag(bool),
    Number(f64),
}

fn choice(value: &Value) -> Option<Selection> {
    match value {
        Value::Bool(v) => Some(Selection::Flag(*v)),
        Value::Number(v) if v.is_finite() => Some(Selection::Number(*v)),
        _ => None,
    }
}

pub(super) fn parse(name: &str, values: &[Value]) -> Option<Action> {
    use Value::{Number, String};
    let (name, args) = match (name, values) {
        ("skhidSetting", [Number(id), value]) => {
            return Some(Action::Invoke(Function::Setting {
                index: uint(*id)? as usize,
                selection: choice(value)?,
            }));
        }
        ("menu_button", [String(action)]) => {
            let code = match action.as_str() {
                "back" => c"back",
                "exit_to_os" => c"exit_to_os",
                "settings" => c"settings",
                "leave_match" => c"leave_match",
                "logoff" => c"logoff",
                _ => return None,
            };
            (c"menu_button", vec![Parameter::Text(code.to_owned())])
        }
        ("accept_changes" | "cancel_changes" | "options_tab_changed", [Number(n)]) => {
            // At 0x1FF793 and 0x1FF7E0 the tab is a four-entry table index.
            let index = uint(*n).filter(|i| *i < 4)?;
            let method = match name {
                "accept_changes" => c"accept_changes",
                "cancel_changes" => c"cancel_changes",
                _ => c"options_tab_changed",
            };
            (method, vec![Parameter::Uint(index)])
        }
        ("start_bind_key", [Number(n)]) => (c"start_bind_key", vec![Parameter::Uint(uint(*n)?)]),
        ("sound_play", [Number(n)]) => {
            let sound = uint(*n).filter(|i| matches!(i, 0 | 1 | 4 | 8 | 13))?;
            (c"sound_play", vec![Parameter::Uint(sound)])
        }
        ("button_optimal_video", []) => (c"button_optimal_video", vec![]),
        ("button_default_video", []) => (c"button_default_video", vec![]),
        ("button_default_controls", []) => (c"button_default_controls", vec![]),
        ("reassign_ok_clicked", []) => (c"reassign_ok_clicked", vec![]),
        ("reassign_cancel_clicked", []) => (c"reassign_cancel_clicked", vec![]),
        _ => {
            let method = *OPTIONS
                .iter()
                .chain(&ui_panels::VIDEO_EFFECTS)
                .find(|method| method.to_bytes() == name.as_bytes())?;
            // SrpExe.call sends either no arguments (read) or one
            // string (change). Each option's existing game-side parser
            // owns its range, units, and any conflict resolution.
            let args = match values {
                [] => vec![],
                [String(text)] if text.len() <= 4096 => {
                    vec![Parameter::Text(CString::new(text.as_str()).ok()?)]
                }
                _ => return None,
            };
            (method, args)
        }
    };
    Some(Action::Notify(Notification { name, args }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::Number;

    #[test]
    fn only_known_actions_and_their_exact_representations() {
        for option in OPTIONS.iter().chain(&ui_panels::VIDEO_EFFECTS) {
            let name = option.to_str().unwrap();
            assert!(parse(name, &[]).is_some());
            assert!(parse(name, &["1".into()]).is_some());
            assert!(parse(name, &[Number(1.)]).is_none());
        }
        for bad in [-1., 4., 0.5, f64::NAN] {
            assert!(parse("accept_changes", &[Number(bad)]).is_none());
            assert!(parse("cancel_changes", &[Number(bad)]).is_none());
        }
        assert!(parse("menu_button", &["settings".into()]).is_some());
        assert!(parse("menu_button", &["anything".into()]).is_none());
        assert!(parse("srp_unknown", &[]).is_none());
        assert!(parse("srp_language", &["a\0b".into()]).is_none());
        assert_eq!(
            parse("skhidSetting", &[Number(0.), Number(0.25)]),
            Some(Action::Invoke(Function::Setting {
                index: 0,
                selection: Selection::Number(0.25)
            }))
        );
    }

    /// The screen's own calls (`native/main_menu/call.rs`) against this
    /// list, each with the arguments it is made with.
    #[test]
    fn every_call_of_the_screen_is_taken() {
        for (name, args) in crate::native::main_menu::call::wires() {
            assert!(parse(name, &args).is_some(), "{name} {args:?}");
        }
    }
}
