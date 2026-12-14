//! Compile the numeric leaves used by the 0.69d view controller. Keep the
//! original dump out of source control and join it to this lab's item IDs.
use std::collections::BTreeMap;
use survarium::v026g::{dictionary::Dictionary, game_data};
use weapon_lab::pattern::{self, MAGIC, ZOOMS};

type Fields<'a> = BTreeMap<&'a str, f32>;

fn encode(fields: &Fields<'_>, mode: &str) -> (u8, Vec<u8>) {
    let get = |key: &str| fields[format!("{mode}_recoil.{key}").as_str()];
    let mut bytes = Vec::new();
    let mut put = |n: f32| {
        assert!(n.is_finite());
        bytes.extend(n.to_le_bytes());
    };
    for key in [
        "compensation_proportional_gain",
        "compensation_integral_gain",
        "compensation_derivational_gain",
        "compensation_cooldown",
        "compensation_per_shot",
    ] {
        put(get(key));
    }
    let accuracy = get("standing_stand_accuracy");
    for key in [
        "moving_stand_accuracy",
        "standing_crouch_accuracy",
        "moving_crouch_accuracy",
    ] {
        assert_eq!(
            accuracy,
            get(key),
            "source has stance-dependent pattern accuracy"
        );
    }
    put(accuracy);
    for slot in 0..ZOOMS {
        put(get(&format!("zoom_factor_recoil_multiplier[{slot}]")));
    }
    for slot in 0..ZOOMS {
        put(get(&format!("zoom_factor_dispersion_multiplier[{slot}]")));
    }
    let count = fields
        .keys()
        .filter(|key| {
            key.starts_with(&format!("{mode}_recoil.shots_params[")) && key.ends_with("][0]")
        })
        .count();
    for index in 0..count {
        let strength = get(&format!("shots_params[{index}][0]")) / 100.0;
        let angle = get(&format!("shots_params[{index}][1]")) / 180.0 * std::f32::consts::PI;
        let (sin, cos) = angle.sin_cos();
        // Loader 0x200400dff..0x200400e95. The fourth float in each
        // engine step is for dispersion and never enters next_kick.
        put(get(&format!("shots_params[{index}][0]")));
        put(get(&format!("shots_params[{index}][1]")));
        put(get(&format!("shots_params[{index}][2]")));
        put(cos * strength);
        put(sin * strength);
    }
    (u8::try_from(count).unwrap(), bytes)
}

pub fn build(leaves: &str) -> &'static [u8] {
    let mut rows = BTreeMap::<&str, Fields<'_>>::new();
    for line in leaves.lines() {
        let Some((name, field)) = line
            .strip_prefix("weapons.")
            .and_then(|s| s.split_once(".parameters."))
        else {
            continue;
        };
        let Some((key, raw)) = field.split_once('\t') else {
            continue;
        };
        if !key.starts_with("aim_recoil.") && !key.starts_with("hip_recoil.") {
            continue;
        }
        let Some(n) = raw
            .strip_prefix("f32:")
            .or_else(|| raw.strip_prefix("i32:"))
        else {
            continue;
        };
        assert!(
            rows.entry(name)
                .or_default()
                .insert(key, n.parse().unwrap())
                .is_none()
        );
    }
    let aliases: BTreeMap<_, _> = include_str!("../../../../../scripts/weapon-balance/roles.tsv")
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut cells = line.split('\t');
            Some((cells.next()?, cells.next()?))
        })
        .collect();
    let mut ids = BTreeMap::new();
    for row in &Dictionary::shared().items {
        let Some(key) =
            weapon_lab::text::section(row.cfg_name.as_bytes()).filter(|k| k.starts_with(b"wpn_"))
        else {
            continue;
        };
        let config = game_data::config(game_data::shared(), &row.cfg_name)
            .unwrap()
            .unwrap();
        if config
            .get("parameters")
            .and_then(|v| v.get("rounds_per_minute"))
            .is_none()
        {
            continue;
        }
        let key = std::str::from_utf8(key).unwrap();
        let donor = aliases.get(key).copied().unwrap_or(&key[4..]);
        let fields = rows
            .get(donor)
            .unwrap_or_else(|| panic!("no 0.69d recoil for {key} ({donor})"));
        assert!(ids.insert(row.dict_id, fields).is_none());
    }
    let mut output = MAGIC.to_vec();
    for (&id, fields) in &ids {
        let (hip, a) = encode(fields, "hip");
        let (aim, b) = encode(fields, "aim");
        output.extend(id.to_le_bytes());
        output.extend([hip, aim]);
        output.extend(a);
        output.extend(b);
    }
    let output = output.leak();
    assert_eq!(pattern::validate(output), Some(ids.len()));
    output
}
