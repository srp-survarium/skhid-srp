//! The words the game gives the menu in the running language: the captions
//! by name, once when the movie loads, and the texts of our own rows.
#![forbid(unsafe_code)]
use super::scale::{Closed, closed};
use std::{borrow::Cow, collections::BTreeMap};
use ui_model::{Fault, Reply};

closed! {
    /// The captions of `set_labels` a part of the menu shows.
    Caption {
        Settings,
        Apply,
        Exit,
        Cancel,
        Ok,
        Gameplay,
        Controls,
        Graphics,
        Sound,
        ApplyChanges,
        LeaveMatch,
        LeaveMatchYes,
        LeaveMatchNo,
        ExitGame,
        ExitGameYes,
        ExitGameNo,
        PressKey,
        Friends,
        LobbyKeys,
        OtherKeys,
        Volumes,
        VoiceChat,
        DefaultControls,
        DefaultVideo,
        OptimalVideo,
    }

    /// What a tip explains, in the order of `srp_hud_texts` 10 to 14 and
    /// 21 to 39.
    Hint {
        FrameLimit,
        Overlay,
        LowLatency,
        TearFree,
        DedicatedGpu,
        Borderless,
        VerticalSync,
        Resolution,
        Fullscreen,
        Antialiasing,
        Preset,
        Shadows,
        Lighting,
        Shaders,
        PostProcess,
        AmbientOcclusion,
        Particles,
        MotionBlur,
        DistanceDetail,
        Filtering,
        Renderer,
        PerformanceReadout,
        RenderScale,
        OcclusionCulling,
    }
}

impl Caption {
    fn wire(self) -> &'static str {
        match self {
            Self::Settings => "settings_label",
            Self::Apply => "button_apply",
            Self::Exit => "button_exit",
            Self::Cancel => "button_cancel",
            Self::Ok => "button_ok",
            Self::Gameplay => "gameplay_options_type",
            Self::Controls => "controllers_options_type",
            Self::Graphics => "video_options_type",
            Self::Sound => "sound_options_type",
            Self::ApplyChanges => "apply_changes_msg",
            Self::LeaveMatch => "exit_match_confirm_text",
            Self::LeaveMatchYes => "exit_match_confirm_accept",
            Self::LeaveMatchNo => "exit_match_confirm_cancel",
            Self::ExitGame => "exit_game_confirm_text",
            Self::ExitGameYes => "exit_game_confirm_accept",
            Self::ExitGameNo => "exit_game_confirm_cancel",
            Self::PressKey => "bind_text",
            Self::Friends => "s_friends",
            Self::LobbyKeys => "s_lobby",
            Self::OtherKeys => "s_game",
            Self::Volumes => "s_sound_volume",
            Self::VoiceChat => "s_voice_chat",
            Self::DefaultControls => "button_default_controls",
            Self::DefaultVideo => "button_default_video",
            Self::OptimalVideo => "button_optimal_video",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Captions(BTreeMap<Caption, String>);

impl Captions {
    /// The game's list has names of its own that no part of the menu shows.
    pub fn new(rows: impl IntoIterator<Item = (String, String)>) -> Self {
        Self(
            rows.into_iter()
                .filter_map(|(name, text)| {
                    let caption = Caption::ALL.iter().find(|one| one.wire() == name)?;
                    Some((*caption, text))
                })
                .collect(),
        )
    }

    /// A caption the game did not give reads as its name.
    pub fn get(&self, caption: Caption) -> Cow<'_, str> {
        match self.0.get(&caption) {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(format!("#{}", caption.wire())),
        }
    }
}

/// An extra effect's explanation.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Effect {
    pub what: String,
    pub gain: String,
    pub cost: String,
    /// When a change of it is felt.
    pub applies: String,
}

/// `srp_hud_texts`: the words of our rows, 57 of them in one order (patch
/// 83's `TEXTS`).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct HudTexts {
    pub hud: String,
    pub hide_quests: String,
    /// Dynamic, static, hidden.
    pub crosshairs: [String; 3],
    pub static_minimap: String,
    /// DirectX 11, Vulkan.
    pub renderers: [String; 2],
    pub after_restart: String,
    pub vulkan_options: String,
    /// The button of the Bindings window and its title.
    pub bindings: String,
    pub key_kinds: [String; 5],
    hints: Vec<String>,
    /// In the order of the six effects' switches and lists.
    pub effects: [Effect; 6],
    pub extra_effects: String,
    pub back: String,
    pub off: String,
    pub on: String,
    /// "Needs %1$s: %2$s."
    needs: String,
}

fn next<'a>(texts: &mut impl Iterator<Item = &'a str>) -> Reply<String> {
    texts.next().map(str::to_owned).ok_or(Fault::Argument)
}

fn several<'a, const N: usize>(texts: &mut impl Iterator<Item = &'a str>) -> Reply<[String; N]> {
    let taken = texts.take(N).map(str::to_owned).collect::<Vec<_>>();
    taken.try_into().map_err(|_| Fault::Argument)
}

impl HudTexts {
    pub fn parse(values: &[&str]) -> Reply<Self> {
        if values.len() != 57 {
            return Err(Fault::Argument);
        }
        let texts = &mut values.iter().copied();
        let hud = next(texts)?;
        let hide_quests = next(texts)?;
        let crosshairs = several(texts)?;
        let static_minimap = next(texts)?;
        let renderers = several(texts)?;
        let after_restart = next(texts)?;
        let vulkan_options = next(texts)?;
        let vulkan_hints: [String; 5] = several(texts)?;
        let bindings = next(texts)?;
        let key_kinds = several(texts)?;
        let other_hints: [String; 19] = several(texts)?;
        let explained: [String; 6] = several(texts)?;
        let [extra_effects, back, off, on] = several(texts)?;
        let applies: [String; 6] = several(texts)?;
        let effects = explained
            .iter()
            .zip(applies)
            .map(|(text, applies)| Effect::parse(text, applies))
            .collect::<Reply<Vec<_>>>()?;
        Ok(Self {
            hud,
            hide_quests,
            crosshairs,
            static_minimap,
            renderers,
            after_restart,
            vulkan_options,
            bindings,
            key_kinds,
            hints: vulkan_hints.into_iter().chain(other_hints).collect(),
            effects: effects.try_into().map_err(|_| Fault::Argument)?,
            extra_effects,
            back,
            off,
            on,
            needs: next(texts)?,
        })
    }

    pub fn hint(&self, hint: Hint) -> &str {
        &self.hints[hint.number() as usize]
    }

    /// "Needs Lighting: High."
    pub fn needs(&self, row: &str, choices: &[&str]) -> String {
        self.needs
            .replace("%1$s", row)
            .replace("%2$s", &choices.join(" / "))
    }
}

impl Effect {
    /// Three lines: what it does, "+ gain", "- cost". Tone mapping has a
    /// fourth, about 0.11's maps, which the old movie never showed either.
    fn parse(text: &str, applies: String) -> Reply<Self> {
        let mut lines = text.split('\n');
        let mut line = |sign: &str| {
            let line = lines.next().ok_or(Fault::Argument)?;
            Ok(line.strip_prefix(sign).unwrap_or(line).to_owned())
        };
        Ok(Self {
            what: line("")?,
            gain: line("+ ")?,
            cost: line("- ")?,
            applies,
        })
    }
}

/// `srp_weapon_view_texts`.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct WeaponTexts {
    pub title: String,
    pub distance_note: String,
    centimetres: String,
    /// Hip, iron sights, red dot, scope.
    pub views: [String; 4],
    pub defaults: String,
    pub close: String,
}

impl WeaponTexts {
    pub fn parse(values: &[&str]) -> Reply<Self> {
        let [title, note, centimetres, views @ .., defaults, close] = values else {
            return Err(Fault::Argument);
        };
        if !centimetres.contains("%1$s") {
            return Err(Fault::Argument);
        }
        let views: &[&str; 4] = views.try_into().map_err(|_| Fault::Argument)?;
        Ok(Self {
            title: (*title).to_owned(),
            distance_note: (*note).to_owned(),
            centimetres: (*centimetres).to_owned(),
            views: views.map(str::to_owned),
            defaults: (*defaults).to_owned(),
            close: (*close).to_owned(),
        })
    }

    /// "-12 cm".
    pub fn centimetres(&self, distance: f64) -> String {
        self.centimetres.replace("%1$s", &distance.to_string())
    }
}

#[cfg(test)]
pub(super) fn hud_texts() -> Vec<String> {
    let mut texts: Vec<String> = (0..57).map(|i| format!("Label {i}")).collect();
    for effect in &mut texts[40..46] {
        *effect = format!("{effect}\n+ gain\n- cost");
    }
    texts[56] = "Needs %1$s: %2$s.".into();
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_text_of_ours_has_its_place() {
        let mut raw = hud_texts();
        raw[44].push_str("\nOn (v0.11) maps");
        let values: Vec<&str> = raw.iter().map(String::as_str).collect();
        let texts = HudTexts::parse(&values).unwrap();
        assert_eq!(texts.crosshairs[2], "Label 4");
        assert_eq!(texts.renderers[1], "Label 7");
        assert_eq!(texts.after_restart, "Label 8");
        assert_eq!(texts.hint(Hint::FrameLimit), "Label 10");
        assert_eq!(texts.hint(Hint::DedicatedGpu), "Label 14");
        assert_eq!(texts.bindings, "Label 15");
        assert_eq!(texts.key_kinds[4], "Label 20");
        assert_eq!(texts.hint(Hint::Borderless), "Label 21");
        assert_eq!(texts.hint(Hint::OcclusionCulling), "Label 39");
        let tone = &texts.effects[4];
        assert_eq!(
            (tone.what.as_str(), tone.gain.as_str(), tone.cost.as_str()),
            ("Label 44", "gain", "cost")
        );
        assert_eq!(tone.applies, "Label 54");
        assert_eq!(
            (texts.off.as_str(), texts.on.as_str()),
            ("Label 48", "Label 49")
        );
        assert_eq!(texts.needs("Lighting", &["High"]), "Needs Lighting: High.");
        // The lists of older executables are not taken for this one.
        for short in [0, 15, 21, 56] {
            assert_eq!(HudTexts::parse(&values[..short]), Err(Fault::Argument));
        }
        let mut wrong = values.clone();
        wrong[40] = "one line";
        assert_eq!(HudTexts::parse(&wrong), Err(Fault::Argument));
    }

    #[test]
    fn a_caption_the_game_leaves_out_reads_as_its_name() {
        let rows = [("button_apply", "Apply"), ("s_cross", "Crosshair:")];
        let captions = Captions::new(rows.map(|(a, b)| (a.to_owned(), b.to_owned())));
        assert_eq!(captions.get(Caption::Apply), "Apply");
        assert_eq!(captions.get(Caption::Exit), "#button_exit");
    }

    #[test]
    fn the_weapon_window_has_nine_texts_and_a_unit_with_room_for_a_number() {
        let values = [
            "Weapon view",
            "+ farther",
            "%1$s cm",
            "Hip",
            "Iron",
            "Dot",
            "Scope",
            "Default",
            "Close",
        ];
        let texts = WeaponTexts::parse(&values).unwrap();
        assert_eq!(texts.views[3], "Scope");
        assert_eq!(texts.close, "Close");
        assert_eq!(texts.centimetres(-12.), "-12 cm");
        assert_eq!(WeaponTexts::parse(&values[..8]), Err(Fault::Argument));
        let mut wrong = values;
        wrong[2] = "cm";
        assert_eq!(WeaponTexts::parse(&wrong), Err(Fault::Argument));
    }
}
