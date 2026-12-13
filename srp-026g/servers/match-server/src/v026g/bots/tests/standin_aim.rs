//! The stand-in camper's aim (A193): the human he stands in for, with a reflex of his own, not the bots' defaults.
//!
//! The camper's reflex, noticing and shot played by `Tuning::default()` until now, so every change of the bots' aim moved the
//! "human" that every bench meets as well (the far aim of A182 made his bolt hit more, and a bench of the next release would have
//! met a camper of another build than the one it was compared with). His aim is now the file `camper_human_aim.json`: a whole
//! `aim` section ([`AimTuning`]: the error, the wander, the settling, the reaction, the fire rules and the reflex's `combat`),
//! read once, which no default reaches. A test names every key of the current default and fails when one is missing from the
//! file, so a new aim switch is a decision for the camper too (his value, written in the file), not a silent follow of the bots'.
//! The rest of his tuning (senses, motion, the decisions the stand-in's drive bypasses) is the build's defaults as before.
//!
//! The file is the aim of the build it was written in (the far aim of A182 on: the scopes' zoom on the error, the settling and
//! the shot policy), because that is the one that matches the humans' camper: with the live-like view error the stand-in's bolt
//! hits 30 % of its shots (172; humans 30.8 %) and kills 9.9 % of the crossings (humans 7.7 %, top quarter 16 %), where the aim
//! without it hits 15 % and kills 4.7 % (A193, `snip73`, 32 cells an arm, tier 9-10, `AUTO-GUN-HIT-GAP.md`). At tier 13-15 his
//! marksman rifle hits 28 % against the humans' 19.5 % (a known gap: the far aim is not tuned per class). A change of his play is
//! a change of this file, measured against the humans' numbers, not a side effect of the bots' defaults.
//!
//! [camper aim calibration, 2026-11-15] Re-pinned to the bots' per-class calibration (A243, #1089, 2026-11-02): its four keys,
//! `class_aim` (each class's factors at skill 0 / 0.5 / 1), `skill_curve` geometric, `combat.zoom_error` all and
//! `combat.settle_k_low` 2.0, the set the class factors were fitted with (`tuning/aim.rs` `ClassAim`). The calibration puts skill
//! 0 at each class's live median and skill 1 at its bar (automatics 10.2 -> 18-20 % a shot on the target's line, live-weighted).
//! Before it, his automatic aim was the straight line with shared factors: at his skill 0.30 an error of 4.47 deg, where the
//! calibrated skill 0 (the live median) is 6.0 x 0.40 = 2.4 deg; in the camper bench (Rudnya TDM, 16 seeds) his Vityaz hit
//! 11.5 % a shot against the bots' 25.3 % with the same gun. Every other key is unchanged. His skill is still his team's tier
//! start (0.30), the bots' value, not a measured human one. His bolt moves off A193's match above (by the calibrated line about
//! 33-34 % against the humans' 30.8 %). The hunter keeps the four old keys (`standin_hunter::hunter_tuning_with`).
//!
//! [FT1] The bots' rule of breaking the sight of a man who outranges them by what he did (`reflex::OutrangedFact`, always
//! on, no key) does not reach the stand-in while his long gun is in hand: a bolt or a marksman rifle is a sniper's weapon
//! (`WeaponKind::of_class`), which is never outranged, so he holds his spot and fires as before. With his pistol out (his
//! long gun dry) he is a short weapon, outranged by the fact as the bots are, as he was by a sniper's kind before.
//!
//! [A318] His movement model is pinned the same way (`camper_human_kin.json`, a whole `kin` section, with its own key test): his
//! brain reckons his own body like a bot's, so with the build's `kin` defaults a bot switch put to an A/B moved the human as well
//! (#1450's default `client_step = client` made him reckon by the client's walk tick, and two harm runs met two different
//! humans). The file is the kin of the build it was written in, with `client_step = grid` (body physics S6a removed that switch,
//! `forecast_step`, `reckoning_body = lattice` and the `client` edge: he reckons by the client's body now, as the bots).
//!
//! [A318] And his grid (`camper_human_grid.json`, a whole `grid` section, with its key test): his route rules read it, so a grid
//! READ switch in an A/B leaves his routes alone. The graph he plans on is the match's one world, built by the arm's grid: a
//! grid BUILD switch still moves it (a world of his own read team state built on the arm's: TASKS A346). The file is the grid of
//! the build it was written in.

use super::*;
use crate::v026g::bots::kin::Kinematics;
use crate::v026g::bots::tuning::{AimTuning, GridTuning};

/// The camper's `aim` section, as written.
const HUMAN_AIM: &str = include_str!("camper_human_aim.json");

/// The aim of the stand-in camper: [`HUMAN_AIM`].
pub(crate) fn human_aim() -> AimTuning {
    serde_json::from_str(HUMAN_AIM).expect("camper_human_aim.json is a whole aim section")
}

/// The camper's `kin` section, as written.
const HUMAN_KIN: &str = include_str!("camper_human_kin.json");

/// The movement model of the stand-in camper: [`HUMAN_KIN`].
pub(crate) fn human_kin() -> Kinematics {
    serde_json::from_str(HUMAN_KIN).expect("camper_human_kin.json is a whole kin section")
}

/// The camper's `grid` section, as written.
const HUMAN_GRID: &str = include_str!("camper_human_grid.json");

/// The grid of the stand-in camper: [`HUMAN_GRID`].
pub(crate) fn human_grid() -> GridTuning {
    serde_json::from_str(HUMAN_GRID).expect("camper_human_grid.json is a whole grid section")
}

/// The tuning the stand-in camper plays by: the build's defaults, with [`human_aim`] as his aim, [`human_kin`] as his
/// movement model and [`human_grid`] as his grid.
pub(crate) fn human_tuning() -> Tuning {
    Tuning { aim: human_aim(), kin: human_kin(), grid: human_grid(), ..Tuning::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every path of an object's keys down to its leaves, `/`-joined.
    fn key_paths(value: &serde_json::Value, prefix: &str, into: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, inner) in map {
                    key_paths(inner, &format!("{prefix}/{key}"), into);
                }
            }
            _ => into.push(prefix.to_string()),
        }
    }

    /// The paths of an object's `null` leaves, `/`-joined.
    fn null_paths(value: &serde_json::Value, prefix: &str, into: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, inner) in map {
                    null_paths(inner, &format!("{prefix}/{key}"), into);
                }
            }
            serde_json::Value::Null => into.push(prefix.to_string()),
            _ => {}
        }
    }

    #[test]
    fn the_camper_file_names_every_key_of_the_aim() {
        let mut default = Vec::new();
        key_paths(&serde_json::to_value(AimTuning::default()).expect("JSON"), "", &mut default);
        let mut pinned = Vec::new();
        key_paths(&serde_json::from_str(HUMAN_AIM).expect("JSON"), "", &mut pinned);
        default.sort();
        pinned.sort();
        // A `null` names a switch the camper has off whose default is on: it covers the default's keys below it.
        let mut off = Vec::new();
        null_paths(&serde_json::from_str(HUMAN_AIM).expect("JSON"), "", &mut off);
        let under_off = |key: &String| off.iter().any(|o| key.starts_with(&format!("{o}/")));
        let missing: Vec<_> = default.iter().filter(|key| !pinned.contains(key) && !under_off(key)).collect();
        let extra: Vec<_> = pinned
            .iter()
            .filter(|key| !default.contains(key) && !(off.contains(key) && default.iter().any(|d| d.starts_with(&format!("{key}/")))))
            .collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "tests/camper_human_aim.json: write the camper's value for {missing:?}, drop {extra:?}"
        );
    }

    #[test]
    fn the_camper_file_names_every_key_of_the_kin() {
        let mut default = Vec::new();
        key_paths(&serde_json::to_value(Kinematics::default()).expect("JSON"), "", &mut default);
        let mut pinned = Vec::new();
        key_paths(&serde_json::from_str(HUMAN_KIN).expect("JSON"), "", &mut pinned);
        default.sort();
        pinned.sort();
        let missing: Vec<_> = default.iter().filter(|key| !pinned.contains(key)).collect();
        let extra: Vec<_> = pinned.iter().filter(|key| !default.contains(key)).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "tests/camper_human_kin.json: write the camper's value for {missing:?}, drop {extra:?}"
        );
    }

    #[test]
    fn the_camper_file_names_every_key_of_the_grid() {
        let mut default = Vec::new();
        key_paths(&serde_json::to_value(GridTuning::default()).expect("JSON"), "", &mut default);
        let mut pinned = Vec::new();
        key_paths(&serde_json::from_str(HUMAN_GRID).expect("JSON"), "", &mut pinned);
        default.sort();
        pinned.sort();
        let mut off = Vec::new();
        null_paths(&serde_json::from_str(HUMAN_GRID).expect("JSON"), "", &mut off);
        let under_off = |key: &String| off.iter().any(|o| key.starts_with(&format!("{o}/")));
        let missing: Vec<_> = default.iter().filter(|key| !pinned.contains(key) && !under_off(key)).collect();
        let extra: Vec<_> = pinned
            .iter()
            .filter(|key| !default.contains(key) && !(off.contains(key) && default.iter().any(|d| d.starts_with(&format!("{key}/")))))
            .collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "tests/camper_human_grid.json: write the camper's value for {missing:?}, drop {extra:?}"
        );
    }

    /// An arm that flips a grid switch moves neither the camper's grid nor how his world is built.
    #[test]
    fn an_arm_grid_switch_leaves_the_campers_grid_alone() {
        let mut arm = Tuning::default();
        arm.grid.press_rest_centre = !arm.grid.press_rest_centre;
        let human = human_tuning();
        assert_eq!(human.grid, human_grid());
        assert_ne!(arm.grid, human.grid, "the arm's flip is a grid change");
        assert_eq!(human.grid_body(), Tuning { grid: human_grid(), ..Tuning::default() }.grid_body());
    }

    #[test]
    fn the_camper_plays_by_a_tuning_that_validates() {
        human_tuning().validate().expect("the camper's tuning is a valid one");
    }

    /// `AIM_DUMP=<file> cargo test dump_the_default_aim -- --ignored`: the file's text for the defaults of this build.
    #[test]
    #[ignore]
    fn dump_the_default_aim() {
        let path = std::env::var("AIM_DUMP").expect("AIM_DUMP=<file>");
        std::fs::write(path, serde_json::to_string_pretty(&AimTuning::default()).expect("JSON") + "\n").expect("written");
    }

    /// `GRID_DUMP=<file> cargo test dump_the_default_grid -- --ignored`: the grid file's text for the defaults of this build.
    #[test]
    #[ignore]
    fn dump_the_default_grid() {
        let path = std::env::var("GRID_DUMP").expect("GRID_DUMP=<file>");
        std::fs::write(path, serde_json::to_string_pretty(&GridTuning::default()).expect("JSON") + "\n").expect("written");
    }

    /// `KIN_DUMP=<file> cargo test dump_the_default_kin -- --ignored`: the kin file's text for the defaults of this build.
    #[test]
    #[ignore]
    fn dump_the_default_kin() {
        let path = std::env::var("KIN_DUMP").expect("KIN_DUMP=<file>");
        std::fs::write(path, serde_json::to_string_pretty(&Kinematics::default()).expect("JSON") + "\n").expect("written");
    }
}

