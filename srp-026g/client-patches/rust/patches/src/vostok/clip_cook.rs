//! The resource thread's fixed-up spline clip and the space it is cooking into.
//! No allocator or shared scratch storage on either pass.

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use animation::cook::{self, Curve, Header, List, ListHeader, Track};

use super::config::ConfigValue;
use super::context::{Context, Reg};
use super::world::read;
use crate::raw::{self, site};

struct Source<'a> {
    clip: raw::SplineClip,
    slots: raw::SplineSlot,
    bones: u16,
    lists: u8,
    lifetime: PhantomData<&'a ()>,
}

impl<'a> Source<'a> {
    /// # Safety
    /// The caller holds a fixed-up resource on the cook thread for the entire call.
    unsafe fn of(clip: raw::SplineClip, _: &'a Context<'_>) -> Self {
        // SAFETY: fields of that resource. The table begins immediately after the clip header.
        unsafe {
            Self {
                clip,
                slots: clip.curves(),
                bones: read(clip.bones()),
                lists: read(clip.lists()),
                lifetime: PhantomData,
            }
        }
    }

    fn channels(&self) -> usize {
        usize::from(self.bones) * cook::CHANNELS
    }

    fn curves(&self) -> impl Iterator<Item = Curve<'_>> {
        (0..self.channels()).map(|i| {
            // SAFETY: each bone has nine slots, fixed up to point to a complete track on load.
            let track = unsafe { self.slots.at(i).curve() }.expect("a spline track");
            // SAFETY: the count is followed by that many aligned frame/value pairs, read only during the cook.
            let points =
                unsafe { core::slice::from_raw_parts(track.first().cast::<[f32; 2]>(), read(track.count()) as usize) };
            Curve::new(points).expect("a spline track has at least one knot")
        })
    }

    fn marks(&self) -> impl Iterator<Item = (raw::SplineSlot, u16)> + '_ {
        (0..usize::from(self.lists)).map(|i| {
            // SAFETY: after the curves, each list occupies two slots and holds its count at +8.
            unsafe {
                let slot = self.slots.at(self.channels() + i * 2);
                (slot, read(slot.at(1).marks()))
            }
        })
    }

    fn events(&self) -> impl Iterator<Item = List<'_>> {
        self.marks().map(|(slot, count)| {
            // SAFETY: both words belong to this list and its loader fixed up the body pointer.
            let (start, domains, kind) = unsafe {
                let info = slot.at(1);
                (slot.data(), usize::from(read(info.domains())), read(info.kind()))
            };
            let n = usize::from(count);
            assert!(!start.is_null() && domains >= n, "a kind for every mark");
            // SAFETY: n frames and at least n kinds, followed by a NUL-terminated name.
            let body = unsafe { core::slice::from_raw_parts(start, 5 * n) };
            // SAFETY: the name follows all the kinds, including any extra ones.
            let label = unsafe { start.add(4 * n + domains) };
            // SAFETY: this reads at most 31 bytes, stopping at the first zero.
            let name = match unsafe { super::ui::c_string(label, 31) } {
                Some(short) => short.to_bytes(),
                // SAFETY: no zero among the 31 bytes just scanned.
                None => unsafe { core::slice::from_raw_parts(label, 31) },
            };
            List::new(body, name, kind).expect("a packed event list")
        })
    }

    /// The source keeps its config for this entire cook. No temporary copy
    /// of its reference or of the table is needed (0x3B4F7D..0x3B4FB4).
    fn tracks(&self, out: &mut [MaybeUninit<Track>]) {
        // SAFETY: the cook has loaded the clip and its names before the call.
        let root = unsafe { self.clip.names().and_then(|names| names.root()) }.expect("bone name config");
        // SAFETY: the root and all its children stay live and immutable while the source is held.
        let names = unsafe { ConfigValue::read(root) }
            .and_then(ConfigValue::table)
            .and_then(|table| table.required(c"bones_names"))
            .and_then(ConfigValue::entries)
            .expect("an array of bone names");
        assert_eq!(names.len(), out.len(), "one name per bone");
        let mut entries = names.iter();
        for (i, dst) in out.iter_mut().enumerate() {
            let name = entries.next().and_then(|v| v.and_then(ConfigValue::text).ok()).expect("a bone name");
            dst.write(Track::new(i, name.to_bytes(), |bytes| !super::crc32::update(!0, bytes)));
        }
        // SAFETY: the loop above initialized every track. This slice is exclusively ours.
        let tracks = unsafe { out.assume_init_mut() };
        Track::sort(tracks);
    }

    /// # Safety
    /// The output was allocated from measure for this source, exclusively for this call.
    unsafe fn write(&self, clip: raw::CookedClip) {
        // SAFETY: the seven-word header is followed by one 72-byte track per bone.
        let first = unsafe { clip.tracks().cast::<MaybeUninit<Track>>() };
        // SAFETY: these slots are uninitialized, aligned and disjoint from all the inputs.
        let tracks = unsafe { core::slice::from_raw_parts_mut(first, usize::from(self.bones)) };
        self.tracks(tracks);
        let table = size_of_val(tracks);
        // SAFETY: the second table and all the curves were counted in measure.
        let mut header = unsafe { first.cast::<u8>().add(table) };
        // SAFETY: each track has nine eight-byte channel headers.
        let mut data = unsafe { header.add(table) };
        for curve in self.curves() {
            let bytes = data as usize - header as usize;
            // SAFETY: the channel table has one aligned pair of words per curve.
            unsafe { header.cast::<[u32; 2]>().write([curve.knots() as u32, bytes as u32]) };
            // SAFETY: measure counted these same words, disjoint from the header and the source.
            let out = unsafe { core::slice::from_raw_parts_mut(data.cast::<MaybeUninit<f32>>(), curve.words()) };
            curve.write(out);
            // SAFETY: the next header and data cursor are at most one past their respective areas.
            unsafe {
                header = header.add(cook::CHANNEL_BYTES);
                data = data.add(size_of_val(out));
            }
        }
        // SAFETY: one header for each list, followed by the packed data.
        let mut list = data.cast::<ListHeader>();
        let offset = data as usize - clip.address() as usize;
        // SAFETY: measure included all list headers, even for empty lists.
        let mut kinds = unsafe { list.add(usize::from(self.lists)).cast::<MaybeUninit<u8>>() };
        for events in self.events() {
            // SAFETY: exact run of five bytes per mark counted by measure, unaligned.
            let out = unsafe { core::slice::from_raw_parts_mut(kinds, events.bytes()) };
            let made = events.write(kinds as usize - list as usize, out);
            // SAFETY: this header and the next two cursor positions are within the allocation or at its end.
            unsafe {
                list.write(made);
                list = list.add(1);
                kinds = kinds.add(out.len());
            }
        }
        // SAFETY: the source is still held and the seven-word header is distinct from every table just written.
        unsafe {
            let made = Header::new(self.bones, read(self.clip.kind()), self.lists, offset);
            clip.header().cast::<Header>().write(made);
        }
    }
}

/// 0x3B50D0, before the resource manager allocates the result.
pub fn measure(ctx: &mut Context<'_>) {
    // SAFETY: this entry receives the cook's still-live input as its only argument.
    let raw = unsafe { site::clip_size_count::arguments(ctx).and_then(|args| args.source()) }.expect("a spline clip");
    // SAFETY: the cook holds this clip until after packing.
    let source = unsafe { Source::of(raw, ctx) };
    let bytes =
        cook::size(source.curves(), source.marks().map(|(_, n)| n)).expect("a clip fits the resource manager's size");
    ctx.set_reg(Reg::Eax, bytes);
}

/// 0x3B4F40, the only call is the resource cook at 0x3AAD55.
pub fn pack(ctx: &mut Context<'_>) {
    // SAFETY: the caller holds the input and pins the destination for this entire call.
    let raw = unsafe { site::clip_cook_pack::arguments(ctx).and_then(|args| args.source()) }.expect("a spline clip");
    // SAFETY: ESI is the result, exclusively held by this cook. Its size came from measure.
    let clip = unsafe { site::clip_cook_pack::clip(ctx) }.expect("the clip allocation");
    // SAFETY: both are live and refer to distinct allocations for this same resource.
    unsafe { Source::of(raw, ctx).write(clip) };
    ctx.set_reg(Reg::Eax, clip.address());
}
