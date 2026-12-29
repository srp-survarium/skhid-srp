//! The HUD's frame beside the converted panels: the corner shades, the fps
//! line, the resync mark, the unit of the HUD at every size, what the
//! hide key does, and where every part hangs. The parts themselves are
//! compared by their own tests, over their own regions.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle, Start},
    Region,
    Step::{self, Advance, Call, Resize, Set},
    around, hud_area,
};
use skhid_ui::{Movie, Stage, Value, Viewport};
use std::time::Duration;

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1080)];

fn shown(path: &'static str, shown: bool) -> Step {
    Call(path, vec![shown.into()])
}

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&v| Value::Number(v)).collect()
}

fn stats(state: u32, fps: u32, latency: u32) -> Step {
    let mut args = numbers(&[state, fps, latency].map(f64::from));
    args.extend([false.into(), false.into()]);
    Call("root.set_game_stats", args)
}

fn texts() -> Step {
    let texts = [("st_pickup_item", "Підняти"), ("st_kits", "Kits")];
    let texts = texts.map(|(key, text)| (key.to_owned(), text.into()));
    Call(
        "root.set_localization_data",
        vec![Value::Object(texts.into())],
    )
}

/// The movie lays its parts out at its first frame, not before.
fn opened() -> Vec<Step> {
    vec![Advance(40)]
}

/// The boxes of the feed, the chat and the use prompt. Their art fills them
/// with a black next to nothing, also when they are empty.
fn never_empty(screen: (u32, u32)) -> Vec<Region> {
    vec![
        hud_area(screen, (End(-256.), 200.), (Start(120.), 300.)),
        hud_area(screen, (Middle(-275.), 550.), (End(-280.), 135.)),
        hud_area(screen, (Middle(-50.), 520.), (Middle(-50.), 100.)),
    ]
}

/// Everything the frame draws itself, with nothing else open.
fn alone() -> Vec<Step> {
    let mut steps = opened();
    steps.extend([
        stats(1, 60, 23),
        texts(),
        Call("root.reset", vec![]),
        Advance(40),
        stats(2, 143, 1204),
        stats(3, 7, 0),
        stats(3, 0, 88),
        stats(1, 0, 88),
        Call("root.show_tutorial_slide", vec![false.into(), 0.into()]),
        Call("root.damage_fill_names", vec![Value::List(vec![])]),
        Call("root.srp_hud_options", numbers(&[0., 0., 0., 0., 0.])),
        Call("root.set_local_player", vec!["Wolf".into()]),
        Call("root.interface_hidden", vec![]),
        // The whole mark and past its end, then one cut short by another.
        Call("root.show_warning_indicator", vec![]),
    ]);
    steps.extend((0..70).map(|_| Advance(40)));
    steps.push(Call("root.show_warning_indicator", vec![]));
    steps.extend((0..20).map(|_| Advance(40)));
    steps.push(Call("root.show_warning_indicator", vec![]));
    steps.extend((0..20).map(|_| Advance(40)));
    // Hidden, it plays on, and the numbers change unseen.
    steps.extend([
        shown("root.hide_interface", true),
        Call("root.interface_hidden", vec![]),
        Advance(40),
        stats(2, 58, 24),
        Advance(40),
        shown("root.hide_interface", true),
        shown("root.hide_interface", false),
        Advance(40),
        shown("root.hide_interface", true),
        // A match starts with the interface shown.
        Call("root.reset", vec![]),
        Call("root.interface_hidden", vec![]),
        Advance(40),
    ]);
    // Each size from the last, also while hidden and while the mark plays.
    steps.push(Call("root.show_warning_indicator", vec![]));
    for size in [
        (1024, 768),
        (1366, 768),
        (3440, 1440),
        (1280, 1024),
        (1997, 1080),
        (1999, 1080),
        (800, 600),
        (1920, 1080),
    ] {
        steps.extend([
            Resize(size.0, size.1),
            Advance(40),
            stats(1, size.0, size.1),
        ]);
    }
    steps.extend([
        shown("root.hide_interface", true),
        Resize(2560, 1080),
        Advance(40),
        shown("root.hide_interface", false),
        Advance(40),
        Resize(1280, 720),
        Resize(1280, 720),
        Advance(40),
    ]);
    steps
}

#[test]
fn the_frame_alone_is_the_movies() {
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &SIZES,
        |screen| around(screen, &never_empty(screen)),
        compare::silent,
        alone,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, SIZES.len() * alone().len());
}

/// All but what the player can open: the Tab list, the kits, the chat.
fn beside_open_parts(screen: (u32, u32)) -> Vec<Region> {
    let mut parts = never_empty(screen);
    parts.extend([
        hud_area(screen, (Middle(-680.), 1360.), (Middle(-450.), 800.)),
        hud_area(screen, (Middle(-420.), 840.), (End(-400.), 400.)),
    ]);
    around(screen, &parts)
}

/// What the player opens, under the hide key and across a match's start.
fn opened_parts() -> Vec<Step> {
    let mut steps = opened();
    steps.extend([
        texts(),
        stats(1, 60, 23),
        Set("root.player_list.players.team1.text", "Ours".into()),
        Set("root.player_list.players.team2.text", "Theirs".into()),
        Set(
            "root.player_list.players.team2.textColor",
            Value::Number(16_711_680.),
        ),
    ]);
    for part in [
        "root.show_player_list",
        "root.show_profiles_selector",
        "root.focus_chat",
    ] {
        steps.extend([
            shown(part, true),
            Advance(40),
            shown("root.hide_interface", true),
            Advance(40),
            shown(part, false),
            shown(part, true),
            Call("root.interface_hidden", vec![]),
            shown("root.hide_interface", false),
            Advance(40),
            Call("root.reset", vec![]),
            Advance(40),
            shown(part, false),
        ]);
    }
    steps
}

#[test]
fn the_frame_stays_the_same_beside_open_parts() {
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &SIZES,
        beside_open_parts,
        compare::silent,
        opened_parts,
    );
    assert_eq!(outcome.frames, SIZES.len() * opened_parts().len());
}

/// Where a slot's box is held: its near edge, middle or far edge.
#[derive(Clone, Copy, Debug)]
enum Held {
    Near,
    Middle,
    Far,
}

impl Held {
    fn of(self, at: f64, size: f64) -> f64 {
        match self {
            Self::Near => at,
            Self::Middle => at + size / 2.,
            Self::Far => at + size,
        }
    }
}

/// The frame's places read off the live movie, not off a picture: the
/// parts that are not written yet have a place already, and their writers
/// rely on it. A slot without its part has an empty box there. The corner
/// map hangs by its round frame and draws further: `hud_map.rs` has it.
#[test]
fn every_part_hangs_where_the_movie_hung_it() {
    use Held::{Far, Middle, Near};
    let parts = [
        ("interface.shades", "hud_overlay", Near, Near),
        ("interface.quick_slots", "quick_slots", Middle, Far),
        ("interface.player", "playerInfo", Far, Far),
        ("interface.tasks", "questList", Far, Near),
        ("interface.task_texts", "questTaskList", Far, Near),
        ("interface.chat", "chat", Middle, Far),
        ("interface.feed", "combatLog", Far, Near),
        ("interface.speakers", "voiceSpeakers", Far, Middle),
        ("interface.crosshair", "crosshair", Near, Near),
        ("interface.warning", "connectionInfo", Middle, Near),
        ("interface.prompt", "contextInfo", Middle, Middle),
        ("interface.tab_list", "player_list", Middle, Middle),
        ("interface.kits", "_profilePanel", Near, Near),
        ("over.status", "gameInfo", Near, Near),
    ];
    let bytes = &support::live_movies(&[Movie::Hud])[&Movie::Hud];
    let size = |(w, h)| Viewport::new(w, h).unwrap();
    let mut panels = Stage::open(Movie::Hud, bytes, size(SIZES[0]), Silent).unwrap();
    let mut screen = Stage::open_in_work(Movie::Hud, bytes, size(SIZES[0]), Silent).unwrap();
    // The movie's layout begins with its first frame.
    panels.advance(Duration::from_millis(40)).unwrap();
    for screen_size in SIZES.into_iter().chain([(1024, 768), (3440, 1440)]) {
        panels.resize(size(screen_size)).unwrap();
        screen.resize(size(screen_size)).unwrap();
        for (slot, part, across, down) in parts {
            let mut read = |field: &str| match panels.get(&format!("root.{part}.{field}")) {
                Ok(Value::Number(n)) => n,
                other => panic!("{part}.{field}: {other:?}"),
            };
            let old = (
                across.of(read("x"), read("width")),
                down.of(read("y"), read("height")),
            );
            let node = screen.node(slot).unwrap();
            let new = (across.of(node.x, node.width), down.of(node.y, node.height));
            eprintln!("{screen_size:?} {slot} {old:?} {new:?}");
            // Both round to a twentieth of a unit, and halves of them.
            assert!(
                (old.0 - new.0).abs() <= 0.1 && (old.1 - new.1).abs() <= 0.1,
                "{slot} at {screen_size:?}: {new:?}, the movie {old:?}"
            );
        }
    }
}

/// Which slot shows, against where the movie had put the part: in its
/// root, which hides as a whole, or over it. `true` for a part that the
/// player's asking shows by itself.
const SHOWN: [(&str, &str, bool); 21] = [
    ("interface.hit_marks", "hitmarkContainer", false),
    ("interface.shades", "hud_overlay", false),
    ("interface.map", "minimap", false),
    ("interface.quick_slots", "quick_slots", false),
    ("interface.player", "playerInfo", false),
    ("interface.tasks", "questList", false),
    ("interface.task_texts", "questTaskList", true),
    ("interface.chat", "chat", false),
    ("interface.feed", "combatLog", false),
    // Of the bar a forced interface keeps the match's time.
    (
        "interface.match_bar",
        "progress_indicator.match_time_2_tdm",
        false,
    ),
    ("interface.rows", "huntRow", false),
    ("interface.speakers", "voiceSpeakers", false),
    ("interface.countdown", "pregameInfo", false),
    ("interface.mode_notice", "_modeNotice", false),
    ("interface.crosshair", "crosshair", false),
    ("interface.warning", "connectionInfo", false),
    ("interface.announcement", "contextInfo3", false),
    ("interface.prompt", "contextInfo", false),
    ("interface.tab_list", "player_list", true),
    ("interface.kits", "_profilePanel", true),
    ("over.status", "gameInfo", false),
];

/// Every state of the player's asking, under each of these holds.
fn what_shows(holds: &[&[(&str, &[bool])]]) {
    let bytes = &support::live_movies(&[Movie::Hud])[&Movie::Hud];
    let size = Viewport::new(1920, 1080).unwrap();
    let mut panels = Stage::open(Movie::Hud, bytes, size, Silent).unwrap();
    let mut screen = Stage::open_in_work(Movie::Hud, bytes, size, Silent).unwrap();
    let tell = |stage: &mut Stage, call: &str, flags: &[bool]| {
        let args = flags.iter().map(|&flag| flag.into()).collect();
        stage.invoke(&format!("root.{call}"), args).unwrap();
    };
    panels
        .invoke("root.set_game_type", vec![4u32.into()])
        .unwrap();
    tell(&mut panels, "show_quests_progress", &[true]);
    for hold in holds {
        for asked in 0..8u8 {
            for stage in [&mut panels, &mut screen] {
                for (call, flags) in *hold {
                    tell(stage, call, flags);
                }
                tell(stage, "show_player_list", &[asked & 1 != 0]);
                tell(stage, "show_profiles_selector", &[asked & 2 != 0]);
                tell(stage, "focus_chat", &[asked & 4 != 0]);
            }
            let root = panels.get("root.visible").unwrap();
            for (slot, part, itself) in SHOWN {
                let mut read = |field: &str| panels.get(&format!("root.{part}.{field}")).unwrap();
                let over = read("parent.name") != "root1".into()
                    && read("parent.parent.name") == "stage".into();
                let old =
                    (over || root == true.into()) && (!itself || read("visible") == true.into());
                let new = screen.node(slot).unwrap().visible;
                assert_eq!(new, old, "{slot} with {hold:?}, asked {asked:03b}");
            }
        }
    }
}

#[test]
fn the_player_sees_the_parts_the_movie_showed() {
    what_shows(&[
        &[("hide_interface", &[false])],
        &[("hide_interface", &[true])],
        &[("reset", &[])],
    ]);
}

#[test]
#[ignore = "force_interface_hidden is the modes' call: run this once modes::Message is in hud/message.rs"]
fn a_forced_interface_shows_the_parts_the_movie_kept() {
    what_shows(&[
        &[("force_interface_hidden", &[true])],
        &[
            ("force_interface_hidden", &[true, true]),
            ("hide_interface", &[false]),
        ],
        &[("reset", &[])],
        &[
            ("hide_interface", &[true]),
            ("force_interface_hidden", &[false]),
        ],
    ]);
}

struct Silent;

impl skhid_ui::Callbacks for Silent {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

/// Where the frame draws at the edges, without the middle of the top: a
/// forced interface shows the match's time there with the Tab list.
fn corners(screen: (u32, u32)) -> Vec<Region> {
    vec![
        hud_area(screen, (Start(0.), 480.), (Start(0.), 60.)),
        hud_area(screen, (End(-400.), 400.), (Start(0.), 60.)),
        hud_area(screen, (Start(0.), 60.), (End(-300.), 300.)),
    ]
}

/// A mode takes the interface from the key and hands it back.
fn forced() -> Vec<Step> {
    let force = |forced: &[bool]| {
        Call(
            "root.force_interface_hidden",
            forced.iter().map(|&flag| flag.into()).collect(),
        )
    };
    let mut steps = opened();
    steps.extend([texts(), stats(1, 60, 23), Advance(40)]);
    for mode in [&[true][..], &[true, true]] {
        steps.extend([
            shown("root.hide_interface", true),
            force(mode),
            Call("root.interface_hidden", vec![]),
            shown("root.hide_interface", false),
            Call("root.interface_hidden", vec![]),
            Advance(40),
        ]);
        for part in ["root.show_player_list", "root.show_profiles_selector"] {
            steps.extend([shown(part, true), Advance(40)]);
        }
        steps.extend([
            // The next match does not know its mode yet.
            Call("root.reset", vec![]),
            Call("root.interface_hidden", vec![]),
            Advance(40),
            force(&[false]),
            Call("root.interface_hidden", vec![]),
            Advance(40),
            // A plain match is told too, which undoes the key.
            shown("root.hide_interface", true),
            force(&[false]),
            Call("root.interface_hidden", vec![]),
            Advance(40),
        ]);
    }
    steps
}

#[test]
#[ignore = "force_interface_hidden is the modes' call: run this once modes::Message is in hud/message.rs"]
fn a_mode_takes_the_interface_and_hands_it_back() {
    let outcome = compare::against_panels_in(Movie::Hud, &SIZES, corners, compare::silent, forced);
    assert_eq!(outcome.frames, SIZES.len() * forced().len());
}
