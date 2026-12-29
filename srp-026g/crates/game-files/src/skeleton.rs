// SPDX-License-Identifier: GPL-3.0-or-later
//! The bones of a skinned model, as plain data: which skeleton it hangs on (`skeleton`), how that skeleton's bones hang
//! together (`<name>.skeleton`), and where the bones stand when nothing moves (`render/bind_pose`).

use crate::Path;
use crate::config::{Table, Text, Value, parse, text};
use crate::fault::{Fault, ParseError, Parsed, Wrong};
use crate::names::{SkeletonName, SkinnedName};
use crate::space::{Angles, Own, Placement, Point, Scale};

/// A bone's number in a vertex is a byte, so no more can be used.
const MOST_BONES: usize = 256;

impl<'bytes> SkeletonName<'bytes> {
    /// `<model>.skinned_model/skeleton`.
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            let name = fields.text("skeleton")?;
            match name.strip_prefix("resources/") {
                Some(name) => Self::new(name.to_owned()).map_err(Fault::Name),
                None => Err(Fault::Name(crate::PathError(name.into_owned()))),
            }
            .map_err(|fault| Wrong::from(fault).under("skeleton"))
        })
    }
}

/// `<name>.skeleton`. A parent comes before its children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton<'bytes> {
    bones: Vec<Bone<'bytes>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bone<'bytes> {
    pub name: Text<'bytes>,
    /// A place in [`Skeleton::bones`], before this one; `None` for the one that hangs on the object itself.
    pub parent: Option<usize>,
    /// The parts of a body that the bone belongs to, one bit each.
    pub parts: i32,
}

/// The table that all bones are in: the object, and no bone.
const OBJECT: &str = "object_movement";

impl<'bytes> Skeleton<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            let bones = fields.map(OBJECT, |name, value| Ok((name, value)))?;
            let mut skeleton = Self { bones: Vec::new() };
            for (name, value) in bones {
                (skeleton.hang(name.clone(), value, None))
                    .map_err(|wrong| wrong.under(&name).under(OBJECT))?;
            }
            Ok(skeleton)
        })
    }

    pub fn bones(&self) -> &[Bone<'bytes>] {
        &self.bones
    }

    /// Adds the bone and all that hang on it. Each call adds one, so the limit ends a file whose tables run in a ring.
    fn hang(
        &mut self,
        name: Text<'bytes>,
        value: Value<'bytes>,
        parent: Option<usize>,
    ) -> Parsed<()> {
        if self.bones.len() == MOST_BONES {
            return Err(Fault::TooMany {
                what: "bones",
                most: MOST_BONES,
            }
            .into());
        }
        let table: Table<'bytes> = value.named()?;
        let mut parts = None;
        let mut children = Vec::new();
        for entry in table.entries() {
            match entry? {
                (key, Value::Whole(bits)) if key == "mask" => parts = Some(bits),
                child => children.push(child),
            }
        }
        let this = self.bones.len();
        self.bones.push(Bone {
            name,
            parent,
            parts: parts.ok_or_else(|| Wrong::from(Fault::Missing).under("mask"))?,
        });
        for (name, value) in children {
            (self.hang(name.clone(), value, Some(this))).map_err(|wrong| wrong.under(&name))?;
        }
        Ok(())
    }
}

/// `render/bind_pose`: the bones that a vertex and a locator number, in that order. It is not the skeleton's order.
///
/// A bone here can be missing from the skeleton, and the file is right: our own content adds `SrpHeadwear` to 17 helmets
/// (`scripts/content-edit/headwear.py`), so that they can come off a body. Whoever makes the pose places such a bone.
#[derive(Clone, Debug, PartialEq)]
pub struct BindPose<'bytes> {
    pub bones: Vec<PosedBone<'bytes>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PosedBone<'bytes> {
    pub name: Text<'bytes>,
    /// In the model's frame, not in its parent's. The file's own bits; its scale is 1 up to rounding in every file.
    pub place: Placement<Own>,
}

impl<'bytes> BindPose<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        Self::of(bytes).map_err(|wrong| wrong.of(path))
    }

    /// `u16` count, and for each bone its name up to a NUL and nine `f32`.
    fn of(bytes: &'bytes [u8]) -> Parsed<Self> {
        let past_end = |rest: &[u8], length| Fault::PastEnd {
            offset: (bytes.len() - rest.len()) as u64,
            length,
        };
        let (count, mut rest) =
            (bytes.split_first_chunk::<2>()).ok_or_else(|| past_end(bytes, 2))?;
        let count = usize::from(u16::from_le_bytes(*count));
        if count > MOST_BONES {
            let (what, most) = ("bones", MOST_BONES);
            return Err(Fault::TooMany { what, most }.into());
        }
        let mut bones = Vec::with_capacity(count);
        for index in 0..count {
            let mut bone = || {
                let end = (rest.iter().position(|&byte| byte == 0))
                    .ok_or_else(|| past_end(rest, rest.len() + 1))?;
                let (name, tail) = rest.split_at(end);
                let tail = &tail[1..];
                let (numbers, after) =
                    (tail.split_first_chunk::<36>()).ok_or_else(|| past_end(tail, 36))?;
                rest = after;
                let (words, _) = numbers.as_chunks::<4>();
                let numbers: [f32; 9] = std::array::from_fn(|i| f32::from_le_bytes(words[i]));
                if let Some(wrong) = numbers.iter().find(|number| !number.is_finite()) {
                    return Err(Fault::NotFinite(*wrong));
                }
                let [x, y, z, a, b, c, sx, sy, sz] = numbers;
                Ok(PosedBone {
                    name: text(name),
                    place: Placement {
                        position: Point::new([x, y, z]),
                        rotation: Angles([a, b, c]),
                        scale: Scale([sx, sy, sz]),
                    },
                })
            };
            bones.push(bone().map_err(|fault| Wrong::from(fault).at(index).under("bones"))?);
        }
        if rest.is_empty() {
            Ok(Self { bones })
        } else {
            Err(Fault::Count {
                what: "bytes after the last bone",
                found: rest.len(),
                wanted: 0,
            }
            .into())
        }
    }
}

impl SkinnedName<'_> {
    /// The file with the name of the model's skeleton.
    pub fn skeleton(&self) -> Path {
        self.beside("skeleton")
    }

    pub fn bind_pose(&self) -> Path {
        self.beside("render/bind_pose")
    }
}

#[cfg(test)]
mod tests {
    use super::Skeleton;
    use crate::Fault;
    use crate::build::{I, bytes, path, table};

    #[test]
    fn bones_hang_from_the_ones_before_them_and_a_ring_of_tables_ends() {
        let leaf = table(&[("mask", I(2))]);
        let root = table(&[
            ("mask", I(1)),
            ("arm", table(&[("hand", leaf.clone()), ("mask", I(2))])),
            ("leg", leaf),
        ]);
        let mut file = bytes(&table(&[("object_movement", table(&[("root", root)]))]));
        let skeleton = Skeleton::parse(&path(), &file).expect("a skeleton");
        let bones: Vec<_> = (skeleton.bones.iter())
            .map(|bone| (bone.name.as_ref(), bone.parent, bone.parts))
            .collect();
        let expected = [
            ("root", None, 1),
            ("arm", Some(0), 2),
            ("hand", Some(1), 2),
            ("leg", Some(0), 2),
        ];
        assert_eq!(bones, expected);

        // The data of a table's value is where its entries are, and the first entry of a table of one is there.
        let long = |file: &[u8], at: usize| {
            u64::from_le_bytes(std::array::from_fn(|i| file[at + i])) as usize
        };
        let object = long(&file, 0);
        let root = long(&file, object);
        let entries = long(&file, root);
        // `arm` gets the entries and the count of `root`.
        let arm = entries + 24;
        let of_root: Vec<_> = file[root..root + 8].to_vec();
        file[arm..arm + 8].copy_from_slice(&of_root);
        file[arm + 22] = 3;
        let error = Skeleton::parse(&path(), &file).expect_err("a ring");
        assert_eq!(
            error.fault,
            Fault::TooMany {
                what: "bones",
                most: 256
            }
        );
    }
}
