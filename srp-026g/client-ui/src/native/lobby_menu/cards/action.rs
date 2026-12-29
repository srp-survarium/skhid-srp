use super::super::action::Call;
use super::super::ranking::FACES;
use super::message::{Face, Scene};

const SCENES: u32 = 2_095_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Not answered: the game tells the pick, `Message::Scene`.
    PickScene(Scene),
    PickFace(Face),
}

impl Action {
    pub fn call(&self) -> Call {
        Call::ask(match self {
            Self::PickScene(scene) => SCENES + scene.id(),
            Self::PickFace(face) => FACES + 10 + u32::from(face.get()),
        })
    }
}
