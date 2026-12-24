//! The orders the game leaves to its library (STLport): a shuffle by a generator of the match, and a sort that does not
//! keep equals as they were. Every game of a match has to come to the same.

/// A generator of the match, by its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Random(pub u32);

impl Random {
    /// The next number, of those below `count`.
    pub fn below(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x0808_8405).wrapping_add(1);
        ((u64::from(self.0) * u64::from(count)) >> 32) as u32
    }
}

/// `std::random_shuffle`: a number for each but the first.
pub fn shuffle<T>(items: &mut [T], random: &mut Random) {
    for at in 1..items.len() {
        items.swap(at, random.below(at as u32 + 1) as usize);
    }
}

/// So many are sorted by insertion alone.
const FEW: usize = 16;

/// `std::sort`.
pub fn sort<T: Copy>(items: &mut [T], before: impl Fn(&T, &T) -> bool) {
    if !items.is_empty() {
        part(items, 2 * items.len().ilog2(), &before);
        insert(items, &before);
    }
}

/// Parts the items until each part is few: none of a part goes before one of the part in front of it.
fn part<T: Copy>(mut items: &mut [T], mut deep: u32, before: &impl Fn(&T, &T) -> bool) {
    while items.len() > FEW {
        if deep == 0 {
            return heap(items, before);
        }
        deep -= 1;
        let at = cut(items, before);
        let (front, back) = items.split_at_mut(at);
        part(back, deep, before);
        items = front;
    }
}

/// Swaps the items to the two sides of one of them, and says where the second side begins.
fn cut<T: Copy>(items: &mut [T], before: &impl Fn(&T, &T) -> bool) -> usize {
    let (first, middle, last) = (items[0], items[items.len() / 2], items[items.len() - 1]);
    let of = match (before(&first, &middle), before(&middle, &last), before(&first, &last)) {
        (true, true, _) | (false, false, false) => middle,
        (true, false, true) | (false, true, false) => last,
        (true, false, false) | (false, _, true) => first,
    };
    let (mut from, mut to) = (0, items.len());
    loop {
        while before(&items[from], &of) {
            from += 1;
        }
        to -= 1;
        while before(&of, &items[to]) {
            to -= 1;
        }
        if from >= to {
            return from;
        }
        items.swap(from, to);
        from += 1;
    }
}

fn insert<T: Copy>(items: &mut [T], before: &impl Fn(&T, &T) -> bool) {
    for at in 1..items.len() {
        let (item, mut to) = (items[at], at);
        while to > 0 && before(&item, &items[to - 1]) {
            items[to] = items[to - 1];
            to -= 1;
        }
        items[to] = item;
    }
}

/// `std::partial_sort` of them all, for what does not part well.
fn heap<T: Copy>(items: &mut [T], before: &impl Fn(&T, &T) -> bool) {
    for at in (0..items.len() / 2).rev() {
        sift(items, at, items[at], before);
    }
    for last in (1..items.len()).rev() {
        let item = items[last];
        items[last] = items[0];
        sift(&mut items[..last], 0, item, before);
    }
}

/// Puts an item in the heap whose place `top` is free: that goes down to the end, and the item up from there.
fn sift<T: Copy>(items: &mut [T], top: usize, item: T, before: &impl Fn(&T, &T) -> bool) {
    let mut free = top;
    loop {
        let mut below = 2 * free + 2;
        if below > items.len() {
            break;
        }
        if below == items.len() || before(&items[below], &items[below - 1]) {
            below -= 1;
        }
        items[free] = items[below];
        free = below;
    }
    while free > top && before(&items[(free - 1) / 2], &item) {
        items[free] = items[(free - 1) / 2];
        free = (free - 1) / 2;
    }
    items[free] = item;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sorts_whatever_it_is_given() {
        let mut random = Random(1);
        for len in 0..90 {
            for most in [1, 2, 5, 1000] {
                let mut items: std::vec::Vec<u32> = (0..len).map(|_| random.below(most)).collect();
                let mut sorted = items.clone();
                sorted.sort_by(|a, b| b.cmp(a));
                let mut by_heap = items.clone();
                heap(&mut by_heap, &|a, b| a > b);
                sort(&mut items, |a, b| a > b);
                assert_eq!((&items, &by_heap), (&sorted, &sorted));
            }
        }
    }

    #[test]
    fn a_shuffle_keeps_what_there_is() {
        let (mut items, mut random) = ([0, 1, 2, 3, 4, 5, 6, 7], Random(77));
        shuffle(&mut items, &mut random);
        assert_ne!(items, [0, 1, 2, 3, 4, 5, 6, 7]);
        items.sort();
        assert_eq!(items, [0, 1, 2, 3, 4, 5, 6, 7]);
    }
}
