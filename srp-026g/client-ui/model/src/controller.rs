//! Each named control owns its local state from its first transition.
//! Only handlers for that type can make transitions. All transitions
//! return owned actions so that no borrow stays live while a callback runs.
#![forbid(unsafe_code)]

use crate::{Fault, Name, Reply, Value, kit, performance};
use std::cell::RefCell;
use std::rc::Rc;

pub struct Controller(State);

enum State {
    Kit(RefCell<kit::Preview>),
    Performance(RefCell<performance::History>),
}

impl Controller {
    pub const KIT: Name = "survarium.player.KitPanel";
    pub const PERFORMANCE: Name = "survarium.controls.PerfReadout";

    pub fn attach(class: Name) -> Option<Rc<Self>> {
        Some(Rc::new(Self(match class {
            Self::KIT => State::Kit(RefCell::default()),
            Self::PERFORMANCE => State::Performance(RefCell::default()),
            _ => return None,
        })))
    }

    pub fn trace(&self, pending: &mut Vec<Value>) {
        match &self.0 {
            State::Kit(preview) => pending.extend(preview.borrow().items().map(Value::Object)),
            State::Performance(_) => {}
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
