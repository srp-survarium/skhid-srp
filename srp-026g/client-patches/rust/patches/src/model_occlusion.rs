//! Patch 392: the hi-Z occlusion leaves a world surface out only on an answer of its own, from a
//! test of a view it was in (renderer-026g.md 5.7; the owner, live revision 97, on level_05's
//! tunnel: walls and trees missing for a frame or two as he turns round a corner).
//!
//! Each surface of the camera's list keeps the hi-Z's last answer (+61h), and the frame's filter
//! leaves out those answered occluded. On a frame whose results came in (a pass) each surface
//! stores the answer at the index it took in the last pass, then takes its place in this frame's
//! list as its index; the query sent then tests the depth of the frame before with that frame's
//! camera (render_model_bounds draws with the matrices of its last call). A surface that comes
//! into view:
//! - keeps the answer it had when last in view, from another place perhaps, until the next pass;
//! - reads at that pass the answer at its old index: another surface's;
//! - is tested in that pass against the view before, where it was not (off that screen), and
//!   reads that at the next.
//!
//! Each step can leave it out for a frame. Here the places of the last pass are kept, each with
//! whether its query tests a view its surface was in. A surface keeps its place only while it
//! stays in the list (checked every frame); one in the list without a place came into view and
//! is drawn. At a pass a surface whose place is not its own one, tested in view, reads no answer
//! and is stored visible, as a surface never queried. First-person surfaces keep patch 213's
//! rule, lights and probes patch 190's.

#![forbid(unsafe_code)]

use crate::vostok::occlusion::{CameraSurfaces, QueryIndex, SurfaceId};
use crate::vostok::{Context, Flow, Lock, NoExit};

/// The places kept: a surface further down the list is drawn whatever it is answered.
const PLACES: usize = 8192;
const WORDS: usize = PLACES / 64;

/// The camera's list as the rule reads it: a surface's id and index, and the two things the rule
/// may do to it.
trait Listing {
    fn len(&self) -> usize;
    fn id(&self, at: usize) -> SurfaceId;
    fn query_index(&self, at: usize) -> Option<QueryIndex>;
    /// The next pass reads no answer for it (stored visible).
    fn forget_answer(&self, at: usize);
    /// Drawn this frame.
    fn show(&self, at: usize);
}

impl Listing for CameraSurfaces<'_> {
    fn len(&self) -> usize {
        self.count()
    }

    fn id(&self, at: usize) -> SurfaceId {
        self.at(at).id()
    }

    fn query_index(&self, at: usize) -> Option<QueryIndex> {
        self.at(at).query_index()
    }

    fn forget_answer(&self, at: usize) {
        self.at(at).forget_answer();
    }

    fn show(&self, at: usize) {
        self.at(at).show();
    }
}

/// A set of places.
#[derive(Clone, Copy)]
struct Places([u64; WORDS]);

impl Places {
    const NONE: Places = Places([0; WORDS]);

    fn has(&self, place: usize) -> bool {
        place < PLACES && self.0[place / 64] & 1 << (place % 64) != 0
    }

    fn add(&mut self, place: usize) {
        if place < PLACES {
            self.0[place / 64] |= 1 << (place % 64);
        }
    }
}

/// The last pass's places whose surface has stayed in view since.
struct Kept {
    /// Each place's surface, none once it left the list.
    surfaces: [Option<SurfaceId>; PLACES],
    /// The places whose query tests a view their surface was in.
    tested: Places,
    /// How many places the last pass gave (at most `PLACES`).
    len: usize,
}

impl Kept {
    const NONE: Kept = Kept { surfaces: [None; PLACES], tested: Places::NONE, len: 0 };

    /// The place the surface at `at` holds: the index it took in the last pass, while it has
    /// stayed in view since.
    fn place_of(&self, list: &impl Listing, at: usize) -> Option<usize> {
        let QueryIndex(index) = list.query_index(at)?;
        let place = index as usize;
        (place < self.len && self.surfaces[place] == Some(list.id(at))).then_some(place)
    }

    /// Every frame, once the list is made (and a pass's answers stored): a place whose surface
    /// is not in the list goes; a surface with no place is drawn.
    fn frame(&mut self, list: &impl Listing) {
        let mut seen = Places::NONE;
        for at in 0..list.len() {
            match self.place_of(list, at) {
                Some(place) => seen.add(place),
                None => list.show(at),
            }
        }
        for place in 0..self.len {
            if !seen.has(place) {
                self.surfaces[place] = None;
            }
        }
    }

    /// A pass, before it reads its answers: a surface reads its own only from its place, tested
    /// in view. Then the places of this pass: each surface's index is its place in the list,
    /// and its query tests the frame before's view, which a surface with a place was in.
    fn pass(&mut self, list: &impl Listing) {
        let mut in_view = Places::NONE;
        for at in 0..list.len() {
            let place = self.place_of(list, at);
            if !place.is_some_and(|place| self.tested.has(place)) {
                list.forget_answer(at);
            }
            if place.is_some() {
                in_view.add(at);
            }
        }
        self.len = list.len().min(PLACES);
        for at in 0..self.len {
            self.surfaces[at] = Some(list.id(at));
        }
        self.tested = in_view;
    }
}

static KEPT: Lock<Kept> = Lock::new(Kept::NONE);

/// `hiz.models_pass`: occlusion_culling about to read this frame's answers.
pub fn on_models_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(list) = CameraSurfaces::at_models_pass(ctx) {
        KEPT.with(ctx.thread(), |kept| kept.pass(&list));
    }
    Flow::Continue
}

/// `hiz.camera_list`: every frame, the list made, before the seen loop and the filter.
pub fn on_camera_list(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(list) = CameraSurfaces::at_camera_list(ctx) {
        KEPT.with(ctx.thread(), |kept| kept.frame(&list));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A camera list and its surfaces' fields: index (+40h, None as -1) and stored answer (+61h).
    struct Fake {
        list: Vec<u32>,
        index: RefCell<std::collections::HashMap<u32, Option<u32>>>,
        occluded: RefCell<std::collections::HashMap<u32, bool>>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake { list: Vec::new(), index: RefCell::default(), occluded: RefCell::default() }
        }

        /// The frame's list (surfaces by id).
        fn view(&mut self, ids: &[u32]) {
            self.list = ids.to_vec();
        }

        /// The native pass after the hook: each surface stores the answer at its index (none: visible),
        /// then takes its place as its index.
        fn native_pass(&self, answers: &dyn Fn(u32) -> bool) {
            for (place, &id) in self.list.iter().enumerate() {
                let index = self.index.borrow().get(&id).copied().flatten();
                self.occluded.borrow_mut().insert(id, index.is_some_and(answers));
                self.index.borrow_mut().insert(id, Some(place as u32));
            }
        }

        fn drawn(&self, id: u32) -> bool {
            !self.occluded.borrow().get(&id).copied().unwrap_or(false)
        }
    }

    impl Listing for Fake {
        fn len(&self) -> usize {
            self.list.len()
        }
        fn id(&self, at: usize) -> SurfaceId {
            SurfaceId::test(self.list[at])
        }
        fn query_index(&self, at: usize) -> Option<QueryIndex> {
            self.index.borrow().get(&self.list[at]).copied().flatten().map(QueryIndex)
        }
        fn forget_answer(&self, at: usize) {
            self.index.borrow_mut().insert(self.list[at], None);
        }
        fn show(&self, at: usize) {
            self.occluded.borrow_mut().insert(self.list[at], false);
        }
    }

    /// One frame with results: the hook, the native pass, the frame hook.
    fn frame_with_pass(kept: &mut Kept, fake: &Fake, answers: &dyn Fn(u32) -> bool) {
        kept.pass(fake);
        fake.native_pass(answers);
        kept.frame(fake);
    }

    fn all_occluded(_: u32) -> bool {
        true
    }

    fn all_visible(_: u32) -> bool {
        false
    }

    #[test]
    fn a_surface_in_view_takes_its_answer_from_the_third_pass() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(fake.drawn(0x10) && fake.drawn(0x20));
        // Its first query tested the view before, where it was not.
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(fake.drawn(0x10) && fake.drawn(0x20));
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(!fake.drawn(0x10) && !fake.drawn(0x20));
    }

    #[test]
    fn a_surface_back_in_view_is_drawn_on_its_old_answer_and_index() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, &all_occluded);
        }
        assert!(!fake.drawn(0x10));
        // 0x10 out of view: 0x30 takes its index 0 in the next pass.
        fake.view(&[0x30, 0x20]);
        frame_with_pass(&mut kept, &fake, &all_visible);
        // Back: a frame without results keeps its old occluded answer, a pass its old index.
        fake.view(&[0x20, 0x30, 0x10]);
        kept.frame(&fake);
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(!fake.drawn(0x10));
    }

    #[test]
    fn a_surface_out_of_view_between_passes_loses_its_place() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, &all_occluded);
        }
        // Frames without results: 0x10 leaves and comes back.
        fake.view(&[0x20]);
        kept.frame(&fake);
        fake.view(&[0x10, 0x20]);
        kept.frame(&fake);
        assert!(fake.drawn(0x10));
        assert!(!fake.drawn(0x20));
        frame_with_pass(&mut kept, &fake, &all_occluded);
        assert!(fake.drawn(0x10) && !fake.drawn(0x20));
    }

    #[test]
    fn a_visible_answer_is_drawn() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, &all_visible);
        }
        assert!(fake.drawn(0x10));
    }

    #[test]
    fn surfaces_past_the_places_are_drawn() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        let ids: Vec<u32> = (1..=PLACES as u32 + 2).map(|i| i * 16).collect();
        fake.view(&ids);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, &all_occluded);
        }
        assert!(!fake.drawn(ids[PLACES - 1]));
        assert!(fake.drawn(ids[PLACES]) && fake.drawn(ids[PLACES + 1]));
    }
}
