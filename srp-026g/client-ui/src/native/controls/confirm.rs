//! A question with two answers, in a box as tall as its words.
use super::button::Button;
use super::dialogs::Body;
use crate::ui::{Face, Height, Item, Label, Scene, Shadow, Symbol};
use ui_model::Reply;

/// Around the words.
const MARGIN: f64 = 32.;
const WIDTH: f64 = 300.;
const SHORTEST: f64 = 80.;
/// Under the answers, and least beside them.
const EDGE: f64 = 10.;
const GAP: f64 = 4.;

const FACE: Face = Face {
    family: "Calibri",
    size: 18.,
    rgb: 0xBFC8C7,
    bold: true,
};

const SHADOW: Shadow = Shadow {
    rgb: 0,
    alpha: 1.,
    down: 2.,
    blur: 3.,
    strength: 1.,
};

/// The movie's own box and button.
pub(crate) struct ConfirmArt {
    pub background: Symbol,
    pub button: Symbol,
}

pub(crate) struct ConfirmWords {
    pub question: String,
    pub accept: String,
    pub cancel: String,
}

pub(crate) struct Confirm {
    pub node: Item,
    background: Item,
    question: Label,
    pub accept: Button,
    pub cancel: Button,
    words: ConfirmWords,
}

impl Confirm {
    /// Empty and as the art has it. `fill` gives it its words.
    pub fn new(
        scene: &Scene<'_>,
        layer: Item,
        name: &str,
        art: &ConfirmArt,
        words: ConfirmWords,
    ) -> Reply<Self> {
        let node = scene.group(layer, name)?;
        let background = scene.spawn(node, art.background, "background")?;
        scene.widen(background, WIDTH)?;
        let width = scene.size(background).0 - 2. * MARGIN;
        let question = scene.paragraph(node, "question", FACE, width, Height::Text)?;
        scene.place(question, MARGIN, MARGIN)?;
        scene.cast_shadow(question, SHADOW)?;
        Ok(Self {
            node,
            background: background.into(),
            question,
            accept: Button::new(scene, scene.spawn(node, art.button, "accept")?)?,
            cancel: Button::new(scene, scene.spawn(node, art.button, "cancel")?)?,
            words,
        })
    }

    pub fn background(&self) -> Item {
        self.background
    }
}

impl Body for Confirm {
    fn node(&self) -> Item {
        self.node
    }

    fn fill(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let ConfirmWords {
            question,
            accept,
            cancel,
        } = &self.words;
        scene.set_text(self.question, question)?;
        self.accept.set_caption(scene, accept.clone())?;
        self.cancel.set_caption(scene, cancel.clone())?;
        if self.accept.widen_to_caption(scene)? {
            self.cancel.set_width(scene, self.accept.size().0)?;
        }
        let (button, button_height) = self.accept.size();
        let words = scene.text_size(self.question)?.1;
        let back = self.background;
        scene.widen(back, scene.size(self.question).0 + 2. * MARGIN)?;
        scene.heighten(
            back,
            (words + 2. * MARGIN + button_height + EDGE).max(SHORTEST),
        )?;
        let (width, height) = scene.size(back);
        let left = width / 2. - button - GAP / 2.;
        let y = height - button_height - EDGE;
        scene.place(self.accept.clip(), left, y)?;
        scene.place(self.cancel.clip(), width / 2. + GAP / 2., y)?;
        if left < EDGE {
            // Wide answers stand out on both sides: the box goes with them.
            let out = (EDGE - left).trunc();
            scene.widen(back, width + 2. * out)?;
            scene.place_x(back, scene.position(back)?.x - out)?;
        }
        Ok(())
    }
}
