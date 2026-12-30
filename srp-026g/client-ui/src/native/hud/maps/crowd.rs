//! What stands on a map by the game's last list of it.
#![forbid(unsafe_code)]
use super::{Pixel, Spot};
use crate::ui::{Item, Scene};
use std::collections::BTreeMap;
use ui_model::Reply;

struct Standing<Look, Body> {
    look: Look,
    body: Body,
    spot: Spot,
}

/// The handles of one who stands on a map, drawn as a `Look`.
pub(super) trait Body<Look>: Copy + Into<Item> {
    /// Draws another look into it, where it stands among the others.
    /// `false` when that takes another body.
    fn redraw(&mut self, _: &Scene<'_>, _before: &Look, _now: &Look) -> Reply<bool> {
        Ok(false)
    }
}

/// Players, objects, or what a mode marks, by the id they are listed with.
/// The `look` is what one is drawn as, the `body` its handles.
pub(super) struct Crowd<Id, Look, Body>(BTreeMap<Id, Standing<Look, Body>>);

impl<Id: Ord, Look: PartialEq, B: Body<Look>> Crowd<Id, Look, B> {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Who is not in the list goes. Who takes another body than before is
    /// made anew, over the others. Nobody is placed yet (`settle`).
    pub fn list(
        &mut self,
        scene: &Scene<'_>,
        rows: impl IntoIterator<Item = (Id, Look, Spot)>,
        mut make: impl FnMut(&Id, &Look) -> Reply<B>,
    ) -> Reply<()> {
        let mut gone = std::mem::take(&mut self.0);
        for (id, look, spot) in rows {
            let body = match gone.remove(&id) {
                Some(mut old) => {
                    if old.look != look && !old.body.redraw(scene, &old.look, &look)? {
                        scene.remove(old.body)?;
                        old.body = make(&id, &look)?;
                    }
                    old.body
                }
                None => make(&id, &look)?,
            };
            self.0.insert(id, Standing { look, body, spot });
        }
        gone.into_values()
            .try_for_each(|old| scene.remove(old.body))
    }

    pub fn clear(&mut self, scene: &Scene<'_>) -> Reply<()> {
        std::mem::take(&mut self.0)
            .into_values()
            .try_for_each(|one| scene.remove(one.body))
    }

    pub fn settle(&self, scene: &Scene<'_>, place: impl Fn(Spot) -> Pixel) -> Reply<()> {
        self.0.values().try_for_each(|one| {
            let at = place(one.spot);
            scene.place(one.body, at.x, at.y)
        })
    }

    pub fn turn(&self, scene: &Scene<'_>, degrees: f64) -> Reply<()> {
        self.0
            .values()
            .try_for_each(|one| scene.turn(one.body, degrees))
    }

    pub fn each(&mut self) -> impl Iterator<Item = (&Id, &Look, &mut B)> {
        self.0
            .iter_mut()
            .map(|(id, one)| (id, &one.look, &mut one.body))
    }
}
