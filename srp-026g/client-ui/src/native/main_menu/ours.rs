//! The settings our patches add. The game keeps each in user.cfg and owns
//! its values. The menu asks for one by its name, and writes it by the same
//! name with one text, and either way the game answers what is saved now.
#![forbid(unsafe_code)]
use super::scale::{Closed, Scale, Steps, closed};
use ui_model::{Fault, Reply};

closed! {
    /// The ones that are on or off.
    Switch {
        HideScores,
        MapNames,
        MinimapNames,
        TankAutostart,
        /// The third choice of the crosshair list.
        HideCrosshair,
        /// The held weapon drawn at the world's field of view.
        WeaponAtWorldFov,
        LockVertical,
        PerformanceReadout,
        LowLatency,
        /// The Renderer list: off is DirectX 11.
        Vulkan,
        TearFree,
        DedicatedGpu,
        Borderless,
        SunContact,
        SpecularAa,
        WideBloom,
        SmoothReflections,
    }

    /// The ones with a list of choices.
    List { HitMarkers, Occlusion, FrameLimit, RenderScale, Overlay, ToneMapping, Hdr }

    HitMarkers { All, KillOnly, Hidden }

    /// Shown the other way round: a picker's right is the better picture.
    Occlusion { Accurate, Fast }

    FrameLimit { Off, Fps60, Fps120, Fps144, Fps165, Fps240 }

    RenderScale { Native, Percent125, Percent150, Percent85, Percent67 }

    Overlay { Off, Fps, FrameTimes, Full }

    ToneMapping { Classic, Filmic }

    /// The white of the picture, in candelas a square metre.
    Hdr { Off, White100, White200, White300 }

    Slider {
        WorldFov,
        WeaponHip,
        WeaponAimed,
        WeaponScope,
        SightDistance,
        AimSensitivity,
        ScopeSensitivity,
        Acceleration,
        AccelerationStart,
        AccelerationLimit,
        HoldTime,
    }
}

/// Every setting of ours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Name {
    Switch(Switch),
    List(List),
    Slider(Slider),
    /// Its range is the stock sensitivity's, and it follows that one while
    /// it is locked.
    Vertical,
    Language,
    Microphone,
}

impl Name {
    /// The name of its console variable and of the calls about it.
    pub fn wire(self) -> &'static str {
        match self {
            Self::Switch(switch) => switch.wire(),
            Self::List(list) => list.wire(),
            Self::Slider(slider) => slider.wire(),
            Self::Vertical => "srp_mouse_vertical",
            Self::Language => "srp_language",
            Self::Microphone => "srp_microphone",
        }
    }
}

/// What an answer says of the value this process runs.
#[derive(Clone, Copy)]
enum Running {
    Unsaid,
    /// Said, and of no use: the change is felt at once.
    AtOnce,
    /// It differs from the saved value until the next start.
    Said,
}

impl Switch {
    fn wire(self) -> &'static str {
        match self {
            Self::HideScores => "srp_hide_scores",
            Self::MapNames => "srp_map_names",
            Self::MinimapNames => "srp_minimap_names",
            Self::TankAutostart => "srp_tank_autostart",
            Self::HideCrosshair => "srp_hide_crosshair",
            Self::WeaponAtWorldFov => "srp_weapon_fov_world",
            Self::LockVertical => "srp_mouse_vertical_locked",
            Self::PerformanceReadout => "srp_perf_readout",
            Self::LowLatency => "srp_dxvk_low_latency",
            Self::Vulkan => "srp_dxvk",
            Self::TearFree => "srp_dxvk_tear_free",
            Self::DedicatedGpu => "srp_dxvk_dedicated_gpu",
            Self::Borderless => "srp_borderless",
            Self::SunContact => "srp_sun_contact",
            Self::SpecularAa => "srp_specular_aa",
            Self::WideBloom => "srp_wide_bloom",
            Self::SmoothReflections => "srp_smooth_reflections",
        }
    }

    fn running(self) -> Running {
        match self {
            Self::LowLatency => Running::AtOnce,
            Self::Vulkan
            | Self::TearFree
            | Self::DedicatedGpu
            | Self::Borderless
            | Self::SpecularAa
            | Self::WideBloom
            | Self::SmoothReflections => Running::Said,
            _ => Running::Unsaid,
        }
    }
}

impl List {
    fn wire(self) -> &'static str {
        match self {
            Self::HitMarkers => "srp_hide_hit_markers",
            Self::Occlusion => "srp_occlusion",
            Self::FrameLimit => "srp_dxvk_frame_limit",
            Self::RenderScale => "srp_render_scale",
            Self::Overlay => "srp_dxvk_overlay",
            Self::ToneMapping => "srp_tone_mapping",
            Self::Hdr => "srp_hdr_output",
        }
    }

    fn running(self) -> Running {
        match self {
            Self::HitMarkers | Self::Occlusion => Running::AtOnce,
            _ => Running::Said,
        }
    }
}

/// What a slider's answer has after its range.
enum Tail {
    Nothing,
    /// The steps to a unit, which this side knows.
    Parts,
    Default,
    DefaultAndTip,
}

/// A slider's steps to a unit, the steps a drag and a typed number land on,
/// and the rest of its answer.
struct Shape {
    parts: u16,
    drag: u16,
    typed: u16,
    tail: Tail,
}

impl Slider {
    fn wire(self) -> &'static str {
        match self {
            Self::WorldFov => "uro_fov",
            Self::WeaponHip => "srp_weapon_fov",
            Self::WeaponAimed => "srp_weapon_fov_aimed",
            Self::WeaponScope => "srp_weapon_fov_scope",
            Self::SightDistance => "srp_sight_distance",
            Self::AimSensitivity => "srp_mouse_aim",
            Self::ScopeSensitivity => "srp_mouse_scope",
            Self::Acceleration => "srp_mouse_accel",
            Self::AccelerationStart => "srp_mouse_accel_start",
            Self::AccelerationLimit => "srp_mouse_accel_limit",
            Self::HoldTime => "srp_hold_time",
        }
    }

    fn shape(self) -> Shape {
        let (parts, drag, typed, tail) = match self {
            Self::WorldFov => (1, 1, 1, Tail::Nothing),
            Self::WeaponHip | Self::SightDistance => (1, 1, 1, Tail::Parts),
            Self::WeaponAimed => (10, 5, 1, Tail::Parts),
            Self::WeaponScope => (100, 25, 1, Tail::Parts),
            Self::AimSensitivity | Self::ScopeSensitivity | Self::AccelerationLimit => {
                (100, 5, 1, Tail::Default)
            }
            Self::Acceleration => (100, 1, 1, Tail::DefaultAndTip),
            Self::AccelerationStart => (100, 50, 10, Tail::Default),
            Self::HoldTime => (100, 5, 5, Tail::Default),
        };
        Shape {
            parts,
            drag,
            typed,
            tail,
        }
    }

    /// The defaults the game does not send: its own field of view, and
    /// 0.69's view of a held rifle.
    fn own_default(self) -> Steps {
        Steps(match self {
            Self::WorldFov | Self::WeaponHip => 65,
            Self::WeaponAimed => 325,
            Self::WeaponScope => 3250,
            _ => 0,
        })
    }
}

/// A setting and a value of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Value {
    Switch(Switch, bool),
    HitMarkers(HitMarkers),
    Occlusion(Occlusion),
    FrameLimit(FrameLimit),
    RenderScale(RenderScale),
    Overlay(Overlay),
    ToneMapping(ToneMapping),
    Hdr(Hdr),
    Slider(Slider, Steps),
    Vertical(Steps),
    /// The language's resource name.
    Language(String),
    Microphone(Device),
}

impl Value {
    pub fn name(&self) -> Name {
        match self {
            Self::Switch(switch, _) => Name::Switch(*switch),
            Self::HitMarkers(_) => Name::List(List::HitMarkers),
            Self::Occlusion(_) => Name::List(List::Occlusion),
            Self::FrameLimit(_) => Name::List(List::FrameLimit),
            Self::RenderScale(_) => Name::List(List::RenderScale),
            Self::Overlay(_) => Name::List(List::Overlay),
            Self::ToneMapping(_) => Name::List(List::ToneMapping),
            Self::Hdr(_) => Name::List(List::Hdr),
            Self::Slider(slider, _) => Name::Slider(*slider),
            Self::Vertical(_) => Name::Vertical,
            Self::Language(_) => Name::Language,
            Self::Microphone(_) => Name::Microphone,
        }
    }

    /// The text the game reads: a switch and a list's choice as a number, a
    /// slider in its steps.
    pub fn wire(&self) -> String {
        match self {
            Self::Switch(_, on) => u32::from(*on).to_string(),
            Self::HitMarkers(choice) => choice.number().to_string(),
            Self::Occlusion(choice) => choice.number().to_string(),
            Self::FrameLimit(choice) => choice.number().to_string(),
            Self::RenderScale(choice) => choice.number().to_string(),
            Self::Overlay(choice) => choice.number().to_string(),
            Self::ToneMapping(choice) => choice.number().to_string(),
            Self::Hdr(choice) => choice.number().to_string(),
            Self::Slider(_, Steps(n)) | Self::Vertical(Steps(n)) => n.to_string(),
            Self::Language(name) => name.clone(),
            Self::Microphone(device) => device.wire().to_owned(),
        }
    }
}

/// A recording device: Windows' default one, or one by its endpoint's id.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Device {
    Default,
    Endpoint(String),
}

impl Device {
    fn parse(id: &str) -> Self {
        if id.is_empty() {
            Self::Default
        } else {
            Self::Endpoint(id.to_owned())
        }
    }

    pub fn wire(&self) -> &str {
        match self {
            Self::Default => "",
            Self::Endpoint(id) => id,
        }
    }
}

/// What the game says of one of the settings above.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Answer {
    Switch(Switch, Switched),
    HitMarkers(Listed<HitMarkers>),
    Occlusion(Listed<Occlusion>),
    FrameLimit(Listed<FrameLimit>),
    RenderScale(Listed<RenderScale>),
    Overlay(Listed<Overlay>),
    ToneMapping(Listed<ToneMapping>),
    Hdr(Listed<Hdr>),
    /// The monitor shows no HDR: the row goes away.
    NoHdr,
    Slider(Slider, Slid),
    Vertical {
        caption: String,
        saved: Steps,
    },
    Language(Languages),
    Microphone(Microphones),
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Switched {
    pub caption: String,
    pub saved: bool,
    /// Only of a setting that waits for the next start.
    pub running: Option<bool>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Listed<T> {
    /// Empty for the hit markers: their choices name themselves.
    pub caption: String,
    /// One a choice, in the order of the closed set.
    pub choices: Vec<String>,
    pub saved: T,
    /// Only of a setting that waits for the next start.
    pub running: Option<T>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Slid {
    pub caption: String,
    pub saved: Steps,
    pub scale: Scale,
    pub default: Steps,
    pub tip: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Languages {
    pub caption: String,
    /// The resource name and the language's own name, in the list's order.
    pub names: Vec<(String, String)>,
    pub saved: String,
    pub running: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Microphones {
    pub caption: String,
    /// The default device first, each with the name to show.
    pub devices: Vec<(Device, String)>,
    /// The saved device while it is there, else the default one.
    pub saved: Device,
}

/// A whole number as the game writes one: no sign but a minus, no leading
/// zeros, four digits.
fn number(text: &str) -> Reply<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let canonical = digits == "0" && digits == text || !digits.starts_with('0');
    if !canonical || digits.len() > 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fault::Argument);
    }
    text.parse().map_err(|_| Fault::Argument)
}

fn choice<T: Closed>(text: &str) -> Reply<T> {
    T::numbered(u32::try_from(number(text)?).map_err(|_| Fault::Argument)?)
}

fn on(text: &str) -> Reply<bool> {
    match text {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(Fault::Argument),
    }
}

impl<T: Closed> Listed<T> {
    fn parse(list: List, values: &[&str]) -> Reply<Self> {
        let [caption, saved, running, choices @ ..] = values else {
            return Err(Fault::Argument);
        };
        if choices.len() != T::ALL.len() {
            return Err(Fault::Argument);
        }
        let running = choice(running)?;
        Ok(Self {
            caption: (*caption).to_owned(),
            choices: choices.iter().map(|&text| text.to_owned()).collect(),
            saved: choice(saved)?,
            running: matches!(list.running(), Running::Said).then_some(running),
        })
    }
}

impl Switched {
    fn parse(switch: Switch, values: &[&str]) -> Reply<Self> {
        let (caption, saved, running) = match (switch.running(), values) {
            (Running::Unsaid, [caption, saved]) => (caption, saved, None),
            (Running::AtOnce, [caption, saved, running]) => {
                self::on(running)?;
                (caption, saved, None)
            }
            (Running::Said, [caption, saved, running]) => {
                (caption, saved, Some(self::on(running)?))
            }
            _ => return Err(Fault::Argument),
        };
        Ok(Self {
            caption: (*caption).to_owned(),
            saved: self::on(saved)?,
            running,
        })
    }
}

/// These come without the colon the menu's other sliders have.
fn with_colon(caption: &str) -> String {
    let colon = if caption.is_empty() || caption.ends_with(':') {
        ""
    } else {
        ":"
    };
    format!("{caption}{colon}")
}

impl Slid {
    fn parse(slider: Slider, values: &[&str]) -> Reply<Self> {
        let [caption, saved, least, most, rest @ ..] = values else {
            return Err(Fault::Argument);
        };
        let shape = slider.shape();
        let (default, tip) = match (&shape.tail, rest) {
            (Tail::Nothing, []) => (slider.own_default(), None),
            (Tail::Parts, [parts]) if number(parts)? == i32::from(shape.parts) => {
                (slider.own_default(), None)
            }
            (Tail::Default, [default]) => (Steps(number(default)?), None),
            (Tail::DefaultAndTip, [default, tip]) => {
                (Steps(number(default)?), Some((*tip).to_owned()))
            }
            _ => return Err(Fault::Argument),
        };
        let scale = Scale::new(
            Steps(number(least)?),
            Steps(number(most)?),
            shape.parts,
            shape.drag,
            shape.typed,
        )?;
        let saved = Steps(number(saved)?);
        if scale.hold(saved) != saved || scale.hold(default) != default {
            return Err(Fault::Argument);
        }
        let named_bare = matches!(shape.tail, Tail::Nothing | Tail::Parts);
        Ok(Self {
            caption: if named_bare {
                with_colon(caption)
            } else {
                (*caption).to_owned()
            },
            saved,
            scale,
            default,
            tip,
        })
    }
}

impl Languages {
    pub fn parse(values: &[&str]) -> Reply<Self> {
        // The second is the restart note, which `srp_hud_texts` has too.
        let [caption, _, saved, running, names @ ..] = values else {
            return Err(Fault::Argument);
        };
        let (pairs, []) = names.as_chunks::<2>() else {
            return Err(Fault::Argument);
        };
        let named = |name: &str| pairs.iter().filter(|pair| pair[0] == name).count();
        if named(saved) != 1
            || named(running) != 1
            || pairs
                .iter()
                .any(|[name, _]| name.is_empty() || named(name) != 1)
        {
            return Err(Fault::Argument);
        }
        Ok(Self {
            caption: (*caption).to_owned(),
            names: pairs
                .iter()
                .map(|[name, own]| ((*name).to_owned(), (*own).to_owned()))
                .collect(),
            saved: (*saved).to_owned(),
            running: (*running).to_owned(),
        })
    }
}

impl Microphones {
    pub fn parse(values: &[&str]) -> Reply<Self> {
        let [caption, default, saved, listed @ ..] = values else {
            return Err(Fault::Argument);
        };
        let (pairs, []) = listed.as_chunks::<2>() else {
            return Err(Fault::Argument);
        };
        let mut devices = vec![(Device::Default, (*default).to_owned())];
        for [id, name] in pairs {
            let device = Device::parse(id);
            if device == Device::Default {
                return Err(Fault::Argument);
            }
            devices.push((device, (*name).to_owned()));
        }
        let saved = Device::parse(saved);
        if !devices.iter().any(|(device, _)| *device == saved) {
            return Err(Fault::Argument);
        }
        Ok(Self {
            caption: (*caption).to_owned(),
            devices,
            saved,
        })
    }
}

fn named<T: Closed>(name: &str, wire: fn(T) -> &'static str) -> Option<T> {
    T::ALL.iter().copied().find(|&one| wire(one) == name)
}

impl Answer {
    /// `srp_check_option`: a switch or a list.
    pub fn check(values: &[&str]) -> Reply<Self> {
        let [name, values @ ..] = values else {
            return Err(Fault::Argument);
        };
        if let Some(switch) = named(name, Switch::wire) {
            return Ok(Self::Switch(switch, Switched::parse(switch, values)?));
        }
        let list = named(name, List::wire).ok_or(Fault::Argument)?;
        Ok(match list {
            List::HitMarkers => Self::HitMarkers(Listed::parse(list, values)?),
            List::Occlusion => Self::Occlusion(Listed::parse(list, values)?),
            List::FrameLimit => Self::FrameLimit(Listed::parse(list, values)?),
            List::RenderScale => Self::RenderScale(Listed::parse(list, values)?),
            List::Overlay => Self::Overlay(Listed::parse(list, values)?),
            List::ToneMapping => Self::ToneMapping(Listed::parse(list, values)?),
            List::Hdr if values == ["", "0", "0"] => Self::NoHdr,
            List::Hdr => Self::Hdr(Listed::parse(list, values)?),
        })
    }

    /// `srp_slider_option`.
    pub fn slider(values: &[&str]) -> Reply<Self> {
        let [name, values @ ..] = values else {
            return Err(Fault::Argument);
        };
        if *name == Name::Vertical.wire() {
            let [caption, saved] = values else {
                return Err(Fault::Argument);
            };
            return Ok(Self::Vertical {
                caption: (*caption).to_owned(),
                saved: Steps(number(saved)?),
            });
        }
        let slider = named(name, Slider::wire).ok_or(Fault::Argument)?;
        Ok(Self::Slider(slider, Slid::parse(slider, values)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFUSED: Reply<Answer> = Err(Fault::Argument);

    #[test]
    fn a_switch_says_what_runs_only_where_it_waits_for_a_restart() {
        let answer = |saved, running| {
            Ok(Answer::Switch(
                Switch::Borderless,
                Switched {
                    caption: "Borderless".into(),
                    saved,
                    running: Some(running),
                },
            ))
        };
        let parse = Answer::check;
        assert_eq!(
            parse(&["srp_borderless", "Borderless", "1", "0"]),
            answer(true, false)
        );
        assert_eq!(parse(&["srp_borderless", "Borderless", "1"]), REFUSED);
        assert_eq!(parse(&["srp_borderless", "Borderless", "2", "0"]), REFUSED);
        assert_eq!(parse(&["srp_borderless", "Borderless", "1", ""]), REFUSED);
        let Ok(Answer::Switch(Switch::LowLatency, latency)) =
            parse(&["srp_dxvk_low_latency", "Reduce input lag", "1", "0"])
        else {
            panic!()
        };
        assert_eq!((latency.saved, latency.running), (true, None));
        assert!(parse(&["srp_hide_scores", "Hide", "0"]).is_ok());
        assert_eq!(parse(&["srp_hide_scores", "Hide", "0", "0"]), REFUSED);
        assert_eq!(parse(&["srp_perf_collect", "Measure", "0"]), REFUSED);
        assert_eq!(parse(&[]), REFUSED);
    }

    #[test]
    fn a_list_comes_whole_or_not_at_all() {
        let limit = |saved, choices: &[&'static str]| {
            let mut values = vec!["srp_dxvk_frame_limit", "Frame limit", saved, "0"];
            values.extend(choices);
            Answer::check(&values)
        };
        let choices = ["Off", "60", "120", "144", "165", "240"];
        let Ok(Answer::FrameLimit(listed)) = limit("2", &choices) else {
            panic!()
        };
        assert_eq!(
            (listed.saved, listed.running),
            (FrameLimit::Fps120, Some(FrameLimit::Off))
        );
        assert_eq!(listed.choices, choices);
        assert_eq!(limit("2", &choices[..5]), REFUSED);
        for index in ["", "6", "-1", "+0", "00", "02", "1.0", " 1", "4294967296"] {
            assert_eq!(limit(index, &choices), REFUSED, "{index:?}");
        }
        assert_eq!(
            Answer::check(&["srp_hdr_output", "", "0", "0"]),
            Ok(Answer::NoHdr)
        );
        // Only HDR goes away, and only by that very answer.
        assert_eq!(Answer::check(&["srp_tone_mapping", "", "0", "0"]), REFUSED);
        assert_eq!(Answer::check(&["srp_hdr_output", "", "1", "0"]), REFUSED);
    }

    #[test]
    fn each_slider_has_its_own_steps_and_default() {
        let slid = |values: &[&str]| match Answer::slider(values) {
            Ok(Answer::Slider(slider, slid)) => (slider, slid),
            other => panic!("{other:?}"),
        };
        let (slider, fov) = slid(&["uro_fov", "World FOV", "75", "50", "100"]);
        assert_eq!((slider, fov.saved), (Slider::WorldFov, Steps(75)));
        assert_eq!(
            (fov.default, fov.caption.as_str()),
            (Steps(65), "World FOV:")
        );
        let (_, aimed) = slid(&["srp_weapon_fov_aimed", "Aimed:", "325", "200", "650", "10"]);
        assert_eq!(aimed.scale.units(aimed.saved), 32.5);
        assert_eq!(aimed.scale.dragged(32.7), Steps(325));
        assert_eq!(aimed.caption, "Aimed:");
        let (_, sight) = slid(&["srp_sight_distance", "Sight", "-12", "-20", "50", "1"]);
        assert_eq!((sight.saved, sight.default), (Steps(-12), Steps(0)));
        let (_, accel) = slid(&["srp_mouse_accel", "Accel", "5", "0", "20", "0", "+ faster"]);
        assert_eq!(accel.tip.as_deref(), Some("+ faster"));
        let (_, start) = slid(&["srp_mouse_accel_start", "Start", "0", "0", "2000", "0"]);
        assert_eq!(start.scale.typed(2.34), Steps(230));
        assert_eq!(start.scale.dragged(2.34), Steps(250));
        assert_eq!(
            Answer::slider(&["srp_mouse_vertical", "Vertical", "56"]),
            Ok(Answer::Vertical {
                caption: "Vertical".into(),
                saved: Steps(56)
            })
        );
        for wrong in [
            // Another number of steps to a unit than the slider is drawn with.
            &["srp_weapon_fov_aimed", "Aimed", "325", "200", "650", "100"][..],
            &["srp_mouse_aim", "Aim", "5", "10", "400", "100"],
            &["srp_mouse_aim", "Aim", "100", "10", "400"],
            &["srp_mouse_aim", "Aim", "100", "10", "400", "100", "tip"],
            &["srp_mouse_accel", "Accel", "5", "0", "20", "0"],
            &["uro_fov", "World FOV", "75", "100", "50"],
            &["uro_fov", "World FOV", "-0", "0", "50"],
            &["srp_mouse_vertical", "Vertical", "56", "1", "1000"],
            &["srp_mouse", "?", "1", "0", "2", "1"],
        ] {
            assert_eq!(Answer::slider(wrong), REFUSED, "{wrong:?}");
        }
    }

    #[test]
    fn saved_languages_and_devices_are_among_the_listed_ones() {
        let head = ["Language", "Applies after restart."];
        let languages = |rest: &[&'static str]| Languages::parse(&[&head[..], rest].concat());
        let two = ["english", "English", "polish", "Polski"];
        let parsed = languages(&[&["polish", "english"][..], &two].concat()).unwrap();
        assert_eq!(parsed.names[1], ("polish".into(), "Polski".into()));
        assert_eq!(parsed.saved, "polish");
        for wrong in [
            [&["czech", "english"][..], &two].concat(),
            [&["polish", "czech"][..], &two].concat(),
            [&["polish", "english"][..], &two[..3]].concat(),
            [&["polish", "polish"][..], &two[2..], &two[2..]].concat(),
            vec!["", "", "", ""],
        ] {
            assert_eq!(languages(&wrong), Err(Fault::Argument), "{wrong:?}");
        }

        let head = ["Microphone", "Default"];
        let devices = |rest: &[&'static str]| Microphones::parse(&[&head[..], rest].concat());
        let two = devices(&["{b}", "{a}", "Desk", "{b}", "Headset"]).unwrap();
        assert_eq!(two.saved, Device::Endpoint("{b}".into()));
        assert_eq!(two.devices[0], (Device::Default, "Default".into()));
        assert_eq!(two.devices.len(), 3);
        assert_eq!(devices(&[""]).unwrap().devices.len(), 1);
        for wrong in [
            &["{c}", "{a}", "Desk"][..],
            &["", "{a}"],
            &["", "", "?"],
            &[],
        ] {
            assert_eq!(devices(wrong), Err(Fault::Argument), "{wrong:?}");
        }
    }
}
