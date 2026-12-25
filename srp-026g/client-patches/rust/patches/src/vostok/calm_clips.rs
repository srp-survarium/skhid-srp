//! The native side of patch 607: lists of a body's clips, loaded with a match's world.
//!
//! The match core's cook asks for the world's settings, its rules and its players in one query
//! (`pvp_match_core_cook::translate_query` 0x2CC270) and makes the core once all of it is there
//! (`on_subresources_loaded` 0x2CBC60). It reads each result by its place, so those after its own
//! are in no one's way, and the match waits for them as for the others.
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

/// At `calm_clips.request_room`: the world's query has room for so many more requests.
pub fn make_room(ctx: &mut Context<'_>, more: usize) {
    // SAFETY: the site's EDI, by which the cook sizes its arrays next.
    let count = unsafe { raw::site::calm_clips_request_room::count(ctx) };
    ctx.set_reg(Reg::Edi, count + more as u32);
}

/// At `calm_clips.asked`: the lists at `paths` are asked for in the room that `make_room` made, after all that
/// the cook asks for. The cook counts its own requests exactly, so without that room there is none.
pub fn ask(ctx: &Context<'_>, paths: &[&'static CStr]) {
    // SAFETY: the cook's frame and its two arrays, a request and what is given with it each, both with
    // room for as many more as their capacity says and read by no one before the query, which copies them.
    let asked = unsafe {
        raw::site::calm_clips_asked::frame(ctx).and_then(|frame| {
            let (requests, parameters) = (frame.requests(), frame.parameters());
            let (request, parameter) = (requests.end()?, parameters.end()?);
            match (requests.capacity()?.index_from(request)?, parameters.capacity()?.index_from(parameter)?) {
                (0, 0) => return Some(()),
                (more, given) if (more, given) == (paths.len(), paths.len()) => {}
                _ => return None,
            }
            for (at, path) in paths.iter().enumerate() {
                request.at(at).set_path(path.as_ptr().cast_mut().cast());
                request.at(at).class().write(CLIP_LIST);
                parameter.at(at).given().write(0);
            }
            requests.set_end(Some(request.at(paths.len())));
            parameters.set_end(Some(parameter.at(paths.len())));
            Some(())
        })
    };
    assert!(asked.is_some(), "a match's query with another room than its own and that of the lists of clips");
}

/// The list of this number among those asked for did not load: its file or one of its clips is not there.
pub struct Missing(pub usize);

/// At `calm_clips.rules_registered`: what has come of the lists, if this world's query asked for them.
pub fn arrived<const LISTS: usize>(ctx: &Context<'_>) -> Option<Result<[ClipList; LISTS], Missing>> {
    // SAFETY: the callback's frame and its results, alive while it runs. The last of them say of what
    // class they were asked, and one of this class is a list or nothing.
    unsafe {
        let results = raw::site::calm_clips_rules_registered::frame(ctx)?.results()?;
        let first = (read(results.count()) as usize).checked_sub(LISTS)?;
        let asked: [raw::QueryResult; LISTS] = core::array::from_fn(|at| results.results().at(first + at));
        if asked.iter().any(|result| read(result.class()) != CLIP_LIST) {
            return None;
        }
        let missing = asked.iter().position(|result| result.clip_list().is_none());
        Some(match missing {
            Some(at) => Err(Missing(at)),
            None => Ok(asked.map(|result| ClipList::keep(result.clip_list().expect("a list that has come")))),
        })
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
