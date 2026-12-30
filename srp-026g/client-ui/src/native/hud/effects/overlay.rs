//! An effect over the scene, from its start to its end. Its art is made for
//! a screen of 1280 x 720 and stretched to the whole one by its slot
//! (`Hang::Painting`).
#![forbid(unsafe_code)]
use super::{Drip, Effect};
use crate::ui::{Clip, Item, Scene};
use ui_model::{Fault, Reply};

/// The pictures of an effect that change while it runs.
enum Picture {
    /// Red edges, layer over layer, the first in first.
    Pain([Clip; 4]),
    /// A drop runs down, by the frames of its clip.
    Blood,
    /// Mud darkens the scene, and a flash lights it.
    Grenade { mud: Clip, flash: Clip },
}

pub(super) struct Overlay {
    effect: Effect,
    priority: u8,
    clip: Clip,
    picture: Picture,
}

/// From which strength each layer of the pain comes in, and over how much.
const PAIN: [(f64, f64); 4] = [(0., 0.3), (0.25, 0.3), (0.5, 0.3), (0.75, 0.25)];

impl Drip {
    fn art(self) -> (&'static str, f64, f64) {
        match self {
            Self::First => ("Blood_drip1", 131., -241.),
            Self::Second => ("Blood_drip2", 589., -565.),
            Self::Third => ("Blood_drip3", 1005., -365.),
        }
    }
}

impl Overlay {
    /// Until its first value it is as the art has it. The game sends one
    /// with every start, but not for an effect that a corrected world
    /// brings back: that one waits for the world's next tick.
    pub fn start(scene: &Scene<'_>, layer: Item, effect: Effect, priority: u8) -> Reply<Self> {
        let spawn = |symbol, name| scene.spawn(layer, scene.symbol(symbol)?, name);
        let part = |clip, name| scene.clip(clip, name).ok_or(Fault::Artwork);
        let (clip, picture) = match effect {
            Effect::Pain => {
                let clip = spawn("BloodEffect", "pain")?;
                scene.multiply(clip)?;
                let layers = [
                    part(clip, "layer_4")?,
                    part(clip, "layer_3")?,
                    part(clip, "layer_2")?,
                    part(clip, "layer_1")?,
                ];
                (clip, Picture::Pain(layers))
            }
            Effect::Blood(drip) => {
                let (symbol, x, y) = drip.art();
                let clip = spawn(symbol, "blood")?;
                scene.multiply(clip)?;
                scene.place(clip, x, y)?;
                (clip, Picture::Blood)
            }
            Effect::Grenade => {
                // The art says how its two pictures go over the scene.
                let clip = spawn("GrenadeEffect", "grenade")?;
                let mud = part(clip, "mud_layer")?;
                let flash = part(clip, "flare_layer")?;
                (clip, Picture::Grenade { mud, flash })
            }
        };
        Ok(Self {
            effect,
            priority,
            clip,
            picture,
        })
    }

    pub fn effect(&self) -> Effect {
        self.effect
    }

    pub fn priority(&self) -> u8 {
        self.priority
    }

    pub fn update(&self, scene: &Scene<'_>, value: f64) -> Reply<()> {
        match self.picture {
            Picture::Pain(layers) => {
                layers
                    .into_iter()
                    .zip(PAIN)
                    .try_for_each(|(layer, (from, over))| {
                        scene.fade(layer, (value - from).max(0.).min(over) / over)
                    })
            }
            Picture::Blood => scene.stop_at(self.clip, (value as usize).saturating_sub(1)),
            Picture::Grenade { mud, flash } => {
                scene.fade(mud, value)?;
                scene.fade(flash, value)
            }
        }
    }

    /// Over the others.
    pub fn raise(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.raise(self.clip)
    }

    pub fn end(self, scene: &Scene<'_>) -> Reply<()> {
        scene.remove(self.clip)
    }
}
