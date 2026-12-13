//! Bounds at the native reads that the snapshot format cannot frame.
//! Valid indices execute the original instructions; invalid ones take the
//! loader's own absent-state/object path, or (a death animation, a fire
//! animation) the first entry; a grenade the set does not hold (or a set that
//! is not a grenade set) is not ready and is not thrown; an animation to wait
//! for past the state's own handles never ends.
#![forbid(unsafe_code)]
use crate::vostok::{Context, Flow, Reg, NoExit, DeserializeGuardsOnFsmExit, DeserializeGuardsOnAnomalyExit,
    DeserializeGuardsOnGrenadeReadyExit, DeserializeGuardsOnGrenadeThrowExit,
    DeserializeGuardsOnWaitEndExit, DeserializeGuardsOnWaitThrowExit, DeserializeGuardsOnWaitMeleeExit,
    DeserializeGuardsOnGrenadePullExit, DeserializeGuardsOnGrenadeIdleExit, DeserializeGuardsOnGrenadeChoiceExit,
    DeserializeGuardsOnGrenadeCanThrowExit};
use crate::vostok::deserialize::{self, Grenade};

pub fn on_fsm(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnFsmExit> {
    if deserialize::fsm_has_state(ctx) { Flow::Continue }
    else { Flow::Exit(DeserializeGuardsOnFsmExit::Done) }
}

pub fn on_anomaly(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnAnomalyExit> {
    if deserialize::anomaly_has_index(ctx) { Flow::Continue }
    else { Flow::Exit(DeserializeGuardsOnAnomalyExit::NoState) }
}

pub fn on_artefact(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if deserialize::artefact_has_index(ctx) { Flow::Continue }
    else {
        ctx.set_reg(Reg::Eax, 0);
        Flow::Skip
    }
}

/// A dead selector's `m_animation_index` comes from the world as any byte;
/// the game's pick keeps it below the set's death animations. One past them
/// becomes the first, so the lists are never indexed outside their entries.
pub fn on_death_animation(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_death_animation_in_set(ctx);
    Flow::Continue
}

/// A double-barrel's or pistol's fire state's `m_weapon_animation_index`
/// comes from the world as any byte; the state holds two fire animations.
/// A byte past them is stored as the first, so the presentation never takes
/// a reference through what lies after them.
pub fn on_fire_animation(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_fire_animation_in_state(ctx);
    Flow::Continue
}

/// As [`on_fire_animation`], at the deserialize the game runs: the sound
/// wrapper's (every double-barrel's and pistol's fire state is one).
pub fn on_fire_animation_sound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_fire_animation_in_state(ctx);
    Flow::Continue
}

/// A throw's `m_grenade_index` past its set's grenades, or a set that is not
/// a grenade set, is not ready, as with none (the native 0FFh path).
pub fn on_grenade_ready(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadeReadyExit> {
    match deserialize::grenade_when_ready(ctx) {
        Grenade::None | Grenade::InSet => Flow::Continue,
        Grenade::Sponge { ready: true } => Flow::Exit(DeserializeGuardsOnGrenadeReadyExit::Ready),
        Grenade::Outside | Grenade::Sponge { ready: false } => Flow::Exit(DeserializeGuardsOnGrenadeReadyExit::NotReady),
    }
}

/// A throw throws only one of its grenade set's grenades: with none, past
/// them or with a set that is not a grenade set, nothing is thrown.
pub fn on_grenade_throw(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadeThrowExit> {
    match deserialize::grenade_to_throw(ctx) {
        Grenade::InSet | Grenade::Sponge { ready: false } => Flow::Continue,
        Grenade::None | Grenade::Outside | Grenade::Sponge { ready: true } => Flow::Exit(DeserializeGuardsOnGrenadeThrowExit::Done),
    }
}

/// An animation-end-aware state's `m_index_of_animation_to_wait` past its
/// own animation handles (the world's byte, or the show state's never set
/// one) compares as no match, as it practically always does: the native
/// compare would read what lies after the object.
pub fn on_wait_end(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnWaitEndExit> {
    if deserialize::waits_at_end(ctx) { Flow::Continue }
    else { Flow::Exit(DeserializeGuardsOnWaitEndExit::NoMatch) }
}

/// As [`on_wait_end`], at the throw substate's callback.
pub fn on_wait_throw(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnWaitThrowExit> {
    if deserialize::waits_at_throw(ctx) { Flow::Continue }
    else { Flow::Exit(DeserializeGuardsOnWaitThrowExit::NoMatch) }
}

/// As [`on_wait_end`], at the melee state's callback (its entry: no match
/// returns 0, the failed compare's result).
pub fn on_wait_melee(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnWaitMeleeExit> {
    if deserialize::waits_at_melee(ctx) { Flow::Continue }
    else {
        ctx.set_reg(Reg::Eax, 0);
        Flow::Exit(DeserializeGuardsOnWaitMeleeExit::NoMatch)
    }
}

/// A pull takes one of its grenade set's grenades: with no grenade set, or
/// an index past its grenades (its amount is the world's), nothing is
/// pulled and the throw has no grenade (0FFh).
pub fn on_grenade_pull(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadePullExit> {
    if deserialize::grenade_to_pull(ctx).is_some() { Flow::Continue }
    else {
        ctx.set_reg8(Reg::Eax, 0xff);
        Flow::Exit(DeserializeGuardsOnGrenadePullExit::NoPull)
    }
}

/// The idle substate's check of the selected grenade against a throw state
/// with no grenade set: as if its set's slot were none.
pub fn on_grenade_idle(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadeIdleExit> {
    match deserialize::idle_without_set(ctx) {
        None => Flow::Continue,
        Some(differs) => {
            ctx.set_reg(Reg::Eax, differs.into());
            Flow::Exit(DeserializeGuardsOnGrenadeIdleExit::Done)
        }
    }
}

/// As [`on_grenade_idle`], at the throw state's own check (0x33A730).
pub fn on_grenade_choice(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadeChoiceExit> {
    match deserialize::choice_without_set(ctx) {
        None => Flow::Continue,
        Some(result) => {
            ctx.set_reg(Reg::Eax, result.into());
            Flow::Exit(DeserializeGuardsOnGrenadeChoiceExit::Done)
        }
    }
}

/// A throw state with no grenade set saves the slot none (17h) instead of
/// reading one off an item that has none.
pub fn on_grenade_serialize(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match deserialize::serialized_without_set(ctx) {
        None => Flow::Continue,
        Some((set, slot)) => {
            ctx.set_reg(Reg::Ecx, set);
            ctx.set_reg8(Reg::Edx, slot);
            Flow::Skip
        }
    }
}

/// A grenade can be thrown only from a grenade set: a selected grenade slot
/// (the world's) holding anything else, or nothing, cannot throw (the
/// native would call that item's vtable +64h and take it as a set).
pub fn on_grenade_can_throw(ctx: &mut Context<'_>) -> Flow<DeserializeGuardsOnGrenadeCanThrowExit> {
    if deserialize::can_throw_selected(ctx) { Flow::Continue }
    else { Flow::Exit(DeserializeGuardsOnGrenadeCanThrowExit::Cannot) }
}

/// The throw takes the selected grenade slot's item as its set only when it
/// is a grenade set; anything else (17h none included: the native read the
/// artefact slots' pointer past the slots) leaves it no set.
pub fn on_grenade_attach(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if deserialize::attaches_selected(ctx) { Flow::Continue }
    else {
        ctx.set_reg(Reg::Eax, 0);
        Flow::Skip
    }
}

/// A weapon's `m_current_ammo_id` comes from the world as any byte; it
/// indexes the weapon's ammo slots, which hold the list's count. One past
/// them is stored as the first, so no reader indexes past the list.
pub fn on_ammo_current(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_current_ammo_in_list(ctx);
    Flow::Continue
}

/// As [`on_ammo_current`], for `m_next_ammo_id` (the ammo switch's end
/// indexes the list with it).
pub fn on_ammo_next(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_next_ammo_in_list(ctx);
    Flow::Continue
}

/// A weapon's `m_ammo_in_magazine` comes from the world as any byte; the
/// double-barrel's idle animation picks a handle by it, among the state's
/// three (its constructor's, 0x30F0EF). More than the capacity becomes it,
/// as the game itself holds; the pick stays in the handles while a gun with
/// that state holds at most two, as the stock game needs too.
pub fn on_magazine(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_magazine_in_capacity(ctx, crate::weapon_lab::magazine_bound(ctx.thread()));
    Flow::Continue
}

/// A weapon's `m_fire_queue_type` comes from the world as any byte; the draw
/// and the fire states index the fire-queue descriptor array with it. One
/// past the array becomes 0, its first entry, so no reader indexes past it.
pub fn on_fire_queue(ctx: &mut Context<'_>) -> Flow<NoExit> {
    deserialize::keep_fire_queue_in_list(ctx);
    Flow::Continue
}
