//! Signed yaw still needed to evaluate a world pose or a bullet crossing
//! in the preceding 50 ms simulation step.
use crate::reader::Reader;

pub const TURN_MS: u32 = 175;
pub const HISTORY_MS: u32 = TURN_MS + 50;
const _: () = assert!(HISTORY_MS <= u8::MAX as u32);
pub const MAX_BYTES: usize = 8 + HISTORY_MS as usize * SAMPLE_BYTES;
const TAG: u8 = 0x54;
const SAMPLE_BYTES: usize = 5;

/// Optional record immediately before the carry snapshot. Historical states
/// begin there with carry version 2. In reverse the native respawn flag is
/// 0/255, distinct from the footer. Only occupied milliseconds are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnRecord<'a> {
    time: u32,
    samples: &'a [u8],
}

impl<'a> TurnRecord<'a> {
    pub fn samples(self) -> impl Iterator<Item = (u32, f32)> + 'a {
        self.samples.as_chunks::<SAMPLE_BYTES>().0.iter().map(move |&[age, a, b, c, d]| {
            (self.time.wrapping_sub(u32::from(age)), f32::from_le_bytes([a, b, c, d]))
        })
    }

    pub const MAX_BYTES: usize = MAX_BYTES;

    /// A valid prefix and its length. Samples are oldest first so evaluation
    /// order is identical before and after restoring the state.
    pub fn prefix(bytes: &'a [u8]) -> Option<(Self, usize)> {
        let mut r = Reader::new(bytes, 0);
        if r.u8().ok()? != TAG { return None }
        let count = r.u8().ok()?;
        if !(1..=HISTORY_MS as u8).contains(&count) { return None }
        let time = r.u32().ok()?;
        let samples = r.take(usize::from(count) * SAMPLE_BYTES).ok()?;
        let record = Self { time, samples };
        let mut previous_age = HISTORY_MS;
        for (at, delta) in record.samples() {
            let age = time.wrapping_sub(at);
            // Inspect the bits so a machine flushing denormals accepts
            // exactly the same bytes. Half input has no f32 subnormals.
            let magnitude = delta.to_bits() & 0x7fff_ffff;
            if age >= previous_age || !(0x3380_0000..0x7f80_0000).contains(&magnitude) { return None }
            previous_age = age;
        }
        (r.array::<2>().ok()? == [count, TAG]).then_some((record, r.at()))
    }

    /// The motion reader walks the native tail backwards without the kit.
    pub fn strip_end(bytes: &'a [u8]) -> Option<&'a [u8]> {
        if bytes.last() != Some(&TAG) { return Some(bytes) }
        let [count, _] = *bytes.last_chunk::<2>()?;
        let len = Self::size(count);
        let (native, suffix) = bytes.split_at_checked(bytes.len().checked_sub(len)?)?;
        (Self::prefix(suffix)?.1 == len).then_some(native)
    }

    pub fn present(bytes: &[u8]) -> bool { bytes.first() == Some(&TAG) }

    fn size(count: u8) -> usize {
        usize::from(count).saturating_mul(SAMPLE_BYTES).saturating_add(8)
    }

    /// Writes only samples within the window, in application order.
    pub fn encode(time: u32, samples: impl Iterator<Item = (u32, f32)>, out: &mut [u8; MAX_BYTES]) -> &[u8] {
        let Some((header, room)) = out.split_first_chunk_mut::<6>() else { return &[] };
        let recent = samples.filter_map(|(when, delta)| {
            let age = time.wrapping_sub(when);
            (age < HISTORY_MS && delta != 0.0).then_some((age as u8, delta))
        });
        let mut count = 0u8;
        for (entry, (age, delta)) in room.as_chunks_mut::<SAMPLE_BYTES>().0.iter_mut().zip(recent) {
            let [a, b, c, d] = delta.to_le_bytes();
            *entry = [age, a, b, c, d];
            count = count.saturating_add(1);
        }
        if count == 0 { return &[] }
        let [a, b, c, d] = time.to_le_bytes();
        *header = [TAG, count, a, b, c, d];
        let Some(written) = out.get_mut(..Self::size(count)) else { return &[] };
        if let Some(footer) = written.last_chunk_mut::<2>() { *footer = [count, TAG]; }
        written
    }
}
