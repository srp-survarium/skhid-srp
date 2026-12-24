//! The native side of a mission's rule: what the match server's commands travel in. A value of a
//! command is a profile input (0xF3, a kit choice's message), which every game keeps in the list of
//! the place it names, in the match or out of it (change_input<profile_input> 0x1FBF00..0x1FBF75).
//! A place that is out has no tick of its own, so the lists are read in the respawn rule's tick,
//! which every step of the world makes (atomic_tick 0x2D1E20, its list 0).

use mission_rule::{Place, Value};
use technical_skills::dead_mans_switch::Tick;

use super::context::Context;
use super::world::read;
use crate::raw;

/// More inputs than a list holds: its nodes come from a pool of 128.
const MOST_INPUTS: usize = 256;

/// At `respawn.tick`: the values the lanes bring in this tick, in the order of the lanes. The match
/// server sends at most one a lane.
pub fn values<'t>(ctx: &'t Context<'_>) -> impl Iterator<Item = (Place, Value)> + 't {
    use raw::site::respawn_tick as site;
    // SAFETY: the tick's live rule and its frame; the rule's core and the core's vector of lists, one
    // for each place of the match, all alive for the hook and changed by no one meanwhile.
    let step = unsafe {
        site::rule(ctx).zip(site::frame(ctx)).and_then(|(rule, frame)| {
            let core = rule.core()?;
            let (first, end) = core.kit_choices().zip(core.kit_choices_end())?;
            let tick = Tick { now: read(frame.time()), length: read(core.tick_ms()) };
            Some((first, end.index_from(first)?, tick))
        })
    };
    step.into_iter().flat_map(|(first, places, tick)| {
        (0..places).filter_map(move |at| {
            let lane = Place::new(u8::try_from(at).ok()?)?;
            // SAFETY: `at` is under the vector's count.
            let value = unsafe { value_at(first.at(at), tick) }?;
            Some((lane, value))
        })
    })
}

/// The mission's value of `tick` in a place's list, whose nodes are linked from the newest.
///
/// # Safety
/// `list` is a live list, changed by no one meanwhile.
unsafe fn value_at(list: raw::KitChoiceList, tick: Tick) -> Option<Value> {
    // SAFETY: the caller's live list: its nodes live with it.
    core::iter::successors(unsafe { list.newest() }, |node| unsafe { node.older() })
        .take(MOST_INPUTS)
        // SAFETY: as above.
        .filter(|node| tick.takes(unsafe { read(node.time()) }))
        // SAFETY: as above.
        .find_map(|node| Value::parse(unsafe { read(node.value()) }))
}
