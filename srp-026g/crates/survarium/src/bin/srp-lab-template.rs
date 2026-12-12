//! Build the balance executable's startup file from the exact game data used by the lab.
#![forbid(unsafe_code)]

use binary_config_parser::tree::ConfigValue;
use std::collections::BTreeMap;
use std::io::Write;
use survarium::v026g::{armour_sets::ArmourSets, dictionary::Dictionary, game_data};
use weapon_lab::Stat;
use weapon_lab::gear::{self, Config, Hit};
use weapon_lab::text::{self, Sink};

enum Item {
    Weapon(ConfigValue),
    Armor(ConfigValue),
}

impl Item {
    fn config(&self) -> &ConfigValue {
        match self {
            Self::Weapon(config) | Self::Armor(config) => config,
        }
    }
}

impl Config for Item {
    fn armour(&self) -> bool {
        matches!(self, Self::Armor(_))
    }

    fn number(&self, section: &str, key: &str) -> Option<f32> {
        section
            .split('/')
            .try_fold(self.config(), ConfigValue::get)?
            .get(key)?
            .as_f32()
    }

    fn chamber(&self) -> bool {
        self.config()
            .get("states")
            .and_then(|s| s.get("chamber_a_round"))
            .is_some()
    }

    fn protection(&self, part: &str, kind: Hit) -> Option<f32> {
        let kind = match kind {
            Hit::Ranged => "ranged",
            Hit::Toxic => "toxic",
        };
        self.config()
            .get("hit_params")?
            .get(part)?
            .get("hit_types")?
            .get(kind)?
            .get("armor")?
            .as_f32()
    }
}

#[derive(Default)]
struct Template(Vec<u8>);

impl Sink for Template {
    fn put(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

// Same order and labels as the wiki simulator's Custom gun panel. Numbers
// are the input values, before the simulator's additional degree readouts.
const RECOIL: &[(Stat, &str)] = &[
    (Stat::Rpm, "Fire rate (rpm)"),
    (Stat::TopMin, "Up min"),
    (Stat::TopMax, "Up max"),
    (Stat::LeftMin, "Left min"),
    (Stat::LeftMax, "Left max"),
    (Stat::RightMin, "Right min"),
    (Stat::RightMax, "Right max"),
    (
        Stat::Recoil,
        "Taper  |  Higher keeps more kick as the view climbs",
    ),
    (Stat::RecoilLimit, "Climb limit"),
    (Stat::KickTime, "Kick time (s)  |  Time to reach full kick"),
    (Stat::FirstShot, "First shot (×)"),
    (Stat::FirstShotAfter, "First shot after (s)"),
    (Stat::AimedRecoil, "Aimed (×)"),
    (Stat::CrouchRecoil, "Crouched (×)"),
];

const WAY_BACK: &[(Stat, &str)] = &[
    (Stat::RecoilDelay, "Delay (s)  |  Pause before recovery"),
    (Stat::PidP, "Pull  |  Return speed"),
    (Stat::PidI, "Build-up  |  Extra pull over time"),
    (Stat::PidD, "Brake  |  Response to a change in offset"),
];

const HIP_SHAKE: &[(Stat, &str)] = &[
    (Stat::ShakeMin, "Minimum strength"),
    (Stat::ShakeMax, "Maximum strength"),
    (Stat::ShakeTime, "Playback speed (×)"),
];

// Read the same JSON literal as scripts/wiki/build.py. Only the comments
// use the calculator. All playable values still come from the lab game data.
#[derive(serde::Deserialize)]
struct Simulator {
    weapons: BTreeMap<String, SimulatorWeapon>,
}

#[derive(serde::Deserialize)]
struct SimulatorWeapon {
    name: String,
    #[serde(default)]
    shot: Motion,
}

#[derive(Default, serde::Deserialize)]
struct Motion {
    #[serde(default)]
    camera: Camera,
    #[serde(default)]
    gun: Gun,
}

#[derive(Default, serde::Deserialize)]
struct Camera {
    #[serde(default)]
    hip: Angles,
    aimed: Option<Angles>,
}

#[derive(Default, serde::Deserialize)]
struct Angles {
    up: Vec<f32>,
    side: Vec<f32>,
}

#[derive(Default, serde::Deserialize)]
struct Gun {
    back: Vec<f32>,
    up: Vec<f32>,
    side: Vec<f32>,
}

impl Simulator {
    fn read(script: &str) -> Self {
        let (_, data) = script.split_once("const DATA = ").expect("calculator data");
        serde::Deserialize::deserialize(&mut serde_json::Deserializer::from_str(data))
            .expect("calculator weapon motions")
    }
}

// As in motions.js, keep the sign of the first largest excursion.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().copied().fold(0.0, |best, sample| {
        if sample.abs() > best.abs() {
            sample
        } else {
            best
        }
    })
}

#[derive(Clone, Copy)]
enum View {
    Example,
    Editable,
}

impl Template {
    fn group(
        &mut self,
        view: View,
        values: &mut BTreeMap<Stat, f32>,
        name: &str,
        fields: &[(Stat, &str)],
    ) {
        let mut lines = fields
            .iter()
            .filter_map(|&(stat, label)| Some((stat, values.remove(&stat)?, label)))
            .peekable();
        if lines.peek().is_none() {
            return;
        }
        writeln!(self.0, "# {name}\r").unwrap();
        for (stat, value, label) in lines {
            match view {
                View::Editable => text::write_value(self, stat, value),
                View::Example => {
                    let number = text::number(value);
                    let number = std::str::from_utf8(number.as_bytes()).unwrap();
                    let field = format!("{} = {number}", stat.name());
                    writeln!(self.0, "#   {field:<29}# {label}\r").unwrap();
                }
            }
        }
    }

    fn weapon(&mut self, view: View, key: &[u8], item: &Item, simulator: &Simulator) {
        let name = std::str::from_utf8(key).expect("weapon section");
        let row = simulator.weapons.get(name);
        let title = row.map(|w| w.name.replace(['\r', '\n'], " "));
        match view {
            View::Example => {
                writeln!(
                    self.0,
                    "# EXAMPLE  |  {}  |  Simulator > Custom gun\r",
                    title.as_deref().unwrap_or(name)
                )
                .unwrap();
                self.put(b"# Lines starting with # are comments. Edit the matching lines below # Weapons.\r\n");
                self.put(b"# Copy the input numbers. The degrees beside Up and Climb limit are a preview.\r\n#\r\n");
                writeln!(self.0, "#   [{name}]\r").unwrap();
            }
            View::Editable => {
                text::write_weapon(self, key);
                if let Some(title) = title {
                    writeln!(self.0, "# {title}\r").unwrap();
                }
            }
        }
        let mut values: BTreeMap<_, _> = Stat::ALL
            .iter()
            .copied()
            .filter_map(|stat| Some((stat, gear::base(item, stat)?)))
            .collect();
        self.group(view, &mut values, "Recoil", RECOIL);
        self.group(view, &mut values, "Way back", WAY_BACK);
        if let Some(row) = row {
            let camera = &row.shot.camera;
            let angles = camera.aimed.as_ref().unwrap_or(&camera.hip);
            let gun = &row.shot.gun;
            writeln!(
                self.0,
                "# Camera wobble (read-only)  |  Up {}°  Side {}°\r",
                peak(&angles.up),
                peak(&angles.side)
            )
            .unwrap();
            writeln!(
                self.0,
                "# Gun kick (read-only)       |  Back {} mm  Up {}°  Side {}°\r",
                peak(&gun.back),
                peak(&gun.up),
                peak(&gun.side)
            )
            .unwrap();
        }
        self.group(view, &mut values, "Hip shake (recoil)", HIP_SHAKE);
        if let View::Example = view {
            self.put(
                b"#\r\n# Hip shake is separate from the camera wobble in the firing animation.\r\n",
            );
            self.put(b"# Default Kick time follows Fire rate. The simulator rounds it to 0.001 s.\r\n#\r\n");
            return;
        }
        self.put(b"# Other weapon settings\r\n");
        for (stat, value) in values {
            text::write_value(self, stat, value);
        }
    }
}

fn template(simulator: &Simulator) -> Template {
    let mut weapons = BTreeMap::new();
    let mut armor = BTreeMap::new();
    for row in &Dictionary::shared().items {
        let path = &row.cfg_name;
        let Some(key) = text::section(path.as_bytes()) else {
            continue;
        };
        let config = game_data::config(game_data::shared(), path)
            .unwrap()
            .unwrap();
        let old = if key.starts_with(b"wpn_") {
            let item = Item::Weapon(config);
            if item.number("parameters", "rounds_per_minute").is_none() {
                continue;
            }
            weapons.insert(key, item)
        } else {
            armor.insert(key, Item::Armor(config))
        };
        assert!(old.is_none(), "duplicate lab section for {path}");
    }
    let mut out = Template::default();
    // Use the same values and field order as the editable sections. Prefer an
    // example with visible camera motion when the release includes it.
    if let Some((&key, item)) = weapons
        .get_key_value(b"wpn_hk416".as_slice())
        .or_else(|| weapons.first_key_value())
    {
        out.weapon(View::Example, key, item, simulator);
    }
    out.put(b"# Equipment lab. Save during a match to update every player and bot. The last save replaces all changes.\r\n# ");
    text::write_range(&mut out, Stat::Rpm);
    out.put(b". ");
    text::write_range(&mut out, Stat::Magazine);
    out.put(b".\r\n");
    for (heading, items) in [("Weapons", weapons), ("Armor", armor)] {
        out.put(b"\r\n# ");
        out.put(heading.as_bytes());
        out.put(b"\r\n");
        for (key, item) in items {
            out.put(b"\r\n");
            if let Item::Weapon(_) = &item {
                out.weapon(View::Editable, key, &item, simulator);
                continue;
            }
            text::write_weapon(&mut out, key);
            for &stat in Stat::ALL {
                if let Some(value) = gear::base(&item, stat) {
                    text::write_value(&mut out, stat, value);
                }
            }
        }
    }
    out.put(b"\r\n# Sets\r\n# Bonuses apply to complete sets. Empty sections have no editable bonus.\r\n");
    out.put(b"# blast_damage and quiet_steps use steps of 0.005.\r\n");
    let mut sets = ArmourSets::shared().sets().iter().collect::<Vec<_>>();
    sets.sort_by_key(|set| set.key());
    for set in sets {
        let name = format!("set.{}", set.key());
        out.put(b"\r\n");
        text::write_weapon(&mut out, name.as_bytes());
        if let Some(active) = ArmourSets::lab_sets()
            .iter()
            .find(|row| row.name() == name.as_bytes())
        {
            for (stat, value) in active.lines() {
                text::write_value(&mut out, stat, value);
            }
        }
    }
    out
}

fn main() {
    game_data::init().expect("lab server game data");
    let calculator = std::env::args_os()
        .nth(1)
        .expect("path to the release calculator's calc.js");
    let script = std::fs::read_to_string(calculator).expect("read calculator");
    std::io::stdout()
        .write_all(&template(&Simulator::read(&script)).0)
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn calculator_labels_leave_the_editable_numbers_unchanged() {
        let simulator = Simulator::read(
            r#"const DATA = {"weapons":{"sample":{"name":"Sample",
            "shot":{"camera":{"hip":{"up":[0,-0.892,0.3],"side":[0,0.91,-0.91]}}}}}}; other();"#,
        );
        let mut out = Template::default();
        let item = Item::Weapon(ConfigValue::Named(vec![(
            "recoil".into(),
            ConfigValue::Named(vec![
                ("recoil_power".into(), ConfigValue::Float(0.55)),
                ("min_top_recoil".into(), ConfigValue::Float(1.7)),
                (
                    "compensation_integral_gain".into(),
                    ConfigValue::Float(10.0),
                ),
                ("min_shake_recoil".into(), ConfigValue::Float(0.2)),
            ]),
        )]));
        out.weapon(View::Example, b"sample", &item, &simulator);
        let file = String::from_utf8(out.0).unwrap();
        assert!(file.starts_with("# EXAMPLE  |  Sample"));
        assert!(file.lines().all(|line| line.starts_with('#')));
        assert!(file.contains("Camera wobble (read-only)  |  Up -0.892°  Side 0.91°"));
        let fields = file
            .lines()
            .filter_map(|line| line.strip_prefix("#   ")?.split_once('#'))
            .filter(|(field, _)| !field.trim().is_empty())
            .map(|(field, hint)| (field.trim(), hint.trim().split("  |").next().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(
            fields,
            [
                ("top_min = 1.7", "Up min"),
                ("recoil = 0.55", "Taper"),
                ("pid_i = 10", "Build-up"),
                ("shake_min = 0.2", "Minimum strength"),
            ]
        );
    }

    #[test]
    fn headings_are_unique_sorted_and_include_every_set() {
        let simulator = Simulator {
            weapons: BTreeMap::new(),
        };
        let file = String::from_utf8(template(&simulator).0).unwrap();
        let (example, _) = file.split_once("# Weapons\r\n").unwrap();
        assert!(example.starts_with("# EXAMPLE"));
        assert!(
            example
                .lines()
                .all(|line| line.is_empty() || line.starts_with('#'))
        );
        let mut names = HashSet::new();
        let mut last = "";
        let mut groups = Vec::new();
        for line in file.lines() {
            if matches!(line, "# Weapons" | "# Armor" | "# Sets") {
                groups.push(line);
                last = "";
            } else if line.starts_with('[') {
                let name = line.trim_matches(['[', ']']);
                assert!(names.insert(name) && name > last, "{name}");
                last = name;
            }
        }
        assert_eq!(groups, ["# Weapons", "# Armor", "# Sets"]);
        for set in ArmourSets::shared().sets() {
            assert!(names.contains(format!("set.{}", set.key()).as_str()));
        }
    }
}
