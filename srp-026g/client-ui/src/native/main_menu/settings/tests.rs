//! The settings played against a small copy of the game: its two values a
//! row, its table of presets, user.cfg, and the replies of each call as the
//! executable and our patches send them, through `Message::parse`.
use super::super::{
    call::Set,
    keys::{self, Action},
    message::Message,
    stock,
};
use super::*;
use crate::Value as Raw;
use std::collections::{BTreeMap, VecDeque};

/// When the game's replies to a call reach the menu.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// Before the call returns, as today.
    Inside,
    /// Before the call returns, and each of them twice.
    Twice,
    /// After every call that was to be made has been made.
    Late,
}

const WAYS: [Way; 3] = [Way::Inside, Way::Twice, Way::Late];

const CUSTOM: u32 = 5;
const QUALITY: std::ops::RangeInclusive<u32> = 9..=19;

type Reply = (&'static str, Vec<Raw>);

struct Game {
    saved: BTreeMap<(u32, u32), Raw>,
    waiting: BTreeMap<(u32, u32), Raw>,
    /// user.cfg, and what of it this process runs.
    file: BTreeMap<&'static str, String>,
    running: BTreeMap<&'static str, String>,
    devices: Vec<(&'static str, &'static str)>,
    device_in_use: String,
    hdr: bool,
    calls: Vec<String>,
}

/// The choices of a list row: what the game sends without our patches'
/// texts, which the menu does not look at.
fn choices((tab, id): (u32, u32), monitor: u32) -> Vec<Raw> {
    if (tab, id) == (2, 1) {
        return resolutions(monitor);
    }
    let count = match (tab, id) {
        (0, 6) => 0,
        (0, 9 | 13) => 3,
        (2, 0 | 5 | 10 | 13) => 2,
        (2, 9 | 12 | 14 | 17 | 19) => 3,
        (2, 11 | 15 | 16 | 18) => 4,
        (2, 4) => 5,
        (2, 8) => 6,
        _ => unreachable!("{tab} {id}"),
    };
    (0..count).map(|i| format!("Choice {i}").into()).collect()
}

fn resolutions(monitor: u32) -> Vec<Raw> {
    let all = ["1280x720", "1920x1080", "2560x1440", "3840x2160"];
    let count = if monitor == 0 { 4 } else { 2 };
    all[..count].iter().map(|&text| text.into()).collect()
}

/// The game's table: a preset's value of a quality row.
fn of_preset(preset: u32, id: u32) -> u32 {
    preset.min(choices((2, id), 0).len() as u32 - 1)
}

fn numbers(values: &[u32]) -> Vec<Raw> {
    values.iter().map(|&n| n.into()).collect()
}

fn texts(values: &[&str]) -> Vec<Raw> {
    values.iter().map(|&text| text.into()).collect()
}

fn object(fields: Vec<(&str, Raw)>) -> Raw {
    let fields = fields.into_iter();
    Raw::Object(
        fields
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn ids() -> impl Iterator<Item = ((u32, u32), stock::Row)> {
    Tab::ALL.iter().flat_map(|tab| {
        let rows = tab.rows().iter().enumerate();
        rows.map(|(id, &row)| ((tab.number(), id as u32), row))
    })
}

impl Game {
    fn new() -> Self {
        let saved: BTreeMap<_, Raw> = ids()
            .map(|(at, row)| {
                let value = match row {
                    stock::Row::Check(_) => false.into(),
                    stock::Row::List(_) if at.0 == 2 && QUALITY.contains(&at.1) => {
                        of_preset(2, at.1).into()
                    }
                    stock::Row::List(List::Preset) => 2u32.into(),
                    stock::Row::List(List::Resolution) => 3u32.into(),
                    stock::Row::List(_) => 0u32.into(),
                    stock::Row::Slider(_) => 1u32.into(),
                };
                (at, value)
            })
            .collect();
        let file = BTreeMap::from(
            [
                ("srp_mouse_vertical_locked", "1"),
                ("srp_mouse_vertical", "100"),
                ("srp_dxvk_dedicated_gpu", "1"),
                ("srp_language", "english"),
                ("srp_microphone", ""),
                ("uro_fov", "75"),
                ("srp_weapon_fov", "65"),
                ("srp_weapon_fov_aimed", "325"),
                ("srp_weapon_fov_scope", "3250"),
                ("srp_mouse_aim", "100"),
                ("srp_mouse_scope", "100"),
                ("srp_mouse_accel_limit", "200"),
                ("srp_hold_time", "60"),
            ]
            .map(|(name, value)| (name, value.to_owned())),
        );
        Self {
            waiting: saved.clone(),
            saved,
            running: file.clone(),
            file,
            devices: vec![("{a}", "Desk"), ("{b}", "Headset")],
            device_in_use: String::new(),
            hdr: true,
            calls: vec![],
        }
    }

    fn row(&self, at: (u32, u32), row: stock::Row, setter: u32) -> Raw {
        let mut fields = vec![
            ("label", format!("Row {} {}", at.0, at.1).into()),
            ("setter", setter.into()),
        ];
        match row {
            stock::Row::Check(_) => {}
            stock::Row::List(_) => fields.push(("dataProvider", Raw::List(choices(at, 0)))),
            stock::Row::Slider(row) => {
                let (least, step) = match row {
                    Slider::Sensitivity => (0.01, 0.05),
                    Slider::Gamma => (0.5, 0.01),
                    _ => (0., 1.),
                };
                let range = object(vec![
                    ("snapInterval", f64::from(step as f32).into()),
                    ("minimum", f64::from(least as f32).into()),
                    ("maximum", 100u32.into()),
                ]);
                fields.push(("dataProvider", range));
            }
        }
        object(fields)
    }

    /// What the game sends once the movie is loaded, after the captions.
    fn load(&self) -> Vec<Reply> {
        let all: Vec<_> = ids().zip(0u32..).collect();
        let on = |tab: u32| all.iter().filter(move |((at, _), _)| at.0 == tab);
        let rows = (0..4u32).map(|tab| {
            let rows = on(tab).map(|&((at, row), setter)| self.row(at, row, setter));
            ("set_settings", vec![tab.into(), Raw::List(rows.collect())])
        });
        rows.chain((0..4u32).map(|tab| self.values(tab))).collect()
    }

    fn values(&self, tab: u32) -> Reply {
        let rows = self.saved.iter().filter(|(at, _)| at.0 == tab);
        let rows =
            rows.map(|(at, value)| object(vec![("id", at.1.into()), ("value", value.clone())]));
        let args = vec![tab.into(), Raw::List(rows.collect()), true.into()];
        ("set_values", args)
    }

    fn at(&self, at: (u32, u32)) -> u32 {
        match self.waiting[&at] {
            Raw::Number(n) => n as u32,
            _ => panic!("{at:?} is no list"),
        }
    }

    fn set(&mut self, function: u32, value: &Raw) -> (Raw, Vec<Reply>) {
        let ((at, _), _) = ids().zip(0u32..).find(|(_, n)| *n == function).unwrap();
        // A number is a 32-bit float to the game.
        let value = match value {
            Raw::Number(n) => f64::from(*n as f32).into(),
            other => other.clone(),
        };
        self.waiting.insert(at, value.clone());
        let mut replies = vec![];
        match at {
            (2, 0) => {
                let list = Raw::List(resolutions(self.at((2, 0))));
                replies.push(("set_data_provider", vec![2u32.into(), 1u32.into(), list]));
                replies.push(("set_value", numbers(&[2, 1, 1, 0])));
            }
            (2, 8) if self.at(at) != CUSTOM => {
                let preset = self.at(at);
                for id in QUALITY {
                    let value = of_preset(preset, id);
                    replies.push(("set_value", numbers(&[2, id, value, 0])));
                }
            }
            (2, id) if QUALITY.contains(&id) => {
                let preset = self.at((2, 8));
                if preset != CUSTOM && of_preset(preset, id) != self.at(at) {
                    replies.push(("set_value", numbers(&[2, 8, CUSTOM, 0])));
                }
            }
            _ => {}
        }
        (value, replies)
    }

    fn accept(&mut self, tab: u32) -> Vec<Reply> {
        let waiting = self.waiting.clone();
        self.saved
            .extend(waiting.into_iter().filter(|(at, _)| at.0 == tab));
        vec![self.values(tab)]
    }

    fn cancel(&mut self, tab: u32) -> Vec<Reply> {
        let saved = self.saved.iter().filter(|(at, _)| at.0 == tab);
        let saved: Vec<_> = saved.map(|(at, value)| (*at, value.clone())).collect();
        let mut replies = vec![];
        for (at, value) in saved {
            self.waiting.insert(at, value.clone());
            if at == (2, 0) {
                let list = Raw::List(resolutions(self.at(at)));
                replies.push(("set_data_provider", vec![2u32.into(), 1u32.into(), list]));
            }
            replies.push((
                "set_value",
                vec![at.0.into(), at.1.into(), value, 1u32.into()],
            ));
        }
        replies
    }

    fn answer(&self, name: &'static str) -> Reply {
        let kept = |map: &BTreeMap<&str, String>| map.get(name).cloned().unwrap_or("0".into());
        let (saved, running) = (kept(&self.file), kept(&self.running));
        let list = |label: &str, choices: &[&str]| {
            let head = [name, label, saved.as_str(), running.as_str()];
            ("srp_check_option", texts(&[&head[..], choices].concat()))
        };
        let slider = |rest: &[&str]| {
            let head = [name, "Slider", saved.as_str()];
            ("srp_slider_option", texts(&[&head[..], rest].concat()))
        };
        match name {
            "srp_dxvk_frame_limit" => list("Limit", &["Off", "60", "120", "144", "165", "240"]),
            "srp_render_scale" => list("Scale", &["100%", "125%", "150%", "85%", "67%"]),
            "srp_dxvk_overlay" => list("Overlay", &["Off", "FPS", "Times", "Full"]),
            "srp_tone_mapping" => list("Tone", &["Classic", "Filmic"]),
            "srp_occlusion" => list("Culling", &["Accurate", "Fast"]),
            "srp_hide_hit_markers" => list("", &["All", "Kill", "Hidden"]),
            "srp_hdr_output" if !self.hdr => ("srp_check_option", texts(&[name, "", "0", "0"])),
            "srp_hdr_output" => list("HDR", &["Off", "100", "200", "300"]),
            "srp_dxvk"
            | "srp_dxvk_low_latency"
            | "srp_dxvk_tear_free"
            | "srp_dxvk_dedicated_gpu"
            | "srp_borderless"
            | "srp_specular_aa"
            | "srp_wide_bloom"
            | "srp_smooth_reflections" => list("Switch", &[]),
            "uro_fov" => slider(&["50", "100"]),
            "srp_weapon_fov" => slider(&["40", "100", "1"]),
            "srp_weapon_fov_aimed" => slider(&["200", "650", "10"]),
            "srp_weapon_fov_scope" => slider(&["1625", "3250", "100"]),
            "srp_sight_distance" => slider(&["-20", "50", "1"]),
            "srp_mouse_vertical" => slider(&[]),
            "srp_mouse_aim" | "srp_mouse_scope" => slider(&["10", "400", "100"]),
            "srp_mouse_accel" => slider(&["0", "20", "0", "+ faster"]),
            "srp_mouse_accel_start" => slider(&["0", "2000", "0"]),
            "srp_mouse_accel_limit" => slider(&["100", "400", "200"]),
            "srp_hold_time" => slider(&["20", "100", "40"]),
            "srp_language" => {
                let languages = [
                    "english",
                    "English",
                    "ukrainian",
                    "Українська",
                    "polish",
                    "Polski",
                ];
                let head = ["Language", "Restart", &saved, &running];
                (name, texts(&[&head[..], &languages].concat()))
            }
            "srp_microphone" => {
                let there = self.devices.iter().any(|(id, _)| *id == saved);
                let mut values = vec!["Microphone", "Default", if there { &saved } else { "" }];
                values.extend(self.devices.iter().flat_map(|(id, text)| [*id, *text]));
                (name, texts(&values))
            }
            _ => ("srp_check_option", texts(&[name, "Switch", &saved])),
        }
    }

    fn call(&mut self, name: &'static str, args: &[Raw]) -> (Raw, Vec<Reply>) {
        let said: Vec<String> = args
            .iter()
            .map(|arg| match arg {
                Raw::Number(n) => n.to_string(),
                Raw::Bool(on) => on.to_string(),
                Raw::String(text) => format!("{text:?}"),
                _ => unreachable!(),
            })
            .collect();
        self.calls
            .push([&[name.to_owned()], &said[..]].concat().join(" "));
        let number = || match args {
            [Raw::Number(n), ..] => *n as u32,
            _ => panic!("{name} {args:?}"),
        };
        let replies = match (name, args) {
            ("skhidSetting", [_, value]) => return self.set(number(), value),
            ("accept_changes", _) => self.accept(number()),
            ("cancel_changes", _) => self.cancel(number()),
            ("button_default_video", []) => (9..=18u32)
                .map(|id| ("set_value", numbers(&[2, id, 4, 0])))
                .collect(),
            ("options_tab_changed" | "button_default_controls", _) => vec![],
            ("srp_hud_texts", []) => {
                let all = super::super::texts::hud_texts();
                vec![(name, all.into_iter().map(Raw::from).collect())]
            }
            ("srp_weapon_view_texts", []) => vec![(
                name,
                texts(&[
                    "Weapon view",
                    "+",
                    "%1$s cm",
                    "1",
                    "2",
                    "3",
                    "4",
                    "Default",
                    "Close",
                ]),
            )],
            ("srp_mic_test", []) => vec![(name, texts(&["Test microphone"]))],
            ("srp_mic_test", _) => vec![],
            ("srp_microphone_use", []) => {
                self.device_in_use = self.file["srp_microphone"].clone();
                vec![]
            }
            ("srp_microphone_use", [Raw::String(id)]) => {
                self.device_in_use = id.clone();
                vec![]
            }
            (_, []) => vec![self.answer(name)],
            (_, [Raw::String(value)]) => {
                self.file.insert(name, value.clone());
                // These are in effect at once.
                if name.starts_with("srp_render") || name.ends_with("bloom") {
                    self.running.insert(name, value.clone());
                }
                vec![self.answer(name)]
            }
            _ => panic!("{name} {args:?}"),
        };
        (Raw::Undefined, replies)
    }
}

/// The settings and the game, and the screen's rule between them.
struct Play {
    settings: Settings,
    game: Game,
    way: Way,
}

impl Play {
    fn new(way: Way) -> Self {
        let (settings, calls) = Settings::new();
        let mut play = Self {
            settings,
            game: Game::new(),
            way,
        };
        play.make(calls);
        for (path, args) in play.game.load() {
            play.reply(path, &args);
        }
        play.game.calls.clear();
        play.agree();
        play
    }

    /// Opened on a page, with its questions answered.
    fn on(way: Way, tab: Tab) -> Self {
        let mut play = Self::new(way);
        play.does(Event::Told(Told::Show(true)));
        play.does(Event::Tab(tab));
        play.game.calls.clear();
        play
    }

    fn told(path: &str, args: &[Raw]) -> Event {
        match Message::parse(path, args) {
            Ok(Message::Settings(told)) => Event::Told(told),
            other => panic!("{path} {args:?}: {other:?}"),
        }
    }

    fn keys(&mut self, path: &str, args: &[Raw]) {
        let Ok(Message::Keys(told)) = Message::parse(path, args) else {
            panic!("{path} {args:?}")
        };
        self.settings.step(Event::KeysTold(told)).unwrap();
    }

    fn reply(&mut self, path: &str, args: &[Raw]) {
        let calls = self.settings.step(Self::told(path, args)).unwrap();
        self.make(calls);
    }

    /// Makes the calls as the screen does.
    fn make(&mut self, calls: Vec<Call>) {
        if let Way::Late = self.way {
            return self.make_late(calls);
        }
        for call in calls {
            let (name, args) = call.wire();
            let (answer, replies) = self.game.call(name, &args);
            for (path, args) in replies {
                self.reply(path, &args);
                if let Way::Twice = self.way {
                    self.reply(path, &args);
                }
            }
            if let Call::Set(set) = call {
                let calls = self.took(set, &answer);
                self.make(calls);
            }
        }
    }

    fn took(&mut self, set: Set, answer: &Raw) -> Vec<Call> {
        let took = Event::Took(set.took(answer).unwrap());
        self.settings.step(took).unwrap()
    }

    fn make_late(&mut self, calls: Vec<Call>) {
        let mut waiting = VecDeque::from(calls);
        let mut mail = VecDeque::new();
        loop {
            while let Some(call) = waiting.pop_front() {
                let (name, args) = call.wire();
                let (answer, replies) = self.game.call(name, &args);
                mail.extend(
                    replies
                        .into_iter()
                        .map(|(path, args)| Self::told(path, &args)),
                );
                if let Call::Set(set) = call {
                    mail.push_back(Event::Took(set.took(&answer).unwrap()));
                }
            }
            let Some(event) = mail.pop_front() else {
                return;
            };
            waiting.extend(self.settings.step(event).unwrap());
        }
    }

    /// One event with all that follows from it. Returns the calls made.
    fn does(&mut self, event: Event) -> Vec<String> {
        self.game.calls.clear();
        let calls = self.settings.step(event).unwrap();
        self.make(calls);
        self.agree();
        self.game.calls.clone()
    }

    fn shown(&self, row: stock::Row) -> Value {
        let rows = self.settings.rows();
        match row {
            stock::Row::Check(row) => Value::Check(row, rows.check(row).unwrap().shown()),
            stock::Row::List(row) => Value::List(row, rows.list(row).unwrap().shown()),
            stock::Row::Slider(row) => Value::Slider(row, rows.slider(row).unwrap().shown()),
        }
    }

    fn place(&self, row: List) -> u32 {
        self.settings.rows().list(row).unwrap().shown().0
    }

    /// What the menu shows is what the game would save.
    fn agree(&self) {
        for (at, row) in ids() {
            let game = Value::parse(row, &self.game.waiting[&at]).unwrap();
            assert_eq!(self.shown(row), game, "{:?} {at:?}", self.way);
        }
    }

    fn pick(&mut self, value: ours::Value) -> Vec<String> {
        self.does(Event::Pick(value))
    }

    /// Without the questions of a page that is bound again.
    fn writes(&mut self, event: Event) -> Vec<String> {
        let calls = self.does(event).into_iter();
        calls.filter(|call| call.contains(' ')).collect()
    }
}

fn on_off(switch: Switch, on: bool) -> ours::Value {
    ours::Value::Switch(switch, on)
}

#[test]
fn the_first_page_asks_as_the_movie_loads_and_again_once_its_rows_are_there() {
    let (settings, calls) = Settings::new();
    assert_eq!(settings.window(), Window::Hidden(Tab::Gameplay));
    assert_eq!(calls[0], Call::Page(Tab::Gameplay));
    let names = |calls: &[Call]| -> Vec<_> { calls.iter().map(|call| call.wire().0).collect() };
    let first = names(&calls[1..]);
    assert_eq!(first.len(), 13);
    assert_eq!(first[3], "srp_hud_texts");
    assert_eq!(first[12], "srp_language");

    let mut play = Play::new(Way::Inside);
    let (path, args) = play.game.load().remove(0);
    let again = play.settings.step(Play::told(path, &args)).unwrap();
    let again = names(&again);
    assert_eq!(again[..13], first);
    assert_eq!(again[13..], ["srp_hide_hit_markers", "srp_hide_crosshair"]);
    // Another page's rows are only remembered.
    let (path, args) = play.game.load().remove(1);
    assert_eq!(play.settings.step(Play::told(path, &args)), Ok(vec![]));
}

#[test]
fn a_page_is_named_to_the_game_and_then_asks_its_questions() {
    let mut play = Play::on(Way::Inside, Tab::Gameplay);
    let controls = play.does(Event::Tab(Tab::Controls));
    assert_eq!(
        controls,
        [
            "options_tab_changed 1",
            "srp_mouse_vertical_locked",
            "srp_mouse_vertical",
            "srp_hold_time",
            "srp_mouse_aim",
            "srp_mouse_scope",
            "srp_mouse_accel",
            "srp_mouse_accel_start",
            "srp_mouse_accel_limit",
        ]
    );
    let graphics = play.does(Event::Tab(Tab::Graphics));
    assert_eq!(
        (graphics.len(), graphics[11].as_str()),
        (18, "srp_hud_texts")
    );
    let sound = play.does(Event::Tab(Tab::Sound));
    assert_eq!(
        sound,
        ["options_tab_changed 3", "srp_mic_test", "srp_microphone"]
    );
    assert_eq!(play.settings.window(), Window::Open(Page::Sound));
    assert!(play.does(Event::Tab(Tab::Sound)).is_empty());
    assert!(!play.settings.changed());
}

/// `confirmation_dialogs`: "Hide chat in match", the fifth row.
#[test]
fn a_check_box_calls_its_setter_at_once_and_apply_saves_the_page() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Gameplay);
        assert_eq!(
            play.does(Event::Tick(Check::HideChat, true)),
            ["skhidSetting 4 true"]
        );
        assert!(play.settings.changed());
        // An answer about another row neither undoes it nor calls again.
        let sparse = object(vec![("id", 1u32.into()), ("value", false.into())]);
        let sparse = [0u32.into(), Raw::List(vec![sparse]), true.into()];
        assert!(play.does(Play::told("set_values", &sparse)).is_empty());
        assert!(play.settings.changed());
        assert_eq!(play.does(Event::Apply), ["accept_changes 0"]);
        assert!(!play.settings.changed());
        assert_eq!(play.game.saved[&(0, 4)], true.into());
        // Back to the saved value is no change.
        play.does(Event::Tick(Check::HideChat, false));
        play.does(Event::Tick(Check::HideChat, true));
        assert!(!play.settings.changed());
        assert!(play.does(Event::Apply).is_empty());
    }
}

#[test]
fn hide_quests_is_the_games_quest_progress_the_other_way_round() {
    let mut play = Play::on(Way::Inside, Tab::Gameplay);
    let shown = |play: &Play| {
        let row = Check::QuestProgress;
        row.flip(play.settings.rows().check(row).unwrap().shown())
    };
    assert!(shown(&play));
    assert_eq!(
        play.does(Event::Tick(Check::QuestProgress, false)),
        ["skhidSetting 10 true"]
    );
    assert!(!shown(&play));
    assert!(
        play.does(Event::Tick(Check::QuestProgress, false))
            .is_empty()
    );
}

#[test]
fn a_preset_moves_each_row_through_its_own_setter() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Graphics);
        play.pick(ours::Value::Occlusion(Occlusion::Fast));
        let calls = play.does(Event::Choose(List::Preset, Place(3)));
        // Row 26 is the preset. The rows that stand at High already, since
        // they have no better choice than Medium's, are not called.
        assert_eq!(calls[0], "skhidSetting 26 3");
        let moved = QUALITY.filter(|&id| of_preset(3, id) != of_preset(2, id));
        let moved: Vec<_> = moved
            .map(|id| format!("skhidSetting {} {}", id + 18, of_preset(3, id)))
            .collect();
        assert_eq!(calls[1..], moved, "{way:?}");
        assert_eq!(play.place(List::Preset), 3);
        let culling = play.settings.options().occlusion.as_ref().unwrap();
        assert_eq!(*culling.value.shown(), Occlusion::Accurate);
        play.does(Event::Cancel);
        assert_eq!(play.place(List::Preset), 2);
        assert!(!play.settings.changed());
    }
}

#[test]
fn a_quality_row_off_its_preset_makes_it_custom() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Graphics);
        assert_eq!(
            play.does(Event::Choose(List::Shadows, Place(0))),
            ["skhidSetting 29 0", "skhidSetting 26 5"]
        );
        assert_eq!(play.place(List::Preset), CUSTOM);
        // Fast culling does the same to the presets that mean accurate.
        play.does(Event::Choose(List::Preset, Place(4)));
        let fast = play.pick(ours::Value::Occlusion(Occlusion::Fast));
        assert_eq!(fast, ["skhidSetting 26 5"]);
        play.does(Event::Choose(List::Preset, Place(1)));
        play.pick(ours::Value::Occlusion(Occlusion::Accurate));
        assert!(
            play.pick(ours::Value::Occlusion(Occlusion::Fast))
                .is_empty()
        );
        assert_eq!(play.place(List::Preset), 1);
    }
}

/// `button_default_video` sends 4 for ten rows of two to four choices.
#[test]
fn the_default_video_values_are_each_rows_last_choice() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Graphics);
        let calls = play.does(Event::Defaults);
        assert_eq!(calls[0], "button_default_video");
        for (row, last) in [
            (List::Textures, 2),
            (List::Geometry, 1),
            (List::MotionBlur, 3),
            (List::DistanceDetail, 2),
            (List::Preset, CUSTOM),
        ] {
            assert_eq!(play.place(row), last, "{row:?}");
        }
        play.does(Event::Apply);
        assert_eq!(play.game.saved[&(2, 18)], 3u32.into());
        assert!(!play.settings.changed());
    }
}

#[test]
fn a_monitor_brings_its_own_resolutions_and_cancel_the_old_ones() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Graphics);
        assert_eq!(
            play.does(Event::Choose(List::Monitor, Place(1))),
            ["skhidSetting 18 1", "skhidSetting 19 1"]
        );
        let sizes = |play: &Play| {
            let list = play.settings.rows().list(List::Resolution).unwrap();
            (list.about.kind.0.len(), list.shown().0)
        };
        assert_eq!(sizes(&play), (2, 1));
        assert_eq!(play.writes(Event::Cancel), ["cancel_changes 2"]);
        assert_eq!(sizes(&play), (4, 3));
        assert!(!play.settings.changed());
    }
}

#[test]
fn an_answer_to_an_older_pick_is_not_shown() {
    let mut play = Play::on(Way::Inside, Tab::Sound);
    let volume = |steps| Event::Slide(Slider::GameVolume, Steps(steps));
    let mut set = |steps| match play.settings.step(volume(steps)).unwrap()[..] {
        [Call::Set(set)] => set,
        _ => panic!(),
    };
    let (first, second) = (set(3000), set(4000));
    let mut answer = |set: Set, took: u32| {
        let took = Event::Took(set.took(&took.into()).unwrap());
        assert_eq!(play.settings.step(took), Ok(vec![]));
        let row = play.settings.rows().slider(Slider::GameVolume).unwrap();
        row.shown()
    };
    assert_eq!(answer(first, 25), Steps(4000));
    // The game may take less than was asked.
    assert_eq!(answer(second, 35), Steps(3500));
}

/// The answer to Apply comes on a later call than Apply. A pick made in
/// between is the game's waiting value already.
#[test]
fn an_answer_to_apply_or_cancel_leaves_a_newer_pick() {
    for button in [Event::Apply, Event::Cancel] {
        let mut play = Play::on(Way::Inside, Tab::Gameplay);
        play.does(Event::Tick(Check::StaticMinimap, true));
        let [call] = &play.settings.step(button).unwrap()[..] else {
            panic!()
        };
        // Nothing waits from the press on, whatever the game is still to say.
        assert!(!play.settings.changed());
        let (name, args) = call.wire();
        let (_, late) = play.game.call(name, &args);
        let place = Event::Choose(List::MinimapPosition, Place(2));
        assert_eq!(play.does(place).len(), 1);
        for (path, args) in late {
            play.reply(path, &args);
        }
        play.agree();
        assert_eq!(play.place(List::MinimapPosition), 2);
        assert!(play.settings.changed());
    }
    // Where the game saved something else than it was asked to, the menu
    // shows that, and the game drops the pick as well.
    let mut play = Play::on(Way::Inside, Tab::Gameplay);
    play.does(Event::Choose(List::MinimapPosition, Place(2)));
    let other = ("set_value", numbers(&[0, 9, 1, 1]));
    play.game.saved.insert((0, 9), 1u32.into());
    assert_eq!(
        play.does(Play::told(other.0, &other.1)),
        ["skhidSetting 9 1"]
    );
    assert!(!play.settings.changed());
}

/// `graphics_choices`: a renderer, a list and a check box of ours.
#[test]
fn our_settings_wait_for_apply_and_are_written_once_in_one_order() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Graphics);
        let vulkan = |play: &Play| play.settings.usable(Name::Switch(Switch::TearFree));
        assert!(!vulkan(&play) && !play.settings.changed());
        let picks = [
            on_off(Switch::Vulkan, true),
            ours::Value::FrameLimit(ours::FrameLimit::Fps120),
            on_off(Switch::TearFree, true),
        ];
        for value in &picks {
            assert!(play.pick(value.clone()).is_empty());
            // The game says again what is saved.
            let calls = vec![Call::Ask(Question::Setting(value.name()))];
            play.make(calls);
        }
        assert!(play.settings.changed() && vulkan(&play));
        assert!(!play.settings.restart());
        assert_eq!(play.writes(Event::Cancel), ["cancel_changes 2"]);
        assert!(!play.settings.changed() && !vulkan(&play));
        for value in picks {
            play.pick(value);
        }
        assert_eq!(
            play.does(Event::Apply),
            [
                "srp_dxvk_tear_free \"1\"",
                "srp_dxvk_frame_limit \"2\"",
                "srp_dxvk \"1\"",
                "accept_changes 2",
            ]
        );
        assert!(!play.settings.changed() && play.settings.restart());
        play.game.running = play.game.file.clone();
        play.does(Event::Tab(Tab::Sound));
        play.does(Event::Tab(Tab::Graphics));
        assert!(!play.settings.restart());
    }
}

#[test]
fn only_what_the_next_start_reads_brings_up_the_restart_note() {
    let mut play = Play::on(Way::Inside, Tab::Graphics);
    let applied = |play: &mut Play, value| {
        play.pick(value);
        play.does(Event::Apply);
        play.settings.restart()
    };
    assert!(!applied(&mut play, on_off(Switch::LowLatency, true)));
    assert!(!applied(
        &mut play,
        on_off(Switch::PerformanceReadout, true)
    ));
    assert!(!applied(&mut play, ours::Value::Occlusion(Occlusion::Fast)));
    // In effect at once, as the game's answer says.
    assert!(!applied(&mut play, on_off(Switch::WideBloom, true)));
    assert!(applied(&mut play, ours::Value::Hdr(ours::Hdr::White200)));
    // A monitor without HDR takes the row and its note away.
    play.game.hdr = false;
    play.make(vec![Call::Ask(Question::Setting(Name::List(Ours::Hdr)))]);
    assert!(play.settings.options().hdr.is_none());
    assert!(!play.settings.restart());
    let gone = Event::Pick(ours::Value::Hdr(ours::Hdr::Off));
    assert_eq!(play.settings.step(gone), Err(Fault::Target));
}

/// `gameplay_choices`: the hit markers, the tank and the crosshair.
#[test]
fn hit_markers_and_the_tank_keep_a_pick_through_a_repeated_answer() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Gameplay);
        let hidden = ours::Value::HitMarkers(ours::HitMarkers::Hidden);
        let tank = on_off(Switch::TankAutostart, true);
        for value in [hidden.clone(), tank.clone()] {
            play.pick(value.clone());
            play.make(vec![Call::Ask(Question::Setting(value.name()))]);
            assert!(play.settings.changed(), "{value:?}");
            play.does(Event::Cancel);
            assert!(!play.settings.changed());
        }
        play.pick(hidden);
        play.pick(tank);
        assert_eq!(
            play.does(Event::Apply),
            [
                "srp_tank_autostart \"1\"",
                "srp_hide_hit_markers \"2\"",
                "accept_changes 0",
            ]
        );
        assert!(play.does(Event::Apply).is_empty());
    }
}

#[test]
fn the_crosshair_is_the_games_row_and_ours_in_one_list() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Gameplay);
        let shown = |play: &Play| play.settings.crosshair().unwrap();
        assert_eq!(shown(&play), Crosshair::Dynamic);
        let still = play.does(Event::Crosshair(Crosshair::Static));
        assert_eq!(still, ["skhidSetting 7 true"]);
        // Hidden leaves the game's row alone, so that it comes back.
        assert!(play.does(Event::Crosshair(Crosshair::Hidden)).is_empty());
        assert_eq!(shown(&play), Crosshair::Hidden);
        assert_eq!(
            play.does(Event::Apply),
            ["srp_hide_crosshair \"1\"", "accept_changes 0"]
        );
        assert!(play.does(Event::Crosshair(Crosshair::Static)).is_empty());
        assert_eq!(shown(&play), Crosshair::Static);
        play.does(Event::Cancel);
        assert_eq!(shown(&play), Crosshair::Hidden);
    }
}

/// `confirmation_dialogs`: the language list.
#[test]
fn a_language_is_saved_by_its_name_and_runs_after_a_restart() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Gameplay);
        let ukrainian = || ours::Value::Language("ukrainian".into());
        play.pick(ukrainian());
        play.make(vec![Call::Ask(Question::Setting(Name::Language))]);
        assert!(play.settings.changed() && !play.settings.restart());
        assert_eq!(play.writes(Event::Cancel), ["cancel_changes 0"]);
        play.pick(ukrainian());
        assert_eq!(
            play.does(Event::Apply),
            ["srp_language \"ukrainian\"", "accept_changes 0"]
        );
        assert!(!play.settings.changed() && play.settings.restart());
        play.pick(ours::Value::Language("english".into()));
        play.does(Event::Apply);
        assert!(!play.settings.restart());
        let unknown = Event::Pick(ours::Value::Language("klingon".into()));
        assert_eq!(play.settings.step(unknown), Err(Fault::Argument));
    }
}

#[test]
fn the_vertical_sensitivity_follows_the_other_one_until_it_is_freed() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Controls);
        let shown = |play: &Play| play.settings.vertical().unwrap();
        assert_eq!(shown(&play), Steps(56));
        play.does(Event::Slide(Slider::Sensitivity, Steps(200)));
        assert_eq!(shown(&play), Steps(113));
        let vertical = |steps| Event::Pick(ours::Value::Vertical(Steps(steps)));
        assert_eq!(play.settings.step(vertical(80)), Err(Fault::Rejected));
        // Freed, it goes on from where it stood.
        play.pick(on_off(Switch::LockVertical, false));
        play.does(Event::Slide(Slider::Sensitivity, Steps(300)));
        assert_eq!(shown(&play), Steps(113));
        assert_eq!(
            play.does(Event::Apply),
            [
                "srp_mouse_vertical_locked \"0\"",
                "srp_mouse_vertical \"113\"",
                "accept_changes 1",
            ]
        );
        // Two presses change nothing, whatever was dragged before them.
        play.does(vertical(250));
        play.pick(on_off(Switch::LockVertical, true));
        assert_eq!(shown(&play), Steps(169));
        play.pick(on_off(Switch::LockVertical, false));
        assert_eq!(shown(&play), Steps(113));
        assert!(!play.settings.changed());
        // While it is locked its own value is not written.
        play.does(vertical(250));
        play.pick(on_off(Switch::LockVertical, true));
        assert_eq!(
            play.does(Event::Apply),
            ["srp_mouse_vertical_locked \"1\"", "accept_changes 1"]
        );
        assert_eq!(play.game.file["srp_mouse_vertical"], "113");
        // Locked by the game's own word, it has nothing to write either.
        play.pick(on_off(Switch::LockVertical, false));
        play.does(Event::Apply);
        play.does(vertical(250));
        let locked = texts(&["srp_mouse_vertical_locked", "Lock", "1"]);
        play.does(Play::told("srp_check_option", &locked));
        assert!(!play.settings.changed());
        // Its range is the other one's.
        play.pick(on_off(Switch::LockVertical, false));
        play.does(vertical(-7));
        assert_eq!(shown(&play), Steps(1));
    }
}

#[test]
fn the_controls_defaults_wait_for_apply_and_spare_the_sensitivities() {
    let mut play = Play::on(Way::Inside, Tab::Controls);
    play.does(Event::Slide(Slider::Sensitivity, Steps(200)));
    use ours::Slider::{Acceleration, AccelerationLimit, AimSensitivity};
    play.pick(ours::Value::Slider(Acceleration, Steps(12)));
    play.pick(ours::Value::Slider(AimSensitivity, Steps(9999)));
    let limit = Name::Slider(AccelerationLimit);
    assert!(play.settings.usable(limit));
    assert_eq!(play.does(Event::Defaults), ["button_default_controls"]);
    assert!(!play.settings.usable(limit));
    let writes = play.does(Event::Apply);
    assert_eq!(writes, ["srp_hold_time \"40\"", "accept_changes 1"]);
    let mouse = play.settings.rows().slider(Slider::Sensitivity).unwrap();
    assert_eq!(mouse.shown(), Steps(200));
}

#[test]
fn the_weapon_window_applies_its_own_five_settings_and_stays() {
    for way in WAYS {
        let mut play = Play::on(way, Tab::Gameplay);
        play.pick(ours::Value::Slider(ours::Slider::WorldFov, Steps(90)));
        play.does(Event::Enter(Page::WeaponView));
        assert!(!play.settings.weapon_changed());
        play.pick(ours::Value::Slider(ours::Slider::WeaponAimed, Steps(400)));
        play.pick(ours::Value::Slider(ours::Slider::SightDistance, Steps(-12)));
        play.pick(on_off(Switch::WeaponAtWorldFov, true));
        assert!(!play.settings.usable(Name::Slider(ours::Slider::WeaponHip)));
        assert_eq!(
            play.does(Event::Apply),
            [
                "srp_weapon_fov_world \"1\"",
                "srp_weapon_fov_aimed \"400\"",
                "srp_sight_distance \"-12\"",
            ]
        );
        assert_eq!(play.settings.window(), Window::Open(Page::WeaponView));
        assert!(!play.settings.weapon_changed() && play.settings.changed());
        play.does(Event::Defaults);
        play.does(Event::Back);
        assert_eq!(play.settings.window(), Window::Open(Page::Gameplay));
        assert_eq!(
            play.does(Event::Apply),
            [
                "uro_fov \"90\"",
                "srp_weapon_fov_world \"0\"",
                "srp_weapon_fov_aimed \"325\"",
                "srp_sight_distance \"0\"",
                "accept_changes 0",
            ]
        );
    }
}

#[test]
fn a_double_click_brings_a_slider_back() {
    let mut play = Play::on(Way::Inside, Tab::Graphics);
    play.does(Event::Slide(Slider::Gamma, Steps(150)));
    // The game's own go back to the saved value, ours to the default.
    assert_eq!(
        play.does(Event::Reset(Slider::Gamma)),
        ["skhidSetting 24 1"]
    );
    assert!(!play.settings.changed());
    play.does(Event::ResetOurs(ours::Slider::WorldFov));
    let fov = play.settings.options().slider(ours::Slider::WorldFov);
    assert_eq!(*fov.unwrap().value.shown(), Steps(65));
}

#[test]
fn a_setting_that_needs_another_row_says_so() {
    let mut play = Play::on(Way::Inside, Tab::Graphics);
    let need = |play: &Play, dependent| play.settings.need(dependent);
    // Lighting and post process as the Medium preset has them.
    assert_eq!(need(&play, Dependent::SmoothReflections), None);
    play.does(Event::Choose(List::Lighting, Place(1)));
    assert_eq!(
        need(&play, Dependent::SmoothReflections).as_deref(),
        Some("Needs Row 2 12: Choice 2.")
    );
    let reflections = Name::Switch(Switch::SmoothReflections);
    assert!(!play.settings.usable(reflections));
    play.does(Event::Choose(List::PostProcess, Place(0)));
    assert_eq!(
        need(&play, Dependent::MotionBlur).as_deref(),
        Some("Needs Row 2 15: Choice 1 / Choice 2 / Choice 3.")
    );
    play.does(Event::Choose(List::Antialiasing, Place(3)));
    assert_eq!(need(&play, Dependent::MotionBlur), None);
    // A scale below the window's size picks what it needs itself.
    let scale = |scale| ours::Value::RenderScale(scale);
    assert!(play.pick(scale(RenderScale::Percent150)).is_empty());
    assert_eq!(
        play.pick(scale(RenderScale::Percent67)),
        ["skhidSetting 22 4"]
    );
    assert!(play.pick(scale(RenderScale::Percent85)).is_empty());
    play.does(Event::Choose(List::Antialiasing, Place(1)));
    assert_eq!(
        need(&play, Dependent::RenderScale).as_deref(),
        Some("Needs Row 2 4: Choice 4.")
    );
    let borderless = Name::Switch(Switch::Borderless);
    assert!(!play.settings.usable(borderless));
    play.does(Event::Tick(Check::Fullscreen, true));
    assert!(play.settings.usable(borderless));
}

#[test]
fn a_picked_microphone_is_used_at_once_and_saved_by_apply() {
    let device = |id: &str| ours::Value::Microphone(ours::Device::Endpoint(id.into()));
    for way in WAYS {
        let mut play = Play::on(way, Tab::Sound);
        assert_eq!(play.pick(device("{b}")), ["srp_microphone_use \"{b}\""]);
        play.does(Event::OpenMicrophones);
        assert!(play.settings.changed());
        // Unplugged before Apply, the saved one is used again.
        play.game.devices.pop();
        let calls = play.does(Event::OpenMicrophones);
        assert_eq!(calls, ["srp_microphone", "srp_microphone_use"], "{way:?}");
        assert!(!play.settings.changed());
        play.pick(device("{a}"));
        assert_eq!(
            play.does(Event::Apply),
            ["srp_microphone \"{a}\"", "accept_changes 3"]
        );
        // The saved one again is the saved one, whatever its name.
        assert_eq!(play.pick(device("{a}")), ["srp_microphone_use"]);
        play.pick(ours::Value::Microphone(ours::Device::Default));
        assert_eq!(play.game.device_in_use, "");
        assert_eq!(
            play.does(Event::Cancel),
            ["srp_microphone_use", "cancel_changes 3"]
        );
        assert_eq!(play.game.device_in_use, "{a}");
        // A pick stays while the saved device alone is gone.
        play.game.devices = vec![("{a}", "Desk"), ("{b}", "Headset")];
        play.does(Event::OpenMicrophones);
        play.pick(device("{b}"));
        play.game.devices.remove(0);
        assert_eq!(play.does(Event::OpenMicrophones), ["srp_microphone"]);
        assert!(play.settings.changed());
    }
}

#[test]
fn the_test_takes_the_voice_volume_as_it_stands_and_ends_with_the_window() {
    let mut play = Play::on(Way::Inside, Tab::Sound);
    assert_eq!(play.settings.microphone_test(), Some("Test microphone"));
    play.does(Event::Slide(Slider::VoiceVolume, Steps(8000)));
    assert_eq!(play.does(Event::TestMicrophone), ["srp_mic_test \"80\""]);
    play.does(Event::Cancel);
    assert_eq!(play.does(Event::Close), ["srp_mic_test \"stop\""]);
    assert_eq!(play.settings.window(), Window::Hidden(Tab::Sound));
}

#[test]
fn exit_closes_and_cancel_stays() {
    let mut play = Play::on(Way::Inside, Tab::Gameplay);
    play.does(Event::Tick(Check::HideChat, true));
    assert_eq!(play.does(Event::Cancel), ["cancel_changes 0"]);
    assert_eq!(play.settings.window(), Window::Open(Page::Gameplay));
    assert_eq!(play.does(Event::Cancel), ["cancel_changes 0"]);
    assert_eq!(play.settings.window(), Window::Hidden(Tab::Gameplay));
    // It opens where it was closed, and nothing is asked again.
    play.does(Event::Told(Told::Show(true)));
    play.does(Event::Tab(Tab::Graphics));
    play.does(Event::Told(Told::Show(false)));
    assert!(play.does(Event::Told(Told::Show(true))).is_empty());
    assert_eq!(play.settings.window(), Window::Open(Page::Graphics));
}

#[test]
fn leaving_a_changed_page_asks_first() {
    let changed = |way| {
        let mut play = Play::on(way, Tab::Gameplay);
        play.does(Event::Tick(Check::HideChat, true));
        play.pick(on_off(Switch::MapNames, true));
        let calls = play.does(Event::Tab(Tab::Sound));
        assert_eq!(calls[0], "options_tab_changed 3");
        assert_eq!(calls.len(), 16);
        let asking = Window::Asking {
            page: Tab::Gameplay,
            then: Then::Show(Tab::Sound),
        };
        assert_eq!(play.settings.window(), asking);
        assert_eq!(play.settings.tab(), Tab::Sound);
        assert!(play.settings.changed());
        play
    };
    let sound = ["srp_mic_test", "srp_microphone"];
    for way in WAYS {
        // Yes saves the game's own rows, and puts ours back as No does.
        let mut play = changed(way);
        let calls = play.does(Event::Answer(Verdict::Yes));
        assert_eq!(calls, [&["accept_changes 0"][..], &sound].concat());
        assert_eq!(play.settings.window(), Window::Open(Page::Sound));
        assert_eq!(play.game.saved[&(0, 4)], true.into());
        assert!(!play.settings.options().on(Switch::MapNames));
        assert!(!play.settings.changed());

        let mut play = changed(way);
        let calls = play.does(Event::Answer(Verdict::No));
        assert_eq!(calls, [&sound[..], &["cancel_changes 0"]].concat());
        assert_eq!(play.game.saved[&(0, 4)], false.into());
        assert!(!play.settings.changed());

        // Esc leaves the player where the changes are, tab bar and all.
        let mut play = changed(way);
        assert!(play.does(Event::Back).is_empty());
        assert_eq!(play.settings.window(), Window::Open(Page::Gameplay));
        assert_eq!(play.settings.tab(), Tab::Gameplay);
        assert!(play.settings.changed());
    }
}

#[test]
fn closing_a_changed_page_asks_and_yes_closes() {
    for close in [Event::Close, Event::Back, Event::Told(Told::Show(false))] {
        let mut play = Play::on(Way::Inside, Tab::Controls);
        play.does(Event::Tick(Check::InvertMouse, true));
        assert!(play.does(close).is_empty());
        let asking = Window::Asking {
            page: Tab::Controls,
            then: Then::Close,
        };
        assert_eq!(play.settings.window(), asking);
        // The game hides the whole menu meanwhile: the question is still
        // there when it is shown again.
        play.does(Event::Told(Told::Show(true)));
        play.does(Event::Told(Told::Show(false)));
        assert_eq!(play.settings.window(), asking);
        let calls = play.does(Event::Answer(Verdict::Yes));
        assert_eq!((calls[0].as_str(), calls.len()), ("accept_changes 1", 9));
        assert_eq!(play.settings.window(), Window::Hidden(Tab::Controls));
    }
}

#[test]
fn a_page_closes_what_it_opened_first() {
    let mut play = Play::on(Way::Inside, Tab::Graphics);
    for inner in [Page::Vulkan, Page::Effects] {
        play.does(Event::Enter(inner));
        assert_eq!(play.settings.window(), Window::Open(inner));
        play.does(Event::Back);
        assert_eq!(play.settings.window(), Window::Open(Page::Graphics));
    }
    // Another page's window has no button here.
    play.does(Event::Enter(Page::WeaponView));
    assert_eq!(play.settings.window(), Window::Open(Page::Graphics));
    // Apply and Cancel are the page's, and its effects stay open.
    play.does(Event::Enter(Page::Effects));
    play.pick(ours::Value::ToneMapping(ours::ToneMapping::Filmic));
    let calls = play.does(Event::Apply);
    assert_eq!(calls, ["srp_tone_mapping \"1\"", "accept_changes 2"]);
    assert_eq!(play.settings.window(), Window::Open(Page::Effects));
    play.does(Event::Close);
    assert_eq!(play.settings.window(), Window::Hidden(Tab::Graphics));
    assert!(play.does(Event::Back).is_empty());
}

#[test]
fn nothing_stands_for_a_setting_the_game_has_not_told_of() {
    let (mut settings, _) = Settings::new();
    settings.step(Event::Told(Told::Show(true))).unwrap();
    for event in [
        Event::Tick(Check::HideChat, true),
        Event::Choose(List::Preset, Place(1)),
        Event::Slide(Slider::Gamma, Steps(1)),
        Event::Reset(Slider::Gamma),
        Event::ResetOurs(ours::Slider::WorldFov),
        Event::Crosshair(Crosshair::Hidden),
        Event::Pick(on_off(Switch::LockVertical, false)),
        Event::Pick(ours::Value::Vertical(Steps(1))),
        Event::Pick(ours::Value::Microphone(ours::Device::Default)),
        Event::TestMicrophone,
        Play::told("set_value", &numbers(&[2, 8, 5, 0])),
        Play::told("set_value", &numbers(&[2, 8, 5, 1])),
    ] {
        assert_eq!(
            settings.step(event.clone()),
            Err(Fault::Target),
            "{event:?}"
        );
    }
    assert_eq!(settings.crosshair(), None);
    assert_eq!(settings.vertical(), None);
    assert!(!settings.changed() && !settings.restart());
    // Described, a row still has no value to move from.
    let game = Game::new();
    let (path, args) = game.load().remove(2);
    settings.step(Play::told(path, &args)).unwrap();
    let preset = Event::Choose(List::Preset, Place(1));
    assert_eq!(settings.step(preset), Err(Fault::Target));
    assert!(settings.rows().described(Tab::Graphics));
}

/// `key_bindings`: a key is a change of the Controls page like any other,
/// and the table that is asked for a frame later does not end it.
#[test]
fn a_key_waits_for_apply_with_the_page() {
    let changed = || {
        let mut play = Play::on(Way::Inside, Tab::Controls);
        let row = object(vec![
            ("action_id", 4u32.into()),
            ("group_id", 2u32.into()),
            ("type", 1u32.into()),
            ("label", "Jump".into()),
        ]);
        play.keys("set_keybindings", &[Raw::List(vec![row])]);
        play.keys("set_keybind", &[4u32.into(), "Space".into(), true.into()]);
        let nothing = play
            .settings
            .step(Event::Keys(keys::Event::PressRow(Action(4))));
        assert_eq!(nothing, Ok(vec![]));
        let asks = Ok(vec![Call::Ask(Question::Keys)]);
        assert_eq!(play.settings.step(Event::Enter(Page::Bindings)), asks);
        play.keys("srp_keys", &[TABLE.into()]);
        assert_eq!(play.settings.step(Event::Frame), Ok(vec![]));
        assert!(!play.settings.changed());
        let wait = play
            .settings
            .step(Event::Keys(keys::Event::PressRow(Action(4))));
        assert_eq!(wait, Ok(vec![Call::WaitForKey(Action(4))]));
        // Esc is the game's while it waits, and it ends the wait itself.
        assert_eq!(play.settings.step(Event::Back), Ok(vec![]));
        assert_eq!(play.settings.window(), Window::Open(Page::Bindings));
        play.keys("set_keybind", &[4u32.into(), "G".into(), false.into()]);
        play.keys("end_keybind", &[]);
        assert_eq!(play.settings.step(Event::Frame), asks);
        play.keys("srp_keys", &[TABLE.into()]);
        assert_eq!(play.settings.step(Event::Frame), Ok(vec![]));
        assert!(play.settings.changed());
        assert_eq!(play.settings.step(Event::Back), Ok(vec![]));
        assert_eq!(play.settings.window(), Window::Open(Page::Controls));
        play
    };
    let key = |play: &Play| {
        let mut rows = play.settings.keys().group(keys::Group::Match);
        rows.next().unwrap().key().to_owned()
    };
    let mut play = changed();
    assert_eq!(play.does(Event::Apply), ["accept_changes 1"]);
    assert!(!play.settings.changed());
    assert_eq!(key(&play), "G");
    let mut play = changed();
    assert_eq!(play.does(Event::Cancel), ["cancel_changes 1"]);
    assert!(!play.settings.changed());
    assert_eq!(key(&play), "Space");
    let mut play = changed();
    play.does(Event::Tab(Tab::Sound));
    assert_eq!(
        play.does(Event::Answer(Verdict::Yes))[0],
        "accept_changes 1"
    );
    assert_eq!(key(&play), "G");
}

const TABLE: &str = "K\tkSPACE\t57\tSpace\nK\tkG\t34\tG\nA\t4\tkSPACE\n\
    T\thold\t(hold)\nT\tmove\tFrom %s?\nT\tkey\tHold %s\nH\t32\t\t1\n";

#[test]
fn a_hold_is_a_change_of_the_page_and_its_wait_ends_with_the_window() {
    let mut play = Play::on(Way::Inside, Tab::Controls);
    play.settings.step(Event::Enter(Page::Bindings)).unwrap();
    play.keys("srp_keys", &[format!("{TABLE}P\nW\t32\n").into()]);
    assert!(play.settings.changed());
    let stop = Ok(vec![Call::StopHoldWait]);
    assert_eq!(play.settings.step(Event::Back), stop);
    assert_eq!(play.settings.window(), Window::Open(Page::Controls));
    // The game closes the whole menu over the window.
    play.settings.step(Event::Enter(Page::Bindings)).unwrap();
    play.keys("srp_keys", &[format!("{TABLE}P\nW\t32\n").into()]);
    assert_eq!(play.settings.step(Event::Told(Told::Show(false))), stop);
    let asking = Window::Asking {
        page: Tab::Controls,
        then: Then::Close,
    };
    assert_eq!(play.settings.window(), asking);
    play.does(Event::Answer(Verdict::No));
    assert!(!play.settings.changed());
    // A question over the window goes before the window does.
    play.does(Event::Told(Told::Show(true)));
    play.settings.step(Event::Enter(Page::Bindings)).unwrap();
    play.keys("srp_keys", &[format!("{TABLE}C\t32\t34\t4\n").into()]);
    assert_eq!(play.settings.step(Event::Back), Ok(vec![]));
    assert_eq!(play.settings.window(), Window::Open(Page::Bindings));
    assert_eq!(play.settings.step(Event::Back), Ok(vec![]));
    assert_eq!(play.settings.window(), Window::Open(Page::Controls));
}

/// A menu that only runs beside the game's own has no functions to call.
#[test]
fn a_preview_takes_each_pick_as_it_is() {
    let (mut settings, _) = Settings::new();
    for (path, mut args) in Game::new().load() {
        if path == "set_settings" {
            let Raw::List(rows) = &mut args[1] else {
                panic!()
            };
            for row in rows {
                let Raw::Object(fields) = row else { panic!() };
                fields.insert("setter".into(), true.into());
            }
        }
        settings.step(Play::told(path, &args)).unwrap();
    }
    let preset = Event::Choose(List::Preset, Place(3));
    assert_eq!(settings.step(preset), Ok(vec![]));
    assert_eq!(
        settings.rows().list(List::Preset).unwrap().shown(),
        Place(3)
    );
    assert!(settings.changed());
}
