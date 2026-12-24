//! How far a shot is heard by the weapon that fired it (H1c).
//!
//! The game's own number, per weapon (PROVEN data): the weapon config's `states/fire/sounds/
//! third_view` names a composite sound whose layers carry a `max_distance`; each layer's sound
//! (a collection, or a single sound) names a `spl_preset` whose `.spl` volume curve reaches 0 at
//! its cull. A layer is heard out to min(its `max_distance`, its preset's cull) and the shot
//! reaches the largest over the weapon's enabled layers: 55 m (the suppressed: VSS, VAL, A9-91,
//! VSK-94), 100 m (pistols, most shotguns, UZI), 150 m (the AK family, SKS, SVD, SMGs) and 200 m
//! (the bolt rifles); and 19.3 m (FN P90 and MP7: every layer of their composites is on the
//! `main_3rd_view` curve, which reaches 0 at 19.293 m, and none is on an echo or distant curve as
//! the other SMGs' are; PROVEN data, the intent is a GUESS). All 83 weapons of the live archives
//! have a chain that resolves to the end (`srp-shot-reach --check` says `partial` otherwise).
//!
//! **Rudnya's environment layer.** The 0.29a3 weapons' composites (FN P90, HK416, M4A1, MP7, Neostead,
//! PKP, Saiga-12, Vepr-12) carry a layer `weapons/environments/level_01/...` (no other level has
//! one). For the Neostead, Saiga-12 and Vepr-12 it is a `core_distant_one_shot` echo that reaches
//! 240 m; without it they reach 21 m (Neostead) or 19.3 m. Nothing in the executable (no string for
//! `environments`) or the data picks an environment layer by level, so the client plays it on every
//! map (LIKELY-strong, not proven: the composite loader has no level field and the layer is one
//! more layer of the composite). The table keeps the reach without it in the second column, as
//! information, and the reach with it in a third where it differs (240). **The owner took the
//! LIKELY reading (2026-10-27: "are there any other weapon with 200 m+ sound range? if yes I am ok
//! with 240"; the four guns at exactly 200 m are the bolt rifles Mosin, Rem 700 (and its premium)
//! and SV-98, nothing is above 200 but these five): the bots hear these five guns to 240 m on
//! every map.**
//!
//! The table is `shot_reach.tsv`, made by `srp-shot-reach` from the game's archives
//! (`survarium::v026g::shot_reach` is the derivation, read from the files), keyed by the weapon's
//! config stem (`wpn_ak_74u` of `gameplay/items/weapons/wpn_ak_74u.options`, the dictionary
//! item's `cfg_name`). The server's game data carries no sound files, so a new or patched weapon
//! gets its row when the tool is run on the release's archives (`srp-shot-reach <archives>
//! --check shot_reach.tsv` says what is missing or differs).

/// The table's text: `name TAB metres` a line, sorted by name.
const TABLE: &str = include_str!("shot_reach.tsv");

/// The shot's reach in metres by weapon config stem, sorted by name.
fn table() -> &'static [(&'static str, f32)] {
    static ROWS: std::sync::OnceLock<Vec<(&'static str, f32)>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        TABLE
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| {
                // name, the general metres, and the with-environment metres where they differ: the
                // bots hear a shot as far as the last of them (the owner, 2026-10-27).
                let mut fields = line.split('\t');
                let name = fields.next().expect("a row of shot_reach.tsv");
                let general = fields.next().expect("metres in shot_reach.tsv");
                let metres = fields.next().unwrap_or(general);
                (name, metres.parse().expect("metres in shot_reach.tsv"))
            })
            .collect()
    })
}

/// The reach of the weapon whose config is `cfg_name` (a path or a stem), if
/// the table has it.
pub(crate) fn reach_of(cfg_name: &str) -> Option<f32> {
    let stem = cfg_name.rsplit('/').next().unwrap_or(cfg_name);
    let stem = stem.strip_suffix(".options").unwrap_or(stem);
    let rows = table();
    rows.binary_search_by(|(name, _)| name.cmp(&stem))
        .ok()
        .map(|i| rows[i].1)
}

/// The reach of the weapon item `dict_id`: its config's row, else (a form of a part set, whose
/// config's sounds are its gun's) its gun's (`Dictionary::base_of`).
pub(crate) fn reach_of_item(dictionary: &survarium::v026g::dictionary::Dictionary, dict_id: u16) -> Option<f32> {
    let item = dictionary.item(dict_id)?;
    reach_of(&item.cfg_name).or_else(|| reach_of(&dictionary.item(dictionary.base_of(dict_id))?.cfg_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sorted_and_finds_a_weapon_by_path_or_stem() {
        assert!(table().windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(reach_of("gameplay/items/weapons/wpn_ak_74u.options"), Some(240.0));
        assert_eq!(reach_of("wpn_vss"), Some(80.0));
        assert_eq!(reach_of("wpn_sr3m"), Some(80.0));
        assert_eq!(reach_of("wpn_sr3m_premium"), Some(80.0));
        assert_eq!(reach_of("wpn_spas_12"), Some(240.0));
        assert_eq!(reach_of("wpn_nothing"), None);
    }

    /// In rev 80 (`gun-sounds-069d@3`), silenced weapons and `wpn_l85a2` reach 80 m (the plain MP7
    /// too since its factory silencer, 2026-12-08: its third view is the MP7A1's mix) while
    /// unsuppressed weapons with outdoor/room environment tails reach 240 m (the third column);
    /// the dry general reach stays in the second column as information.
    #[test]
    fn the_guns_with_the_environment_layer_are_heard_to_240_m_and_silenced_to_80() {
        const SILENCED_OR_80: [&str; 15] = [
            "wpn_a9_91",
            "wpn_kriss_vector",
            "wpn_l85a2",
            "wpn_mp7",
            "wpn_mp7_silencer",
            "wpn_mp7_silencer_special",
            "wpn_sr3m",
            "wpn_sr3m_premium",
            "wpn_val",
            "wpn_vsk_94",
            "wpn_vsk_94_premium",
            "wpn_vss",
            "wpn_vss_premium",
            "wpn_vssk",
            "wpn_vssk_camo",
        ];
        for stem in SILENCED_OR_80 {
            assert_eq!(reach_of(stem), Some(80.0), "{stem}");
        }
        const QUIET_NON_FIREARMS: [(&str, f32); 3] = [
            ("wpn_metro_flamethrower", 35.0),
            ("wpn_metro_helsing", 12.0),
            ("wpn_metro_tikhar", 18.0),
        ];
        for (stem, metres) in QUIET_NON_FIREARMS {
            assert_eq!(reach_of(stem), Some(metres), "{stem}");
        }
        assert_eq!(reach_of("wpn_metro_gatling"), Some(240.0));
        assert_eq!(reach_of("wpn_metro_railgun"), Some(240.0));
        let at_80: Vec<_> = table().iter().filter(|(_, m)| *m == 80.0).map(|(n, _)| *n).collect();
        assert_eq!(at_80, SILENCED_OR_80, "{at_80:?}");
        let above_200: Vec<_> = table().iter().filter(|(_, m)| *m > 200.0).map(|(n, _)| *n).collect();
        let quiet: Vec<_> = table()
            .iter()
            .filter(|(_, m)| *m < 80.0)
            .copied()
            .collect();
        assert_eq!(quiet, QUIET_NON_FIREARMS, "{quiet:?}");
        assert_eq!(
            above_200.len() + at_80.len() + quiet.len(),
            table().len(),
            "every gun is 240 m, 80 m, or a quiet non-firearm"
        );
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
                        if reach_of(&format!("wpn_{item}")).is_none() {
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
        // The table is keyed by the config's stem (`wpn_ak_74u`), as the readers look it up
        // (`game/driven.rs`'s `shot_reach_of`): the dictionary name (`ak_74u`) is not a key.
        let dictionary = survarium::v026g::dictionary::Dictionary::shared();
        let silent: Vec<String> = survarium::v026g::weapons::all()
            .iter()
            .filter(|w| reach_of_item(dictionary, w.dict_id).is_none())
            .map(|w| w.name.to_owned())
            .collect();
        assert!(silent.is_empty(), "no row in shot_reach.tsv for {silent:?}");
    }

    #[test]
    fn the_reaches_are_a_few_hundred_metres_at_most() {
        assert!(table().iter().all(|&(_, m)| m > 0.0 && m <= 300.0), "{:?}", table());
    }
}
