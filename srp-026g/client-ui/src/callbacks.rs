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
    Local(Box<dyn Callbacks>),
    Login {
        sender: SyncSender<LoginAction>,
        pending: Vec<Pending>,
    },
    Replay(SyncSender<ReplayAction>),
    Game(crate::game::Game),
    Overflow,
}

impl Driver {
    pub fn local(callbacks: impl Callbacks + 'static) -> Self {
        Self(Rc::new(RefCell::new(State::Local(Box::new(callbacks)))))
    }

    pub fn reply_failed(&self) {
        *self.0.borrow_mut() = State::Overflow;
    }

    pub fn call(&self, name: &str, args: &[Value]) -> (Value, Vec<crate::Reply>) {
        let mut state = self.0.borrow_mut();
        match &mut *state {
            State::Local(callbacks) => return (callbacks.call(name, args), Vec::new()),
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
        (Value::Undefined, Vec::new())
    }

    pub fn owns_text(&self) -> bool {
        matches!(*self.0.borrow(), State::Login { .. } | State::Game(_))
    }

    pub fn activate_game(&self, game: crate::game::Game) {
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
    // Release the borrow while running the control, which may call us back.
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
