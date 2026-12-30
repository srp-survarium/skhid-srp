//! A skeleton: how its cook makes it of a config (0x3ACFB0), and as a pose walks it.

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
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
    /// What is drawn, and nothing a match computes with: every bone, as it is cooked. Whose bones a bullet hits says so
    /// later, of their own bones.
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

/// The order of a clip's tracks: by their bones' names' checksums, then by the names. A skeleton's bones are counted in
/// the same order, so a bone finds its track by a number and nobody looks for a name in a pose.
pub fn by_checksum(a: (u32, &[u8]), b: (u32, &[u8])) -> Ordering {
    a.cmp(&b)
}

/// A bone as a config tells it: a table in the table of the bone it hangs on.
pub trait Told<'a>: Sized {
    fn name(&self) -> &'a [u8];
    /// The parts of the body it is in, if the config says so. A bone it does not say it of is in every part.
    fn parts(&self) -> Option<u32>;
    fn children(&self) -> impl Iterator<Item = Self>;
}

/// A bone with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named<'a> {
    pub name: &'a [u8],
    /// The bone it hangs on, none for the root.
    pub parent: Option<usize>,
    pub bone: Bone,
}

/// A skeleton as its cook makes it. A bone's children lie side by side, and a bone's before those of its next sister.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cooked<'a> {
    bones: Vec<Named<'a>>,
}

impl<'a> Cooked<'a> {
    pub fn new(root: &impl Told<'a>, checksum: impl Fn(&[u8]) -> u32) -> Self {
        let mut placed = vec![Placed::on(None, root)];
        hang(0, root, &mut placed);
        let tracks = tracks(placed.iter().map(|bone| (checksum(bone.name), bone.name)).collect());
        let bones = placed.into_iter().zip(tracks).map(|(Placed { name, parent, children, parts }, track)| Named {
            name,
            parent,
            bone: Bone { children, parts, track, computed_for: Readers::PICTURE },
        });
        Self { bones: bones.collect() }
    }

    pub fn bones(&self) -> &[Named<'a>] {
        &self.bones
    }

    /// The bones' numbers, each bone before those that hang on it and those before its next sister: the order the config
    /// tells them in.
    pub fn as_told(&self) -> Vec<usize> {
        let (mut order, mut waiting) = (Vec::with_capacity(self.bones.len()), vec![0]);
        while let Some(bone) = waiting.pop() {
            order.push(bone);
            waiting.extend(self.bones[bone].bone.children.clone().rev());
        }
        order
    }
}

/// A bone in its place, before the bones are put in the order of their tracks.
struct Placed<'a> {
    name: &'a [u8],
    parent: Option<usize>,
    children: Range<usize>,
    parts: u32,
}

impl<'a> Placed<'a> {
    fn on(parent: Option<usize>, told: &impl Told<'a>) -> Self {
        Self { name: told.name(), parent, children: Range::default(), parts: told.parts().unwrap_or(u32::MAX) }
    }
}

/// Puts what hangs on a bone behind all there is, then what hangs on each of those (`add_bone` 0x3ACDA0).
fn hang<'a, T: Told<'a>>(bone: usize, told: &T, bones: &mut Vec<Placed<'a>>) {
    let first = bones.len();
    let children: Vec<T> = told.children().collect();
    if children.is_empty() {
        return;
    }
    bones.extend(children.iter().map(|child| Placed::on(Some(bone), child)));
    bones[bone].children = first..bones.len();
    for (at, child) in (first..).zip(&children) {
        hang(at, child, bones);
    }
}

/// Each bone's place in the order of the tracks. Of two with one name the first told comes first.
fn tracks(names: Vec<(u32, &[u8])>) -> Vec<u32> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_unstable_by(|&a, &b| by_checksum(names[a], names[b]).then(a.cmp(&b)));
    let mut tracks = vec![0; names.len()];
    for (track, bone) in (0..).zip(order) {
        tracks[bone] = track;
    }
    tracks
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Table(&'static str, Option<u32>, &'static [Table]);

    impl Told<'static> for &'static Table {
        fn name(&self) -> &'static [u8] {
            self.0.as_bytes()
        }

        fn parts(&self) -> Option<u32> {
            self.1
        }

        fn children(&self) -> impl Iterator<Item = Self> {
            self.2.iter()
        }
    }

    /// Two legs and an arm: the legs' own bones come behind the arm.
    static BODY: Table = Table(
        "root",
        None,
        &[Table(
            "hips",
            Some(1),
            &[
                Table("left", Some(2), &[Table("left foot", Some(2), &[])]),
                Table("arm", Some(4), &[]),
                Table("right", Some(2), &[Table("right foot", Some(2), &[])]),
            ],
        )],
    );

    #[test]
    fn sisters_lie_side_by_side_before_their_children() {
        let cooked = Cooked::new(&&BODY, |_| 0);
        let names: Vec<_> = cooked.bones().iter().map(|bone| core::str::from_utf8(bone.name).unwrap()).collect();
        assert_eq!(names, ["root", "hips", "left", "arm", "right", "left foot", "right foot"]);
        let parents: Vec<_> = cooked.bones().iter().map(|bone| bone.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(1), Some(1), Some(2), Some(4)]);
        let children: Vec<_> = cooked.bones().iter().map(|bone| bone.bone.children.clone()).collect();
        assert_eq!(children, [1..2, 2..5, 5..6, 0..0, 6..7, 0..0, 0..0]);
        assert_eq!(cooked.bones()[0].bone.parts, u32::MAX);
        assert_eq!(cooked.as_told(), [0, 1, 2, 5, 3, 4, 6]);
    }

    #[test]
    fn a_track_is_the_place_among_the_checksums() {
        // the longer a name, the less its checksum: `left foot` and `right foot` are the first two
        let cooked = Cooked::new(&&BODY, |name| u32::MAX - name.len() as u32);
        let tracks: Vec<_> = cooked.bones().iter().map(|bone| bone.bone.track).collect();
        // root, hips, left, arm, right, left foot, right foot
        assert_eq!(tracks, [5, 3, 4, 6, 2, 1, 0]);
    }
}
