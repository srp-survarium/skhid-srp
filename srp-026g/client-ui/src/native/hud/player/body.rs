//! The figure of the body. A hurt part is yellow and comes in with its
//! wounds; past its break point it stays as it is and turns red.
#![forbid(unsafe_code)]
use super::{BodyPart, Condition};
use crate::ui::{Clip, Scene, Tint};
use ui_model::{Fault, Reply};

struct Limb {
    clip: Clip,
    condition: Condition,
}

impl Condition {
    /// The colour, and how much of it.
    fn colour(self) -> (u32, f64) {
        const RED: u32 = 0xFF0000;
        /// The green that makes the red yellow.
        const GREEN: f64 = 180.;
        const MOST: f64 = 0.5;
        let with_green = |share: f64| RED | ((share * GREEN) as u32) << 8;
        match self {
            Self::Whole => (with_green(1.), 0.),
            Self::Hurt(down) => (with_green(1.), MOST * down),
            Self::Broken(left) => (with_green(left), MOST),
        }
    }
}

pub(super) struct Body {
    figure: Clip,
    /// By `BodyPart`.
    limbs: [Limb; 6],
}

impl Body {
    pub fn new(scene: &Scene<'_>, block: Clip) -> Reply<Self> {
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let figure = part(block, "criticalInd")?;
        // The art's marks of radiation, poison and bleeding: the game has
        // no word for them.
        for unused in ["radInd", "toxInd", "bleedInd"] {
            scene.show(part(figure, unused)?, false)?;
        }
        let limb = |name| -> Reply<Limb> {
            Ok(Limb {
                clip: part(figure, name)?,
                condition: Condition::Whole,
            })
        };
        scene.show(figure, false)?;
        Ok(Self {
            figure,
            limbs: [
                limb("lHand")?,
                limb("rHand")?,
                limb("lLeg")?,
                limb("rLeg")?,
                limb("head")?,
                limb("body")?,
            ],
        })
    }

    pub fn set(&mut self, scene: &Scene<'_>, part: BodyPart, condition: Condition) -> Reply<()> {
        let limb = &mut self.limbs[part as usize];
        limb.condition = condition;
        let (rgb, alpha) = condition.colour();
        scene.tint(limb.clip, Tint::Solid(rgb))?;
        scene.fade(limb.clip, alpha)?;
        let whole = self
            .limbs
            .iter()
            .all(|limb| limb.condition == Condition::Whole);
        scene.show(self.figure, !whole)
    }
}
