//! The 45 rows of the game's own options, by page and by the number the
//! game gives them there, and what the game says of one. The table is the
//! constructor at 0x262300 with the rows our patches add at a page's end
//! or give a variable to (19, 58, 66, 88, 144).
#![forbid(unsafe_code)]
use super::scale::{Place, Scale, Steps, closed};
use crate::Value as Raw;
use ui_model::{Fault, Reply};

closed! {
    /// The pages, numbered as the game's options tabs.
    Tab { Gameplay, Controls, Graphics, Sound }

    Check {
        FriendInvites,
        FriendNotices,
        SwearFilter,
        MessagesFromFriends,
        HideChat,
        NoVoiceChat,
        StaticCrosshair,
        StaticMinimap,
        /// Shown the other way round, as "Hide quests".
        QuestProgress,
        TorrentSeeding,
        KillMarker,
        Statistics,
        InvertMouse,
        Fullscreen,
        VerticalSync,
        Microphone,
        PushToTalk,
    }

    List {
        CrosshairType,
        MinimapPosition,
        UploadRate,
        Monitor,
        Resolution,
        Antialiasing,
        Filtering,
        Preset,
        Textures,
        Geometry,
        Shadows,
        Lighting,
        Shaders,
        Decorations,
        PostProcess,
        AmbientOcclusion,
        Particles,
        MotionBlur,
        DistanceDetail,
    }

    Slider {
        QuestOpacity,
        Sensitivity,
        Gamma,
        /// Names no variable of the game. Ours is `ours::Slider::WorldFov`.
        Fov,
        TotalVolume,
        GameVolume,
        MusicVolume,
        VoiceVolume,
        MicrophoneGain,
    }

    /// The choices of `List::Preset`.
    Preset { Minimum, Low, Medium, High, Ultra, Custom }

    /// The choices of `List::Antialiasing` (patch 439).
    Antialiasing { Off, Fxaa, Smaa, SmaaT2x, Taa }

    /// The choices of `List::Lighting` (patch 344).
    Lighting { Low, Medium, High }

    /// The choices of `List::PostProcess`.
    PostProcess { Minimum, Low, Medium, High }
}

impl Check {
    /// What the box shows for the game's value, and the value for what the
    /// box shows.
    pub fn flip(self, on: bool) -> bool {
        on != (self == Self::QuestProgress)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Row {
    Check(Check),
    List(List),
    Slider(Slider),
}

const GAMEPLAY: [Row; 16] = {
    use Check::*;
    use List::*;
    use Row as R;
    [
        R::Check(FriendInvites),
        R::Check(FriendNotices),
        R::Check(SwearFilter),
        R::Check(MessagesFromFriends),
        R::Check(HideChat),
        R::Check(NoVoiceChat),
        R::List(CrosshairType),
        R::Check(StaticCrosshair),
        R::Check(StaticMinimap),
        R::List(MinimapPosition),
        R::Check(QuestProgress),
        R::Slider(Slider::QuestOpacity),
        R::Check(TorrentSeeding),
        R::List(UploadRate),
        R::Check(KillMarker),
        R::Check(Statistics),
    ]
};

const CONTROLS: [Row; 2] = [
    Row::Check(Check::InvertMouse),
    Row::Slider(Slider::Sensitivity),
];

const GRAPHICS: [Row; 20] = {
    use List::*;
    use Row as R;
    [
        R::List(Monitor),
        R::List(Resolution),
        R::Check(Check::Fullscreen),
        R::Check(Check::VerticalSync),
        R::List(Antialiasing),
        R::List(Filtering),
        R::Slider(Slider::Gamma),
        R::Slider(Slider::Fov),
        R::List(Preset),
        R::List(Textures),
        R::List(Geometry),
        R::List(Shadows),
        R::List(Lighting),
        R::List(Shaders),
        R::List(Decorations),
        R::List(PostProcess),
        R::List(AmbientOcclusion),
        R::List(Particles),
        R::List(MotionBlur),
        R::List(DistanceDetail),
    ]
};

const SOUND: [Row; 7] = {
    use Slider::*;
    [
        Row::Slider(TotalVolume),
        Row::Slider(GameVolume),
        Row::Slider(MusicVolume),
        Row::Slider(VoiceVolume),
        Row::Check(Check::Microphone),
        Row::Slider(MicrophoneGain),
        Row::Check(Check::PushToTalk),
    ]
};

impl Tab {
    /// Its rows in the order of their numbers.
    pub fn rows(self) -> &'static [Row] {
        match self {
            Self::Gameplay => &GAMEPLAY,
            Self::Controls => &CONTROLS,
            Self::Graphics => &GRAPHICS,
            Self::Sound => &SOUND,
        }
    }
}

/// A row and a value of it, in the game's own sense.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Value {
    Check(Check, bool),
    List(List, Place),
    Slider(Slider, Steps),
}

/// The parts of a unit every slider of the game is kept in.
const HUNDREDTHS: u16 = 100;

fn hundredths(raw: &Raw) -> Reply<Steps> {
    match raw {
        // The game's floats are 32 bits wide: 0.05 comes as 0.0500000007.
        Raw::Number(n) if n.abs() < 1e6 => {
            Ok(Steps((n * f64::from(HUNDREDTHS) + 0.5).floor() as i32))
        }
        _ => Err(Fault::Argument),
    }
}

impl Value {
    pub fn parse(row: Row, raw: &Raw) -> Reply<Self> {
        match (row, raw) {
            (Row::Check(row), Raw::Bool(on)) => Ok(Self::Check(row, *on)),
            (Row::List(row), Raw::Number(_)) => {
                Ok(Self::List(row, Place(super::message::uint(raw)?)))
            }
            (Row::Slider(row), Raw::Number(_)) => Ok(Self::Slider(row, hundredths(raw)?)),
            _ => Err(Fault::Argument),
        }
    }

    pub fn row(self) -> Row {
        match self {
            Self::Check(row, _) => Row::Check(row),
            Self::List(row, _) => Row::List(row),
            Self::Slider(row, _) => Row::Slider(row),
        }
    }

    pub fn wire(self) -> Raw {
        match self {
            Self::Check(_, on) => Raw::Bool(on),
            Self::List(_, Place(place)) => Raw::from(place),
            Self::Slider(_, Steps(n)) => Raw::Number(f64::from(n) / f64::from(HUNDREDTHS)),
        }
    }
}

/// How a row's change reaches the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Setter {
    /// The function the game gave the row, by its number in the host.
    Function(u32),
    /// A menu that only runs beside the game's own has no functions, and
    /// every change of it is taken as it is.
    Preview,
}

/// What a kind of row has besides its caption.
pub(super) trait Kind {
    type Value: Copy + PartialEq;
    /// The value the control can really take.
    fn hold(&self, value: Self::Value) -> Self::Value;
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Tick;

impl Kind for Tick {
    type Value = bool;
    fn hold(&self, on: bool) -> bool {
        on
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Choices(pub Vec<String>);

impl Kind for Choices {
    type Value = Place;
    /// A place past the list is its last choice: `button_default_video`
    /// sends 4 for every quality row, whatever the row's length.
    fn hold(&self, Place(place): Place) -> Place {
        Place(place.min((self.0.len() as u32).saturating_sub(1)))
    }
}

impl Kind for Scale {
    type Value = Steps;
    fn hold(&self, steps: Steps) -> Steps {
        Scale::hold(*self, steps)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct About<K> {
    pub caption: String,
    pub setter: Setter,
    pub kind: K,
}

/// A row as `set_settings` describes it.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Described {
    Check(Check, About<Tick>),
    List(List, About<Choices>),
    Slider(Slider, About<Scale>),
}

impl Described {
    pub fn parse(row: Row, raw: &Raw) -> Reply<Self> {
        let Raw::Object(fields) = raw else {
            return Err(Fault::Argument);
        };
        let caption = match fields.get("label") {
            Some(Raw::String(caption)) => caption.clone(),
            _ => return Err(Fault::Argument),
        };
        let setter = match fields.get("setter") {
            Some(Raw::Bool(true)) => Setter::Preview,
            Some(number) => Setter::Function(super::message::uint(number)?),
            None => return Err(Fault::Argument),
        };
        Ok(match (row, fields.get("dataProvider")) {
            (Row::Check(row), None) => Self::Check(
                row,
                About {
                    caption,
                    setter,
                    kind: Tick,
                },
            ),
            (Row::List(row), Some(choices)) => Self::List(
                row,
                About {
                    caption,
                    setter,
                    kind: Choices(super::message::texts(choices)?),
                },
            ),
            (Row::Slider(row), Some(Raw::Object(range))) => {
                let part = |name| hundredths(range.get(name).ok_or(Fault::Argument)?);
                let every = u16::try_from(part("snapInterval")?.0).map_err(|_| Fault::Argument)?;
                Self::Slider(
                    row,
                    About {
                        caption,
                        setter,
                        kind: Scale::new(part("minimum")?, part("maximum")?, HUNDREDTHS, every, 1)?,
                    },
                )
            }
            _ => return Err(Fault::Argument),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::scale::Closed;
    use super::*;

    #[test]
    fn every_row_has_one_number_on_one_page() {
        let mut checks = vec![];
        let mut lists = vec![];
        let mut sliders = vec![];
        for tab in Tab::ALL {
            for row in tab.rows() {
                match *row {
                    Row::Check(row) => checks.push(row),
                    Row::List(row) => lists.push(row),
                    Row::Slider(row) => sliders.push(row),
                }
            }
        }
        assert_eq!(checks.len() + lists.len() + sliders.len(), 45);
        assert_eq!(checks, Check::ALL);
        assert_eq!(lists, List::ALL);
        assert_eq!(sliders, Slider::ALL);
        // The places of the rows other code of the game names by number.
        assert_eq!(GRAPHICS[1], Row::List(List::Resolution));
        assert_eq!(GRAPHICS[8], Row::List(List::Preset));
        assert_eq!(GRAPHICS[18], Row::List(List::MotionBlur));
        assert_eq!(GAMEPLAY[10], Row::Check(Check::QuestProgress));
    }

    #[test]
    fn a_value_has_the_type_of_its_row() {
        let parse = |row, raw: Raw| Value::parse(row, &raw);
        let mouse = Row::Slider(Slider::Sensitivity);
        // 0.05 through one of the game's floats and back.
        let game = f64::from(0.05_f64 as f32);
        assert_eq!(
            parse(mouse, game.into()),
            Ok(Value::Slider(Slider::Sensitivity, Steps(5)))
        );
        assert_eq!(
            Value::Slider(Slider::Sensitivity, Steps(5)).wire(),
            Raw::Number(0.05)
        );
        let hide = Row::Check(Check::HideChat);
        assert_eq!(
            parse(hide, true.into()),
            Ok(Value::Check(Check::HideChat, true))
        );
        for (row, raw) in [
            (hide, 1u32.into()),
            (Row::List(List::Preset), true.into()),
            (Row::List(List::Preset), 1.5.into()),
            (Row::List(List::Preset), (-1.).into()),
            (mouse, f64::NAN.into()),
            (mouse, "1".into()),
        ] {
            assert_eq!(parse(row, raw), Err(Fault::Argument));
        }
    }

    #[test]
    fn only_quest_progress_is_shown_the_other_way_round() {
        assert!(!Check::QuestProgress.flip(true) && Check::QuestProgress.flip(false));
        assert!(Check::HideChat.flip(true) && !Check::HideChat.flip(false));
    }
}
