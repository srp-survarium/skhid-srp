//! The stamina bar. Its end flashes each time the stamina falls.
#![forbid(unsafe_code)]
use crate::ui::{Clip, Scene, Section, Then};
use ui_model::{Fault, Reply};

pub(super) struct Stamina {
    bar: Clip,
    /// The whole length.
    ground: Clip,
    fill: Clip,
    flash: Clip,
    /// `None` until the game tells it: the first word is no fall.
    share: Option<f64>,
}

impl Stamina {
    /// Its first frame is empty and its last is never seen.
    const FLASH: Section = Section::new(1, 39);

    pub fn new(scene: &Scene<'_>, block: Clip) -> Reply<Self> {
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let bar = part(block, "statminaProgress")?;
        let stamina = Self {
            bar,
            ground: part(bar, "background")?,
            fill: part(bar, "progress_thumb")?,
            flash: part(bar, "glow_thumb")?,
            share: None,
        };
        scene.stop(stamina.flash)?;
        stamina.show(scene, false)?;
        Ok(stamina)
    }

    pub fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        scene.show(self.bar, shown)
    }

    pub fn set(&mut self, scene: &Scene<'_>, share: f64) -> Reply<()> {
        if self.share.is_some_and(|before| share < before) {
            scene.play(self.flash, Self::FLASH, Then::Rewind)?;
        }
        self.share = Some(share);
        scene.widen(self.fill, scene.size(self.ground).0 * share)?;
        scene.place_x(self.flash, scene.size(self.fill).0)
    }
}
