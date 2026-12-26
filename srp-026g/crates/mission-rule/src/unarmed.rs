//! A man with no gun to be seen. The clips of a calm man are made round a long gun, so without one he would stand
//! as if he held it ready: where he stands with nothing told he stands at rest instead, with the clip of
//! [`REST_CLIP`], and his hands are where his clips have them.

use crate::{ClipSlot, Place, State, twins};

/// The row of the motions' list that such a man stands with: at rest, the arms hanging.
pub const REST_CLIP: &str = "srp_scene_rest";

/// Its place in that list.
pub fn rest_clip() -> Option<ClipSlot> {
    twins::named(REST_CLIP)
}

impl State {
    /// Whether the man at `place`, a player too, has no gun to be seen and is on his feet: a fallen man keeps the
    /// clips of one who lies.
    pub fn unarmed(&self, place: Place) -> bool {
        self.stowed(place) && !self.lies(place)
    }
}

#[cfg(test)]
mod tests;
