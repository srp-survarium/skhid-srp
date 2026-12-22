//! Inspection in the lobby and at the range uses the same component frames. A different
//! placement can use the same mesh. A folded sight or a prebuilt body can name a different
//! mesh even when the item id has not changed. Match what the renderer actually loads.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use weapon_modules::{Affine, DictId, Kind, Placement, locator_frame};

use crate::vostok::attachments::{self, Named};
use crate::vostok::Thread;

// The weapon table's stock parts, worn parts and carriers for the four fitted modules.
// The primary optic is one of those four. The skinned body has its own entry.
pub const LIMIT: usize = 1 + weapon_modules::MAX_STOCK + weapon_modules::MAX_LOOK
    + Kind::ALL.len() * (weapon_modules::MAX_CHAIN + 1);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mesh {
    Body(&'static CStr),
    Part(&'static CStr),
}

#[derive(Clone, Copy)]
pub enum Layer {
    Body(&'static CStr),
    Part(&'static CStr, Placement),
}

impl Layer {
    pub fn mesh(&self) -> Mesh {
        match *self {
            Self::Body(path) => Mesh::Body(path),
            Self::Part(path, _) => Mesh::Part(path),
        }
    }
}

/// Exactly the visual resources of one fit, body first, optic last. Only made from the
/// weapon dictionary. Each occurrence of a repeated mesh needs a separate render instance.
pub struct Plan {
    gun: DictId,
    body: DictId,
    layers: [Option<Layer>; LIMIT],
}

impl Plan {
    fn new(gun: DictId, body: DictId, path: &'static CStr) -> Self {
        let mut layers = [None; LIMIT];
        layers[0] = Some(Layer::Body(path));
        Self { gun, body, layers }
    }

    fn push(&mut self, model: &'static CStr, at: Placement) -> Option<()> {
        *self.layers.iter_mut().find(|p| p.is_none())? = Some(Layer::Part(model, at));
        Some(())
    }

    pub fn gun(&self) -> DictId { self.gun }

    pub fn body(&self) -> DictId { self.body }

    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter().flatten()
    }

    pub fn indices_in(&self, before: Option<&Self>) -> [Option<usize>; LIMIT] {
        let mut from = [None; LIMIT];
        if let Some(before) = before {
            let mut used = [false; LIMIT];
            for (at, layer) in self.layers().enumerate() {
                if let Some((index, _)) = before.layers().enumerate().find(|&(i, old)| !used[i] && old.mesh() == layer.mesh()) {
                    used[index] = true;
                    from[at] = Some(index);
                }
            }
        }
        from
    }

    /// The engine's dropped pose, in the body's frame. Validate every bone before changing
    /// the scene. The body then turns as one piece with all its attachments.
    pub fn frames(&self, bones: &[[f32; 16]]) -> Option<[Affine; LIMIT]> {
        let mut frames = [Affine::IDENTITY; LIMIT];
        for (frame, layer) in frames.iter_mut().zip(self.layers()) {
            if let Layer::Part(_, at) = *layer {
                let bone = Affine::from_matrix(bones.get(usize::from(at.bone.0))?);
                *frame = locator_frame(&Affine::IDENTITY, &at, &bone, &Affine::IDENTITY);
                if !frame.matrix().iter().all(|v| v.is_finite()) { return None; }
            }
        }
        Some(frames)
    }
}

pub fn from_named(thread: &Thread, named: Named) -> Option<Plan> {
    let (body, wanted) = crate::attachments::body(named);
    let gun = attachments::modules(thread)?.gun(body)?;
    let bare = weapon_modules::resolve_bare(gun, wanted).ok()?;
    let mut plan = Plan::new(named.gun, body, gun.bare());
    for part in bare.parts() {
        plan.push(part.model(), part.at)?;
    }
    if let Some(optic) = bare.optic {
        plan.push(optic.module.model(), optic.frame)?;
    }
    Some(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_modules::BoneIndex;

    const ROOT: Placement = Placement { bone: BoneIndex(0), offset: Affine::IDENTITY };

    #[test]
    fn only_a_new_mesh_needs_a_request_even_when_the_rail_moves() {
        let mut before = Plan::new(DictId::new(1).unwrap(), DictId::new(1).unwrap(), c"body");
        before.push(c"sight", ROOT).unwrap();
        before.push(c"grip", ROOT).unwrap();
        let mut after = Plan::new(before.gun(), before.body(), c"body");
        after.push(c"rail", ROOT).unwrap();
        after.push(c"sight", Placement { bone: BoneIndex(1), ..ROOT }).unwrap();
        after.push(c"grip", ROOT).unwrap();
        assert_eq!(&after.indices_in(Some(&before))[..4], &[Some(0), None, Some(1), Some(2)]);
        assert!(after.frames(&[Affine::IDENTITY.matrix()]).is_none());
        let mut moved = Affine::IDENTITY.matrix();
        moved[12] = 0.125;
        let frames = after.frames(&[Affine::IDENTITY.matrix(), moved]).unwrap();
        assert_eq!(frames[2].matrix()[12], 0.125);
        assert_eq!(frames[3].matrix()[12], 0.0);
    }

    #[test]
    fn duplicate_meshes_need_separate_instances_and_a_new_body_replaces_only_the_body() {
        let mut before = Plan::new(DictId::new(1).unwrap(), DictId::new(1).unwrap(), c"stock");
        before.push(c"clip", ROOT).unwrap();
        let mut after = Plan::new(before.gun(), DictId::new(2).unwrap(), c"other");
        after.push(c"clip", ROOT).unwrap();
        after.push(c"clip", ROOT).unwrap();
        assert_eq!(&after.indices_in(Some(&before))[..3], &[None, Some(1), None]);
        assert_eq!(&after.indices_in(Some(&after))[..3], &[Some(0), Some(1), Some(2)]);
    }
}
