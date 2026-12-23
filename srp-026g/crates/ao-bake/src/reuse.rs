//! What a project's bake takes over from the one before it.
//!
//! A level's projects (its weathers and modes, and its weathers kept as levels of their own) place nearly the same
//! models at the same places. A run bakes them one after another, each next to the one it differs least from
//! ([`order`]), and a tile is traced again only where a face that differs is within the rays' reach of it
//! (`texels::bake`).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::bvh::{AlphaMap, Bvh, Face, Skin};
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

/// The order to bake projects in, whose faces are `sets`: the first, then each time the one that differs least from
/// the one before.
pub fn order(sets: &[Vec<u64>]) -> Vec<usize> {
    let mut left: Vec<usize> = (0..sets.len()).collect();
    let mut order: Vec<usize> = Vec::new();
    while !left.is_empty() {
        let nearest = match order.last() {
            None => 0,
            Some(&last) => (0..left.len())
                .min_by_key(|&at| apart(&sets[last], &sets[left[at]]))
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

impl Past {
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
        assert_eq!(order(&sets), [0, 3, 2, 1]);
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
