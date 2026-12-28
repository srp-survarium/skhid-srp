//! What the character controller stands on (patch 153, docs/notes/footsteps.md
//! "The contact"): the material of the surface its walk step's last look down
//! ended on, kept per controller, as 0.69d keeps it beside the support normal
//! (bullet_character_controller +612Eh, its step_down 0x2005F408C). The step
//! (patch 473, walk_step) hands it over; a jump's looks do not.

use super::controller::SteppedController;
use super::hook::Thread;
use super::step::GroundMaterial;
use super::GameCell;
use crate::raw;

/// A surface the controller touched: its material and where, the game's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub material: GroundMaterial,
    pub at: [f32; 3],
}

/// One controller's last answer (its address).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kept {
    controller: u32,
    touch: Option<Touch>,
}

/// Players and bots of a match, and some room.
const CONTROLLERS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Touches {
    kept: [Option<Kept>; CONTROLLERS],
    /// The slot a new controller takes when every slot is used.
    next: usize,
}

impl Touches {
    const EMPTY: Touches = Touches { kept: [None; CONTROLLERS], next: 0 };

    fn set(&mut self, controller: u32, touch: Option<Touch>) {
        let held = |kept: &Option<Kept>| kept.is_some_and(|kept| kept.controller == controller);
        let at = self.kept.iter().position(held).unwrap_or_else(|| {
            let at = self.kept.iter().position(Option::is_none).unwrap_or(self.next);
            self.next = (at + 1) % CONTROLLERS;
            at
        });
        self.kept[at] = Some(Kept { controller, touch });
    }

    fn get(&self, controller: u32) -> Option<Touch> {
        self.kept.iter().flatten().find(|kept| kept.controller == controller).and_then(|kept| kept.touch)
    }
}

static TOUCHES: GameCell<Touches> = GameCell::new(Touches::EMPTY);

/// What a controller's step touched last (None: its look down met nothing).
pub fn keep(controller: &SteppedController<'_>, touch: Option<Touch>) {
    TOUCHES.update(controller.thread(), |mut touches| {
        touches.set(controller.raw().address(), touch);
        touches
    });
}

/// What `controller` touched at its last look down (None: nothing, or no look
/// yet).
pub fn of(thread: &Thread, controller: raw::BulletCharacterController) -> Option<Touch> {
    TOUCHES.get(thread).get(controller.address())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controllers_are_kept_apart_and_the_table_wraps() {
        let touch = |material: u16| Touch { material: GroundMaterial::of(material), at: [1.0, 2.0, 3.0] };
        let mut touches = Touches::EMPTY;
        for controller in 0..CONTROLLERS as u32 + 3 {
            touches.set(controller, Some(touch(controller as u16)));
        }
        assert_eq!(touches.get(0), None, "the oldest made room");
        assert_eq!(touches.get(CONTROLLERS as u32 + 2), Some(touch(CONTROLLERS as u16 + 2)));
        touches.set(5, None);
        assert_eq!(touches.get(5), None, "nothing under it now");
        assert_eq!(touches.get(6), Some(touch(6)));
    }
}
