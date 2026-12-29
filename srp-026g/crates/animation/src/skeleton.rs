//! A skeleton as a pose walks it.

use alloc::vec::Vec;
use core::ops::Range;

/// One bone of a skeleton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bone {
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
    /// What is drawn, and nothing a match computes with.
    pub const PICTURE: Self = Self(1);

    pub fn any_of(self, others: Readers) -> bool {
        self.0 & others.0 != 0
    }
}

/// Some of a skeleton's bones, by number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoneSet([u32; 4]);

impl BoneSet {
    pub const NONE: Self = Self([0; 4]);

    pub fn insert(&mut self, bone: usize) {
        self.0[bone / 32] |= 1 << (bone % 32);
    }

    pub fn has(&self, bone: usize) -> bool {
        self.0.get(bone / 32).is_some_and(|word| word & 1 << (bone % 32) != 0)
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::NONE
    }

    pub fn with(&self, others: &Self) -> Self {
        Self(core::array::from_fn(|word| self.0[word] | others.0[word]))
    }

    pub fn without(&self, others: &Self) -> Self {
        Self(core::array::from_fn(|word| self.0[word] & !others.0[word]))
    }

    /// All the bones that are not in it.
    pub fn others(&self) -> Self {
        Self(self.0.map(|word| !word))
    }
}

impl FromIterator<usize> for BoneSet {
    fn from_iter<Bones: IntoIterator<Item = usize>>(bones: Bones) -> Self {
        let mut set = Self::NONE;
        bones.into_iter().for_each(|bone| set.insert(bone));
        set
    }
}

/// A skeleton's bones by number. Bone 0 is the root (`object_movement`), which moves the object and has no matrix; its
/// first child is bone 1, and bone `n`'s matrix is the `n - 1`th of a pose.
pub trait Skeleton {
    fn bone(&self, index: usize) -> Bone;
    /// The bone it hangs on. The root's children hang on the object's own place, and the root on nothing.
    fn parent(&self, index: usize) -> Option<usize>;
}

/// What is told of a bone to those who ask the clips for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sought {
    /// Its number in the skeleton.
    pub(crate) index: usize,
    pub(crate) track: u32,
    pub(crate) parts: u32,
}

/// A bone that a question asks for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked {
    pub(crate) bone: Sought,
    /// Where among those asked the bone it hangs on is; none for one that hangs on the object.
    pub(crate) parent: Option<usize>,
    /// Its children in the skeleton: from which on, and which is none of them any more.
    children: (usize, usize),
}

/// The bones a question asks for, parent before child, each of the skeleton's bones read once: a bone nobody reads is left out
/// with all that hangs on it. The list is the queue of the walk too.
pub(crate) fn ask(skeleton: &impl Skeleton, readers: Readers, asked: &mut Vec<Asked>) {
    asked.clear();
    let hang = |children: Range<usize>, parent, asked: &mut Vec<Asked>| {
        for index in children {
            let Bone { children, parts, track, computed_for } = skeleton.bone(index);
            if computed_for.any_of(readers) {
                let bone = Sought { index, track, parts };
                asked.push(Asked { bone, parent, children: (children.start, children.end) });
            }
        }
    };
    hang(skeleton.bone(0).children, None, asked);
    let mut parent = 0;
    while let Some(&Asked { children: (first, end), .. }) = asked.get(parent) {
        hang(first..end, Some(parent), asked);
        parent += 1;
    }
}
