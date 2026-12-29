//! Transfer contiguous runs of changed blocks. Both peers retain exactly
//! the last complete frame. A resize is always a new baseline. A broken
//! pipe must never publish a partially updated image.
#![forbid(unsafe_code)]

use super::packet::{BAD, read_word};
use crate::{
    Error, Frame, Result, Viewport,
    render::{Region, verify},
};
use std::io::{Read, Write};

const BLOCK: usize = 512;

fn matching(previous: Option<&Frame>, size: (u32, u32)) -> Option<&Frame> {
    previous.filter(|old| old.dimensions() == size)
}

// The pipe is block aligned across rows, even at odd screen widths.
// Compare a straddling block once and keep adjacent changes in one run.
fn changes(frame: &Frame, old: &Frame) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let Some(area) = frame.ui.changes_since(&old.ui.identity()) else {
        return runs;
    };
    let data = frame.rgba();
    let prior = old.rgba();
    let pitch = frame.dimensions().0 as usize * 4;
    let mut cursor = 0;
    for y in area.top..area.bottom {
        let first = ((y * pitch + area.left * 4) / BLOCK).max(cursor);
        cursor = (y * pitch + area.right * 4).div_ceil(BLOCK);
        for i in first..cursor {
            let start = i * BLOCK;
            let end = (start + BLOCK).min(data.len());
            if data[start..end] == prior[start..end] {
                continue;
            }
            if let Some((_, last)) = runs.last_mut()
                && *last == start
            {
                *last = end;
            } else {
                runs.push((start, end));
            }
        }
    }
    // Cross-check the omitted bytes against the worker's complete
    // surface. A missed change falls back to one full transfer.
    if verify() {
        let mut cursor = 0;
        let matches = runs.iter().all(|&(left, right)| {
            let same = data[cursor..left] == prior[cursor..left];
            cursor = right;
            same
        }) && data[cursor..] == prior[cursor..];
        debug_assert!(matches, "missing change in lobby pipe");
        if !matches {
            #[cfg(windows)]
            crate::trace::PIPE_MISMATCH.record();
            return vec![(0, data.len())];
        }
        #[cfg(windows)]
        crate::trace::PIPE_VERIFIED.record();
    }
    runs
}

fn covered(start: usize, end: usize, pitch: usize) -> Region {
    let top = start / pitch;
    let last = (end - 1) / pitch;
    let (left, right) = if top == last {
        (start % pitch / 4, (end - 1) % pitch / 4 + 1)
    } else {
        (0, pitch / 4)
    };
    Region {
        left,
        top,
        right,
        bottom: last + 1,
    }
}

pub(super) fn write(to: &mut impl Write, frame: &Frame, previous: Option<&Frame>) -> Result<()> {
    let (width, height) = frame.dimensions();
    let data = frame.rgba();
    let runs = match matching(previous, frame.dimensions()) {
        Some(prev) => changes(frame, prev),
        None => vec![(0, data.len())],
    };
    to.write_all(&width.to_le_bytes())?;
    to.write_all(&height.to_le_bytes())?;
    to.write_all(&(runs.len() as u32).to_le_bytes())?;
    for (from, to_byte) in runs {
        to.write_all(&(from as u32).to_le_bytes())?;
        to.write_all(&(to_byte as u32).to_le_bytes())?;
        to.write_all(&data[from..to_byte])?;
    }
    Ok(())
}

// Keep one screen-sized scratch allocation only while the scene is
// changing. The screen the presenter is using is always immutable.
#[derive(Default)]
pub(super) struct Frames(Option<Ready>);

struct Ready {
    front: Frame,
    spare: Option<Frame>,
}

impl Ready {
    // When the presenter has released the penultimate frame, bring
    // just the part changed since then up to date. A resize, skipped
    // baseline or busy reader uses the ordinary reconstruction path.
    fn reuse(&mut self) -> Option<Vec<u8>> {
        let spare = self.spare.take()?;
        let size = self.front.dimensions();
        let delta = self.front.ui.changes_since(&spare.ui.identity())?;
        if delta == Region::screen(size) {
            return None;
        }
        let mut bytes = spare.ui.recycle()?;
        let pitch = size.0 as usize * 4;
        for y in delta.top..delta.bottom {
            let at = (y * pitch + delta.left * 4)..(y * pitch + delta.right * 4);
            bytes[at.clone()].copy_from_slice(&self.front.rgba()[at]);
        }
        if verify() {
            let matches = bytes == self.front.rgba();
            debug_assert!(matches, "recycled lobby frame differs from baseline");
            if !matches {
                #[cfg(windows)]
                crate::trace::REUSE_MISMATCH.record();
                return None;
            }
            #[cfg(windows)]
            crate::trace::REUSE_VERIFIED.record();
        }
        #[cfg(windows)]
        crate::trace::REUSED.record();
        Some(bytes)
    }
}

impl Frames {
    pub fn current(&self) -> Option<&Frame> {
        self.0.as_ref().map(|ready| &ready.front)
    }

    pub fn unchanged(&mut self) {
        if let Some(ready) = &mut self.0 {
            ready.spare = None;
        }
    }

    pub fn read(&mut self, from: &mut impl Read, expected: Viewport) -> Result<Frame> {
        let size = (read_word(from)?, read_word(from)?);
        if size != expected.dimensions() {
            return Err(BAD);
        }
        let bytes = (size.0 * size.1 * 4) as usize;
        let count = read_word(from)? as usize;
        let old = self
            .0
            .as_mut()
            .filter(|ready| ready.front.dimensions() == size);
        if count > bytes.div_ceil(BLOCK) || (old.is_none() && count != 1) {
            return Err(BAD);
        }
        if count == 0 {
            let ready = old.ok_or(BAD)?;
            ready.spare = None;
            return Ok(ready.front.clone());
        }

        let reused = old.and_then(Ready::reuse);
        let baseline = matching(self.current(), size);
        let (mut buffer, gaps) = match reused {
            Some(data) => (data, None),
            None => {
                let mut data = Vec::new();
                data.try_reserve_exact(bytes).map_err(|_| Error::Memory)?;
                (data, baseline)
            }
        };
        let mut cursor = 0;
        let mut region = Region::default();
        for _ in 0..count {
            let start = read_word(from)? as usize;
            let end = read_word(from)? as usize;
            if start < cursor
                || end <= start
                || end > bytes
                || !start.is_multiple_of(BLOCK)
                || (end != bytes && !end.is_multiple_of(BLOCK))
                || (baseline.is_none() && (start != 0 || end != bytes))
            {
                return Err(BAD);
            }
            if let Some(prior) = gaps {
                buffer.extend_from_slice(&prior.rgba()[cursor..start]);
            }
            if end > buffer.len() {
                buffer.resize(end, 0);
            }
            from.read_exact(&mut buffer[start..end])?;
            region = region.union(covered(start, end, size.0 as usize * 4));
            cursor = end;
        }
        if let Some(prior) = gaps {
            buffer.extend_from_slice(&prior.rgba()[cursor..]);
        }
        let mut frame = Frame::from_rgba(expected, buffer)?;
        let spare = if let Some(prior) = baseline {
            frame.ui.changed_from(&prior.ui, region);
            (bytes <= 32 * 1024 * 1024 && region != Region::screen(size)).then(|| prior.clone())
        } else {
            None
        };
        self.0 = Some(Ready {
            front: frame.clone(),
            spare,
        });
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(from: &mut impl Read, prior: Option<&Frame>, size: Viewport) -> Result<Frame> {
        Frames(prior.cloned().map(|front| Ready { front, spare: None })).read(from, size)
    }

    fn frame(w: u32, h: u32, at: &[usize]) -> Frame {
        let mut data = vec![0; (w * h * 4) as usize];
        for i in at {
            data[*i] = 255;
        }
        Frame::from_rgba(Viewport::new(w, h).unwrap(), data).unwrap()
    }

    #[test]
    fn alternating_buffers_restore_prior_changes_and_respect_readers() {
        let size = Viewport::new(1024, 17).unwrap();
        let mut frames = Frames::default();
        let send = |frames: &mut Frames, marks: &[usize]| {
            let expected = frame(1024, 17, marks);
            let mut pipe = vec![];
            write(&mut pipe, &expected, frames.current()).unwrap();
            let got = frames.read(&mut pipe.as_slice(), size).unwrap();
            assert_eq!(got.rgba(), expected.rgba());
            got
        };
        let first = send(&mut frames, &[12]);
        let storage = first.rgba().as_ptr();
        let identity = first.ui.identity();
        drop(first);
        let held = send(&mut frames, &[12, 4_097]);
        let third = send(&mut frames, &[4_097, 8_194]);
        // Same Vec, new Arc. A presenter that skipped the intervening
        // frame cannot rely on its texture still being current.
        assert_eq!(third.rgba().as_ptr(), storage);
        assert_eq!(
            third.ui.changes_since(&identity),
            Some(Region::screen(size.dimensions()))
        );
        assert_eq!(
            third.ui.changes_since(&held.ui.identity()).unwrap().bottom,
            3
        );
        let fourth = send(&mut frames, &[8_194]);
        assert_eq!(held.rgba(), frame(1024, 17, &[12, 4_097]).rgba());
        assert_ne!(fourth.rgba().as_ptr(), held.rgba().as_ptr());
        drop(third);

        // Fail in the middle of a delta into reusable storage. The
        // previously published frame must still be a valid baseline.
        let mut cut = vec![];
        write(
            &mut cut,
            &frame(1024, 17, &[8_194, 12_500]),
            frames.current(),
        )
        .unwrap();
        cut.pop();
        assert!(frames.read(&mut cut.as_slice(), size).is_err());
        assert!(frames.current().unwrap().shares_pixels(&fourth));
        let next = send(&mut frames, &[8_194, 16_386]);
        assert!(send(&mut frames, &[8_194, 16_386]).shares_pixels(&next));
        assert!(frames.0.as_ref().unwrap().spare.is_none());

        let resized = frame(17, 1024, &[4_100]);
        let mut pipe = vec![];
        write(&mut pipe, &resized, frames.current()).unwrap();
        let got = frames
            .read(&mut pipe.as_slice(), Viewport::new(17, 1024).unwrap())
            .unwrap();
        assert_eq!(got.rgba(), resized.rgba());
        assert!(frames.0.as_ref().unwrap().spare.is_none());
    }

    #[test]
    fn narrow_changes_cross_rows_and_preserve_the_consumers_baseline() {
        for width in [1, 5, 127, 128, 129, 239, 1024, 3839] {
            let size = Viewport::new(width, 17).unwrap();
            let base = frame(width, 17, &[]);
            let screen = Region::screen(size.dimensions());
            for x in [0, width / 2, width - 1] {
                let area = Region {
                    left: x as usize,
                    right: x as usize + 1,
                    top: 4,
                    bottom: 17,
                };
                let changed = [4, 5, 16].map(|y| ((y * width + x) * 4 + 3) as usize);
                let mut next = frame(width, 17, &changed);
                let full_scan = changes(&next, &base);
                next.ui.changed_from(&base.ui, area);
                assert_eq!(changes(&next, &base), full_scan);
                assert_eq!(next.ui.changes_since(&base.ui.identity()), Some(area));

                let mut pipe = vec![];
                write(&mut pipe, &next, Some(&base)).unwrap();
                let got = read(&mut pipe.as_slice(), Some(&base), size).unwrap();
                assert_eq!(got.rgba(), next.rgba());
                let uploaded = got.ui.changes_since(&base.ui.identity()).unwrap();
                assert_eq!(area.within(uploaded), area);
                assert_eq!(uploaded.within(screen), uploaded);
                assert_eq!(got.ui.changes_since(&got.ui.identity()), None);
                // A draw skipped the baseline, or is using a new device.
                assert_eq!(got.ui.changes_since(&next.ui.identity()), Some(screen));
                assert_eq!(got.ui.changes_since(&Default::default()), Some(screen));
                if width == 1024 {
                    assert_eq!(uploaded.right - uploaded.left, BLOCK / 4);
                }
            }
        }
    }
    #[test]
    fn exact_first_frame_delta_no_change_and_resize() {
        let size = Viewport::new(239, 17).unwrap();
        let base = frame(239, 17, &[7, 515]);
        let next = frame(239, 17, &[7, 1027, 239 * 17 * 4 - 1]);
        let other = frame(17, 239, &[]);
        for old in [None, Some(&base), Some(&next), Some(&other)] {
            let mut pipe = vec![];
            write(&mut pipe, &next, old).unwrap();
            let got = read(&mut pipe.as_slice(), old, size).unwrap();
            assert_eq!(got.rgba(), next.rgba());
            assert!(read(&mut &pipe[..pipe.len() - 1], old, size).is_err());
            assert!(read(&mut pipe.as_slice(), old, Viewport::new(17, 239).unwrap()).is_err());
            if let Some(old) = old
                && old.shares_pixels(&base)
            {
                assert!(pipe.len() < BLOCK * 4);
                assert!(read(&mut pipe.as_slice(), None, size).is_err());
                pipe[12..16].copy_from_slice(&1u32.to_le_bytes());
                assert!(read(&mut pipe.as_slice(), Some(old), size).is_err());
            }
        }
        assert_eq!(base.rgba()[515], 255);
    }
}
