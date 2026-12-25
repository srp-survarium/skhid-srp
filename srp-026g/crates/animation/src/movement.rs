//! How the clips that play move their object.

use engine_math::Vec3;

use crate::clip::{Clip, FRAMES_A_SECOND};

/// How far one clip has moved its object from the place the object was last set to.
#[derive(Clone, Copy, Debug)]
pub enum Moved<'a> {
    /// While weights change it is gathered as time goes, each part by the weight of its moment.
    Gathered(Vec3),
    /// With steady weights it is where the clip's first bone is now, from where that was.
    Since { clip: Clip<'a>, seconds: f32, start: Vec3 },
}

impl Moved<'_> {
    fn place(self) -> Vec3 {
        match self {
            Self::Gathered(place) => place,
            Self::Since { clip, seconds, start } => clip.root().place(seconds * FRAMES_A_SECOND) - start,
        }
    }
}

/// How far several clips have moved it together, each by its weight (0x3B2D20).
pub fn together<'a>(clips: impl Iterator<Item = (Moved<'a>, f32)>) -> Vec3 {
    clips.fold(Vec3::ZERO, |sum, (moved, weight)| sum + moved.place() * weight)
}
