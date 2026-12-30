//! Completion channels and named marks share an ordered subscription list.
//! A callback can change the list. Consult it again after every call.

use crate::clip::Clip;
use crate::events::Happens;
use crate::order::{Comparison, Identity};
use crate::tree::ObjectId;

#[derive(Clone, Copy)]
pub struct Source<R> {
    pub clip: R,
    pub object: ObjectId,
}

pub struct Filter<R> {
    pub clip: Option<R>,
    pub object: Option<ObjectId>,
    pub kind: Option<u8>,
}

impl<R: Eq> Filter<R> {
    fn accepts(&self, source: &Source<R>, mark: Option<u8>) -> bool {
        self.clip.as_ref().is_none_or(|clip| clip == &source.clip)
            && self.object.is_none_or(|object| object == source.object)
            && mark.is_none_or(|kind| self.kind.is_none_or(|wanted| wanted == kind))
    }
}

/// A subscription remains in the list while callbacks run, even after
/// it disables itself. Only enabled subscriptions have a filter.
pub trait Channels {
    type Resource: Copy + Eq;
    type Channel: Copy;
    type Listener: Copy;

    fn first(&self) -> Option<Self::Channel>;
    fn next(&self, channel: Self::Channel) -> Option<Self::Channel>;
    fn name(&self, channel: Self::Channel) -> &[u8];
    fn listeners(&self, channel: Self::Channel) -> Option<Self::Listener>;
    fn following(&self, listener: Self::Listener) -> Option<Self::Listener>;
    fn enabled(&self, listener: Self::Listener) -> Option<Filter<Self::Resource>>;
}

/// A change of target can interrupt a node before its scheduled end.
/// An override or a different weight driver alone does not interrupt it.
pub fn interrupted<N: Identity>(node: N, mut target: impl Iterator<Item = N>, rank: impl Fn(ObjectId) -> u32) -> bool {
    let identity = Comparison { include_drivers: false, include_overrides: false };
    !target.any(|other| identity.compare(other, node, &rank).is_eq())
}

pub fn wants_end<C: Channels>(channels: &C, source: Source<C::Resource>) -> bool {
    let mut list = channels.first();
    while let Some(channel) = list {
        if channels.name(channel).first() == Some(&3) {
            let mut cursor = channels.listeners(channel);
            while let Some(listener) = cursor {
                if channels.enabled(listener).is_some_and(|filter| filter.accepts(&source, None)) {
                    return true;
                }
                cursor = channels.following(listener);
            }
        }
        list = channels.next(channel);
    }
    false
}

pub struct Notice<R> {
    pub source: Source<R>,
    pub what: Happens,
    pub lists: u8,
    pub clip_seconds: f32,
}

/// The flags are independent. Interrupt is reported to the player after
/// all callbacks. A veto only suppresses marks of this particular event.
#[derive(Clone, Copy)]
pub struct Reply {
    pub allow_marks: bool,
    pub interrupt: bool,
}

impl Reply {
    const CONTINUE: Self = Self { allow_marks: true, interrupt: false };
}

pub trait Dispatch: Channels {
    type Pin: AsRef<[u8]>;

    fn pin(&self) -> Self::Pin;
    fn invoke(&mut self, channel: Self::Channel, listener: Self::Listener, domain: Option<u8>) -> Reply;
}

fn deliver<D: Dispatch>(
    bus: &mut D,
    channel: D::Channel,
    source: Source<D::Resource>,
    mark: Option<u8>,
    result: &mut Reply,
) {
    let mut cursor = bus.listeners(channel);
    while let Some(listener) = cursor {
        if bus.enabled(listener).is_some_and(|filter| filter.accepts(&source, mark)) {
            let reply = bus.invoke(channel, listener, mark);
            result.allow_marks &= reply.allow_marks;
            result.interrupt |= reply.interrupt;
        }
        cursor = bus.following(listener);
    }
}

fn completed(name: &[u8], what: Happens) -> bool {
    match name.first() {
        Some(1) => what.has(Happens::CLIP_ENDS | Happens::CLIP_ENDS_BACKWARDS),
        Some(2) => what.has(Happens::INTERVAL_ENDS),
        Some(3) => what.has(Happens::LEXEME_ENDS),
        _ => false,
    }
}

/// Dispatch one notice (0x3A0FE0). Return whether the player should
/// interrupt, independent of later notices at the same time.
pub fn dispatch<D: Dispatch>(bus: &mut D, event: Notice<D::Resource>) -> bool {
    let mut reply = Reply::CONTINUE;
    if event.what.has(Happens::HEARD.without(Happens::MARK)) {
        let mut list = bus.first();
        while let Some(channel) = list {
            if completed(bus.name(channel), event.what) {
                deliver(bus, channel, event.source, None, &mut reply);
            }
            list = bus.next(channel);
        }
    }
    if reply.allow_marks && event.what.has(Happens::MARK) {
        let pin = bus.pin();
        let mut list = bus.first();
        while let Some(channel) = list {
            let domain = Clip::new(pin.as_ref()).domain(bus.name(channel), event.lists, event.clip_seconds);
            if let Some(kind) = domain {
                deliver(bus, channel, event.source, Some(kind), &mut reply);
            }
            list = bus.next(channel);
        }
    }
    reply.interrupt
}
