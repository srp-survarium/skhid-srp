//! Commands for a single lobby. The game retains the real senders for
//! preparation and queries. The worker knows neither their identities nor
//! the native objects from which the argument trees were constructed.
#![forbid(unsafe_code)]

use super::{
    super::{Command, Pulse, Query},
    Relay,
    packet::{BAD, Packet, Reader},
};
use crate::{
    Connection, ElementAction, ElementTarget, Input, Result, Viewport, events::MouseButton,
    input::Device,
};
use std::{sync::mpsc, time::Duration};

const SHOW: u8 = 0;
const START: u8 = 1;
const ASK: u8 = 2;
const RESIZE: u8 = 3;
const ADVANCE: u8 = 4;
const MOVE: u8 = 5;
const BUTTON: u8 = 6;
const WHEEL: u8 = 7;
const KEY: u8 = 8;
const CHARACTER: u8 = 9;
const CONNECT: u8 = 10;
const ELEMENT: u8 = 11;
const SET: u8 = 12;
const INVOKE: u8 = 13;

impl Packet {
    pub fn push(&mut self, command: &Command) -> Result<()> {
        match command {
            Command::Present | Command::Prepare(_) => self.byte(SHOW),
            Command::ActivateGame(_) => self.byte(START),
            Command::Query(q, _) => {
                self.byte(ASK);
                self.byte(match q {
                    Query::Finish => 0,
                    Query::Hidden => 1,
                    Query::MouseOver => 2,
                    Query::ActiveWindow => 3,
                    Query::Typing => 4,
                    Query::ActiveTab => 5,
                });
            }
            Command::Resize(size) => {
                self.byte(RESIZE);
                let (w, h) = size.dimensions();
                self.word(w);
                self.word(h);
            }
            Command::Advance(time) => {
                self.byte(ADVANCE);
                self.word(u32::try_from(time.as_secs()).map_err(|_| BAD)?);
                self.word(time.subsec_nanos());
            }
            Command::Input(input) => match input.0 {
                Device::Move { x, y } => {
                    self.byte(MOVE);
                    self.word(x.to_bits());
                    self.word(y.to_bits());
                }
                Device::Button { x, y, button, down } => {
                    self.byte(BUTTON);
                    self.word(x.to_bits());
                    self.word(y.to_bits());
                    self.byte(match button {
                        MouseButton::Left => 0,
                        MouseButton::Right => 1,
                        MouseButton::Middle => 2,
                        MouseButton::Unknown => return Err(BAD),
                    });
                    self.byte(down.into());
                }
                Device::Wheel(delta) => {
                    self.byte(WHEEL);
                    self.word(delta.to_bits());
                }
                Device::Key {
                    code,
                    modifiers,
                    down,
                } => {
                    self.byte(KEY);
                    self.word(code);
                    self.byte(modifiers);
                    self.byte(down.into());
                }
                Device::Character(unit) => {
                    self.byte(CHARACTER);
                    self.word(u32::from(unit));
                }
            },
            Command::Connect(binding) => {
                self.byte(CONNECT);
                self.byte(match binding {
                    Connection::Chat => 0,
                    Connection::Relocate => 1,
                });
            }
            Command::Element(action, target) => {
                self.byte(ELEMENT);
                self.byte(match action {
                    ElementAction::Enable => 0,
                    ElementAction::Highlight => 1,
                });
                match target {
                    ElementTarget::Path { path, enabled } => {
                        self.byte(0);
                        self.string(path)?;
                        self.byte((*enabled).into());
                    }
                    ElementTarget::Indexed { method, index } => {
                        self.byte(1);
                        self.string(method)?;
                        self.word(*index);
                    }
                }
            }
            Command::Invoke(path, payload) | Command::Set(path, payload) => {
                self.byte(if matches!(command, Command::Set(..)) {
                    SET
                } else {
                    INVOKE
                });
                self.string(path)?;
                self.payload(payload)?;
            }
            Command::ActivateLogin(_)
            | Command::ReadSave(_)
            | Command::RestartIcons
            | Command::ActivateReplay(_)
            | Command::Replay(_) => return Err(BAD),
        }
        Ok(())
    }
}

impl Reader<'_> {
    fn coordinate(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.word()?))
    }

    pub fn command(&mut self, queries: &mpsc::Sender<Pulse>) -> Result<Command> {
        Ok(match self.byte()? {
            SHOW => Command::Present,
            START => Command::ActivateGame(Box::new(Relay::default())),
            ASK => Command::Query(
                match self.byte()? {
                    0 => Query::Finish,
                    1 => Query::Hidden,
                    2 => Query::MouseOver,
                    3 => Query::ActiveWindow,
                    4 => Query::Typing,
                    5 => Query::ActiveTab,
                    _ => return Err(BAD),
                },
                queries.clone(),
            ),
            RESIZE => Command::Resize(Viewport::new(self.word()?, self.word()?).ok_or(BAD)?),
            ADVANCE => {
                let seconds = self.word()?;
                let nanos = self.word()?;
                if nanos >= 1_000_000_000 {
                    return Err(BAD);
                }
                Command::Advance(Duration::new(seconds.into(), nanos))
            }
            MOVE => {
                Command::Input(Input::moved(self.coordinate()?, self.coordinate()?).ok_or(BAD)?)
            }
            BUTTON => Command::Input(
                Input::button(
                    self.coordinate()?,
                    self.coordinate()?,
                    self.byte()?.into(),
                    self.flag()?,
                )
                .ok_or(BAD)?,
            ),
            WHEEL => Command::Input(Input::wheel(self.coordinate()?).ok_or(BAD)?),
            KEY => Command::Input(Input::key(self.word()?, self.byte()?, self.flag()?)),
            CHARACTER => Command::Input(Input::character(
                u16::try_from(self.word()?).map_err(|_| BAD)?,
            )),
            CONNECT => Command::Connect(if self.flag()? {
                Connection::Relocate
            } else {
                Connection::Chat
            }),
            ELEMENT => {
                let action = if self.flag()? {
                    ElementAction::Highlight
                } else {
                    ElementAction::Enable
                };
                let target = if self.flag()? {
                    ElementTarget::Indexed {
                        method: self.string()?,
                        index: self.word()?,
                    }
                } else {
                    ElementTarget::Path {
                        path: self.string()?,
                        enabled: self.flag()?,
                    }
                };
                Command::Element(action, target)
            }
            SET => Command::Set(self.string()?, self.payload()?),
            INVOKE => Command::Invoke(self.string()?, self.payload()?),
            _ => return Err(BAD),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Value, arguments::Payload};

    #[test]
    fn exact_commands_round_trip_and_other_movies_stay_local() {
        let (tx, _) = mpsc::channel();
        let mut batch = Packet::default();
        let commands = [
            Command::Resize(Viewport::new(1920, 1080).unwrap()),
            Command::Present,
            Command::ActivateGame(Box::new(Relay::default())),
            Command::Advance(Duration::new(1, 4382)),
            Command::Query(Query::ActiveWindow, tx.clone()),
            Command::Query(Query::ActiveTab, tx.clone()),
            Command::Input(Input::key(9, 3, false)),
            Command::Input(Input::character(0xd802)),
            Command::Input(Input::wheel(-2.5).unwrap()),
            Command::Input(Input::moved(-0.25, 78.5).unwrap()),
            Command::Input(Input::button(24.5, 31., 1, true).unwrap()),
            Command::Connect(Connection::Chat),
            Command::Element(
                ElementAction::Enable,
                ElementTarget::Path {
                    path: "root.e".into(),
                    enabled: false,
                },
            ),
            Command::Element(
                ElementAction::Highlight,
                ElementTarget::Indexed {
                    method: "root.x".into(),
                    index: 9,
                },
            ),
            Command::Set("root.title".into(), Payload::Plain(vec![Value::Null])),
            Command::Invoke(
                "root.do".into(),
                Payload::WithMembers(vec![Value::String("ї".into())]),
            ),
        ];
        for command in &commands {
            batch.push(command).unwrap();
        }
        let mut input = batch.reader();
        let mut copy = Packet::default();
        for _ in 0..commands.len() {
            copy.push(&input.command(&tx).unwrap()).unwrap();
        }
        input.finish().unwrap();
        let mut a = vec![];
        let mut b = vec![];
        batch.send(&mut a).unwrap();
        copy.send(&mut b).unwrap();
        assert_eq!(a, b);
        assert!(batch.push(&Command::RestartIcons).is_err());
        assert!(
            batch
                .push(&Command::ReadSave(mpsc::sync_channel(1).0))
                .is_err()
        );

        let mut invalid = Packet::default();
        invalid.byte(MOVE);
        invalid.word(f32::NAN.to_bits());
        invalid.word(0);
        assert!(invalid.reader().command(&tx).is_err());
    }
}
