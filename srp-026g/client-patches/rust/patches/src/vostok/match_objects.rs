//! Patch 311's view of what a match's rules put in its project's server
//! objects (+1Ch, 20h an entry).
//!
//! pvp_match_core's project step (0x2D5860, when the match is ready) calls
//! each of the match's project rules (+108h..+10Ch), and the two rule steps
//! that add objects do it through simple_game_project::add_server_object
//! (0x22B610): the respawn rule's (0x317040, each respawn point, inline in the
//! rule) and the gather and vi_spawn rules' (0x313EA0, each victory-items
//! container of the rule's +130h). Those two and the project's own cook (once,
//! before any match has the project) are add_server_object's only callers,
//! and nothing of the game takes an entry out: from the step's entry to the
//! match's unload, the entries past the count the step began with are the
//! ones the match's rules added.

use super::context::Context;
use crate::raw;

/// A match made ready and its project, with the count of server objects the
/// project had before the match's rules added theirs. Addresses as
/// identities only: compared, never read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pvp: u32,
    project: u32,
    own: usize,
}

/// The count of a project's server objects.
///
/// # Safety
/// `project` is alive, on the thread that steps the world.
unsafe fn count(project: raw::SimpleGameProject) -> usize {
    // SAFETY: the caller's: the vector's begin and end, two reads.
    let (first, end) = unsafe { (project.server_objects(), project.server_objects_end()) };
    match (first, end) {
        (Some(first), Some(end)) => end.index_from(first).unwrap_or(0),
        _ => 0,
    }
}

/// `match_core.insert`: the match about to have its rules add their objects,
/// and its project's count now (None for a match without a project).
pub fn before_rules(ctx: &Context<'_>) -> Option<Added> {
    // SAFETY: the context is this site's: [esp+4] the live match.
    let pvp = unsafe { raw::site::match_core_insert::frame(ctx)?.pvp_match()? };
    // SAFETY: the match holds a reference to its project (+128h).
    let project = unsafe { pvp.project()? };
    // SAFETY: the project is alive (above); the step runs on the world's thread.
    let own = unsafe { count(project) };
    Some(Added { pvp: pvp.address(), project: project.address(), own })
}

/// `match_core.unload`: when the match unloaded is `added`'s, its project's
/// server objects are cut back to the count they had before its rules added
/// theirs (the entries are plain: the config value's 18h bytes and the
/// object's address). Whether it was that match.
pub fn withdraw(ctx: &Context<'_>, added: Added) -> bool {
    // SAFETY: the context is this site's: [esp+4] the live match.
    let Some(pvp) = (unsafe { raw::site::match_core_unload::frame(ctx).and_then(|frame| frame.pvp_match()) }) else {
        return false;
    };
    // SAFETY: the match holds a reference to its project until its destructor.
    let Some(project) = (unsafe { pvp.project() }) else { return false };
    if pvp.address() != added.pvp || project.address() != added.project {
        return false;
    }
    // SAFETY: the project is alive (above); the unload runs on the world's thread.
    if unsafe { count(project) } > added.own {
        // SAFETY: the vector holds more than `own` entries (just counted), so
        // its begin is set; the new end is inside it, and on_inserted, the
        // vector's one reader, runs on this thread.
        unsafe {
            if let Some(first) = project.server_objects() {
                project.set_server_objects_end(Some(first.at(added.own)));
            }
        }
    }
    true
}
