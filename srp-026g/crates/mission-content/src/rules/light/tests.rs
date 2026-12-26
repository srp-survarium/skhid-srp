use crate::compile::tests::{compiled, texts};
use crate::rules::tests::broken_with;

const LIGHTS: &str = "format 1
light moonlit {
    moon height=35 turn=141 red=0.045 green=0.065 blue=0.11 strength=2 size=1 disc=1
    stars bright=0.85
    clouds red=0.16 green=0.19 blue=0.25 moonlight=0.35 skylight=0.25
    around probes=0.22 shine=0.14 indoors=0.12
    fog red=0.025 green=0.038 blue=0.065 density=0.85 near=35 far=520
    look blueshift=55 bloom=0.2 god-rays=0
    air fine=0.35 fine-around=0.18 coarse=1 coarse-around=6
}
light dark base=moonlit {
    moon red=0 green=0 blue=0 disc=0
    around probes=0.03 shine=0.02 indoors=0.02
}
";

fn told(head: &str, rule: &str, lights: &str) -> Vec<String> {
    broken_with(head, rule, &[("shared/lights.kdl", lights)])
}

const BEGINS_MOONLIT: &str = "    light moonlit\n";

#[test]
fn a_mission_that_begins_by_moonlight_may_turn_to_it_again() {
    let rule = "    on entered {\n        light moonlit fade=3\n    }";
    assert_eq!(told(BEGINS_MOONLIT, rule, LIGHTS), [""; 0]);
}

#[test]
fn a_darkness_before_night_vision_is_told() {
    let rule = "    on entered {\n        light dark fade=45\n    }";
    let told_dark = told(BEGINS_MOONLIT, rule, LIGHTS);
    assert_eq!(told_dark.len(), 1, "{told_dark:?}");
    assert!(told_dark[0].contains("'dark' is darker than moonlight"), "{told_dark:?}");
    let begins = told("    light dark\n", "", LIGHTS);
    assert!(begins.iter().any(|slip| slip.contains("begins with the light 'dark'")), "{begins:?}");
}

#[test]
fn a_change_of_a_sky_that_nothing_began_is_told() {
    let rule = "    on entered {\n        light moonlit\n    }";
    let slips = told("", rule, LIGHTS);
    assert!(slips.len() == 1 && slips[0].contains("names no light it begins with"), "{slips:?}");
}

#[test]
fn a_light_sets_every_value_by_itself_or_by_its_base() {
    let lights = format!("{LIGHTS}light half base=dark {{\n    stars bright=1\n}}\n");
    assert_eq!(told(BEGINS_MOONLIT, "", &lights), [""; 0]);
}

/// The faults of a mission beside these lights: a light's own fault is told as the files are read for compiling.
fn compiled_beside(lights: &str) -> Vec<String> {
    let mut texts = texts();
    texts.insert("shared/lights.kdl".to_owned(), lights.to_owned());
    compiled(&texts).err().unwrap_or_default()
}

#[test]
fn a_light_under_the_pictures_floors_is_told() {
    assert_eq!(compiled_beside(LIGHTS), [""; 0]);
    let flat = format!("{LIGHTS}light flat base=dark {{\n    around probes=0.02 shine=0.01\n}}\n");
    let slips = compiled_beside(&flat);
    assert!(slips.len() == 1 && slips[0].contains("'flat' has around-probes under 0.03"), "{slips:?}");
    let glossy = format!("{LIGHTS}light glossy base=dark {{\n    around shine=0.025\n}}\n");
    let slips = compiled_beside(&glossy);
    assert!(slips.len() == 1 && slips[0].contains("'glossy' has by night around-shine"), "{slips:?}");
}
