//! What the player's state does to the whole view: pain, blood, a grenade
//! near by, and the view closing while dead. They are the scene's, not the
//! interface's: hiding the interface leaves them.
#![forbid(unsafe_code)]

mod death_view;
mod overlay;

use super::frame::{Frame, Slot};
use super::read::{byte, exactly, flag, number, uint};
use crate::Value;
use crate::ui::{Item, Scene};
use death_view::DeathView;
use overlay::Overlay;
use std::cmp::Reverse;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Drip {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Effect {
    Pain,
    Blood(Drip),
    Grenade,
}

impl Effect {
    /// By the game's number (`hud_effect_type` of its data).
    const ALL: [Self; 5] = [
        Self::Pain,
        Self::Blood(Drip::First),
        Self::Blood(Drip::Second),
        Self::Blood(Drip::Third),
        Self::Grenade,
    ];

    fn parse(value: &Value) -> Reply<Self> {
        Self::ALL
            .get(uint(value)? as usize)
            .copied()
            .ok_or(Fault::Argument)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// The highest priority lies at the back. The game's data has 2 for a
    /// grenade, 1 for blood and 0 for pain.
    Add {
        effect: Effect,
        priority: u8,
    },
    /// Pain and a grenade by their strength, 0 to 1. Blood by its frame,
    /// from 1, with a fraction that is cut.
    Update {
        effect: Effect,
        value: f64,
    },
    Remove(Effect),
    /// The view black while the player is dead.
    Dead(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "add_effect" => {
                let [effect, priority] = exactly(args)?;
                Ok(Self::Add {
                    effect: Effect::parse(effect)?,
                    priority: byte(priority)?,
                })
            }
            "update_effect" => {
                let [effect, value] = exactly(args)?;
                Ok(Self::Update {
                    effect: Effect::parse(effect)?,
                    value: number(value)?,
                })
            }
            "remove_effect" => {
                let [effect] = exactly(args)?;
                Effect::parse(effect).map(Self::Remove)
            }
            "set_dead_black" => {
                let [dead] = exactly(args)?;
                flag(dead).map(Self::Dead)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

pub(super) struct Effects {
    layer: Item,
    /// Those that run now, bottom to top. The game has one place for each
    /// effect, and so has the picture.
    running: Vec<Overlay>,
    death: DeathView,
}

impl Effects {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let layer = frame.slot(Slot::Effects);
        // An effect's pictures are made when it starts. What the art lacks
        // of them is found now, not in a match.
        for effect in Effect::ALL {
            Overlay::start(scene, layer, effect, 0)?.end(scene)?;
        }
        Ok(Self {
            layer,
            running: Vec::with_capacity(Effect::ALL.len()),
            death: DeathView::new(scene, frame.slot(Slot::DeathView))?,
        })
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Add { effect, priority } => self.add(scene, effect, priority),
            // The game does not add an effect again to a movie made while it
            // runs, and goes on telling of it.
            Message::Update { effect, value } => self
                .running
                .iter()
                .find(|overlay| overlay.effect() == effect)
                .map_or(Ok(()), |overlay| overlay.update(scene, value)),
            Message::Remove(effect) => self.remove(scene, effect),
            Message::Dead(dead) => self.death.set_black(scene, dead),
        }
    }

    fn add(&mut self, scene: &Scene<'_>, effect: Effect, priority: u8) -> Reply<()> {
        self.remove(scene, effect)?;
        let overlay = Overlay::start(scene, self.layer, effect, priority)?;
        self.running.push(overlay);
        // Of two with one priority the older one lies under the other.
        self.running
            .sort_by_key(|overlay| Reverse(overlay.priority()));
        self.running
            .iter()
            .try_for_each(|overlay| overlay.raise(scene))
    }

    fn remove(&mut self, scene: &Scene<'_>, effect: Effect) -> Reply<()> {
        let at = self.running.iter().position(|o| o.effect() == effect);
        match at {
            Some(at) => self.running.remove(at).end(scene),
            None => Ok(()),
        }
    }

    /// The line of the match's respawn, which the death view runs over.
    pub fn respawn(&mut self, scene: &Scene<'_>, line: &str) -> Reply<()> {
        self.death.respawn(scene, line)
    }

    pub fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.death.resize(scene)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.death.frame(scene)
    }

    /// The countdown is the modes', and ends with theirs. The effects end
    /// when the game says so, also over a match's start.
    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.death.set_black(scene, false)
    }
}
