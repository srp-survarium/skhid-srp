//! The animation player's subscriptions live in a fixed buffer. The outer
//! dispatch owns the buffer until all nested notifications have returned.

use alloc::vec::Vec;
use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};

use animation::clip::Marks;
use animation::events::Happens;
use animation::lexeme::Lexeme;
use animation::listen::{self, Channels, Dispatch, Filter, Notice, Reply, Source};
use animation::order::Identity;
use animation::speed;
use animation::tree::{Moment, ObjectId, Said, Tree as _};
use engine_math::GameTime;

use super::{Context, Heard, Node, PinnedClip, Rank, Reg, Tree, raw, read, site};

/// Read the head again for every pass. Only the player can change it.
struct Subscriptions<'t, E> {
    head: raw::ChannelHead,
    event: E,
    owner: PhantomData<&'t ()>,
}

impl<E> Channels for Subscriptions<'_, E> {
    type Resource = raw::ManagedResource;
    type Channel = raw::SubscribedChannel;
    type Listener = raw::AnimationListener;

    fn first(&self) -> Option<Self::Channel> {
        // SAFETY: the player holds its channel list throughout dispatch.
        unsafe { self.head.first() }
    }

    fn next(&self, channel: Self::Channel) -> Option<Self::Channel> {
        // SAFETY: the channel stays in the player's buffer until compaction.
        unsafe { channel.next() }
    }

    fn name(&self, channel: Self::Channel) -> &[u8] {
        // SAFETY: registered names are immutable, NUL-terminated strings
        // owned by the subscription or by its subscriber until removal.
        unsafe { super::super::ui::c_string(channel.name(), raw::ChannelBuffer::SIZE) }
            .expect("name in the player subscription buffer")
            .to_bytes()
    }

    fn listeners(&self, channel: Self::Channel) -> Option<Self::Listener> {
        // SAFETY: the channel is in the player's live list.
        unsafe { channel.first() }
    }

    fn following(&self, listener: Self::Listener) -> Option<Self::Listener> {
        // SAFETY: even disabled entries stay alive until outermost return.
        unsafe { listener.next() }
    }

    fn enabled(&self, listener: Self::Listener) -> Option<Filter<Self::Resource>> {
        // SAFETY: these subscription fields are initialized for enabled
        // listeners. Disabled entries can already have released their clip.
        unsafe {
            if read(listener.enabled()) == 0 {
                return None;
            }
            let object = read(listener.object());
            let kind = read(listener.domain());
            Some(Filter {
                clip: listener.clip(),
                object: (object != 0).then_some(ObjectId(object)),
                kind: (kind != Marks::NONE).then_some(kind),
            })
        }
    }
}

struct Delivery {
    heard: raw::HeardEvent,
    now: GameTime,
    actual: *mut u8,
}

impl Delivery {
    fn notice(&self) -> Notice<raw::ManagedResource> {
        let event = self.heard;
        // SAFETY: live event and its own clip reference, held through dispatch.
        unsafe {
            Notice {
                source: Source {
                    clip: event.clip().expect("notification clip"),
                    object: ObjectId(read(event.object())),
                },
                what: Happens(read(event.what())),
                lists: read(event.lists()),
                clip_seconds: read(event.clip_seconds()),
            }
        }
    }
}

/// 0x39EBD0 takes an extra clip reference for each callback. Even a
/// callback which unloads an object can safely finish reading its event.
struct Parameters(raw::AnimationCallbackParamsStorage);

impl Parameters {
    fn new(delivery: &Delivery, channel: raw::SubscribedChannel, domain: Option<u8>) -> Self {
        let event = delivery.heard;
        let mut block = Self(raw::AnimationCallbackParamsStorage::zeroed());
        let params = block.0.handle();
        // SAFETY: the event and the channel are live. All fields are
        // copied into our own storage before the callback can run.
        unsafe {
            let clip = event.clip().expect("notification clip");
            AtomicU32::from_ptr(clip.references()).fetch_add(1, Ordering::AcqRel);
            params.clip().write(clip.address());
            params.object().write(read(event.object()));
            params.clip_id().write(read(event.clip_id()));
            params.set_channel(channel.name());
            params.time().write(delivery.now.0);
            params.clip_seconds().write(read(event.clip_seconds()));
            params.speed().write(read(event.speed()));
            params.seconds().write(read(event.seconds()));
            params.domain().write(domain.unwrap_or(Marks::NONE));
            params.interval().write(read(event.interval()));
            params.of_user().write(read(event.of_user()));
            params.again().write(1);
            params.stop().write(0);
        }
        block
    }
}

impl Drop for Parameters {
    fn drop(&mut self) {
        // SAFETY: release exactly the reference in our local parameter block.
        unsafe { raw::engine_managed_release(self.0.handle().clip().cast()) };
    }
}

impl Dispatch for Subscriptions<'_, Delivery> {
    type Pin = PinnedClip;

    fn pin(&self) -> Self::Pin {
        // SAFETY: this event has a clip reference for the entire call.
        unsafe { PinnedClip::from_clip(self.event.heard.clip().expect("notification clip")) }
    }

    fn invoke(&mut self, channel: Self::Channel, listener: Self::Listener, domain: Option<u8>) -> Reply {
        let mut storage = Parameters::new(&self.event, channel, domain);
        let params = storage.0.handle();
        // SAFETY: this listener is enabled and owns a bound animation
        // function. Its manager expects a pointer to a live parameter block.
        let result = unsafe { raw::engine_animation_invoke(Some(listener.callback()), Some(params)) };
        // SAFETY: compaction is deferred. Check the current flag in case
        // the callback unsubscribed itself or recursively dispatched.
        unsafe {
            let enabled = result == 0 && read(listener.enabled()) != 0;
            listener.enabled().write(u8::from(enabled));
            let actual = self.event.actual;
            actual.write(u8::from(enabled && read(actual) != 0));
            Reply { allow_marks: read(params.again()) != 0, interrupt: read(params.stop()) != 0 }
        }
    }
}

pub(super) struct Listeners<'t> {
    head: raw::ChannelHead,
    actual: *mut u8,
    owner: PhantomData<&'t ()>,
}

impl<'t> Listeners<'t> {
    /// # Safety
    /// The caller holds the channel head, flag and subscription buffer
    /// on the player's thread until this hook returns.
    pub(super) unsafe fn new(_: &'t Context<'_>, head: raw::ChannelHead, actual: *mut u8) -> Self {
        Self { head, actual, owner: PhantomData }
    }

    fn dispatch(&self, heard: raw::HeardEvent, now: GameTime) -> bool {
        let event = Delivery { heard, now, actual: self.actual };
        let notice = event.notice();
        let mut subscriptions = Subscriptions { head: self.head, event, owner: PhantomData };
        listen::dispatch(&mut subscriptions, notice)
    }

    pub(super) fn tell(&self, mut moment: Moment<Heard>) -> bool {
        let mut stopped = false;
        for heard in &mut moment.heard {
            stopped |= self.dispatch(heard.0.handle(), moment.time);
        }
        stopped
    }
}

/// Linked list from a change of target. The caller releases its references.
pub fn tell(ctx: &mut Context<'_>) {
    use site::lexemes_tell as at;
    // SAFETY: 0x391561 holds the list and defers channel compaction.
    let (listeners, mut cursor, now) = unsafe {
        let args = at::arguments(ctx).expect("dispatch arguments");
        let listeners = Listeners::new(ctx, args.channels().expect("channel head"), args.actual());
        (listeners, at::first(ctx), GameTime(read(args.time())))
    };
    let mut stopped = false;
    while let Some(heard) = cursor {
        stopped |= listeners.dispatch(heard, now);
        // SAFETY: list storage belongs to the calling dispatch.
        cursor = unsafe { heard.next() };
    }
    ctx.set_reg(Reg::Eax, u32::from(stopped));
}

/// The lexemes of an old tree that a new target ends before their time, and what there is to hear of each. The new tree
/// need only have initialized metadata.
fn ended<'a, 't>(
    old: &'a Tree<'t>,
    new: &'a Tree<'t>,
    now: GameTime,
    rank: &'a Rank<'_>,
    first: Option<raw::SubscribedChannel>,
) -> impl Iterator<Item = (Node<'t>, Said)> + use<'a, 't> {
    let mut head = raw::ChannelHeadStorage::zeroed();
    old.lexemes().filter_map(move |node| {
        if !listen::interrupted(node, new.lexemes(), |id| rank.get(id)) {
            return None;
        }
        let record = node.record();
        // SAFETY: the head is ours. This node is still playing and holds its current interval.
        let (clip, channels) = unsafe {
            head.handle().set_first(first);
            let channels = Subscriptions { head: head.handle(), event: (), owner: PhantomData };
            (node.raw_interval(record.interval).clip().expect("a playing clip"), channels)
        };
        if !listen::wants_end(&channels, Source { clip, object: node.object() }) {
            return None;
        }
        // SAFETY: 0x3A192D uses the cached next event's seconds including
        // the end marker of an inactive iterator.
        let seconds = unsafe { read(node.state().next_event().seconds()) };
        let end = Said {
            what: Happens::LEXEME_ENDS,
            interval: record.interval,
            seconds: Some(seconds),
            clip_seconds: record.clip_seconds,
            speed: speed::of(node, now),
            lists: 0,
        };
        Some((node, end))
    })
}

/// What there is to hear when a player goes over from one tree to another.
///
/// # Safety
/// The channels are the player's, on its thread, and stay where they are meanwhile.
pub(super) unsafe fn interrupted(
    old: &Tree<'_>,
    new: &Tree<'_>,
    now: GameTime,
    rank: &Rank<'_>,
    first: Option<raw::SubscribedChannel>,
) -> Vec<Heard> {
    ended(old, new, now, rank, first).map(|(node, end)| old.hear(node, end)).collect()
}

/// Fill the caller's interruption list without allocating. No callback runs during this walk.
pub fn ends(ctx: &mut Context<'_>) {
    use site::lexemes_ends as at;
    // SAFETY: 0x3914DA holds both trees and provides a buffer large enough
    // for one notification for each node of the old tree.
    let (old, new, now, rank, first, channels) = unsafe {
        let args = at::arguments(ctx).expect("target arguments");
        (
            Tree::of(ctx, at::tree(ctx).expect("old tree")),
            Tree::of(ctx, args.target().expect("replacement tree")),
            GameTime(read(args.time())),
            Rank::of(args.order()),
            args.buffer(),
            args.channels(),
        )
    };
    let mut previous: Option<raw::HeardEvent> = None;
    let mut count = 0;
    for (node, end) in ended(&old, &new, now, &rank, channels) {
        // SAFETY: at most one entry per old node, written once. The
        // caller releases these references after dispatch at 0x391595.
        unsafe {
            let event = first.expect("interruption buffer").at(count);
            node.write_heard(event, end);
            if let Some(last) = previous {
                last.set_next(Some(event));
            }
            previous = Some(event);
        }
        count += 1;
    }
    let result = if count == 0 { 0 } else { first.expect("interruption buffer").address() };
    ctx.set_reg(Reg::Eax, result);
}
