//! The selector owns two more native posture states. The engine binds their
//! player, serializes their ordinal and destroys their private transition lists.
use crate::{character_landing::JumpExit, raw};
use srp_validate::world::SprintLanding;
use super::{Context, gun_cook};
use raw::{PostureEdge, PostureState, WeaponUserAnimationsSelector as Selector};

unsafe fn edge_at(state: PostureState, priority: usize) -> Option<PostureEdge> {
    // SAFETY: the caller owns a constructed state and its native edge list.
    let mut edge = unsafe { state.first_edge()? };
    for _ in 0..priority {
        // SAFETY: the list remains owned by that same state during this lookup.
        edge = unsafe { edge.next()? };
    }
    Some(edge)
}

/// Owns an allocation until the native state list takes it.
struct NewPosture(PostureState);

impl Drop for NewPosture {
    fn drop(&mut self) {
        gun_cook::free(self.0.address());
    }
}

impl NewPosture {
    unsafe fn from_template(template: PostureState, bytes: usize) -> Option<Self> {
        let allocator = gun_cook::allocator()?;
        // SAFETY: the game allocator is initialized, the label is static.
        let state = unsafe { raw::engine_allocate_posture(allocator, bytes as u32, c"post-jump posture".as_ptr().cast())? };
        // SAFETY: this new allocation spans bytes and has no prior owner.
        let target = unsafe { state.storage() };
        // SAFETY: these are the allocation size of this class, including any appended interpolator.
        unsafe { target.write_bytes(0, bytes) };
        // SAFETY: the complete template exists throughout the selector's constructor.
        let source = unsafe { template.storage() };
        // SAFETY: the objects are disjoint; copy the native vtable only.
        unsafe { core::ptr::copy_nonoverlapping(source, target, 4) };
        // SAFETY: +18..2c are this class's selector, unbound player, posture,
        // motion and five capability bytes. No intrusive list or functor is copied.
        unsafe { core::ptr::copy_nonoverlapping(source.add(0x18), target.add(0x18), 0x15) };
        Some(Self(state))
    }
}

unsafe fn build(selector: Selector) -> Option<()> {
    // SAFETY: the hook runs once on a completed, unbound seven-state selector.
    let idle = unsafe { selector.head()? };
    // SAFETY: its second and third entries are the normal run and sprint templates.
    let run = unsafe { idle.next()? };
    // SAFETY: the constructor registered sprint immediately after run.
    let sprint = unsafe { run.next()? };
    // SAFETY: this selector owns its original final (death) state.
    let tail = unsafe { selector.tail()? };
    // SAFETY: sprint's fifth edge is the normal sprint-to-run condition.
    let resume_run = unsafe { edge_at(sprint, 4)? };
    // SAFETY: all the other donor exits are the six ordinary run edges in their native priority order.
    let mut next = unsafe { run.first_edge() };
    let mut edges = [(resume_run, run); 7];
    for slot in &mut edges[1..] {
        let edge = next?;
        // SAFETY: this already-constructed transition has an owned destination.
        *slot = (edge, unsafe { edge.target()? });
        // SAFETY: constructor retains all transitions until the selector is destroyed.
        next = unsafe { edge.next() };
    }
    // SAFETY: exact allocation of the run and sprint classes at 0x2fabf6 and 0x2fac51.
    let after_run = unsafe { NewPosture::from_template(run, 0x30)? };
    // SAFETY: this template is the second class above, with both owning functors initially empty.
    let after_sprint = unsafe { NewPosture::from_template(sprint, 0x74)? };
    // SAFETY: the final four bytes belong to this allocation. The engine clones
    // the one-word instant interpolator before the state is destroyed.
    unsafe { *after_sprint.0.post_sprint_instant() = raw::image::instant_curve_methods().address() };
    // SAFETY: three disjoint states; ownership transfers to the same native list as the templates.
    unsafe { tail.set_next(Some(after_run.0)) };
    // SAFETY: the run node now precedes the sprint node.
    unsafe { after_run.0.set_next(Some(after_sprint.0)) };
    // SAFETY: both nodes are initialized, and sprint has no next node.
    unsafe { selector.set_tail(Some(after_sprint.0)) };
    // SAFETY: the original seven nodes and the new two form the full native list.
    unsafe { *selector.state_count() += 2 };
    for state in [after_run.0, after_sprint.0] {
        for (predicate, dest) in edges {
            // SAFETY: append_transition makes a new owning copy of the Boost
            // predicate at the beginning of the original edge. Both destinations
            // belong to this selector, as does the bound predicate's selector.
            unsafe { raw::engine_copy_posture_transition(Some(state), Some(dest), Some(predicate)) };
        }
    }
    core::mem::forget(after_run);
    core::mem::forget(after_sprint);
    Some(())
}

pub fn install(ctx: &Context<'_>) {
    // SAFETY: EDI is the completed selector at its sole constructor epilogue.
    if let Some(selector) = unsafe { raw::site::landing_graph::selector(ctx) } {
        // SAFETY: the selector is still private to the constructing thread.
        unsafe { build(selector) };
    }
}

unsafe fn update_edges(selector: Selector) -> Option<()> {
    // SAFETY: the currently active state is owned by that list.
    let jump = unsafe { selector.current()? };
    // SAFETY: motion 4 identifies its sole stand-jump class (ctor 0x336b87).
    if unsafe { *jump.motion() } != 4 { return None; }
    // SAFETY: the downcast follows the motion test; these fields exist only in stand jump.
    let stand_jump = unsafe { jump.stand_jump() };
    // SAFETY: the derived object owns the landing substate for its lifetime.
    let landing = unsafe { stand_jump.embedded_landing() };
    // SAFETY: the nested machine belongs to this active jump.
    let movement = if unsafe { stand_jump.jump_substate() } == Some(landing) {
        // SAFETY: the active landing owns the saved movement byte.
        SprintLanding::from_byte(unsafe { *landing.movement() })?
    } else {
        SprintLanding::Native
    };
    // SAFETY: 2 is sprint forward in the native jump-type enum.
    let forward = unsafe { *stand_jump.jump_direction() } == 2;
    let exit = JumpExit::after(movement, forward, || {
        // SAFETY: this bound selector retains its animation container while its FSM ticks.
        unsafe { super::landing::uses_ported_clips(selector) }.unwrap_or(false)
    });
    // SAFETY: list order is the seven native states followed by post-run, post-sprint.
    let idle = unsafe { selector.head()? };
    // SAFETY: the constructor placed the ordinary run immediately after idle.
    let run = unsafe { idle.next()? };
    // SAFETY: sprint follows run.
    let sprint = unsafe { run.next()? };
    // SAFETY: from jump, the next five entries are crouch idle/walk, death and both postures.
    let after_run = unsafe { jump.next()?.next()?.next()?.next()? };
    // SAFETY: last state is post-sprint.
    let after_sprint = unsafe { after_run.next()? };
    // SAFETY: a selector without both added postures has no matching pair.
    // Compare the vtable words before modifying any native transition.
    if unsafe { *after_run.methods() != *run.methods() || *after_sprint.methods() != *sprint.methods() } {
        return None;
    }
    // SAFETY: jump's fourth and fifth edges test the current sprint and movement inputs.
    let sprint_edge = unsafe { edge_at(jump, 3)? };
    // SAFETY: native constructor appends run immediately after sprint.
    let run_edge = unsafe { sprint_edge.next()? };
    let sprint_target = match exit {
        JumpExit::Stock => sprint,
        JumpExit::Sprint => after_sprint,
        JumpExit::Regular | JumpExit::Run { .. } => run,
    };
    let run_target = if exit == (JumpExit::Run { forward: true }) { after_run } else { run };
    // SAFETY: this jump owns these edges and all targets share its selector.
    unsafe { sprint_edge.set_target(Some(sprint_target)) };
    // SAFETY: same graph; the native predicate still decides whether this edge is taken.
    unsafe { run_edge.set_target(Some(run_target)) };
    Some(())
}

pub fn route(ctx: &Context<'_>) {
    // SAFETY: EDI is the bound selector just before its native FSM tick.
    if let Some(selector) = unsafe { raw::site::landing_edges::selector(ctx) } {
        // SAFETY: its simulation thread owns this selector and the per-instance edges.
        unsafe { update_edges(selector) };
    }
}

unsafe fn is_after(state: PostureState, sprint: bool) -> bool {
    // SAFETY: all callers supply the run or sprint state at its own native method.
    let Some(selector) = (unsafe { state.owner() }) else { return false };
    // SAFETY: the constructor links the native seven states first. The live
    // list can grow when the selector is bound. Its tail cannot identify a
    // posture allocated before binding.
    let after_run = unsafe {
        let mut node = selector.head();
        for _ in 0..7 {
            node = node.and_then(|n| n.next());
        }
        node
    };
    if sprint {
        // SAFETY: the constructor appends post-sprint immediately after post-run.
        unsafe { after_run.and_then(|run| run.next()) == Some(state) }
    } else {
        after_run == Some(state)
    }
}

pub fn sprint_ready(ctx: &Context<'_>) -> bool {
    // SAFETY: ECX is this native sprint state.
    unsafe { raw::site::landing_sprint_ready::state(ctx).is_some_and(|state| is_after(state, true)) }
}

unsafe fn blend(state: PostureState, params: raw::LandingBlendInputs, sprint: bool) {
    // SAFETY: both sites construct the current state's primary base lexeme.
    if !unsafe { is_after(state, sprint) } { return; }
    if sprint {
        // SAFETY: only the post-sprint state passes the identity test and owns this field.
        let instant = unsafe { state.post_sprint_instant() } as usize as u32;
        // SAFETY: params are initialized stack locals owning no interpolator.
        unsafe { *params.curve() = instant };
        // SAFETY: the native constructor clones the second curve too.
        unsafe { *params.weight_curve() = instant };
    }
    // SAFETY: donor after-jump bases start at interval zero for every direction.
    unsafe { *params.start_interval() = 0 };
}

pub fn run_blend(ctx: &Context<'_>) {
    // SAFETY: EBP is the run instance; EDI is its primary lexeme's parameters.
    if let (Some(s), Some(p)) = unsafe { (raw::site::landing_run_blend::state(ctx), raw::site::landing_run_blend::params(ctx)) } {
        // SAFETY: these are live locals in the same state expression.
        unsafe { blend(s, p, false) };
    }
}

pub fn sprint_blend(ctx: &Context<'_>) {
    // SAFETY: EBP is the sprint instance; EDI is its primary lexeme's parameters.
    if let (Some(s), Some(p)) = unsafe { (raw::site::landing_sprint_blend::state(ctx), raw::site::landing_sprint_blend::params(ctx)) } {
        // SAFETY: same owner and lifetime as the native sprint base.
        unsafe { blend(s, p, true) };
    }
}
