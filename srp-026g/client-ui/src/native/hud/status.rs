//! The line in the screen's corner: the connection's state, frames a second
//! and the latency, and beside it the mark of a resync.
#![forbid(unsafe_code)]
use super::frame::{Frame, Slot};
use super::read::{always_false, exactly, uint};
use crate::Value;
use crate::ui::{Clip, Label, Scene, Section, Then};
use ui_model::{Fault, Reply};

/// How the connection does, by what the game's network client counted
/// against it in the last second: nothing, one or two, three or more. What
/// it counts there is not established (0x3521E0).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Connection {
    Good,
    Uneven,
    Bad,
}

impl Connection {
    /// The icon's frame, from 0.
    fn frame(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Message {
    /// The game sends it when one of the three changed.
    Stats {
        connection: Connection,
        fps: u32,
        latency: u32,
    },
    /// The game's world was corrected by the server's.
    Resync,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_game_stats" => {
                let [state, fps, latency, low_fps, high_latency] = exactly(args)?;
                // The old movie could write a bad number red. The game has
                // never asked for it (0x23D226).
                always_false(low_fps)?;
                always_false(high_latency)?;
                Ok(Self::Stats {
                    connection: match uint(state)? {
                        1 => Connection::Good,
                        2 => Connection::Uneven,
                        3 => Connection::Bad,
                        _ => return Err(Fault::Argument),
                    },
                    fps: uint(fps)?,
                    latency: uint(latency)?,
                })
            }
            "show_warning_indicator" => exactly(args).map(|[]| Self::Resync),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

/// A number of the line. The art's own text stands until the game sends
/// another number than 0.
struct Number {
    label: Label,
    shown: u32,
}

impl Number {
    fn set(&mut self, scene: &Scene<'_>, value: u32) -> Reply<()> {
        if value != self.shown {
            self.shown = value;
            scene.set_text(self.label, &value.to_string())?;
        }
        Ok(())
    }
}

/// Two arrows that turn for as long as the mark takes to come and go.
struct ResyncMark {
    mark: Clip,
    arrows: Clip,
}

impl ResyncMark {
    /// Its last frame is never seen.
    const RUN: Section = Section::new(0, 57);

    /// From the start, also when it already runs.
    fn play(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.play(self.mark, Self::RUN, Then::Rewind)?;
        scene.play_from(self.arrows, 0)
    }

    fn rest(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.stop_at(self.mark, 0)?;
        scene.stop_at(self.arrows, 0)
    }

    /// The arrows rest with the mark, as the script on its last frame did.
    fn tick(&self, scene: &Scene<'_>) -> Reply<()> {
        if !scene.playing(self.mark)? {
            scene.stop_at(self.arrows, 0)?;
        }
        Ok(())
    }
}

pub(super) struct Status {
    connection: Clip,
    fps: Number,
    latency: Number,
    resync: ResyncMark,
}

impl Status {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let line = scene.spawn(frame.slot(Slot::Status), scene.symbol("GameInfo")?, "line")?;
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let numbers = part(line, "container")?;
        let number = |name| {
            let label = scene.label(numbers, name).ok_or(Fault::Artwork)?;
            Ok(Number { label, shown: 0 })
        };
        let mark = part(line, "syncIcon")?;
        let status = Self {
            connection: part(line, "icon")?,
            fps: number("textFieldFps")?,
            latency: number("textFieldPing")?,
            resync: ResyncMark {
                mark,
                arrows: part(mark, "arrowsContainer")?,
            },
        };
        scene.stop(line)?;
        scene.stop(status.connection)?;
        status.resync.rest(scene)?;
        Ok(status)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Stats {
                connection,
                fps,
                latency,
            } => {
                scene.stop_at(self.connection, connection.frame())?;
                self.fps.set(scene, fps)?;
                self.latency.set(scene, latency)
            }
            Message::Resync => self.resync.play(scene),
        }
    }

    pub fn tick(&self, scene: &Scene<'_>) -> Reply<()> {
        self.resync.tick(scene)
    }
}
