//! Of a search that could not be brought to its end, what it has so many states for: each thing that the story remembers,
//! and how many states fewer there would be if its values were not told apart.

use std::collections::{BTreeMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::Busy;
use super::play::Place;

/// The most things named.
const MOST_NAMED: usize = 5;

/// The things that multiply the states of these places the most, the worst first. A thing that tells no two apart is left
/// out.
pub(super) fn of<'a>(places: impl Iterator<Item = &'a Place>) -> Vec<Busy> {
    // A place is the sum of its parts' marks, so that it can be told without any one of them.
    let mut wholes = Vec::new();
    let mut parts: BTreeMap<String, Vec<(usize, u64)>> = BTreeMap::new();
    for place in places {
        let Place::Going(going) = place else {
            continue;
        };
        let mut whole = 0u64;
        for (what, value) in going.remembers() {
            let mark = mark(&(&what, value));
            whole = whole.wrapping_add(mark);
            parts.entry(what).or_default().push((wholes.len(), mark));
        }
        wholes.push(whole);
    }
    let all = wholes.iter().collect::<HashSet<_>>().len();
    let mut busy: Vec<Busy> = parts
        .into_iter()
        .map(|(what, holds)| {
            let mut without = wholes.clone();
            holds.iter().for_each(|&(place, mark)| without[place] = without[place].wrapping_sub(mark));
            let fewer = without.into_iter().collect::<HashSet<_>>().len().max(1);
            Busy { what, times: all as f64 / fewer as f64 }
        })
        .filter(|busy| busy.times > 1.0)
        .collect();
    busy.sort_by(|one, other| other.times.total_cmp(&one.times).then_with(|| one.what.cmp(&other.what)));
    busy.truncate(MOST_NAMED);
    busy
}

fn mark(part: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    part.hash(&mut hasher);
    hasher.finish()
}
