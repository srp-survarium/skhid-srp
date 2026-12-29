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

/// Players, or objects, by the id the game lists them with. The `look` is
/// what one is drawn as, the `body` its handles.
pub(super) struct Crowd<Id, Look, Body>(BTreeMap<Id, Standing<Look, Body>>);

impl<Id: Ord, Look: PartialEq, Body: Copy + Into<Item>> Crowd<Id, Look, Body> {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Who is not in the list goes. Who looks otherwise than before is made
    /// anew, over the others. Nobody is placed yet (`settle`).
    pub fn list(
        &mut self,
        scene: &Scene<'_>,
        rows: impl IntoIterator<Item = (Id, Look, Spot)>,
        mut make: impl FnMut(&Id, &Look) -> Reply<Body>,
    ) -> Reply<()> {
        let mut gone = std::mem::take(&mut self.0);
        for (id, look, spot) in rows {
            let body = match gone.remove(&id) {
                Some(old) if old.look == look => old.body,
                old => {
                    if let Some(old) = old {
                        scene.remove(old.body)?;
                    }
                    make(&id, &look)?
                }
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

    pub fn each(&mut self) -> impl Iterator<Item = (&Id, &Look, &mut Body)> {
        self.0
            .iter_mut()
            .map(|(id, one)| (id, &one.look, &mut one.body))
    }
}
