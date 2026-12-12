//! Build the balance executable's startup file from the exact game data used by the lab.
#![forbid(unsafe_code)]

use binary_config_parser::tree::ConfigValue;
use std::collections::BTreeMap;
use std::io::Write;
use survarium::v026g::{armour_sets::ArmourSets, dictionary::Dictionary, game_data};
use weapon_lab::gear::{self, Config, Hit};
use weapon_lab::text::{self, Sink};
use weapon_lab::Stat;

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
        section.split('/').try_fold(self.config(), ConfigValue::get)?.get(key)?.as_f32()
    }

    fn chamber(&self) -> bool {
        self.config().get("states").and_then(|s| s.get("chamber_a_round")).is_some()
    }

    fn protection(&self, part: &str, kind: Hit) -> Option<f32> {
        let kind = match kind { Hit::Ranged => "ranged", Hit::Toxic => "toxic" };
        self.config().get("hit_params")?.get(part)?.get("hit_types")?.get(kind)?.get("armor")?.as_f32()
    }
}

#[derive(Default)]
struct Template(Vec<u8>);

impl Sink for Template {
    fn put(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn template() -> Template {
    let mut weapons = BTreeMap::new();
    let mut armor = BTreeMap::new();
    for row in &Dictionary::shared().items {
        let path = &row.cfg_name;
        let Some(key) = text::section(path.as_bytes()) else { continue };
        let config = game_data::config(game_data::shared(), path).unwrap().unwrap();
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
        if let Some(active) = ArmourSets::lab_sets().iter().find(|row| row.name() == name.as_bytes()) {
            for (stat, value) in active.lines() {
                text::write_value(&mut out, stat, value);
            }
        }
    }
    out
}

fn main() {
    game_data::init().expect("lab server game data");
    std::io::stdout().write_all(&template().0).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn headings_are_unique_sorted_and_include_every_set() {
        let file = String::from_utf8(template().0).unwrap();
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
