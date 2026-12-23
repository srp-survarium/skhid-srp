//! What a project's bake takes over from the one before it.
//!
//! A level's projects (its weathers and modes, and its weathers kept as levels of their own) place nearly the same
//! models at the same places. A run bakes them one after another, each next to the one it differs least from
//! ([`order`]), and a tile is traced again only where a face that differs is within the rays' reach of it
//! (`texels::bake`). A file ([`Past::save`]) hands the last project's over to the next run.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use crate::bvh::{AlphaMap, Bvh, Face, Skin};
use crate::math::Vec3;
use crate::texels::{Changes, Kept};

/// `work` of every index under `count`, on `threads` threads; the results in order.
pub fn parallel<T: Send>(threads: usize, count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let all = Mutex::new(Vec::with_capacity(count));
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, count.max(1)) {
            scope.spawn(|| {
                let mut own = Vec::new();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= count {
                        break;
                    }
                    own.push((index, work(index)));
                }
                all.lock().unwrap().append(&mut own);
            });
        }
    });
    let mut all = all.into_inner().unwrap();
    all.sort_unstable_by_key(|(index, _)| *index);
    all.into_iter().map(|(_, value)| value).collect()
}

/// A digest of each face, in their order: its corners and how it stops a ray.
pub fn digests(faces: &[Face], maps: &[AlphaMap]) -> Vec<u64> {
    let of_map: Vec<u64> = maps
        .iter()
        .map(|map| {
            let mut hasher = DefaultHasher::new();
            (map.width(), map.texels()).hash(&mut hasher);
            hasher.finish()
        })
        .collect();
    faces
        .iter()
        .map(|face| {
            let mut hasher = DefaultHasher::new();
            for corner in face.corners {
                corner.array().map(f32::to_bits).hash(&mut hasher);
            }
            if let Skin::Cutout { uv, map, reference } = face.skin {
                (
                    uv.map(|pair| pair.map(f32::to_bits)),
                    of_map[map as usize],
                    reference,
                )
                    .hash(&mut hasher);
            }
            hasher.finish()
        })
        .collect()
}

/// The digests as a set: sorted, each once.
pub fn set(mut digests: Vec<u64>) -> Vec<u64> {
    digests.sort_unstable();
    digests.dedup();
    digests
}

/// How many faces only one of two sets has.
fn apart(a: &[u64], b: &[u64]) -> usize {
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                both += 1;
                i += 1;
                j += 1;
            }
        }
    }
    a.len() + b.len() - 2 * both
}

/// The order to bake projects in, whose faces are `sets`: each time the one that differs least from the one
/// before; the first, from the set `before`, or the first given when there is none.
pub fn order(sets: &[Vec<u64>], before: Option<&[u64]>) -> Vec<usize> {
    let mut left: Vec<usize> = (0..sets.len()).collect();
    let mut order: Vec<usize> = Vec::new();
    while !left.is_empty() {
        let last = order.last().map(|&last| sets[last].as_slice()).or(before);
        let nearest = match last {
            None => 0,
            Some(last) => (0..left.len())
                .min_by_key(|&at| apart(last, &sets[left[at]]))
                .expect("some are left"),
        };
        order.push(left.remove(nearest));
    }
    order
}

/// The project baked last.
pub struct Past {
    /// Its occluding faces, and their set.
    pub faces: Vec<Face>,
    pub maps: Vec<AlphaMap>,
    pub digests: Vec<u64>,
    /// What its placed models' charts kept, by `texels::key`.
    pub models: HashMap<[u8; 32], Vec<Vec<Kept>>>,
}

/// The first bytes of a [`Past`]'s file, and what this program's bakes are: a change of what a ray counts, or of the
/// file, is another.
const MARK: [u8; 8] = *b"SRPAOP01";

fn word(file: &mut impl Read) -> std::io::Result<u32> {
    let mut bytes = [0; 4];
    file.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn float(file: &mut impl Read) -> std::io::Result<f32> {
    word(file).map(f32::from_bits)
}

fn wrong(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what)
}

impl Past {
    /// Writes it for a later run, packed.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let file = BufWriter::new(std::fs::File::create(path)?);
        let mut file = BufWriter::new(ZlibEncoder::new(file, Compression::fast()));
        file.write_all(&MARK)?;
        for len in [self.maps.len(), self.faces.len(), self.models.len()] {
            file.write_all(&(len as u32).to_le_bytes())?;
        }
        for map in &self.maps {
            file.write_all(&map.width().to_le_bytes())?;
            file.write_all(&(map.texels().len() as u32).to_le_bytes())?;
            file.write_all(map.texels())?;
        }
        for face in &self.faces {
            for value in face.corners.iter().flat_map(|corner| corner.array()) {
                file.write_all(&value.to_le_bytes())?;
            }
            // How many maps it is cut out by, then the one.
            match face.skin {
                Skin::Solid => file.write_all(&[0])?,
                Skin::Cutout { uv, map, reference } => {
                    file.write_all(&[1, reference])?;
                    file.write_all(&map.to_le_bytes())?;
                    for value in uv.iter().flatten() {
                        file.write_all(&value.to_le_bytes())?;
                    }
                }
            }
        }
        for (key, charts) in &self.models {
            file.write_all(key)?;
            file.write_all(&(charts.len() as u32).to_le_bytes())?;
            for tiles in charts {
                file.write_all(&(tiles.len() as u32).to_le_bytes())?;
                for tile in tiles {
                    tile.write(&mut file)?;
                }
            }
        }
        file.into_inner()?.finish()?.flush()
    }

    /// Reads what [`Past::save`] wrote.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let file = &mut BufReader::with_capacity(
            1 << 20,
            ZlibDecoder::new(BufReader::new(std::fs::File::open(path)?)),
        );
        let mut mark = [0; 8];
        file.read_exact(&mut mark)?;
        if mark != MARK {
            return Err(wrong("not what this program kept of a bake"));
        }
        let (map_count, face_count, model_count) = (word(file)?, word(file)?, word(file)?);
        let maps = (0..map_count)
            .map(|_| {
                let (width, len) = (word(file)?, word(file)?);
                let mut texels = Vec::new();
                file.by_ref()
                    .take(u64::from(len))
                    .read_to_end(&mut texels)?;
                AlphaMap::new(width, len / width.max(1), texels)
                    .ok_or_else(|| wrong("an alpha map with other texels than its size"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut faces = Vec::new();
        for _ in 0..face_count {
            let mut corners = [Vec3::default(); 3];
            for corner in &mut corners {
                *corner = Vec3::new(float(file)?, float(file)?, float(file)?);
            }
            let mut cut = [0; 1];
            file.read_exact(&mut cut)?;
            let skin = if cut == [0] {
                Skin::Solid
            } else {
                let mut reference = [0; 1];
                file.read_exact(&mut reference)?;
                let map = word(file)?;
                if map >= map_count {
                    return Err(wrong("a face of an alpha map there is not"));
                }
                let mut uv = [[0.0; 2]; 3];
                for value in uv.iter_mut().flatten() {
                    *value = float(file)?;
                }
                Skin::Cutout {
                    uv,
                    map,
                    reference: reference[0],
                }
            };
            faces.push(Face { corners, skin });
        }
        let mut models = HashMap::new();
        for _ in 0..model_count {
            let mut key = [0; 32];
            file.read_exact(&mut key)?;
            let mut charts = Vec::new();
            for _ in 0..word(file)? {
                let mut tiles = Vec::new();
                for _ in 0..word(file)? {
                    tiles.push(Kept::read(file)?);
                }
                charts.push(tiles);
            }
            models.insert(key, charts);
        }
        // The checksum at the end of the packed bytes is read with the end.
        if file.read(&mut [0; 1])? != 0 {
            return Err(wrong("more than what was kept"));
        }
        Ok(Self {
            digests: digests(&faces, &maps),
            faces,
            maps,
            models,
        })
    }

    /// The faces that differ between it and the scene of `faces`.
    pub fn changes(&self, faces: &[Face], maps: &[AlphaMap], digests: &[u64]) -> Changes {
        let only = |faces: &[Face], digests: &[u64], maps: &[AlphaMap], other: &[u64]| {
            let other = set(other.to_vec());
            let faces: Vec<Face> = faces
                .iter()
                .zip(digests)
                .filter(|(_, digest)| other.binary_search(digest).is_err())
                .map(|(face, _)| *face)
                .collect();
            Bvh::build(&faces, maps.to_vec())
        };
        Changes {
            added: only(faces, digests, maps, &self.digests),
            removed: only(&self.faces, &self.digests, &self.maps, digests),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_project_is_next() {
        let sets = [
            vec![1, 2, 3, 4],
            vec![7, 8, 9],
            vec![1, 2, 3, 5],
            vec![1, 2, 3, 4],
        ];
        assert_eq!(order(&sets, None), [0, 3, 2, 1]);
        assert_eq!(order(&sets, Some(&[7, 8])), [1, 0, 3, 2]);
        assert_eq!(apart(&sets[0], &sets[2]), 2);
    }

    #[test]
    fn work_comes_back_in_order() {
        assert_eq!(
            parallel(4, 100, |at| at * 2),
            (0..100).map(|at| at * 2).collect::<Vec<_>>()
        );
        assert_eq!(parallel(4, 0, |at| at), Vec::<usize>::new());
    }
}
