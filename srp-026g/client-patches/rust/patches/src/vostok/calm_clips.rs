//! The native side of patch 607: a list of a body's clips, loaded with a match's world.
//!
//! The match core's cook asks for the world's settings, its rules and its players in one query
//! (`pvp_match_core_cook::translate_query` 0x2CC270) and makes the core once all of it is there
//! (`on_subresources_loaded` 0x2CBC60). It reads each result by its place, so one more after its own
//! is in no one's way, and the match waits for it as for the others.
//!
//! A list of a body's clips, as each weapon and the battery have one, is a resource of a class of its
//! own. The class's cook (0x2CEEF0) takes a path, asks for every clip that the file there names, and
//! makes a list of them if all have come.

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

use super::calm_walk::List;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use crate::raw;

/// The class of a list of a body's clips (its cook is made at 0x2CEDE0).
const CLIP_LIST: u32 = 0x7A;

/// A list that has loaded, by a reference of ours.
pub struct ClipList(raw::LocomotionClips);

// SAFETY: a loaded list is changed by no one but for its count, which the game's take and release change
// atomically, as `keep` does; it stays alive by the reference that the ClipList is.
unsafe impl Send for ClipList {}

impl Drop for ClipList {
    fn drop(&mut self) {
        let mut list = Some(self.0);
        // SAFETY: our reference, let go once, by the game's own release.
        unsafe { raw::engine_release_clip_list(&mut list) }
    }
}

/// At `calm_clips.request_room`: the world's query has room for one more request.
pub fn make_room(ctx: &mut Context<'_>) {
    // SAFETY: the site's EDI, by which the cook sizes its arrays next.
    let count = unsafe { raw::site::calm_clips_request_room::count(ctx) };
    ctx.set_reg(Reg::Edi, count + 1);
}

/// At `calm_clips.asked`: the list at `path` is asked for in the room that `make_room` made, after all that
/// the cook asks for. The cook counts its own requests exactly, so without that room there is none.
pub fn ask(ctx: &Context<'_>, path: &'static CStr) {
    // SAFETY: the cook's frame and its two arrays, a request and what is given with it each, both with
    // room for as many more as their capacity says and read by no one before the query, which copies them.
    let asked = unsafe {
        raw::site::calm_clips_asked::frame(ctx).and_then(|frame| {
            let (requests, parameters) = (frame.requests(), frame.parameters());
            let (request, parameter) = (requests.end()?, parameters.end()?);
            match (requests.capacity()?.index_from(request)?, parameters.capacity()?.index_from(parameter)?) {
                (0, 0) => return Some(()),
                (1, 1) => {}
                _ => return None,
            }
            request.set_path(path.as_ptr().cast_mut().cast());
            request.class().write(CLIP_LIST);
            requests.set_end(Some(request.at(1)));
            parameter.given().write(0);
            parameters.set_end(Some(parameter.at(1)));
            Some(())
        })
    };
    assert!(asked.is_some(), "a match's query with another room than its own and that of a list of clips");
}

/// The list was asked for and did not load: its file or one of its clips is not there.
pub struct Missing;

/// At `calm_clips.rules_registered`: what has come of the list, if this world's query asked for one.
pub fn arrived(ctx: &Context<'_>) -> Option<Result<ClipList, Missing>> {
    // SAFETY: the callback's frame and its results, alive while it runs. The last of them says of what
    // class it was asked, and one of this class is a list or nothing.
    unsafe {
        let results = raw::site::calm_clips_rules_registered::frame(ctx)?.results()?;
        let last = results.results().at((read(results.count()) as usize).checked_sub(1)?);
        (read(last.class()) == CLIP_LIST).then(|| last.clip_list().map(|list| ClipList::keep(list)).ok_or(Missing))
    }
}

impl ClipList {
    /// # Safety
    /// `list` is a loaded one.
    unsafe fn keep(list: raw::LocomotionClips) -> ClipList {
        // SAFETY: the caller's: its count, which the game too changes atomically.
        unsafe { AtomicU32::from_ptr(list.references()).fetch_add(1, Ordering::AcqRel) };
        ClipList(list)
    }

    /// Its clips by the way a man goes.
    pub fn clips<'t>(&self, thread: &'t Thread) -> List<'t> {
        // SAFETY: a loaded list. Our reference keeps it until another world is made, and no hook that
        // reads a man's clips makes one.
        unsafe { List::new(thread, self.0) }
    }

    /// At `calm_clips.rules_registered`: its clips get their numbers with those of the match's rules.
    pub fn register(&self, ctx: &Context<'_>) {
        // SAFETY: the callback's frame and the match's registry, which the rules' clips were just put
        // into and which has not numbered them yet; a loaded list.
        unsafe {
            let registry = raw::site::calm_clips_rules_registered::frame(ctx).and_then(|frame| frame.registry());
            raw::engine_register_clip_list(Some(self.0), registry);
        }
    }
}
