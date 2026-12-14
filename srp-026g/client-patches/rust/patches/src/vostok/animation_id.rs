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
use super::sync::Lock;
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

/// The slots of a locomotion set's block: stand, aimed_stand, crouch and
/// aimed_crouch 54 each, sprint 6, jump 60, stand_hit 8 (0x3388AB..0x3388E6).
const SLOTS: usize = 290;

/// A first-person clip of the optional 0.21 movement pack.
///
/// # Safety
/// `resource` is a live resource.
unsafe fn drawn_only(resource: raw::ManagedResource) -> bool {
    // SAFETY: the caller's.
    let Some(path) = (unsafe { clip(resource) }).name else { return false };
    let path = path.to_bytes();
    path.strip_prefix(b"resources/").unwrap_or(path).starts_with(b"animations/single/weapons/srp_handling_021/")
}

/// The pack's clips are drawn, never simulated. A pair whose first clip is
/// one is made of its body clip twice, as before the pack: the states, the
/// registry's entries and ids, the trees and their events are the game's own.
/// The game makes a pair of two clip handles in two places of one convention
/// (EAX the first handle, the stack argument the second): [`pair`] and
/// [`registry_entry`].
///
/// # Safety
/// `first` and `second` are the handles at such a start, held by its caller
/// through the call.
unsafe fn body_twice(ctx: &mut Context<'_>, first: raw::LocomotionClip, second: raw::LocomotionClip) {
    // SAFETY: the handle holds its clip.
    if unsafe { first.clip().is_some_and(|clip| drawn_only(clip)) } {
        ctx.set_reg(Reg::Eax, second.address());
    }
}

/// animations_pair: the pairs the states keep and the registry is asked for.
pub(crate) fn pair(ctx: &mut Context<'_>) {
    use raw::site::animations_pair as site;
    // SAFETY: animations_pair's entry: EAX and its stack argument each point
    // to a handle its caller holds through the call.
    let (first, second) = unsafe { (site::first(ctx), site::frame(ctx).and_then(|frame| frame.second())) };
    let first = first.expect("animations_pair has its first handle");
    let second = second.expect("animations_pair has its second handle");
    // SAFETY: those handles, at their maker's start.
    unsafe { body_twice(ctx, first, second) }
}

/// The registry entry's constructor: the pairs register_animation keeps and
/// numbers, made of its two handles, not of its lookup's key.
pub(crate) fn registry_entry(ctx: &mut Context<'_>) {
    use raw::site::animations_registry_entry as site;
    // SAFETY: the constructor's entry: EAX and its stack argument are the two
    // handles register_animation was given, held through the call.
    let (first, second) = unsafe { (site::first(ctx), site::frame(ctx).and_then(|frame| frame.second())) };
    let first = first.expect("the registry entry's constructor has its first handle");
    let second = second.expect("the registry entry's constructor has its second handle");
    // SAFETY: those handles, at their maker's start.
    unsafe { body_twice(ctx, first, second) }
}

/// A distinct, empty boost function. The draw passes it by const reference
/// (0x247687 -> 0x2E2F93 -> 0x2FF633 -> 0x39F769 -> 0x3B197A). Its address
/// identifies the looked-through player's draw. Empty means the engine can
/// always use the interval's retained clip.
#[repr(align(8))]
struct DirectView([u32; 8]);
static DIRECT_VIEW: DirectView = DirectView([0; 8]);

fn direct_view() -> u32 {
    DIRECT_VIEW.0.as_ptr() as usize as u32
}

/// The clip set of the gun the looked-through player holds, from his draw's
/// start to its bones: one draw a frame takes [`DIRECT_VIEW`], on one task.
struct Viewed(raw::LocomotionClips);
// SAFETY: the set is the game's, read only, alive while its gun is held.
unsafe impl Send for Viewed {}
static VIEWED: Lock<Option<Viewed>> = Lock::new(None);

pub(crate) fn select_view(ctx: &mut Context<'_>) {
    use raw::site::animations_own_view as site;
    // SAFETY: mt_draw holds the player and has just constructed the resolver.
    let (Some(player), Some(resolver)) = (unsafe { (site::player(ctx), site::resolver(ctx)) }) else { return };
    // SAFETY: both are live through the draw. Leave body and dead views
    // alone. The held item is read as a gun only when its vtable says so.
    let clips = unsafe {
        if read(resolver.manager()) != 0 || read(player.alive()) == 0 {
            return;
        }
        player.held_item().filter(|held| read(held.vtable()) == raw::image::WEAPON_VTABLE)
            .and_then(|held| held.weapon().user_animations()).and_then(|user| user.clips())
    };
    let Some(clips) = clips else { return };
    VIEWED.with(ctx.thread(), |viewed| *viewed = Some(Viewed(clips)));
    ctx.set_reg(Reg::Eax, direct_view());
}

pub(crate) fn draw_interval(ctx: &mut Context<'_>) {
    use raw::site::animations_draw_interval as site;
    if ctx.reg(Reg::Ecx) != direct_view() {
        return;
    }
    // SAFETY: the current animation node owns the interval through this draw.
    let Some(current) = (unsafe { site::interval(ctx).and_then(|interval| interval.clip()) }) else { return };
    let Some(clips) = VIEWED.with(ctx.thread(), |viewed| viewed.as_ref().map(|viewed| viewed.0)) else { return };
    // SAFETY: select_view took the set in this draw; its blocks hold their
    // clips. A body clip in several slots (a run and its fire) is drawn as
    // the first one's.
    let drawn = (0..SLOTS).find_map(|slot| unsafe {
        let (body, first) = (clips.body().at(slot), clips.first_view().at(slot));
        (body.clip().is_some_and(|body| body.address() == current.address())
            && first.clip().is_some_and(|first| drawn_only(first))).then_some(first)
    });
    if let Some(first) = drawn {
        // With the empty delegate the engine consumes just the resource_ptr
        // at +0, retaining it exactly as it would the interval's own clip.
        ctx.set_reg(Reg::Eax, first.address());
    }
}
