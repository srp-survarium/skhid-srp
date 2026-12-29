//! The dark corners under the interface, which keep its light text
//! readable over a bright scene.
#![forbid(unsafe_code)]
use super::frame::{Frame, Slot};
use crate::ui::{Clip, Scene};
use ui_model::{Fault, Reply};

pub(super) struct Shades {
    /// The top edge's, stretched by the art to both sides of its middle.
    top: Clip,
    right: Clip,
    /// The bottom left corner's, whatever its name in the art says.
    bottom: Clip,
}

impl Shades {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let art = scene.spawn(
            frame.slot(Slot::Shades),
            scene.symbol("SrvHudOverlay")?,
            "art",
        )?;
        let part = |name| scene.clip(art, name).ok_or(Fault::Artwork);
        let shades = Self {
            top: part("top_c")?,
            right: part("top_cr")?,
            bottom: part("bottom_cr")?,
        };
        shades.resize(scene, frame)?;
        Ok(shades)
    }

    pub fn resize(&self, scene: &Scene<'_>, frame: &Frame) -> Reply<()> {
        let (width, height) = frame.metrics().units();
        scene.place_x(self.top, width / 2.)?;
        scene.place_x(self.right, width - scene.size(self.right).0)?;
        scene.place_y(self.bottom, height - scene.size(self.bottom).1)
    }
}
