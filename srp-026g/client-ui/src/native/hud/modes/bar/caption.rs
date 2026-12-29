//! A label of the art's as its control laid it out: the bar stretches some
//! of them, and the letters keep their shape.
#![forbid(unsafe_code)]
use crate::ui::{Clip, Item, Label, Scene};
use ui_model::{Fault, Reply};

/// Where the words lie in their label, by the art.
struct Margins {
    /// The label's size before the bar stretches it.
    drawn: (f64, f64),
    letters: (f64, f64),
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Margins {
    fn of(scene: &Scene<'_>, clip: Clip, words: Label) -> Reply<Self> {
        let (width, height) = scene.size(clip);
        let stretch = scene.scale_now(clip)?;
        let drawn = (width / stretch.0, height / stretch.1);
        let (left, top) = scene.position(words)?;
        let room = scene.size(words);
        Ok(Self {
            drawn,
            letters: scene.scale_now(words)?,
            left,
            top,
            right: width / (width / drawn.0) - (left + room.0),
            bottom: height / (height / drawn.1) - (top + room.1),
        })
    }

    /// The words over a label of this size, not stretched with it.
    fn lay(&self, scene: &Scene<'_>, words: Label, (width, height): (f64, f64)) -> Reply<()> {
        let undo = (1. / (width / self.drawn.0), 1. / (height / self.drawn.1));
        scene.stretch(words, (self.letters.0 * undo.0, self.letters.1 * undo.1))?;
        scene.place_x(words, self.left * undo.0)?;
        scene.set_field_width(words, width - self.left - self.right)?;
        scene.place_y(words, self.top * undo.1)?;
        scene.set_field_height(words, height - self.top - self.bottom)
    }
}

/// What a longer text does to the label.
enum Fit {
    /// Nothing: its box is the art's.
    Boxed,
    /// It grows to both sides.
    Centred { margins: Margins, size: (f64, f64) },
}

pub(super) struct Caption {
    clip: Clip,
    words: Label,
    fit: Fit,
    /// What the game told last. The art's own text stands until it tells
    /// something: `00:00` through a first countdown.
    told: String,
}

impl Caption {
    pub fn boxed(scene: &Scene<'_>, parent: Clip, name: &str) -> Reply<Self> {
        let clip = scene.clip(parent, name).ok_or(Fault::Artwork)?;
        let words = scene.label(clip, "textField").ok_or(Fault::Artwork)?;
        scene.stop(clip)?;
        scene.keep_look(words)?;
        Margins::of(scene, clip, words)?.lay(scene, words, scene.size(clip))?;
        Ok(Self {
            clip,
            words,
            fit: Fit::Boxed,
            told: String::new(),
        })
    }

    pub fn centred(scene: &Scene<'_>, parent: Clip, name: &str) -> Reply<Self> {
        let clip = scene.clip(parent, name).ok_or(Fault::Artwork)?;
        let words = scene.label(clip, "textField").ok_or(Fault::Artwork)?;
        let (margins, size) = (Margins::of(scene, clip, words)?, scene.size(clip));
        let mut caption = Self {
            fit: Fit::Centred { margins, size },
            ..Self::boxed(scene, parent, name)?
        };
        caption.blank(scene)?;
        Ok(caption)
    }

    pub fn clip(&self) -> Clip {
        self.clip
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
        let letters = scene.text_width(self.words)?;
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
        let Fit::Centred { margins, size } = &mut self.fit else {
            return Ok(());
        };
        /// Room beside the letters.
        const SPARE: f64 = 5.;
        let letters = scene.text_width(self.words)?;
        let width = (letters + margins.left + margins.right + SPARE).ceil();
        let middle = scene.position(self.clip)?.0 + size.0 * 0.5;
        scene.place_x(self.clip, middle - width * 0.5)?;
        if scene.size(self.clip).0 != width {
            scene.set_width(self.clip, width)?;
        }
        size.0 = width;
        margins.lay(scene, self.words, *size)
    }
}
