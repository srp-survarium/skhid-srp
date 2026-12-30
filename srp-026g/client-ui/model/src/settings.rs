//! Stock settings are addressed by tab and by the game's option id in
//! that tab. A tab can receive values before its controls have been
//! constructed. Only a value with a known binding can affect a control.
#![forbid(unsafe_code)]

use crate::{Id, Name, Value};
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Gameplay,
    Controls,
    Video,
    Sound,
}

const GAMEPLAY: &[Option<Name>] = &[
    Some("_setter_invite"),
    Some("_setter_message"),
    Some("_set_censure"),
    Some("_only_friends"),
    Some("_no_in_batle"),
    Some("_hide_spam"),
    Some("theCross"),
    Some("_setter_static_cross"),
    Some("_setter_static_minimap"),
    Some("_setter_static_minimap_position"),
    Some("_setter_static_show_quests"),
    Some("_slider_quest_alpha"),
    Some("_setter_static_use_seed"),
    Some("_upload_speed"),
    Some("_setter_kill_cross"),
    Some("_setter_static_allow_statistics"),
];

const CONTROLS: &[Option<Name>] = &[
    Some("_setter_inverse_mouse"),
    Some("_slider_mouse_sens"),
    Some("_default_button"),
    Some("keysLobby"),
    Some("keysChat"),
    Some("keysGame"),
];

const VIDEO: &[Option<Name>] = &[
    Some("_select_monitor"),
    Some("_fscr_resolution"),
    Some("_fullscreen"),
    Some("_vsync"),
    Some("_antialias"),
    Some("_filtering"),
    Some("gamma_option"),
    // The game reserves this slot between gamma and the preset.
    None,
    Some("_overall_graphics"),
    Some("_texture_q"),
    Some("_geometry_q"),
    Some("_shadow_q"),
    Some("_lighting_q"),
    Some("_water_q"),
    Some("_decorations"),
    Some("_post_process"),
    Some("_ao_q"),
    Some("_particples_q"),
    Some("_motion_blur"),
    Some("_distance_detail"),
];

const SOUND: &[Option<Name>] = &[
    Some("_total_volume"),
    Some("_game_volume"),
    Some("_sound_volume"),
    // The linkage uses Cyrillic с here.
    Some("_sound_сhat"),
    Some("_use_mik"),
    Some("_mic_sens"),
    Some("_ptt"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    tab: Tab,
    slot: usize,
    name: Name,
}

impl Binding {
    pub fn name(self) -> Name {
        self.name
    }
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Gameplay, Self::Controls, Self::Video, Self::Sound];

    pub fn parse(raw: i32) -> Option<Self> {
        Self::ALL.get(usize::try_from(raw).ok()?).copied()
    }

    pub const fn value(self) -> Value {
        Value::Number(self as u8 as f64)
    }

    pub const fn title(self) -> Name {
        match self {
            Self::Gameplay => "gameplay_options_type",
            Self::Controls => "controllers_options_type",
            Self::Video => "video_options_type",
            Self::Sound => "sound_options_type",
        }
    }

    pub const fn labels(self) -> &'static [Name] {
        match self {
            Self::Gameplay => &[
                "s_friends",
                "s_cross",
                "s_chat",
                "s_minimap",
                "s_minimap_position",
                "s_quest_propgress",
            ],
            Self::Controls => &[
                "s_lobby",
                "s_chat_keys",
                "s_game",
                "button_default_controls",
            ],
            Self::Video => &[
                "graphic",
                "button_default_video",
                "button_optimal_video",
                "adjust_gamma",
            ],
            Self::Sound => &["s_sound_volume", "s_voice_chat"],
        }
    }

    fn names(self) -> &'static [Option<Name>] {
        match self {
            Self::Gameplay => GAMEPLAY,
            Self::Controls => CONTROLS,
            Self::Video => VIDEO,
            Self::Sound => SOUND,
        }
    }

    pub fn get(self, slot: usize) -> Option<Binding> {
        let name = (*self.names().get(slot)?)?;
        Some(Binding {
            tab: self,
            slot,
            name,
        })
    }

    pub fn named(self, name: &str) -> Option<Binding> {
        self.get(self.names().iter().position(|v| *v == Some(name))?)
    }

    pub fn bindings(self) -> impl Iterator<Item = Binding> {
        (0..self.names().len()).filter_map(move |i| self.get(i))
    }
}

/// A change is the identity of the edited control. Repeated events
/// from one slider never add extra pending changes. Applying detaches
/// one complete batch before the first synchronous game callback.
#[derive(Default)]
pub struct Settings {
    rows: RefCell<Rows>,
    changed: RefCell<Vec<Id>>,
    installing: RefCell<Vec<Id>>,
}

struct Rows([Vec<Option<Value>>; 4]);

impl Default for Rows {
    fn default() -> Self {
        Self(Tab::ALL.map(|tab| vec![None; tab.names().len()]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Changed,
    Restored,
}

impl Settings {
    pub fn remember(&self, binding: Binding, value: Value) {
        self.rows.borrow_mut().0[binding.tab as usize][binding.slot] =
            (!value.missing()).then_some(value);
    }

    pub fn read(&self, binding: Binding) -> Option<Value> {
        self.rows.borrow().0[binding.tab as usize][binding.slot]
    }

    pub fn edit(&self, control: Id, edit: Edit) {
        let mut changed = self.changed.borrow_mut();
        match (edit, changed.iter().position(|&id| id == control)) {
            (Edit::Changed, None) => changed.push(control),
            (Edit::Restored, Some(at)) => {
                changed.remove(at);
            }
            _ => {}
        }
    }

    pub fn pending(&self) -> bool {
        !self.changed.borrow().is_empty()
    }

    pub fn take_changes(&self) -> Vec<Id> {
        std::mem::take(&mut *self.changed.borrow_mut())
    }

    pub fn installing(&self, control: Id) -> bool {
        self.installing.borrow().contains(&control)
    }

    /// Setting a control may synchronously fire one or more selection
    /// events. A nested update of a different control is independent.
    /// No borrow is held across the display calls, including errors.
    pub fn install<T>(&self, control: Id, update: impl FnOnce() -> T) -> T {
        struct Installed<'a>(&'a RefCell<Vec<Id>>);
        impl Drop for Installed<'_> {
            fn drop(&mut self) {
                self.0.borrow_mut().pop();
            }
        }
        self.installing.borrow_mut().push(control);
        let _installed = Installed(&self.installing);
        update()
    }

    pub(crate) fn trace(&self, pending: &mut Vec<Value>) {
        pending.extend(self.changed.borrow().iter().copied().map(Value::Object));
        pending.extend(
            self.rows
                .borrow()
                .0
                .iter()
                .flatten()
                .flatten()
                .copied()
                .filter(|v| matches!(v, Value::Text(_) | Value::Object(_))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_rows_belong_to_one_page() {
        let state = Settings::default();
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            assert_eq!(Tab::parse(i as i32), Some(tab));
            for binding in tab.bindings() {
                assert_eq!(tab.named(binding.name()), Some(binding));
                assert_eq!(state.read(binding), None);
                state.remember(binding, tab.value());
            }
        }
        for tab in Tab::ALL {
            assert!(tab.bindings().all(|b| state.read(b) == Some(tab.value())));
        }
        assert_eq!(Tab::parse(-1), None);
        assert_eq!(Tab::parse(4), None);
        assert_eq!(Tab::Video.get(7), None);
        assert_eq!(Tab::Video.get(8).unwrap().name(), "_overall_graphics");
        assert_eq!(
            Tab::Gameplay.get(10).unwrap().name(),
            "_setter_static_show_quests"
        );
        assert_eq!(Tab::Sound.get(3).unwrap().name(), "_sound_сhat");
        assert_eq!(Tab::Sound.get(usize::MAX), None);
    }

    #[test]
    fn install_only_suppresses_the_control_being_updated() {
        let state = Settings::default();
        let a = Id(3);
        let b = Id(9);
        let result: Result<(), &str> = state.install(a, || {
            assert!(state.installing(a));
            assert!(!state.installing(b));
            state.install(b, || {
                assert!(state.installing(a) && state.installing(b));
                Err::<(), _>("error during refresh")
            })?;
            Ok(())
        });
        assert!(result.is_err());
        assert!(!state.installing(a) && !state.installing(b));
    }

    #[test]
    fn a_reentrant_change_belongs_to_the_next_apply() {
        let state = Settings::default();
        for id in [1, 2, 1, 1, 3] {
            state.edit(Id(id), Edit::Changed);
        }
        for id in [2, 2, 4] {
            state.edit(Id(id), Edit::Restored);
        }
        assert!(state.pending());
        let outgoing = state.take_changes();
        assert!(!state.pending());
        state.edit(Id(2), Edit::Changed);
        assert_eq!(outgoing, [Id(1), Id(3)]);
        assert_eq!(state.take_changes(), [Id(2)]);
        assert!(state.take_changes().is_empty());
    }
}
