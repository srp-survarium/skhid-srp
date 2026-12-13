//! An animation the registry has no id for (patch 95,
//! docs/notes/animation-ids.md).
//!
//! A player's animation tree holds its clips by id: base_player's
//! animation_id_resolver (0x2D7B90) asks the global animations registry
//! (0x2247D00) for the id of a clip pair through its lookup (0x2D6590), a
//! map keyed by the two resources. A pair nobody registered (the world's
//! load registers the slot 7 and 10 weapons of each kit player,
//! player::register_animations 0x2D8100, and the match rules' items; a late
//! join's install the newcomer's kit players)
//! gets 0FFFFh, which the tree keeps; drawing the held weapon then reads the
//! ids' vector at 0FFFFh (0x1F18B0, unchecked) and the game crashes.
//! `animations.id_missing` is at that 0FFFFh: what the lookup was asked for,
//! read once here.

use core::ffi::CStr;

use super::context::{Context, Reg};
use super::hook::Thread;
use super::ui::c_string;
use super::world::read;
use crate::raw;

/// The longest resource name read (the clips' are about 110 bytes).
const NAME_LIMIT: usize = 160;

/// A clip resource of a pair.
#[derive(Clone, Copy, Debug)]
pub struct Clip<'t> {
    /// 0 for a pair without this resource (a clip that never loaded).
    pub address: u32,
    /// Its name in the resource name registry; None when it has no entry.
    pub name: Option<&'t CStr>,
}

impl Clip<'_> {
    const NONE: Clip<'static> = Clip { address: 0, name: None };
}

/// The registry's state at the miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registry {
    /// Not yet numbered by actualize (0x2EF280): a lookup before the load's
    /// end.
    Unnumbered,
    Numbered { ids: u32 },
}

/// The lookup's miss: the pair asked for, the registry, and who asked.
pub struct MissingId<'t> {
    pub first: Clip<'t>,
    /// None when the pair is one resource twice (most pairs are).
    pub second: Option<Clip<'t>>,
    pub registry: Option<Registry>,
    /// The resolver's return address (into the boost invoker that called
    /// it); None without a frame.
    pub caller: Option<u32>,
    /// The six stack words above the resolver's arguments, where the
    /// invoker's own return address lies (it keeps no EBP frame): as they
    /// are, for the reader of the log to pick the code addresses from.
    pub above: Option<[u32; 6]>,
    pub thread: &'t Thread,
}

impl<'t> MissingId<'t> {
    /// The miss at `animations.id_missing`; None without the key.
    pub fn at_site(ctx: &'t Context<'_>) -> Option<MissingId<'t>> {
        use raw::site::animations_id_missing as site;
        // SAFETY: the context is this site's: EDI the lookup's key (the
        // resolver's local pair of resource pointers, each holding a
        // reference), ESP+10h its registry argument, EBP the resolver's frame
        // (push ebp / mov ebp,esp at 0x2D7B90); the resources and their name
        // entries live while the key references them.
        unsafe {
            let key = site::key(ctx)?;
            let first = key.first().map_or(Clip::NONE, |first| clip(first));
            let second = key.second().map_or(Clip::NONE, |second| clip(second));
            let second = (second.address != first.address).then_some(second);
            let registry = site::stack(ctx).and_then(|stack| stack.registry()).map(|registry| {
                if read(registry.actualized()) == 0 {
                    Registry::Unnumbered
                } else {
                    let (begin, end) = (read(registry.ids_begin()), read(registry.ids_end()));
                    Registry::Numbered { ids: end.wrapping_sub(begin) / 4 }
                }
            });
            let resolver = site::resolver(ctx);
            let caller = resolver.map(|frame| read(frame.return_address()));
            let above = resolver.map(|frame| {
                [
                    read(frame.above_0()),
                    read(frame.above_1()),
                    read(frame.above_2()),
                    read(frame.above_3()),
                    read(frame.above_4()),
                    read(frame.above_5()),
                ]
            });
            Some(MissingId { first, second, registry, caller, above, thread: ctx.thread() })
        }
    }
}

/// # Safety
/// `resource` is a live resource.
unsafe fn clip<'t>(resource: raw::ManagedResource) -> Clip<'t> {
    // SAFETY: the caller's; a name entry's name is a C string while the
    // resource is registered by name.
    let name = unsafe { resource.name_entry().and_then(|entry| c_string(entry.name(), NAME_LIMIT)) };
    Clip { address: resource.address(), name }
}

/// The fresh tree stores a direct resource after resolving the pair's id.
/// Keep both inputs intact for subsequent lookups. The engine retains EAX.
pub(crate) fn new_interval(ctx: &mut Context<'_>) {
    // SAFETY: the converter holds both resources of the source interval.
    let Some(key) = (unsafe { raw::site::animations_new_interval::key(ctx) }) else { return };
    // SAFETY: the two resource_ptrs at the start of the interval are the
    // pair just passed to the id resolver at 0x3997B0.
    if let Some(body) = unsafe { converted_body(key) } {
        ctx.set_reg(Reg::Eax, body.address());
    }
}

/// Compare the end event to the clip that actually played. The engine
/// still checks the sprint direction and current state and releases both
/// resources through its own stack slots.
pub(crate) fn sprint_end(ctx: &mut Context<'_>) {
    // SAFETY: sprint_clip_pair just constructed both handles on this stack.
    let Some(key) = (unsafe { raw::site::animations_sprint_end::key(ctx) }) else { return };
    // SAFETY: both resources remain held until after the load at 0x2E25ED.
    if unsafe { converted_body(key) }.is_some() {
        ctx.set_reg(Reg::Eax, key.address() + 4);
    }
}

/// A jump step waits for its pair's clip as the sprint wait does: the tree
/// played a converted pair's original, so the step's event names that. Any
/// other event is left to the engine's own comparison.
///
/// # Safety
/// `step` and `event` are the callback's live state and event.
unsafe fn original_ended(step: raw::JumpStep, event: raw::AnimationCallbackParams) -> bool {
    // SAFETY: the step holds both resources of its pair while it is the
    // machine's state, and the event its clip through the callback.
    let (body, ended) = unsafe { (converted_body(step.clips()), event.animation()) };
    body.zip(ended).is_some_and(|(body, ended)| body.address() == ended.address())
}

/// `animations.short_jump_end`: a jump off the ground, to its landing.
pub(crate) fn short_jump_ended(ctx: &Context<'_>) -> bool {
    use raw::site::animations_short_jump_end as site;
    // SAFETY: on_animation_end has its state in ECX and the event in EAX.
    let (Some(step), Some(event)) = (unsafe { (site::step(ctx), site::event(ctx)) }) else { return false };
    // SAFETY: both are live through the callback.
    unsafe { original_ended(step, event) }
}

/// `animations.short_landing_end`: the landing, to the end of the jump.
pub(crate) fn short_landing_ended(ctx: &Context<'_>) -> bool {
    use raw::site::animations_short_landing_end as site;
    // SAFETY: the landing's callback has its state in ESI and the event in EDI.
    let (Some(step), Some(event)) = (unsafe { (site::step(ctx), site::event(ctx)) }) else { return false };
    // SAFETY: both are live through the callback.
    unsafe { original_ended(step, event) }
}

/// `animations.jump_prepare_end`: a sprint jump's run-up, the sprint clip.
pub(crate) fn jump_prepare_ended(ctx: &Context<'_>) -> bool {
    use raw::site::animations_jump_prepare_end as site;
    // SAFETY: on_interval_end has its state in ECX and the event in EAX.
    let (Some(step), Some(event)) = (unsafe { (site::step(ctx), site::event(ctx)) }) else { return false };
    // SAFETY: both are live through the callback.
    unsafe { original_ended(step, event) }
}

/// Keep the same direct clip when restoring a tree from its ids.
pub(crate) fn use_original(ctx: &mut Context<'_>) {
    // SAFETY: animations.player_clip has the live registry entry in EDI.
    // The pair retains both clips, including their name entries.
    let Some(key) = (unsafe { raw::site::animations_player_clip::key(ctx) }) else { return };
    // SAFETY: the registry entry holds both resources through evaluation.
    if unsafe { converted_body(key) }.is_some() {
        ctx.set_reg(Reg::Edi, key.address() + 4);
    }
}

/// Only the pack splits previously identical resources. Other pairs can
/// differ too, so select the second resource only for the pack directory.
///
/// # Safety
/// The caller holds the pair and its resources for the duration of this call.
unsafe fn converted_body(key: raw::RegistryKey) -> Option<raw::ManagedResource> {
    // SAFETY: both fields belong to the live entry.
    let (first, second) = unsafe { (key.first()?, key.second()?) };
    if first.address() == second.address() {
        return None;
    }
    // SAFETY: first is retained by the pair for the duration of this read.
    let path = unsafe { clip(first) }.name?.to_bytes();
    let path = path.strip_prefix(b"resources/").unwrap_or(path);
    path.starts_with(b"animations/single/weapons/srp_handling_021/").then_some(second)
}

/// A distinct, empty boost function. The draw passes it by const reference
/// (0x247687 -> 0x2E2F93 -> 0x2FF633 -> 0x39F769 -> 0x3B197A). Its address
/// identifies this view without storing a player or a registry across draws.
/// Empty means the engine can always use the interval's retained clip.
#[repr(align(8))]
struct DirectView([u32; 8]);
static DIRECT_VIEW: DirectView = DirectView([0; 8]);

fn direct_view() -> u32 {
    DIRECT_VIEW.0.as_ptr() as usize as u32
}

pub(crate) fn select_view(ctx: &mut Context<'_>) {
    use raw::site::animations_own_view as site;
    // SAFETY: mt_draw holds the player and has just constructed the resolver.
    let (Some(player), Some(resolver)) = (unsafe { (site::player(ctx), site::resolver(ctx)) }) else { return };
    // SAFETY: both are live through the draw. Leave body and dead views alone.
    if unsafe { read(resolver.manager()) == 0 && read(player.alive()) != 0 } {
        ctx.set_reg(Reg::Eax, direct_view());
    }
}

pub(crate) fn draw_interval(ctx: &mut Context<'_>) {
    use raw::site::animations_draw_interval as site;
    if ctx.reg(Reg::Ecx) != direct_view() {
        return;
    }
    // SAFETY: the current animation node owns the interval through this draw.
    let Some(interval) = (unsafe { site::interval(ctx) }) else { return };
    // SAFETY: the interval's clip is retained for the draw.
    let (id, Some(current)) = (unsafe { (read(interval.clip_id()), interval.clip()) }) else { return };
    let registry = raw::image::animations_registry();
    // SAFETY: the registry lives in the image. A draw observes a stable vector.
    let (numbered, begin, end) = unsafe {
        (read(registry.actualized()), read(registry.ids_begin()), read(registry.ids_end()))
    };
    // The lobby is still drawn while the next match's registry is numbered.
    // Its idle has a direct clip and no id. Never index the vector for it.
    if numbered == 0 || begin == 0 || u32::from(id) >= end.saturating_sub(begin) / 4 {
        return;
    }
    // SAFETY: the checked slot is within the live vector of entry pointers.
    let Some(key) = (unsafe { (begin as *const Option<raw::RegistryKey>).add(usize::from(id)).read() }) else { return };
    // SAFETY: the registry owns this entry and retains its two resources.
    if unsafe { converted_body(key) }.is_some_and(|body| body.address() == current.address()) {
        // With the empty delegate the engine consumes just the resource_ptr
        // at +0, retaining it exactly as it would the interval's own clip.
        ctx.set_reg(Reg::Eax, key.address());
    }
}
