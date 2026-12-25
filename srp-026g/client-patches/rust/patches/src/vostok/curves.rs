//! The lines that the game's configs draw (curve_line_points<float,0>): how a zone hurts, how a sound gets quieter.

use engine_math::curve::Key;

use super::world::read;
use crate::raw;

/// The points of one.
///
/// # Safety
/// `curve` is a live thing's.
pub(super) unsafe fn keys(curve: raw::Curve) -> impl DoubleEndedIterator<Item = Key> + Clone {
    // SAFETY: the caller's: so many points stand there from its making on.
    unsafe {
        let first = curve.keys();
        (0..read(curve.count()) as usize).map(move |at| {
            let key = first.expect("curves: a line's points").at(at);
            Key {
                x: read(key.x()),
                value: read(key.value()),
                comes: read(key.comes()),
                leaves: read(key.leaves()),
                bends: read(key.bends()) != 0,
            }
        })
    }
}
