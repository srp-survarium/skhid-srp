//! Only a movie that has presented a frame can own input and send
//! commands to the game. A comparison movie remains an observer.
#![forbid(unsafe_code)]

use crate::{Callbacks, Error, Result, Stage, Value, login::Pending, replay};
use std::{cell::RefCell, rc::Rc, sync::mpsc::SyncSender};
use ui_abi::{LoginAction, ReplayAction};

#[derive(Clone, Default)]
pub(crate) struct Driver(Rc<RefCell<State>>);

#[derive(Default)]
enum State {
    #[default]
    Observe,
    Login {
        sender: SyncSender<LoginAction>,
        pending: Vec<Pending>,
    },
    Replay(SyncSender<ReplayAction>),
    Game(Box<dyn crate::game::Host>),
    Overflow,
}

impl Callbacks for Driver {
    fn take_replies(&self) -> Vec<crate::screen::Reply> {
        match &*self.0.borrow() {
            State::Game(game) => game.take_replies(),
            _ => Vec::new(),
        }
    }

    fn reply_failed(&self) {
        *self.0.borrow_mut() = State::Overflow;
    }

    fn call(&self, name: &str, args: &[Value]) -> Value {
        let mut state = self.0.borrow_mut();
        match &mut *state {
            State::Observe => {
                #[cfg(windows)]
                crate::trace::CALLBACK.record();
            }
            State::Login { pending, .. } => {
                if let Some(action) = Pending::parse(name, args) {
                    if pending.len() < 64 {
                        pending.push(action);
                    } else {
                        *state = State::Overflow;
                    }
                }
            }
            State::Replay(sender) => {
                if let Some(action) = replay::parse(name, args)
                    && sender.try_send(action).is_err()
                {
                    *state = State::Overflow;
                }
            }
            State::Game(game) => {
                if let Some(value) = game.call(name, args) {
                    return value;
                }
                *state = State::Overflow;
            }
            State::Overflow => (),
        }
        Value::Undefined
    }
}

impl Driver {
    pub fn owns_text(&self) -> bool {
        matches!(*self.0.borrow(), State::Login { .. } | State::Game(_))
    }

    pub fn activate_game(&self, game: Box<dyn crate::game::Host>) {
        *self.0.borrow_mut() = State::Game(game);
    }

    pub fn independent(&self) -> bool {
        matches!(*self.0.borrow(), State::Game(_))
    }

    pub fn activate_login(&self, sender: SyncSender<LoginAction>) {
        *self.0.borrow_mut() = State::Login {
            sender,
            pending: vec![],
        };
    }

    pub fn activate_replay(&self, sender: SyncSender<ReplayAction>) {
        *self.0.borrow_mut() = State::Replay(sender);
    }

    // Both players still receive the game's ordinary movie calls. Only
    // publish playback actions from input, exclusive requests and timers.
    // Release the borrow while executing AVM code, which may call us back.
    pub fn mirror<T>(&self, call: impl FnOnce() -> T) -> T {
        if !matches!(*self.0.borrow(), State::Replay(_)) {
            return call();
        }
        let live = self.0.take();
        let result = call();
        self.0.replace(live);
        result
    }

    pub fn flush(&self, stage: &mut Stage) -> Result<()> {
        let (sender, items) = match &mut *self.0.borrow_mut() {
            State::Login { sender, pending } if !pending.is_empty() => {
                (sender.clone(), std::mem::take(pending))
            }
            State::Overflow => return Err(Error::Unavailable),
            _ => return Ok(()),
        };
        for item in items {
            sender
                .try_send(item.finish(stage)?)
                .map_err(|_| Error::Unavailable)?;
        }
        Ok(())
    }
}
