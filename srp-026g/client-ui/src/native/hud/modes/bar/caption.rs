//! A label of the art's as its control laid it out: the bar stretches some
//! of them, and the letters keep their shape (`Skin`).
#![forbid(unsafe_code)]
use crate::native::controls::{Keep, Skin};
use crate::ui::{Clip, Item, Label, Scene};
use ui_model::{Fault, Reply};

/// What a longer text does to the label.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fit {
    /// Nothing: its box is the art's.
    Boxed,
    /// It grows to both sides.
    Centred,
}

pub(super) struct Caption {
    skin: Skin,
    words: Label,
    fit: Fit,
    /// What the game told last. The art's own text stands until it tells
    /// something: `00:00` through a first countdown.
    told: String,
}

impl Caption {
    fn new(scene: &Scene<'_>, parent: Clip, name: &str, fit: Fit) -> Reply<Self> {
        let clip = scene.clip(parent, name).ok_or(Fault::Artwork)?;
        let words = scene.label(clip, "textField").ok_or(Fault::Artwork)?;
        scene.stop(clip)?;
        scene.keep_look(words)?;
        let mut skin = Skin::read(scene, clip, Keep::All)?;
        skin.resize(scene, skin.size())?;
        Ok(Self {
            skin,
            words,
            fit,
            told: String::new(),
        })
    }

    pub fn boxed(scene: &Scene<'_>, parent: Clip, name: &str) -> Reply<Self> {
        Self::new(scene, parent, name, Fit::Boxed)
    }

    pub fn centred(scene: &Scene<'_>, parent: Clip, name: &str) -> Reply<Self> {
        let mut caption = Self::new(scene, parent, name, Fit::Centred)?;
        caption.blank(scene)?;
        Ok(caption)
    }

    pub fn clip(&self) -> Clip {
        self.skin.clip
    }

    pub fn words(&self) -> Label {
        self.words
    }

    /// Where the words end and the line they stand on, in another node's
    /// units. The art has them in the middle of their box. `None` without a
    /// word.
    pub fn end_in(&self, scene: &Scene<'_>, space: Item) -> Reply<Option<(f64, f64)>> {
        /// Round the letters in a text's box.
        const GUTTER: f64 = 2.;
        let letters = scene.text_size(self.words)?.0;
        if letters == 0. {
            return Ok(None);
        }
        let area = scene.area_in(self.words, space);
        let unit = area.width / scene.size(self.words).0;
        let width = (letters + 2. * GUTTER) * unit;
        Ok(Some((
            area.x + (area.width - width) / 2. + width,
            area.y + (GUTTER + scene.ascent(self.words)?) * unit,
        )))
    }

    pub fn tell(&mut self, scene: &Scene<'_>, text: &str) -> Reply<()> {
        if self.told == text {
            return Ok(());
        }
        self.write(scene, text)
    }

    /// Nothing, not the art's text either.
    pub fn blank(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.write(scene, "")
    }

    fn write(&mut self, scene: &Scene<'_>, text: &str) -> Reply<()> {
        scene.set_text(self.words, text)?;
        text.clone_into(&mut self.told);
        if self.fit == Fit::Boxed {
            return Ok(());
        }
        let (clip, (before, height)) = (self.skin.clip, self.skin.size());
        let width = self.skin.width_of_text(scene, self.words)?;
        let middle = scene.position(clip)?.x + before * 0.5;
        scene.place_x(clip, middle - width * 0.5)?;
        self.skin.resize(scene, (width, height))
    }
}
