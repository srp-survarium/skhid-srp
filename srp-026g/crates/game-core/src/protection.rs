//! What a thing in use keeps off a part of its user's body, of one kind of hit: a medicine, an oxygen tank.

/// What is left of a hit's damage. The coefficient is asked for only if something is.
pub fn left(damage: f32, threshold: f32, coefficient: impl FnOnce() -> f32) -> f32 {
    if threshold > damage { 0.0 } else { (damage - threshold) * coefficient() }
}
