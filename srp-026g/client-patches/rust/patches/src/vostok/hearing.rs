//! A player's clips tell of what comes in them, each on a channel of its own: who hears it, for the parts that are Rust.

use core::ffi::{CStr, c_void};

use super::hook::CallbackEntry;
use crate::raw::{self, image};

/// A clip is over, or an interval of it.
pub(super) const CLIP_OVER: &CStr = c"\x01";
pub(super) const INTERVAL_OVER: &CStr = c"\x02";

/// Who hears of an event: a function, bound as its manager has it, and what it is found by among those who listen.
pub(super) struct Hearer {
    pub(super) manager: u32,
    pub(super) method: [u32; 3],
    pub(super) key: u32,
}

impl Hearer {
    /// A method of ours in the convention of the game's, of the object it is found by.
    pub(super) fn method<F>(entry: CallbackEntry<F>, of: u32) -> Hearer {
        Hearer { manager: image::EVENT_MEMBER_FUNCTOR, method: [entry.entry() as usize as u32, 0, of], key: of }
    }
}

/// Its clips tell of an event, of one object's alone if `domain` says which.
///
/// # Safety
/// `player` is live, on the thread that ticks them, and who hears stops listening before it or they are gone.
pub(super) unsafe fn listen(player: raw::Player, channel: &'static CStr, hearer: &Hearer, domain: u32) {
    let mut functor = raw::EventFunctorStorage::zeroed();
    let mut resource = raw::EventResourceStorage::zeroed();
    // SAFETY: the caller's. The game copies the functor, whose manager is tagged 1: its buffer is plain bytes.
    unsafe {
        let made = functor.handle();
        made.manager().write(hearer.manager | 1);
        for (to, word) in [made.buffer().function(), made.buffer().adjust(), made.buffer().object()].into_iter().zip(hearer.method) {
            to.write(word);
        }
        let (channels, key) = (Some(player.event_channels()), hearer.key as usize as *const c_void);
        raw::engine_subscribe_event_channel(channels, channel.as_ptr().cast(), Some(made), key, resource.handle().resource(), domain);
    }
}

/// # Safety
/// `player` is live, on the thread that ticks them.
pub(super) unsafe fn stop_listening(player: raw::Player, channel: &'static CStr, key: u32) {
    let (channel, key) = (channel.as_ptr().cast(), key as usize as *const c_void);
    // SAFETY: the caller's.
    unsafe { raw::engine_unsubscribe_event_channel(channel, Some(player.event_channels()), key) };
}
