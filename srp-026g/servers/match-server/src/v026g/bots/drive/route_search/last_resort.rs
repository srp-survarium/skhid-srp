use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::super::search::Grant;
use super::super::super::tactics::Access;
#[cfg(test)]
use super::super::{stuck, traps};

/// No way with the drops and walks it shut: once more with them opened again.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        tactics, time, side, objective, grant: Grant { ref mut floors, .. }, ref mut hard, ref unshut, ends, there, escaping,
        ref mut route, ref mut left,
        ..
    } = *ctx;
    // [unstick.drop_shut_last_resort] A275: no way with the drops it shut, so they are its only way: it takes one
    // again (a shut is a preference, as the stuck spots are), and no way without them either is proof for the
    // plays. Off: it stands until the shut ends, the search no proof (Chemical Plant's walkway beams, 45 s).
    let mut unshut_proof = false;
    let mut unshut_ran = false;
    let mut left_was_unshut = false;
    // [traps.keep_off] #2081: no second search with narrower trap discs: its way passed an own trap nearer than the
    // clearance keep_off holds the route to, which dropped it at the next think while the body walked it, onto the
    // trap (the bench's own catches). A way is kept only at the one clearance (`traps::own_trap_route`).
    #[cfg(test)]
    if ends.is_some() && !escaping && !there {
        traps::keep_off_counts::count(traps::keep_off_counts::SEARCHES);
    }
    if route.is_none()
        && left.is_none()
        && !escaping
        && !there
        && let (Some(unshut), Some((from, to))) = (unshut.as_ref(), ends)
    {
        unshut_ran = true;
        let found = tactics.start_route(from, to, Access { time, side, objective }, unshut, floors);
        bench!(stuck::drop_shuts::count(match found {
            Ok(Some(_)) => stuck::drop_shuts::UNSHUT_FOUND,
            Ok(None) => stuck::drop_shuts::UNSHUT_NONE,
            Err(_) => stuck::drop_shuts::UNSHUT_LEFT,
        }));
        match found {
            Ok(Some(way)) => *route = Some(way),
            Ok(None) => unshut_proof = true,
            // Past this poll's floors (a way off its top to a far goal): it goes on at the next polls, without
            // the drops it shut (`Bots::go_on_searching`), as any long search does.
            Err(planning) => {
                *hard = unshut.clone();
                *left = Some((false, planning));
                left_was_unshut = true;
            }
        }
    }
    ctx.unshut_proof = unshut_proof;
    ctx.unshut_ran = unshut_ran;
    ctx.left_was_unshut = left_was_unshut;
    ControlFlow::Continue(())
}
