//! Build the balance executable's startup file from the exact game data used by the lab.
#![forbid(unsafe_code)]

#[path = "srp-lab-template/pattern.rs"]
mod pattern;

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
const PATTERN: &[(Stat, &str)] = &[
    (
        Stat::RecoilVersion,
        "1 = current, 2 = 0.69 pattern (hip and aimed)",
    ),
    (Stat::V2Vertical, "Up multiplier (0 to 5)"),
    (Stat::V2Horizontal, "Side multiplier (0 to 5)"),
    (
        Stat::V2Randomness,
        "Variation (0 to 5, 0 repeats the exact pattern)",
    ),
];

const ANIMATION: &[(Stat, &str)] = &[
    (Stat::V2Camera, "Camera track multiplier (0 to 5)"),
    (Stat::V2Arms, "Hands and arms multiplier (0 to 5)"),
    (Stat::V2Gun, "Item motion multiplier (0 to 5)"),
];

const RECOIL: &[(Stat, &str)] = &[
    (Stat::Rpm, "Fire rate (rpm)"),
    (Stat::FirstShot, "First shot (×)"),
    (Stat::FirstShotAfter, "First shot after (s)"),
    (Stat::TopMin, "Up min"),
    (Stat::TopMax, "Up max"),
    (Stat::TopGrowth, "Up growth"),
    (Stat::TopGrowthLimit, "Up growth limit"),
    (Stat::LeftMin, "Left min"),
    (Stat::LeftMax, "Left max"),
    (Stat::LeftGrowth, "Left growth"),
    (Stat::LeftGrowthLimit, "Left growth limit"),
    (Stat::RightMin, "Right min"),
    (Stat::RightMax, "Right max"),
    (Stat::RightGrowth, "Right growth"),
    (Stat::RightGrowthLimit, "Right growth limit"),
    (Stat::SideLimit, "Side limit"),
    (
        Stat::Recoil,
        "Taper  |  Higher keeps more kick as the view climbs",
    ),
    (Stat::RecoilLimit, "Climb limit"),
    (Stat::ShakeLimit, "Shake limit"),
    (Stat::KickTime, "Kick time (s)  |  Time to reach full kick"),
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

const WOBBLE: &[(Stat, &str)] = &[
    (Stat::CameraUp, "Up (degrees, -10 to 10)"),
    (Stat::CameraSide, "Side (degrees, -10 to 10)"),
    (
        Stat::CameraProfile,
        "Shape only  |  0 = own or simulator fallback, 1 = HK416",
    ),
];

const KICK: &[(Stat, &str)] = &[
    (Stat::GunBack, "Back (mm, -100 to 100)"),
    (Stat::GunUp, "Up (degrees, -10 to 10)"),
    (Stat::GunSide, "Side (degrees, -10 to 10)"),
];

// scripts/wiki/shot_motions.py measures the released clips. Use the same
// samples that the simulator reads for shapes and signed peak values.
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

impl Motion {
    fn aimed(&self) -> &Angles {
        self.camera.aimed.as_ref().unwrap_or(&self.camera.hip)
    }

    fn peaks(&self) -> [(Stat, f32); 6] {
        let aimed = self.aimed();
        [
            (Stat::CameraUp, peak(&aimed.up)),
            (Stat::CameraSide, peak(&aimed.side)),
            (Stat::CameraProfile, 0.0),
            (Stat::GunBack, peak(&self.gun.back)),
            (Stat::GunUp, peak(&self.gun.up)),
            (Stat::GunSide, peak(&self.gun.side)),
        ]
    }
}

// Emit typed, immutable data for just this build. Clip names are from the
// server's item configs, including variants and last-round animations.
fn clips<'a>(fire: &'a ConfigValue, key: &str) -> Vec<&'a str> {
    let Some(ConfigValue::Indexed(list)) = fire.get(key) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(ConfigValue::as_str)
        .map(|name| name.strip_prefix("resources/").unwrap_or(name))
        .collect()
}

fn axis(samples: &[f32]) -> String {
    assert!(samples.is_empty() || samples.len() == 33);
    assert!(samples.iter().all(|v| v.is_finite()));
    // These are measured samples. Embed their exact f32 bits so even
    // measurements such as 0.318 cannot be mistaken for math constants.
    let bits = |v: f32| format!("f32::from_bits({:#010x})", v.to_bits());
    let values = samples
        .iter()
        .copied()
        .map(bits)
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "Axis {{ peak: {}, samples: &[{values}] }}",
        bits(peak(samples))
    )
}

fn angles(pair: &Angles) -> String {
    format!("[{}, {}]", axis(&pair.up), axis(&pair.side))
}

fn profiles(simulator: &Simulator) -> String {
    use std::fmt::Write as _;
    let mut paths = std::collections::BTreeSet::new();
    let hk = &simulator.weapons["wpn_hk416"].shot;
    assert!(!hk.aimed().up.is_empty() && !hk.aimed().side.is_empty());
    let mut out = format!(
        "const HK: [Axis; 2] = {};\nstatic PROFILES: &[Profile] = &[\n",
        angles(hk.aimed())
    );
    for row in &Dictionary::shared().items {
        let Some(key) = text::section(row.cfg_name.as_bytes()).filter(|k| k.starts_with(b"wpn_"))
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
        let name = std::str::from_utf8(key).unwrap();
        let fire = config
            .get("states")
            .and_then(|s| s.get("fire"))
            .unwrap_or_else(|| panic!("{name} has no fire state"));
        let hands = clips(fire, "user_animations");
        let body = clips(fire, "animations");
        paths.extend(
            hands
                .iter()
                .chain(&body)
                .map(|name| name.to_ascii_lowercase()),
        );
        let still = Motion::default();
        let shot = simulator.weapons.get(name).map_or(&still, |w| &w.shot);
        let gun = &shot.gun;
        for (stat, value) in shot.peaks() {
            assert!(stat.domain().holds(value), "{name} {stat:?} {value}");
        }
        writeln!(out, "Profile {{ name: {name:?}, id: {}, hands: &{hands:?}, body: &{body:?}, hip: {}, aimed: {}, gun: [{}, {}, {}] }},",
            row.dict_id, angles(&shot.camera.hip), angles(shot.aimed()),
            axis(&gun.back), axis(&gun.up), axis(&gun.side)).unwrap();
    }
    out.push_str("];\n");
    let paths = paths.into_iter().collect::<Vec<_>>();
    writeln!(out, "static FIRE_PATHS: &[&str] = &{paths:?};").unwrap();
    out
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
            .filter_map(|&(stat, label)| {
                let value = values.remove(&stat);
                (value.is_some() || stat.growth_for_limit().is_some()).then_some((stat, value, label))
            })
            .peekable();
        if lines.peek().is_none() {
            return;
        }
        writeln!(self.0, "# {name}\r").unwrap();
        for (stat, value, label) in lines {
            match view {
                View::Editable => match value {
                    Some(value) => text::write_value(self, stat, value),
                    None => text::write_blank_limit(self, stat),
                },
                View::Example => {
                    let number = value.map(text::number);
                    let number = number.as_ref().map_or("", |n| std::str::from_utf8(n.as_bytes()).unwrap());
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
        self.group(view, &mut values, "Recoil version", PATTERN);
        if let View::Example = view {
            self.put(b"# Aimed fire: V1 uses aimed_recoil. For v2_aim[n], set recoil_version = 2 in that weapon section.\r\n");
            self.put(b"# Save during a match. See weapon-lab.current.txt for active settings and warnings.\r\n");
            self.put(b"# V2 uses this weapon's 0.69 shot sequence and recovery. Leave all three multipliers at 1 to start.\r\n");
            self.put(b"# Both versions use rpm. V2 ignores V1 recoil, Way back and Hip shake. Camera wobble and Gun kick stay separate.\r\n");
        }
        self.group(view, &mut values, "V2 animation", ANIMATION);
        if let View::Example = view {
            self.put(b"# V2 uses 0.69d animation. 1 = original movement, 0 = still. Explicit camera and gun edits take priority.\r\n");
            self.put(b"# V2 step columns are strength, direction in degrees (90 = up), spread added after this shot.\r\n");
            self.put(b"#   v2_aim[1] = 1.25, 90, 4\r\n# V2 zoom columns are extra recoil and extra spread. 0.25 adds 25%.\r\n");
            self.put(b"#   v2_aim_zoom[4] = 0.35, 0.2\r\n# Cooldown and recovery per shot are seconds. Higher accuracy reduces variation.\r\n");
        }
        if let View::Example = view {
            self.put(b"#\r\n# V1 | Growth limits control the multiplier for each shot\r\n");
            self.put(b"# Up, Left and Right grow independently. With nonzero growth, each uses\r\n");
            self.put(b"# multiplier = first_shot + n * growth. The first shot has n = 0.\r\n");
            self.put(b"# A reload, switching weapons or a pause of first_shot_after seconds restarts the count.\r\n");
            self.put(b"# With first_shot = 1, each matching growth limit works like this before taper\r\n");
            self.put(b"#   top_growth = 0.25 and top_growth_limit = 1.5 give 1, 1.25, 1.5, 1.5 ... (ceiling).\r\n");
            self.put(b"#   left_growth = -0.25 and left_growth_limit = 0.5 give 1, 0.75, 0.5, 0.5 ... (floor).\r\n");
            self.put(b"# The same applies to right_growth_limit. Blank means no stop. A multiplier never goes below 0.\r\n");
            self.put(b"# A growth limit of 0 caps positive growth at 0. Negative growth can fall all the way to 0.\r\n");
            self.put(b"# Growth 0 ignores its limit and uses first_shot once, then 1. Shake always uses this rule.\r\n");
            self.put(b"# Growth accepts -100 to 100. Growth limits accept -1000 to 1000 or a blank.\r\n");
            self.put(b"#\r\n# V1 | Taper limits control how much the next kick adds as recoil builds up\r\n");
            self.put(b"# recoil_limit measures upward climb in Up units. side_limit measures distance from centre\r\n");
            self.put(b"# in Left/Right units, in either direction. shake_limit measures hip shake (1 = full strength).\r\n");
            self.put(b"# As an offset approaches its limit, each new kick on that axis gets smaller. At the limit it adds 0.\r\n");
            self.put(b"# Example with recoil_limit = 20 and recoil = 1, a climb of 10 leaves half the next upward kick.\r\n");
            self.put(b"# For these three limits, 0 disables taper and keeps the full kick. Each accepts 0 to 1000.\r\n");
            self.put(b"# The animation can only reach 63.735 up, 21.48 to either side and 1 shake. Higher limits\r\n");
            self.put(b"# reduce taper on the way there. You can still aim freely with the mouse.\r\n#\r\n");
        }
        self.group(view, &mut values, "Fire rate and V1 recoil", RECOIL);
        self.group(view, &mut values, "Way back", WAY_BACK);
        let still = Motion::default();
        values.extend(row.map_or(&still, |w| &w.shot).peaks());
        self.group(view, &mut values, "Camera wobble", WOBBLE);
        self.group(view, &mut values, "Gun kick", KICK);
        self.group(view, &mut values, "Hip shake (recoil)", HIP_SHAKE);
        if let View::Example = view {
            self.put(
                b"#\r\n# Hip shake is separate from the camera wobble in the firing animation.\r\n",
            );
            self.put(b"# To copy HK416 wobble, copy its signed Up and Side and set camera_wobble_profile = 1.\r\n");
            self.put(b"# Gun kick moves the model and sights. Camera wobble moves the view.\r\n");
            self.put(b"# Default Kick time follows Fire rate. The simulator rounds it to 0.001 s.\r\n#\r\n");
            return;
        }
        self.put(b"# Other weapon settings\r\n");
        for (stat, value) in values {
            text::write_value(self, stat, value);
        }
    }
}

fn template(simulator: &Simulator, bank: &'static [u8]) -> Template {
    let mut ids = BTreeMap::new();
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
            ids.insert(key, row.dict_id);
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
    out.put(b"# Equipment lab. Save during a match to update every player and bot. The first save shares your overrides. Later saves merge only your edits.\r\n# Compare weapon-lab.current.txt on both computers. A blank weapon-lab.txt resets the whole match.\r\n# ");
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
                if !bank.is_empty() {
                    let profile = weapon_lab::pattern::Profile::find(bank, ids[key])
                        .expect("missing V2 weapon");
                    for (aim, controls, _, _) in weapon_lab::tuning::modes() {
                        let mode = match aim {
                            weapon_lab::pattern::Aim::Hip => "hip",
                            weapon_lab::pattern::Aim::Aimed => "aim",
                        };
                        writeln!(out.0, "# V2 {mode} recovery and accuracy (requires recoil_version = 2)\r").unwrap();
                        for stat in controls {
                            text::write_value(
                                &mut out,
                                stat,
                                stat.profile_base(profile, 0).unwrap(),
                            );
                        }
                        writeln!(out.0, "# Zoom level | extra recoil, extra spread\r").unwrap();
                        for slot in 1..=8 {
                            let [kick, spread] = profile.zoom(aim, slot).unwrap();
                            writeln!(out.0, "v2_{mode}_zoom[{slot}] = {kick}, {spread}\r").unwrap();
                        }
                        writeln!(out.0, "# Shot | strength, direction, spread (requires recoil_version = 2)\r").unwrap();
                        for n in 1..=profile.steps(aim) {
                            let row = profile.step(aim, n).unwrap();
                            writeln!(
                                out.0,
                                "v2_{mode}[{n}] = {}, {}, {}\r",
                                row.strength, row.degrees, row.spread
                            )
                            .unwrap();
                        }
                    }
                }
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
    let simulator = Simulator::read(&script);
    let bank = if let Some(path) = std::env::args_os().nth(3) {
        let leaves =
            std::env::var_os("SRP_LAB_RECOIL_LEAVES").expect("0.69d game.options --leaves dump");
        let bank =
            pattern::build(&std::fs::read_to_string(leaves).expect("read 0.69d game.options dump"));
        std::fs::write(path, bank).expect("write the lab recoil bank");
        bank
    } else {
        &[]
    };
    if let Some(path) = std::env::args_os().nth(2) {
        std::fs::write(path, profiles(&simulator)).expect("write the client motion profiles");
    }
    std::io::stdout()
        .write_all(&template(&simulator, bank).0)
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn example_maps_signed_simulator_peaks_to_editable_fields() {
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
        assert!(!file.contains("read-only"));
        let fields = file
            .lines()
            .filter_map(|line| line.strip_prefix("#   ")?.split_once('#'))
            .filter(|(field, _)| !field.trim().is_empty())
            .map(|(field, hint)| (field.trim(), hint.trim().split("  |").next().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(
            fields,
            [
                (
                    "recoil_version = 1",
                    "1 = current, 2 = 0.69 pattern (hip and aimed)"
                ),
                ("v2_vertical = 1", "Up multiplier (0 to 5)"),
                ("v2_horizontal = 1", "Side multiplier (0 to 5)"),
                (
                    "v2_randomness = 1",
                    "Variation (0 to 5, 0 repeats the exact pattern)"
                ),
                ("v2_camera = 1", "Camera track multiplier (0 to 5)"),
                ("v2_arms = 1", "Hands and arms multiplier (0 to 5)"),
                ("v2_gun = 1", "Item motion multiplier (0 to 5)"),
                ("top_min = 1.7", "Up min"),
                ("top_growth_limit =", "Up growth limit"),
                ("left_growth_limit =", "Left growth limit"),
                ("right_growth_limit =", "Right growth limit"),
                ("recoil = 0.55", "Taper"),
                ("pid_i = 10", "Build-up"),
                ("camera_wobble_up = -0.892", "Up (degrees, -10 to 10)"),
                ("camera_wobble_side = 0.91", "Side (degrees, -10 to 10)"),
                ("camera_wobble_profile = 0", "Shape only"),
                ("gun_kick_back = 0", "Back (mm, -100 to 100)"),
                ("gun_kick_up = 0", "Up (degrees, -10 to 10)"),
                ("gun_kick_side = 0", "Side (degrees, -10 to 10)"),
                ("shake_min = 0.2", "Minimum strength"),
            ]
        );
    }

    #[test]
    fn headings_are_unique_sorted_and_include_every_set() {
        let simulator = Simulator {
            weapons: BTreeMap::new(),
        };
        let file = String::from_utf8(template(&simulator, &[]).0).unwrap();
        let (example, items) = file.split_once("# Weapons\r\n").unwrap();
        assert!(example.contains("1, 1.25, 1.5, 1.5"));
        assert!(example.contains("1, 0.75, 0.5, 0.5"));
        assert!(example.contains("0 disables taper"));
        assert!(example.contains("Blank means no stop"));
        let guns = items.split_once("# Armor\r\n").unwrap().0;
        for gun in guns.split("\n[").skip(1) {
            for stat in [Stat::TopGrowth, Stat::TopGrowthLimit, Stat::LeftGrowth, Stat::LeftGrowthLimit,
                         Stat::RightGrowth, Stat::RightGrowthLimit, Stat::SideLimit, Stat::ShakeLimit] {
                let key = format!("{} =", stat.name());
                assert_eq!(gun.lines().filter(|s| s.starts_with(&key)).count(), 1, "{stat:?}");
                assert!(example.contains(&key));
            }
        }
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
