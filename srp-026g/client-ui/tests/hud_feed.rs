//! The HUD's kill feed, use prompt, warning and performance readout beside
//! the converted panels: every message of the four once, over the room they
//! can take. The full comparison is owed (HC10 in
//! `docs/notes/native-ui/hud-core.md`).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle, Start},
    Region,
    Step::{self, Advance, Call, Resize},
    hud_area,
};
use skhid_ui::{Movie, Value};

fn regions(screen: (u32, u32)) -> Vec<Region> {
    vec![
        // The feed.
        hud_area(screen, (End(-640.), 640.), (Start(100.), 340.)),
        // The prompt.
        hud_area(screen, (Middle(-240.), 720.), (Middle(-70.), 140.)),
        // The warning.
        hud_area(screen, (Middle(-480.), 960.), (Start(130.), 130.)),
        // The readout under the fps line, in pixels of the screen.
        [0, 0, 480, 320],
    ]
}

fn call<const N: usize>(path: &'static str, args: [Value; N]) -> Step {
    Call(path, args.into())
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

/// The feed's news as the game sends it: 1 a kill, 2 a suicide, 3 a battery
/// found. A side is 0 an ally's, 1 an enemy's, 2 the own.
fn news(action: u32, weapon: u32, cause: u32, marks: [u32; 3]) -> Step {
    let mut fields = vec![
        ("action_id", action.into()),
        ("who_name", "Hunter".into()),
        ("who_team", 2u32.into()),
        ("victim_name", "[SKH] Кіт Баюн".into()),
        ("victim_team", 1u32.into()),
        ("object_icon", weapon.into()),
        ("extra_icon", cause.into()),
        ("mastery_icon", 0u32.into()),
    ];
    if action <= 2 {
        let names = ["penetration_icon", "ricochet_icon", "pain_icon"];
        fields.extend(names.into_iter().zip(marks.map(Value::from)));
    }
    call("root.add_log_message", [object(&fields)])
}

fn lost(text: &str) -> Step {
    call("root.set_warning_message", [text.into(), 1000u32.into()])
}

fn smoke() -> Vec<Step> {
    let flag = |path, on: bool| call(path, [on.into()]);
    let texts = object(&[
        ("st_weapon_pick_up", "[E] Підняти %1$s".into()),
        (
            "st_srp_hud_perf_frame",
            "%1$s FPS, %2$s ms, worst %3$s ms".into(),
        ),
        ("st_srp_hud_perf_limit_gpu", "Відеокарта".into()),
    ]);
    vec![
        // The movie lays its parts out at its first frame.
        Advance(37),
        call("root.reset", []),
        call("root.set_localization_data", [texts]),
        call(
            "root.set_minimap_props",
            [object(&[("map", "level_01".into())])],
        ),
        // A weapon of the art, one with a bitmap, the Sponge.
        news(1, 9, 1, [1, 1, 1]),
        news(1, 53, 0, [0; 3]),
        news(1, 17, 0, [0, 0, 1]),
        news(2, 11, 3, [0, 0, 1]),
        news(3, 0, 0, [0; 3]),
        Advance(37),
        call(
            "root.set_context",
            ["Progress: 40%".into(), 40u32.into(), 500u32.into()],
        ),
        call(
            "root.show_artefact_offer",
            ["st_weapon_pick_up".into(), "АКС-74".into()],
        ),
        // An offer waits under the kits and while a line is typed.
        flag("root.show_profiles_selector", true),
        flag("root.show_profiles_selector", false),
        flag("root.focus_chat", true),
        flag("root.focus_chat", false),
        call("root.show_artefact_offer", ["".into()]),
        lost("Connection lost"),
        Advance(37),
        Advance(37),
        Call(
            "root.srp_perf_readout",
            [143u32, 70, 85, 48, 63, 31, 40, 3, 2970, 4096]
                .map(Value::from)
                .into(),
        ),
        Resize(1280, 720),
        Advance(37),
        Resize(1920, 1080),
        lost("Зв'язок втрачено"),
        Advance(37),
        Advance(37),
        call("root.srp_perf_readout", []),
        call("root.reset", []),
        Advance(37),
    ]
}

#[test]
fn the_four_parts_answer_every_message_as_the_movies() {
    let sizes = [(1920, 1080)];
    let outcome = compare::against_panels_in(Movie::Hud, &sizes, regions, compare::silent, smoke);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, smoke().len());
}
