//! The animation player's subscriptions: who hears what its clips tell, in one buffer of a fixed size
//! (docs/notes/animation-playback.md, "Subscription buffer").
//!
//! A list of channels, in the order of the buffer. A channel is followed by its name and that by the first who listens on
//! it; who comes later goes where the buffer ends. Nothing moves before the outermost dispatch returns: who is gone is
//! disabled, and [`compact`] takes all of them out at once, in the order of both lists.

use core::arch::x86::{__m128i, _mm_loadu_si128, _mm_storeu_si128};
use core::iter::successors;
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU32, Ordering};

use super::super::hook::{Handle, Thread};
use super::super::ui::c_string;
use super::{Context, raw, read, site};

const CAPACITY: usize = raw::ChannelBuffer::SIZE;
type Channel = raw::SubscribedChannel;
type Listener = raw::AnimationListener;
type Place = raw::ChannelPlace;
const LISTENER: u32 = Listener::SIZE as u32;

/// What of a buffer is free: from a place to the buffer's end.
struct Room {
    at: Place,
    left: usize,
}

impl Room {
    /// All of a buffer.
    ///
    /// # Safety
    /// The buffer is live and nothing in it is needed any more.
    unsafe fn whole(buffer: raw::ChannelBuffer) -> Self {
        // SAFETY: the caller's.
        Self { at: unsafe { buffer.places() }, left: CAPACITY }
    }

    /// What the player has left. The two fields change together: here, and where a list is emptied.
    ///
    /// # Safety
    /// The player is live, on the thread that ticks them.
    unsafe fn of(player: raw::EventChannels) -> Self {
        // SAFETY: the caller's.
        unsafe { Self { at: player.free().expect("a player's subscriptions"), left: read(player.left()) as usize } }
    }

    /// The next `size` bytes, a multiple of four, if there are as many.
    fn take(&mut self, size: usize) -> Option<Place> {
        self.left = self.left.checked_sub(size)?;
        let taken = self.at;
        // SAFETY: at most the buffer's end.
        self.at = unsafe { taken.at(size) };
        Some(taken)
    }

    /// # Safety
    /// As for [`Room::of`]; this is room in the player's own buffer, and all before it is written.
    unsafe fn publish(self, player: raw::EventChannels) {
        // SAFETY: the caller's.
        unsafe {
            player.set_free(Some(self.at));
            player.left().write(self.left as u32);
        }
    }
}

/// Who wants to hear, and of what.
struct Subscription {
    callback: raw::EventFunctor,
    clip: Option<raw::ManagedResource>,
    object: u32,
    subscriber: u32,
    domain: u8,
}

impl Subscription {
    /// Written as a listener, with a reference of its own to its clip. The bytes a listener does not use stay as they are.
    ///
    /// # Safety
    /// `to` is free room for a listener; what the subscription names is live and elsewhere.
    #[inline(always)]
    unsafe fn write(self, to: Place) -> Listener {
        // SAFETY: the caller's.
        unsafe {
            let made = to.listener();
            let callback = made.callback();
            let manager = read(self.callback.manager());
            if managed(manager) {
                raw::engine_listener_copy(Some(callback), Some(self.callback));
            } else {
                callback.manager().write(manager);
                if manager != 0 {
                    callback.payload().copy_from_nonoverlapping(self.callback.payload(), 24);
                }
            }
            if let Some(clip) = self.clip {
                AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
            }
            made.set_clip(self.clip);
            made.object().write(self.object);
            made.set_next(None);
            made.subscriber().write(self.subscriber);
            made.domain().write(self.domain);
            made.enabled().write(1);
            made
        }
    }
}

/// Whether a function is copied and ended by a manager of its own: not when it is empty, nor when its manager is tagged,
/// which says its bytes are all there is to it.
fn managed(manager: u32) -> bool {
    manager != 0 && manager & 1 == 0
}

/// The bytes a name takes with its zero, in whole words.
fn padded(name: &[u8]) -> usize {
    name.len().next_multiple_of(4)
}

/// A channel nobody listens on yet, and its name.
///
/// # Safety
/// `to` is free room for a channel and the name, which ends with its zero.
unsafe fn write_channel(to: Place, name: &[u8]) -> Channel {
    // SAFETY: the caller's.
    unsafe {
        let made = to.channel();
        let text = made.text().cast::<u8>();
        text.copy_from_nonoverlapping(name.as_ptr(), name.len());
        made.set_name(text);
        made.set_next(None);
        made.set_first(None);
        made
    }
}

/// Puts a channel after the last one, or first.
///
/// # Safety
/// The list is live, `last` in it.
unsafe fn link(head: raw::ChannelHead, last: Option<Channel>, next: Option<Channel>) {
    // SAFETY: the caller's.
    unsafe {
        match last {
            Some(last) => last.set_next(next),
            None => head.set_first(next),
        }
    }
}

/// The channels of a list. Each is asked for its next one before it is given out.
///
/// # Safety
/// The list is live, and its links stay as they are, as long as it is walked.
unsafe fn channels(first: Option<Channel>) -> impl Iterator<Item = Channel> {
    // SAFETY: the caller's.
    successors(first, |channel| unsafe { channel.next() })
}

/// Who listens on a channel, the disabled too. As [`channels`].
///
/// # Safety
/// As for [`channels`].
unsafe fn listeners(channel: Channel) -> impl Iterator<Item = Listener> {
    // SAFETY: the caller's.
    successors(unsafe { channel.first() }, |entry| unsafe { entry.next() })
}

/// The channel of a name, or the last one if there is none.
///
/// # Safety
/// The list is live, and `name` ends with a zero.
unsafe fn find(head: raw::ChannelHead, name: *const u8) -> Result<Channel, Option<Channel>> {
    let mut last = None;
    // SAFETY: the caller's; every channel's name ends with a zero, and neither is read past the first of the two.
    unsafe {
        for channel in channels(head.first()) {
            let (mut at, own) = (0, channel.name());
            while read(own.add(at)) == *name.add(at) {
                if *name.add(at) == 0 {
                    return Ok(channel);
                }
                at += 1;
            }
            last = Some(channel);
        }
    }
    Err(last)
}

/// Ends every listener of a list that is given up.
///
/// # Safety
/// The list is live, on the thread that ticks its player, and only read as bytes from now on.
unsafe fn discard(first: Option<Channel>) {
    // SAFETY: the caller's. What a clip or a function does as it ends does not reach the buffer.
    unsafe {
        for channel in channels(first) {
            for entry in listeners(channel) {
                release_clip(entry);
                let callback = entry.callback();
                if managed(read(callback.manager())) {
                    raw::engine_listener_clear(Some(callback));
                } else {
                    callback.manager().write(0);
                }
            }
        }
    }
}

/// # Safety
/// The listener is live and gives its reference up.
unsafe fn release_clip(entry: Listener) {
    // SAFETY: the caller's.
    unsafe {
        if entry.clip().is_some() {
            raw::engine_managed_release(entry.reference().cast());
        }
    }
}

/// Where the last listener of a list ends, or `start` if it is empty. None if a function has a manager of its own.
///
/// # Safety
/// The list is live, in the buffer that starts at `start`.
unsafe fn end_if_plain(first: Option<Channel>, start: u32) -> Option<u32> {
    let mut end = start;
    // SAFETY: the caller's.
    unsafe {
        for channel in channels(first) {
            // The listeners of a channel are in the order of the buffer: the last one is the furthest.
            let mut last = 0;
            for entry in listeners(channel) {
                if managed(read(entry.callback().manager())) {
                    return None;
                }
                last = entry.address();
            }
            end = end.max(last + LISTENER);
        }
    }
    Some(end)
}

/// How much of a list is already where a compaction puts it.
struct Packed {
    /// The last channel that stays as it is.
    last: Option<Channel>,
    /// The first that does not: not everybody on it is enabled, or they are not one after the other. Nothing but the list
    /// is in the buffer, and its channels are in its order, so this one is right where those that stay end.
    rest: Option<Channel>,
    end: u32,
}

/// # Safety
/// The list is live, in the buffer that starts at `start`.
unsafe fn packed(first: Option<Channel>, start: u32) -> Packed {
    let mut found = Packed { last: None, rest: first, end: start };
    // SAFETY: the caller's.
    unsafe {
        for channel in channels(first) {
            let mut after = channel.first().map_or(0, Listener::address);
            for entry in listeners(channel) {
                if entry.address() != after || read(entry.enabled()) == 0 {
                    return found;
                }
                after += LISTENER;
            }
            found = Packed { last: Some(channel), rest: channel.next(), end: after };
        }
    }
    found
}

/// The buffer as it was before it is written anew: at the same offsets.
struct Before {
    places: Place,
    start: u32,
}

/// What it is copied by.
const BLOCK: usize = 64;
const _: () = assert!(CAPACITY.is_multiple_of(BLOCK));

impl Before {
    /// The part of a buffer from one address in it to another.
    ///
    /// # Safety
    /// Both are in the buffer or at its end, and only what is between them is asked for.
    unsafe fn copy(room: &mut MaybeUninit<raw::ChannelBufferStorage>, buffer: raw::ChannelBuffer, from: u32, to: u32) -> Self {
        // SAFETY: whole blocks of the buffer, which has a whole number of them, to the same ones of the room.
        unsafe {
            let copy = raw::ChannelBufferStorage::unwritten(room);
            let start = buffer.address();
            for block in (from - start) as usize / BLOCK..((to - start) as usize).div_ceil(BLOCK) {
                let from = buffer.places().at(block * BLOCK).bytes().cast::<__m128i>();
                let to = copy.places().at(block * BLOCK).bytes().cast::<__m128i>();
                let parts = (
                    _mm_loadu_si128(from),
                    _mm_loadu_si128(from.add(1)),
                    _mm_loadu_si128(from.add(2)),
                    _mm_loadu_si128(from.add(3)),
                );
                _mm_storeu_si128(to, parts.0);
                _mm_storeu_si128(to.add(1), parts.1);
                _mm_storeu_si128(to.add(2), parts.2);
                _mm_storeu_si128(to.add(3), parts.3);
            }
            Self { places: copy.places(), start }
        }
    }

    /// # Safety
    /// The address is of the part that was copied.
    unsafe fn at(&self, address: u32) -> Place {
        // SAFETY: the caller's.
        unsafe { self.places.at((address - self.start) as usize) }
    }

    /// The first enabled one, from `cursor` on.
    ///
    /// # Safety
    /// As for [`Before::at`].
    unsafe fn enabled(&self, mut cursor: Option<Listener>) -> Option<Listener> {
        while let Some(entry) = cursor {
            // SAFETY: the caller's; a listener's links go to listeners after the part that stays.
            unsafe {
                let entry = self.at(entry.address()).listener();
                if read(entry.enabled()) != 0 {
                    return Some(entry);
                }
                cursor = entry.next();
            }
        }
        None
    }
}

/// Copies a name to its new place: whole words, and of the last one what is up to the zero.
///
/// # Safety
/// The name takes `words` words and its zero is in the last; the two do not overlap.
unsafe fn move_name(from: *mut u32, to: *mut u32, words: usize) {
    const ONES: u32 = u32::from_ne_bytes([1; 4]);
    const HIGHS: u32 = u32::from_ne_bytes([0x80; 4]);
    // SAFETY: the caller's.
    unsafe {
        let last = words - 1;
        for i in 0..last {
            to.add(i).write(read(from.add(i)));
        }
        let (text, kept) = (read(from.add(last)), read(to.add(last)));
        let zero = text.wrapping_sub(ONES) & !text & HIGHS;
        let named = zero ^ zero.wrapping_sub(1);
        to.add(last).write(kept ^ (kept ^ text) & named);
    }
}

/// A listener of plain bytes at its new place, enabled; its reference to its clip goes with it.
///
/// # Safety
/// Both are room for a listener, and do not overlap.
unsafe fn move_listener(from: Listener, to: Listener) {
    // SAFETY: the caller's.
    unsafe {
        let manager = read(from.callback().manager());
        to.callback().manager().write(manager);
        if manager != 0 {
            let (from, to) = (from.carried().cast::<__m128i>(), to.carried().cast::<__m128i>());
            _mm_storeu_si128(to, _mm_loadu_si128(from));
            _mm_storeu_si128(to.add(1), _mm_loadu_si128(from.add(1)));
        } else {
            to.set_clip(from.clip());
            to.object().write(read(from.object()));
        }
        to.subscriber().write(read(from.subscriber()));
        to.domain().write(read(from.domain()));
        to.enabled().write(1);
    }
}

/// Packs a list of plain bytes from its first channel that does not stay. A clip's reference goes with who holds it, and
/// only those of the disabled end, in the order of the list.
///
/// # Safety
/// As for [`compact`]; the last listener ends at `end`.
unsafe fn pack(player: raw::EventChannels, end: u32) {
    // SAFETY: the caller's. All but the channels that stay is read from the copy, never from what is written here.
    unsafe {
        let (head, buffer) = (player.subscriptions(), player.buffer());
        let start = buffer.address();
        let found = packed(head.first(), start);
        let mut room = MaybeUninit::uninit();
        let before = Before::copy(&mut room, buffer, found.end, end);
        for channel in channels(found.rest) {
            for entry in listeners(channel) {
                if read(entry.enabled()) == 0 {
                    release_clip(entry);
                }
                entry.callback().manager().write(0);
            }
        }
        let mut last = found.last;
        let mut at = buffer.places().at((found.end - start) as usize);
        link(head, last, Some(at.channel()));
        let mut next = found.rest;
        while let Some(channel) = next {
            let from = before.at(channel.address()).channel();
            next = from.next();
            let first = from.first().expect("a channel somebody listened on");
            let Some(mut entry) = before.enabled(Some(first)) else { continue };
            let made = at.channel();
            let named = (first.address() - channel.address()) as usize;
            move_name(from.text(), made.text(), (named - Channel::SIZE) / 4);
            at = at.at(named);
            made.set_name(made.text().cast());
            made.set_first(Some(at.listener()));
            loop {
                let moved = at.listener();
                move_listener(entry, moved);
                at = at.at(Listener::SIZE);
                let Some(next) = before.enabled(entry.next()) else {
                    moved.set_next(None);
                    break;
                };
                moved.set_next(Some(at.listener()));
                entry = next;
            }
            // Taken back below if there is no other.
            made.set_next(Some(at.channel()));
            last = Some(made);
        }
        link(head, last, None);
        Room { at, left: CAPACITY - (at.address() - start) as usize }.publish(player);
    }
}

/// The enabled part of a list written to the start of another buffer: each function and each reference is copied.
///
/// # Safety
/// The list is live and in another buffer than the room.
unsafe fn copy_enabled(source: Option<Channel>, to: &mut Room) -> Option<Channel> {
    let (mut first, mut last): (Option<Channel>, Option<Channel>) = (None, None);
    // SAFETY: the caller's; what is enabled of a list takes no more room than the list did.
    unsafe {
        for channel in channels(source) {
            let mut made: Option<Channel> = None;
            let mut tail: Option<Listener> = None;
            for entry in listeners(channel) {
                if read(entry.enabled()) == 0 {
                    continue;
                }
                let made = *made.get_or_insert_with(|| {
                    let name = c_string(channel.name(), CAPACITY).expect("a channel's name").to_bytes_with_nul();
                    let size = Channel::SIZE + padded(name);
                    write_channel(to.take(size).expect("a list fits a buffer"), name)
                });
                let value = Subscription {
                    callback: entry.callback(),
                    clip: entry.clip(),
                    object: read(entry.object()),
                    subscriber: read(entry.subscriber()),
                    domain: read(entry.domain()),
                };
                let listener = value.write(to.take(Listener::SIZE).expect("a list fits a buffer"));
                match tail {
                    Some(tail) => tail.set_next(Some(listener)),
                    None => made.set_first(Some(listener)),
                }
                tail = Some(listener);
            }
            let Some(made) = made else { continue };
            match last {
                Some(last) => last.set_next(Some(made)),
                None => first = Some(made),
            }
            last = Some(made);
        }
    }
    first
}

/// Packs a list with a function that has a manager of its own, as the original does all: out of the buffer and back,
/// every function copied twice and ended twice, in the same order.
///
/// # Safety
/// As for [`compact`].
#[cold]
#[inline(never)]
unsafe fn copy_out_and_back(player: raw::EventChannels) {
    // SAFETY: the caller's; the room outlives both copies.
    unsafe {
        let head = player.subscriptions();
        let list = head.first();
        let mut room = MaybeUninit::uninit();
        let held = copy_enabled(list, &mut Room::whole(raw::ChannelBufferStorage::unwritten(&mut room)));
        discard(list);
        let mut back = Room::whole(player.buffer());
        head.set_first(copy_enabled(held, &mut back));
        discard(held);
        back.publish(player);
    }
}

/// Takes the disabled out, and the channels left without anybody: what stays is written from the buffer's start, in the
/// order of the lists.
///
/// # Safety
/// The player is live, on the thread that ticks them, outside of every dispatch.
pub(super) unsafe fn compact(player: raw::EventChannels) {
    // SAFETY: the caller's.
    unsafe {
        player.clean().write(1);
        match end_if_plain(player.subscriptions().first(), player.buffer().address()) {
            Some(end) => pack(player, end),
            None => copy_out_and_back(player),
        }
    }
}

/// An animation player whose subscriptions are compacted (0x391E10).
pub struct ListenedPlayer<'t>(raw::EventChannels, PhantomData<&'t Thread>);

impl<'t> Handle<'t> for ListenedPlayer<'t> {
    type Raw = raw::EventChannels;
    unsafe fn from_raw(_: &'t Thread, player: Option<raw::EventChannels>) -> Option<Self> {
        Some(Self(player?, PhantomData))
    }
}

impl ListenedPlayer<'_> {
    pub fn compact(&mut self) {
        // SAFETY: a change of target calls it when its own dispatch was the outermost (0x391586).
        unsafe { compact(self.0) };
    }
}

pub fn clear(ctx: &Context<'_>) {
    // SAFETY: who owns the list gives it up at 0x391DB0.
    unsafe { discard(site::lexemes_clear::first(ctx)) };
}

pub fn subscribe(ctx: &Context<'_>) {
    use site::lexemes_subscribe as at;
    // SAFETY: the name, the function and the clip's slot at 0x391C40 are live through the call, the player on the thread
    // that ticks them. A whole record is written before it is linked, and nothing where the room does not suffice.
    unsafe {
        let args = at::arguments(ctx).expect("subscribe arguments");
        let player = at::player(ctx).expect("animation player");
        let value = Subscription {
            callback: args.callback().expect("event function"),
            clip: args.clip().expect("clip slot").resource(),
            object: read(args.object()),
            subscriber: read(args.subscriber()),
            domain: u8::MAX,
        };
        let (head, mut room) = (player.subscriptions(), Room::of(player));
        match find(head, args.name()) {
            Ok(channel) => {
                let Some(place) = room.take(Listener::SIZE) else { return };
                let last = listeners(channel).last().expect("a channel somebody listened on");
                last.set_next(Some(value.write(place)));
            }
            Err(last) => {
                let Some(name) = c_string(args.name(), CAPACITY) else { return };
                let name = name.to_bytes_with_nul();
                let size = Channel::SIZE + padded(name);
                let Some(place) = room.take(size + Listener::SIZE) else { return };
                let channel = write_channel(place, name);
                channel.set_first(Some(value.write(place.at(size))));
                link(head, last, Some(channel));
            }
        }
        room.publish(player);
    }
}

/// Moves a function that has a manager of its own out of its listener, and ends it.
///
/// # Safety
/// The function is live.
#[cold]
#[inline(never)]
unsafe fn end_managed(callback: raw::EventFunctor) {
    let mut room = raw::EventFunctorStorage::zeroed();
    let moved = room.handle();
    // SAFETY: the caller's; the move leaves an empty function behind.
    unsafe {
        raw::engine_listener_move(Some(moved), Some(callback));
        raw::engine_listener_clear(Some(moved));
    }
}

pub fn unsubscribe(ctx: &Context<'_>) {
    use site::lexemes_unsubscribe as at;
    // SAFETY: the name at 0x3921A0 is live through the call, the player on the thread that ticks them. Nothing of the list
    // is used after it is compacted.
    unsafe {
        let args = at::arguments(ctx).expect("unsubscribe arguments");
        let (player, subscriber) = (args.player().expect("animation player"), read(args.subscriber()));
        let Ok(channel) = find(player.subscriptions(), at::name(ctx).expect("channel name").text()) else { return };
        if let Some(entry) = listeners(channel).find(|entry| read(entry.subscriber()) == subscriber) {
            let callback = entry.callback();
            if managed(read(callback.manager())) {
                end_managed(callback);
            } else {
                callback.manager().write(0);
            }
            entry.subscriber().write(0);
            entry.enabled().write(0);
            player.clean().write(0);
        }
        // A known channel is enough, whether or not anybody was found on it (0x3922D8).
        if read(player.depth()) == 0 {
            compact(player);
        }
    }
}
