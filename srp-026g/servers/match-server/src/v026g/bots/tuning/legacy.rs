//! The keys a tuning file or a bench patch used before their field moved into a section of its feature. One
//! table, applied to the JSON before it is read: serde's `alias` renames a key, not a path, and a table also
//! serves the patch of `SRP_BENCH_TUNING` and the old files in the traces. A moved field adds a row.

use serde_json::Value;

/// `(old pointer, new pointer)`, RFC 6901. A value keeps its form (the new field reads what the old one did).
const MOVED: &[(&str, &str)] = &[
    ("/hazard_margin", "/hazard/margin_m"),
];

/// The switches that left the tuning as always on (S10c steps 1, 3 and 4, and those of the free-for-alls), RFC 6901. A file or a patch may still name one
/// with the only value it has now, `true`, which is dropped: the full dumps of older tunings name them all. Any other
/// value is refused, naming the key. `/gap_links` is `/grid/gap_links`'s older place.
const REMOVED_ON: &[&str] = &[
    // S10c step 1: the 36 proven grid switches (`mapdata::Body`'s own, set by `GridTuning::body()`).
    "/grid/client_numbers",
    "/grid/walk_off_lips",
    "/grid/landing_carry",
    "/grid/crouch_floors",
    "/grid/drop_room",
    "/grid/slip_landings",
    "/grid/run_ups_after_erosion",
    "/grid/steep_walk_base",
    "/grid/pocket_exits_walled",
    "/grid/press_window",
    "/grid/exits_in_reach",
    "/grid/gap_no_vaults",
    "/grid/ramp_faces",
    "/grid/client_controller",
    "/grid/drop_room_walk_faces",
    "/grid/narrow_doors",
    "/grid/drop_check",
    "/grid/walk_ceiling_stalls",
    "/grid/rim_jumps",
    "/grid/wall_held_tops",
    "/grid/drop_lands",
    "/grid/gap_flights",
    "/grid/rest_floors",
    "/grid/held_floors",
    "/grid/walk_face_stands",
    "/grid/wall_give_back",
    "/grid/exe_collision",
    "/grid/walk_start_clear",
    "/grid/crack_bridges",
    "/grid/start_witness",
    "/grid/fall_stops_on_solids",
    "/grid/walk_every_link",
    "/grid/jump_air_steps",
    "/grid/share0_drop",
    "/grid/rim_walk_on",
    "/grid/walk_gait",
    // S10c step 3.
    "/gap_links",
    "/grid/gap_links",
    "/grid/exact_erosion",
    "/grid/honest_drops",
    "/grid/exits_flown",
    "/grid/drop_landings_flown",
    "/grid/window_leads_flown",
    "/traps/enabled",
    // S10c step 4: the bot side's four.
    "/cheats/sight_hold_to_next_think",
    "/take/clear_first",
    "/perch/on",
    "/feel/press_forecast",
    // S10c step 4c: the two grid switches.
    "/grid/jump_window_taught",
    "/grid/press_rest_centre",
    // The free-for-alls' rules that hold for two teams too.
    "/skill/kills_from_table",
    "/kit/issued",
    "/unstick/shut_slid_walks",
];

/// `value` with every removed switch of [`REMOVED_ON`] given as `true` dropped (another value is refused), and every
/// old key of [`MOVED`] at its new place. Both the old and the new key given is refused.
pub(super) fn upgrade(value: &mut Value) -> Result<(), String> {
    for &pointer in REMOVED_ON {
        let Some(at) = pointer.rfind('/') else { continue };
        let Some(parent) = value.pointer_mut(&pointer[..at]).and_then(Value::as_object_mut) else {
            continue;
        };
        match parent.remove(&pointer[at + 1..]) {
            None | Some(Value::Bool(true)) => {}
            Some(other) => {
                return Err(format!("{pointer} was removed as always on: only true is read, not {other}"));
            }
        }
    }
    for &(old, new) in MOVED {
        let Some(at) = old.rfind('/') else { continue };
        let Some(parent) = value.pointer_mut(&old[..at]).and_then(Value::as_object_mut) else {
            continue;
        };
        let Some(moved) = parent.remove(&old[at + 1..]) else { continue };
        if value.pointer(new).is_some() {
            return Err(format!("{old} and {new} both given: {old} is {new} now"));
        }
        put(value, new, moved);
    }
    Ok(())
}

/// `moved` at `pointer`, making the objects on the way.
fn put(value: &mut Value, pointer: &str, moved: Value) {
    let mut at = value;
    let mut names = pointer.split('/').skip(1).peekable();
    while let Some(name) = names.next() {
        if !at.is_object() {
            *at = Value::Object(Default::default());
        }
        let map = at.as_object_mut().expect("just made an object");
        if names.peek().is_none() {
            map.insert(name.to_owned(), moved);
            return;
        }
        at = map.entry(name.to_owned()).or_insert_with(|| Value::Object(Default::default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::tuning::{LoadedTuning, Tuning};

    fn tuning_of(text: &str) -> Result<Tuning, String> {
        Tuning::from_value(serde_json::from_str(text).unwrap())
    }

    /// Every old key still reads as the field it moved to, with the value it had.
    #[test]
    fn every_old_key_reads_as_its_new_one() {
        let defaults = Tuning::default();
        for &(old, new) in MOVED {
            // The default's own value under the old key is the default.
            let default = serde_json::to_value(&defaults).unwrap().pointer(new).cloned().expect("the new key exists");
            let key = old.trim_start_matches('/');
            let mut old_form = serde_json::Map::new();
            old_form.insert(key.to_owned(), default.clone());
            let old_form = Value::Object(old_form);
            let new_form = {
                let mut v = Value::Object(Default::default());
                put(&mut v, new, default);
                v
            };
            assert_eq!(Tuning::from_value(old_form).unwrap(), Tuning::from_value(new_form).unwrap(), "{old}");
        }
        // And a changed value lands where the new key puts it.
        let t = tuning_of(r#"{"hazard_margin": 2.5}"#).unwrap();
        assert_eq!(t.hazard.margin_m.get(), 2.5);
    }

    #[test]
    fn the_old_and_the_new_key_together_are_refused() {
        assert!(tuning_of(r#"{"hazard_margin": 2, "hazard": {"margin_m": 3}}"#).is_err());
        assert!(tuning_of(r#"{"hazard_margin": -1}"#).is_err());
    }

    /// A file that names S10c step 3's seven removed switches (and the old `/gap_links`) with `true`, as the full dumps
    /// of older tunings do, loads as the defaults, through the file reader and the patch.
    #[test]
    fn a_file_with_step_3s_removed_switches_on_loads_as_the_defaults() {
        let text = r#"{"gap_links": true, "grid": {"gap_links": true, "exact_erosion": true, "honest_drops": true,
            "exits_flown": true, "drop_landings_flown": true, "window_leads_flown": true}, "traps": {"enabled": true}}"#;
        let loaded = LoadedTuning::from_bytes(std::path::Path::new("all-on.json"), text.as_bytes()).unwrap();
        assert_eq!(**loaded.tuning(), Tuning::default());
        assert_eq!(Tuning::parse(text).unwrap(), Tuning::default());
        assert_eq!(tuning_of(text).unwrap(), Tuning::default());
    }

    #[test]
    fn a_file_with_step_4s_removed_bot_switches_on_loads_as_the_defaults() {
        let text = r#"{"cheats": {"sight_hold_to_next_think": true}, "take": {"clear_first": true}, "perch": {"on": true},
            "feel": {"press_forecast": true}}"#;
        let loaded = LoadedTuning::from_bytes(std::path::Path::new("all-on.json"), text.as_bytes()).unwrap();
        assert_eq!(**loaded.tuning(), Tuning::default());
        assert_eq!(Tuning::parse(text).unwrap(), Tuning::default());
        assert_eq!(tuning_of(text).unwrap(), Tuning::default());
    }

    /// Every removed switch given `true` is read as the defaults; given `false` (or anything else) the file is refused,
    /// and the error names the key.
    #[test]
    fn a_removed_switch_on_is_read_and_off_is_refused() {
        let mut all_on = Value::Object(Default::default());
        for &pointer in REMOVED_ON {
            put(&mut all_on, pointer, Value::Bool(true));
        }
        assert_eq!(Tuning::from_value(all_on.clone()).unwrap(), Tuning::default());
        assert_eq!(Tuning::patched(all_on).unwrap(), Tuning::default());
        for &pointer in REMOVED_ON {
            for off in [Value::Bool(false), Value::Null, Value::from(1)] {
                let mut file = Value::Object(Default::default());
                put(&mut file, pointer, off.clone());
                let refused = Tuning::from_value(file.clone()).unwrap_err();
                assert!(refused.contains(pointer) && refused.contains("removed"), "{pointer} {off}: {refused}");
                assert!(Tuning::patched(file.clone()).is_err(), "{pointer} {off}");
                let text = file.to_string();
                assert!(LoadedTuning::from_bytes(std::path::Path::new("off.json"), text.as_bytes()).is_err(), "{pointer}");
            }
        }
    }

    /// No removed switch is a field again: a name back in the tuning would be dropped before it is read.
    #[test]
    fn no_removed_switch_is_a_field_of_the_defaults() {
        let defaults = serde_json::to_value(Tuning::default()).unwrap();
        for &pointer in REMOVED_ON {
            assert!(defaults.pointer(pointer).is_none(), "{pointer}");
        }
    }
}
