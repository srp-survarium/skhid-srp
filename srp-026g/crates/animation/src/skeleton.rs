//! A skeleton as a pose walks it.

use core::ops::Range;

/// One bone of a skeleton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bone {
    /// The bone it hangs on. The root's children hang on the object's own place, and the root on nothing.
    pub parent: Option<usize>,
    /// Its children, side by side.
    pub children: Range<usize>,
    /// The parts of the body it is in; a clip plays on some of them.
    pub parts: u32,
    /// Which of a clip's tracks is its own.
    pub track: u32,
    /// Who asks for its matrix.
    pub computed_for: Readers,
}

/// Who reads a bone's matrix, a bit each: the picture, what a bullet hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readers(pub u8);

impl Readers {
    pub fn any_of(self, others: Readers) -> bool {
        self.0 & others.0 != 0
    }
}

/// A skeleton's bones by number. Bone 0 is the root (`object_movement`), which moves the object and has no matrix; its
/// first child is bone 1, and bone `n`'s matrix is the `n - 1`th of a pose.
pub trait Skeleton {
    fn bone(&self, index: usize) -> Bone;

    /// The bone it hangs on, for who asks nothing else.
    fn parent(&self, index: usize) -> Option<usize> {
        self.bone(index).parent
    }
}
