//! The lights of a mission's map, from its table of lamps (`srp_lamps`), in a file of their own beside the map's
//! (`<name>.glows`): the map's file, which the walk grid and the sight tree are keyed by, stays as it is.

// Everything is named in full: a `use` here of a name that the grid's build also uses (`Error`, `Path`, `Vec3`) would
// count to the source digests that name the built files (`mapdata-srchash`), and every map's grid would be built anew.

/// A light of the map's table of lamps: a lamp's, or a place for a fire that gives light while one burns there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub at: crate::math::Vec3,
    /// Where its light ends, m.
    pub reach_m: f32,
    pub is_hearth: bool,
    /// The lamp or hearth of the table it is of; the lights of one have one number, among their own kind.
    pub of: u16,
}

/// The file of the lights of the map at `map_file`.
#[must_use]
pub fn file_beside(map_file: &std::path::Path) -> std::path::PathBuf {
    map_file.with_extension("glows")
}

/// The lights of the map `name`: none unless it is a mission's map.
pub fn of_project(resources: &mut crate::resources::Resources, name: &str) -> Result<Vec<Glow>, crate::resources::Error> {
    if binary_config_parser::part::split(name).1 != Some(binary_config_parser::part::MISSION) {
        return Ok(Vec::new());
    }
    of_config(&super::project_config(resources, name)?)
}

/// The lights of `srp_lamps`, each as far as the client object reaches that stands where the table says: a light's own
/// range, or an oil flame's, whose particle is all the light a kerosene lamp has.
fn of_config(root: &binary_config_parser::ConfigValue) -> Result<Vec<Glow>, crate::resources::Error> {
    let Some(spec) = root.get("srp_lamps") else { return Ok(Vec::new()) };
    let ranged: Vec<(crate::math::Vec3, f32)> = crate::config::children(root, "client_objects")
        .into_iter()
        .filter_map(|object| {
            let is_oil_flame = object.get("lib_name").and_then(|name| name.as_str()) == Some(OIL_FLAME);
            let reach_m = object.get("range").and_then(|range| range.as_f32()).or(is_oil_flame.then_some(OIL_FLAME_REACH_M))?;
            Some((crate::config::float3(object, "position")?, reach_m))
        })
        .collect();
    let mut glows = Vec::new();
    for (table, is_hearth) in [("lamps", false), ("hearths", true)] {
        for (of, row) in (0..).zip(crate::config::children(spec, table)) {
            let flames = crate::config::children(row, "particles");
            for light in crate::config::children(row, "lights").into_iter().chain(flames) {
                let [Some(x), Some(y), Some(z)] = ["x", "y", "z"].map(|key| light.get(key)?.as_f32()) else {
                    return Err(crate::resources::Error(format!("srp_lamps/{table}: a light without a place")));
                };
                let at = crate::math::Vec3::new(x, y, z);
                // Sparks and the like reach nowhere.
                if let Some(&(_, reach_m)) = ranged.iter().find(|(position, _)| (*position - at).length() < SAME_PLACE_M) {
                    glows.push(Glow { at, reach_m, is_hearth, of });
                }
            }
        }
    }
    Ok(glows)
}

/// The flame of a kerosene lamp, and where the light of its particle ends, m (`particles/fx/lights/oil_lamp.particle`).
const OIL_FLAME: &str = "fx/lights/oil_lamp";
const OIL_FLAME_REACH_M: f32 = 2.0;

/// So near a client object stands to a light of the table that is its own, m.
const SAME_PLACE_M: f32 = 0.05;

/// The file's text: a light on a line, `lamp|hearth <of> <x> <y> <z> <reach_m>`.
#[must_use]
pub fn to_text(glows: &[Glow]) -> String {
    glows
        .iter()
        .map(|glow| {
            let kind = if glow.is_hearth { "hearth" } else { "lamp" };
            format!("{kind} {} {} {} {} {}\n", glow.of, glow.at.x, glow.at.y, glow.at.z, glow.reach_m)
        })
        .collect()
}

/// The lights of a file's text ([`to_text`]).
pub fn from_text(text: &str) -> Result<Vec<Glow>, crate::resources::Error> {
    let light = |line: &str| {
        let mut words = line.split(' ');
        let is_hearth = match words.next()? {
            "lamp" => false,
            "hearth" => true,
            _ => return None,
        };
        let of = words.next()?.parse().ok()?;
        let mut number = || words.next()?.parse::<f32>().ok().filter(|number| number.is_finite());
        let (at, reach_m) = (crate::math::Vec3::new(number()?, number()?, number()?), number()?);
        words.next().is_none().then_some(Glow { at, reach_m, is_hearth, of })
    };
    text.lines().map(|line| light(line).ok_or_else(|| crate::resources::Error(format!("no light of a map: {line:?}")))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;
    use binary_config_parser::ConfigValue;

    /// A mission's map has the lights of its table of lamps, each as far as its client object reaches, and its file
    /// gives them back.
    #[test]
    fn the_lights_are_those_of_the_table_of_lamps() {
        let light = |x: f32| serde_json::json!({"x": x, "y": 1.0, "z": 0.0});
        let json = serde_json::json!({
            "client_objects": [
                {"full_name": "fire_light", "position": [5.0, 1.0, 0.0], "range": 6.0},
                {"full_name": "lamp_light", "position": [9.0, 1.0, 0.0], "range": 8},
                {"full_name": "flame", "lib_name": "fx/lights/oil_lamp", "position": [3.0, 1.0, 0.0]},
            ],
            "srp_lamps": {
                "lamps": {
                    "lamp": {"lights": {"light0": light(9.0), "flame": light(20.0)}},
                    "lantern": {"lights": {}, "particles": {"particle0": light(3.0)}},
                },
                "hearths": {"camp_fire": {"lights": {"light0": light(5.0)}}},
            },
        });
        let config = binary_config_parser::BinaryConfig::parse_json(&json);
        let root = ConfigValue::parse(config.as_bytes()).unwrap();
        let glow = |x, reach_m, is_hearth| Glow { at: Vec3::new(x, 1.0, 0.0), reach_m, is_hearth, of: 0 };
        let glows = of_config(&root).unwrap();
        // The table's rows come in the order the config keeps them.
        let mut told: Vec<Glow> = glows.iter().map(|&told| Glow { of: 0, ..told }).collect();
        told.sort_by(|one, other| one.at.x.total_cmp(&other.at.x));
        assert_eq!(told, [glow(3.0, 2.0, false), glow(5.0, 6.0, true), glow(9.0, 8.0, false)]);
        assert_ne!(glows[0].of, glows[1].of, "each lamp has a number of its own");
        assert_eq!(from_text(&to_text(&glows)).unwrap(), glows);
        assert!(from_text("lamp 0 1 2\n").is_err());
    }
}
