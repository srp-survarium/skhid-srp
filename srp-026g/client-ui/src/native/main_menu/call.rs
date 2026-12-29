//! The menu's calls to the game: 58 names, each with the one shape of
//! arguments its receiver reads. The game's own calls read a number without
//! looking at its type, ours take one text or nothing.
#![forbid(unsafe_code)]
use super::{
    keys::{Action, Code},
    ours::{self, Device, List, Name, Slider, Switch},
    scale::{Closed, Place, Steps, closed},
    stock::{self, Setter, Tab},
};
use crate::Value;
use ui_model::{Fault, Reply};

closed! {
    Sound { Click, Hover, Message }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Call {
    /// Resume, or Esc with nothing open.
    Resume,
    LeaveMatch,
    ExitToSystem,
    Sound(Sound),
    /// A page is about to be shown. The game reads the monitors for
    /// Graphics, and patch 66 ends a microphone test.
    Page(Tab),
    /// A row's change, at once and not on Apply. It is the only call with an
    /// answer of its own, the value the game took: `Set::took`.
    Set(Set),
    Accept(Tab),
    Cancel(Tab),
    DefaultVideo,
    DefaultControls,
    Ask(Question),
    /// A setting of ours, saved and put in effect.
    Save(ours::Value),
    /// The device used from now on without being saved, or again the saved
    /// one.
    UseMicrophone(Option<Device>),
    /// Starts or stops the test, at the voice volume as it stands.
    TestMicrophone(u32),
    StopMicrophoneTest,
    /// The game waits for a key of this action, and takes its cursor away.
    WaitForKey(Action),
    /// The answers to "already used".
    MoveKey,
    LeaveKey,
    WaitForHold(Action),
    StopHoldWait,
    BindHold(Action, Code),
    MoveHold(Action, Code),
    UnbindHold(Action),
}

/// A stock row's change, by the function the game gave the row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Set {
    pub function: u32,
    pub value: stock::Value,
}

impl Set {
    pub fn new(setter: Setter, value: stock::Value) -> Option<Self> {
        match setter {
            Setter::Function(function) => Some(Self { function, value }),
            Setter::Preview => None,
        }
    }

    /// The value the game took, which is the call's own answer.
    pub fn took(self, answer: &Value) -> Reply<Took> {
        use stock::Value::{Check, List, Slider};
        match (self.value, stock::Value::parse(self.value.row(), answer)?) {
            (Check(row, asked), Check(_, took)) => Ok(Took::Check(row, Taken { asked, took })),
            (List(row, asked), List(_, took)) => Ok(Took::List(row, Taken { asked, took })),
            (Slider(row, asked), Slider(_, took)) => Ok(Took::Slider(row, Taken { asked, took })),
            _ => Err(Fault::Argument),
        }
    }
}

/// The game's answer to a `Set`. It carries what was asked, so that one
/// that comes after a newer pick of the row is known for old.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Took {
    Check(stock::Check, Taken<bool>),
    List(stock::List, Taken<Place>),
    Slider(stock::Slider, Taken<Steps>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Taken<T> {
    pub asked: T,
    pub took: T,
}

/// What is asked by a name alone. The answer is a message.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Question {
    Setting(Name),
    HudTexts,
    WeaponTexts,
    Keys,
    MicrophoneTest,
}

impl Question {
    fn wire(self) -> &'static str {
        match self {
            Self::Setting(name) => name.wire(),
            Self::HudTexts => "srp_hud_texts",
            Self::WeaponTexts => "srp_weapon_view_texts",
            Self::Keys => "srp_keys",
            Self::MicrophoneTest => "srp_mic_test",
        }
    }

    /// These two lists stand among the game's own rows, and are asked for
    /// once those are there.
    pub fn follows_the_rows(self) -> bool {
        matches!(
            self,
            Self::Setting(Name::List(List::HitMarkers) | Name::Switch(Switch::HideCrosshair))
        )
    }

    /// What a page asks each time it is bound, in the old movie's order.
    pub fn of_page(tab: Tab) -> &'static [Self] {
        use Question::{HudTexts, MicrophoneTest, Setting, WeaponTexts};
        const fn switch(switch: Switch) -> Question {
            Setting(Name::Switch(switch))
        }
        const fn list(list: List) -> Question {
            Setting(Name::List(list))
        }
        const fn slider(slider: Slider) -> Question {
            Setting(Name::Slider(slider))
        }
        const GAMEPLAY: &[Question] = &[
            switch(Switch::HideScores),
            switch(Switch::MapNames),
            switch(Switch::MinimapNames),
            HudTexts,
            switch(Switch::TankAutostart),
            slider(Slider::WorldFov),
            WeaponTexts,
            switch(Switch::WeaponAtWorldFov),
            slider(Slider::WeaponHip),
            slider(Slider::WeaponAimed),
            slider(Slider::WeaponScope),
            slider(Slider::SightDistance),
            Setting(Name::Language),
            list(List::HitMarkers),
            switch(Switch::HideCrosshair),
        ];
        const CONTROLS: &[Question] = &[
            switch(Switch::LockVertical),
            Setting(Name::Vertical),
            slider(Slider::HoldTime),
            slider(Slider::AimSensitivity),
            slider(Slider::ScopeSensitivity),
            slider(Slider::Acceleration),
            slider(Slider::AccelerationStart),
            slider(Slider::AccelerationLimit),
        ];
        const GRAPHICS: &[Question] = &[
            switch(Switch::PerformanceReadout),
            switch(Switch::LowLatency),
            switch(Switch::Vulkan),
            list(List::Overlay),
            switch(Switch::TearFree),
            switch(Switch::DedicatedGpu),
            list(List::FrameLimit),
            list(List::RenderScale),
            list(List::Occlusion),
            switch(Switch::Borderless),
            HudTexts,
            switch(Switch::SunContact),
            switch(Switch::SpecularAa),
            switch(Switch::WideBloom),
            switch(Switch::SmoothReflections),
            list(List::ToneMapping),
            list(List::Hdr),
        ];
        const SOUND: &[Question] = &[MicrophoneTest, Setting(Name::Microphone)];
        match tab {
            Tab::Gameplay => GAMEPLAY,
            Tab::Controls => CONTROLS,
            Tab::Graphics => GRAPHICS,
            Tab::Sound => SOUND,
        }
    }
}

impl Call {
    /// The name and the arguments the game expects.
    pub fn wire(&self) -> (&'static str, Vec<Value>) {
        let text = |text: String| vec![Value::String(text)];
        let hold = |Action(action): &Action, Code(code): &Code| text(format!("{action} {code}"));
        match self {
            Self::Resume => ("menu_button", vec!["back".into()]),
            Self::LeaveMatch => ("menu_button", vec!["leave_match".into()]),
            Self::ExitToSystem => ("menu_button", vec!["exit_to_os".into()]),
            Self::Sound(sound) => (
                "sound_play",
                vec![Value::from(match sound {
                    Sound::Click => 0u32,
                    Sound::Hover => 1,
                    Sound::Message => 13,
                })],
            ),
            Self::Page(tab) => ("options_tab_changed", vec![tab.number().into()]),
            Self::Set(Set { function, value }) => {
                ("skhidSetting", vec![(*function).into(), value.wire()])
            }
            Self::Accept(tab) => ("accept_changes", vec![tab.number().into()]),
            Self::Cancel(tab) => ("cancel_changes", vec![tab.number().into()]),
            Self::DefaultVideo => ("button_default_video", vec![]),
            Self::DefaultControls => ("button_default_controls", vec![]),
            Self::Ask(question) => (question.wire(), vec![]),
            Self::Save(value) => (value.name().wire(), text(value.wire())),
            Self::UseMicrophone(None) => ("srp_microphone_use", vec![]),
            Self::UseMicrophone(Some(device)) => {
                ("srp_microphone_use", text(device.wire().to_owned()))
            }
            Self::TestMicrophone(volume) => ("srp_mic_test", text(volume.to_string())),
            Self::StopMicrophoneTest => ("srp_mic_test", text("stop".to_owned())),
            Self::WaitForKey(Action(action)) => ("start_bind_key", vec![(*action).into()]),
            Self::MoveKey => ("reassign_ok_clicked", vec![]),
            Self::LeaveKey => ("reassign_cancel_clicked", vec![]),
            Self::WaitForHold(Action(action)) => ("srp_hold_wait", text(action.to_string())),
            Self::StopHoldWait => ("srp_hold_wait", text(String::new())),
            Self::BindHold(action, code) => ("srp_bind_hold", hold(action, code)),
            Self::MoveHold(action, code) => ("srp_move_hold", hold(action, code)),
            Self::UnbindHold(Action(action)) => ("srp_unbind_hold", text(action.to_string())),
        }
    }
}

/// Every call, with an example of each argument it takes.
#[cfg(test)]
pub(crate) fn wires() -> Vec<(&'static str, Vec<Value>)> {
    use ours::Value as Ours;
    let jump = Action(4);
    let mut calls = vec![
        Call::Resume,
        Call::LeaveMatch,
        Call::ExitToSystem,
        Call::DefaultVideo,
        Call::DefaultControls,
        Call::UseMicrophone(None),
        Call::UseMicrophone(Some(Device::Default)),
        Call::UseMicrophone(Some(Device::Endpoint("{0.0.1.00000000}".into()))),
        Call::TestMicrophone(80),
        Call::StopMicrophoneTest,
        Call::WaitForKey(jump),
        Call::MoveKey,
        Call::LeaveKey,
        Call::WaitForHold(jump),
        Call::StopHoldWait,
        Call::BindHold(jump, Code(57)),
        Call::MoveHold(jump, Code(57)),
        Call::UnbindHold(jump),
        Call::Ask(Question::Keys),
        Call::Save(Ours::HitMarkers(ours::HitMarkers::Hidden)),
        Call::Save(Ours::Occlusion(ours::Occlusion::Fast)),
        Call::Save(Ours::FrameLimit(ours::FrameLimit::Fps240)),
        Call::Save(Ours::RenderScale(ours::RenderScale::Percent67)),
        Call::Save(Ours::Overlay(ours::Overlay::Full)),
        Call::Save(Ours::ToneMapping(ours::ToneMapping::Filmic)),
        Call::Save(Ours::Hdr(ours::Hdr::White200)),
        Call::Save(Ours::Vertical(Steps(56))),
        Call::Save(Ours::Language("ukrainian".into())),
        Call::Save(Ours::Microphone(Device::Default)),
    ];
    calls.extend(Sound::ALL.iter().map(|&sound| Call::Sound(sound)));
    for &tab in Tab::ALL {
        calls.extend([Call::Page(tab), Call::Accept(tab), Call::Cancel(tab)]);
        calls.extend(Question::of_page(tab).iter().map(|&q| Call::Ask(q)));
    }
    for value in [
        stock::Value::Check(stock::Check::HideChat, true),
        stock::Value::List(stock::List::Preset, Place(5)),
        stock::Value::Slider(stock::Slider::Gamma, Steps(150)),
    ] {
        calls.push(Call::Set(Set { function: 4, value }));
    }
    let switches = Switch::ALL.iter();
    calls.extend(switches.map(|&switch| Call::Save(Ours::Switch(switch, true))));
    let sliders = Slider::ALL.iter();
    calls.extend(sliders.map(|&slider| Call::Save(Ours::Slider(slider, Steps(-12)))));
    calls.iter().map(Call::wire).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_calls_have_58_names() {
        let names: BTreeSet<_> = wires().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), 58, "{names:?}");
    }

    #[test]
    fn each_argument_is_what_its_receiver_reads() {
        let wire = |call: Call| call.wire();
        let texts = |name, text: &str| (name, vec![Value::from(text)]);
        assert_eq!(
            wire(Call::Sound(Sound::Message)),
            ("sound_play", vec![13u32.into()])
        );
        assert_eq!(
            wire(Call::Accept(Tab::Graphics)),
            ("accept_changes", vec![2u32.into()])
        );
        let set = |value| {
            wire(Call::Set(Set {
                function: 21,
                value,
            }))
        };
        assert_eq!(
            set(stock::Value::Check(stock::Check::Fullscreen, false)),
            ("skhidSetting", vec![21u32.into(), false.into()])
        );
        assert_eq!(
            set(stock::Value::Slider(stock::Slider::Gamma, Steps(125))),
            ("skhidSetting", vec![21u32.into(), 1.25.into()])
        );
        let save = |value| wire(Call::Save(value));
        assert_eq!(
            save(ours::Value::Switch(Switch::TearFree, true)),
            texts("srp_dxvk_tear_free", "1")
        );
        assert_eq!(
            save(ours::Value::Occlusion(ours::Occlusion::Fast)),
            texts("srp_occlusion", "1")
        );
        assert_eq!(
            save(ours::Value::Slider(Slider::SightDistance, Steps(-12))),
            texts("srp_sight_distance", "-12")
        );
        assert_eq!(
            wire(Call::BindHold(Action(32), Code(34))),
            texts("srp_bind_hold", "32 34")
        );
        assert_eq!(wire(Call::StopHoldWait), texts("srp_hold_wait", ""));
        // Without an argument the saved device, with "" the default one.
        assert_eq!(
            wire(Call::UseMicrophone(None)),
            ("srp_microphone_use", vec![])
        );
        assert_eq!(
            wire(Call::UseMicrophone(Some(Device::Default))),
            texts("srp_microphone_use", "")
        );
    }

    #[test]
    fn an_answer_has_the_type_of_what_was_set() {
        let value = stock::Value::List(stock::List::Preset, Place(4));
        let set = Set::new(Setter::Function(40), value).unwrap();
        let (asked, took) = (Place(4), Place(5));
        assert_eq!(
            set.took(&5u32.into()),
            Ok(Took::List(stock::List::Preset, Taken { asked, took }))
        );
        assert_eq!(set.took(&true.into()), Err(Fault::Argument));
        assert_eq!(set.took(&Value::Undefined), Err(Fault::Argument));
        assert_eq!(Set::new(Setter::Preview, value), None);
    }
}
