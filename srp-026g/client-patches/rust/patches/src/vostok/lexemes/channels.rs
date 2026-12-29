//! The animation player's fixed subscription buffer. Names and handlers
//! live until the outermost dispatch returns. Disabled handlers are
//! removed together, preserving the order of both lists.

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

use super::super::ui::c_string;
use super::{Context, raw, read, site};

const CAPACITY: usize = raw::ChannelBuffer::SIZE;
type Channel = raw::SubscribedChannel;
type Listener = raw::AnimationListener;

/// Exclusive write cursor. The live prefix consists of word-aligned
/// channels, names and listeners. A name never occupies a partial word.
struct Writer {
    buffer: raw::ChannelBuffer,
    used: usize,
}

impl Writer {
    /// # Safety
    /// The player is live and no other writer is appending to the list.
    unsafe fn append(player: raw::EventChannels) -> Option<Self> {
        // SAFETY: all three fields refer to the player's fixed buffer.
        let (buffer, used, left) = unsafe {
            let buffer = player.buffer();
            let used = player.first_free().addr().checked_sub(buffer.bytes().addr())?;
            (buffer, used, read(player.left()) as usize)
        };
        (used <= CAPACITY && used.is_multiple_of(4) && left == CAPACITY - used).then_some(Self { buffer, used })
    }

    fn fits(&self, name: Option<&CStr>) -> bool {
        let header = name.map_or(0, |name| Channel::SIZE + name.to_bytes_with_nul().len().next_multiple_of(4));
        header + Listener::SIZE <= CAPACITY - self.used
    }

    fn take(&mut self, size: usize) -> raw::ChannelWord {
        let start = self.used;
        self.used += size;
        assert!(self.used <= CAPACITY && size.is_multiple_of(4));
        // SAFETY: positive, aligned number of bytes reserved inside this buffer.
        unsafe { self.buffer.words().at(start / 4) }
    }

    /// # Safety
    /// The name is valid independently of the unallocated suffix.
    unsafe fn channel(&mut self, name: &CStr) -> Channel {
        let bytes = name.to_bytes_with_nul();
        let size = Channel::SIZE + bytes.len().next_multiple_of(4);
        let cell = self.take(size);
        // SAFETY: the occupied prefix now includes this header and the
        // padded name. Do not copy padding from the caller or scratch.
        unsafe {
            let channel = cell.channel();
            let dest = self.buffer.bytes().add(self.used - size + Channel::SIZE);
            dest.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            channel.set_name(dest);
            channel.set_next(None);
            channel.set_first(None);
            channel
        }
    }

    /// # Safety
    /// The source is valid during the copy, the destination is unoccupied
    /// and ownership is transferred according to the policy of this pass.
    unsafe fn listener(&mut self, value: Entry, policy: Policy) -> Listener {
        let cell = self.take(Listener::SIZE);
        // SAFETY: allocated space for a complete handler. The callback
        // payload need not fill the 24 bytes, so it is only ever copied.
        unsafe {
            let dest = cell.listener();
            let callback = dest.callback();
            let manager = read(value.callback.manager());
            if !trivial(manager) {
                raw::engine_listener_copy(Some(callback), Some(value.callback));
            } else {
                callback.manager().write(manager);
                if manager != 0 {
                    callback.payload().copy_from_nonoverlapping(value.callback.payload(), 24);
                }
            }
            dest.set_clip(value.clip);
            if let (Policy::Clone, Some(clip)) = (policy, value.clip) {
                AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
            }
            dest.object().write(value.object);
            dest.set_next(None);
            dest.subscriber().write(value.subscriber);
            dest.domain().write(value.domain);
            dest.enabled().write(1);
            dest
        }
    }

    /// # Safety
    /// This writer belongs to the player's buffer. All newly written
    /// channels and listeners are linked and fully initialized.
    unsafe fn publish(self, player: raw::EventChannels) {
        // SAFETY: used is bounded by the fixed buffer length.
        unsafe {
            player.set_first_free(self.buffer.bytes().add(self.used));
            player.left().write((CAPACITY - self.used) as u32);
        }
    }
}

struct Entry {
    callback: raw::EventFunctor,
    clip: Option<raw::ManagedResource>,
    object: u32,
    subscriber: u32,
    domain: u8,
}

fn trivial(manager: u32) -> bool {
    manager == 0 || manager & 1 != 0
}

/// A tagged manager owns no out-of-line state. Its live subscriptions
/// can transfer their references directly. Managed functions need real
/// clones and destruction in the original order, including scratch.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    Transfer,
    Clone,
}

/// # Safety
/// The list belongs to this update thread and stays in place during the walk.
unsafe fn policy(mut channel: Option<Channel>) -> Policy {
    while let Some(group) = channel {
        // SAFETY: live channel and its chain of initialized listeners.
        unsafe {
            let mut cursor = group.first();
            while let Some(entry) = cursor {
                if !trivial(read(entry.callback().manager())) {
                    return Policy::Clone;
                }
                cursor = entry.next();
            }
            channel = group.next();
        }
    }
    Policy::Transfer
}

/// # Safety
/// This list is being discarded. In a transfer the enabled references
/// have already been passed to another list, so only disabled ones end.
unsafe fn discard(mut channel: Option<Channel>, policy: Policy) {
    while let Some(group) = channel {
        // SAFETY: the buffer stays in place. Each subscription owns one
        // optional managed resource and an embedded function.
        let mut cursor = unsafe { group.first() };
        while let Some(entry) = cursor {
            // SAFETY: read the successor before calling out to a destructor.
            unsafe {
                cursor = entry.next();
                if (policy == Policy::Clone || read(entry.enabled()) == 0) && entry.clip().is_some() {
                    raw::engine_managed_release(entry.reference().cast());
                }
                let callback = entry.callback();
                if policy == Policy::Clone && !trivial(read(callback.manager())) {
                    raw::engine_listener_clear(Some(callback));
                } else {
                    callback.manager().write(0);
                }
            }
        }
        // SAFETY: disposing the payloads does not remove list elements.
        channel = unsafe { group.next() };
    }
}

/// # Safety
/// The source is a live list, disjoint from the empty destination. Both
/// buffers have the same capacity and we retain at most the source data.
unsafe fn copy_enabled(mut source: Option<Channel>, dest: &mut Writer, policy: Policy) -> Option<Channel> {
    let mut first = None;
    let mut last: Option<Channel> = None;
    while let Some(group) = source {
        // SAFETY: both links are initialized and the buffer stays live.
        let mut cursor = unsafe {
            source = group.next();
            group.first()
        };
        let mut tail: Option<Listener> = None;
        while let Some(entry) = cursor {
            // SAFETY: group and its listener list are in the source.
            // Each enabled entry has an initialized payload.
            let value = unsafe {
                cursor = entry.next();
                if read(entry.enabled()) == 0 {
                    continue;
                }
                Entry {
                    callback: entry.callback(),
                    subscriber: read(entry.subscriber()),
                    clip: entry.clip(),
                    object: read(entry.object()),
                    domain: read(entry.domain()),
                }
            };
            // SAFETY: the two buffers are disjoint. Only create a copy
            // of a channel when we see its first enabled subscription.
            unsafe {
                tail = Some(if let Some(prev) = tail {
                    let listener = dest.listener(value, policy);
                    prev.set_next(Some(listener));
                    listener
                } else {
                    let name = c_string(group.name(), CAPACITY).expect("stored channel name");
                    let next = dest.channel(name);
                    if let Some(prev) = last {
                        prev.set_next(Some(next));
                    } else {
                        first = Some(next);
                    }
                    last = Some(next);
                    let listener = dest.listener(value, policy);
                    next.set_first(Some(listener));
                    listener
                });
            }
        }
    }
    first
}

pub fn compact(ctx: &Context<'_>) {
    // SAFETY: the player owns all list storage at 0x391E10. A direct
    // request to compact is also used when resetting subscribers.
    let (player, current, buffer) = unsafe {
        let args = site::lexemes_compact::arguments(ctx).expect("compact arguments");
        let player = args.player().expect("animation player");
        player.clean().write(1);
        (player, player.subscriptions().first(), player.buffer())
    };
    let mut output = Writer { buffer, used: 0 };
    if current.is_some() {
        let mut scratch = raw::ChannelBufferStorage::zeroed();
        let mut staging = Writer { buffer: scratch.handle(), used: 0 };
        // SAFETY: scratch stays in place and has the full capacity of
        // the player. Commit only after the entire new list is linked.
        unsafe {
            let how = policy(current);
            let held = copy_enabled(current, &mut staging, how);
            discard(current, how);
            let new = copy_enabled(held, &mut output, how);
            player.subscriptions().set_first(new);
            if how == Policy::Clone {
                discard(held, how);
            }
        }
    }
    // SAFETY: all output entries and their list head are now published.
    unsafe { output.publish(player) };
}

pub fn clear(ctx: &Context<'_>) {
    // SAFETY: the owner is destroying its list at 0x391DB0.
    unsafe { discard(site::lexemes_clear::first(ctx), Policy::Clone) };
}

pub fn subscribe(ctx: &Context<'_>) {
    use site::lexemes_subscribe as at;
    // SAFETY: 0x391C40 receives a stable name, event function, optional
    // object key, subscriber and address of a resource slot.
    let (player, name, value) = unsafe {
        let args = at::arguments(ctx).expect("subscribe arguments");
        let Some(name) = c_string(args.name(), CAPACITY) else { return };
        let value = Entry {
            callback: args.callback().expect("event function"),
            clip: args.clip().expect("clip slot").resource(),
            object: read(args.object()),
            subscriber: read(args.subscriber()),
            domain: u8::MAX,
        };
        (at::player(ctx).expect("animation player"), name, value)
    };
    // SAFETY: a subscription can only append to this buffer on its owner's thread.
    let Some(mut output) = (unsafe { Writer::append(player) }) else { return };
    // SAFETY: existing entries remain valid during an append, including
    // when the call came from a live listener. Publish only whole records.
    unsafe {
        let head = player.subscriptions();
        let mut channel = head.first();
        let mut previous: Option<Channel> = None;
        while let Some(group) = channel {
            if c_string(group.name(), CAPACITY) == Some(name) {
                if !output.fits(None) {
                    return;
                }
                let mut last = group.first().expect("a registered channel has listeners");
                while let Some(next) = last.next() {
                    last = next;
                }
                last.set_next(Some(output.listener(value, Policy::Clone)));
                output.publish(player);
                return;
            }
            previous = channel;
            channel = group.next();
        }
        if !output.fits(Some(name)) {
            return;
        }
        let channel = output.channel(name);
        channel.set_first(Some(output.listener(value, Policy::Clone)));
        if let Some(prev) = previous {
            prev.set_next(Some(channel));
        } else {
            head.set_first(Some(channel));
        }
        output.publish(player);
    }
}

pub fn unsubscribe(ctx: &Context<'_>) {
    use site::lexemes_unsubscribe as at;
    // SAFETY: the name remains valid throughout the search. No references
    // into the buffer are used after compaction.
    let (name, player, subscriber) = unsafe {
        let args = at::arguments(ctx).expect("unsubscribe arguments");
        let label = at::name(ctx).expect("channel name");
        let Some(name) = c_string(label.text(), CAPACITY) else { return };
        (name, args.player().expect("animation player"), read(args.subscriber()))
    };
    // SAFETY: only the owner mutates the list. A known channel is
    // compacted on exit even if no subscriber matched (0x3922D8).
    let mut channel = unsafe { player.subscriptions().first() };
    while let Some(group) = channel {
        // SAFETY: each link stays valid until the final compaction.
        unsafe {
            if c_string(group.name(), CAPACITY) != Some(name) {
                channel = group.next();
                continue;
            }
            let mut cursor = group.first();
            while let Some(entry) = cursor {
                if read(entry.subscriber()) == subscriber {
                    let callback = entry.callback();
                    if trivial(read(callback.manager())) {
                        callback.manager().write(0);
                    } else {
                        let mut empty = raw::EventFunctorStorage::zeroed();
                        let moved = empty.handle();
                        raw::engine_listener_move(Some(moved), Some(callback));
                        raw::engine_listener_clear(Some(moved));
                    }
                    entry.subscriber().write(0);
                    entry.enabled().write(0);
                    player.clean().write(0);
                    break;
                }
                cursor = entry.next();
            }
            if read(player.depth()) == 0 {
                raw::engine_animation_compact(Some(player));
            }
        }
        return;
    }
}
