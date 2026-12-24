//! How far a shot is heard by the weapon that fired it, from the game's own sound files.
//!
//! The chain, per weapon (the weapon config's `states.fire.sounds.third_view` is the shot as
//! another player hears it):
//!
//! ```text
//! wpn_<name>.options  states.fire.sounds.third_view entries (type 257)  "weapons/akm_n_m"
//!   -> sounds/composite/<it>.composite_sound                layers: filename, enabled, max_distance
//!   -> sounds/collections/<layer>.sound_collection          sound_items[0].filename
//!   -> sounds/single/<that>.raw_options                     spl_preset
//!   -> sounds/spl/<preset>.spl                              volume keys (distance, gain)
//! ```
//!
//! A layer is heard out to the smaller of its `max_distance` and its preset's cull (the farthest
//! distance of a volume key whose gain is 0; none: the layer's own `max_distance`), and the shot
//! reaches the farthest of the enabled layers whose chain is whole ([`Layer::heard_m`]): a layer
//! whose file the archives lack counts for nothing, so the reach is then a lower bound
//! ([`Cull::Missing`] says where). A weapon whose chain gives no layer has no reach. A gun with a
//! factory silencer has a second shot, for when a muzzle device has taken the silencer's place
//! ([`Muzzle`], [`shot_composites`]).
//!
//! The server's game data does not carry the sound files, so the table is made offline from the
//! archives (`srp-shot-reach`) and kept as `shot_reach.tsv` in the bots; this module is the
//! derivation both the tool and its tests use.

use binary_config_parser::ConfigValue;

use super::sounds::{Muzzle, shot_composites};

/// Reads a file of the archives by its path: its bytes, `None` if there is none.
pub type Read<'a> = &'a mut dyn FnMut(&str) -> Result<Option<Vec<u8>>, String>;

/// The path of a weapon's config in the archives.
pub fn config_path(stem: &str) -> String {
    format!("gameplay/items/weapons/{stem}.options")
}

/// A resource type of the shot's sounds in the weapon config: a composite sound (the others, 258,
/// are single collections: a click, a start; they are not the shot).
const COMPOSITE: i32 = 257;

/// Where a layer's volume curve reaches 0.
#[derive(Clone, Debug, PartialEq)]
pub enum Cull {
    /// At this distance, metres.
    At(f32),
    /// Never: the layer is heard as far as its own `max_distance`.
    Never,
    /// The chain stops at this file, which the archives do not have.
    Missing(String),
}

/// One enabled layer of a shot's composite sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub collection: String,
    pub max_m: f32,
    pub cull: Cull,
}

impl Layer {
    /// Whether the layer is one of a map's environment sounds (`weapons/environments/<level>/...`
    /// or `v069d/weapons/environments/<level>/...`).
    pub fn is_environment(&self) -> bool {
        self.collection.starts_with("weapons/environments/")
            || self.collection.starts_with("v069d/weapons/environments/")
    }

    /// How far the layer is heard: the smaller of its own distance and its cull; `None` when the
    /// chain is broken.
    pub fn heard_m(&self) -> Option<f32> {
        match self.cull {
            Cull::At(cull) => Some(self.max_m.min(cull)),
            Cull::Never => Some(self.max_m),
            Cull::Missing(_) => None,
        }
    }
}

/// The enabled layers of the shot of the weapon whose config is `options`, with this on its muzzle:
/// those of every composite sound of the shot ([`shot_composites`]; none: it names none).
pub fn layers(options: &[u8], muzzle: Muzzle, read: Read) -> Result<Vec<Layer>, String> {
    let config = ConfigValue::parse(options).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut visited = Vec::new();
    for composite in shot_composites(&config, muzzle).map_err(|e| e.to_string())? {
        walk_composite(composite, None, &mut visited, read, &mut out)?;
    }
    Ok(out)
}

/// Recursively collects enabled layers from `composite`, descending into nested `COMPOSITE` (257)
/// room-tagged items (rev-79/80 `gun-sounds-069d@3`) with cycle protection.
fn walk_composite(
    composite: &str,
    parent_max: Option<f32>,
    visited: &mut Vec<String>,
    read: Read,
    out: &mut Vec<Layer>,
) -> Result<(), String> {
    if visited.iter().any(|v| v == composite) {
        return Ok(());
    }
    visited.push(composite.to_owned());
    let path = format!("sounds/composite/{composite}.composite_sound");
    let Some(bytes) = read(&path)? else {
        visited.pop();
        return Ok(());
    };
    let parsed = ConfigValue::parse(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let items = parsed
        .get("composite_sound")
        .and_then(|c| c.get("sound_items"))
        .map(ConfigValue::children)
        .unwrap_or_default();
    for layer in items {
        if layer.get("enabled").and_then(ConfigValue::as_bool) != Some(true) {
            continue;
        }
        let Some(file) = layer.get("filename").and_then(ConfigValue::as_str) else {
            continue;
        };
        let layer_max = layer.get("max_distance").and_then(ConfigValue::as_f32);
        let eff_max = match (parent_max, layer_max) {
            (Some(p), Some(m)) => Some(p.min(m)),
            (Some(p), None) => Some(p),
            (None, Some(m)) => Some(m),
            (None, None) => None,
        };
        if layer.get("resource_type").and_then(ConfigValue::as_i32) == Some(COMPOSITE) {
            walk_composite(file, eff_max, visited, read, out)?;
            continue;
        }
        let Some(max) = eff_max else {
            continue;
        };
        out.push(Layer {
            collection: file.to_owned(),
            max_m: max,
            cull: cull_of(file, read)?,
        });
    }
    visited.pop();
    Ok(())
}

/// How far a shot of `layers` is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// On any map: the farthest any layer but a map's environment sound is heard (the table's
    /// number). With no other layer whole, the environment's.
    pub general_m: f32,
    /// With the environment layers (the Rudnya ones): the farthest any layer is heard. Where the
    /// client plays them on every map this is the reach; nothing in the executable or the data
    /// selects them by level (LIKELY), so the table keeps `general_m` and says this for the owner.
    pub with_environment_m: f32,
}

/// The reach of a shot of `layers`; `None` when no layer's chain is whole.
pub fn farthest(layers: &[Layer]) -> Option<Reach> {
    let best = |keep: &dyn Fn(&Layer) -> bool| {
        layers
            .iter()
            .filter(|l| keep(l))
            .filter_map(Layer::heard_m)
            .fold(None, |best: Option<f32>, m| Some(best.map_or(m, |b| b.max(m))))
    };
    let with_environment_m = best(&|_| true)?;
    Some(Reach {
        general_m: best(&|l| !l.is_environment()).unwrap_or(with_environment_m),
        with_environment_m,
    })
}

/// How far a gun's shot is heard by what is on its muzzle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ByMuzzle {
    pub own: Reach,
    pub device: Reach,
}

/// The reaches of the shots of the weapon whose config is `options`, if its sound chains give them.
pub fn reaches(options: &[u8], read: Read) -> Result<Option<ByMuzzle>, String> {
    let own = farthest(&layers(options, Muzzle::Own, read)?);
    let device = farthest(&layers(options, Muzzle::Device, read)?);
    Ok(own.zip(device).map(|(own, device)| ByMuzzle { own, device }))
}

/// The cull of the preset of the sound collection `collection`'s first sound.
fn cull_of(collection: &str, read: Read) -> Result<Cull, String> {
    let mut parsed = |path: String| -> Result<Result<ConfigValue, String>, String> {
        match read(&path)? {
            Some(bytes) => ConfigValue::parse(&bytes)
                .map(Ok)
                .map_err(|e| format!("{path}: {e}")),
            None => Ok(Err(path)),
        }
    };
    // A layer names a sound collection, or a single sound directly.
    let single = |file: &str| format!("sounds/single/{file}.raw_options");
    let options = match parsed(format!("sounds/collections/{collection}.sound_collection"))? {
        Ok(collection) => {
            let Some(first) = collection
                .get("collection")
                .and_then(|c| c.get("sound_items"))
                .and_then(|items| items.children().first().copied())
                .and_then(|item| item.get("filename"))
                .and_then(ConfigValue::as_str)
            else {
                return Ok(Cull::Missing("a sound in the collection".to_owned()));
            };
            match parsed(single(first))? {
                Ok(o) => o,
                Err(path) => return Ok(Cull::Missing(path)),
            }
        }
        Err(path) => match parsed(single(collection))? {
            Ok(o) => o,
            Err(_) => return Ok(Cull::Missing(path)),
        },
    };
    let Some(preset) = options
        .get("options")
        .and_then(|o| o.get("spl_preset"))
        .and_then(ConfigValue::as_str)
        .filter(|p| !p.is_empty())
    else {
        return Ok(Cull::Missing("an spl_preset in the sound's raw_options".to_owned()));
    };
    let spl = match parsed(format!("sounds/spl/{preset}.spl"))? {
        Ok(s) => s,
        Err(path) => return Ok(Cull::Missing(path)),
    };
    let keys = spl.get("volume").map(ConfigValue::entries).unwrap_or_default();
    let cull = keys
        .iter()
        .filter_map(|(_, key)| match key.get("position") {
            Some(&ConfigValue::Float2([distance, gain])) if gain <= 1e-6 => Some(distance),
            _ => None,
        })
        .fold(None, |best: Option<f32>, d| Some(best.map_or(d, |b| b.max(d))));
    Ok(cull.map_or(Cull::Never, Cull::At))
}

/// The table's row of the weapon `name`, with tabs between: its name, the general metres, the metres
/// with a map's environment, and those with a muzzle device (a map's environment in them). Metres
/// that are the field's before are left out, and so are the tabs at the end.
pub fn row(name: &str, ByMuzzle { own, device }: ByMuzzle) -> String {
    let unless = |metres: f32, before: f32| if metres == before { String::new() } else { metres.to_string() };
    let environment = unless(own.with_environment_m, own.general_m);
    let device = unless(device.with_environment_m, own.with_environment_m);
    let row = format!("{name}\t{}\t{environment}\t{device}", own.general_m);
    row.trim_end_matches('\t').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn named(entries: Vec<(&str, ConfigValue)>) -> ConfigValue {
        ConfigValue::Named(entries.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    fn string(s: &str) -> ConfigValue {
        ConfigValue::String(s.to_owned())
    }

    /// A weapon config whose shot is the composite `composite`.
    fn weapon(composite: &str) -> Vec<u8> {
        let third_view = ConfigValue::Indexed(vec![ConfigValue::Indexed(vec![
            ConfigValue::Integer(257),
            string(composite),
        ])]);
        named(vec![(
            "states",
            named(vec![(
                "fire",
                named(vec![("sounds", named(vec![("third_view", third_view)]))]),
            )]),
        )])
        .to_bytes()
        .unwrap()
    }

    /// A composite sound of layers `(collection, enabled, max_distance)`.
    fn composite(layers: &[(&str, bool, i32)]) -> Vec<u8> {
        let items = layers
            .iter()
            .map(|&(file, enabled, max)| {
                named(vec![
                    ("filename", string(file)),
                    ("enabled", ConfigValue::Boolean(enabled)),
                    ("max_distance", ConfigValue::Integer(max)),
                ])
            })
            .collect();
        named(vec![("composite_sound", named(vec![("sound_items", ConfigValue::Indexed(items))]))])
            .to_bytes()
            .unwrap()
    }

    fn collection(first: &str) -> Vec<u8> {
        let item = named(vec![("filename", string(first))]);
        named(vec![("collection", named(vec![("sound_items", ConfigValue::Indexed(vec![item]))]))])
            .to_bytes()
            .unwrap()
    }

    fn raw_options(preset: &str) -> Vec<u8> {
        named(vec![("options", named(vec![("spl_preset", string(preset))]))])
            .to_bytes()
            .unwrap()
    }

    /// A volume curve of `(distance, gain)` keys.
    fn spl(keys: &[(f32, f32)]) -> Vec<u8> {
        let keys = keys
            .iter()
            .enumerate()
            .map(|(i, &(d, g))| {
                (format!("key{i}"), named(vec![("position", ConfigValue::Float2([d, g]))]))
            })
            .collect();
        named(vec![("volume", ConfigValue::Named(keys))]).to_bytes().unwrap()
    }

    /// The archives' files by path.
    fn files(list: &[(&str, Vec<u8>)]) -> BTreeMap<String, Vec<u8>> {
        list.iter().map(|(p, b)| ((*p).to_owned(), b.clone())).collect()
    }

    fn reach_in(weapon: &[u8], files: &BTreeMap<String, Vec<u8>>) -> Option<f32> {
        let mut read = |path: &str| Ok::<_, String>(files.get(path).cloned());
        reaches(weapon, &mut read).unwrap().map(|r| r.own.general_m)
    }

    #[test]
    fn a_shot_reaches_the_farthest_enabled_layer_to_its_cull() {
        let files = files(&[
            (
                "sounds/composite/w/m.composite_sound",
                // loud: cull 30 under max 150 -> 30; far: max 100 under cull 120 -> 100;
                // off: the disabled layer's 300 does not count.
                composite(&[("loud", true, 150), ("far", true, 100), ("off", false, 300)]),
            ),
            ("sounds/collections/loud.sound_collection", collection("a")),
            ("sounds/collections/far.sound_collection", collection("b")),
            ("sounds/single/a.raw_options", raw_options("near")),
            ("sounds/single/b.raw_options", raw_options("far")),
            ("sounds/spl/near.spl", spl(&[(0.0, 1.0), (10.0, 0.4), (30.0, 0.0)])),
            ("sounds/spl/far.spl", spl(&[(0.0, 1.0), (60.0, 0.2), (120.0, 0.0)])),
        ]);
        assert_eq!(reach_in(&weapon("w/m"), &files), Some(100.0));
    }

    #[test]
    fn a_curve_that_never_reaches_zero_leaves_the_layers_own_distance() {
        let files = files(&[
            ("sounds/composite/w/m.composite_sound", composite(&[("loud", true, 85)])),
            ("sounds/collections/loud.sound_collection", collection("a")),
            ("sounds/single/a.raw_options", raw_options("wide")),
            ("sounds/spl/wide.spl", spl(&[(0.0, 1.0), (500.0, 0.1)])),
        ]);
        assert_eq!(reach_in(&weapon("w/m"), &files), Some(85.0));
    }

    #[test]
    fn a_layer_whose_chain_is_broken_is_skipped_and_none_left_is_no_reach() {
        let files = files(&[
            ("sounds/composite/w/m.composite_sound", composite(&[("loud", true, 85)])),
            ("sounds/collections/loud.sound_collection", collection("a")),
            ("sounds/single/a.raw_options", raw_options("gone")),
        ]);
        assert_eq!(reach_in(&weapon("w/m"), &files), None);
        // No composite at all, and a config with no fire sound.
        assert_eq!(reach_in(&weapon("w/other"), &files), None);
        assert_eq!(reach_in(&named(vec![]).to_bytes().unwrap(), &files), None);
    }

    #[test]
    fn a_layer_may_name_a_single_sound_and_a_composite_of_another_type_is_not_the_shot() {
        let files = files(&[
            ("sounds/composite/w/m.composite_sound", composite(&[("direct", true, 80)])),
            ("sounds/single/direct.raw_options", raw_options("mid")),
            ("sounds/spl/mid.spl", spl(&[(0.0, 1.0), (60.0, 0.0)])),
        ]);
        assert_eq!(reach_in(&weapon("w/m"), &files), Some(60.0));
        // A type-258 entry (a single collection, a click) first, the composite (257) second.
        let third_view = ConfigValue::Indexed(vec![
            ConfigValue::Indexed(vec![ConfigValue::Integer(258), string("w/click")]),
            ConfigValue::Indexed(vec![ConfigValue::Integer(257), string("w/m")]),
        ]);
        let config = named(vec![(
            "states",
            named(vec![(
                "fire",
                named(vec![("sounds", named(vec![("third_view", third_view)]))]),
            )]),
        )])
        .to_bytes()
        .unwrap();
        assert_eq!(reach_in(&config, &files), Some(60.0));
    }

    #[test]
    fn a_maps_environment_layer_counts_only_in_the_with_environment_reach() {
        let files = files(&[
            (
                "sounds/composite/w/m.composite_sound",
                composite(&[("loud", true, 21), ("weapons/environments/level_01/x", true, 2000)]),
            ),
            ("sounds/collections/loud.sound_collection", collection("a")),
            ("sounds/collections/weapons/environments/level_01/x.sound_collection", collection("e")),
            ("sounds/single/a.raw_options", raw_options("near")),
            ("sounds/single/e.raw_options", raw_options("echo")),
            ("sounds/spl/near.spl", spl(&[(0.0, 1.0), (50.0, 0.0)])),
            ("sounds/spl/echo.spl", spl(&[(0.0, 1.0), (240.0, 0.0)])),
        ]);
        let mut read = |path: &str| Ok::<_, String>(files.get(path).cloned());
        let reaches = reaches(&weapon("w/m"), &mut read).unwrap().unwrap();
        assert_eq!(reaches.own, Reach { general_m: 21.0, with_environment_m: 240.0 });
    }

    /// A device on a gun with a factory silencer brings its loud shot, on another gun nothing.
    #[test]
    fn a_muzzle_device_takes_a_factory_silencers_place() {
        let files = files(&[
            ("sounds/composite/w/hushed.composite_sound", composite(&[("near", true, 80)])),
            ("sounds/composite/w/loud.composite_sound", composite(&[("near", true, 80), ("far", true, 300)])),
            ("sounds/collections/near.sound_collection", collection("a")),
            ("sounds/collections/far.sound_collection", collection("a")),
            ("sounds/single/a.raw_options", raw_options("wide")),
            ("sounds/spl/wide.spl", spl(&[(0.0, 1.0), (240.0, 0.0)])),
        ]);
        let metres = |options: &ConfigValue| {
            let mut read = |path: &str| Ok::<_, String>(files.get(path).cloned());
            let reaches = reaches(&options.to_bytes().unwrap(), &mut read).unwrap().unwrap();
            [reaches.own, reaches.device].map(|reach| reach.general_m)
        };
        let hushed = ConfigValue::parse(&weapon("w/hushed")).unwrap();
        assert_eq!(metres(&hushed), [80.0, 80.0]);
        let shot = named(vec![("first_view", string("w/own")), ("third_view", string("w/loud"))]);
        let ConfigValue::Named(mut fields) = hushed else { panic!("a table") };
        fields.push(("data".to_owned(), named(vec![("srp_muzzle_shot", shot)])));
        assert_eq!(metres(&ConfigValue::Named(fields)), [80.0, 240.0]);
    }

    #[test]
    fn a_row_says_only_the_metres_that_differ() {
        let reach = |general_m, with_environment_m| Reach { general_m, with_environment_m };
        let row = |own, device| row("wpn_a", ByMuzzle { own, device });
        assert_eq!(row(reach(55.5, 55.5), reach(55.5, 55.5)), "wpn_a\t55.5");
        assert_eq!(row(reach(21.0, 240.0), reach(21.0, 240.0)), "wpn_a\t21\t240");
        assert_eq!(row(reach(80.0, 80.0), reach(21.0, 240.0)), "wpn_a\t80\t\t240");
    }

    #[test]
    fn nested_composite_layers_are_walked_recursively() {
        let nested_root = named(vec![(
            "composite_sound",
            named(vec![(
                "sound_items",
                ConfigValue::Indexed(vec![
                    named(vec![
                        ("enabled", ConfigValue::Boolean(true)),
                        ("resource_type", ConfigValue::Integer(COMPOSITE)),
                        ("filename", string("v069d/weapons/room_outdoor")),
                        ("max_distance", ConfigValue::Float(120.0)),
                    ]),
                    named(vec![
                        ("enabled", ConfigValue::Boolean(false)),
                        ("resource_type", ConfigValue::Integer(COMPOSITE)),
                        ("filename", string("v069d/weapons/disabled_room")),
                        ("max_distance", ConfigValue::Float(500.0)),
                    ]),
                ]),
            )]),
        )])
        .to_bytes()
        .unwrap();
        let files = files(&[
            ("sounds/composite/v069d/w_m.composite_sound", nested_root),
            (
                "sounds/composite/v069d/weapons/room_outdoor.composite_sound",
                composite(&[("v069d/shot_col", true, 200)]),
            ),
            ("sounds/collections/v069d/shot_col.sound_collection", collection("v069d/shot_a")),
            ("sounds/single/v069d/shot_a.raw_options", raw_options("v069d_far")),
            ("sounds/spl/v069d_far.spl", spl(&[(0.0, 1.0), (150.0, 0.0)])),
        ]);
        // Parent composite caps max_distance to 120 m even though child is 200 m and preset culls at 150 m.
        assert_eq!(reach_in(&weapon("v069d/w_m"), &files), Some(120.0));
    }
}
