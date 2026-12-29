//! What the windows of cards show as chosen.
use super::super::wire::{Line, narrow, none, uint};
use crate::Value;
use std::num::NonZeroU8;
use ui_model::{Fault, Reply};

/// A scene behind the lobby, as patch 81 and the server number them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Scene {
    Room = 1,
    Basement,
    Bunker,
    Hangar,
    Chapel,
}

impl Scene {
    pub const ALL: [Self; 5] = [
        Self::Room,
        Self::Basement,
        Self::Bunker,
        Self::Hangar,
        Self::Chapel,
    ];

    pub fn id(self) -> u32 {
        self as u32
    }

    fn read(value: &Value) -> Reply<Self> {
        let id = uint(value)?;
        Self::ALL
            .into_iter()
            .find(|scene| scene.id() == id)
            .ok_or(Fault::Argument)
    }
}

/// One of the faces of the game data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Face(u8);

impl Face {
    pub fn get(self) -> u8 {
        self.0
    }
}

/// The account's face among those there are. With one there is no choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Faces {
    current: Face,
    count: NonZeroU8,
}

impl Faces {
    fn new(current: u8, count: u8) -> Reply<Self> {
        match NonZeroU8::new(count) {
            Some(count) if current < count.get() => Ok(Self {
                current: Face(current),
                count,
            }),
            _ => Err(Fault::Argument),
        }
    }

    pub fn current(self) -> Face {
        self.current
    }

    pub fn all(self) -> impl Iterator<Item = Face> {
        (0..self.count.get()).map(Face)
    }
}

/// What the server did with a face asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Done {
    /// Nothing was asked: only the state.
    Stated,
    Chosen,
    Refused,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    /// The player's own pick, and the scene shown: the commander's in a squad.
    Scene { picked: Scene, shown: Scene },
    /// Our diagnostics build opens and closes the scenes' window.
    ToggleScenes,
    /// By the game, with every account; or `F1`, the answer to a face.
    Faces { faces: Faces, done: Done },
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "srp_lobby_state" => match args {
                [picked, shown] => Ok(Self::Scene {
                    picked: Scene::read(picked)?,
                    shown: Scene::read(shown)?,
                }),
                _ => Err(Fault::Argument),
            },
            "srp_lobby_window" => none(args, Self::ToggleScenes),
            "srp_faces" => match args {
                [current, count] => Ok(Self::Faces {
                    faces: Faces::new(narrow(current)?, narrow(count)?)?,
                    done: Done::Stated,
                }),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub fn answer(line: &str) -> Reply<Self> {
        let mut line = Line::after(line, "F1")?;
        let done = match line.number::<u8>()? {
            0 => Done::Stated,
            1 => Done::Chosen,
            2 => Done::Refused,
            _ => return Err(Fault::Argument),
        };
        let faces = Faces::new(line.number()?, line.number()?)?;
        line.end()?;
        Ok(Self::Faces { faces, done })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_is_one_of_five() {
        let state = |picked: u32, shown: u32| {
            Message::parse("srp_lobby_state", &[picked.into(), shown.into()])
        };
        assert_eq!(
            state(1, 5),
            Ok(Message::Scene {
                picked: Scene::Room,
                shown: Scene::Chapel
            })
        );
        assert_eq!(state(0, 1), Err(Fault::Argument));
        assert_eq!(state(1, 6), Err(Fault::Argument));
    }

    /// The server's `face_state` writes these; `srp_faces` has the same two.
    #[test]
    fn a_face_is_one_of_those_there_are() {
        let Ok(Message::Faces { faces, done }) = Message::answer("F1;1;4;11") else {
            panic!()
        };
        assert_eq!((faces.current().get(), done), (4, Done::Chosen));
        assert_eq!(faces.all().count(), 11);
        for bad in [
            "F1;3;4;11",
            "F1;1;11;11",
            "F1;1;0;0",
            "F1;1;4",
            "F1;1;4;11;0",
        ] {
            assert_eq!(Message::answer(bad), Err(Fault::Argument), "{bad}");
        }
        assert_eq!(
            Message::parse("srp_faces", &[4u32.into(), 11u32.into()]),
            Ok(Message::Faces {
                faces,
                done: Done::Stated
            })
        );
    }
}
