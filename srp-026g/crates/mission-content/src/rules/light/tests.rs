use crate::compile::tests::{compiled, texts};
use crate::rules::tests::{broken_with, warned_in_barn};

const LIGHTS: &str = "format 1
light moonlit {
    moon height=35 turn=141 red=0.045 green=0.065 blue=0.11 strength=2 size=1 disc=1 sky=0.8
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
fn one_mans_own_night_vision_is_not_the_squads() {
    let rule = "    on entered {\n        night-vision on who=porter put-on=#true\n        light dark fade=45\n    }";
    let told_dark = told(BEGINS_MOONLIT, rule, LIGHTS);
    assert!(told_dark.iter().any(|slip| slip.contains("'dark' is darker than moonlight")), "{told_dark:?}");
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

#[test]
fn a_fade_to_a_moon_that_stands_elsewhere_is_warned_of() {
    let lights = format!(
        "{LIGHTS}light predawn base=dark {{\n    moon height=0 turn=180\n}}\nlight dawn base=predawn {{\n    stars bright=0\n}}\n"
    );
    let warned = |steps: &str| {
        let barn = format!("format 1\nstage barn {{\n    on entered {{\n{steps}\n    }}\n}}\n");
        let mut all = warned_in_barn(BEGINS_MOONLIT, &barn, &[("shared/lights.kdl", &lights)]);
        all.retain(|warning| warning.contains("moon stands elsewhere"));
        all
    };
    // Straight from the night: the moon would jump at the fade's first frame.
    let slips = warned("light dawn fade=90");
    assert!(slips.len() == 1 && slips[0].contains("'dawn' is faded to"), "{slips:?}");
    assert!(slips[0].contains("barn.kdl:4:"), "{slips:?}");
    // The new place first, at once, then the fade between two skies with one place.
    assert_eq!(warned("light predawn fade=0\nlight dawn fade=9"), [""; 0]);
    // The same place may be faded to.
    assert_eq!(warned("light dark fade=45"), [""; 0]);
}

/// The faults of a mission beside these lights: a light's own fault is told as the files are read for compiling.
fn compiled_beside(lights: &str) -> Vec<String> {
    let mut texts = texts();
    texts.insert("shared/lights.kdl".to_owned(), lights.to_owned());
    compiled(&texts).err().unwrap_or_default()
}

#[test]
fn a_light_that_lacks_a_value_is_told_which_to_write_where() {
    let slips = compiled_beside(&LIGHTS.replacen(" sky=0.8", "", 1));
    let told = "the light 'moonlit' has no 'sky=': write it on its 'moon' line";
    assert!(slips.iter().any(|slip| slip.contains("lights.kdl:2:") && slip.contains(told)), "{slips:?}");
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

/// The Courier's night: its camp is the last light a player finds his way in, its dark the first he needs night vision
/// for. Between the two the level of moonlight has little room, so each is held a step to its own side of it.
const COURIER: &str = "format 1
light moonlit {
    moon height=35 turn=141 red=0.144 green=0.2 blue=0.342 strength=0.05 size=0 disc=0 sky=0
    stars bright=0
    clouds red=0.030 green=0.036 blue=0.052 moonlight=0.03 skylight=0.08
    around probes=0.030 shine=0.0165 indoors=0.165
    fog red=0.0042 green=0.0046 blue=0.0071 density=0.85 near=35 far=520
    look blueshift=14 bloom=0.2 god-rays=0
    air fine=0.35 fine-around=0.18 coarse=1 coarse-around=6
}
light camp base=moonlit {
    moon red=0.05 green=0.074 blue=0.134
    around indoors=0.12 shine=0.014
}
light dark base=moonlit {
    moon red=0 green=0 blue=0 strength=0.03
    around indoors=0.11 shine=0.0085
}
";

#[test]
fn the_couriers_camp_is_moonlight_and_its_dark_is_not() {
    let to = |light: &str, lights: &str| told(BEGINS_MOONLIT, &format!("    on entered {{\n        light {light} fade=45\n    }}"), lights);
    // A tenth less of the camp's moon still counts as moonlight, a thousandth more around in the dark still does not.
    let weaker = COURIER.replace("red=0.05 green=0.074 blue=0.134", "red=0.045 green=0.067 blue=0.121");
    let brighter = COURIER.replace("    around indoors=0.11 shine=0.0085", "    around probes=0.031 indoors=0.11 shine=0.0085");
    for lights in [COURIER, &weaker, &brighter] {
        assert_eq!(to("camp", lights), [""; 0]);
        let dark = to("dark", lights);
        assert!(dark.len() == 1 && dark[0].contains("'dark' is darker than moonlight"), "{dark:?}");
    }
}
