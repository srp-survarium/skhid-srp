//! How far a shot is heard by the weapon that fired it and by what is on its muzzle.
//!
//! The game's own numbers: a weapon config's `states/fire/sounds/third_view` is the shot as the others hear it, layers of sound that each
//! end at a distance, and the shot reaches the farthest of them (`survarium::v026g::shot_reach` is the reading, `srp-shot-reach` the tool).
//!
//! - **240 m:** a shot with the game's distant sound. It is among a shot's environment layers, of which each room plays its own
//!   (`docs/notes/room-acoustics.md`); the bots go by the farthest of them everywhere.
//! - **80 m:** a silenced shot, which has no distant sound. Nine guns with a factory silencer take their loud shot when a muzzle device is
//!   fitted in its place ([`Muzzle`]).
//! - **12 to 85 m:** five workshop weapons with sounds of their own and no distant one: the Gatling gun's 85 m the farthest.
//!
//! The table is `shot_reach.tsv`, keyed by the weapon's config stem (`wpn_ak_74u` of `gameplay/items/weapons/wpn_ak_74u.options`, the
//! dictionary item's `cfg_name`). It is kept here because the bots' tests have no sound files; a new weapon, or one whose sound a release
//! changes, gets its row when the tool is run on that release's files (`srp-shot-reach --dir <game folder> --check shot_reach.tsv` says
//! what is missing or differs).

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::sounds::Muzzle;

/// The table's text (`survarium::v026g::shot_reach::row` a line, sorted by name).
const TABLE: &str = include_str!("shot_reach.tsv");

/// How far a gun's shot is heard, metres, the environment layers in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    own_m: f32,
    /// With a device in its muzzle slot.
    device_m: f32,
}

/// The shot's reach by weapon config stem, sorted by name.
fn table() -> &'static [(&'static str, Reach)] {
    static ROWS: std::sync::OnceLock<Vec<(&'static str, Reach)>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| TABLE.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).map(row).collect())
}

/// A row: the name, the general metres, those with the environment and those with a muzzle device; a field left out is the one before it.
fn row(line: &'static str) -> (&'static str, Reach) {
    let mut fields = line.split('\t');
    let name = fields.next().expect("a row of shot_reach.tsv");
    let mut metres = |before: Option<f32>| match fields.next() {
        None | Some("") => before.expect("metres in shot_reach.tsv"),
        Some(metres) => metres.parse().expect("metres in shot_reach.tsv"),
    };
    let general_m = metres(None);
    let own_m = metres(Some(general_m));
    (name, Reach { own_m, device_m: metres(Some(own_m)) })
}

/// The reach of the weapon whose config is `cfg_name` (a path or a stem) with this on its muzzle, if the table has it.
pub(crate) fn reach_of(cfg_name: &str, muzzle: Muzzle) -> Option<f32> {
    let stem = cfg_name.rsplit('/').next().unwrap_or(cfg_name);
    let stem = stem.strip_suffix(".options").unwrap_or(stem);
    let rows = table();
    let row = rows.binary_search_by(|(name, _)| name.cmp(&stem)).ok()?;
    let Reach { own_m, device_m } = rows[row].1;
    Some(match muzzle {
        Muzzle::Own => own_m,
        Muzzle::Device => device_m,
    })
}

/// The reach of the weapon item `dict_id`: its config's row, else (a form of a part set, whose
/// config's sounds are its gun's) its gun's (`Dictionary::base_of`).
pub(crate) fn reach_of_item(dictionary: &Dictionary, dict_id: u16, muzzle: Muzzle) -> Option<f32> {
    let of = |dict_id: u16| reach_of(&dictionary.item(dict_id)?.cfg_name, muzzle);
    of(dict_id).or_else(|| of(dictionary.base_of(dict_id)))
}

/// The reach of the weapon in kit slot `slot` of kit `kit` of `profile`, as it is fitted there. `None`: no weapon there, or one the table
/// does not have.
pub(crate) fn of_profile(profile: &MatchProfile, kit: usize, slot: usize) -> Option<f32> {
    let (index, _) = (*profile.kits.get(kit)?.slots.get(slot)?)?;
    let gun = profile.items.get(usize::from(index))?;
    reach_of_item(Dictionary::shared(), gun.dict_id, Muzzle::of(gun))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sorted_and_finds_a_weapon_by_path_or_stem() {
        assert!(table().windows(2).all(|w| w[0].0 < w[1].0));
        let own = |name| reach_of(name, Muzzle::Own);
        assert_eq!(own("gameplay/items/weapons/wpn_ak_74u.options"), Some(240.0));
        assert_eq!(own("wpn_vss"), Some(80.0));
        assert_eq!(own("wpn_nothing"), None);
    }

    /// A gun's shot is heard to 240 m; to 80 m the silenced ones, of which nine are loud with a muzzle device; and as far as their own
    /// sounds go those of the workshop's weapons that have no distant sound.
    #[test]
    fn every_gun_is_loud_silenced_or_one_of_the_five_with_sounds_of_their_own() {
        const SILENCED: [&str; 5] = ["wpn_val", "wpn_vss", "wpn_vss_premium", "wpn_vssk", "wpn_vssk_camo"];
        const FACTORY_SILENCER: [&str; 9] = [
            "wpn_a9_91",
            "wpn_kriss_vector",
            "wpn_mp7",
            "wpn_mp7_silencer",
            "wpn_mp7_silencer_special",
            "wpn_sr3m",
            "wpn_sr3m_premium",
            "wpn_vsk_94",
            "wpn_vsk_94_premium",
        ];
        const OWN_SOUNDS: [(&str, f32); 5] = [
            ("wpn_metro_flamethrower", 35.0),
            ("wpn_metro_gatling", 85.0),
            ("wpn_metro_helsing", 12.0),
            ("wpn_metro_railgun", 80.0),
            ("wpn_metro_tikhar", 35.0),
        ];
        for &(name, reach) in table() {
            let own = OWN_SOUNDS.iter().find(|(own, _)| *own == name).map(|&(_, metres)| [metres; 2]);
            let silenced = SILENCED.contains(&name).then_some([80.0; 2]);
            let factory = FACTORY_SILENCER.contains(&name).then_some([80.0, 240.0]);
            assert_eq!([reach.own_m, reach.device_m], own.or(silenced).or(factory).unwrap_or([240.0; 2]), "{name}");
        }
        let named = SILENCED.into_iter().chain(FACTORY_SILENCER).chain(OWN_SOUNDS.map(|(name, _)| name));
        assert_eq!(named.filter(|name| reach_of(name, Muzzle::Own).is_none()).collect::<Vec<_>>(), [""; 0], "named, and not in the table");
    }

    /// A gun with a factory silencer is heard by what stands in its muzzle slot, whatever else is on it; a gun without one is loud with
    /// a device too.
    #[test]
    fn a_kits_gun_is_heard_by_what_is_on_its_muzzle() {
        use survarium::v026g::lobby::Upgrade as Record;
        use survarium::v026g::loadouts::Loadout;
        use survarium::v026g::match_msgs::static_info::Upgrade;
        use survarium::v026g::scopes::SCOPE_SLOT;
        use survarium::v026g::weapon_kit::{self, GRIP_SLOT, MUZZLE_SLOT};
        let heard = |gun: &str, slots: &[u8]| {
            let dictionary = Dictionary::shared();
            let kit = Loadout::from_names(dictionary, [(7, gun)]).expect("a kit");
            let modifiers = [0.0; survarium::v026g::skills::MODIFIERS];
            let mut profile = MatchProfile::from_loadouts("human", 0, &[&kit], modifiers, dictionary, 1);
            let fitted = slots.iter().map(|&param| Record { id: 100 + u32::from(param), a: 200 + u32::from(param), value: 0, param });
            let sent = weapon_kit::pack(&fitted.collect::<Vec<_>>());
            profile.items[0].upgrades =
                sent.iter().map(|&Record { id, a, value, param }| Upgrade { id, unknown_4: a, unknown_8: value, param }).collect();
            of_profile(&profile, 0, 7)
        };
        let of_the_sr3m: [(&[u8], f32); 4] =
            [(&[], 80.0), (&[SCOPE_SLOT, GRIP_SLOT], 80.0), (&[MUZZLE_SLOT], 240.0), (&[SCOPE_SLOT, MUZZLE_SLOT, GRIP_SLOT], 240.0)];
        for (fitted, metres) in of_the_sr3m {
            assert_eq!(heard("sr3m", fitted), Some(metres), "slots {fitted:?}");
        }
        assert_eq!([heard("ak_74u", &[]), heard("ak_74u", &[MUZZLE_SLOT])], [Some(240.0); 2]);
    }

    #[test]
    fn a_shot_is_quiet_when_its_gun_is_known_to_have_no_distant_sound() {
        use crate::v026g::bots::view::{Sound, SoundKind};
        let quiet = |reach_m| Sound { from: 0, kind: SoundKind::Shot, at: mapdata::Vec3::ZERO, time: 0, reach_m }.is_quiet_shot();
        for &(name, Reach { own_m, device_m }) in table() {
            assert_eq!([own_m, device_m].map(|reach_m| quiet(Some(reach_m))), [own_m, device_m].map(|reach_m| reach_m != 240.0), "{name}");
        }
        assert!(!quiet(reach_of("wpn_nothing", Muzzle::Own)));
    }

    /// Every weapon any kit of any tier and role can carry has a row: a weapon added to a kit
    /// without one fails here, named (run `srp-shot-reach` on the archives for its row).
    #[test]
    fn every_weapon_of_the_bots_kits_has_a_reach() {
        use crate::v026g::bots::guns::Arms;
        use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKit, RusherKits};
        let mut missing = std::collections::BTreeSet::new();
        for tier in BotTier::ALL {
            for kits in RusherKit::ALL.map(RusherKits::both).into_iter().chain([RusherKits::default()]) {
                for role in BotRole::ALL {
                    for arms in Arms::kits_of(BotEquipment::of(tier, kits), role) {
                        let item = arms.primary.0.item;
                        if reach_of(&format!("wpn_{item}"), Muzzle::Own).is_none() {
                            missing.insert(item);
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "no row in shot_reach.tsv for {missing:?}");
    }

    /// With the live game data (`SRP_GAME_DATA`, the server's file) every weapon of the
    /// dictionary has a row, named when it has none.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn every_weapon_of_the_live_game_data_has_a_reach() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
        // The table is keyed by the config's stem (`wpn_ak_74u`): the dictionary name (`ak_74u`) is not a key.
        let dictionary = Dictionary::shared();
        let silent: Vec<String> = survarium::v026g::weapons::all()
            .iter()
            .filter(|w| reach_of_item(dictionary, w.dict_id, Muzzle::Own).is_none())
            .map(|w| w.name.to_owned())
            .collect();
        assert!(silent.is_empty(), "no row in shot_reach.tsv for {silent:?}");
    }
}
