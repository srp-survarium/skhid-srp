//! Patch 530: the kit screen's panel shows a kit as the player would have it (docs/notes/kit-panel.md).
//!
//! The game gives the hud movie each kit's items once, at the match's start, with a count of pockets
//! and containers that leaves out what the worn items give (0x2360B0, 0x236151: the kit's own
//! modifiers alone), and never the artefacts, which are the match's. The movie asks for both when
//! the mouse is on a kit's tab, `srp_kit_preview(kit)`, answered `root.srp_kit_preview(kit, pockets,
//! containers, own, six dictionary ids)`: the first `own` ids are the artefacts the kit holds, the
//! ones after them those Courier would bring from the kit the player is in, 0 for none.
//!
//! Courier's part is patch 109's own: the kit that gives (`artefact_courier::giver`) and the
//! artefacts it holds in their order (`Inventory::kit_artefacts`), as many as there are empty
//! containers. Only reads: nothing a match computes.
#![forbid(unsafe_code)]

use crate::artefact_courier::{Kit, giver, leaving};
use crate::vostok::kit_preview::LocalKits;
use crate::vostok::{Context, Flow, HudCall, KitPreviewOnHudCallExit};

/// The quick positions of a kit, pockets and containers together (slots 13..18).
pub const POSITIONS: usize = 6;

/// What a kit's containers would hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// The artefacts' dictionary ids, in container order; 0 past the last.
    pub ids: [u16; POSITIONS],
    /// How many of them the kit holds itself; the others come by Courier.
    pub own: usize,
}

impl Held {
    /// The kit's `own` artefacts, then those that `come`, in `containers` containers.
    pub fn of(containers: usize, own: impl Iterator<Item = u16>, come: impl Iterator<Item = u16>) -> Held {
        let mut held = Held::default();
        let mut places = held.ids.iter_mut().take(containers);
        for (id, place) in own.zip(places.by_ref()) {
            *place = id;
            held.own += 1;
        }
        for (place, id) in places.zip(come) {
            *place = id;
        }
        held
    }
}

pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<KitPreviewOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() != b"srp_kit_preview" {
        return Flow::Continue;
    }
    let kit = call.string_argument(0).and_then(|text| Kit::parse(text.to_bytes().first()?.wrapping_sub(b'0')));
    if let Some((kit, kits)) = kit.zip(LocalKits::of(&call)) {
        let (pockets, containers) = (kits.pockets(kit), kits.containers(kit));
        let place = kits.place();
        let from = giver(kits.skills(kit), leaving(place.into(), kits.current(), kit.get()), place, kit);
        let held = Held::of(containers.into(), kits.artefacts(kit), from.into_iter().flat_map(|from| kits.artefacts(from)));
        let [a, b, c, d, e, f] = held.ids.map(u32::from);
        call.answer(c"root.srp_kit_preview",
                    &[kit.get().into(), pockets.into(), containers.into(), held.own as u32, a, b, c, d, e, f]);
    }
    Flow::Exit(KitPreviewOnHudCallExit::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(containers: usize, own: &[u16], come: &[u16]) -> Held {
        Held::of(containers, own.iter().copied(), come.iter().copied())
    }

    #[test]
    fn courier_fills_only_the_empty_containers() {
        assert_eq!(held(3, &[7], &[8, 9, 10]), Held { ids: [7, 8, 9, 0, 0, 0], own: 1 });
        assert_eq!(held(1, &[7], &[8]), Held { ids: [7, 0, 0, 0, 0, 0], own: 1 });
        assert_eq!(held(2, &[], &[8]), Held { ids: [8, 0, 0, 0, 0, 0], own: 0 });
        assert_eq!(held(0, &[], &[8]), Held::default());
    }
}
