//! A stopped bake can keep the turns of the card it has completed. Each turn is independent.
//! A writer holds the file lock until the project is finished. A stop can leave a short final
//! record. Check completed records before using them and append over just the unfinished tail.

use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use bytemuck::{Pod, bytes_of, cast_slice, pod_read_unaligned};
use sha2::{Digest, Sha256};

use super::{Around, Compared, Cube, Rays, Reach};
use crate::charts::Chart;
use crate::texels::Values;

const MAGIC: &[u8; 8] = b"AOTURN04";
const HEADER: usize = MAGIC.len() + 32;

type Turn = Vec<(usize, usize)>;

pub struct Checkpoint {
    path: PathBuf,
    key: Sha256,
    file: File,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl Checkpoint {
    pub fn open(path: PathBuf, of: &Compared<'_, '_>, keep: bool) -> io::Result<Self> {
        let mut key = Sha256::new();
        // Order matters here, even when two scenes have the very same models.
        key.update(crate::RULE);
        key.update(cast_slice(&of.traced.tracer()));
        key.update([u8::from(keep)]);
        key.update(cast_slice(of.settings));
        key.update(of.scene.digest);
        let models = of.scene.whole_models(of.threads);
        key.update(models.len().to_le_bytes());
        key.update(models.as_flattened());
        key.update(cast_slice(&of.eyes.low.array()));
        key.update(cast_slice(&of.eyes.cells));
        key.update(&of.eyes.away);
        key.update(
            of.traced
                .through()
                .iter()
                .copied()
                .map(u8::from)
                .collect::<Vec<_>>(),
        );
        Self::with_key(path, key)
    }

    fn with_key(path: PathBuf, key: Sha256) -> io::Result<Self> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)?;
        file.try_lock()
            .map_err(|error| io::Error::other(format!("{}: {error}", path.display())))?;
        Ok(Self { path, key, file })
    }

    /// Keep a complete record, or fail the bake. A record is never split across writers.
    pub(crate) fn save(&mut self, turn: usize, tiles: &[(Values, Rays)]) -> io::Result<()> {
        let mut record = vec![0; HEADER];
        record.extend_from_slice(&turn.to_le_bytes());
        for (values, rays) in tiles {
            record.extend_from_slice(&values.fine);
            record.extend_from_slice(cast_slice(&values.coarse));
            record.extend_from_slice(cast_slice(&values.tint));
            let missed =
                u32::try_from(rays.misses.len()).map_err(|_| invalid("too many missed eyes"))?;
            record.extend_from_slice(&missed.to_le_bytes());
            record.extend_from_slice(cast_slice(&rays.misses));
            let narrow = u32::try_from(rays.narrow.len())
                .map_err(|_| invalid("too many narrow openings"))?;
            record.extend_from_slice(&narrow.to_le_bytes());
            record.extend_from_slice(cast_slice(&rays.narrow));
            let partial =
                u32::try_from(rays.fine.len()).map_err(|_| invalid("too many partial values"))?;
            record.extend_from_slice(&partial.to_le_bytes());
            record.extend_from_slice(cast_slice(&rays.fine));
            let count = if rays.uncertain {
                u32::MAX
            } else {
                rays.cubes.len() as u32
            };
            record.extend_from_slice(&count.to_le_bytes());
            for (cube, around) in &rays.cubes {
                record.extend_from_slice(bytes_of(&Cube {
                    cube: *cube,
                    none: [0; 2],
                    low: around.low,
                    high: around.high,
                    reach: u32::from(around.reach.is_some()),
                }));
                if let Some(reach) = &around.reach {
                    record.extend_from_slice(bytes_of(reach.as_ref()));
                }
            }
        }
        let (header, data) = record.split_at_mut(HEADER);
        let size = u32::try_from(data.len()).map_err(|_| invalid("a turn is too large to save"))?;
        header[..4].copy_from_slice(&size.to_le_bytes());
        header[4..8].copy_from_slice(&(!size).to_le_bytes());
        header[8..].copy_from_slice(&Sha256::digest(data));
        self.file.write_all(&record)
    }

    /// The batch boundaries also depend on which tiles were taken from another bake.
    pub(crate) fn restore(
        &mut self,
        turns: &[Turn],
        charts: &[Chart],
        values: &mut [Vec<Values>],
        rays: &mut [Vec<Rays>],
    ) -> io::Result<Vec<bool>> {
        let mut restored = vec![false; turns.len()];
        for tiles in turns {
            self.key.update(tiles.len().to_le_bytes());
            for (chart, tile) in tiles {
                self.key.update(chart.to_le_bytes());
                self.key.update(tile.to_le_bytes());
            }
        }
        self.read(|turn, mut data| {
            let Some(saved) = restored.get_mut(turn) else {
                return Err(invalid("unknown turn in checkpoint"));
            };
            if *saved {
                return Err(invalid("repeated turn in checkpoint"));
            }
            for &(chart, tile) in &turns[turn] {
                let one = &charts[chart];
                let rect = &one.tiles[tile];
                let fine = one.sides.count() * rect.fine.texels.len();
                let coarse = one.sides.count() * rect.coarse.texels.len();
                (values[chart][tile], rays[chart][tile]) = unpack(&mut data, fine, coarse)?;
            }
            if !data.is_empty() {
                return Err(invalid("extra bytes in a checkpoint turn"));
            }
            *saved = true;
            Ok(())
        })?;
        Ok(restored)
    }

    fn read(&mut self, mut take: impl FnMut(usize, &[u8]) -> io::Result<()>) -> io::Result<()> {
        let file = &mut self.file;
        let size = file.metadata()?.len();
        let mut header = [0; HEADER];
        let key = self.key.clone().finalize();
        let expected = [&MAGIC[..], &key[..]].concat();
        if size < HEADER as u64 {
            let n = size as usize;
            file.read_exact(&mut header[..n])?;
            if header[..n] != expected[..n] {
                return Err(invalid("another file at the checkpoint path"));
            }
            file.write_all(&expected[n..])?;
            return Ok(());
        }
        let mut source = BufReader::with_capacity(1 << 20, &mut *file);
        source.read_exact(&mut header)?;
        if header[..] != expected {
            return Err(invalid("checkpoint belongs to another bake, card or build"));
        }
        let mut complete = HEADER as u64;
        let mut data = Vec::new();
        while size - complete >= HEADER as u64 {
            source.read_exact(&mut header)?;
            let length = pod_read_unaligned::<u32>(&header[..4]);
            if !length != pod_read_unaligned::<u32>(&header[4..8])
                || length < size_of::<usize>() as u32
            {
                return Err(invalid("bad turn length in checkpoint"));
            }
            let bytes = HEADER as u64 + u64::from(length);
            if bytes > size - complete {
                break;
            }
            data.resize(length as usize, 0);
            source.read_exact(&mut data)?;
            if Sha256::digest(&data)[..] != header[8..] {
                return Err(invalid("damaged turn in checkpoint"));
            }
            let (index, body) = data.split_at(size_of::<usize>());
            take(pod_read_unaligned(index), body)?;
            complete += bytes;
        }
        if size != complete {
            file.set_len(complete)?;
        }
        file.seek(SeekFrom::Start(complete))?;
        Ok(())
    }

    /// Only after the surface bundles, grids and any cache are all written.
    pub fn finish(self) -> io::Result<()> {
        std::fs::remove_file(self.path)
    }
}

fn unpack(data: &mut &[u8], fine: usize, coarse: usize) -> io::Result<(Values, Rays)> {
    fn one<T: Pod>(data: &mut &[u8]) -> io::Result<T> {
        let (head, rest) = data
            .split_at_checked(size_of::<T>())
            .ok_or_else(|| invalid("short checkpoint entry"))?;
        *data = rest;
        Ok(pod_read_unaligned(head))
    }
    fn many<T: Pod>(data: &mut &[u8], n: usize) -> io::Result<Vec<T>> {
        if n > data.len() / size_of::<T>() {
            return Err(invalid("short checkpoint values"));
        }
        let mut values = vec![T::zeroed(); n];
        data.read_exact(bytemuck::cast_slice_mut(&mut values))?;
        Ok(values)
    }
    let values = Values {
        fine: many(data, fine)?,
        coarse: many(data, coarse)?,
        tint: many(data, coarse)?,
    };
    let missed: u32 = one(data)?;
    let mut rays = Rays {
        misses: many(data, missed as usize)?,
        ..Rays::default()
    };
    let narrow: u32 = one(data)?;
    rays.narrow = many(data, narrow as usize)?;
    let partial: u32 = one(data)?;
    if partial != 0 && partial as usize != fine {
        return Err(invalid("wrong number of partial values in checkpoint"));
    }
    rays.fine = many(data, partial as usize)?;
    let count: u32 = one(data)?;
    if count == u32::MAX {
        rays.discard();
    } else {
        for _ in 0..count {
            let cube: Cube = one(data)?;
            let reach = match cube.reach {
                0 => None,
                1 => Some(Box::new(one::<Reach>(data)?)),
                _ => return Err(invalid("bad direction data in checkpoint")),
            };
            rays.cubes.push((
                cube.cube,
                Around {
                    low: cube.low,
                    high: cube.high,
                    reach,
                },
            ));
        }
    }
    Ok((values, rays))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::Note;
    use crate::math::Vec3;
    use bytemuck::Zeroable;
    use std::fs;

    #[test]
    fn only_a_short_last_record_is_discarded() {
        let path = std::env::temp_dir().join(format!("ao-bake-turns-{}", std::process::id()));
        let open =
            |variant: u8| Checkpoint::with_key(path.clone(), Sha256::new().chain_update([variant]));
        let values = Values {
            fine: vec![0, 3, 252],
            coarse: vec![[1, 2, 3]],
            tint: vec![[0, 17, u16::MAX]],
        };
        let mut rays = Rays::default();
        let mut reach = Reach::zeroed();
        reach.0[2][4] = 38;
        rays.went(Vec3::new(1.0, 2.0, -3.0), Note::Eyes(&reach));
        rays.add(Vec3::new(5.0, 6.0, 7.0));
        let mut tied = Rays::default();
        tied.discard();
        let point = crate::look::Point::zeroed();
        tied.went(point.at, Note::NoEyes(&point, &reach));
        let seen = crate::look::View {
            eyes: 2,
            open: 0.125,
            ..Default::default()
        };
        rays.went(point.at, Note::Narrow(&point, &reach, &seen));
        rays.fine = vec![0.012_345, -1.0, 0.75];
        let batch = [(values.clone(), rays), (values, tied)];
        let mut file = open(1).unwrap();
        file.read(|_, _| unreachable!()).unwrap();
        assert!(open(1).is_err());
        file.save(4, &batch).unwrap();
        let first = fs::metadata(&path).unwrap().len() as usize;
        file.save(0, &batch).unwrap();
        drop(file);
        let all = fs::read(&path).unwrap();
        for length in [
            first,
            first + 1,
            first + HEADER - 1,
            first + HEADER,
            all.len() - 1,
        ] {
            fs::write(&path, &all[..length]).unwrap();
            let mut file = open(1).unwrap();
            let mut seen = Vec::new();
            file.read(|turn, mut data| {
                seen.push(turn);
                for tile in &batch {
                    assert_eq!(&unpack(&mut data, 3, 1)?, tile);
                }
                assert!(data.is_empty());
                Ok(())
            })
            .unwrap();
            assert_eq!(seen, [4]);
            file.save(0, &batch).unwrap();
            assert_eq!(fs::read(&path).unwrap(), all);
        }
        let ignore = |_: usize, _: &[u8]| Ok(());
        assert!(open(2).unwrap().read(ignore).is_err());
        for at in [0, HEADER, HEADER + 8, first - 1, all.len() - 1] {
            let mut damaged = all.clone();
            damaged[at] ^= 0x10;
            fs::write(&path, &damaged).unwrap();
            assert!(open(1).unwrap().read(ignore).is_err());
            assert_eq!(fs::read(&path).unwrap(), damaged);
        }
        fs::remove_file(path).unwrap();
    }
}
