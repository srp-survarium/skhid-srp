//! Signed yaw still needed to evaluate a world pose or a bullet crossing
//! in the preceding 50 ms simulation step.
use crate::reader::Reader;

pub const TURN_MS: u32 = 175;
pub const HISTORY_MS: u32 = TURN_MS + 50;
const _: () = assert!(HISTORY_MS <= u8::MAX as u32);
const FOOT_TAG: u8 = 0x55;
const PIVOT_TAG: u8 = 0x56;
const FOOT_BYTES: usize = 34;
pub const MAX_FOOT_YAW: f32 = 33.0 * core::f32::consts::TAU;

fn foot_bytes(tag: u8) -> usize {
    match tag {
        FOOT_TAG => 18,
        PIVOT_TAG => FOOT_BYTES,
        _ => 0,
    }
}
/// The latest a settling stance can still differ from the stock stance.
pub const FOOT_MS: u32 = 1000;
pub const MAX_BYTES: usize = 8 + HISTORY_MS as usize * SAMPLE_BYTES + FOOT_BYTES;

/// Starting yaw relative to native facing, and normalized boot lift at the
/// last input preceding the saved history. Order is left, then right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootStart {
    pub yaw: [f32; 2],
    pub lift: [f32; 2],
    /// For each boot, the cosine/sine coefficients of the horizontal
    /// displacement of the stance midpoint from its rigid circular arc.
    pub offset: [[f32; 2]; 2],
}

const TAG: u8 = 0x54;
const SAMPLE_BYTES: usize = 5;

/// Optional record immediately before the carry snapshot. Historical states
/// begin there with carry version 2. In reverse the native respawn flag is
/// 0/255, distinct from the footer. Only occupied milliseconds are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnRecord<'a> {
    time: u32,
    samples: &'a [u8],
    feet: Option<&'a [u8]>,
}

impl<'a> TurnRecord<'a> {
    /// The time its samples' and its feet's ages count back from.
    pub fn time(self) -> u32 {
        self.time
    }

    pub fn samples(self) -> impl Iterator<Item = (u32, f32)> + 'a {
        self.samples
            .as_chunks::<SAMPLE_BYTES>()
            .0
            .iter()
            .map(move |&[age, a, b, c, d]| {
                (
                    self.time.wrapping_sub(u32::from(age)),
                    f32::from_le_bytes([a, b, c, d]),
                )
            })
    }

    pub fn feet(self) -> Option<(u32, FootStart)> {
        let bytes = self.feet?;
        let (age, channels) = bytes.split_first_chunk::<2>()?;
        let mut reader = Reader::new(channels, 0);
        let mut pair = || {
            Some([
                f32::from_bits(reader.f32_bits().ok()?),
                f32::from_bits(reader.f32_bits().ok()?),
            ])
        };
        let start = FootStart {
            yaw: pair()?,
            lift: pair()?,
            offset: if bytes.len() == FOOT_BYTES {
                [pair()?, pair()?]
            } else {
                [[0.0; 2]; 2]
            },
        };
        Some((
            self.time.wrapping_sub(u32::from(u16::from_le_bytes(*age))),
            start,
        ))
    }

    pub const MAX_BYTES: usize = MAX_BYTES;

    /// A valid prefix and its length. Samples are oldest first so evaluation
    /// order is identical before and after restoring the state.
    pub fn prefix(bytes: &'a [u8]) -> Option<(Self, usize)> {
        let mut r = Reader::new(bytes, 0);
        let tag = r.u8().ok()?;
        if !matches!(tag, TAG | FOOT_TAG | PIVOT_TAG) {
            return None;
        }
        let count = r.u8().ok()?;
        if count > HISTORY_MS as u8 || (count == 0 && tag == TAG) {
            return None;
        }
        let time = r.u32().ok()?;
        let samples = r.take(usize::from(count) * SAMPLE_BYTES).ok()?;
        let feet = if tag == TAG {
            None
        } else {
            Some(r.take(foot_bytes(tag)).ok()?)
        };
        let record = Self {
            time,
            samples,
            feet,
        };
        let mut previous_age = HISTORY_MS;
        for (at, delta) in record.samples() {
            let age = time.wrapping_sub(at);
            // Inspect the bits so a machine flushing denormals accepts
            // exactly the same bytes. Half input has no f32 subnormals.
            let magnitude = delta.to_bits() & 0x7fff_ffff;
            if age >= previous_age || !(0x3380_0000..0x7f80_0000).contains(&magnitude) {
                return None;
            }
            previous_age = age;
        }
        if let Some((at, start)) = record.feet() {
            let age = time.wrapping_sub(at);
            let oldest = record
                .samples()
                .next()
                .map_or(0, |(t, _)| time.wrapping_sub(t));
            if age < oldest
                || age.saturating_sub(oldest) >= FOOT_MS
                || start
                    .yaw
                    .iter()
                    .any(|a| !(-MAX_FOOT_YAW..=MAX_FOOT_YAW).contains(a))
                || start.lift.iter().any(|h| !(0.0..=1.0).contains(h))
                || start
                    .offset
                    .iter()
                    .flatten()
                    .any(|c| !(-1.001..=1.001).contains(c))
            {
                return None;
            }
        }
        (r.array::<2>().ok()? == [count, tag]).then_some((record, r.at()))
    }

    /// The motion reader walks the native tail backwards without the kit.
    pub fn strip_end(bytes: &'a [u8]) -> Option<&'a [u8]> {
        if !matches!(bytes.last(), Some(&TAG | &FOOT_TAG | &PIVOT_TAG)) {
            return Some(bytes);
        }
        let [count, tag] = *bytes.last_chunk::<2>()?;
        let len = Self::size(count).saturating_add(foot_bytes(tag));
        let (native, suffix) = bytes.split_at_checked(bytes.len().checked_sub(len)?)?;
        (Self::prefix(suffix)?.1 == len).then_some(native)
    }

    pub fn present(bytes: &[u8]) -> bool {
        matches!(bytes.first(), Some(&TAG | &FOOT_TAG | &PIVOT_TAG))
    }

    fn size(count: u8) -> usize {
        usize::from(count)
            .saturating_mul(SAMPLE_BYTES)
            .saturating_add(8)
    }

    /// Writes only samples within the window, in application order.
    pub fn encode(
        time: u32,
        samples: impl Iterator<Item = (u32, f32)>,
        out: &mut [u8; MAX_BYTES],
    ) -> &[u8] {
        Self::encode_with_feet(time, samples, None, out)
    }

    pub fn encode_with_feet(
        time: u32,
        samples: impl Iterator<Item = (u32, f32)>,
        feet: Option<(u32, FootStart)>,
        out: &mut [u8; MAX_BYTES],
    ) -> &[u8] {
        let Some((header, room)) = out.split_first_chunk_mut::<6>() else {
            return &[];
        };
        let recent = samples.filter_map(|(when, delta)| {
            let age = time.wrapping_sub(when);
            (age < HISTORY_MS && delta != 0.0).then_some((age as u8, delta))
        });
        let mut count = 0u8;
        for (entry, (age, delta)) in room
            .as_chunks_mut::<SAMPLE_BYTES>()
            .0
            .iter_mut()
            .take(HISTORY_MS as usize)
            .zip(recent)
        {
            let [a, b, c, d] = delta.to_le_bytes();
            *entry = [age, a, b, c, d];
            count = count.saturating_add(1);
        }
        let tag = match feet {
            None => TAG,
            Some((_, start)) if start.offset == [[0.0; 2]; 2] => FOOT_TAG,
            Some(_) => PIVOT_TAG,
        };
        if count == 0 && feet.is_none() {
            return &[];
        }
        let [a, b, c, d] = time.to_le_bytes();
        *header = [tag, count, a, b, c, d];
        let size = Self::size(count).saturating_add(foot_bytes(tag));
        if let Some((at, start)) = feet {
            let at_sample_end = Self::size(count).saturating_sub(2);
            let Some((age_bytes, rest)) = out
                .get_mut(at_sample_end..)
                .and_then(<[u8]>::split_first_chunk_mut::<2>)
            else {
                return &[];
            };
            let Ok(age) = u16::try_from(time.wrapping_sub(at)) else {
                return &[];
            };
            *age_bytes = age.to_le_bytes();
            let Some(channels) = rest.get_mut(..foot_bytes(tag).saturating_sub(2)) else {
                return &[];
            };
            for (dst, f) in channels.as_chunks_mut::<4>().0.iter_mut().zip(
                start
                    .yaw
                    .into_iter()
                    .chain(start.lift)
                    .chain(start.offset.into_iter().flatten()),
            ) {
                *dst = f.to_le_bytes();
            }
        }
        let Some(written) = out.get_mut(..size) else {
            return &[];
        };
        if let Some(footer) = written.last_chunk_mut::<2>() {
            *footer = [count, tag];
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foot_seed_and_recent_yaw_have_independent_lifetimes() {
        let start = FootStart {
            yaw: [-1.6, 0.2],
            lift: [0.7, 0.0],
            offset: [[0.1, -0.2], [0.2, 0.3]],
        };
        let mut bytes = [0; MAX_BYTES];
        let now = 42_u32;
        let age = 400;
        let at = now.wrapping_sub(age);
        let encoded =
            TurnRecord::encode_with_feet(now, core::iter::empty(), Some((at, start)), &mut bytes);
        let (r, size) = TurnRecord::prefix(encoded).unwrap();
        assert_eq!(size, 42);
        assert!(r.samples().next().is_none());
        assert_eq!(r.feet(), Some((at, start)));
        for len in 0..size {
            assert!(TurnRecord::prefix(&encoded[..len]).is_none());
        }
        for (offset, channel) in [
            (0, f32::NAN),
            (1, f32::INFINITY),
            (2, -0.01),
            (3, 1.01),
            (4, f32::NAN),
            (7, 1.1),
        ] {
            let mut bad = bytes;
            bad[8 + 4 * offset..12 + 4 * offset].copy_from_slice(&channel.to_le_bytes());
            assert!(TurnRecord::prefix(&bad[..size]).is_none());
        }
        let mut stale = bytes;
        stale[6..8].copy_from_slice(&(FOOT_MS as u16).to_le_bytes());
        assert!(TurnRecord::prefix(&stale[..size]).is_none());
    }
}
