//! Whether a friend is drawn, by where the player's eye is.

/// The eye is in a friend this near his upright axis, across, metres. His body is 0.38 m in radius; what he
/// wears and the camera's near plane take the rest.
const IN_M: f32 = 0.55;
/// Once hidden he is drawn again only this far off, so that the edge does not flicker.
const OUT_M: f32 = 0.65;
/// How far under his feet and over them an eye is still in him, metres.
const UNDER_M: f32 = 0.2;
const OVER_M: f32 = 2.0;

/// Whether the friend whose feet are at `feet` is hidden from an eye at `eye`; `hidden`: he was so the frame
/// before. World coordinates, y up.
pub fn hides(eye: [f32; 3], feet: [f32; 3], hidden: bool) -> bool {
    let (x, up, z) = (eye[0] - feet[0], eye[1] - feet[1], eye[2] - feet[2]);
    let within = if hidden { OUT_M } else { IN_M };
    x * x + z * z < within * within && up > -UNDER_M && up < OVER_M
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEET: [f32; 3] = [10.0, 3.0, -4.0];

    fn eye(across: f32, up: f32) -> [f32; 3] {
        [FEET[0] + across, FEET[1] + up, FEET[2]]
    }

    #[test]
    fn a_friend_is_hidden_only_while_the_eye_is_in_him() {
        assert!(hides(eye(0.0, 1.6), FEET, false));
        assert!(hides(eye(0.5, 1.1), FEET, false), "crouched, at his shoulder");
        assert!(!hides(eye(0.6, 1.6), FEET, false));
        assert!(!hides(eye(0.0, 2.4), FEET, false), "over his head");
        assert!(!hides(eye(0.0, -1.0), FEET, false), "a floor below");
    }

    #[test]
    fn a_hidden_friend_comes_back_a_little_farther_off() {
        assert!(hides(eye(0.6, 1.6), FEET, true));
        assert!(!hides(eye(0.7, 1.6), FEET, true));
    }
}
