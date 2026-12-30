//! Each named control owns its local state from its first transition.
//! Only handlers for that type can make transitions. All transitions
//! return owned actions so that no borrow stays live while a callback runs.
#![forbid(unsafe_code)]

use crate::settings::Settings;
use crate::{Fault, Name, Reply, Value, kit, performance, rooms, video};
use crate::{
    choice::{Choice, Markers},
    languages::Languages,
};
use std::cell::RefCell;
use std::rc::Rc;

pub struct Controller(State);

enum State {
    Settings(Settings),
    Rooms(Box<rooms::Requests>),
    Video(video::Row),
    Vulkan(video::Options),
    Switch(Choice<bool>),
    Markers(Choice<Markers>),
    Languages(Languages),
    Kit(RefCell<kit::Preview>),
    Performance(RefCell<performance::History>),
}

impl Controller {
    pub const ROOMS: Name = "survarium.rooms.RoomsWindow";
    pub const SETTINGS: Name = "survarium.menu.Settings";
    pub const RENDERER: Name = "SrpRendererChoice";
    pub const GRAPHICS_LIST: Name = "SrpGraphicsList";
    pub const BORDERLESS: Name = "SrpBorderless";
    pub const OCCLUSION: Name = "SrpOcclusion";
    pub const EFFECT: Name = "SrpEffectChoice";
    pub const VULKAN: Name = "SrpVulkanOptions";
    pub const CHECK: Name = "SrpCheckOption";
    pub const MARKERS: Name = "SrpHitMarkerChoice";
    pub const CROSSHAIR: Name = "SrpCrosshairChoice";
    pub const LANGUAGE: Name = "SrpLanguage";
    pub const KIT: Name = "survarium.player.KitPanel";
    pub const PERFORMANCE: Name = "survarium.controls.PerfReadout";

    pub fn attach(class: Name) -> Option<Rc<Self>> {
        Some(Rc::new(Self(match class {
            Self::RENDERER
            | Self::GRAPHICS_LIST
            | Self::BORDERLESS
            | Self::OCCLUSION
            | Self::EFFECT => State::Video(video::Row::default()),
            Self::VULKAN => State::Vulkan(video::Options::default()),
            Self::ROOMS => State::Rooms(Box::default()),
            Self::SETTINGS => State::Settings(Settings::default()),
            Self::CHECK | Self::CROSSHAIR => State::Switch(Choice::default()),
            Self::MARKERS => State::Markers(Choice::default()),
            Self::LANGUAGE => State::Languages(Languages::default()),
            Self::KIT => State::Kit(RefCell::default()),
            Self::PERFORMANCE => State::Performance(RefCell::default()),
            _ => return None,
        })))
    }

    pub fn trace(&self, pending: &mut Vec<Value>) {
        match &self.0 {
            State::Settings(tab) => tab.trace(pending),
            State::Kit(preview) => pending.extend(preview.borrow().items().map(Value::Object)),
            State::Rooms(rooms) => rooms.trace(pending),
            State::Video(_)
            | State::Vulkan(_)
            | State::Switch(_)
            | State::Markers(_)
            | State::Languages(_)
            | State::Performance(_) => {}
        }
    }

    pub fn rooms(&self) -> Reply<&rooms::Requests> {
        match &self.0 {
            State::Rooms(rooms) => Ok(rooms),
            _ => Err(Fault::Target),
        }
    }

    pub fn settings(&self) -> Reply<&Settings> {
        match &self.0 {
            State::Settings(settings) => Ok(settings),
            _ => Err(Fault::Target),
        }
    }

    pub fn video(&self) -> Reply<&video::Row> {
        match &self.0 {
            State::Video(row) => Ok(row),
            _ => Err(Fault::Target),
        }
    }

    pub fn vulkan(&self) -> Reply<&video::Options> {
        match &self.0 {
            State::Vulkan(rows) => Ok(rows),
            _ => Err(Fault::Target),
        }
    }

    pub fn switch(&self) -> Reply<&Choice<bool>> {
        match &self.0 {
            State::Switch(s) => Ok(s),
            _ => Err(Fault::Target),
        }
    }

    pub fn markers(&self) -> Reply<&Choice<Markers>> {
        match &self.0 {
            State::Markers(m) => Ok(m),
            _ => Err(Fault::Target),
        }
    }

    pub fn languages(&self) -> Reply<&Languages> {
        match &self.0 {
            State::Languages(l) => Ok(l),
            _ => Err(Fault::Target),
        }
    }

    pub fn kit(&self, event: kit::Event) -> Reply<kit::Action> {
        let State::Kit(preview) = &self.0 else {
            return Err(Fault::Target);
        };
        Ok(preview.borrow_mut().dispatch(event))
    }

    pub fn performance(
        &self,
        reading: Option<performance::Reading>,
    ) -> Reply<Option<performance::Chart>> {
        let State::Performance(history) = &self.0 else {
            return Err(Fault::Target);
        };
        Ok(history.borrow_mut().update(reading))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_are_scoped_to_one_instance() {
        let a = Controller::attach(Controller::PERFORMANCE).unwrap();
        let b = Controller::attach(Controller::PERFORMANCE).unwrap();
        let value = performance::Reading::parse(&[120, 83, 9, 10, 20, 30, 40, 8]);
        assert_eq!(a.performance(value).unwrap().unwrap().bars.len(), 1);
        assert_eq!(a.performance(value).unwrap().unwrap().bars.len(), 2);
        assert_eq!(b.performance(value).unwrap().unwrap().bars.len(), 1);
        assert_eq!(a.kit(kit::Event::Hide), Err(Fault::Target));
        assert!(Controller::attach("Sprite").is_none());
    }
}
